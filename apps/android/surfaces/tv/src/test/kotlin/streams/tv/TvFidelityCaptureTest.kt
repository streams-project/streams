package streams.tv

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import android.graphics.Typeface
import android.view.KeyEvent
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import coil3.ImageLoader
import coil3.SingletonImageLoader
import coil3.Uri
import coil3.asImage
import coil3.decode.DataSource
import coil3.fetch.Fetcher
import coil3.fetch.ImageFetchResult
import contract.v1.Account
import contract.v1.AgeMark
import contract.v1.AgeTone
import contract.v1.Badge
import contract.v1.BadgeKind
import contract.v1.CalendarDay
import contract.v1.DeviceSignInView
import contract.v1.DeviceSignInState
import contract.v1.Episode
import contract.v1.EpisodeRef
import contract.v1.Image
import contract.v1.ImageRole
import contract.v1.NoticeItem
import contract.v1.NoticeKind
import contract.v1.Notifications
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Profile
import contract.v1.PublicTitles
import contract.v1.Rating
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Season
import contract.v1.SeasonSummary
import contract.v1.SectionKind
import contract.v1.Suggestions
import contract.v1.Target
import contract.v1.Tile
import contract.v1.TitleDetail
import contract.v1.Track
import java.io.File
import java.io.FileOutputStream
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.Painted
import streams.ports.Picture
import streams.ports.Pictures
import streams.ports.Reel
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.Stop
import streams.ports.Want
import streams.shared.Back
import streams.shared.Brand
import streams.shared.BrandFont
import streams.shared.Speaking

/** The name in the pictures. The product's own is stated in `brand.json` alone. */
private const val BRAND = "Bramble"

/**
 * Renders every Android TV screen and state with synthetic test artwork and writes PNG captures
 * when `-Dstreams.captureFidelity=true` and `-Dstreams.captureDir=<path>` are set.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class TvFidelityCaptureTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private val enBook: Map<String, String> by lazy { readWords(File(repoRoot(), "strings/en.json")).mapValues { (_, said) -> said.replace("{brand}", BRAND) } }
    private val arBook: Map<String, String> by lazy { readWords(File(repoRoot(), "strings/ar.json")).mapValues { (_, said) -> said.replace("{brand}", BRAND) } }
    private val memArt = HashMap<String, Bitmap>()

    @Before fun start() {
        Speaking.digits = "latn"
        Speaking.code = "en"
        memArt.clear()
        val markBmp = makeMark()
        SingletonImageLoader.setUnsafe { ctx ->
            ImageLoader.Builder(ctx)
                .coroutineContext(kotlinx.coroutines.Dispatchers.Main.immediate)
                .components {
                    add(Fetcher.Factory<Uri> { uri, _, _ ->
                        val url = uri.toString()
                        val bmp = memArt[url] ?: if (url.endsWith("/mark.svg")) markBmp else null
                        if (bmp != null) {
                            Fetcher { ImageFetchResult(bmp.asImage(), false, DataSource.MEMORY) }
                        } else {
                            // Never fall through to background IO / ImageDecoder under Robolectric NATIVE graphics.
                            Fetcher { null }
                        }
                    })
                }
                .build()
        }
    }

    @After fun clean() {
        Speaking.digits = "latn"
        Speaking.code = "en"
        memArt.clear()
        SingletonImageLoader.reset()
    }

    private fun captureDir(): File? {
        if (System.getProperty("streams.captureFidelity") != "true") return null
        val named = System.getProperty("streams.captureDir")?.takeIf { it.isNotBlank() }
        val dir = if (named != null) File(named) else File(repoRoot(), ".tmp/evidence-tv")
        return dir.apply { mkdirs() }
    }

    /** Same root wrapper as `Television.kt:52-76`: Brand + TelevisionType + direction, scale, and digits. */
    @Composable
    private fun TvFrame(seen: Seen, content: @Composable () -> Unit) {
        Brand {
            ProvideTextStyle(TelevisionType) {
                Box(Modifier.fillMaxSize().background(Back)) {
                    val way = if (seen.rtl) LayoutDirection.Rtl else LayoutDirection.Ltr
                    Speaking.digits = seen.words["language.digits"] ?: "latn"
                    Speaking.code = seen.language.ifEmpty { "en" }
                    val scale = seen.words["language.text_scale"]?.toFloatOrNull()?.coerceIn(0.8f, 1.4f) ?: 1f
                    val density = LocalDensity.current
                    CompositionLocalProvider(
                        LocalLayoutDirection provides way,
                        LocalDensity provides Density(density.density, density.fontScale * scale),
                        LocalTextStyle provides LocalTextStyle.current.merge(
                            TextStyle(textDirection = if (seen.rtl) TextDirection.Rtl else TextDirection.Ltr),
                        ),
                    ) {
                        content()
                    }
                }
            }
        }
    }

    private fun save(name: String) {
        val dir = captureDir() ?: return
        compose.runOnIdle {
            val view = compose.activity.window.decorView.rootView
            val bmp = Bitmap.createBitmap(
                view.width.coerceAtLeast(1),
                view.height.coerceAtLeast(1),
                Bitmap.Config.ARGB_8888,
            )
            view.draw(Canvas(bmp))
            FileOutputStream(File(dir, name)).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bmp.recycle()
        }
    }

    private fun settle() = repeat(8) {
        Thread.sleep(25)
        compose.mainClock.advanceTimeBy(100)
        org.robolectric.shadows.ShadowLooper.idleMainLooper(100, java.util.concurrent.TimeUnit.MILLISECONDS)
        compose.waitForIdle()
    }

    private fun press(code: Int) {
        compose.activity.window.decorView.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        settle()
    }

    private fun makeBackdrop(label: String, c1: Int, c2: Int): Bitmap {
        val bmp = Bitmap.createBitmap(1280, 720, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val p = Paint(Paint.ANTI_ALIAS_FLAG)
        p.shader = LinearGradient(0f, 0f, 1280f, 720f, c1, c2, Shader.TileMode.CLAMP)
        canvas.drawRect(0f, 0f, 1280f, 720f, p)
        p.shader = null
        p.color = 0x33FFFFFF
        canvas.drawCircle(920f, 300f, 240f, p)
        p.color = 0x22000000
        canvas.drawCircle(300f, 520f, 280f, p)
        return bmp
    }

    private fun makePoster(label: String, c1: Int, c2: Int): Bitmap {
        val bmp = Bitmap.createBitmap(320, 520, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val p = Paint(Paint.ANTI_ALIAS_FLAG)
        p.shader = LinearGradient(0f, 0f, 320f, 520f, c1, c2, Shader.TileMode.CLAMP)
        canvas.drawRect(0f, 0f, 320f, 520f, p)
        p.shader = null
        p.color = 0xFFFFFFFF.toInt()
        p.textSize = 36f
        p.typeface = Typeface.DEFAULT_BOLD
        p.textAlign = Paint.Align.CENTER
        canvas.drawText(label.take(12), 160f, 440f, p)
        return bmp
    }

    private fun makeLogo(label: String): Bitmap {
        val bmp = Bitmap.createBitmap(560, 140, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val p = Paint(Paint.ANTI_ALIAS_FLAG)
        p.color = 0xFFFFFFFF.toInt()
        p.typeface = Typeface.DEFAULT_BOLD
        var size = 82f
        p.textSize = size
        while (p.measureText(label) > 540f && size > 36f) {
            size -= 4f
            p.textSize = size
        }
        canvas.drawText(label, 8f, 104f, p)
        return bmp
    }

    private fun makeMark(): Bitmap {
        val bmp = Bitmap.createBitmap(128, 128, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        val p = Paint(Paint.ANTI_ALIAS_FLAG)
        p.color = 0xFF2F6BFF.toInt()
        canvas.drawRoundRect(8f, 8f, 120f, 120f, 24f, 24f, p)
        p.color = 0xFFFFFFFF.toInt()
        p.textSize = 84f
        p.typeface = Typeface.DEFAULT_BOLD
        p.textAlign = Paint.Align.CENTER
        canvas.drawText("S", 64f, 92f, p)
        return bmp
    }

    private fun writePng(name: String, bmp: Bitmap): String {
        val url = "mem://$name"
        memArt[url] = bmp
        return url
    }

    private class ArtShell(
        private val under: Watching,
        private val bitmaps: Map<String, Bitmap>,
        private val fallbackWide: Bitmap,
        private val fallbackTall: Bitmap,
        private val mark: Bitmap? = null,
    ) : Shell by under {
        override val pictures = object : Pictures {
            override fun fetch(want: Want, done: (Picture) -> Unit): Stop {
                val chosen = bitmaps[want.url]
                    ?: if (want.url.endsWith("/mark.svg") && mark != null) mark
                    else if (want.high > want.wide) fallbackTall else fallbackWide
                done(Painted(chosen))
                return Stop {}
            }

            override fun warm(want: Want, done: () -> Unit) = done()
        }
    }

    private val stubReel = object : Reel {
        override fun picture(context: Any, url: String, loop: Boolean, ready: () -> Unit, ended: () -> Unit): Any =
            View(context as Context)
        override fun play(picture: Any, on: Boolean) = Unit
        override fun release(picture: Any) = Unit
        override fun hold(still: Boolean) = Unit
    }

    private fun navItems(words: Map<String, String>) = listOf(
        tab("home", words.getValue("nav.home"), ScreenName.SCREEN_NAME_HOME),
        tab("series", words.getValue("nav.series"), ScreenName.SCREEN_NAME_SERIES),
        tab("films", words.getValue("nav.films"), ScreenName.SCREEN_NAME_FILMS),
        tab("new", words.getValue("nav.new"), ScreenName.SCREEN_NAME_NEW),
        tab("games", words.getValue("nav.games"), ScreenName.SCREEN_NAME_GAMES),
        tab("mine", words.getValue("nav.mine"), ScreenName.SCREEN_NAME_MINE),
    )

    private fun sampleProfiles() = listOf(
        Profile.newBuilder().setId("p1").setName("Ada").setMain(true).setKids(false).setHasPin(false).build(),
        Profile.newBuilder().setId("p2").setName("Sam").setMain(false).setKids(false).setHasPin(true).build(),
        Profile.newBuilder().setId("p3").setName("Mina").setMain(false).setKids(true).setHasPin(false).build(),
        Profile.newBuilder().setId("p4").setName("Omar").setMain(false).setKids(false).setHasPin(false).build(),
    )

    private fun sampleTile(
        id: Int,
        name: String,
        kind: String = "movie",
        wideUrl: String,
        tallUrl: String,
        logoUrl: String? = null,
        badges: List<Badge> = emptyList(),
        percent: Int? = null,
        episode: EpisodeRef? = null,
    ): Tile = Tile.newBuilder()
        .setTitle(keyOf("$kind:$id"))
        .setName(name)
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl(wideUrl))
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl(tallUrl))
        .apply {
            logoUrl?.let { addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_LOGO).setUrl(it)) }
            addAllBadges(badges)
            percent?.let(::setPercent)
            episode?.let(::setEpisode)
        }
        .build()

    private fun sampleDetail(
        id: Int,
        name: String,
        kind: String = "tv",
        wideUrl: String,
        logoUrl: String,
        seasons: Int = 3,
    ): TitleDetail = TitleDetail.newBuilder()
        .setTitle(keyOf("$kind:$id"))
        .setName(name)
        .setOverview("On a remote northern archipelago, an archival crew uncovers a forgotten broadcast that pulls the island back into the past.")
        .setYear(2025)
        .setRuntimeMin(112)
        .addGenres("Drama")
        .setAge(AgeMark.newBuilder().setLabel("15").setTone(AgeTone.AGE_TONE_PINK))
        .addAllCast(listOf("Ana Ruiz", "Tom Hale", "Mira Okafor"))
        .addAllMadeBy(listOf("Jon Vale"))
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl(wideUrl))
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_LOGO).setUrl(logoUrl))
        .apply {
            for (s in 1..seasons) {
                addSeasons(SeasonSummary.newBuilder().setNumber(s).setEpisodeCount(6))
            }
            for (m in 1..8) {
                addMoreLikeThis(
                    sampleTile(
                        100 + m,
                        "Related Film $m",
                        wideUrl = wideUrl,
                        tallUrl = wideUrl,
                    ),
                )
            }
        }
        .build()

    @Test
    fun `capture home hero, focused row, top10 row, continue watching, and my streams`() {
        val heroArt = makeBackdrop("Lantern Hill", 0xFF1F3B5C.toInt(), 0xFF9C5B2B.toInt())
        val rowArt = makeBackdrop("Harbor Light", 0xFF283E2D.toInt(), 0xFF7B4B2A.toInt())
        val posterA = makePoster("NIGHT FERRY", 0xFF2E3B59.toInt(), 0xFF6B2D3C.toInt())
        val posterB = makePoster("NORTH WIND", 0xFF1D4E4F.toInt(), 0xFF293241.toInt())
        val logoBmp = makeLogo("LANTERN HILL")
        val ferryLogoBmp = makeLogo("NIGHT FERRY")
        val signalLogoBmp = makeLogo("SIGNAL")
        val bitmaps = mapOf(
            "http://box/hero.png" to heroArt,
            "http://box/row.png" to rowArt,
            "http://box/p1.png" to posterA,
            "http://box/p2.png" to posterB,
            "http://box/logo.png" to logoBmp,
            "http://box/logo-ferry.png" to ferryLogoBmp,
            "http://box/logo-signal.png" to signalLogoBmp,
        )
        val heroTile = sampleTile(
            1, "Lantern Hill", "tv", "http://box/hero.png", "http://box/p1.png", "http://box/logo.png",
            badges = listOf(
                Badge.newBuilder().setKind(BadgeKind.BADGE_KIND_NEW).build(),
                Badge.newBuilder().setKind(BadgeKind.BADGE_KIND_RANKED).setRank(4).build(),
            ),
        )
        val stdRow = section(
            "r-std", SectionKind.SECTION_KIND_ROW, "Trending Now",
            (2..8).map { i ->
                sampleTile(
                    i, "Night Ferry $i", "movie", "http://box/row.png",
                    if (i % 2 == 0) "http://box/p1.png" else "http://box/p2.png",
                    logoUrl = "http://box/logo-ferry.png",
                    badges = if (i == 2) listOf(Badge.newBuilder().setKind(BadgeKind.BADGE_KIND_NEW).build()) else emptyList(),
                )
            },
        )
        val top10Row = section(
            "r-top10", SectionKind.SECTION_KIND_RANKED, "Top 10 Series Today",
            (10..19).map { i ->
                sampleTile(
                    i, "Top Show ${i - 9}", "tv", "http://box/row.png",
                    if (i % 2 == 0) "http://box/p2.png" else "http://box/p1.png",
                    logoUrl = "http://box/logo-signal.png",
                    badges = if (i == 11) listOf(Badge.newBuilder().setKind(BadgeKind.BADGE_KIND_NEW).build()) else emptyList(),
                )
            },
        )
        val continueRow = section(
            "r-cont", SectionKind.SECTION_KIND_CONTINUE, "Continue Watching",
            (20..25).map { i ->
                sampleTile(
                    i, "Signal $i", "tv", "http://box/hero.png",
                    if (i % 2 == 0) "http://box/p1.png" else "http://box/p2.png",
                    percent = 35 + (i - 20) * 10,
                    episode = EpisodeRef.newBuilder().setSeason(1).setEpisode(i - 19).build(),
                )
            },
        )
        val homeScreen = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_HOME).setTtlS(60)
            .addSections(section("hero", SectionKind.SECTION_KIND_HERO, tiles = listOf(heroTile)))
            .addSections(stdRow)
            .addSections(top10Row)
            .addSections(continueRow)
            .build()
        val seen = Seen(
            words = enBook,
            language = "en",
            server = "http://box",
            route = route(Target.TARGET_HOME, ScreenName.SCREEN_NAME_HOME),
            nav = navItems(enBook),
            profiles = sampleProfiles(),
            active = "p1",
            screen = homeScreen,
            unreadNotifications = 3,
        )
        val watching = Watching(seen)
        val shell = ArtShell(watching, bitmaps, rowArt, posterA, makeMark())
        compose.setContent { TvFrame(seen) { Browse(shell, seen) } }
        settle()
        watching.answerLatestWhere(
            200,
            sampleDetail(1, "Lantern Hill", "tv", "http://box/hero.png", "http://box/logo.png").toByteArray(),
        ) { it == "/v1/titles/tv/1" }
        settle()
        save("01-home-hero-1920x1080.png")

        // Down to standard row
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        watching.answerLatestWhere(
            200,
            sampleDetail(2, "Night Ferry 2", "movie", "http://box/row.png", "http://box/logo-ferry.png", seasons = 0).toByteArray(),
        ) { it == "/v1/titles/movie/2" }
        settle()
        save("02-home-row-focused-1920x1080.png")

        // Down to Top 10 row (#1 focused, matching 04-top10-row-1920x1080.jpg and sister rigs)
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        watching.answerLatestWhere(
            200,
            sampleDetail(10, "Signal", "tv", "http://box/row.png", "http://box/logo-signal.png", seasons = 4).toByteArray(),
        ) { it == "/v1/titles/tv/10" }
        settle()
        save("03-top10-row-1920x1080.png")

        // Down to Continue Watching row
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        watching.answerLatestWhere(
            200,
            sampleDetail(20, "Signal 20", "tv", "http://box/hero.png", "http://box/logo.png").toByteArray(),
        ) { it == "/v1/titles/tv/20" }
        settle()
        save("04-continue-watching-1920x1080.png")
    }

    @Test
    fun `capture my streams with top bar focus, profile menu, and waiting loading state`() {
        val rowArt = makeBackdrop("Signal", 0xFF283E2D.toInt(), 0xFF7B4B2A.toInt())
        val posterA = makePoster("SIGNAL", 0xFF2E3B59.toInt(), 0xFF6B2D3C.toInt())
        val bitmaps = mapOf("http://box/row.png" to rowArt, "http://box/p1.png" to posterA)
        val contRow = section(
            "r-cont", SectionKind.SECTION_KIND_CONTINUE, "Continue Watching",
            (20..25).map { i ->
                sampleTile(
                    i, "Signal $i", "tv", "http://box/row.png", "http://box/p1.png",
                    percent = 42,
                    episode = EpisodeRef.newBuilder().setSeason(1).setEpisode(3).build(),
                )
            },
        )
        val listRow = section(
            "r-list", SectionKind.SECTION_KIND_ROW, "My List",
            (30..35).map { i -> sampleTile(i, "Saved $i", "movie", "http://box/row.png", "http://box/p1.png") },
        )
        val mineScreen = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_MINE).setTtlS(60)
            .addSections(contRow)
            .addSections(listRow)
            .build()
        val seen = Seen(
            words = enBook,
            language = "en",
            server = "http://box",
            route = route(Target.TARGET_SCREEN, ScreenName.SCREEN_NAME_MINE),
            nav = navItems(enBook),
            profiles = sampleProfiles(),
            active = "p1",
            screen = mineScreen,
            unreadNotifications = 2,
        )
        val watching = Watching(seen)
        val shell = ArtShell(watching, bitmaps, rowArt, posterA, makeMark())
        compose.setContent { TvFrame(seen) { Browse(shell, seen) } }
        settle()
        watching.answerLatestWhere(
            200,
            sampleDetail(20, "Signal 20", "tv", "http://box/row.png", "http://box/row.png").toByteArray(),
        ) { it == "/v1/titles/tv/20" }
        settle()
        // Move UP to Top Bar (the viewer's own page active/focused)
        press(KeyEvent.KEYCODE_DPAD_UP)
        save("05-my-streams-topbar-focus-1920x1080.png")

        // Move Left across tabs to Profile Face and open ProfileMenu
        repeat(7) { press(KeyEvent.KEYCODE_DPAD_LEFT) }
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        save("06-profile-menu-1920x1080.png")
    }

    @Test
    fun `capture title page, reactions focus, and episodes screen`() {
        val wideFile = writePng("wide.png", makeBackdrop("Title", 0xFF1F3557.toInt(), 0xFF7B3E26.toInt()))
        val logoFile = writePng("logo.png", makeLogo("SIGNAL"))
        val detail = sampleDetail(9, "Signal", "tv", wideFile, logoFile, seasons = 4)
        val seen = Seen(
            words = enBook,
            language = "en",
            server = "http://box",
            active = "p1",
            detail = detail,
            route = route(Target.TARGET_TITLE, title = detail.title),
        )
        val shell = Watching(seen)
        compose.setContent { TvFrame(seen) { TitlePage(shell, seen) } }
        settle()
        save("07-title-page-1920x1080.png")

        // Move UP onto Reactions
        press(KeyEvent.KEYCODE_DPAD_UP)
        save("08-title-reactions-1920x1080.png")

        // Move DOWN to Menu -> DOWN to Episodes & More -> OK
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        val s1 = Season.newBuilder().setNumber(1)
            .addAllEpisodes((1..5).map { ep ->
                Episode.newBuilder()
                    .setNumber(ep)
                    .setName("Chapter $ep: The Long Signal")
                    .setOverview("A storm knocks out the coastal beacon and forces the crew to decipher the recorded logs before dawn.")
                    .setRuntimeMin(42 + ep)
                    .setPercent(if (ep == 1) 100 else if (ep == 2) 55 else 0)
                    .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_STILL).setUrl(wideFile))
                    .build()
            }).build().toByteArray()
        compose.runOnIdle { shell.answerLatestWhere(200, s1) { it.contains("/seasons/1") } }
        settle()
        save("09-episodes-1920x1080.png")
    }

    @Test
    fun `capture search initial, typed with suggestions, and empty search`() {
        val posterFile = writePng("sp.png", makePoster("MYSTERY", 0xFF2B3A67.toInt(), 0xFF496A81.toInt()))
        val genres = listOf("Comedy", "Drama", "Action", "Sci-Fi").mapIndexed { idx, g ->
            contract.v1.NavItem.newBuilder()
                .setId("g$idx")
                .setLabel(g)
                .setScreen(ScreenName.SCREEN_NAME_GENRE)
                .setGenre(g.lowercase())
                .build()
        }
        val seen = Seen(
            words = enBook,
            language = "en",
            server = "http://box",
            nav = navItems(enBook) + genres,
            profiles = sampleProfiles(),
            active = "p1",
            route = route(Target.TARGET_SCREEN, ScreenName.SCREEN_NAME_SEARCH),
        )
        val shell = Watching(seen)
        val state = SearchState()
        val homeOffers = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_HOME).setTtlS(60)
            .addSections(
                section(
                    "r1", SectionKind.SECTION_KIND_ROW, "Recs",
                    (1..8).map { i ->
                        sampleTile(
                            i, "Recommended $i", "movie", posterFile, posterFile,
                            badges = if (i <= 2) listOf(Badge.newBuilder().setKind(BadgeKind.BADGE_KIND_NEW).build()) else emptyList(),
                        )
                    },
                ),
            ).build().toByteArray()
        compose.setContent { TvFrame(seen) { Search(shell, seen, state) } }
        settle()
        compose.runOnIdle {
            shell.answerWhere(200, homeOffers) { it == "/v1/screens/search" }
            shell.answerWhere(200, Suggestions.newBuilder().addAllItems(listOf("Lantern Hill", "Night Ferry", "Signal")).build().toByteArray()) {
                it == "/v1/search/suggest?q="
            }
        }
        settle()
        save("10-search-initial-1920x1080.png")

        // Empty search results
        compose.runOnIdle { state.text = "zzzznone" }
        settle()
        compose.runOnIdle {
            shell.answerLatestWhere(200, Screen.newBuilder().setName(ScreenName.SCREEN_NAME_SEARCH).setTtlS(60).build().toByteArray()) {
                it.startsWith("/v1/search?q=")
            }
            shell.answerLatestWhere(200, Suggestions.newBuilder().build().toByteArray()) {
                it.startsWith("/v1/search/suggest?q=zzzz")
            }
        }
        settle()
        save("11-search-empty-1920x1080.png")
    }

    @Test
    fun `capture profile gate, sign in with code, get help, waiting, empty, and error states`() {
        val wideFile = writePng("pf.png", makeBackdrop("Feature", 0xFF33264A.toInt(), 0xFF8C4630.toInt()))
        val logoFile = writePng("pf-logo.png", makeLogo("NIGHT FERRY"))
        val profilesSeen = Seen(
            words = enBook,
            language = "en",
            server = "http://box",
            profiles = sampleProfiles(),
            route = route(Target.TARGET_PROFILES),
        )
        val pShell = Watching(profilesSeen)
        val slot = mutableStateOf<@androidx.compose.runtime.Composable () -> Unit>({
            TvFrame(profilesSeen) { Profiles(pShell, profilesSeen, fromInside = false) }
        })
        compose.setContent { slot.value() }
        settle()
        compose.runOnIdle {
            pShell.answerLatestWhere(
                200,
                sampleTile(5, "Night Ferry", "tv", wideFile, wideFile, logoFile).toBuilder()
                    .addTags("Mystery").addTags("Suspenseful").build().toByteArray(),
            ) { it.contains("/feature") }
        }
        settle()
        save("12-profile-gate-1920x1080.png")

        // Sign in with code
        val signInSeen = Seen(
            words = enBook,
            language = "en",
            server = "http://box",
            route = route(Target.TARGET_SIGN_IN),
            device = DeviceSignInView.newBuilder()
                .setState(DeviceSignInState.DEVICE_SIGN_IN_STATE_WAITING)
                .setUserCode("ABCD-1234")
                .setVerificationUri("https://streams.example/tv2")
                .setVerificationUriComplete("https://streams.example/tv2?code=ABCD-1234")
                .build(),
        )
        compose.runOnIdle { slot.value = { TvFrame(signInSeen) { SignIn(Watching(signInSeen), signInSeen) } } }
        settle()
        save("13-sign-in-code-1920x1080.png")

        // Get Help
        val helpSeen = Seen(
            words = enBook,
            language = "en",
            server = "http://box",
            profiles = sampleProfiles(),
            active = "p1",
            route = route(Target.TARGET_SCREEN, ScreenName.SCREEN_NAME_HELP),
        )
        val hShell = Watching(helpSeen)
        compose.runOnIdle { slot.value = { TvFrame(helpSeen) { GetHelp(hShell, helpSeen) } } }
        settle()
        compose.runOnIdle {
            hShell.answerLatestWhere(
                200,
                Account.newBuilder().setEmail("ada@example.test").build().toByteArray(),
            ) { it == "/v1/account" }
        }
        settle()
        save("14-get-help-1920x1080.png")

        // Loading (Waiting)
        val waitSeen = Seen(
            words = enBook,
            language = "en",
            server = "http://box",
            nav = navItems(enBook),
            profiles = sampleProfiles(),
            active = "p1",
            route = route(Target.TARGET_SCREEN, ScreenName.SCREEN_NAME_SERIES),
            unreadNotifications = 1,
        )
        compose.runOnIdle { slot.value = { TvFrame(waitSeen) { Waiting(Watching(waitSeen), waitSeen) } } }
        settle()
        save("15-loading-waiting-1920x1080.png")

        // Empty (the viewer's own page, empty)
        val emptySeen = Seen(
            words = enBook,
            language = "en",
            server = "http://box",
            nav = navItems(enBook),
            profiles = sampleProfiles(),
            active = "p1",
            screen = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_MINE).setTtlS(60).build(),
            route = route(Target.TARGET_SCREEN, ScreenName.SCREEN_NAME_MINE),
        )
        compose.runOnIdle { slot.value = { TvFrame(emptySeen) { Browse(Watching(emptySeen), emptySeen) } } }
        settle()
        save("16-empty-my-streams-1920x1080.png")

        // Error (Lost)
        val lostSeen = Seen(words = enBook, language = "en", server = "https://streams.example")
        compose.runOnIdle { slot.value = { TvFrame(lostSeen) { Lost(Watching(lostSeen), lostSeen) } } }
        settle()
        save("17-error-lost-1920x1080.png")
    }

    @Test
    fun `capture arabic rtl browse home and notifications`() {
        Speaking.digits = "arab"
        Speaking.code = "ar"
        val heroArt = makeBackdrop("AR", 0xFF1F3B5C.toInt(), 0xFF9C5B2B.toInt())
        val posterA = makePoster("AR", 0xFF2E3B59.toInt(), 0xFF6B2D3C.toInt())
        val bitmaps = mapOf("http://box/hero.png" to heroArt, "http://box/p1.png" to posterA)
        val heroTile = sampleTile(
            1, "تلة المنارة", "tv", "http://box/hero.png", "http://box/p1.png",
            badges = listOf(Badge.newBuilder().setKind(BadgeKind.BADGE_KIND_NEW).build()),
        )
        val row = section(
            "r1", SectionKind.SECTION_KIND_RANKED, "أفضل 10 مسلسلات اليوم",
            (2..6).map { i -> sampleTile(i, "عبارة الليل $i", "movie", "http://box/hero.png", "http://box/p1.png") },
        )
        val arSeen = Seen(
            words = arBook,
            language = "ar",
            rtl = true,
            server = "http://box",
            route = route(Target.TARGET_HOME, ScreenName.SCREEN_NAME_HOME),
            nav = navItems(arBook),
            profiles = listOf(Profile.newBuilder().setId("p1").setName("ندى").setMain(true).setKids(false).setHasPin(false).build()),
            active = "p1",
            screen = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_HOME).setTtlS(60)
                .addSections(section("hero", SectionKind.SECTION_KIND_HERO, tiles = listOf(heroTile)))
                .addSections(row).build(),
            unreadNotifications = 4,
        )
        val watching = Watching(arSeen)
        val shell = ArtShell(watching, bitmaps, heroArt, posterA, makeMark())
        val slot = mutableStateOf<@androidx.compose.runtime.Composable () -> Unit>({
            TvFrame(arSeen) { Browse(shell, arSeen) }
        })
        compose.setContent { slot.value() }
        settle()
        watching.answerLatestWhere(
            200,
            TitleDetail.newBuilder()
                .setTitle(keyOf("tv:1"))
                .setName("تلة المنارة")
                .setOverview("في جزيرة شمالية بعيدة يعثر فريق أرشيف على بث منسي يعيد الجزيرة إلى الماضي.")
                .setYear(2025)
                .addGenres("دراما")
                .addSeasons(SeasonSummary.newBuilder().setNumber(1).setEpisodeCount(6))
                .setAge(AgeMark.newBuilder().setLabel("15").setTone(AgeTone.AGE_TONE_PINK))
                .build().toByteArray(),
        ) { it == "/v1/titles/tv/1" }
        settle()
        save("18-arabic-rtl-home-1920x1080.png")

        // Move DOWN into RTL Top 10 row
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        watching.answerLatestWhere(
            200,
            TitleDetail.newBuilder()
                .setTitle(keyOf("movie:2"))
                .setName("عبارة الليل 2")
                .setOverview("رحلة ليلية عبر البحر تكشف سراً قديماً بين ركاب العبارة الأخيرة.")
                .setYear(2024)
                .addGenres("غموض")
                .setAge(AgeMark.newBuilder().setLabel("12").setTone(AgeTone.AGE_TONE_ORANGE))
                .build().toByteArray(),
        ) { it == "/v1/titles/movie/2" }
        settle()
        save("18b-arabic-rtl-top10-1920x1080.png")

        // Notifications feed
        val noticesSeen = Seen(
            words = enBook,
            language = "en",
            server = "http://box",
            active = "p1",
            route = route(Target.TARGET_SCREEN, ScreenName.SCREEN_NAME_NOTIFICATIONS),
        )
        Speaking.digits = "latn"
        Speaking.code = "en"
        val nWatch = Watching(noticesSeen)
        val nShell = ArtShell(nWatch, bitmaps, heroArt, posterA, makeMark())
        compose.runOnIdle { slot.value = { TvFrame(noticesSeen) { NoticesPage(nShell, noticesSeen) } } }
        settle()
        compose.runOnIdle {
            nWatch.answerLatestWhere(
                200,
                Notifications.newBuilder()
                    .setHasMore(false)
                    .addItems(
                        NoticeItem.newBuilder().setId("n1").setUnread(true)
                            .setDate(CalendarDay.newBuilder().setYmd(20261229))
                            .setKind(NoticeKind.NOTICE_KIND_NEW_SEASON)
                            .setTile(sampleTile(1, "Lantern Hill", "tv", "http://box/hero.png", "http://box/p1.png")).build(),
                    )
                    .addItems(
                        NoticeItem.newBuilder().setId("n2").setUnread(false)
                            .setDate(CalendarDay.newBuilder().setYmd(20261220))
                            .setKind(NoticeKind.NOTICE_KIND_NEW_ARRIVAL)
                            .setTile(sampleTile(2, "Night Ferry", "movie", "http://box/hero.png", "http://box/p1.png")).build(),
                    )
                    .build().toByteArray(),
            ) { it == "/v1/notifications" }
        }
        settle()
        save("19-notifications-1920x1080.png")

        // Paused player with show logo, focused scrub knob, long timestamp (1:23:45), and TrackStrip
        val logoFile = writePng("watch-logo.png", makeLogo("SIGNAL"))
        val watchDetail = sampleDetail(12, "Signal", "tv", logoFile, logoFile)
        val watchSeen = Seen(
            words = enBook,
            language = "en",
            server = "http://box",
            active = "p1",
            play = PlayView.newBuilder()
                .setState(PlayState.PLAY_STATE_PAUSED)
                .setTitle(keyOf("tv:12"))
                .setEpisode(EpisodeRef.newBuilder().setSeason(1).setEpisode(3))
                .build(),
            detail = watchDetail,
            positionMs = 5_025_000, // 1:23:45
            lengthMs = 7_200_000,   // 2:00:00
            audio = listOf(Track.newBuilder().setId("a1").setLabel("English").setLang("en").setSelected(true).build()),
            text = listOf(Track.newBuilder().setId("t1").setLabel("English").setLang("en").setSelected(true).build()),
        )
        compose.runOnIdle { slot.value = { TvFrame(watchSeen) { Watch(Watching(watchSeen), watchSeen) } } }
        settle()
        save("20-watch-paused-1920x1080.png")

        // Arabic RTL TrackPanel
        Speaking.digits = "arab"
        Speaking.code = "ar"
        val rtlTrackSeen = watchSeen.copy(words = arBook, language = "ar", rtl = true)
        val panelState = TrackPanelState().apply { show(rtlTrackSeen) }
        compose.runOnIdle {
            slot.value = {
                TvFrame(rtlTrackSeen) {
                    TrackPanel(panelState, rtlTrackSeen, emptyList())
                }
            }
        }
        settle()
        save("21-trackpanel-ar-rtl-1920x1080.png")

        // Settings
        Speaking.digits = "latn"
        Speaking.code = "en"
        val settingsSeen = Seen(
            words = enBook,
            language = "en",
            server = "http://box",
            active = "p1",
            route = route(Target.TARGET_SCREEN, ScreenName.SCREEN_NAME_SETTINGS),
        )
        compose.runOnIdle { slot.value = { TvFrame(settingsSeen) { Settings(Watching(settingsSeen), settingsSeen) } } }
        settle()
        save("22-settings-1920x1080.png")
    }
}
