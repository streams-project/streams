package streams.phone

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import contract.Address
import contract.v1.Account
import contract.v1.Confirm
import contract.v1.DeviceClass
import contract.v1.DeviceList
import contract.v1.DeviceSession
import contract.v1.Language
import contract.v1.LanguageList
import contract.v1.Profile
import contract.v1.ProfileSettings
import contract.v1.RouteTarget
import contract.v1.ScreenName
import contract.v1.Target
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import streams.phone.settings.SettingsPage
import streams.phone.settings.SettingsScreen
import streams.ports.ActionSignOut
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Brand

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xxhdpi")
class SettingsStepUpTest {
    @get:Rule val compose = createComposeRule()

    private data class SentCall(
        val method: String,
        val path: String,
        val body: ByteArray,
        val reply: (Int, ByteArray) -> Unit,
    )

    private class InteractiveShell(seen: Seen) : Shell by Showing(seen) {
        private val delegate = Showing(seen)
        val asks get() = delegate.asks
        val went get() = delegate.went
        val acted get() = delegate.acted
        val sent = mutableListOf<SentCall>()
        private val pendingSent = mutableListOf<SentCall>()

        override fun ask(path: String, reply: (status: Int, body: ByteArray) -> Unit) =
            delegate.ask(path, reply)

        override fun go(address: String) = delegate.go(address)
        override fun swap(address: String) = delegate.swap(address)
        override fun back() = delegate.back()
        override fun act(action: contract.v1.Action) = delegate.act(action)

        override fun send(method: String, path: String, body: ByteArray, reply: (Int, ByteArray) -> Unit) {
            val call = SentCall(method, path, body, reply)
            sent += call
            pendingSent += call
        }

        fun answerAsk(status: Int, body: ByteArray, predicate: (String) -> Boolean) =
            delegate.answerWhere(status, body, predicate)

        fun answerSend(status: Int, body: ByteArray = ByteArray(0), predicate: (SentCall) -> Boolean): SentCall {
            val index = pendingSent.indexOfFirst(predicate)
            check(index >= 0) { "no pending send matched among ${pendingSent.map { "${it.method} ${it.path}" }}" }
            val call = pendingSent.removeAt(index)
            call.reply(status, body)
            return call
        }
    }

    private fun settingsSeen(): Seen {
        val adult = Profile.newBuilder()
            .setId("p1")
            .setName("Ibrahim")
            .setKids(false)
            .setHasPin(false)
            .setMain(true)
            .build()
        return Seen(
            words = words,
            language = "en",
            brand = BRAND,
            server = SERVER,
            active = adult.id,
            sessionScope = "u1/p1",
            profiles = listOf(adult),
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_SETTINGS).build(),
        )
    }

    private fun answerBaseReads(shell: InteractiveShell, devicesStatus: Int, devicesBody: ByteArray, includeDevices: Boolean = true) {
        if (includeDevices) {
            shell.answerAsk(devicesStatus, devicesBody) { it == "/v1/devices" }
        }
        shell.answerAsk(
            200,
            Account.newBuilder().setId("u1").setEmail("viewer@streams.local").setFirstName("Ibrahim").setLastName("Ali").build().toByteArray(),
        ) { it == "/v1/account" }
    }

    @Test
    fun `403 on GET devices prompts inline step-up, confirms password, and retries GET devices`() {
        val seen = settingsSeen()
        val shell = InteractiveShell(seen)
        compose.setContent { Brand { SettingsScreen(shell, seen, initialPage = SettingsPage.DEVICES) } }
        compose.waitForIdle()

        compose.runOnIdle { answerBaseReads(shell, 403, ByteArray(0)) }
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("settings.confirm_identity")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        // First attempt fails with 401 -> shows error and keeps step-up open.
        compose.onNodeWithText(words.getValue("signin.password")).performTextInput("wrong-pass")
        compose.onNodeWithText(words.getValue("common.done")).performClick()
        compose.runOnIdle {
            val confirmCall = shell.answerSend(401) { it.method == "POST" && it.path == "/v1/auth/confirm" }
            assertEquals("wrong-pass", Confirm.parseFrom(confirmCall.body).password)
        }
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("error.sign_in")).assertIsDisplayed()

        // Second attempt succeeds -> automatically retries GET /v1/devices.
        compose.onNodeWithText(words.getValue("signin.password")).performTextInput("correct-pass")
        compose.onNodeWithText(words.getValue("common.done")).performClick()
        compose.runOnIdle {
            val confirmCall = shell.answerSend(200) { it.method == "POST" && it.path == "/v1/auth/confirm" }
            assertEquals("correct-pass", Confirm.parseFrom(confirmCall.body).password)
        }
        compose.waitForIdle()

        val deviceList = DeviceList.newBuilder()
            .addDevices(
                DeviceSession.newBuilder()
                    .setId("d1")
                    .setName("Living Room TV")
                    .setClass_(DeviceClass.DEVICE_CLASS_TV)
                    .setCurrent(false)
                    .setLastSeenMs(1_700_000_000_000),
            )
            .build()
        compose.runOnIdle {
            shell.answerAsk(200, deviceList.toByteArray()) { it == "/v1/devices" }
        }
        compose.waitForIdle()

        assertEquals(2, shell.asks.count { it == "/v1/devices" })
        compose.onNodeWithText("Living Room TV").performScrollTo().assertIsDisplayed()
    }

    @Test
    fun `403 on DELETE devices prompts step-up and retries DELETE devices`() {
        val seen = settingsSeen()
        val shell = InteractiveShell(seen)
        compose.setContent { Brand { SettingsScreen(shell, seen, initialPage = SettingsPage.DEVICES) } }
        compose.waitForIdle()

        val initialDevices = DeviceList.newBuilder()
            .addDevices(
                DeviceSession.newBuilder()
                    .setId("d1")
                    .setName("Pixel 8")
                    .setClass_(DeviceClass.DEVICE_CLASS_PHONE)
                    .setCurrent(true)
                    .setLastSeenMs(1_700_000_000_000),
            )
            .addDevices(
                DeviceSession.newBuilder()
                    .setId("d2")
                    .setName("Bedroom TV")
                    .setClass_(DeviceClass.DEVICE_CLASS_TV)
                    .setCurrent(false)
                    .setLastSeenMs(1_700_000_000_000),
            )
            .build()
        compose.runOnIdle { answerBaseReads(shell, 200, initialDevices.toByteArray()) }
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("settings.devices_sign_out_others")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onAllNodesWithText(words.getValue("settings.devices_sign_out_others")).let { nodes ->
            nodes[nodes.fetchSemanticsNodes().lastIndex].performClick()
        }
        compose.runOnIdle {
            shell.answerSend(403) { it.method == "DELETE" && it.path == "/v1/devices" }
        }
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("settings.confirm_identity")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("signin.password")).performTextInput("my-secret")
        compose.onNodeWithText(words.getValue("common.done")).performClick()
        compose.runOnIdle {
            shell.answerSend(200) { it.method == "POST" && it.path == "/v1/auth/confirm" }
        }
        compose.waitForIdle()
        compose.runOnIdle {
            shell.answerSend(200) { it.method == "DELETE" && it.path == "/v1/devices" }
        }
        compose.waitForIdle()

        assertEquals(2, shell.sent.count { it.method == "DELETE" && it.path == "/v1/devices" })
    }

    @Test
    fun `delete account retries after 403 step-up and signs out everywhere, and pair TV opens activate`() {
        val seen = settingsSeen()
        val shell = InteractiveShell(seen)
        compose.setContent { Brand { SettingsScreen(shell, seen, initialPage = SettingsPage.ACCOUNT) } }
        compose.waitForIdle()

        compose.runOnIdle { answerBaseReads(shell, 200, DeviceList.getDefaultInstance().toByteArray(), includeDevices = false) }
        compose.waitForIdle()

        // Sign in on TV navigates to /activate via Address.ACTIVATE.
        compose.onNodeWithText(words.getValue("settings.pair_tv")).performScrollTo().performClick()
        assertTrue(shell.went.contains(Address.ACTIVATE))

        // Delete account prompts confirmation, hits 403, steps up, retries DELETE /v1/account, and signs out everywhere.
        compose.onNodeWithText(words.getValue("settings.delete_account")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("settings.delete_account.ask")).assertIsDisplayed()
        compose.onAllNodesWithText(words.getValue("settings.delete_account")).let { nodes ->
            nodes[nodes.fetchSemanticsNodes().lastIndex].performClick()
        }
        compose.runOnIdle {
            shell.answerSend(403) { it.method == "DELETE" && it.path == "/v1/account" }
        }
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("settings.confirm_identity")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("signin.password")).performTextInput("delete-pw")
        compose.onNodeWithText(words.getValue("common.done")).performClick()
        compose.runOnIdle {
            val confirmCall = shell.answerSend(200) { it.method == "POST" && it.path == "/v1/auth/confirm" }
            assertEquals("delete-pw", Confirm.parseFrom(confirmCall.body).password)
        }
        compose.waitForIdle()
        compose.runOnIdle {
            shell.answerSend(200) { it.method == "DELETE" && it.path == "/v1/account" }
        }
        compose.waitForIdle()

        assertEquals(2, shell.sent.count { it.method == "DELETE" && it.path == "/v1/account" })
        assertTrue(
            "expected ActionSignOut(everywhere = true), got ${shell.acted}",
            shell.acted.contains(ActionSignOut(everywhere = true)),
        )
    }

    @Test
    fun `an account that could not be deleted says so, and nobody is signed out`() {
        val seen = settingsSeen()
        val shell = InteractiveShell(seen)
        compose.setContent { Brand { SettingsScreen(shell, seen, initialPage = SettingsPage.ACCOUNT) } }
        compose.waitForIdle()
        compose.runOnIdle { answerBaseReads(shell, 200, DeviceList.getDefaultInstance().toByteArray(), includeDevices = false) }
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("settings.delete_account")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onAllNodesWithText(words.getValue("settings.delete_account")).let { nodes ->
            nodes[nodes.fetchSemanticsNodes().lastIndex].performClick()
        }
        compose.runOnIdle { shell.answerSend(0) { it.method == "DELETE" && it.path == "/v1/account" } }
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("error.no_server")).assertIsDisplayed()
        assertTrue(shell.acted.isEmpty())
    }
}
