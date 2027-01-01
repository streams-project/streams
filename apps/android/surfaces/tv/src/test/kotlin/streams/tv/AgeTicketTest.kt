package streams.tv

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import contract.v1.AgeMark
import contract.v1.AgeTone
import contract.v1.Image
import contract.v1.ImageRole
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Profile
import contract.v1.ProfileLimits
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.SectionKind
import contract.v1.Target
import contract.v1.TimeWindow
import contract.v1.TitleDetail
import contract.v1.WindowKind
import java.io.File
import java.io.FileOutputStream
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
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
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.Stop
import streams.ports.Want
import streams.shared.AgeInk
import streams.shared.Brand
import streams.shared.Speaking

/**
 * The maturity ticket on the television, in both of this surface's toolkits: the browse pages are
 * Views (`browse/Parts.java`) and the title, the player and the profile pages are Compose.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AgeTicketTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private val book: Map<String, String> by lazy { readWords(File(repoRoot(), "strings/en.json")) }
    private lateinit var art: File

    @Before fun start() {
        Speaking.digits = "latn"
        Speaking.code = "en"
        art = File(repoRoot(), ".tmp/age-tv-art-${System.nanoTime()}").apply { mkdirs() }
    }

    @After fun clean() { art.deleteRecursively() }

    private fun shot(): Bitmap {
        var held: Bitmap? = null
        compose.runOnIdle {
            val view = compose.activity.window.decorView.rootView
            held = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888).also { view.draw(Canvas(it)) }
        }
        return requireNotNull(held)
    }

    private fun keep(name: String) {
        if (System.getProperty("streams.captureFidelity") != "true") return
        val folder = File(repoRoot(), ".tmp/evidence-maturity").apply { mkdirs() }
        FileOutputStream(File(folder, name)).use { shot().compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    private fun settle() = repeat(10) {
        Thread.sleep(50)
        compose.mainClock.advanceTimeBy(100)
        org.robolectric.shadows.ShadowLooper.idleMainLooper(100, java.util.concurrent.TimeUnit.MILLISECONDS)
        compose.waitForIdle()
    }

    private fun press(code: Int) {
        compose.activity.window.decorView.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        settle()
    }

    private fun drawn(): Bitmap {
        val made = Bitmap.createBitmap(1280, 720, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(made)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.shader = LinearGradient(0f, 0f, 1280f, 720f, 0xFFFFF0B8.toInt(), 0xFF2C6FB3.toInt(), Shader.TileMode.CLAMP)
        canvas.drawRect(0f, 0f, 1280f, 720f, paint)
        paint.shader = null
        paint.color = 0x44FFFFFF
        for (x in 0..1280 step 80) canvas.drawRect(x.toFloat(), 0f, x + 40f, 720f, paint)
        return made
    }

    /** The recording shell with a picture to draw, so a ticket is seen over artwork. */
    private class Pictured(private val under: Watching, private val made: Bitmap) : Shell by under {
        override val pictures = object : Pictures {
            override fun fetch(want: Want, done: (Picture) -> Unit): Stop {
                done(Painted(made))
                return Stop {}
            }

            override fun warm(want: Want, done: () -> Unit) = done()
        }
    }

    /** Every text the Views half of the page is showing. */
    private fun views(under: View = compose.activity.window.decorView): List<TextView> = when {
        under.visibility != View.VISIBLE -> emptyList()
        under is TextView -> listOf(under)
        under is ViewGroup -> (0 until under.childCount).flatMap { views(under.getChildAt(it)) }
        else -> emptyList()
    }

    private fun ticket(label: String): TextView? = views().firstOrNull { it.text.toString() == label && it.background != null }

    private fun fillOf(view: TextView): Int {
        val at = IntArray(2).also(view::getLocationInWindow)
        return shot().getPixel(at[0] + view.width / 2, at[1] + 5)
    }

    private fun mark(label: String, tone: AgeTone) = AgeMark.newBuilder().setLabel(label).setTone(tone).build()

    private fun film(id: Int, name: String, age: AgeMark?): TitleDetail = TitleDetail.newBuilder()
        .setTitle(keyOf("movie:$id"))
        .setName(name)
        .setOverview("A keeper of a failing light decides who is told the truth about the rocks, and who is left to find them.")
        .setYear(2024)
        .setRuntimeMin(104)
        .addGenres("Drama")
        .apply { age?.let(::setAge) }
        .build()

    private fun pictured(name: String, id: Int) = tile(name, keyOf("movie:$id")).toBuilder()
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl("http://box/b.png"))
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl("http://box/p.png"))
        .build()

    private fun browse(): Seen {
        val screen = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_HOME).setTtlS(60)
            .addSections(section("hero", SectionKind.SECTION_KIND_HERO, tiles = listOf(pictured("Lantern Hill", 1))))
            .addSections(
                section(
                    "new", SectionKind.SECTION_KIND_ROW, "Trending Now",
                    (2..7).map { pictured("Night Ferry $it", it) },
                ),
            )
            .build()
        return Seen(
            words = book,
            language = "en",
            server = "http://box",
            route = route(Target.TARGET_HOME, ScreenName.SCREEN_NAME_HOME),
            nav = listOf(tab("home", "Home", ScreenName.SCREEN_NAME_HOME)),
            profiles = listOf(Profile.newBuilder().setId("1").setName("Ada").setMain(true).setKids(false).setHasPin(false).build()),
            active = "1",
            screen = screen,
        )
    }

    private fun Watching.tell(id: Int, age: AgeMark?) {
        answerLatestWhere(200, film(id, "Film $id", age).toByteArray()) { it == "/v1/titles/movie/$id" }
        settle()
    }

    /**
     * The hero, then a row, then along it. The two titles in the row share a genre, a year and a
     * length and differ in their mark alone, so a line rebuilt only when its words change would
     * leave the first one's ticket on the second.
     */
    @Test
    fun `the browse pages draw a ticket and change it with the title`() {
        val shell = Watching(browse())
        compose.setContent { Brand { Browse(Pictured(shell, drawn()), browse()) } }
        settle()
        shell.tell(1, mark("TV-MA", AgeTone.AGE_TONE_RED))
        val hero = requireNotNull(ticket("TV-MA")) { "no ticket on the hero" }
        assertEquals(AgeInk.RED.fill, fillOf(hero))
        assertTrue("a ticket is never narrower than it is meant to be", hero.width >= hero.textSize * 2.4f - 1)
        keep("android-tv-home-hero-1920x1080.png")

        // Pink for 16+ is what the server says of an Israeli reader's mark, and not what the label would rank as.
        // It is read while the hero is still up (`FirstLook.kt`), and drawn when the remote is on the row.
        shell.tell(2, mark("16+", AgeTone.AGE_TONE_PINK))
        assertNull("the row's ticket is not on the hero", ticket("16+"))
        repeat(3) { if (ticket("16+") == null) press(KeyEvent.KEYCODE_DPAD_DOWN) }
        val first = requireNotNull(ticket("16+")) { "no ticket on the row" }
        assertEquals(AgeInk.PINK.fill, fillOf(first))
        val at = IntArray(2).also(first::getLocationInWindow)
        assertTrue("the ticket ends above the story, which starts at 768", at[1] + first.height <= 768)
        keep("android-tv-home-row-1920x1080.png")

        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        shell.tell(3, mark("U", AgeTone.AGE_TONE_GREEN))
        assertNull("the last title's ticket is gone", ticket("16+"))
        assertEquals(AgeInk.GREEN.fill, fillOf(requireNotNull(ticket("U"))))

        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        shell.tell(4, null)
        assertNull("a title with no mark draws none", ticket("U"))
        assertTrue("and keeps its other facts", views().any { it.text.toString() == "Drama" })
    }

    private fun composed(label: String): Int {
        val box = compose.onNodeWithText(label, useUnmergedTree = true).fetchSemanticsNode().boundsInWindow
        return shot().getPixel(box.left.toInt() - 4, box.center.y.toInt())
    }

    @Test
    fun `the title page draws the ticket after the facts`() {
        val detail = film(1, "Lantern Hill", mark("PG-13", AgeTone.AGE_TONE_ORANGE)).toBuilder()
            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl(File(art, "b.png").apply {
                FileOutputStream(this).use { drawn().compress(Bitmap.CompressFormat.PNG, 100, it) }
            }.toURI().toString()))
            .build()
        val seen = Seen(words = book, language = "en", route = route(Target.TARGET_TITLE, title = detail.title), detail = detail)
        compose.setContent { Brand { TitlePage(Watching(seen), seen) } }
        settle()
        assertEquals(AgeInk.ORANGE.fill, composed("PG-13"))
        keep("android-tv-title-1920x1080.png")
    }

    /** The player's card is a label with no tone, so its rank comes from the label. */
    @Test
    fun `the card at the start of play is the same ticket`() {
        val key = keyOf("movie:1")
        fun seen(label: String) = Seen(
            words = book,
            language = "en",
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PLAYING).setTitle(key)
                .addWindows(TimeWindow.newBuilder().setKind(WindowKind.WINDOW_KIND_AGE_CARD).setStartMs(0).setEndMs(5_000).setText(label))
                .build(),
            detail = film(1, "Lantern Hill", null),
            positionMs = 1_000,
            lengthMs = 6_240_000,
        )
        compose.mainClock.autoAdvance = false
        compose.setContent { Brand { Watch(Watching(seen("18")), seen("18")) } }
        compose.mainClock.advanceTimeBy(500)
        compose.waitForIdle()
        assertEquals(AgeInk.RED.fill, composed("18"))
        keep("android-tv-play-start-1920x1080.png")
    }

    private fun limits(person: Profile, limit: String): Watching {
        val seen = Seen(words = book, language = "en", server = "http://box", profiles = listOf(person), active = person.id)
        val shell = Watching(seen)
        compose.setContent {
            // The black the app puts under every page (app/Television.kt).
            Brand { Box(Modifier.fillMaxSize().background(Color.Black)) { EditProfile(shell, seen, person) { } } }
        }
        settle()
        shell.answerWhere(200, ProfileLimits.newBuilder().setAgeRating(limit).build().toByteArray()) { it.endsWith("/limits") }
        settle()
        return shell
    }

    private fun person(kids: Boolean) =
        Profile.newBuilder().setId("2").setName("Grace").setMain(false).setKids(kids).setHasPin(false).build()

    @Test
    fun `a profile's limit is a ticket inside the words that hold it`() {
        limits(person(kids = false), "12")
        assertEquals(AgeInk.ORANGE.fill, composed("12"))
        val said = HeardScreen.words(compose.onRoot().fetchSemanticsNode()).map { it.label }
        assertTrue("read as one sentence, heard: $said", said.any { it.replace(Regex("[\u2068\u2069]"), "") == "Up to 12" })
        keep("android-tv-profile-limit-1920x1080.png")
    }

    @Test
    fun `all ratings and kids are no certificate and draw no ticket`() {
        limits(person(kids = false), "18")
        assertNotNull(compose.onNodeWithText(book.getValue("profile.age.18")).fetchSemanticsNode())
        assertEquals(0, compose.onAllNodesWithText("18", useUnmergedTree = true).fetchSemanticsNodes().size)
    }
}
