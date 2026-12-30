package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import contract.v1.Cue
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.RouteTarget
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.SubtitleBody
import contract.v1.SubtitleFile
import contract.v1.SubtitleLanguage
import contract.v1.SubtitleList
import contract.v1.Target
import contract.v1.Tile
import contract.v1.TitleDetail
import contract.v1.Track
import java.io.File
import java.io.FileOutputStream
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.Seen
import streams.ports.titleKey
import streams.shared.Brand
import streams.shared.Speaking

/**
 * Captures real NATIVE Skia renders across phone portrait, phone 16:9 landscape, Arabic RTL with
 * 1.3x font scaling, and tablet landscape for visual inspection of TrackPickerSheet, empty artwork
 * fallback, and adaptive layouts.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AdaptiveVisualMatrixTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    @Before
    fun resetSpeaking() {
        Speaking.digits = "latn"
        Speaking.code = "en"
    }

    private fun outDir(): File = File(repoRoot(), ".tmp/evidence").apply { mkdirs() }

    private fun savePng(name: String) {
        compose.runOnIdle {
            val view: View = compose.activity.window.decorView.rootView
            val bmp = Bitmap.createBitmap(
                view.width.coerceAtLeast(1),
                view.height.coerceAtLeast(1),
                Bitmap.Config.ARGB_8888,
            )
            view.draw(Canvas(bmp))
            FileOutputStream(File(outDir(), name)).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bmp.recycle()
        }
    }

    private fun watchSeen(lang: String, rtl: Boolean): Seen {
        val words = readWords(lang)
        val rawLangs = listOf("ar", "cs", "da", "de", "en", "es", "fa", "fr", "hu", "id", "ja", "ko", "ms", "nl", "tr", "vi")
        val subs = SubtitleList.newBuilder().apply {
            rawLangs.forEach { code ->
                addLanguages(
                    SubtitleLanguage.newBuilder()
                        .setLang(code)
                        .setLabel(code)
                        .addFiles(SubtitleFile.newBuilder().setId("sub-$code-1")),
                )
            }
        }.build()
        val key = requireNotNull(titleKey("movie:100"))
        return Seen(
            words = words,
            language = lang,
            rtl = rtl,
            brand = BRAND,
            server = "http://box",
            play = PlayView.newBuilder()
                .setState(PlayState.PLAY_STATE_PAUSED)
                .setTitle(key)
                .setRatePercent(150)
                .setSubtitles(subs)
                .setActiveSubtitleFile("sub-en-1")
                .build(),
            detail = TitleDetail.newBuilder().setName("Copsun Lanbel").setTitle(key).build(),
            positionMs = 31_000,
            lengthMs = 634_000,
            audio = listOf(Track.newBuilder().setId("1:0").setSelected(true).build()),
        )
    }

    private fun emptyArtHomeSeen(lang: String, rtl: Boolean): Seen {
        val words = readWords(lang)
        val tiles = (1..6).map { i ->
            Tile.newBuilder()
                .setTitle(requireNotNull(titleKey("movie:${100 + i}")))
                .setName(if (rtl) "فيلم تجريبي $i" else "Signal Horizon $i")
                .build()
        }
        val screen = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_HOME)
            .addSections(
                Section.newBuilder()
                    .setId("hero")
                    .setKind(SectionKind.SECTION_KIND_HERO)
                    .addTiles(tiles.first()),
            )
            .addSections(
                Section.newBuilder()
                    .setId("drama")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(if (rtl) "دراما المساء" else "Drama Evenings")
                    .addAllTiles(tiles),
            )
            .build()
        return Seen(
            words = words,
            language = lang,
            rtl = rtl,
            brand = BRAND,
            server = "http://box",
            screen = screen,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_HOME).setScreen(ScreenName.SCREEN_NAME_HOME).build(),
        )
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `phone portrait renders localized track picker without raw codes or 1_0`() {
        val seen = watchSeen("en", rtl = false)
        val shell = Showing(seen)
        compose.setContent { Brand { Watch(shell, seen, tv = false) } }
        compose.waitForIdle()
        compose.onNodeWithText(seen.words.getValue("player.audio_subtitles")).performClick()
        compose.waitForIdle()
        assertEquals(0, compose.onAllNodesWithText("1:0").fetchSemanticsNodes().size)
        assertEquals(1, compose.onAllNodesWithText("Arabic").fetchSemanticsNodes().size)
        savePng("host-phone-portrait-trackpicker-411x914.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w914dp-h411dp-land-xhdpi")
    fun `phone landscape 16_9 renders watch with active cue and track picker`() {
        val seen = watchSeen("en", rtl = false)
        val shell = Showing(seen)
        compose.setContent { Brand { Watch(shell, seen, tv = false) } }
        compose.waitForIdle()
        compose.runOnIdle {
            shell.answerWhere(
                200,
                SubtitleBody.newBuilder()
                    .addCues(Cue.newBuilder().setStartMs(20_000).setEndMs(45_000).setText("Real sidecar cue rendered cleanly."))
                    .setLastEndMs(45_000)
                    .build()
                    .toByteArray(),
            ) { it == "/v1/subtitles/sub-en-1" }
        }
        compose.waitForIdle()
        savePng("host-phone-landscape-watch-cue-914x411.png")
        compose.onNodeWithText(seen.words.getValue("player.audio_subtitles")).performClick()
        compose.waitForIdle()
        savePng("host-phone-landscape-trackpicker-914x411.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `phone arabic RTL at 1_3x font scale renders home empty artwork fallback cleanly`() {
        Speaking.digits = "arab"
        Speaking.code = "ar"
        val seen = emptyArtHomeSeen("ar", rtl = true)
        val shell = Showing(seen)
        compose.setContent {
            val base = LocalDensity.current
            CompositionLocalProvider(
                LocalLayoutDirection provides LayoutDirection.Rtl,
                LocalDensity provides Density(base.density, base.fontScale * 1.3f),
            ) {
                Brand { Home(shell, seen, openDownloads = null) }
            }
        }
        compose.waitForIdle()
        savePng("host-phone-ar-rtl-font130-home-empty-art-411x914.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-land-mdpi")
    fun `tablet landscape renders home empty artwork fallback cleanly`() {
        val seen = emptyArtHomeSeen("en", rtl = false)
        val shell = Showing(seen)
        compose.setContent { Brand { Home(shell, seen, openDownloads = null) } }
        compose.waitForIdle()
        savePng("host-tablet-landscape-home-empty-art-1280x800.png")
    }
}
