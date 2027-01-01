package streams.tv

import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onRoot
import contract.v1.GateView
import contract.v1.Profile
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.SectionKind
import contract.v1.Target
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
import streams.ports.Seen
import streams.ports.after
import streams.tv.browse.BrowseView

/** Who is watching, asked again after time away: over whatever is up, and no way round it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class IdlePickerTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private val book by lazy { readWords(File(repoRoot(), "strings/en.json")) }

    private fun person(id: String, name: String, pin: Boolean = false) =
        Profile.newBuilder().setId(id).setName(name).setHasPin(pin).build()

    private fun heard(): List<String> =
        HeardScreen.words(compose.onRoot().fetchSemanticsNode()).map { it.label }

    private fun page(view: View = compose.activity.window.decorView): Boolean = view is BrowseView ||
        (view is ViewGroup && (0 until view.childCount).any { page(view.getChildAt(it)) })

    private fun press(code: Int) {
        compose.activity.window.decorView.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        compose.waitForIdle()
    }

    private fun Watching.hear(view: contract.v1.View.Builder) {
        show(seen.value.after(view.build()))
        compose.waitForIdle()
    }

    private fun gate(ask: Boolean) = contract.v1.View.newBuilder().setGate(GateView.newBuilder().setAsk(ask))

    @Test
    fun `the picker stands in place of the page and back stays on it`() {
        val shell = Watching(
            Seen(
                words = book,
                server = "http://box",
                active = "p1",
                sessionScope = "u1/p1",
                profiles = listOf(person("p1", "Ada"), person("p2", "Bo", pin = true)),
                route = route(target = Target.TARGET_HOME),
                screen = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_HOME)
                    .addSections(section("one", SectionKind.SECTION_KIND_ROW, "Picked", listOf(tile("North Road", keyOf("movie:7")))))
                    .build(),
            ),
        )
        compose.setContent { Television(shell) }
        compose.waitForIdle()
        assertTrue("the page is up first", page())

        shell.hear(gate(true))
        val who = book.getValue("profiles.choose")
        assertTrue("${heard()}", heard().any { who in it })
        assertFalse("the page is still under it", page())

        // Back closes a PIN that is asked for, and is not a way out of the picker itself.
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertFalse("the PIN is asked for: ${heard()}", heard().any { who in it })
        press(KeyEvent.KEYCODE_BACK)
        press(KeyEvent.KEYCODE_BACK)
        press(KeyEvent.KEYCODE_BACK)
        assertEquals(emptyList<String>(), shell.went)
        assertTrue("${heard()}", heard().any { who in it })

        shell.hear(contract.v1.View.newBuilder())
        assertTrue(heard().any { who in it })

        // A PIN half typed is gone when it asks anew.
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertFalse(heard().any { who in it })
        shell.hear(gate(false))
        assertTrue("the page that was up is back", page())
        shell.hear(gate(true))
        assertTrue("${heard()}", heard().any { who in it })
    }
}
