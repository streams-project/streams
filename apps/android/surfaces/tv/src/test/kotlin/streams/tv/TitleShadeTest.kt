package streams.tv

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.unit.LayoutDirection
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The words of a title page lie on the picture, so their side of it is shaded however bright it is. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class TitleShadeTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    /** How bright a white picture is left where the line naming the cast ends, on the 1920 x 1080 page. */
    private fun behindTheCast(way: LayoutDirection): Int {
        compose.setContent {
            CompositionLocalProvider(LocalLayoutDirection provides way) {
                Box(Modifier.fillMaxSize().background(Color.White)) { TitleShade() }
            }
        }
        compose.waitForIdle()
        val page = compose.activity.window.decorView
        val drawn = Bitmap.createBitmap(page.width, page.height, Bitmap.Config.ARGB_8888)
        compose.runOnIdle { page.draw(Canvas(drawn)) }
        val end = drawn.width * 892 / 1920
        val x = if (way == LayoutDirection.Rtl) drawn.width - 1 - end else end
        return android.graphics.Color.red(drawn.getPixel(x, drawn.height * 420 / 1080))
    }

    @Test fun `the cast line has shade behind it`() {
        val bright = behindTheCast(LayoutDirection.Ltr)
        assertTrue("white is left at $bright of 255 behind the words", bright < 90)
    }

    @Test fun `the shade is on the right in a right to left language`() {
        val bright = behindTheCast(LayoutDirection.Rtl)
        assertTrue("white is left at $bright of 255 behind the words", bright < 90)
    }
}
