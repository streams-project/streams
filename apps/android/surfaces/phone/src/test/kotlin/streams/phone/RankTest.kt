package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.absolutePadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import contract.v1.Tile
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.titleKey
import streams.shared.Brand
import streams.shared.BrandType
import streams.shared.PlainType
import streams.shared.Speaking

/**
 * The big numerals of a Top 10 row are one set of drawings, 1 to 10, whatever digits, face and text
 * size the language brings. What is said of the place keeps the language's digits.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class RankTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private var first by mutableStateOf(1)
    private var arabic by mutableStateOf(false)

    @After fun latinDigits() { Speaking.digits = "latn" }

    private fun page(): Bitmap {
        compose.waitForIdle()
        return compose.runOnIdle {
            val view = compose.activity.window.decorView.rootView
            Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888).also { view.draw(Canvas(it)) }
        }
    }

    @Test
    fun `the numerals are the same drawings in every language`() {
        val tile = Tile.newBuilder().setTitle(requireNotNull(titleKey("movie:1"))).setName("F").build()
        compose.setContent {
            val density = LocalDensity.current
            key(first, arabic) {
                Brand(if (arabic) PlainType else BrandType, Color.Black) {
                    CompositionLocalProvider(LocalDensity provides Density(density.density, if (arabic) 1.15f else 1f)) {
                        Box(Modifier.fillMaxSize().background(Color.Black)) {
                            Column {
                                for (rank in first..first + 4) {
                                    // The name on a tile with no artwork is set in the language's own face, so there is none.
                                    RankedTileCard(rank, tile.toBuilder().clearName().build(), mapOf("say.ranked" to "{rank}")) {}
                                }
                            }
                        }
                    }
                }
            }
        }
        val firstFive = page()
        for (from in listOf(1, 6)) {
            compose.runOnIdle { Speaking.digits = "latn"; arabic = false; first = from }
            val plain = page()
            if (from == 6) assertFalse("two places are drawn alike", plain.sameAs(firstFive))
            compose.runOnIdle { Speaking.digits = "arab"; arabic = true }
            assertTrue("places from $from are drawn otherwise in Arabic", plain.sameAs(page()))
        }
        compose.onAllNodesWithContentDescription("\u2068\u0661\u0660\u2069").assertCountEquals(1)
    }

    @Test
    fun `every place is whole, stands at its tile's side and is drawn by its edge alone`() {
        var rank by mutableStateOf(1)
        var way by mutableStateOf(LayoutDirection.Ltr)
        compose.setContent {
            CompositionLocalProvider(LocalLayoutDirection provides way) {
                Box(Modifier.fillMaxSize().background(Color.Black)) {
                    RankNumeral(rank, Modifier.align(AbsoluteAlignment.TopLeft).absolutePadding(left = 20.dp, top = 20.dp).size(78.dp, 103.dp))
                }
            }
        }
        val dot = 2
        for (each in 1..10) {
            compose.runOnIdle { rank = each; way = LayoutDirection.Ltr }
            val ltrBmp = page()
            compose.runOnIdle { rank = each; way = LayoutDirection.Rtl }
            val rtlBmp = page()
            fun line(bmp: Bitmap, x: Int, y: Int) = android.graphics.Color.red(bmp.getPixel(x, y)) > 70
            for ((rtl, on) in listOf(false to ltrBmp, true to rtlBmp)) {
                val across = (0 until on.width).filter { x -> (0 until 300).any { y -> line(on, x, y) } }
                val down = (0 until 300).filter { y -> (0 until on.width).any { x -> line(on, x, y) } }
                val said = "$each, ${if (rtl) "right to left" else "left to right"}"
                assertTrue("$said is cut at its start: ${across.first()}", across.first() >= 20 * dot)
                assertTrue("$said is cut at its end: ${across.last()}", across.last() < 98 * dot)
                assertEquals("$said stands at its tile", if (rtl) 20 * dot else 98 * dot, if (rtl) across.first() else across.last() + 1, 3)
                assertEquals("$said is as high as its box", 103 * dot, down.last() + 1 - down.first(), 5)
                if (each == 4) {
                    val y = down.first() + (down.last() - down.first()) / 8
                    assertEquals("lines crossed near the top of the 4", 2, (1 until on.width).count { x -> line(on, x, y) && !line(on, x - 1, y) })
                }
            }
            // Same drawing shifted horizontally, never mirrored ("10" still reads 1 then 0).
            val ltrAcross = (0 until ltrBmp.width).filter { x -> (0 until 300).any { y -> line(ltrBmp, x, y) } }
            val rtlAcross = (0 until rtlBmp.width).filter { x -> (0 until 300).any { y -> line(rtlBmp, x, y) } }
            val down = (0 until 300).filter { y -> (0 until ltrBmp.width).any { x -> line(ltrBmp, x, y) } }
            val shift = ltrAcross.first() - rtlAcross.first()
            var sameShifted = 0
            var sameMirrored = 0
            var total = 0
            for (y in down.first()..down.last() step 4) {
                for (x in rtlAcross.first()..rtlAcross.last()) {
                    val shiftedX = x + shift
                    val mirroredX = ltrAcross.last() - (x - rtlAcross.first())
                    if (shiftedX in 0 until ltrBmp.width && mirroredX in 0 until ltrBmp.width) {
                        val rtlPx = line(rtlBmp, x, y)
                        total++
                        if (rtlPx == line(ltrBmp, shiftedX, y)) sameShifted++
                        if (rtlPx == line(ltrBmp, mirroredX, y)) sameMirrored++
                    }
                }
            }
            assertTrue("$each must keep its unmirrored shape right to left ($sameShifted/$total)",
                sameShifted * 10 >= total * 9)
            if (each != 8) {
                assertTrue("$each must not mirror right to left (shifted=$sameShifted, mirrored=$sameMirrored)",
                    sameShifted > sameMirrored)
            }
        }
    }

    private fun assertEquals(said: String, wanted: Int, found: Int, within: Int) =
        assertTrue("$said: wanted $wanted, found $found", kotlin.math.abs(wanted - found) <= within)
}
