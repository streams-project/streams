package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A white button that cannot be pressed yet fades as a whole, so its word stays as dark as it was. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class DimmedTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Test
    fun `the word on a button that cannot be pressed is still read`() {
        compose.setContent {
            Box(Modifier.fillMaxSize().background(Color.Black)) {
                Column {
                    LightButton("HIH", enabled = false) {}
                    FinishButton("IHI", enabled = false, working = false) {}
                }
            }
        }
        compose.waitForIdle()
        val page = compose.runOnIdle {
            val view = compose.activity.window.decorView.rootView
            Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888).also { view.draw(Canvas(it)) }
        }
        for (word in listOf("HIH", "IHI")) {
            val box = compose.onNodeWithText(word).fetchSemanticsNode().boundsInRoot
            val middle = box.center.y.toInt()
            // The middle of the button only: the round ends show the black page.
            val across = (box.left.toInt() + 48 until box.right.toInt() - 48).map { page.getPixel(it, middle) and 0xFF }
            assertTrue("$word: the plate is drawn dimmed, ${across.max()}", across.max() in 90..115)
            assertTrue("$word: the ink is drawn as dark as on a live button, ${across.min()}", across.min() < 15)
        }
    }
}
