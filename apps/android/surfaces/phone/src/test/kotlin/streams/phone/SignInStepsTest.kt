package streams.phone

import android.os.SystemClock
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import contract.Address
import contract.v1.ErrorBody
import contract.v1.Image
import contract.v1.ImageRole
import contract.v1.Limits
import contract.v1.PublicTitles
import contract.v1.RouteTarget
import contract.v1.Target
import contract.v1.TitleDetail
import java.time.Duration
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowSystemClock
import streams.ports.ActionSendCode
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Brand
import streams.shared.fill

/** What the pages before anyone is signed in ask for, and what they say of the answers. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class SignInStepsTest {
    @get:Rule val compose = createAndroidComposeRule<androidx.activity.ComponentActivity>()

    private class Sending(val base: Showing) : Shell by base {
        val sent = mutableListOf<Pair<String, (Int, ByteArray) -> Unit>>()

        override fun send(method: String, path: String, body: ByteArray, reply: (Int, ByteArray) -> Unit) {
            sent += "$method $path" to reply
        }
    }

    private val seen = Seen(
        brand = BRAND,
        server = SERVER,
        words = words,
        limits = Limits.newBuilder().setPasswordMin(8).setCodeDigits(6).setCodeValidS(600).build(),
        route = RouteTarget.newBuilder().setTarget(Target.TARGET_SIGN_IN).build(),
    )
    private lateinit var shell: Sending

    @Before fun fresh() { shell = Sending(Showing(seen)) }

    private fun open(joining: Boolean = false) {
        compose.setContent {
            val now by shell.seen.collectAsState()
            Brand { SignIn(shell, now, joining) }
        }
        compose.waitForIdle()
    }

    private fun word(key: String) = words.getValue(key)
    private fun type(key: String, text: String) = compose.onNodeWithText(word(key)).performTextInput(text)
    private fun pressLast(key: String) = compose.onAllNodesWithText(word(key)).onLast().performScrollTo().performClick()

    @Test
    fun `another code can only be asked for once the server will send one`() {
        open()
        pressLast("signin.use_code")
        type("signin.email", "viewer@example.com")
        pressLast("signin.code.send")
        shell.base.show(seen.copy(account = codeSent(resendIn = 30)))
        compose.waitForIdle()

        compose.onNodeWithText(word("signin.code.sent").fill("n", 6).fill("email", "viewer@example.com").fill("minutes", 10)).assertIsDisplayed()
        compose.onNodeWithText(word("signin.code.resend_in").fill("time", "0:30")).assertIsDisplayed()
        compose.onNodeWithText(word("signin.code.resend")).assertDoesNotExist()

        ShadowSystemClock.advanceBy(Duration.ofSeconds(31))
        compose.mainClock.advanceTimeBy(600)
        compose.waitForIdle()
        val asked = shell.base.acted.size
        compose.onNodeWithText(word("signin.code.resend")).performClick()
        assertEquals(asked + 1, shell.base.acted.size)
        assertEquals(ActionSendCode("viewer@example.com"), shell.base.acted.last())
        assertTrue(SystemClock.elapsedRealtime() > 0)
    }

    @Test
    fun `a password shorter than the server takes is refused here and nothing is sent`() {
        open(joining = true)
        compose.onNodeWithText(word("signup.title")).assertIsDisplayed()
        compose.onNodeWithText(word("signup.password.hint").fill("n", 8)).assertIsDisplayed()
        type("profile.name", "Nadia")
        type("signin.email", "viewer@example.com")
        type("signin.password", "short")
        pressLast("door.join")
        compose.waitForIdle()
        compose.onNodeWithText(word("error.password")).assertIsDisplayed()
        assertEquals(emptyList<String>(), shell.sent.map { it.first })

        type("signin.password", "-and-longer")
        pressLast("door.join")
        compose.waitForIdle()
        assertEquals(listOf("POST /v1/auth/signup"), shell.sent.map { it.first })
    }

    @Test
    fun `a refusal is said in the viewer's words and the page stays where it is`() {
        open(joining = true)
        type("profile.name", "Nadia")
        type("signin.email", "viewer@example.com")
        type("signin.password", "long-enough-1")
        pressLast("door.join")
        compose.runOnIdle { shell.sent.last().second(409, ErrorBody.newBuilder().setLabel("error.password").build().toByteArray()) }
        compose.waitForIdle()
        compose.onNodeWithText(word("error.password")).assertIsDisplayed()
        compose.onNodeWithText(word("signup.title")).assertIsDisplayed()
    }

    @Test
    fun `only the answer to what was asked here is shown as an error`() {
        shell.base.show(seen.copy(notice = word("error.sign_in"), notices = 3))
        open()
        compose.onNodeWithText(word("error.sign_in")).assertDoesNotExist()

        type("signin.email", "viewer@example.com")
        type("signin.password", "not-the-one")
        pressLast("door.sign_in")
        compose.waitForIdle()
        compose.onNodeWithText(word("error.sign_in")).assertDoesNotExist()
        shell.base.show(seen.copy(notice = word("error.sign_in"), notices = 4))
        compose.waitForIdle()
        compose.onNodeWithText(word("error.sign_in")).assertIsDisplayed()
    }

    @Test
    fun `sign in waits for an address and a password`() {
        open()
        val go = compose.onAllNodesWithText(word("door.sign_in")).onLast()
        go.assertIsNotEnabled()
        type("signin.email", "viewer")
        type("signin.password", "anything")
        go.assertIsNotEnabled()
        type("signin.email", "someone@example.com")
        go.assertIsEnabled()
    }

    @Test
    fun `the first page says which way in was chosen`() {
        val chosen = mutableListOf<Boolean>()
        compose.setContent { Brand { Door(shell, seen, chosen::add) } }
        compose.waitForIdle()
        compose.onNodeWithText(word("door.join")).performClick()
        compose.onNodeWithText(word("door.sign_in")).performClick()
        compose.onNodeWithText(word("door.help")).performClick()
        assertEquals(listOf(true, false), chosen)
        assertEquals(listOf(Address.SIGN_IN, Address.SIGN_IN, Address.HELP), shell.base.went)
    }

    @Test
    fun `the first page names today's titles only when the server offers them`() {
        compose.setContent { Brand { Door(shell, seen) } }
        compose.waitForIdle()
        compose.onNodeWithText(word("door.trending")).assertDoesNotExist()
        val one = TitleDetail.newBuilder().setName("The Long Quiet")
            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl("$SERVER/one.jpg"))
        compose.runOnIdle { shell.base.answerWhere(200, PublicTitles.newBuilder().addTitles(one).build().toByteArray()) { it == "/v1/public/trending" } }
        compose.waitForIdle()
        compose.onNodeWithText("The Long Quiet", substring = true).assertExists()
        compose.onNodeWithText(word("door.trending"), substring = true).assertExists()
    }
}
