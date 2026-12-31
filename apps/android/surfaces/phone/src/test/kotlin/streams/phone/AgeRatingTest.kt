package streams.phone

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import contract.v1.Confirm
import contract.v1.Profile
import contract.v1.ProfileLimits
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import streams.phone.profiles.EditProfile
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Brand
import streams.shared.Speaking
import streams.shared.fill

/** The age a profile may watch up to is chosen on its own page, and the server has the last word. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xxhdpi")
class AgeRatingTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.arabicDigits = false
        Speaking.digits = "latn"
    }

    private class Sent(val line: String, val body: ByteArray, val reply: (Int, ByteArray) -> Unit)

    private class Keeping(seen: Seen, val under: Showing = Showing(seen)) : Shell by under {
        val sent = mutableListOf<Sent>()
        override fun send(method: String, path: String, body: ByteArray, reply: (Int, ByteArray) -> Unit) {
            sent += Sent("$method $path", body, reply)
        }
    }

    private val book: Map<String, String> by lazy { readWords("en") }
    private fun word(key: String) = book.getValue(key)
    private fun upTo(age: String) = word("profile.age.limit").fill("age", age)

    private val blocked = listOf("The Vault")

    private fun open(kids: Boolean = false, rating: String = "12", status: Int = 200): Keeping {
        val person = Profile.newBuilder().setId("p2").setName("Rose").setKids(kids).build()
        val shell = Keeping(Seen(words = book, language = "en", active = "p1", profiles = listOf(person)))
        compose.setContent { Brand { EditProfile(shell, shell.seen.value, person) {} } }
        compose.waitForIdle()
        limits(shell, rating, status)
        return shell
    }

    /** Answers the oldest question about the limits that is still waiting. */
    private fun limits(shell: Keeping, rating: String, status: Int = 200) {
        val body = ProfileLimits.newBuilder().setAgeRating(rating).addAllBlockedTitles(blocked).build()
        compose.runOnIdle { shell.under.answerWhere(status, body.toByteArray()) { it == "/v1/profiles/p2/limits" } }
        compose.waitForIdle()
    }

    private fun tap(text: String) {
        compose.onNodeWithText(text).performClick()
        compose.waitForIdle()
    }

    private fun openAges(shown: String) {
        compose.onNodeWithText(shown).performScrollTo()
        tap(shown)
    }

    private fun shown(text: String): Boolean = runCatching { compose.onNodeWithText(text).assertExists() }.isSuccess

    private fun answer(shell: Keeping, status: Int) {
        compose.runOnIdle { shell.sent.last().reply(status, ByteArray(0)) }
        compose.waitForIdle()
    }

    @Test fun `the level chosen is sent with the blocked titles as they were`() {
        val shell = open()
        openAges(upTo("12"))
        tap(upTo("15"))
        assertEquals("PUT /v1/profiles/p2/limits", shell.sent.single().line)
        val asked = ProfileLimits.parseFrom(shell.sent.single().body)
        assertEquals("15", asked.ageRating)
        assertEquals(blocked, asked.blockedTitlesList)
        answer(shell, 200)
        compose.onNodeWithContentDescription(word("common.back")).performClick()
        compose.waitForIdle()
        assertEquals(true, shown(upTo("15")))
    }

    @Test fun `a server that wants the password is given it, then asked again`() {
        val shell = open()
        openAges(upTo("12"))
        tap(word("profile.age.18"))
        answer(shell, 403)
        compose.onNodeWithContentDescription(word("signin.password")).performTextInput("hunter2")
        tap(word("common.next"))
        assertEquals("POST /v1/auth/confirm", shell.sent.last().line)
        assertEquals("hunter2", Confirm.parseFrom(shell.sent.last().body).password)
        answer(shell, 200)
        assertEquals("PUT /v1/profiles/p2/limits", shell.sent.last().line)
        assertEquals("18", ProfileLimits.parseFrom(shell.sent.last().body).ageRating)
    }

    @Test fun `a refused change is said, and the level stays what it was`() {
        val shell = open()
        openAges(upTo("12"))
        tap(upTo("15"))
        answer(shell, 500)
        assertEquals(true, shown(word("error.try_again")))
        compose.onNodeWithContentDescription(word("common.back")).performClick()
        compose.waitForIdle()
        assertEquals(true, shown(upTo("12")))
    }

    @Test fun `a Kids profile is offered the two levels for children`() {
        open(kids = true, rating = "U")
        openAges(word("profile.age.kids"))
        assertEquals(true, shown(upTo("PG")))
        assertEquals(false, shown(upTo("12")))
        assertEquals(false, shown(word("profile.age.18")))
    }

    @Test fun `a server that will not say the limits does not take the Kids switch with it`() {
        open(status = 500)
        compose.onNodeWithContentDescription(word("profile.add.kids")).assertExists()
    }

    @Test fun `a password step that was left sends nothing when its answer comes`() {
        val shell = open()
        openAges(upTo("12"))
        tap(word("profile.age.18"))
        answer(shell, 403)
        compose.onNodeWithContentDescription(word("signin.password")).performTextInput("hunter2")
        tap(word("common.next"))
        tap(word("common.cancel"))
        answer(shell, 200)
        assertEquals(listOf("PUT /v1/profiles/p2/limits", "POST /v1/auth/confirm"), shell.sent.map { it.line })
    }

    @Test fun `an answer asked for before a new level was picked does not undo it`() {
        val shell = open(kids = true, rating = "PG")
        openAges(word("profile.age.kids"))
        compose.onNodeWithContentDescription(word("profile.add.kids")).performScrollTo().performClick()
        compose.waitForIdle()
        // No longer a child's: the limits are asked again, and the answer is slow to come.
        val grown = Profile.newBuilder().setId("p2").setName("Rose").build()
        compose.runOnIdle { shell.sent.last().reply(200, grown.toByteArray()) }
        compose.waitForIdle()
        compose.onNodeWithText(upTo("15")).performScrollTo()
        tap(upTo("15"))
        answer(shell, 200)
        limits(shell, "PG")
        compose.onNodeWithContentDescription(word("common.back")).performClick()
        compose.waitForIdle()
        assertEquals(true, shown(upTo("15")))
    }
}
