package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The sound and the subtitles that are chosen are marked in white. The accent is for how far a film has played. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class TrackSheetTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Test
    fun `what is chosen is marked in white and not in the accent`() {
        compose.setContent {
            Box(Modifier.fillMaxSize().background(Color.Black)) {
                TrackOptionRow("English", chosen = true, chosenState = "") {}
            }
        }
        compose.waitForIdle()
        val page = compose.runOnIdle {
            val view = compose.activity.window.decorView.rootView
            Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888).also { view.draw(Canvas(it)) }
        }
        val dots = IntArray(page.width * page.height)
        page.getPixels(dots, 0, page.width, 0, 0, page.width, page.height)
        assertTrue("nothing was drawn", dots.any { it and 0xFF > 200 })
        val blue = dots.count { (it and 0xFF) - (it shr 16 and 0xFF) > 24 }
        assertTrue("$blue dots are drawn in the accent", blue == 0)
    }
}
