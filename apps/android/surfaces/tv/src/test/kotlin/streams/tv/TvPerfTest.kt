package streams.tv

import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import contract.v1.Image
import contract.v1.ImageRole
import contract.v1.NavItem
import contract.v1.RouteTarget
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.Target
import contract.v1.Tile
import contract.v1.TitleDetail
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.Seen
import streams.shared.Speaking
import streams.shared.imageCacheBudget
import streams.shared.parsing
import streams.shared.read
import streams.tv.browse.BrowseView

private var tvPerfContractChildCount = 0

@Composable
private fun TvPerfContractChild(
    tile: Tile,
    words: Map<String, String>,
) {
    tvPerfContractChildCount += 1
    Text(tile.name + (words["common.play"] ?: ""))
}

/**
 * Repeatable host-side performance measurements for Android TV (`:surfaces:tv` + `:surfaces:shared`).
 * Prints exact counts for:
 *  - Compose skippability of contract.v1.Tile / Map<String, String> parameters in `:surfaces:tv`
 *  - Layout passes on BrowseView / RowsView during 10 D-pad Right presses
 *  - Protobuf deserialisation thread in `Shell.read(path, parse)`
 *  - Startup offline-words JSON parsing (18 locales vs active locale)
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class TvPerfTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.digits = "latn"
        Speaking.code = "en"
    }

    private val book: Map<String, String> by lazy {
        readWords(File(repoRoot(), "strings/en.json"))
    }

    private fun makeBrowseSeen(): Seen {
        val rows = (0 until 5).map { r ->
            val tiles = (0 until 25).map { i ->
                Tile.newBuilder()
                    .setTitle(keyOf("movie:${r * 100 + i + 1}"))
                    .setName("Row $r Title $i")
                    .addImages(
                        Image.newBuilder()
                            .setRole(ImageRole.IMAGE_ROLE_POSTER)
                            .setUrl("https://img.example/p/${r}_${i}.jpg"),
                    )
                    .addImages(
                        Image.newBuilder()
                            .setRole(ImageRole.IMAGE_ROLE_BACKDROP)
                            .setUrl("https://img.example/b/${r}_${i}.jpg"),
                    )
                    .build()
            }
            section("row-$r", SectionKind.SECTION_KIND_ROW, "Row $r", tiles)
        }
        val screen = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_HOME)
            .addAllSections(rows)
            .build()
        return Seen(
            words = book,
            server = "http://box",
            language = "en",
            nav = listOf(
                tab("home", "Home", ScreenName.SCREEN_NAME_HOME),
                tab("films", "Films", ScreenName.SCREEN_NAME_FILMS),
                tab("series", "Series", ScreenName.SCREEN_NAME_SERIES),
            ),
            screen = screen,
            route = RouteTarget.newBuilder()
                .setTarget(Target.TARGET_HOME)
                .setScreen(ScreenName.SCREEN_NAME_HOME)
                .build(),
        )
    }

    @Test
    fun measureComposeSkippability() {
        // 1. Compose stability / skippability of contract.v1.Tile + Map<String, String> in :surfaces:tv
        val sampleTile = tile("Sample", keyOf("movie:1"))
        var tick by mutableIntStateOf(0)
        tvPerfContractChildCount = 0
        compose.setContent {
            Column {
                Text("tick=$tick")
                TvPerfContractChild(sampleTile, book)
            }
        }
        compose.waitForIdle()
        val initialCompositions = tvPerfContractChildCount
        repeat(10) {
            tick += 1
            compose.waitForIdle()
        }
        val extraRecompositions = tvPerfContractChildCount - initialCompositions
        println("TV_PERF_METRICS tvContractChildExtraRecompositionsOn10Ticks=$extraRecompositions")
        org.junit.Assert.assertEquals(
            "contract.v1.Tile + Map<String, String> composable must skip when parent state ticks",
            0,
            extraRecompositions,
        )

        // Verify device-class image cache budgets
        val lowRam = imageCacheBudget(isLowRam = true, isTelevision = true)
        val tv = imageCacheBudget(isLowRam = false, isTelevision = true)
        val phone = imageCacheBudget(isLowRam = false, isTelevision = false)
        org.junit.Assert.assertEquals(0.10, lowRam.memoryShare, 0.0001)
        org.junit.Assert.assertEquals(24L * 1024 * 1024, lowRam.diskBytes)
        org.junit.Assert.assertFalse(
            "Low-RAM boxes must still decode in full 32-bit colour to avoid dark-scene banding",
            lowRam.allowRgb565,
        )
        org.junit.Assert.assertEquals(0.12, tv.memoryShare, 0.0001)
        org.junit.Assert.assertEquals(36L * 1024 * 1024, tv.diskBytes)
        org.junit.Assert.assertFalse(tv.allowRgb565)
        org.junit.Assert.assertEquals(0.18, phone.memoryShare, 0.0001)
        org.junit.Assert.assertEquals(64L * 1024 * 1024, phone.diskBytes)
        org.junit.Assert.assertFalse(phone.allowRgb565)
    }

    @Test
    fun measureBrowseAndStartup() {
        // 2. Browse D-pad right presses: count layout requests on BrowseView and its children
        val seen = makeBrowseSeen()
        val shell = Watching(seen)
        compose.setContent { Browse(shell, seen) }
        compose.waitForIdle()

        // Move focus into row 0 first
        compose.activity.window.decorView.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_DPAD_DOWN))
        compose.waitForIdle()

        val browseView = findBrowseView(compose.activity.window.decorView)
        var globalLayouts = 0
        val listener = android.view.ViewTreeObserver.OnGlobalLayoutListener { globalLayouts += 1 }
        browseView?.viewTreeObserver?.addOnGlobalLayoutListener(listener)

        var layoutRequestedAfterPress = 0
        var openLayoutRequested = 0
        var nextLayoutRequested = 0
        var barLayoutRequested = 0
        val openView = browseView?.let { findChildBySimpleName(it, "Open") }
        val nextView = browseView?.let { findChildBySimpleName(it, "Next") }
        val barView = browseView?.let { findChildBySimpleName(it, "BarView") }

        repeat(10) {
            compose.activity.window.decorView.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_DPAD_RIGHT))
            if (browseView?.isLayoutRequested == true) layoutRequestedAfterPress += 1
            if (openView?.isLayoutRequested == true) openLayoutRequested += 1
            if (nextView?.isLayoutRequested == true) nextLayoutRequested += 1
            if (barView?.isLayoutRequested == true) barLayoutRequested += 1
            compose.waitForIdle()
        }
        browseView?.viewTreeObserver?.removeOnGlobalLayoutListener(listener)

        // 3. Protobuf parse thread in Shell.read(path, parse)
        val detailBytes = TitleDetail.newBuilder()
            .setTitle(keyOf("movie:101"))
            .setName("Test Film")
            .setOverview("Overview text")
            .build()
            .toByteArray()
        val parseShell = object : streams.ports.Shell by Watching(seen) {
            override fun ask(path: String, reply: (status: Int, body: ByteArray) -> Unit) {
                reply(200, detailBytes)
            }
        }
        var parseThreadName = ""
        val callerThreadName = Thread.currentThread().name
        parsing = Dispatchers.Default // what the app uses; the test shell above parses in place
        runBlocking {
            parseShell.read("/v1/titles/movie/101") { bytes ->
                parseThreadName = Thread.currentThread().name
                TitleDetail.parseFrom(bytes)
            }
        }
        val parsedOnCallerThread = parseThreadName == callerThreadName

        // 4. Startup offline-words JSON parse cost (all 18 locales vs 1 locale)
        val stringsDir = File(repoRoot(), "strings")
        val allLocaleFiles = stringsDir.listFiles { f -> f.isFile && f.extension == "json" }.orEmpty().sortedBy { it.name }
        val builtInKeys = File(stringsDir, "built-in.txt").readLines().map(String::trim).filter { it.isNotEmpty() && !it.startsWith("#") }.toSet()
        val offlinePayloads = allLocaleFiles.associate { file ->
            val wordsMap = readWords(file).filterKeys { it in builtInKeys }
            val json = org.json.JSONObject(wordsMap).toString()
            file.name to json
        }
        repeat(5) {
            offlinePayloads.values.forEach { org.json.JSONObject(it) }
        }
        val t0All = System.nanoTime()
        repeat(100) {
            offlinePayloads.values.forEach { raw ->
                val obj = org.json.JSONObject(raw)
                val keys = obj.keys()
                while (keys.hasNext()) obj.optString(keys.next(), "")
            }
        }
        val all18Ms = (System.nanoTime() - t0All) / 1_000_000.0
        val enPayload = offlinePayloads["en.json"]!!
        val t0One = System.nanoTime()
        repeat(100) {
            val obj = org.json.JSONObject(enPayload)
            val keys = obj.keys()
            while (keys.hasNext()) obj.optString(keys.next(), "")
        }
        val oneLocaleMs = (System.nanoTime() - t0One) / 1_000_000.0

        println(
            "TV_PERF_METRICS " +
                "browseGlobalLayouts10Right=$globalLayouts " +
                "browseLayoutRequested10Right=$layoutRequestedAfterPress " +
                "openRowLayoutRequested10Right=$openLayoutRequested " +
                "nextRowLayoutRequested10Right=$nextLayoutRequested " +
                "barLayoutRequested10Right=$barLayoutRequested " +
                "protoParseThread=$parseThreadName " +
                "protoParsedOnCallerThread=$parsedOnCallerThread " +
                "offlineWordsFilesCount=${offlinePayloads.size} " +
                "offlineWords18x100Ms=${"%.2f".format(all18Ms)} " +
                "offlineWords1x100Ms=${"%.2f".format(oneLocaleMs)}"
        )
        org.junit.Assert.assertEquals(0, nextLayoutRequested)
        org.junit.Assert.assertEquals(0, barLayoutRequested)
        org.junit.Assert.assertFalse(
            "Shell.read protobuf parser must run off the caller/main thread",
            parsedOnCallerThread,
        )
    }

    private fun findBrowseView(view: View): BrowseView? {
        if (view is BrowseView) return view
        if (view is ViewGroup) {
            for (i in 0 until view.childCount) {
                findBrowseView(view.getChildAt(i))?.let { return it }
            }
        }
        return null
    }

    private fun findChildBySimpleName(view: View, simpleName: String): View? {
        if (view.javaClass.simpleName == simpleName) return view
        if (view is ViewGroup) {
            for (i in 0 until view.childCount) {
                findChildBySimpleName(view.getChildAt(i), simpleName)?.let { return it }
            }
        }
        return null
    }
}
