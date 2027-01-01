package streams.tv

import android.graphics.Bitmap
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import contract.v1.Image
import contract.v1.ImageRole
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.SectionKind
import contract.v1.Target
import contract.v1.Tile
import contract.v1.TitleDetail
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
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
import streams.ports.Stop
import streams.ports.Unpainted
import streams.ports.Want

/** What the opening waits for, and what is read before the remote gets there. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class FirstLookTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private val book by lazy { readWords(File(repoRoot(), "strings/en.json")) }

    /** Pictures that come when the test says so. */
    private class Slow : Pictures {
        class Read(val want: Want, val done: (Picture) -> Unit, var stopped: Boolean = false, var over: Boolean = false)

        val reads = mutableListOf<Read>()
        val waiting get() = reads.filter { !it.stopped && !it.over }.map { it.want.url.substringAfterLast('/') }

        override fun fetch(want: Want, done: (Picture) -> Unit): Stop {
            val read = Read(want, done).also { reads += it }
            return Stop { read.stopped = true }
        }

        override fun warm(want: Want, done: () -> Unit) = done()

        /** Every read still waiting arrives, but for the last [but] of them. */
        fun come(but: Int = 0) = reads.filter { !it.stopped && !it.over }.dropLast(but).forEach {
            it.over = true
            it.done(Painted(Bitmap.createBitmap(4, 4, Bitmap.Config.ARGB_8888)))
        }
    }

    private fun film(row: Int, at: Int): Tile = Tile.newBuilder()
        .setTitle(keyOf("movie:${row * 100 + at + 1}"))
        .setName("Row $row film $at")
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl("http://img/p$row-$at"))
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl("http://img/b$row-$at"))
        .build()

    private fun seen() = Seen(
        words = book,
        server = "http://box",
        active = "p1",
        route = route(target = Target.TARGET_HOME),
        screen = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_HOME)
            .addSections(section("top", SectionKind.SECTION_KIND_HERO, null, listOf(film(9, 0))))
            .addAllSections((0..3).map { row -> section("r$row", SectionKind.SECTION_KIND_ROW, "Row $row", (0..9).map { film(row, it) }) })
            .build(),
    )

    private fun pass(ms: Long) {
        compose.mainClock.advanceTimeBy(ms)
        compose.runOnIdle { }
    }

    private fun press(code: Int) {
        compose.activity.window.decorView.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        compose.runOnIdle { }
    }

    private fun detail(shell: Watching, film: String) =
        shell.answerWhere(200, TitleDetail.newBuilder().setName("x").build().toByteArray()) { it.endsWith(film) }

    /** The page on its own, with no opening over it. */
    private fun page(pictures: Slow, looked: () -> Unit = {}): Watching {
        compose.mainClock.autoAdvance = false
        val shell = Watching(seen(), pictures = pictures)
        compose.setContent {
            androidx.compose.runtime.CompositionLocalProvider(LocalLooked provides looked) { Browse(shell, seen()) }
        }
        pass(600)
        return shell
    }

    @Test
    fun `the page is whole when its last picture and the words on top are there`() {
        val pictures = Slow()
        var whole = false
        val shell = page(pictures) { whole = true }
        assertEquals("the top, and the first row", setOf("b9-0") + (0..5).map { "p0-$it" }, pictures.waiting.toSet())
        pictures.come(but = 1)
        detail(shell, "movie/901")
        pass(200)
        assertFalse("one picture is still on its way", whole)
        assertEquals("nothing is read ahead of what is on screen", 7, pictures.reads.size)
        pictures.come()
        pass(200)
        assertTrue(whole)
    }

    @Test
    fun `a picture that is not coming does not hold the page`() {
        val pictures = Slow()
        var whole = false
        val shell = page(pictures) { whole = true }
        detail(shell, "movie/901")
        pictures.reads.forEach {
            it.over = true
            it.done(Unpainted("gone"))
        }
        pass(200)
        assertTrue(whole)
    }

    @Test
    fun `the next press is read for before it comes, and nothing it shows is asked for late`() {
        val pictures = Slow()
        val shell = page(pictures)
        detail(shell, "movie/901")
        pictures.come()
        pass(400)
        val ahead = pictures.waiting.toSet()
        assertEquals(setOf("b0-0") + (1..5).map { "p0-$it" } + (0..5).map { "p1-$it" }, ahead)
        assertTrue("its words too: ${shell.asks}", "/v1/titles/movie/1" in shell.asks)
        val sizes = pictures.reads.associate { it.want.url to (it.want.wide to it.want.high) }
        pictures.come()
        val known = pictures.reads.size

        press(KeyEvent.KEYCODE_DPAD_DOWN)
        val shown = pictures.reads.drop(known).map { it.want }
        assertTrue("${shown.map { it.url }}", shown.isNotEmpty() && shown.all { it.url in sizes })
        // At another size it would be another picture, and read again.
        shown.forEach { assertEquals(it.url, sizes[it.url], it.wide to it.high) }
    }

    @Test
    fun `what was read ahead is dropped when the remote goes on`() {
        val pictures = Slow()
        val shell = page(pictures)
        detail(shell, "movie/901")
        pictures.come()
        pass(400)
        val before = pictures.reads.filter { !it.over }
        assertTrue(before.isNotEmpty())
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        pass(50)
        assertTrue("the reads of the press before are let go", before.all { it.stopped })
        // Held down, the remote rests nowhere and nothing is read ahead of it.
        val held = pictures.reads.size
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        pass(50)
        assertFalse(pictures.reads.drop(held).any { it.want.url.endsWith("p2-0") })
    }

    private fun between(from: Long, to: Long, at: Long) = assertTrue("it went on at $at ms", at in from..to)

    /** When the second stage of the opening starts, in milliseconds. */
    private fun lifts(ready: (Long) -> Boolean, can: Boolean): Long {
        compose.mainClock.autoAdvance = false
        var at = -1L
        var now = 0L
        val whole = androidx.compose.runtime.mutableStateOf(ready(0))
        compose.setContent {
            Opening(whole.value, 0f, can) { if (it == Moment.SECOND && at < 0) at = now }
        }
        while (at < 0 && now < 10_000) {
            whole.value = ready(now)
            // Three whole frames: the clock of a test moves by frames and rounds up to one.
            compose.mainClock.advanceTimeBy(48)
            now += 48
        }
        return at
    }

    @Test
    fun `the opening goes on as soon as the page is whole`() = between(3_750, 3_950, lifts({ true }, can = true))

    @Test
    fun `it waits for pictures that come a little late`() = between(4_550, 4_750, lifts({ it >= 4_600 }, can = true))

    @Test
    fun `it does not wait long for pictures`() = between(4_750, 4_950, lifts({ false }, can = true))

    @Test
    fun `it waits longer for a page that cannot show at all`() = between(7_950, 8_150, lifts({ false }, can = false))
}
