package streams.phone

import androidx.activity.ComponentActivity
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextReplacement
import contract.v1.Profile
import contract.v1.ProfileLimits
import contract.v1.ProfileSettings
import contract.v1.ProfileUpdate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import streams.phone.profiles.EditProfile
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Brand
import streams.shared.fill

/** The page has no button to save with, so whatever is changed on it has to reach the server by itself. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xxhdpi")
class EditProfileSavingTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private class Asked(val update: ProfileUpdate, val reply: (Int, ByteArray) -> Unit)

    private class Keeping(seen: Seen, val base: Showing = Showing(seen)) : Shell by base {
        val sent = mutableListOf<Asked>()
        val kept = mutableListOf<Profile>()
        val spoken = mutableListOf<String?>()

        override fun send(method: String, path: String, body: ByteArray, reply: (Int, ByteArray) -> Unit) {
            assertEquals("PATCH /v1/profiles/p2", "$method $path")
            sent += Asked(ProfileUpdate.parseFrom(body), reply)
        }

        override fun keep(profile: Profile) { kept += profile }
        override fun speak(language: String?) { spoken += language }
    }

    private val person = Profile.newBuilder().setId("p2").setName("Rose").build()
    private val shell = Keeping(Seen(words = words, language = "en", active = "p1", profiles = listOf(person)))
    private var left = 0
    private var open by mutableStateOf(true)

    private fun show() {
        compose.setContent {
            Brand { if (open) EditProfile(shell, shell.seen.value, person) { left++; open = false } }
        }
        compose.waitForIdle()
    }

    private fun type(name: String) = compose.onNodeWithContentDescription(words.getValue("profile.name")).run {
        // Focusing directly avoids triggering the platform magnifier on a second edit.
        performSemanticsAction(SemanticsActions.RequestFocus)
        performTextReplacement(name)
    }

    private fun arrow() {
        compose.onNodeWithContentDescription(words.getValue("common.back")).performClick()
        compose.waitForIdle()
    }

    private fun answer(status: Int, name: String) {
        compose.runOnIdle { shell.sent.last().reply(status, person.toBuilder().setName(name).build().toByteArray()) }
        compose.waitForIdle()
    }

    @Test
    fun `a delayed settings read preserves the switch touched while it was pending`() {
        val active = Showing(shell.seen.value.copy(active = person.id))
        compose.setContent { Brand { EditProfile(active, active.seen.value, person) {} } }
        val next = compose.onNode(hasText(words.getValue("settings.autoplay_next")) and hasClickAction())
        val previews = compose.onNode(hasText(words.getValue("settings.autoplay_previews")) and hasClickAction())
        next.performScrollTo().performClick()

        val settings = ProfileSettings.newBuilder().setAutoplayNext(true).setAutoplayPreviews(false).build()
        compose.runOnIdle {
            active.answerWhere(200, settings.toByteArray()) { it == "/v1/profiles/me/settings" }
        }
        val off = SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, words.getValue("settings.off"))
        next.assert(off)
        previews.assert(off)
    }

    @Test
    fun `a name typed and left with the arrow is saved, and nothing else is sent with it`() {
        show()
        type("Rosalind")
        assertEquals("nothing is sent while it is being typed", 0, shell.sent.size)
        arrow()
        assertEquals(1, shell.sent.size)
        assertEquals(ProfileUpdate.newBuilder().setName("Rosalind").build(), shell.sent.single().update)
        assertEquals("the page waits for the answer", 0, left)
        answer(200, "Rosalind")
        assertEquals(1, left)
        assertEquals(listOf("Rosalind"), shell.kept.map { it.name })
        assertEquals("leaving sent it again", 1, shell.sent.size)
    }

    @Test
    fun `the system's own way back saves it too`() {
        show()
        type("Rosalind")
        compose.runOnUiThread { compose.activity.onBackPressedDispatcher.onBackPressed() }
        compose.waitForIdle()
        assertEquals("Rosalind", shell.sent.single().update.name)
        answer(200, "Rosalind")
        assertEquals(1, left)
    }

    @Test
    fun `Done on the keyboard saves it and stays on the page`() {
        show()
        type("Rosalind")
        compose.onNodeWithContentDescription(words.getValue("profile.name")).performImeAction()
        compose.waitForIdle()
        answer(200, "Rosalind")
        assertEquals("Rosalind", shell.sent.single().update.name)
        assertEquals(0, left)
        arrow()
        assertEquals("a name already kept is not sent again", 1, shell.sent.size)
        assertEquals(1, left)
    }

    @Test
    fun `Back waits for a revert typed while the first name is being saved`() {
        show()
        type("Rosa")
        compose.onNodeWithContentDescription(words.getValue("profile.name")).performImeAction()
        compose.waitForIdle()

        type("Rose")
        arrow()
        assertEquals(listOf("Rosa"), shell.sent.map { it.update.name })
        assertEquals(0, left)

        answer(200, "Rosa")
        assertEquals(listOf("Rosa", "Rose"), shell.sent.map { it.update.name })
        assertEquals(0, left)
        answer(200, "Rose")
        assertEquals("Rose", shell.kept.last().name)
        assertEquals(1, left)
    }

    @Test
    fun `a reply for the same text cannot finish a later name save`() {
        show()
        for (name in listOf("Rosa", "Rosalind")) {
            type(name)
            compose.onNodeWithContentDescription(words.getValue("profile.name")).performImeAction()
            compose.waitForIdle()
        }

        type("Rosa")
        arrow()
        answer(200, "Rosa")
        assertEquals(0, left)
        assertEquals(listOf("Rosa", "Rosalind"), shell.sent.map { it.update.name })
        answer(200, "Rosalind")
        assertEquals(listOf("Rosa", "Rosalind", "Rosa"), shell.sent.map { it.update.name })
        answer(500, "")
        compose.onNodeWithText(words.getValue("error.try_again")).assertIsDisplayed()
        assertEquals(0, left)
    }

    @Test
    fun `a page taken away with a name half typed still sends it`() {
        show()
        type("Rosalind")
        open = false
        compose.waitForIdle()
        assertEquals("Rosalind", shell.sent.single().update.name)
    }

    @Test
    fun `a refused name is said under the field, and a second back leaves`() {
        show()
        type("Rosalind")
        arrow()
        answer(500, "")
        compose.onNodeWithText(words.getValue("error.try_again")).assertIsDisplayed()
        assertEquals(0, left)
        arrow()
        assertEquals(1, left)
    }

    @Test
    fun `an empty name is refused here and never sent`() {
        show()
        type("  ")
        arrow()
        compose.onNodeWithText(words.getValue("error.name")).assertIsDisplayed()
        assertEquals(0, left)
        assertEquals(0, shell.sent.size)
        arrow()
        assertEquals(1, left)
        assertEquals(0, shell.sent.size)
    }

    @Test
    fun `the Kids switch is saved when it is turned, and goes back when it is refused`() {
        show()
        // The switch is on the page of what the profile may watch, as on the iPhone.
        val limits = ProfileLimits.newBuilder().setAgeRating("12").build().toByteArray()
        compose.runOnIdle { shell.base.answerWhere(200, limits) { it == "/v1/profiles/p2/limits" } }
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("profile.age.limit").fill("age", "12")).performScrollTo().performClick()
        compose.waitForIdle()
        val kids = compose.onNodeWithContentDescription(words.getValue("profile.add.kids"))
        kids.performScrollTo().performClick()
        compose.waitForIdle()
        assertTrue(shell.sent.single().update.let { it.kids && !it.hasName() })
        answer(500, "")
        compose.onNodeWithText(words.getValue("error.try_again")).assertIsDisplayed()
        kids.performClick()
        compose.waitForIdle()
        assertTrue("it had gone back to off, so a second turn asks for on again", shell.sent.last().update.kids)
        assertFalse(shell.sent.last().update.hasName())
    }
}
