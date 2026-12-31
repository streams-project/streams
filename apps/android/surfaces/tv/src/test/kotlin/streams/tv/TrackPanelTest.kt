package streams.tv

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import contract.v1.Track
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.Seen

private fun track(id: String, lang: String, on: Boolean): Track =
    Track.newBuilder().setId(id).setLang(lang).setSelected(on).build()

/** The sound and the subtitles that are chosen are marked in white. The accent is for how far a film has played. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class TrackPanelTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Test
    fun `what is chosen is marked in white and not in the accent`() {
        val seen = Seen(
            words = mapOf("player.audio" to "Audio", "player.subtitles" to "Subtitles", "player.speed" to "Speed"),
            language = "en",
            audio = listOf(track("a1", "en", true), track("a2", "ar", false)),
            text = (1..12).map { track("t$it", listOf("en", "fr", "de", "es", "it", "pt", "nl", "sv", "da", "fi", "pl", "tr")[it - 1], it == 1) },
        )
        val panel = TrackPanelState().apply { show(seen); column = 1; line = 3 }
        compose.setContent { TrackPanel(panel, seen, emptyList()) }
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
