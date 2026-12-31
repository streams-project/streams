package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.unit.Density
import contract.v1.Tile
import org.junit.After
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
}
