package streams.phone

import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import contract.Address
import contract.v1.DeviceSignInState
import contract.v1.DeviceSignInView
import contract.v1.RouteTarget
import contract.v1.Target
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.Seen
import streams.shared.Brand
import streams.shared.fill

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xxhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class DoorSignInTest {
    @get:Rule val compose = createComposeRule()

    @Test
    fun `door offers sign in and never shows a guest home button`() {
        val seen = Seen(
            brand = BRAND,
            server = SERVER,
            words = words,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_START).build(),
            accountsRequired = true,
        )
        val shell = Showing(seen)
        compose.setContent { Brand { Door(shell, seen) } }
        statusBar(compose)

        val homeLabel = words.getValue("nav.home")
        val signInLabel = words.getValue("door.sign_in")
        assertTrue(
            "nav.home must never appear on Door",
            compose.onAllNodesWithText(homeLabel).fetchSemanticsNodes().isEmpty(),
        )
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithText(signInLabel).performClick()
        assertEquals(listOf(Address.SIGN_IN), shell.went)
    }

    @Test
    fun `sign in places heading, fields, and button in top half of screen`() {
        val seen = Seen(
            brand = BRAND,
            server = SERVER,
            words = words,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SIGN_IN).build(),
        )
        val shell = Showing(seen)
        compose.setContent { Brand { SignIn(shell, seen) } }
        statusBar(compose)

        val root = compose.onRoot().fetchSemanticsNode()
        val rootHeight = root.size.height.toFloat()
        val signInMatches = compose.onAllNodesWithText(words.getValue("door.sign_in")).fetchSemanticsNodes()
        assertEquals("expected heading and submit button with door.sign_in text", 2, signInMatches.size)
        val heading = signInMatches[0]
        val button = signInMatches[1]
        val emailField = compose.onNodeWithText(words.getValue("signin.email")).fetchSemanticsNode()

        assertTrue(
            "heading top (${heading.boundsInRoot.top}) must sit below status bar ($STATUS_BAR)",
            heading.boundsInRoot.top >= STATUS_BAR,
        )
        assertTrue(
            "heading top (${heading.boundsInRoot.top}) must be top-aligned (< 25% of $rootHeight)",
            heading.boundsInRoot.top < rootHeight * 0.25f,
        )
        assertTrue(
            "email field top (${emailField.boundsInRoot.top}) must be near the top (< 35% of $rootHeight)",
            emailField.boundsInRoot.top < rootHeight * 0.35f,
        )
        assertTrue(
            "sign in button bottom (${button.boundsInRoot.bottom}) must stay above keyboard half (< 55% of $rootHeight)",
            button.boundsInRoot.bottom < rootHeight * 0.55f,
        )
    }

    @Test
    fun `code screen localizes waiting, off, and active code states across languages`() {
        val arabicWords = readWords("ar")
            .mapValues { (_, value) -> value.replace("{brand}", BRAND) }

        val waitingSeen = Seen(
            brand = BRAND,
            server = SERVER,
            words = arabicWords,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SIGN_IN).build(),
            device = null,
        )
        val shell = Showing(waitingSeen)
        compose.setContent {
            val state by shell.seen.collectAsState()
            Brand { Code(shell, state) }
        }
        compose.onNodeWithText(arabicWords.getValue("signin.phone")).assertExists()
        compose.onNodeWithText(arabicWords.getValue("signin.getting")).assertExists()

        val offSeen = waitingSeen.copy(
            device = DeviceSignInView.newBuilder().setState(DeviceSignInState.DEVICE_SIGN_IN_STATE_OFF).build(),
        )
        shell.show(offSeen)
        compose.waitForIdle()
        compose.onNodeWithText(arabicWords.getValue("signin.off")).assertExists()

        val readySeen = waitingSeen.copy(
            device = DeviceSignInView.newBuilder()
                .setState(DeviceSignInState.DEVICE_SIGN_IN_STATE_WAITING)
                .setUserCode("ABCD-1234")
                .setVerificationUri("$SERVER/link")
                .setExpiresIn(600)
                .build(),
        )
        shell.show(readySeen)
        compose.waitForIdle()
        compose.onNodeWithText(arabicWords.getValue("signin.phone")).assertExists()
        compose.onNodeWithText(arabicWords.getValue("signin.step1").fill("address", "$SERVER/link")).assertExists()
        compose.onNodeWithText(arabicWords.getValue("signin.step2")).assertExists()
        compose.onNodeWithText("ABCD-1234").assertExists()
        assertTrue(
            "no English literal may appear in Arabic Code screen",
            compose.onAllNodesWithText("Sign in on your phone").fetchSemanticsNodes().isEmpty(),
        )
    }

    @Test
    fun `offline downloads pill appears on waiting but never covers Sign In on Door`() {
        val base = Seen(
            brand = BRAND,
            server = SERVER,
            words = words,
            offlineWords = words,
            active = "p1",
            sessionScope = "u1/p1",
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_START).build(),
        )
        val inner = Showing(base)
        val shell = object : streams.ports.Shell by inner {
            override val downloads: streams.ports.Downloads = Room()
        }
        compose.setContent { Root(shell, tv = false) }
        compose.mainClock.advanceTimeBy(3000)
        compose.waitForIdle()
        assertTrue(
            "Downloads pill must not cover Sign In on Door",
            compose.onAllNodesWithText(words.getValue("downloads.title")).fetchSemanticsNodes().isEmpty(),
        )
        compose.onNodeWithText(words.getValue("door.sign_in")).assertExists()

        inner.show(base.copy(route = RouteTarget.newBuilder().setTarget(Target.TARGET_WAIT).build()))
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("downloads.title")).assertExists()
    }
}
