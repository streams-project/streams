package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.v1.AgeMark
import contract.v1.AgeTone
import contract.v1.Image
import contract.v1.ImageRole
import contract.v1.Screen
import contract.v1.TitleDetail
import java.io.File
import java.io.FileOutputStream
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.shared.AgeInk
import streams.shared.AgeTicket
import streams.shared.Brand
import streams.shared.Speaking
import streams.shared.TicketPlate
import streams.shared.installLoader

/**
 * The maturity ticket as pixels, and the two phone screens that draw one.
 *
 * Read back off a real Skia canvas, because what matters about a notch is that the picture behind
 * it shows through, and no reading of the source can say that.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AgeTicketTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private val behind = 0xFFFF00FF.toInt()
    private lateinit var art: File

    @Before fun start() {
        Speaking.digits = "latn"
        Speaking.code = "en"
        art = File(repoRoot(), ".tmp/age-art-${System.nanoTime()}").apply { mkdirs() }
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

    private fun settle() = repeat(8) {
        Thread.sleep(60)
        compose.mainClock.advanceTimeBy(100)
        compose.waitForIdle()
    }

    /** A picture that is bright at one end and dark at the other, with stripes a notch can show. */
    private fun picture(name: String, w: Int, h: Int, from: Int, to: Int): String {
        val drawn = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(drawn)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.shader = LinearGradient(0f, 0f, w.toFloat(), h.toFloat(), from, to, Shader.TileMode.CLAMP)
        canvas.drawRect(0f, 0f, w.toFloat(), h.toFloat(), paint)
        paint.shader = null
        paint.color = 0x33FFFFFF
        for (x in 0..w step w / 12) canvas.drawRect(x.toFloat(), 0f, x + w / 24f, h.toFloat(), paint)
        val file = File(art, name)
        FileOutputStream(file).use { drawn.compress(Bitmap.CompressFormat.PNG, 100, it) }
        return file.toURI().toString()
    }

    @Test
    fun `both short sides are cut through to what is behind`() {
        compose.setContent {
            Brand {
                Column(Modifier.background(Color(behind)).padding(20.dp)) {
                    AgeTicket("15", AgeInk.PINK, 20.sp, Modifier.testTag("ticket"))
                }
            }
        }
        val box = compose.onNodeWithTag("ticket").fetchSemanticsNode().box()
        val em = 40
        assertEquals("1.7 em high", em * TicketPlate.HIGH, box.height().toFloat(), 1f)
        assertTrue("at least 2.4 em wide", box.width() >= em * TicketPlate.LEAST_WIDE - 1)
        val seen = shot()
        val middle = box.centerY()
        // The notch is .28 em deep: 11 px here, so 6 px in is still the page and 16 is the ticket.
        assertEquals(behind, seen.getPixel(box.left + 6, middle))
        assertEquals(behind, seen.getPixel(box.right - 7, middle))
        assertEquals(AgeInk.PINK.fill, seen.getPixel(box.left + 16, middle))
        assertEquals(AgeInk.PINK.fill, seen.getPixel(box.right - 17, middle))
        // And only there: the same six pixels in, above and below the notch, are solid.
        for (y in listOf(box.top + 8, box.bottom - 9)) {
            assertEquals(AgeInk.PINK.fill, seen.getPixel(box.left + 6, y))
            assertEquals(AgeInk.PINK.fill, seen.getPixel(box.right - 7, y))
        }
        // The rim darkens the page around it, on every side of the shape.
        assertNotEquals(behind, seen.getPixel(box.centerX(), box.top))
        assertNotEquals(AgeInk.PINK.fill, seen.getPixel(box.centerX(), box.top))
    }

    @Test
    fun `under twelve pixels the ticket is whole`() {
        assertEquals(0f, TicketPlate.notchOf(11.9f), 0f)
        assertEquals(12f * TicketPlate.NOTCH, TicketPlate.notchOf(12f), 0f)
        compose.setContent {
            Brand {
                Column(Modifier.background(Color(behind)).padding(20.dp)) {
                    AgeTicket("18", AgeInk.RED, 5.sp, Modifier.testTag("ticket"))
                }
            }
        }
        val box = compose.onNodeWithTag("ticket").fetchSemanticsNode().box()
        val seen = shot()
        assertEquals(AgeInk.RED.fill, seen.getPixel(box.left + 2, box.centerY()))
        assertEquals(AgeInk.RED.fill, seen.getPixel(box.right - 3, box.centerY()))
    }

    /** The fixture says "12" in yellow, which the label alone would not: the screen paints what it was sent. */
    @Test
    fun `the title page draws the mark in the server's tone`() {
        compose.setContent { Brand { titleSeen().let { Title(Showing(it), it, tv = false) } } }
        settle()
        val seen = shot()
        val words = compose.onNodeWithText("12", useUnmergedTree = true).fetchSemanticsNode().box()
        assertEquals(AgeInk.YELLOW.fill, seen.getPixel(words.left - 4, words.centerY()))
        assertNotEquals(AgeInk.YELLOW, AgeInk.ofLabel("12"))
    }

    /** Home reads the lead title's facts for My List, and draws no age ticket in the hero tag line (matching Netflix capture 160829). */
    @Test
    fun `the billboard draws no age ticket in the hero line`() {
        val shell = Showing(homeSeen())
        compose.setContent { Brand { Home(shell, homeSeen()) } }
        settle()
        val path = "/v1/titles/movie/101"
        assertEquals("one read for My List state", 1, shell.asks.count { it == path })
        assertEquals(0, compose.onAllNodesWithText("PG-13", useUnmergedTree = true).fetchSemanticsNodes().size)
        val kind = compose.onAllNodesWithText("Thriller", substring = true, useUnmergedTree = true)
        val before = kind.fetchSemanticsNodes().first().box().top
        shell.answerWhere(200, filmDetail.toBuilder().setAge(mark("PG-13", AgeTone.AGE_TONE_ORANGE)).build().toByteArray()) { it == path }
        settle()
        assertEquals("no age ticket on Home hero line", 0, compose.onAllNodesWithText("PG-13", useUnmergedTree = true).fetchSemanticsNodes().size)
        assertEquals("the line does not move when detail arrives", before, kind.fetchSemanticsNodes().first().box().top)
    }

    private fun mark(label: String, tone: AgeTone) = AgeMark.newBuilder().setLabel(label).setTone(tone).build()

    private val bright get() = picture("bright.png", 900, 1260, 0xFFFFF3C4.toInt(), 0xFFFF9A3C.toInt())
    private val wide get() = picture("wide.png", 1280, 720, 0xFFEAF6FF.toInt(), 0xFF2C6FB3.toInt())

    private fun pictured(detail: TitleDetail) = detail.toBuilder()
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl(wide))
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl(bright))
        .build()

    @Test
    fun `render the title page`() {
        val seen = titleSeen(pictured(filmDetail).toBuilder().setAge(mark("15", AgeTone.AGE_TONE_PINK)).build())
        compose.setContent { installLoader(); Brand { Title(Showing(seen), seen, tv = false) } }
        settle()
        assertEquals(1, compose.onAllNodesWithText("15", useUnmergedTree = true).fetchSemanticsNodes().size)
        keep("android-phone-title-411x914.png")
    }

    @Test
    fun `render home`() = home("android-phone-home-411x914.png", LayoutDirection.Ltr, "TV-14", AgeTone.AGE_TONE_ORANGE)

    @Test
    fun `render home right to left`() = home("android-phone-home-rtl-411x914.png", LayoutDirection.Rtl, "12+", AgeTone.AGE_TONE_ORANGE)

    @Test
    @Config(qualifiers = "w1280dp-h800dp-xhdpi")
    fun `render home on a tablet`() = home("android-tablet-home-1280x800.png", LayoutDirection.Ltr, "PG", AgeTone.AGE_TONE_YELLOW)

    private fun home(name: String, way: LayoutDirection, label: String, tone: AgeTone) {
        val hero = homeScreen.sectionsList.first()
        val tile = hero.tilesList.first().toBuilder()
            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl(bright))
            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl(wide))
        val screen: Screen = homeScreen.toBuilder().setSections(0, hero.toBuilder().setTiles(0, tile)).build()
        val seen = homeSeen().copy(screen = screen)
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            CompositionLocalProvider(LocalLayoutDirection provides way) { Brand { Home(shell, seen) } }
        }
        settle()
        shell.answerWhere(200, filmDetail.toBuilder().setAge(mark(label, tone)).build().toByteArray()) { it == "/v1/titles/movie/101" }
        settle()
        assertEquals("no age ticket on Home hero line", 0, compose.onAllNodesWithText(label, useUnmergedTree = true).fetchSemanticsNodes().size)
        assertTrue(compose.onAllNodesWithText("Thriller", substring = true, useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty())
        keep(name)
    }

    /** Every published label at once, over a bright and a dark ground. */
    @OptIn(ExperimentalLayoutApi::class)
    @Test
    fun `render every ticket`() {
        val labels = listOf(
            "U", "PG", "12", "12A", "15", "18", "R18", "G", "PG-13", "R", "NC-17", "TV-Y", "TV-Y7", "TV-G",
            "TV-PG", "TV-14", "TV-MA", "All", "8+", "12+", "15+", "16+", "18+", "NR",
        )
        compose.setContent {
            Brand {
                Column {
                    for (ground in listOf(listOf(Color(0xFFFFF3C4), Color(0xFF7CC7FF)), listOf(Color(0xFF05070C), Color(0xFF24304A)))) {
                        FlowRow(
                            Modifier.fillMaxWidth().background(Brush.horizontalGradient(ground)).padding(20.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                            verticalArrangement = Arrangement.spacedBy(14.dp),
                        ) { labels.forEach { AgeTicket(it, AgeInk.ofLabel(it), 22.sp) } }
                    }
                }
            }
        }
        settle()
        labels.forEach { assertEquals(it, 2, compose.onAllNodesWithText(it).fetchSemanticsNodes().size) }
        keep("android-every-ticket.png")
    }
}

private fun SemanticsNode.box() = boundsInWindow.let {
    android.graphics.Rect(it.left.toInt(), it.top.toInt(), it.right.toInt(), it.bottom.toInt())
}
