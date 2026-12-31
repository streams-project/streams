package streams.tv

import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import contract.v1.DeviceClass
import contract.v1.DeviceList
import contract.v1.DeviceSession
import contract.v1.ErrorBody
import contract.v1.ErrorCode
import contract.v1.Language
import contract.v1.LanguageList
import contract.v1.Profile
import contract.v1.ProfileSettings
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.Seen
import streams.shared.HttpReply
import streams.shared.Speaking

/** A change the server did not take is said, drawn and spoken, and is gone at the next move on. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class RefusedTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.digits = "latn"
        Speaking.code = "en"
    }

    private val book: Map<String, String> by lazy { readWords(File(repoRoot(), "strings/en.json")) }
    private val seen by lazy { Seen(words = book, language = "en", server = "http://box", active = "p1") }

    private fun press(code: Int, times: Int = 1) = repeat(times) {
        compose.activity.window.decorView.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        compose.waitForIdle()
    }

    private fun shown(word: String): Boolean = runCatching {
        compose.onNodeWithText(word, useUnmergedTree = true).assertExists()
    }.isSuccess

    private fun heard(): String =
        HeardScreen.under(compose.onRoot().fetchSemanticsNode()).firstOrNull { it.focusable }?.label.orEmpty()

    @Test fun `a delayed settings read preserves the playback choice already made`() {
        val shell = Watching(seen)
        compose.setContent { Settings(shell, seen) }
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        press(KeyEvent.KEYCODE_DPAD_CENTER)

        val initial = ProfileSettings.newBuilder().setAutoplayNext(true).setAutoplayPreviews(false).build()
        compose.runOnIdle {
            shell.answerWhere(200, initial.toByteArray()) { it == "/v1/profiles/me/settings" }
        }
        val off = book.getValue("settings.off")
        assertTrue("the first choice flipped back: ${heard()}", heard().contains(off))
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        assertTrue("the untouched setting did not load: ${heard()}", heard().contains(off))
    }

    /** Settings with one device listed, and "sign out" confirmed on it or on all the others. */
    private fun askToSignOut(shell: Watching, all: Boolean) {
        compose.setContent { Settings(shell, seen) }
        compose.waitForIdle()
        val devices = DeviceList.newBuilder()
            .addDevices(DeviceSession.newBuilder().setId("d1").setName("Den").setClass_(DeviceClass.DEVICE_CLASS_TV))
            .build().toByteArray()
        compose.runOnIdle { shell.answerWhere(404, ByteArray(0)) { it == "/v1/profiles/me/settings" } }
        compose.waitForIdle()
        compose.runOnIdle { shell.answerWhere(200, devices) { it == "/v1/devices" } }
        compose.waitForIdle()

        press(KeyEvent.KEYCODE_DPAD_DOWN, 4)
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        if (all) press(KeyEvent.KEYCODE_DPAD_DOWN)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        press(KeyEvent.KEYCODE_DPAD_UP)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
    }

    private fun signOutDevice(all: Boolean) {
        val shell = Watching(seen).apply { changesAnswered = 0 }
        askToSignOut(shell, all)
        assertEquals(listOf(if (all) "DELETE /v1/devices" else "DELETE /v1/devices?id=d1"), shell.sent)
        val word = book.getValue("error.no_server")
        assertTrue("the page says nothing when a device could not be signed out", shown(word))
        assertTrue("and it is not spoken: ${heard()}", heard().contains(word))

        press(KeyEvent.KEYCODE_DPAD_LEFT)
        press(KeyEvent.KEYCODE_DPAD_UP)
        assertTrue("it is still said in another section", !shown(word))
    }

    @Test fun `a device that could not be signed out is said`() = signOutDevice(all = false)

    @Test fun `other devices that could not be signed out are said`() = signOutDevice(all = true)

    private fun signOutAfterPassword(all: Boolean) {
        var proved = false
        val needed = ErrorBody.newBuilder().setCode(ErrorCode.ERROR_CODE_STEP_UP_REQUIRED).build().toByteArray()
        val shell = Watching(seen)
        shell.changeAnswer = { path ->
            if (path == "/v1/auth/confirm") proved = true
            if (proved) HttpReply(200, ByteArray(0)) else HttpReply(403, needed)
        }
        askToSignOut(shell, all)
        assertTrue("the password is not asked for", shown(book.getValue("settings.confirm_identity")))
        assertTrue("an outage is claimed", !shown(book.getValue("error.no_server")))
        password()
        val removal = if (all) "DELETE /v1/devices" else "DELETE /v1/devices?id=d1"
        assertEquals(listOf(removal, "POST /v1/auth/confirm", removal), shell.sent)
        assertTrue("the password page is still up", !shown(book.getValue("settings.confirm_identity")))
    }

    @Test fun `a device that needs the password first asks for it and is then signed out`() =
        signOutAfterPassword(all = false)

    @Test fun `signing out the other devices asks for the password first`() = signOutAfterPassword(all = true)

    @Test fun `Back on the password page leaves the device signed in`() {
        val needed = ErrorBody.newBuilder().setCode(ErrorCode.ERROR_CODE_STEP_UP_REQUIRED).build().toByteArray()
        val shell = Watching(seen).apply { changeAnswer = { HttpReply(403, needed) } }
        askToSignOut(shell, all = false)
        press(KeyEvent.KEYCODE_BACK)
        assertTrue(!shown(book.getValue("settings.confirm_identity")))
        assertEquals(listOf("DELETE /v1/devices?id=d1"), shell.sent)
        assertEquals(emptyList<String>(), shell.went)
    }

    private fun edit(): Watching {
        val person = Profile.newBuilder().setId("p2").setName("Sam").setMain(false).build()
        val shell = Watching(seen).apply { changesAnswered = 500 }
        compose.setContent { EditProfile(shell, seen, person) { shell.went += "left" } }
        compose.waitForIdle()
        val languages = LanguageList.newBuilder()
            .addLanguages(Language.newBuilder().setCode("en").setName("English"))
            .addLanguages(Language.newBuilder().setCode("fr").setName("French"))
            .build().toByteArray()
        compose.runOnIdle { shell.answerWhere(200, languages) { it == "/v1/languages" } }
        compose.waitForIdle()
        return shell
    }

    @Test fun `a profile that could not be deleted is said`() {
        val shell = edit()
        // Name, Language, Lock, Delete.
        press(KeyEvent.KEYCODE_DPAD_DOWN, 3)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        press(KeyEvent.KEYCODE_DPAD_UP)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertEquals(listOf("DELETE /v1/profiles/p2"), shell.sent)
        assertEquals(emptyList<String>(), shell.went)
        assertTrue(shown(book.getValue("error.try_again")))
        press(KeyEvent.KEYCODE_BACK)
        assertTrue("it is still said after Back", !shown(book.getValue("error.try_again")))
    }

    @Test fun `a language that could not be saved is said, and not on the name page later`() {
        val shell = edit()
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertEquals(listOf("PATCH /v1/profiles/p2"), shell.sent)
        assertTrue(shown(book.getValue("error.try_again")))
        press(KeyEvent.KEYCODE_BACK)
        press(KeyEvent.KEYCODE_DPAD_UP)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertTrue(shown(book.getValue("profile.name.help")))
        assertTrue("the name is blamed for a language", !shown(book.getValue("error.name")))
        assertTrue(!shown(book.getValue("error.try_again")))
    }

    @Test fun `a PIN is called wrong only when the server says it is`() {
        val person = Profile.newBuilder().setId("p2").setName("Sam").build()
        val shell = Watching(seen)
        var opened = 0
        compose.setContent { PinPanel(shell, seen, person, unlocked = { opened++ }, leave = {}) }
        compose.waitForIdle()
        val said = mapOf(0 to "error.no_server", 403 to "error.pin_wrong", 429 to "error.rate_limited", 500 to "error.try_again")
        for ((status, key) in said) {
            shell.changesAnswered = status
            press(KeyEvent.KEYCODE_DPAD_CENTER)
            assertTrue("$status does not say $key", shown(book.getValue(key)))
            assertTrue("$status is not spoken: ${heard()}", heard().contains(book.getValue(key)))
            press(KeyEvent.KEYCODE_DPAD_UP)
            assertTrue("$key is still said after a digit was turned", !shown(book.getValue(key)))
        }
        assertEquals(0, opened)
        shell.changesAnswered = 200
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertEquals(1, opened)
    }

    private val typed = Profile.newBuilder().setId("p2").setName("Sam").build()

    /** Types one letter and presses Next, on the page that asks for the account's password. */
    private fun lock(person: Profile): Watching {
        val shell = Watching(seen)
        compose.setContent { EditLock(shell, seen, person, 4) { shell.went += "left" } }
        compose.waitForIdle()
        return shell
    }

    private fun password() {
        // The keyboard opens on a letter; Next is the last pill under the letters.
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        press(KeyEvent.KEYCODE_DPAD_DOWN, 5)
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
    }

    @Test fun `a password is called wrong only when the server says it is`() {
        val shell = lock(typed)
        val said = mapOf(0 to "error.no_server", 403 to "error.sign_in", 429 to "error.rate_limited", 500 to "error.try_again")
        for ((status, key) in said) {
            shell.changesAnswered = status
            password()
            assertEquals("POST /v1/auth/confirm", shell.sent.last())
            assertTrue("$status does not say $key", shown(book.getValue(key)))
            assertTrue("$status is not spoken: ${heard()}", heard().contains(book.getValue(key)))
            press(KeyEvent.KEYCODE_DPAD_UP, 5)
        }
    }

    @Test fun `a PIN that could not be saved is said`() {
        val shell = lock(typed)
        shell.changesAnswered = 200
        password()
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        shell.changesAnswered = 0
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertEquals("PUT /v1/profiles/p2/pin", shell.sent.last())
        assertEquals(emptyList<String>(), shell.went)
        assertTrue(shown(book.getValue("error.no_server")))
        assertTrue(heard().contains(book.getValue("error.no_server")))
        press(KeyEvent.KEYCODE_DPAD_UP)
        assertTrue("it is still said after a digit was turned", !shown(book.getValue("error.no_server")))
    }

    @Test fun `the language page is headed Language`() {
        edit()
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertTrue(shown(book.getValue("profile.language")))
        assertTrue("the page is still headed Edit profile", !shown(book.getValue("profile.edit")))
    }

    @Test fun `the language pages of Settings are headed by the line that opened them`() {
        val shell = Watching(seen)
        compose.setContent { Settings(shell, seen) }
        compose.waitForIdle()
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertTrue(shown(book.getValue("settings.audio_language")))
        assertTrue(!shown(book.getValue("profile.edit")))
        press(KeyEvent.KEYCODE_BACK)
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertTrue(shown(book.getValue("settings.subtitle_language")))
        assertTrue(!shown(book.getValue("profile.edit")))
    }

    @Test fun `yellow is yellow however another app wrote it`() {
        for (yellow in listOf("#ffff00", "#FFD54F", "yellow")) assertTrue(yellow, isYellow(yellow))
        assertTrue(!isYellow("#ffffff"))
    }

    @Test fun `subtitles from a file are drawn as chosen in Settings`() {
        assertEquals(SideLook(1f, yellow = false, dark = 0.6f), sideLook(emptyMap()))
        assertEquals(
            SideLook(1.3f, yellow = true, dark = 0.92f),
            sideLook(mapOf("size" to "2", "color" to "#ffd54f", "background" to "black")),
        )
        assertEquals(0.8f, sideLook(mapOf("size" to "0")).scale)
    }
}
