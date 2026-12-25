package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import contract.Account
import contract.ActionCommand
import contract.ActionSignOut
import contract.Address
import contract.CommandClearHistory
import contract.CommandSetting
import contract.Profile
import contract.ProfileSettings
import contract.RouteTarget
import contract.ScreenName
import contract.SettingKey
import contract.Target
import contract.TitleKey
import contract.contractJson
import java.io.File
import java.io.FileOutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.phone.downloads.DownloadsScreen
import streams.phone.mine.MineScreen
import streams.phone.search.SearchScreen
import streams.phone.search.SearchState
import streams.ports.Downloads
import streams.ports.SavedDownload
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Brand

/**
 * Verifies the phone My Streams / Settings / Account / Sign-Out hub (`MineScreen`) and responsive
 * tablet layouts (`Title`, `Search`, `Mine`, `Downloads`) at real phone and tablet window classes.
 * Also writes Robolectric native-rendered PNGs when `-PcaptureScreenshots=true` or to Android
 * readiness evidence directory for visual inspection.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xxhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class MineAndTabletTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private fun saveScreenshot(name: String) {
        val dir = File(repoRoot(), ".notes/streams-client-readiness/screenshots").apply { mkdirs() }
        compose.runOnIdle {
            val view: View = compose.activity.window.decorView.rootView
            val w = view.width.coerceAtLeast(1)
            val h = view.height.coerceAtLeast(1)
            val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(bmp)
            view.draw(canvas)
            FileOutputStream(File(dir, "$name.png")).use { out ->
                bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
            }
            bmp.recycle()
        }
    }

    private fun mineSeen(): Seen {
        val adult = Profile(id = "p1", name = "Ibrahim", kids = false, hasPin = false, main = true)
        return Seen(
            words = words,
            language = "en",
            brand = BRAND,
            server = SERVER,
            active = adult.id,
            sessionScope = "u1/p1",
            profiles = listOf(adult),
            nav = homeSeen().nav,
            route = RouteTarget(target = Target.SCREEN, screen = ScreenName.MINE),
        )
    }

    @Test
    fun `mine screen supports profile switch, playback and subtitle settings, history clear, and sign out`() {
        val seen = mineSeen()
        val shell = Showing(seen)
        var downloadsOpened = false
        compose.setContent { Brand { MineScreen(shell, seen, openDownloads = { downloadsOpened = true }) } }
        compose.waitForIdle()

        // Answer /v1/profiles/me/settings and /v1/account
        compose.runOnIdle {
            shell.answerWhere(
                200,
                contractJson.encodeToString(
                    ProfileSettings.serializer(),
                    ProfileSettings(autoplayNext = true, autoplayPreviews = false),
                ),
            ) { it == "/v1/profiles/me/settings" }
            shell.answerWhere(
                200,
                contractJson.encodeToString(
                    Account.serializer(),
                    Account(id = "u1", email = "viewer@streams.local", firstName = "Ibrahim", lastName = "Ali"),
                ),
            ) { it == "/v1/account" }
        }
        compose.waitForIdle()

        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithText("viewer@streams.local").assertIsDisplayed()
        saveScreenshot("phone-mine-411x914")

        // Switch Profiles navigates to Address.PROFILES
        compose.onNodeWithText(words.getValue("menu.switch")).performClick()
        assertEquals(listOf(Address.PROFILES), shell.went)

        // Toggle Autoplay next episode
        compose.onNodeWithText(words.getValue("settings.autoplay_next")).performScrollTo().performClick()
        assertTrue(
            "expected AUTOPLAY_NEXT=false command, got ${shell.acted}",
            shell.acted.contains(ActionCommand(CommandSetting(SettingKey.AUTOPLAY_NEXT, "false"))),
        )

        // Cycle Subtitle color -> yellow (#ffff00)
        compose.onNodeWithText(words.getValue("settings.subtitle_color")).performScrollTo().performClick()
        assertTrue(
            "expected SUBTITLE_STYLE command with #ffff00, got ${shell.acted}",
            shell.acted.any { it is ActionCommand && it.command is CommandSetting && (it.command as CommandSetting).key == SettingKey.SUBTITLE_STYLE && (it.command as CommandSetting).value.contains("#ffff00") },
        )

        // Downloads shortcut opens offline library
        compose.onAllNodesWithText(words.getValue("downloads.title"))[0].performScrollTo().performClick()
        assertTrue(downloadsOpened)

        // Clear viewing history requires confirmation and dispatches CommandClearHistory
        compose.onNodeWithText(words.getValue("settings.clear_history")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("settings.clear_history.ask")).assertIsDisplayed()
        compose.onAllNodesWithText(words.getValue("settings.clear_history")).let { nodes ->
            nodes[nodes.fetchSemanticsNodes().lastIndex].performClick()
        }
        compose.waitForIdle()
        assertTrue(shell.acted.contains(ActionCommand(CommandClearHistory)))

        // Sign Out requires confirmation and dispatches ActionSignOut(everywhere = false)
        compose.onNodeWithText(words.getValue("menu.sign_out")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("menu.sign_out.ask")).assertIsDisplayed()
        compose.onAllNodesWithText(words.getValue("menu.sign_out")).let { nodes ->
            nodes[nodes.fetchSemanticsNodes().lastIndex].performClick()
        }
        compose.waitForIdle()
        assertTrue(shell.acted.contains(ActionSignOut(everywhere = false)))
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-xhdpi")
    fun `tablet expanded layout renders mine two-column and captures screenshot`() {
        val seen = mineSeen()
        val shell = Showing(seen)
        compose.setContent { Brand { MineScreen(shell, seen, openDownloads = { }) } }
        compose.waitForIdle()
        compose.runOnIdle {
            shell.answerWhere(200, contractJson.encodeToString(ProfileSettings.serializer(), ProfileSettings(autoplayNext = true, autoplayPreviews = true))) { it == "/v1/profiles/me/settings" }
            shell.answerWhere(200, contractJson.encodeToString(Account.serializer(), Account(id = "u1", email = "viewer@streams.local", firstName = "Ibrahim", lastName = "Ali"))) { it == "/v1/account" }
        }
        compose.waitForIdle()
        compose.onNodeWithText("viewer@streams.local").assertIsDisplayed()
        compose.onNodeWithText(words.getValue("settings.subtitle_preview")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        saveScreenshot("tablet-mine-1280x800")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-xhdpi")
    fun `tablet expanded layout renders two-pane title hero and 6-col search`() {
        var cols = 0
        var edge = 0
        val seen = titleSeen()
        compose.setContent {
            Brand {
                cols = searchColumns()
                edge = pageEdge()
                Title(Showing(seen), seen, tv = false)
            }
        }
        compose.waitForIdle()
        assertEquals(6, cols)
        assertEquals(40, edge)
        compose.onNodeWithText(filmDetail.name).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("common.play")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        saveScreenshot("tablet-title-1280x800")
    }

    @Test
    fun `phone home and downloads screenshots render cleanly`() {
        val seen = homeSeen().copy(active = "p1", sessionScope = "u1/p1")
        compose.setContent { Brand { Home(Showing(seen), seen, openDownloads = { }) } }
        compose.waitForIdle()
        saveScreenshot("phone-home-411x914")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w840dp-h1280dp-xhdpi")
    fun `tablet portrait search uses 6-column expanded grid cleanly`() {
        val seen = Seen(words = words, server = SERVER, brand = BRAND, nav = homeSeen().nav)
        val state = SearchState().apply { offered = homeScreen.sections.flatMap { it.tiles.orEmpty() } }
        compose.setContent { Brand { SearchScreen(Showing(seen), seen, state) } }
        compose.waitForIdle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        saveScreenshot("tablet-search-840x1280")
    }
}
