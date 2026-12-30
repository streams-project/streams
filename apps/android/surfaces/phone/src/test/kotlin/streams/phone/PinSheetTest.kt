package streams.phone

import androidx.activity.ComponentActivity
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performTextInput
import contract.v1.Profile
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import streams.phone.profiles.PinSheet
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Brand

/** The sheet stays up until the server has answered, or a refusal is said to nobody. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xxhdpi")
class PinSheetTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private class Speaking(val base: Showing) : Shell by base {
        val spoken = mutableListOf<String?>()
        override fun speak(language: String?) { spoken += language }
    }

    private val person = Profile.newBuilder().setId("p2").setName("Rose").setHasPin(true).setLanguage("ar").build()
    private val shell = Speaking(Showing(Seen(words = words, language = "en", active = "p1", profiles = listOf(person))))
    private var left = 0
    private var open by mutableStateOf(true)

    private fun show() {
        compose.setContent {
            val seen by shell.seen.collectAsState()
            Brand { if (open) PinSheet(shell, seen, person) { left++; open = false } }
        }
        compose.waitForIdle()
    }

    private fun type(pin: String) {
        compose.onNodeWithContentDescription(words.getValue("say.pin")).performTextInput(pin)
        compose.waitForIdle()
    }

    private fun core(next: (Seen) -> Seen) {
        compose.runOnIdle { shell.base.show(next(shell.seen.value)) }
        compose.waitForIdle()
    }

    private fun refuse(why: String?) = core { it.copy(notice = why, notices = it.notices + 1) }

    private fun sent() = shell.base.acted.map { it.enterProfile.pin }

    @Test
    fun `a refused PIN keeps the sheet, clears the digits and says the notice's own words`() {
        show()
        type("1234")
        assertEquals(listOf("1234"), sent())
        assertEquals("the sheet left before the server answered", 0, left)

        val locked = words.getValue("error.rate_limited")
        refuse(locked)
        compose.onNodeWithText(locked).assertIsDisplayed()
        compose.onAllNodesWithText(words.getValue("error.pin_wrong")).assertCountEquals(0)
        compose.onAllNodesWithText("•").assertCountEquals(0)
        assertEquals(0, left)
        assertEquals("a refused PIN changed the language", emptyList<String?>(), shell.spoken)

        type("5678")
        assertEquals(listOf("1234", "5678"), sent())
        compose.onAllNodesWithText(locked).assertCountEquals(0)
    }

    @Test
    fun `a refusal without words of its own is a wrong PIN`() {
        show()
        type("1234")
        refuse(null)
        compose.onNodeWithText(words.getValue("error.pin_wrong")).assertIsDisplayed()
    }

    @Test
    fun `an accepted PIN closes the sheet and speaks the profile's language`() {
        show()
        type("1234")
        core { it.copy(active = "p2") }
        assertEquals(1, left)
        assertEquals(listOf<String?>("ar"), shell.spoken)
    }

    @Test
    fun `a notice said before a PIN was sent is not its answer`() {
        show()
        refuse(words.getValue("error.try_again"))
        compose.onAllNodesWithText(words.getValue("error.try_again")).assertCountEquals(0)
        type("1234")
        assertEquals(listOf("1234"), sent())
        assertEquals(0, left)
    }
}
