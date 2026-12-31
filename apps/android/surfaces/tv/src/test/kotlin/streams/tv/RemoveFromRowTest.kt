package streams.tv

import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import contract.v1.Resume
import contract.v1.Target
import contract.v1.TitleDetail
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.ActionCommand
import streams.ports.CommandHide
import streams.ports.Seen
import streams.ports.titleKey
import streams.shared.Speaking

/** A title begun and not wanted is taken out of Continue Watching from its own page. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class RemoveFromRowTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.digits = "latn"
        Speaking.code = "en"
    }

    private val book: Map<String, String> by lazy { readWords(File(repoRoot(), "strings/en.json")) }
    private val remove by lazy { book.getValue("row.continue.remove") }

    private fun press(code: Int, times: Int = 1) = repeat(times) {
        compose.activity.window.decorView.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        compose.waitForIdle()
    }

    private fun shown(word: String): Boolean = runCatching {
        compose.onNodeWithText(word, useUnmergedTree = true).assertExists()
    }.isSuccess

    private fun open(film: TitleDetail): Watching {
        val seen = Seen(words = book, language = "en", route = route(Target.TARGET_TITLE, title = film.title), detail = film)
        val shell = Watching(seen)
        compose.setContent { TitlePage(shell, seen) }
        compose.waitForIdle()
        return shell
    }

    private fun film() = TitleDetail.newBuilder().setTitle(titleKey("movie:1")).setName("Lantern Hill")

    @Test fun `a title partly watched can be removed from its row`() {
        val begun = film().setResume(Resume.newBuilder().setPositionS(600)).build()
        val shell = open(begun)
        assertTrue("there is no line to remove it", shown(remove))
        // Play, My List, then the line.
        press(KeyEvent.KEYCODE_DPAD_DOWN, 2)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertEquals(listOf(ActionCommand(CommandHide(begun.title))), shell.acted)
        assertFalse("the line is still offered", shown(remove))
    }

    @Test fun `a title never begun offers no such line`() {
        open(film().build())
        assertFalse(shown(remove))
    }
}
