package streams.tv

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import contract.v1.Episode
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** How far an episode was watched is drawn inside the focus ring, so the ring does not cover it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class WatchedLineTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Test fun `the watched line is clear of the ring round the card in focus`() {
        val watched = Episode.newBuilder().setNumber(1).setName("Low Tide").setPercent(65).build()
        compose.setContent {
            Box(Modifier.fillMaxSize()) { EpisodeCard(emptyMap(), watched, "Episode 1", on = true, Modifier) }
        }
        compose.waitForIdle()
        val page = compose.activity.window.decorView
        val drawn = Bitmap.createBitmap(page.width, page.height, Bitmap.Config.ARGB_8888)
        compose.runOnIdle { page.draw(Canvas(drawn)) }
        // The still starts at 775 and is 261 high on the 1920 wide page. Thirteen above its foot is
        // well inside the ring, which is four thick.
        val pixel = drawn.getPixel(drawn.width * (775 + 40) / 1920, drawn.width * (261 - 13) / 1920)
        val red = android.graphics.Color.red(pixel)
        val blue = android.graphics.Color.blue(pixel)
        assertTrue("red $red, blue $blue where the watched line should be", blue > 200 && red < 100)
    }
}
