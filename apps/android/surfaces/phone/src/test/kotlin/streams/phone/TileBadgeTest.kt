package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.LayoutDirection
import contract.v1.Badge
import contract.v1.BadgeKind
import contract.v1.Tile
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
import streams.shared.Speaking

/**
 * The "New" mark on a phone tile sits at the middle of the tile's foot, matching iPhone and the
 * layout reference, rather than in the top corner.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class TileBadgeTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Test
    fun `the new mark sits at the bottom centre of a tile`() {
        val tile = Tile.newBuilder()
            .setTitle(requireNotNull(titleKey("movie:1")))
            .setName("F")
            .addBadges(Badge.newBuilder().setKind(BadgeKind.BADGE_KIND_NEW))
            .build()
        compose.setContent {
            Brand(BrandType, ground = Color.Black) {
                Box(Modifier.fillMaxSize().background(Color.Black)) {
                    Box(Modifier.align(AbsoluteAlignment.TopLeft)) {
                        TileCard(tile, rank = null, percent = null, words = mapOf("badge.new" to "New"), open = {})
                    }
                }
            }
        }
        compose.waitForIdle()
        val bmp = compose.runOnIdle {
            val view = compose.activity.window.decorView.rootView
            Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888).also { view.draw(Canvas(it)) }
        }
        // Accent is #2f6bff (strong blue, much higher B than R).
        fun isAccent(x: Int, y: Int): Boolean {
            val px = bmp.getPixel(x, y)
            return android.graphics.Color.blue(px) > 180 && android.graphics.Color.red(px) < 120
        }
        val tileW = (119 * 2) // xhdpi = 2 px/dp
        val tileH = (166.6f * 2).toInt()
        val bounds = compose.onNodeWithText("New", useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
        val midX = ((bounds.left + bounds.right) / 2f).toInt()
        assertTrue(
            "New badge must sit horizontally centred (midX=$midX, tileW=$tileW)",
            kotlin.math.abs(midX - tileW / 2) <= 6,
        )
        assertTrue(
            "New badge must sit at the bottom of the tile (bottom=${bounds.bottom}, tileH=$tileH)",
            bounds.bottom >= tileH - 12 && bounds.top >= tileH - 48,
        )
        // Also confirm the badge's accent pill actually painted along the tile's foot.
        var footAccent = 0
        for (y in (tileH - 36) until tileH) {
            for (x in (tileW / 2 - 20) until (tileW / 2 + 20)) {
                if (isAccent(x, y)) footAccent++
            }
        }
        assertTrue("New badge should paint accent pixels at the bottom centre (count=$footAccent)", footAccent > 100)
    }

    @Test
    fun `ranked badge in Arabic RTL lays hash to the right of Arabic digit`() {
        val prevDigits = Speaking.digits
        val prevCode = Speaking.code
        Speaking.digits = "arab"
        Speaking.code = "ar"
        try {
            val tile = Tile.newBuilder()
                .setTitle(requireNotNull(titleKey("movie:2")))
                .setName("F")
                .build()
            compose.setContent {
                CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) {
                    Brand(BrandType, ground = Color.Black) {
                        Box(Modifier.fillMaxSize().background(Color.Black)) {
                            TileCard(tile, rank = 1, percent = null, words = mapOf("badge.ranked" to "#{rank}"), open = {})
                        }
                    }
                }
            }
            compose.waitForIdle()
            val text = "#\u2068\u0661\u2069"
            compose.onNodeWithText(text, useUnmergedTree = true).assertExists()
            val layoutResult = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
            compose.onNodeWithText(text, useUnmergedTree = true)
                .fetchSemanticsNode()
                .config[androidx.compose.ui.semantics.SemanticsActions.GetTextLayoutResult]
                .action?.invoke(layoutResult)
            assertTrue("Expected text layout result for ranked badge", layoutResult.isNotEmpty())
            val res = layoutResult.first()
            val hashBox = res.getBoundingBox(0)
            val digitBox = res.getBoundingBox(2)
            assertTrue(
                "In Arabic RTL, '#' (left=${hashBox.left}) must sit to the right of '١' (left=${digitBox.left})",
                hashBox.left > digitBox.left,
            )
        } finally {
            Speaking.digits = prevDigits
            Speaking.code = prevCode
        }
    }
}
