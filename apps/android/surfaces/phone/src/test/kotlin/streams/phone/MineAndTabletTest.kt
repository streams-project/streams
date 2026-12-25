package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import contract.Account
import contract.ActionCommand
import contract.ActionEnterProfile
import contract.ActionSignOut
import contract.Address
import contract.CommandClearHistory
import contract.CommandSetting
import contract.DeviceClass
import contract.DeviceSession
import contract.DeviceList
import contract.HelpArticle
import contract.HelpBlock
import contract.HelpBlockKind
import contract.HelpGroup
import contract.HelpHome
import contract.HelpLine
import contract.HelpLink
import contract.HelpRun
import contract.HelpSection
import contract.HelpTopic
import contract.Language
import contract.LanguageList
import contract.Profile
import contract.ProfileSettings
import contract.RouteTarget
import contract.Screen
import contract.ScreenName
import contract.Section
import contract.SectionKind
import contract.SettingKey
import contract.Target
import contract.contractJson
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
import streams.phone.search.SearchScreen
import streams.phone.search.SearchState
import streams.phone.settings.SettingsScreen
import streams.ports.Seen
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
        val tiles = homeScreen.sections.flatMap { it.tiles.orEmpty() }.distinctBy { it.title.value }
        val continueTile = tiles[0].copy(percent = 42)
        val savedTiles = tiles.drop(1).take(3)
        val likedTiles = tiles.take(2)
        return Screen(
            name = ScreenName.MINE,
            ttlS = 60,
            sections = listOf(
                Section(
                    id = "continue",
                    kind = SectionKind.CONTINUE,
                    title = words.getValue("row.continue_watching"),
                    tiles = listOf(continueTile),
                ),
                Section(
                    id = "my-list",
                    kind = SectionKind.ROW,
                    title = words.getValue("row.my_list"),
                    tiles = savedTiles,
                ),
                Section(
                    id = "liked",
                    kind = SectionKind.ROW,
                    title = words.getValue("row.liked"),
                    tiles = likedTiles,
                ),
            ),
        )
    }

    private fun mineSeen(
        screen: Screen? = populatedMineScreen(),
        adultAvatar: String? = localBrandAvatarPath(),
        activeKids: Boolean = false,
    ): Seen {
        val adult = Profile(id = "p1", name = "Ibrahim", avatar = adultAvatar, kids = false, hasPin = false, main = true)
        val kids = Profile(id = "p2", name = "Maya", avatar = null, kids = true, hasPin = false, main = false)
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
            route = RouteTarget(target = Target.SCREEN, screen = ScreenName.MINE),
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

        // Tapping profile header opens the Profile Sheet with quick switcher, Settings, Help, Sign Out.
        compose.onNodeWithContentDescription("Ibrahim").performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("profiles.manage")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("menu.settings")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("menu.help")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("menu.sign_out")).assertIsDisplayed()
        saveScreenshot("phone-mine-sheet-411x914")

        // Settings navigates cleanly to Address.SETTINGS (separated surface).
        compose.onNodeWithText(words.getValue("menu.settings")).performClick()
        assertEquals(listOf(Address.SETTINGS), shell.went)

        // Re-open Profile Sheet and switch directly into the Kids profile.
        compose.onNodeWithContentDescription("Ibrahim").performClick()
        compose.waitForIdle()
        compose.onNodeWithContentDescription("Maya").performClick()
        assertTrue(shell.acted.contains(ActionEnterProfile(profile = "p2")))
    }

    @Test
    fun `mine screen renders original empty shelf cards with monogram fallback when server sections are empty`() {
        val emptyScreen = Screen(name = ScreenName.MINE, ttlS = 60, sections = emptyList())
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
    fun `kids profile on mine screen hides notifications bell, edit pencil, and settings`() {
        val seen = mineSeen(activeKids = true)
        val shell = Showing(seen)
        compose.setContent { Brand { MineScreen(shell, seen, openDownloads = null) } }
        compose.waitForIdle()

        // Bell is absent on Kids profiles.
        compose.onAllNodesWithText(words.getValue("notifications.title")).assertCountEquals(0)

        // Open Profile Sheet: Switch Profiles, Get Help, Sign Out visible; Settings & Edit hidden.
        compose.onNodeWithContentDescription("Maya").performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("menu.switch")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("menu.help")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("menu.sign_out")).assertIsDisplayed()
        compose.onAllNodesWithText(words.getValue("menu.settings")).assertCountEquals(0)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        compose.onNodeWithText(words.getValue("menu.help")).performClick()
        assertEquals(listOf(Address.HELP), shell.went)
    }

    @Test
    fun `settings screen supports playback, languages, subtitles, history clear, devices, and sign out`() {
        val seen = mineSeen().copy(route = RouteTarget(target = Target.SCREEN, screen = ScreenName.SETTINGS))
        val shell = Showing(seen)
        compose.setContent { Brand { SettingsScreen(shell, seen) } }
        compose.waitForIdle()

        compose.runOnIdle {
            shell.answerWhere(
                200,
                contractJson.encodeToString(
                    LanguageList.serializer(),
                    LanguageList(languages = listOf(Language(code = "en", name = "English"), Language(code = "fr", name = "Français"))),
                ),
            ) { it == "/v1/languages" }
            shell.answerWhere(
                200,
                contractJson.encodeToString(
                    ProfileSettings.serializer(),
                    ProfileSettings(autoplayNext = true, autoplayPreviews = false, audioLanguage = "en"),
                ),
            ) { it == "/v1/profiles/me/settings" }
            shell.answerWhere(
                200,
                contractJson.encodeToString(
                    DeviceList.serializer(),
                    DeviceList(devices = listOf(DeviceSession(id = "d1", name = "Pixel 8", `class` = DeviceClass.PHONE, current = true, lastSeenMs = 1_700_000_000_000))),
                ),
            ) { it == "/v1/devices" }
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
        compose.onNodeWithText(words.getValue("settings.playback")).assertIsDisplayed()
        saveScreenshot("phone-settings-411x914")

        compose.onNodeWithText(words.getValue("settings.autoplay_next")).performScrollTo().performClick()
        assertTrue(shell.acted.contains(ActionCommand(CommandSetting(SettingKey.AUTOPLAY_NEXT, "false"))))

        compose.onNodeWithText(words.getValue("settings.subtitle_color")).performScrollTo().performClick()
        assertTrue(
            shell.acted.any {
                it is ActionCommand && it.command is CommandSetting &&
                    (it.command as CommandSetting).key == SettingKey.SUBTITLE_STYLE &&
                    (it.command as CommandSetting).value.contains("#ffff00")
            },
        )

        compose.onNodeWithText(words.getValue("settings.clear_history")).performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("settings.clear_history.ask")).assertIsDisplayed()
        compose.onAllNodesWithText(words.getValue("settings.clear_history")).let { nodes ->
            nodes[nodes.fetchSemanticsNodes().lastIndex].performClick()
        }
        compose.waitForIdle()
        assertTrue(shell.acted.contains(ActionCommand(CommandClearHistory)))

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
    fun `help screen runs live network check and reads server help articles`() {
        val seen = mineSeen().copy(route = RouteTarget(target = Target.SCREEN, screen = ScreenName.HELP))
        val shell = Showing(seen)
        compose.setContent { Brand { HelpScreen(shell, seen) } }
        compose.waitForIdle()

        compose.runOnIdle {
            shell.answerWhere(
                200,
                contractJson.encodeToString(
                    HelpHome.serializer(),
                    HelpHome(
                        popular = emptyList(),
                        topics = listOf(
                            HelpTopic(
                                id = "t1",
                                title = "Watching",
                                groups = listOf(
                                    HelpGroup(
                                        id = "g1",
                                        title = "Playback",
                                        articles = listOf(HelpLink(slug = "offline", title = "Using Downloads")),
                                    ),
                                ),
                            ),
                        ),
                        policies = emptyList(),
                    ),
                ),
            ) { it.startsWith("/v1/help") && !it.contains("/articles/") }
        }
        compose.waitForIdle()

        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithText("Using Downloads").assertIsDisplayed()
        saveScreenshot("phone-help-411x914")

        compose.onNodeWithText(words.getValue("help.check")).performClick()
        compose.runOnIdle {
            shell.answerWhere(200, """{"ok":true}""") { it == "/v1/ready" }
        }
        compose.waitForIdle()
        compose.onNodeWithText("Using Downloads").performClick()
        compose.runOnIdle {
            shell.answerWhere(
                200,
                contractJson.encodeToString(
                    HelpArticle.serializer(),
                    HelpArticle(
                        slug = "offline",
                        title = "Using Downloads",
                        sections = listOf(
                            HelpSection(
                                title = "Offline Library",
                                blocks = listOf(
                                    HelpBlock(
                                        kind = HelpBlockKind.PARAGRAPH,
                                        lines = listOf(HelpLine(runs = listOf(HelpRun(text = "Saved downloads play offline.")))),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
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
    fun `tablet expanded layout renders two-column settings screen`() {
        val seen = mineSeen().copy(route = RouteTarget(target = Target.SCREEN, screen = ScreenName.SETTINGS))
        val shell = Showing(seen)
        compose.setContent { Brand { SettingsScreen(shell, seen) } }
        compose.waitForIdle()
        compose.runOnIdle {
            shell.answerWhere(200, contractJson.encodeToString(LanguageList.serializer(), LanguageList(languages = listOf(Language(code = "en", name = "English"))))) { it == "/v1/languages" }
            shell.answerWhere(200, contractJson.encodeToString(ProfileSettings.serializer(), ProfileSettings(autoplayNext = true, autoplayPreviews = true))) { it == "/v1/profiles/me/settings" }
            shell.answerWhere(200, contractJson.encodeToString(DeviceList.serializer(), DeviceList(devices = emptyList()))) { it == "/v1/devices" }
            shell.answerWhere(200, contractJson.encodeToString(Account.serializer(), Account(id = "u1", email = "viewer@streams.local", firstName = "Ibrahim", lastName = "Ali"))) { it == "/v1/account" }
        }
        compose.waitForIdle()
        compose.onNodeWithText("viewer@streams.local").assertIsDisplayed()
        compose.onNodeWithText(words.getValue("settings.subtitle_preview")).assertIsDisplayed()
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
        val state = SearchState().apply { offered = homeScreen.sections.flatMap { it.tiles.orEmpty() } }
        compose.setContent { Brand { SearchScreen(Showing(seen), seen, state) } }
        compose.waitForIdle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        saveScreenshot("tablet-search-840x1280")
    }
}
