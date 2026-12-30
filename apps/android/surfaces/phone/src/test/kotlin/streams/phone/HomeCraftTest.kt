package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.LayoutDirection
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import contract.v1.Image
import contract.v1.ImageRole
import contract.v1.Profile
import contract.v1.RouteTarget
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.Target
import contract.v1.Tile
import java.io.File
import java.io.FileOutputStream
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.Seen
import streams.ports.titleKey
import streams.shared.PhoneBack as Back
import streams.shared.Brand
import streams.shared.Speaking
import streams.shared.installLoader

/**
 * Home as a viewer sees it: real pictures, a status bar and a gesture bar, at rest and under a
 * finger. The pictures are saved with `-Dstreams.captureFidelity=true`.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class HomeCraftTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private lateinit var folder: File
    private lateinit var art: Map<String, String>

    @Before
    fun setUp() {
        Speaking.digits = "latn"
        Speaking.code = "en"
        folder = File(repoRoot(), ".tmp/home-craft-art-${System.nanoTime()}").apply { mkdirs() }
        art = RealArt.posters(folder)
    }

    @After
    fun tearDown() {
        folder.deleteRecursively()
    }

    private fun tile(id: Int, name: String, picture: String, tags: List<String> = emptyList()): Tile = Tile.newBuilder()
        .setTitle(requireNotNull(titleKey("movie:$id")))
        .setName(name)
        .addAllTags(tags)
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl(art.getValue(picture)))
        .build()

    private fun row(id: String, title: String, vararg tiles: Tile): Section = Section.newBuilder()
        .setId(id).setKind(SectionKind.SECTION_KIND_ROW).setTitle(title).addAllTiles(tiles.toList()).build()

    private fun home(language: String, hero: Tile, names: List<String>): Seen {
        val said = readWords(language).mapValues { (_, value) -> value.replace("{brand}", shownBrand) }
        val labels = mapOf(
            ScreenName.SCREEN_NAME_HOME to "nav.home",
            ScreenName.SCREEN_NAME_SERIES to "nav.series",
            ScreenName.SCREEN_NAME_FILMS to "nav.films",
            ScreenName.SCREEN_NAME_GAMES to "nav.games",
            ScreenName.SCREEN_NAME_NEW to "nav.new",
            ScreenName.SCREEN_NAME_MINE to "nav.mine",
        )
        val pictures = listOf("ferry", "harbour", "rift", "bridge", "crossing", "vault", "fire", "pines", "viaduct")
        val tiles = names.mapIndexed { at, name -> tile(200 + at, name, pictures[at % pictures.size]) }
        return Seen(
            words = said,
            language = language,
            rtl = language == "ar",
            brand = shownBrand,
            server = brandAssets()?.toURI()?.toString()?.trimEnd('/') ?: SERVER,
            active = "p1",
            sessionScope = "u1/p1",
            profiles = listOf(Profile.newBuilder().setId("p1").setName("Ada").setAvatar("/avatars/orange.webp").setMain(true).setKids(false).setHasPin(false).build()),
            nav = menu.map { item -> labels[item.screen]?.let { item.toBuilder().setLabel(said.getValue(it)).build() } ?: item },
            screen = Screen.newBuilder()
                .setName(ScreenName.SCREEN_NAME_HOME)
                .addSections(Section.newBuilder().setId("hero").setKind(SectionKind.SECTION_KIND_HERO).addTiles(hero))
                .addSections(row("picks", said.getValue("row.todays_top_picks"), *tiles.take(5).toTypedArray()))
                .addSections(row("list", said.getValue("row.my_list"), *tiles.drop(4).toTypedArray()))
                .addSections(row("liked", said.getValue("row.liked"), *tiles.drop(2).toTypedArray()))
                .addSections(row("again", said.getValue("nav.new"), *tiles.reversed().toTypedArray()))
                .build(),
            unreadNotifications = 1,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_HOME).setScreen(ScreenName.SCREEN_NAME_HOME).build(),
        )
    }

    private fun englishHome(picture: String = "tower") = home(
        "en",
        tile(101, "Signal Horizon", picture, listOf("Sci-Fi", "Drama", "Mystery")),
        listOf("Night Ferry", "Amber Dock", "The Rift", "Stone Bridge", "Crossing", "The Vault", "Driftwood", "Pine Ridge", "Viaduct"),
    )

    private fun arabicHome() = home(
        "ar",
        tile(101, "أفق الإشارة", "harbour", listOf("خيال علمي", "دراما", "غموض")),
        listOf("عبّارة الليل", "المرفأ", "الصدع", "الجسر", "العبور", "الخزنة", "النار", "الصنوبر", "القنطرة"),
    )

    private fun show(seen: Seen) {
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            CompositionLocalProvider(LocalLayoutDirection provides if (seen.rtl) LayoutDirection.Rtl else LayoutDirection.Ltr) {
                Brand { Home(shell, seen, openDownloads = { }) }
            }
        }
        val view = (compose.onRoot().fetchSemanticsNode().root as ViewRootForTest).view
        compose.runOnIdle {
            ViewCompat.dispatchApplyWindowInsets(
                view,
                WindowInsetsCompat.Builder()
                    .setInsets(WindowInsetsCompat.Type.statusBars(), Insets.of(0, px(24), 0, 0))
                    .setInsets(WindowInsetsCompat.Type.navigationBars(), Insets.of(0, 0, 0, px(24)))
                    .build(),
            )
        }
        settle()
    }

    private fun px(dp: Int): Int = (dp * compose.density.density).toInt()

    /** The pictures load off the main thread, so the page is given time and not only turns. */
    private fun settle() = repeat(8) {
        Thread.sleep(60)
        compose.waitForIdle()
    }

    /** Drags the page by [dp] (up is negative) and stops before letting go, so nothing is flung. */
    private fun drag(dp: Int) {
        compose.onRoot().performTouchInput {
            val slop = viewConfiguration.touchSlop
            down(Offset(centerX, centerY))
            moveBy(Offset(0f, if (dp < 0) -slop else slop))
            repeat(10) { moveBy(Offset(0f, dp * density / 10f), delayMillis = 16) }
            repeat(4) { moveBy(Offset.Zero, delayMillis = 60) }
            up()
        }
        settle()
    }

    private fun drawn(): Bitmap = compose.runOnIdle {
        val view: View = compose.activity.window.decorView.rootView
        Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888).also { view.draw(Canvas(it)) }
    }

    private fun save(name: String) {
        if (System.getProperty("streams.captureFidelity") != "true") return
        val picture = drawn()
        val out = File(repoRoot(), ".tmp/evidence-home-craft").apply { mkdirs() }
        FileOutputStream(File(out, name)).use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }
        picture.recycle()
    }

    private fun nothingSilent() = assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

    private fun box(word: String, described: Boolean = false): Rect =
        (if (described) compose.onNodeWithContentDescription(word) else compose.onAllNodesWithText(word).onFirst())
            .fetchSemanticsNode().boundsInRoot

    /** The most colourful pixel's strength in a part of the page, from 0 (grey) to 255. */
    private fun colour(picture: Bitmap, across: IntRange, down: IntRange): Int = across.maxOf { x ->
        down.maxOf { y ->
            val c = picture.getPixel(x, y)
            maxOf(AndroidColor.red(c), AndroidColor.green(c), AndroidColor.blue(c)) -
                minOf(AndroidColor.red(c), AndroidColor.green(c), AndroidColor.blue(c))
        }
    }

    @Test
    fun `home under a finger`() {
        val seen = englishHome()
        val series = seen.words.getValue("nav.series")
        show(seen)
        nothingSilent()
        save("home-rest-en-411x914.png")
        val chip = box(series)
        val card = box("Signal Horizon", described = true)
        assertTrue("the chips stand clear above the billboard: $chip, $card", chip.bottom < card.top)

        // The chips go up with the page, a pixel for a pixel, and are cut at the top bar's foot.
        drag(-52)
        save("home-scrolled-52dp-en-411x914.png")
        assertEquals("the billboard moved with the finger", card.top - px(52), box("Signal Horizon", described = true).top, 2f)
        val foot = px(24 + TOP_BAR)
        assertTrue("part of a chip still shows under the bar: ${box(series)}", box(series).top >= foot - 1 && box(series).height > 0f)
        assertTrue("and less of it than at rest", box(series).height < chip.height)

        drag(-118)
        save("home-scrolled-170dp-en-411x914.png")
        assertEquals("the chips are gone", 0f, box(series).height, 0f)

        drag(-280)
        nothingSilent()
        save("home-scrolled-450dp-en-411x914.png")
        assertEquals("the chips stay gone", 0f, box(series).height, 0f)

        // Pulled back down in the middle of the page, they are there again.
        drag(100)
        save("home-scrolled-back-up-en-411x914.png")
        assertEquals("the chips are back where they rest", chip, box(series))
        assertTrue("with the page still scrolled", box("Signal Horizon", described = true).height < card.height)
    }

    @Test
    fun `chips let go half way settle to an end`() {
        val seen = englishHome()
        val series = seen.words.getValue("nav.series")
        show(seen)
        val chip = box(series)
        drag(-400)
        drag(20)
        assertEquals("a little of the row settles back to none", 0f, box(series).height, 0f)
        drag(60)
        assertEquals("most of the row settles to all of it", chip, box(series))
    }

    @Test
    fun `chips pulled back near the top never lie on a bare picture`() {
        val seen = englishHome("harbour")
        show(seen)
        val chip = box(seen.words.getValue("nav.series"))
        drag(-300)
        drag(200)
        save("home-chips-back-near-top-en-411x914.png")
        assertEquals("the chips are out", chip, box(seen.words.getValue("nav.series")))
        assertTrue("over the billboard", box("Signal Horizon", described = true).top < chip.bottom)
        // Between the first two chips, where only the header lies over the bright sky.
        val gap = drawn()
        val x = (chip.right + px(3)).toInt()
        assertTrue("the sky does not show through", Color(gap.getPixel(x, chip.center.y.toInt())).luminance() < 0.01f)
        gap.recycle()
    }

    @Test
    @Config(sdk = [34], qualifiers = "w360dp-h780dp-xhdpi")
    fun `every language's places fit the bar on a narrow phone`() = everyLanguageFits(360)

    @Test
    fun `every language's places fit the bar on a usual phone`() = everyLanguageFits(411)

    private fun everyLanguageFits(wide: Int) {
        val languages = File(repoRoot(), "strings").listFiles { file -> file.extension == "json" }.orEmpty().map { it.nameWithoutExtension }.sorted()
        assertTrue("the languages were found: $languages", languages.size >= 18)
        var seen by mutableStateOf(home("en", tile(101, "Signal Horizon", "tower"), emptyList()))
        compose.setContent {
            Brand { Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { BottomBar(phoneBottomBar(Showing(seen), seen, "home")) } }
        }
        val cut = languages.filter { language ->
            compose.runOnIdle { seen = home(language, tile(101, "Signal Horizon", "tower"), emptyList()) }
            compose.waitForIdle()
            val words = compose.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsActions.GetTextLayoutResult), useUnmergedTree = true).fetchSemanticsNodes()
            assertTrue("four places in $language, and the face's letter", words.size >= 4)
            // A word's own width against the room it was given: a cut word keeps the first and loses the second.
            words.any { node ->
                val laid = mutableListOf<TextLayoutResult>()
                node.config[SemanticsActions.GetTextLayoutResult].action?.invoke(laid)
                laid.single().multiParagraph.intrinsics.maxIntrinsicWidth > laid.single().size.width + 1f || node.boundsInRoot.left < 0f || node.boundsInRoot.right > px(wide)
            }
        }
        assertEquals("languages whose places are cut", emptyList<String>(), cut)
    }

    @Test
    fun `the page's colour is dark at the top and gone past the billboard`() {
        show(englishHome("harbour"))
        val side = compose.density.density.toInt() * 4
        val rest = drawn()
        // The page's two sides, beside the billboard: a dark tint, brighter at the end side.
        val start = rest.getPixel(side, px(200))
        val end = rest.getPixel(rest.width - side, px(200))
        assertTrue("the start side is tinted and dark", Color(start).luminance() in 0.002f..0.02f)
        assertTrue("the end side is brighter and still dark", Color(end).luminance() in 0.02f..0.05f)
        rest.recycle()
        drag(-640)
        val past = drawn()
        // Between the header and the bar, in the 12 dp beside the rows, where only the page shows.
        for (y in listOf(150, 300, 450, 600)) {
            assertEquals("the page's own colour at $y dp", Back.toArgb(), past.getPixel(past.width / 80, px(y)))
        }
        assertEquals("and the header's", Back.toArgb(), past.getPixel(past.width / 2, px(30)))
        past.recycle()
    }

    @Test
    fun `no artwork lights the page up`() {
        val ink = Color(0xFFBFBFBE).luminance()
        val loud = listOf(Color.White, Color.Yellow, Color.Cyan, Color.Red, Color.Green, Color.Blue, Color(0xFF01C38D), Color(0xFFFFE9A8), Color(0xFF1A2A55))
        for (colour in loud) {
            for (side in ambientSides(colour).toList()) {
                val chip = Color.White.copy(alpha = 0.10f).compositeOver(side)
                val contrast = (ink + 0.05f) / (chip.luminance() + 0.05f)
                assertTrue("a chip's word reads at $contrast to 1 on $side, from $colour", contrast >= 4.5f)
            }
        }
        assertEquals(Color.Black, ambient(Color.Black, 0.04f))
    }

    @Test
    fun `same hero pixels yield exact shared ambient tint sides`() {
        fun bytes(vararg values: Int) = ByteArray(values.size) { values[it].toByte() }
        fun hex(c: Color): String {
            val argb = c.toArgb()
            return String.format("#%02x%02x%02x", (argb ushr 16) and 0xFF, (argb ushr 8) and 0xFF, argb and 0xFF)
        }
        val warm = bytes(210, 120, 45, 255, 180, 90, 30, 255, 30, 35, 50, 255, 200, 110, 40, 255)
        val harbour = bytes(24, 118, 162, 255, 32, 134, 178, 255, 15, 24, 34, 255, 20, 90, 130, 255)
        val grey = bytes(120, 120, 120, 255, 40, 40, 40, 255, 80, 80, 80, 255, 80, 80, 80, 255)
        val black = bytes(0, 0, 0, 255, 0, 0, 0, 255)

        val (ws, we) = ambientSides(pickHeroColor(warm))
        assertEquals("#25190f", hex(ws))
        assertEquals("#493424", hex(we))

        val (hs, he) = ambientSides(pickHeroColor(harbour))
        assertEquals("#0f1d24", hex(hs))
        assertEquals("#243b47", hex(he))

        val (gs, ge) = ambientSides(pickHeroColor(grey))
        assertEquals("#1b1b1b", hex(gs))
        assertEquals("#383838", hex(ge))

        val (bs, be) = ambientSides(pickHeroColor(black))
        assertEquals("#000000", hex(bs))
        assertEquals("#000000", hex(be))
    }

    @Test
    fun `the bar floats and the last row still clears it`() {
        val seen = englishHome()
        val search = seen.words.getValue("nav.search")
        show(seen)
        val ferry = box("Night Ferry", described = true)
        assertTrue("the page runs on behind the bar: ${ferry.bottom} past ${box(search).top}", ferry.bottom > box(search).top)
        repeat(4) { drag(-400) }
        val last = compose.onAllNodesWithContentDescription("Viaduct").fetchSemanticsNodes().maxOf { it.boundsInRoot.bottom }
        assertTrue("the last row ends at $last, above the bar at ${box(search).top}", last < box(search).top)
        save("home-foot-en-411x914.png")
    }

    @Test
    fun `home over a bright picture`() {
        show(englishHome("harbour"))
        save("home-rest-bright-art-en-411x914.png")
        // The mark is drawn from the app's own art, at the start of the bar and nowhere else.
        val picture = drawn()
        assertTrue("the brand's mark is there", colour(picture, px(8)..px(48), px(28)..px(72)) > 150)
        picture.recycle()
    }

    @Test
    fun `home in arabic`() {
        Speaking.digits = "arab"
        Speaking.code = "ar"
        show(arabicHome())
        nothingSilent()
        save("home-rest-ar-rtl-411x914.png")
        val picture = drawn()
        assertTrue("the brand's mark is at the right", colour(picture, picture.width - px(48)..picture.width - px(8), px(28)..px(72)) > 150)
        picture.recycle()
        assertTrue("the bell's count is in the language's digits", compose.onAllNodesWithText("١", useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty())
    }
}
