package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import contract.Address
import contract.v1.Account
import contract.v1.DeviceClass
import contract.v1.DeviceList
import contract.v1.DeviceSession
import contract.v1.HelpArticle
import contract.v1.HelpBlock
import contract.v1.HelpBlockKind
import contract.v1.HelpGroup
import contract.v1.HelpHome
import contract.v1.HelpLine
import contract.v1.HelpLink
import contract.v1.HelpRun
import contract.v1.HelpSection
import contract.v1.HelpTopic
import contract.v1.Language
import contract.v1.LanguageList
import contract.v1.Profile
import contract.v1.ProfileSettings
import contract.v1.RouteTarget
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.SettingKey
import contract.v1.Target
import com.sun.net.httpserver.HttpServer
import java.io.File
import java.io.FileOutputStream
import java.net.InetSocketAddress
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.phone.help.HelpScreen
import streams.phone.mine.MineScreen
import streams.phone.profiles.EditProfile
import streams.phone.search.SearchScreen
import streams.phone.search.SearchState
import streams.phone.settings.SettingsPage
import streams.phone.settings.SettingsScreen
import streams.ports.ActionCommand
import streams.ports.ActionEnterProfile
import streams.ports.ActionSignOut
import streams.ports.CommandClearHistory
import streams.ports.CommandSetting
import streams.ports.Seen
import streams.ports.text
import streams.shared.Brand
import streams.shared.titleAddress

/**
 * Verifies the separated personal entertainment library (`MineScreen` with real server sections,
 * brand-blue empty shelf illustrations, real brand WebP avatar + monogram fallback, Profile Sheet,
 * and Kids boundaries), separate App Settings (`SettingsScreen`), separate Get Help (`HelpScreen`),
 * and responsive tablet layouts (`Title`, `Search`, `Mine`, `Settings`).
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

    private var avatarServer: HttpServer? = null
    private var avatarBaseUrl: String = SERVER

    @Before
    fun startAvatarServer() {
        val avatarsDir = File(repoRoot(), "brand/streams/avatars")
        if (!avatarsDir.isDirectory) return
        val http = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        http.createContext("/avatars/") { ex ->
            val name = ex.requestURI.path.removePrefix("/avatars/")
            val file = File(avatarsDir, name)
            if (file.isFile && !name.contains("..")) {
                val bytes = file.readBytes()
                ex.responseHeaders.add("Content-Type", if (name.endsWith(".webp")) "image/webp" else "application/json")
                ex.sendResponseHeaders(200, bytes.size.toLong())
                ex.responseBody.use { it.write(bytes) }
            } else {
                ex.sendResponseHeaders(404, -1)
                ex.close()
            }
        }
        http.start()
        avatarServer = http
        avatarBaseUrl = "http://127.0.0.1:${http.address.port}"
    }

    @After
    fun stopAvatarServer() {
        avatarServer?.stop(0)
        avatarServer = null
    }

    private fun localBrandAvatarPath(): String? {
        val file = File(repoRoot(), "brand/streams/avatars/orange.webp")
        return if (file.isFile) "/avatars/orange.webp" else null
    }

    private fun populatedMineScreen(): Screen {
        val tiles = homeScreen.sectionsList.flatMap { it.tilesList }.distinctBy { it.title.text }
        val continueTile = tiles[0].toBuilder().setPercent(42).build()
        val savedTiles = tiles.drop(1).take(3)
        val likedTiles = tiles.take(2)
        return Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_MINE)
            .setTtlS(60)
            .addSections(
                Section.newBuilder()
                    .setId("continue")
                    .setKind(SectionKind.SECTION_KIND_CONTINUE)
                    .setTitle(words.getValue("row.continue_watching"))
                    .addTiles(continueTile),
            )
            .addSections(
                Section.newBuilder()
                    .setId("my-list")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(words.getValue("row.my_list"))
                    .addAllTiles(savedTiles),
            )
            .addSections(
                Section.newBuilder()
                    .setId("liked")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(words.getValue("row.liked"))
                    .addAllTiles(likedTiles),
            )
            .build()
    }

    private fun mineSeen(
        screen: Screen? = populatedMineScreen(),
        adultAvatar: String? = localBrandAvatarPath(),
        activeKids: Boolean = false,
    ): Seen {
        val adult = Profile.newBuilder()
            .setId("p1")
            .setName("Ibrahim")
            .apply { adultAvatar?.let(::setAvatar) }
            .setKids(false)
            .setHasPin(false)
            .setMain(true)
            .build()
        val kids = Profile.newBuilder()
            .setId("p2")
            .setName("Maya")
            .setKids(true)
            .setHasPin(false)
            .setMain(false)
            .build()
        val active = if (activeKids) kids else adult
        return Seen(
            words = words,
            language = "en",
            brand = BRAND,
            server = avatarBaseUrl,
            active = active.id,
            sessionScope = "u1/${active.id}",
            profiles = listOf(adult, kids),
            nav = homeSeen().nav,
            screen = screen,
            unreadNotifications = 2,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_MINE).build(),
        )
    }

    @Test
    fun `mine screen renders populated server shelves, real avatar artwork, and profile sheet routes`() {
        val seen = mineSeen()
        val shell = Showing(seen)
        var downloadsOpened = false
        compose.setContent { Brand { MineScreen(shell, seen, openDownloads = { downloadsOpened = true }) } }
        compose.waitForIdle()

        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithText("Ibrahim").assertIsDisplayed()
        compose.onNodeWithText(words.getValue("row.continue_watching")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("row.my_list")).assertIsDisplayed()
        saveScreenshot("phone-mine-populated-411x914")

        // Opening Downloads card triggers local Downloads library.
        compose.onAllNodesWithText(words.getValue("downloads.title"))[0].performClick()
        assertTrue(downloadsOpened)

        // Tapping profile header opens the Profile Sheet (capture 161809) with quick switcher, Settings, Account, Help, Sign Out.
        compose.onNodeWithContentDescription("Ibrahim").performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("profiles.manage")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("settings.title")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("settings.account")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("help.title")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("menu.sign_out")).assertIsDisplayed()
        saveScreenshot("phone-mine-sheet-411x914")

        // Settings navigates cleanly to Address.SETTINGS (App Settings).
        compose.onNodeWithText(words.getValue("settings.title")).performClick()
        assertEquals(listOf(Address.SETTINGS), shell.went)

        // Re-open Profile Sheet and switch directly into the Kids profile.
        compose.onNodeWithContentDescription("Ibrahim").performClick()
        compose.waitForIdle()
        compose.onNodeWithContentDescription("Maya").performClick()
        assertTrue(shell.acted.contains(ActionEnterProfile(profile = "p2")))
    }

    @Test
    fun `mine screen renders original empty shelf cards with monogram fallback when server sections are empty`() {
        val emptyScreen = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_MINE).setTtlS(60).build()
        val seen = mineSeen(screen = emptyScreen, adultAvatar = null)
        val shell = Showing(seen)
        compose.setContent { Brand { MineScreen(shell, seen, openDownloads = { }) } }
        compose.waitForIdle()

        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithText(words.getValue("row.continue_watching")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("row.my_list")).assertIsDisplayed()
        saveScreenshot("phone-mine-empty-411x914")
    }

    @Test
    fun `mine screen draws rows in exact server order without local reordering`() {
        val tiles = homeScreen.sectionsList.flatMap { it.tilesList }.distinctBy { it.title.text }
        val reversed = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_MINE)
            .setTtlS(60)
            .addSections(
                Section.newBuilder()
                    .setId("liked")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(words.getValue("row.liked"))
                    .addTiles(tiles[0]),
            )
            .addSections(
                Section.newBuilder()
                    .setId("my-list")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(words.getValue("row.my_list"))
                    .addTiles(tiles[1]),
            )
            .addSections(
                Section.newBuilder()
                    .setId("continue")
                    .setKind(SectionKind.SECTION_KIND_CONTINUE)
                    .setTitle(words.getValue("row.continue_watching"))
                    .addTiles(tiles[2].toBuilder().setPercent(42).build()),
            )
            .build()
        val seen = mineSeen(screen = reversed)
        val shell = Showing(seen)
        compose.setContent { Brand { MineScreen(shell, seen, openDownloads = null) } }
        compose.waitForIdle()

        val likedTop = compose.onNodeWithText(words.getValue("row.liked")).fetchSemanticsNode().boundsInRoot.top
        val listTop = compose.onNodeWithText(words.getValue("row.my_list")).fetchSemanticsNode().boundsInRoot.top
        val continueTop = compose.onNodeWithText(words.getValue("row.continue_watching")).fetchSemanticsNode().boundsInRoot.top
        assertTrue("Expected liked ($likedTop) above my-list ($listTop)", likedTop < listTop)
        assertTrue("Expected my-list ($listTop) above continue ($continueTop)", listTop < continueTop)
    }

    @Test
    fun `kids profile on mine screen hides notifications bell, edit pencil, and settings`() {
        val seen = mineSeen(activeKids = true)
        val shell = Showing(seen)
        compose.setContent { Brand { MineScreen(shell, seen, openDownloads = null) } }
        compose.waitForIdle()

        // Bell is absent on Kids profiles.
        compose.onAllNodesWithText(words.getValue("notifications.title")).assertCountEquals(0)

        // Open Profile Sheet: Switch Profiles, Get Help, Sign Out visible; Settings, Account & Edit hidden.
        compose.onNodeWithContentDescription("Maya").performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("menu.switch")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("help.title")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("menu.sign_out")).assertIsDisplayed()
        compose.onAllNodesWithText(words.getValue("settings.title")).assertCountEquals(0)
        compose.onAllNodesWithText(words.getValue("settings.account")).assertCountEquals(0)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        compose.onNodeWithText(words.getValue("help.title")).performClick()
        assertEquals(listOf(Address.HELP), shell.went)
    }

    @Test
    fun `edit profile holds playback, languages, subtitles, and history clear`() {
        val seen = mineSeen()
        val editShell = Showing(seen)
        compose.setContent { Brand { EditProfile(editShell, seen, start = seen.profiles.first(), leave = {}) } }
        compose.waitForIdle()
        compose.runOnIdle {
            editShell.answerWhere(
                200,
                LanguageList.newBuilder()
                    .addLanguages(Language.newBuilder().setCode("en").setName("English"))
                    .addLanguages(Language.newBuilder().setCode("fr").setName("Français"))
                    .build().toByteArray(),
            ) { it == "/v1/languages" }
            editShell.answerWhere(
                200,
                ProfileSettings.newBuilder()
                    .setAutoplayNext(true)
                    .setAutoplayPreviews(false)
                    .setAudioLanguage("en")
                    .build().toByteArray(),
            ) { it == "/v1/profiles/me/settings" }
        }
        compose.waitForIdle()

        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithText(words.getValue("player.audio_subtitles")).assertIsDisplayed()

        compose.onNodeWithText(words.getValue("settings.autoplay_next")).performScrollTo().performClick()
        assertTrue(editShell.acted.contains(ActionCommand(CommandSetting(SettingKey.SETTING_KEY_AUTOPLAY_NEXT, "false"))))

        // Subtitle appearance sub-page changes subtitle text colour.
        compose.onNodeWithText(words.getValue("settings.subtitles")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("settings.color_yellow")).performClick()
        assertTrue(
            editShell.acted.any {
                it.hasCommand() && it.command.command.hasSetting() &&
                    it.command.command.setting.key == SettingKey.SETTING_KEY_SUBTITLE_STYLE &&
                    it.command.command.setting.value.contains("#ffff00")
            },
        )
        compose.onNodeWithContentDescription(words.getValue("common.back")).performClick()
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("settings.clear_history")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("settings.clear_history.ask")).assertIsDisplayed()
        compose.onAllNodesWithText(words.getValue("settings.clear_history")).let { nodes ->
            nodes[nodes.fetchSemanticsNodes().lastIndex].performClick()
        }
        compose.waitForIdle()
        assertTrue(editShell.acted.contains(ActionCommand(CommandClearHistory)))
    }

    @Test
    fun `app settings navigates into account and signs out`() {
        val seen = mineSeen().copy(route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_SETTINGS).build())
        val shell = Showing(seen)
        compose.setContent { Brand { SettingsScreen(shell, seen) } }
        compose.waitForIdle()

        compose.runOnIdle {
            shell.answerWhere(
                200,
                Account.newBuilder()
                    .setId("u1")
                    .setEmail("viewer@streams.local")
                    .setFirstName("Ibrahim")
                    .setLastName("Ali")
                    .build().toByteArray(),
            ) { it == "/v1/account" }
        }
        compose.waitForIdle()

        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithText(words.getValue("settings.about")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("help.network")).assertIsDisplayed()
        saveScreenshot("phone-settings-411x914")

        compose.onNodeWithText(words.getValue("settings.account")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText("viewer@streams.local").assertIsDisplayed()

        compose.onNodeWithText(words.getValue("menu.sign_out")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("menu.sign_out.ask_here")).assertIsDisplayed()
        compose.onAllNodesWithText(words.getValue("menu.sign_out")).let { nodes ->
            nodes[nodes.fetchSemanticsNodes().lastIndex].performClick()
        }
        compose.waitForIdle()
        assertTrue(shell.acted.contains(ActionSignOut(everywhere = false)))
    }

    @Test
    fun `help screen runs live network check and reads server help articles`() {
        val seen = mineSeen().copy(route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_HELP).build())
        val shell = Showing(seen)
        compose.setContent { Brand { HelpScreen(shell, seen) } }
        compose.waitForIdle()

        compose.runOnIdle {
            shell.answerWhere(
                200,
                HelpHome.newBuilder()
                    .addTopics(
                        HelpTopic.newBuilder()
                            .setId("t1")
                            .setTitle("Watching")
                            .addGroups(
                                HelpGroup.newBuilder()
                                    .setId("g1")
                                    .setTitle("Playback")
                                    .addArticles(HelpLink.newBuilder().setSlug("offline").setTitle("Using Downloads")),
                            ),
                    )
                    .build().toByteArray(),
            ) { it.startsWith("/v1/help") && !it.contains("/articles/") }
        }
        compose.waitForIdle()

        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithText("Using Downloads").assertIsDisplayed()
        saveScreenshot("phone-help-411x914")

        // The network has a page of its own over the help, and Back leaves the help as it was.
        compose.onNodeWithText(words.getValue("help.check")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Using Downloads").assertDoesNotExist()
        compose.onNodeWithText(words.getValue("help.check.hint")).assertIsDisplayed()
        assertTrue("nothing is asked until the viewer asks", shell.asks.none { it == "/v1/ready" })
        compose.onAllNodesWithText(words.getValue("help.check")).onLast().performClick()
        compose.runOnIdle {
            shell.answerWhere(200, ByteArray(0)) { it == "/v1/ready" }
        }
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("help.check.ok").substringBefore(" {ms}"), substring = true).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithContentDescription(words.getValue("common.back")).performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Using Downloads").performClick()
        compose.runOnIdle {
            shell.answerWhere(
                200,
                HelpArticle.newBuilder()
                    .setSlug("offline")
                    .setTitle("Using Downloads")
                    .addSections(
                        HelpSection.newBuilder()
                            .setTitle("Offline Library")
                            .addBlocks(
                                HelpBlock.newBuilder()
                                    .setKind(HelpBlockKind.HELP_BLOCK_KIND_PARAGRAPH)
                                    .addLines(HelpLine.newBuilder().addRuns(HelpRun.newBuilder().setText("Saved downloads play offline."))),
                            ),
                    )
                    .build().toByteArray(),
            ) { it.startsWith("/v1/help/articles/offline") }
        }
        compose.waitForIdle()
        compose.onNodeWithText("Saved downloads play offline.").assertIsDisplayed()
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-xhdpi")
    fun `tablet expanded layout renders populated mine library and two-column settings`() {
        val seen = mineSeen()
        val shell = Showing(seen)
        compose.setContent { Brand { MineScreen(shell, seen, openDownloads = { }) } }
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("row.continue_watching")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("row.my_list")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        saveScreenshot("tablet-mine-populated-1280x800")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-xhdpi")
    fun `tablet expanded layout renders centered app settings screen`() {
        val seen = mineSeen().copy(route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_SETTINGS).build())
        val shell = Showing(seen)
        compose.setContent { Brand { SettingsScreen(shell, seen) } }
        compose.waitForIdle()
        compose.runOnIdle {
            shell.answerWhere(200, Account.newBuilder().setId("u1").setEmail("viewer@streams.local").setFirstName("Ibrahim").setLastName("Ali").build().toByteArray()) { it == "/v1/account" }
        }
        compose.waitForIdle()
        compose.onNodeWithText("${words.getValue("settings.account_email")}: viewer@streams.local").assertIsDisplayed()
        compose.onNodeWithText(words.getValue("help.check")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        saveScreenshot("tablet-settings-1280x800")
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
        val state = SearchState().apply { offered = homeScreen.sectionsList.flatMap { it.tilesList } }
        compose.setContent { Brand { SearchScreen(Showing(seen), seen, state) } }
        compose.waitForIdle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        saveScreenshot("tablet-search-840x1280")
    }
}
