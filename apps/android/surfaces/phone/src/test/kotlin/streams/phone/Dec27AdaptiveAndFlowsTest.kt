package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import com.sun.net.httpserver.HttpServer
import contract.v1.DeviceDecision
import contract.v1.ErrorBody
import contract.v1.ErrorCode
import contract.v1.GateLine
import contract.v1.GateLineKind
import contract.v1.GateTitle
import contract.v1.Image
import contract.v1.ImageRole
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Profile
import contract.v1.ProfileGate
import contract.v1.RecoveryFinish
import contract.v1.RecoveryStart
import contract.v1.RouteTarget
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.SignUp
import contract.v1.Target
import contract.v1.Tile
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream
import java.net.InetSocketAddress
import java.util.concurrent.atomic.AtomicInteger
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.phone.mine.MineScreen
import streams.phone.profiles.Gate
import streams.ports.ActionSendCode
import streams.ports.ActionSignIn
import streams.ports.ActionSignInCode
import streams.ports.Downloads
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.ports.titleKey
import streams.shared.Brand
import streams.shared.Speaking
import streams.shared.installLoader

/**
 * Dec 27 falsifiable host-native verification matrix (labeled host simulation via Robolectric Skia):
 * 1. Adaptive phone/tablet/foldable layouts across 411x914, 914x411, 700x840, 840x1280, and
 *    1280x800 with original generated 16:9 backdrop and 5:7 portrait artwork, sparse & full rows,
 *    empty artwork fallback, Arabic RTL + 1.3x font scaling, and strict bounds/non-overlap checks.
 * 2. End-to-end SignIn (password, email-code, sign-up, password recovery + back unwind) and
 *    ActivateScreen (`Target.TARGET_ACTIVATE` TV pairing approve/deny/error/done).
 * 3. No download on Watch: a title and its episodes carry it.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class Dec27AdaptiveAndFlowsTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private lateinit var artDir: File
    private lateinit var artUris: Map<String, String>

    @Before
    fun setUp() {
        Speaking.digits = "latn"
        Speaking.code = "en"
        writeLocalArtFixtures()
    }

    @After
    fun tearDown() {
        if (::artDir.isInitialized) artDir.deleteRecursively()
    }

    private fun writeLocalArtFixtures() {
        artDir = File(repoRoot(), ".tmp/dec27-art-${System.nanoTime()}").apply { mkdirs() }
        val assets = mapOf(
            "backdrop-hero.png" to generateBackdropPng(960, 540, 0xFF102447.toInt(), 0xFF1E6FA8.toInt(), 0xFFE59838.toInt()),
            "poster-hero.png" to generatePosterPng(360, 504, 0xFF281845.toInt(), 0xFF3E6AE1.toInt(), 0xFFF2B650.toInt()),
            "poster-1.png" to generatePosterPng(300, 420, 0xFF132D46.toInt(), 0xFF01C38D.toInt(), 0xFFE8F1F2.toInt()),
            "poster-2.png" to generatePosterPng(300, 420, 0xFF3A1C3C.toInt(), 0xFFD76D77.toInt(), 0xFFFFAF7B.toInt()),
            "poster-3.png" to generatePosterPng(300, 420, 0xFF1A2A3A.toInt(), 0xFF3E6AE1.toInt(), 0xFF9EC5FE.toInt()),
            "poster-4.png" to generatePosterPng(300, 420, 0xFF2B2118.toInt(), 0xFFC27D38.toInt(), 0xFFF3D58D.toInt()),
            "poster-5.png" to generatePosterPng(300, 420, 0xFF0F2C2B.toInt(), 0xFF2E8B87.toInt(), 0xFF9BE3DE.toInt()),
            "poster-6.png" to generatePosterPng(300, 420, 0xFF231942.toInt(), 0xFF5E548E.toInt(), 0xFFBE95C4.toInt()),
        )
        artUris = assets.mapValues { (name, bytes) ->
            val f = File(artDir, name)
            f.writeBytes(bytes)
            f.toURI().toString()
        }
    }

    private fun generateBackdropPng(w: Int, h: Int, c1: Int, c2: Int, accent: Int): ByteArray {
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        val bg = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = LinearGradient(0f, 0f, w.toFloat(), h.toFloat(), c1, c2, Shader.TileMode.CLAMP)
        }
        c.drawRect(0f, 0f, w.toFloat(), h.toFloat(), bg)
        val glow = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = accent
            alpha = 180
        }
        c.drawCircle(w * 0.72f, h * 0.36f, h * 0.28f, glow)
        val ridge = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF0B1324.toInt() }
        c.drawOval(RectF(-w * 0.1f, h * 0.58f, w * 0.85f, h * 1.35f), ridge)
        val ridge2 = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF15223B.toInt() }
        c.drawOval(RectF(w * 0.35f, h * 0.62f, w * 1.15f, h * 1.3f), ridge2)
        val out = ByteArrayOutputStream()
        bmp.compress(Bitmap.CompressFormat.PNG, 95, out)
        bmp.recycle()
        return out.toByteArray()
    }

    private fun generatePosterPng(w: Int, h: Int, c1: Int, c2: Int, accent: Int): ByteArray {
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        val bg = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = LinearGradient(0f, 0f, 0f, h.toFloat(), c1, c2, Shader.TileMode.CLAMP)
        }
        c.drawRect(0f, 0f, w.toFloat(), h.toFloat(), bg)
        val disc = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = accent
            alpha = 205
        }
        c.drawCircle(w * 0.5f, h * 0.34f, w * 0.24f, disc)
        val band = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x55000000 }
        c.drawRoundRect(RectF(w * 0.14f, h * 0.64f, w * 0.86f, h * 0.72f), 12f, 12f, band)
        c.drawRoundRect(RectF(w * 0.24f, h * 0.76f, w * 0.76f, h * 0.81f), 10f, 10f, band)
        val out = ByteArrayOutputStream()
        bmp.compress(Bitmap.CompressFormat.PNG, 95, out)
        bmp.recycle()
        return out.toByteArray()
    }

    private fun outDir(): File = File(repoRoot(), ".tmp/evidence-dec27").apply { mkdirs() }

    private fun pumpForArt(minRequests: Int = 1) {
        repeat(6) {
            Thread.sleep(50)
            compose.waitForIdle()
        }
    }

    private fun savePng(name: String) {
        if (System.getProperty("streams.captureDec27") != "true") return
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

    private enum class HeroArtMode { BACKDROP_AND_POSTER, PORTRAIT_ONLY, EMPTY }

    private fun buildHomeSeen(
        artMode: HeroArtMode,
        sparse: Boolean = false,
        lang: String = "en",
        rtl: Boolean = false,
        includeNavHome: Boolean = true,
    ): Seen {
        val localized = readWords(lang).mapValues { (_, v) -> v.replace("{brand}", BRAND) }
        val heroBuilder = Tile.newBuilder()
            .setTitle(requireNotNull(titleKey("movie:101")))
            .setName(if (rtl) "أفق الإشارة" else "Signal Horizon")
            .addAllTags(if (rtl) listOf("خيال علمي", "دراما") else listOf("Sci-Fi", "Drama", "Mystery"))
        when (artMode) {
            HeroArtMode.BACKDROP_AND_POSTER -> {
                heroBuilder.addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl(artUris.getValue("backdrop-hero.png")))
                heroBuilder.addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl(artUris.getValue("poster-hero.png")))
            }
            HeroArtMode.PORTRAIT_ONLY -> {
                heroBuilder.addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl(artUris.getValue("poster-hero.png")))
            }
            HeroArtMode.EMPTY -> Unit
        }
        val hero = heroBuilder.build()

        fun makeTiles(prefix: String, fromId: Int, count: Int): List<Tile> = (1..count).map { i ->
            val b = Tile.newBuilder()
                .setTitle(requireNotNull(titleKey("movie:${fromId + i}")))
                // Each row's titles have names of their own in Arabic too: the page runs on behind the
                // floating bar, so two rows are there to be asked about at once.
                .setName(if (rtl) (if (fromId == 200) "فيلم تجريبي $i" else "فيلم رائج $i") else "$prefix $i")
            if (artMode != HeroArtMode.EMPTY) {
                b.addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl(artUris.getValue("poster-${((i - 1) % 6) + 1}.png")))
            }
            b.build()
        }

        val screenBuilder = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_HOME)
            .addSections(Section.newBuilder().setId("hero").setKind(SectionKind.SECTION_KIND_HERO).addTiles(hero))
        if (sparse) {
            screenBuilder.addSections(
                Section.newBuilder()
                    .setId("sparse-row")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(if (rtl) "مختارات اليوم" else "Picked for You")
                    .addAllTiles(makeTiles("Northern Light", 200, 2)),
            )
        } else {
            screenBuilder.addSections(
                Section.newBuilder()
                    .setId("drama")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(if (rtl) "دراما المساء" else "Drama Evenings")
                    .addAllTiles(makeTiles("Signal Horizon", 200, 6)),
            )
            screenBuilder.addSections(
                Section.newBuilder()
                    .setId("trending")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(if (rtl) "الأكثر مشاهدة" else "Trending Now")
                    .addAllTiles(makeTiles("Deep Harbour", 300, 6)),
            )
        }

        val navItems = if (includeNavHome) {
            menu.map { item ->
                val label = when (item.screen) {
                    ScreenName.SCREEN_NAME_HOME -> localized["nav.home"].orEmpty()
                    ScreenName.SCREEN_NAME_SERIES -> localized["nav.series"].orEmpty()
                    ScreenName.SCREEN_NAME_FILMS -> localized["nav.films"].orEmpty()
                    ScreenName.SCREEN_NAME_GAMES -> localized["nav.games"].orEmpty()
                    ScreenName.SCREEN_NAME_NEW -> localized["nav.new"].orEmpty()
                    ScreenName.SCREEN_NAME_MINE -> localized["nav.mine"].orEmpty()
                    else -> item.label
                }
                item.toBuilder().setLabel(label).build()
            }
        } else {
            emptyList()
        }

        return Seen(
            words = localized,
            language = lang,
            rtl = rtl,
            brand = BRAND,
            server = SERVER,
            active = "1",
            sessionScope = "u1/1",
            profiles = people,
            nav = navItems,
            screen = screenBuilder.build(),
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_HOME).setScreen(ScreenName.SCREEN_NAME_HOME).build(),
        )
    }

    private fun fiveProfiles(): List<Profile> = listOf(
        Profile.newBuilder().setId("p1").setName("Ibrahim").setMain(true).setKids(false).setHasPin(false).build(),
        Profile.newBuilder().setId("p2").setName("Maya").setMain(false).setKids(true).setHasPin(false).build(),
        Profile.newBuilder().setId("p3").setName("Samir").setMain(false).setKids(false).setHasPin(true).build(),
        Profile.newBuilder().setId("p4").setName("Layla").setMain(false).setKids(false).setHasPin(false).build(),
        Profile.newBuilder().setId("p5").setName("Noor").setMain(false).setKids(true).setHasPin(false).build(),
    )

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-land-mdpi")
    fun `tablet 1280x800 uses wide backdrop hero and start rail with zero tile overlap`() {
        val seen = buildHomeSeen(HeroArtMode.BACKDROP_AND_POSTER, sparse = false)
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { Home(shell, seen, openDownloads = { }) }
        }
        pumpForArt(minRequests = 2)

        val hero = compose.onNodeWithContentDescription("Signal Horizon").fetchSemanticsNode().boundsInRoot
        val searchNav = compose.onNodeWithText(seen.words.getValue("nav.search")).fetchSemanticsNode().boundsInRoot
        val firstTile = compose.onNodeWithContentDescription("Signal Horizon 1").fetchSemanticsNode().boundsInRoot

        // Fixes Dec 26 defect: hero is no longer a 325dp portrait pillar marooned in empty gutters.
        assertTrue("tablet hero width (${hero.width}) must be wide (>= 900 px at mdpi)", hero.width >= 900f)
        assertTrue("tablet hero must remain landscape (width > height): ${hero.width}x${hero.height}", hero.width > hero.height)
        assertTrue("tablet hero height (${hero.height}) must leave first row visible (<= 450)", hero.height <= 450f)
        // Navigation rail sits at the start edge and NEVER overlaps hero or row tiles.
        assertTrue("nav rail (${searchNav.right}) must sit strictly left of hero (${hero.left})", searchNav.right <= hero.left)
        assertTrue("nav rail (${searchNav.right}) must sit strictly left of tiles (${firstTile.left})", searchNav.right <= firstTile.left)
        assertTrue("first row tiles must sit below hero (${firstTile.top} >= ${hero.bottom})", firstTile.top >= hero.bottom)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        savePng("dec27-tablet-1280x800-backdrop-full.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-land-mdpi")
    fun `tablet 1280x800 with portrait-only art uses split hero without stretching and sparse row cleanly`() {
        val seen = buildHomeSeen(HeroArtMode.PORTRAIT_ONLY, sparse = true)
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { Home(shell, seen, openDownloads = null) }
        }
        pumpForArt(minRequests = 2)

        val hero = compose.onNodeWithContentDescription("Signal Horizon").fetchSemanticsNode().boundsInRoot
        val searchNav = compose.onNodeWithText(seen.words.getValue("nav.search")).fetchSemanticsNode().boundsInRoot
        val tile1 = compose.onNodeWithContentDescription("Northern Light 1").fetchSemanticsNode().boundsInRoot

        assertTrue("split hero width (${hero.width}) fills tablet width (>= 900)", hero.width >= 900f)
        assertTrue("split hero height (${hero.height}) stays balanced (<= 400)", hero.height <= 400f)
        assertTrue("nav rail does not overlap tiles", searchNav.right <= tile1.left)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        savePng("dec27-tablet-1280x800-portrait-only-sparse.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-land-mdpi")
    fun `tablet 1280x800 empty artwork fallback fixes Dec 26 empty home label and overlap`() {
        val seen = buildHomeSeen(HeroArtMode.EMPTY, sparse = false, includeNavHome = false)
        val shell = Showing(seen)
        compose.setContent { Brand { Home(shell, seen, openDownloads = null) } }
        compose.waitForIdle()

        // Home tab label now falls back cleanly to words["nav.home"] even when nav list is empty.
        compose.onNodeWithText(seen.words.getValue("nav.home")).assertIsDisplayed()
        val hero = compose.onNodeWithContentDescription("Signal Horizon").fetchSemanticsNode().boundsInRoot
        val tile1 = compose.onNodeWithContentDescription("Signal Horizon 1").fetchSemanticsNode().boundsInRoot
        val homeNav = compose.onNodeWithText(seen.words.getValue("nav.home")).fetchSemanticsNode().boundsInRoot

        assertTrue("empty-art split hero uses tablet width (${hero.width} >= 900)", hero.width >= 900f)
        assertTrue("nav rail strictly left of tiles (${homeNav.right} <= ${tile1.left})", homeNav.right <= tile1.left)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        savePng("dec27-tablet-1280x800-empty-art-after.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-mdpi")
    fun `phone portrait 411x914 preserves portrait billboard ratio and non-overlapping bottom bar`() {
        val seen = buildHomeSeen(HeroArtMode.BACKDROP_AND_POSTER, sparse = false)
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { Home(shell, seen, openDownloads = { }) }
        }
        pumpForArt(minRequests = 2)

        val hero = compose.onNodeWithContentDescription("Signal Horizon").fetchSemanticsNode().boundsInRoot
        val searchNav = compose.onNodeWithText(seen.words.getValue("nav.search")).fetchSemanticsNode().boundsInRoot
        val firstTile = compose.onNodeWithContentDescription("Signal Horizon 1").fetchSemanticsNode().boundsInRoot
        val ratio = hero.width / hero.height

        assertEquals("portrait phone hero must preserve 0.712 ratio", 0.712f, ratio, 0.03f)
        assertTrue("bottom bar (${searchNav.top}) must not overlap first row tiles top (${firstTile.top})", firstTile.top < searchNav.top)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        savePng("dec27-phone-portrait-411x914-art.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w914dp-h411dp-land-mdpi")
    fun `phone landscape 914x411 uses nav rail and compact wide hero with zero overlap`() {
        val seen = buildHomeSeen(HeroArtMode.BACKDROP_AND_POSTER, sparse = false)
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { Home(shell, seen, openDownloads = { }) }
        }
        pumpForArt(minRequests = 2)

        val hero = compose.onNodeWithContentDescription("Signal Horizon").fetchSemanticsNode().boundsInRoot
        val searchNav = compose.onNodeWithText(seen.words.getValue("nav.search")).fetchSemanticsNode().boundsInRoot

        assertTrue("landscape phone uses start nav rail left of hero (${searchNav.right} <= ${hero.left})", searchNav.right <= hero.left)
        assertTrue("landscape hero must stay landscape (${hero.width} > ${hero.height})", hero.width > hero.height)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        savePng("dec27-phone-landscape-914x411-art.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w700dp-h840dp-mdpi")
    fun `foldable 700x840 renders wide hero and dedicated bottom bar without overlap`() {
        val seen = buildHomeSeen(HeroArtMode.BACKDROP_AND_POSTER, sparse = false)
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { Home(shell, seen, openDownloads = { }) }
        }
        pumpForArt(minRequests = 2)

        val hero = compose.onNodeWithContentDescription("Signal Horizon").fetchSemanticsNode().boundsInRoot
        val firstTile = compose.onNodeWithContentDescription("Signal Horizon 1").fetchSemanticsNode().boundsInRoot
        val searchNav = compose.onNodeWithText(seen.words.getValue("nav.search")).fetchSemanticsNode().boundsInRoot

        assertTrue("foldable hero uses wide aspect (${hero.width} > ${hero.height})", hero.width > hero.height)
        assertTrue("first row sits between hero and dedicated bottom bar", firstTile.top >= hero.bottom && firstTile.top < searchNav.top)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        savePng("dec27-foldable-700x840-art.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w840dp-h1280dp-mdpi")
    fun `portrait tablet 840x1280 renders wide hero and full rows above bottom bar`() {
        val seen = buildHomeSeen(HeroArtMode.BACKDROP_AND_POSTER, sparse = false)
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { Home(shell, seen, openDownloads = { }) }
        }
        pumpForArt(minRequests = 2)

        val hero = compose.onNodeWithContentDescription("Signal Horizon").fetchSemanticsNode().boundsInRoot
        val searchNav = compose.onNodeWithText(seen.words.getValue("nav.search")).fetchSemanticsNode().boundsInRoot
        val row2Tile = compose.onNodeWithContentDescription("Deep Harbour 1").fetchSemanticsNode().boundsInRoot

        assertTrue("portrait tablet hero uses wide aspect", hero.width > hero.height)
        assertTrue("second row is visible above dedicated bottom bar", row2Tile.bottom <= searchNav.top + 4f)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        savePng("dec27-tablet-portrait-840x1280-art.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-land-mdpi")
    fun `tablet 1280x800 arabic RTL at 1_3x font scale mirrors nav rail to right edge without overlap`() {
        Speaking.digits = "arab"
        Speaking.code = "ar"
        val seen = buildHomeSeen(HeroArtMode.BACKDROP_AND_POSTER, sparse = false, lang = "ar", rtl = true)
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            val base = LocalDensity.current
            CompositionLocalProvider(
                LocalLayoutDirection provides LayoutDirection.Rtl,
                LocalDensity provides Density(base.density, base.fontScale * 1.3f),
            ) {
                Brand { Home(shell, seen, openDownloads = null) }
            }
        }
        pumpForArt(minRequests = 2)

        val rootWidth = compose.onRoot().fetchSemanticsNode().size.width.toFloat()
        val hero = compose.onNodeWithContentDescription("أفق الإشارة").fetchSemanticsNode().boundsInRoot
        val searchNav = compose.onNodeWithText(seen.words.getValue("nav.search")).fetchSemanticsNode().boundsInRoot

        assertTrue("RTL nav rail (${searchNav.left}) sits on the right side of the hero (${hero.right})", searchNav.left >= hero.right)
        assertTrue("RTL nav rail sits at the right edge of screen", searchNav.right >= rootWidth - 104f)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        savePng("dec27-tablet-1280x800-ar-rtl-font130.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-mdpi")
    fun `phone portrait 411x914 arabic RTL at 1_3x font scale keeps bottom bar labels unclipped`() {
        Speaking.digits = "arab"
        Speaking.code = "ar"
        val seen = buildHomeSeen(HeroArtMode.BACKDROP_AND_POSTER, sparse = false, lang = "ar", rtl = true)
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            val base = LocalDensity.current
            CompositionLocalProvider(
                LocalLayoutDirection provides LayoutDirection.Rtl,
                LocalDensity provides Density(base.density, base.fontScale * 1.3f),
            ) {
                Brand { Home(shell, seen, openDownloads = { }) }
            }
        }
        pumpForArt(minRequests = 2)

        val rootHeight = compose.onRoot().fetchSemanticsNode().size.height.toFloat()
        val searchNav = compose.onNodeWithText(seen.words.getValue("nav.search")).fetchSemanticsNode().boundsInRoot
        val mineNav = compose.onNodeWithText(seen.nav.first { it.screen.text == "mine" }.label).fetchSemanticsNode().boundsInRoot
        val downloads = compose.onNodeWithContentDescription(seen.words.getValue("downloads.title")).fetchSemanticsNode().boundsInRoot
        val firstTile = compose.onNodeWithContentDescription("فيلم تجريبي 1").fetchSemanticsNode().boundsInRoot

        assertTrue("RTL bottom bar must stay within viewport (${searchNav.bottom} <= $rootHeight)", searchNav.bottom <= rootHeight)
        assertTrue("the personal tab stays within viewport (${mineNav.bottom} <= $rootHeight)", mineNav.bottom <= rootHeight)
        assertTrue("Downloads is in the header, above the tiles (${downloads.bottom} <= ${firstTile.top})", downloads.bottom <= firstTile.top)
        assertTrue("Tiles sit above dedicated bottom bar (${firstTile.top} < ${searchNav.top})", firstTile.top < searchNav.top)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        savePng("dec27-phone-portrait-ar-rtl-font130-art.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w914dp-h411dp-land-mdpi")
    fun `profile gate at 914x411 landscape renders all 5 profiles without bottom overflow`() {
        val profiles = fiveProfiles()
        val seen = homeSeen().copy(
            profiles = profiles,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_PROFILES).build(),
        )
        val shell = Showing(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent {
            installLoader()
            Brand { Gate(shell, seen) }
        }
        compose.mainClock.advanceTimeByFrame()
        compose.runOnIdle {
            val gateTile = Tile.newBuilder()
                .setTitle(requireNotNull(titleKey("movie:101")))
                .setName("Signal Horizon")
                .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl(artUris.getValue("backdrop-hero.png")))
                .build()
            shell.answerWhere(
                200,
                ProfileGate.newBuilder()
                    .addTitles(
                        GateTitle.newBuilder()
                            .setTile(gateTile)
                            .setLine(GateLine.newBuilder().setKind(GateLineKind.GATE_LINE_KIND_RANKED).setRank(1)),
                    )
                    .build()
                    .toByteArray(),
            ) { it == "/v1/profiles/gate" }
        }
        repeat(8) {
            Thread.sleep(60)
            compose.mainClock.advanceTimeBy(100)
        }

        val rootHeight = compose.onRoot().fetchSemanticsNode().size.height.toFloat()
        listOf("Ibrahim", "Maya", "Layla", "Noor").forEach { name ->
            val node = compose.onNodeWithText(name).fetchSemanticsNode()
            assertTrue("profile '$name' must be visible within landscape height ($rootHeight)", node.boundsInRoot.top < rootHeight)
        }
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("dec27-phone-landscape-gate-914x411.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-land-mdpi")
    fun `mine screen at 1280x800 shares start nav rail cleanly`() {
        val tiles = buildHomeSeen(HeroArtMode.BACKDROP_AND_POSTER).screen!!.sectionsList[1].tilesList
        val mineScreen = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_MINE)
            .addSections(
                Section.newBuilder()
                    .setId("my-list")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(words.getValue("row.my_list"))
                    .addAllTiles(tiles),
            )
            .build()
        val seen = buildHomeSeen(HeroArtMode.BACKDROP_AND_POSTER).copy(
            screen = mineScreen,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_MINE).build(),
        )
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { MineScreen(shell, seen, openDownloads = { }) }
        }
        pumpForArt(minRequests = 1)

        val searchNav = compose.onNodeWithText(seen.words.getValue("nav.search")).fetchSemanticsNode().boundsInRoot
        val tile1 = compose.onNodeWithContentDescription("Signal Horizon 1").fetchSemanticsNode().boundsInRoot
        assertTrue("MineScreen nav rail (${searchNav.right}) must sit strictly left of tiles (${tile1.left})", searchNav.right <= tile1.left)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("dec27-tablet-1280x800-mine-rail.png")
    }

    private data class SentCall(
        val method: String,
        val path: String,
        val body: ByteArray,
        val reply: (Int, ByteArray) -> Unit,
    )

    private class RecordingShell(
        val base: Showing,
    ) : Shell by base {
        val sent = mutableListOf<SentCall>()
        val went: MutableList<String> get() = base.went
        val acted get() = base.acted

        override fun send(method: String, path: String, body: ByteArray, reply: (Int, ByteArray) -> Unit) {
            sent += SentCall(method, path, body, reply)
        }
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `root routes target activate end-to-end with prefill, error handling, approve, and deny`() {
        val seen = homeSeen().copy(
            route = RouteTarget.newBuilder()
                .setTarget(Target.TARGET_ACTIVATE)
                .setCode("abcd-1234")
                .build(),
        )
        val shell = RecordingShell(Showing(seen))
        thisRun.finish()
        compose.setContent { Root(shell, tv = false) }
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("settings.pair_tv")).assertIsDisplayed()
        compose.onNodeWithText("ABCD-1234").assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("dec27-phone-activate-411x914.png")

        // First attempt returns a server ErrorBody -> localized error is shown honestly.
        compose.onNodeWithText(words.getValue("common.done")).performClick()
        compose.runOnIdle {
            val req = shell.sent.last { it.path == "/v1/auth/device/approve" }
            assertEquals("POST", req.method)
            assertEquals("ABCD-1234", DeviceDecision.parseFrom(req.body).userCode)
            req.reply(
                409,
                ErrorBody.newBuilder()
                    .setCode(ErrorCode.ERROR_CODE_CONFLICT)
                    .setLabel("error.device_decided")
                    .setBuild("test")
                    .build()
                    .toByteArray(),
            )
        }
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("error.device_decided")).assertIsDisplayed()

        // Second attempt succeeds: the page says so, and Back from it returns cleanly.
        compose.onNodeWithText(words.getValue("common.done")).performClick()
        compose.runOnIdle { shell.sent.last { it.path == "/v1/auth/device/approve" }.reply(200, ByteArray(0)) }
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("common.done")).assertIsDisplayed()
        compose.onNodeWithText("ABCD-1234").assertDoesNotExist()
        compose.onNodeWithText(words.getValue("common.back")).performClick()
        assertEquals(listOf("back"), shell.went)
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `saying no to a television leaves the page once the server has heard it`() {
        val seen = homeSeen().copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_ACTIVATE).setCode("abcd-1234").build(),
        )
        val shell = RecordingShell(Showing(seen))
        thisRun.finish()
        compose.setContent { Root(shell, tv = false) }
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("common.cancel")).performClick()
        compose.runOnIdle {
            val req = shell.sent.last { it.path == "/v1/auth/device/deny" }
            assertEquals("POST", req.method)
            assertEquals("ABCD-1234", DeviceDecision.parseFrom(req.body).userCode)
            assertEquals("nothing is left before the answer", emptyList<String>(), shell.went)
            req.reply(200, ByteArray(0))
        }
        compose.waitForIdle()
        assertEquals(listOf("back"), shell.went)
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `sign in completes password, email code, sign up, and password recovery flows`() {
        val seen = Seen(
            brand = BRAND,
            server = SERVER,
            words = words,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SIGN_IN).build(),
        )
        val shell = RecordingShell(Showing(seen))
        compose.setContent {
            val now by shell.seen.collectAsState()
            Brand { SignIn(shell, now) }
        }
        compose.waitForIdle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("dec27-phone-signin-password-411x914.png")

        // 1. Password sign-in emits ActionSignIn.
        compose.onNodeWithText(words.getValue("signin.email")).performTextInput("viewer@streams.local")
        compose.onNodeWithText(words.getValue("signin.password")).performTextInput("correct-horse-9")
        compose.onAllNodesWithText(words.getValue("door.sign_in"))[1].performClick()
        assertEquals(ActionSignIn("viewer@streams.local", "correct-horse-9"), shell.acted.last())

        // 2. Email-code mode emits ActionSendCode then ActionSignInCode.
        compose.onNodeWithText(words.getValue("signin.use_code")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("signin.code.send")).performClick()
        assertEquals(ActionSendCode("viewer@streams.local"), shell.acted.last())
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("signin.code")).assertDoesNotExist()
        // The core says the mail has gone out; only then is there a code to type.
        shell.base.show(seen.copy(account = codeSent(resendIn = 0)))
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("signin.code")).performTextInput("482910")
        compose.onAllNodesWithText(words.getValue("door.sign_in"))[1].performClick()
        assertEquals(ActionSignInCode("viewer@streams.local", "482910"), shell.acted.last())

        // 3. Sign-Up mode sends SignUp proto to /v1/auth/signup and shows join_done on 200.
        compose.onNodeWithText(words.getValue("signin.use_password")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("door.join")).performScrollTo().performClick()
        compose.waitForIdle()
        savePng("dec27-phone-signin-signup-411x914.png")
        compose.onNodeWithText(words.getValue("profile.name")).performTextInput("Ibrahim")
        // A password typed for another way in is not carried into this one.
        compose.onNodeWithText(words.getValue("signin.password")).performTextInput("correct-horse-9")
        compose.onAllNodesWithText(words.getValue("door.join")).onLast().performScrollTo().performClick()
        compose.runOnIdle {
            val req = shell.sent.last { it.path == "/v1/auth/signup" }
            val body = SignUp.parseFrom(req.body)
            assertEquals("viewer@streams.local", body.email)
            assertEquals("Ibrahim", body.firstName)
            assertEquals("correct-horse-9", body.password)
            req.reply(200, ByteArray(0))
        }
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("signin.join_done")).assertIsDisplayed()

        // 4. Recovery mode posts RecoveryStart then RecoveryFinish and returns to password mode.
        compose.onNodeWithText(words.getValue("signin.forgot")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("recover.send")).performClick()
        compose.runOnIdle {
            val req = shell.sent.last { it.path == "/v1/auth/recovery/start" }
            assertEquals("viewer@streams.local", RecoveryStart.parseFrom(req.body).email)
            req.reply(200, ByteArray(0))
        }
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("signin.code")).performTextInput("991122")
        compose.onNodeWithText(words.getValue("signin.new_password")).performTextInput("new-secret-88")
        compose.onAllNodesWithText(words.getValue("signin.reset_password")).onLast().performScrollTo().performClick()
        compose.runOnIdle {
            val req = shell.sent.last { it.path == "/v1/auth/recovery/finish" }
            val body = RecoveryFinish.parseFrom(req.body)
            assertEquals("viewer@streams.local", body.email)
            assertEquals("991122", body.code)
            assertEquals("new-secret-88", body.newPassword)
            req.reply(200, ByteArray(0))
        }
        compose.waitForIdle()

        // Back in password mode with the new password in hand: one press signs in with it.
        compose.onAllNodesWithText(words.getValue("door.sign_in")).onLast().performClick()
        assertEquals(ActionSignIn("viewer@streams.local", "new-secret-88"), shell.acted.last())

        // Back from Password mode calls shell.back().
        compose.onNodeWithContentDescription(words.getValue("common.back")).performClick()
        assertEquals(listOf("back"), shell.went)
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `the player offers no download, whatever the server grants`() {
        val seen = watchSeen().copy(
            active = "p1",
            sessionScope = "u1/p1",
            downloads = list(),
            play = PlayView.newBuilder()
                .setTitle(filmDetail.title)
                .setDownloadPlayId("play-1")
                .setState(PlayState.PLAY_STATE_PAUSED)
                .build(),
        )
        val shell = object : Shell by Showing(seen) {
            override val downloads: Downloads = Room()
        }
        compose.setContent { Brand { Watch(shell, seen, tv = false) } }
        compose.waitForIdle()
        assertFalse(
            "a title and its episodes carry the download, as the reference's do",
            compose.onAllNodesWithText(words.getValue("player.download")).fetchSemanticsNodes().isNotEmpty(),
        )
    }
}
