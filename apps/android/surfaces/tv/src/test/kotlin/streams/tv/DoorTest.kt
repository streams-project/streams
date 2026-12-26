package streams.tv

import android.content.Context
import android.view.View
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.NativeKeyEvent
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performKeyPress
import contract.Address
import contract.v1.PublicTitles
import contract.v1.TitleDetail
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.Reel
import streams.ports.Seen

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class DoorTest {
    @get:Rule val compose = createComposeRule()

    private val book: Map<String, String> by lazy {
        readWords(File(repoRoot(), "strings/en.json"))
    }

    private val stubReel = object : Reel {
        override fun picture(context: Any, url: String, loop: Boolean, ready: () -> Unit, ended: () -> Unit): Any =
            View(context as Context)
        override fun play(picture: Any, on: Boolean) = Unit
        override fun release(picture: Any) = Unit
        override fun hold(still: Boolean) = Unit
    }

    private fun press(code: Int) {
        compose.onRoot().performKeyPress(KeyEvent(NativeKeyEvent(android.view.KeyEvent.ACTION_DOWN, code)))
        compose.waitForIdle()
    }

    private fun right() = press(android.view.KeyEvent.KEYCODE_DPAD_RIGHT)
    private fun left() = press(android.view.KeyEvent.KEYCODE_DPAD_LEFT)
    private fun ok() = press(android.view.KeyEvent.KEYCODE_DPAD_CENTER)

    private fun wordsOnScreen(): List<String> =
        HeardScreen.words(compose.onRoot().fetchSemanticsNode()).map { it.label }

    @Test
    fun `door never shows a home pill and opens sign in on OK`() {
        val seen = Seen(server = "https://example.test", words = book, accountsRequired = true)
        val shell = Watching(seen, stubReel)
        val opening = OpeningState().apply { over() }
        compose.setContent { Door(shell, seen, opening) }
        compose.waitForIdle()

        val homeWord = book.getValue("nav.home")
        assertFalse("door must never draw a guest nav.home pill", homeWord in wordsOnScreen())

        right()
        ok()
        assertEquals(listOf(Address.SIGN_IN), shell.went)
    }

    @Test
    fun `door navigates directly from JOIN to the first trending card on Right`() {
        val seen = Seen(server = "https://example.test", words = book, accountsRequired = true)
        val shell = Watching(seen, stubReel)
        val opening = OpeningState().apply { over() }
        compose.setContent { Door(shell, seen, opening) }
        compose.waitForIdle()

        val titles = PublicTitles.newBuilder().addTitles(
            TitleDetail.newBuilder().setTitle(keyOf("movie:1")).setName("Lantern Hill"),
        ).build()
        shell.answer(200, titles.toByteArray())
        compose.waitForIdle()

        right() // JOIN -> TitleCard 1
        assertTrue("expected trending card name on screen: ${wordsOnScreen()}", "Lantern Hill" in wordsOnScreen())
        ok()
        assertEquals(listOf(Address.SIGN_IN), shell.went)
    }
}
