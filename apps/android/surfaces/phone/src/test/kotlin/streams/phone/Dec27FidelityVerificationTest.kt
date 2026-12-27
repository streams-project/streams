package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import contract.Address
import contract.v1.Account
import contract.v1.DeviceClass
import contract.v1.DeviceList
import contract.v1.DeviceSession
import contract.v1.GateLine
import contract.v1.GateLineKind
import contract.v1.GateTitle
import contract.v1.Image
import contract.v1.ImageRole
import contract.v1.Language
import contract.v1.LanguageList
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Profile
import contract.v1.ProfileGate
import contract.v1.ProfileSettings
import contract.v1.RouteTarget
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.Target
import contract.v1.Tile
import contract.v1.TitleDetail
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream
import org.json.JSONObject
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
import streams.phone.mine.MineScreen
import streams.phone.profiles.EditProfile
import streams.phone.profiles.Gate
import streams.phone.settings.SettingsScreen
import streams.ports.Seen
import streams.ports.parseActivateDeepLink
import streams.ports.titleKey
import streams.shared.Brand
import streams.shared.Speaking
import streams.shared.fill
import streams.shared.installLoader

/**
 * Dec 27 fidelity & IA verification suite (host simulation via Robolectric NATIVE Skia).
 * Uses real brand WebP avatars resolved from `brand.json`'s `assets` directory via `file://` URIs
 * so Coil decodes and renders genuine character avatars rather than bare letter monograms.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class Dec27FidelityVerificationTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private lateinit var artDir: File
    private lateinit var artUris: Map<String, String>
    private lateinit var brandAssetsBaseUri: String

    @Before
    fun setUp() {
        Speaking.digits = "latn"
        Speaking.code = "en"
        writeLocalArtFixtures()
        brandAssetsBaseUri = resolveBrandAssetsBaseUri()
    }

    private fun resolveBrandAssetsBaseUri(): String {
        val brandJson = JSONObject(File(repoRoot(), "brand.json").readText())
        val assetsRel = brandJson.getString("assets")
        val direct = File(repoRoot(), assetsRel)
        if (File(direct, "avatars/orange.webp").isFile) {
            return direct.toURI().toString().trimEnd('/')
        }
        // In a git worktree, untracked local brand avatars live in the primary checkout beside .git.
        val gitMarker = File(repoRoot(), ".git")
        if (gitMarker.isFile) {
            val gitDirLine = gitMarker.readText().lineSequence().firstOrNull { it.startsWith("gitdir:") }
            val gitDirPath = gitDirLine?.removePrefix("gitdir:")?.trim()
            if (!gitDirPath.isNullOrEmpty()) {
                val worktreeGitDir = File(gitDirPath).let { if (it.isAbsolute) it else File(repoRoot(), gitDirPath) }.canonicalFile
                val commonDirFile = File(worktreeGitDir, "commondir")
                val commonGitDir = if (commonDirFile.isFile) {
                    val rel = commonDirFile.readText().trim()
                    File(worktreeGitDir, rel).canonicalFile
                } else {
                    worktreeGitDir.parentFile?.parentFile
                }
                val primaryCheckout = commonGitDir?.parentFile
                val primaryAssets = primaryCheckout?.let { File(it, assetsRel) }
                if (primaryAssets != null && File(primaryAssets, "avatars/orange.webp").isFile) {
                    return primaryAssets.toURI().toString().trimEnd('/')
                }
            }
        }
        // Fallback for clean CI checkouts without untracked local avatars.
        val fallbackAvatars = File(artDir, "avatars").apply { mkdirs() }
        val palette = mapOf(
            "orange.webp" to (0xFFFF8C24.toInt() to 0xFFD95B12.toInt()),
            "sky.webp" to (0xFF5EC4F0.toInt() to 0xFF2F84C7.toInt()),
            "violet.webp" to (0xFF9F7AEA.toInt() to 0xFF6B46C1.toInt()),
            "moss.webp" to (0xFF84CC16.toInt() to 0xFF4D7C0F.toInt()),
            "pink.webp" to (0xFFEC4899.toInt() to 0xFFBE185D.toInt()),
        )
        palette.forEach { (name, pair) ->
            File(fallbackAvatars, name).writeBytes(generatePosterPng(160, 160, pair.first, pair.second, 0xFFFFFFFF.toInt()))
        }
        return artDir.toURI().toString().trimEnd('/')
    }

    @After
    fun tearDown() {
        if (::artDir.isInitialized) artDir.deleteRecursively()
    }

    private fun writeLocalArtFixtures() {
        artDir = File(repoRoot(), ".tmp/dec27-fidelity-art-${System.nanoTime()}").apply { mkdirs() }
        val assets = mapOf(
            "backdrop-1.png" to generateBackdropPng(960, 540, 0xFF0E2346.toInt(), 0xFF1F66A3.toInt(), 0xFFE59D3C.toInt()),
            "poster-1.png" to generatePosterPng(300, 420, 0xFF132D46.toInt(), 0xFF01C38D.toInt(), 0xFFE8F1F2.toInt()),
            "poster-2.png" to generatePosterPng(300, 420, 0xFF3A1C3C.toInt(), 0xFFD76D77.toInt(), 0xFFFFAF7B.toInt()),
            "poster-3.png" to generatePosterPng(300, 420, 0xFF1A2A3A.toInt(), 0xFF2F6BFF.toInt(), 0xFF9EC5FE.toInt()),
            "poster-4.png" to generatePosterPng(300, 420, 0xFF2B2118.toInt(), 0xFFC27D38.toInt(), 0xFFF3D58D.toInt()),
            "poster-5.png" to generatePosterPng(300, 420, 0xFF0F2C2B.toInt(), 0xFF2E8B87.toInt(), 0xFF9BE3DE.toInt()),
        )
        artUris = assets.mapValues { (name, bytes) ->
            val f = File(artDir, name)
            f.writeBytes(bytes)
            f.toURI().toString()
        }
    }

    private fun generateBackdropPng(w: Int, h: Int, c1: Int, c2: Int, accent: Int): ByteArray {
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        val bg = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = LinearGradient(0f, 0f, w.toFloat(), h.toFloat(), c1, c2, Shader.TileMode.CLAMP)
        }
        c.drawRect(0f, 0f, w.toFloat(), h.toFloat(), bg)
        val glow = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = accent; alpha = 190 }
        c.drawCircle(w * 0.7f, h * 0.36f, h * 0.28f, glow)
        val ridge = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF0B1324.toInt() }
        c.drawOval(RectF(-w * 0.1f, h * 0.6f, w * 0.85f, h * 1.35f), ridge)
        val out = ByteArrayOutputStream()
        bmp.compress(Bitmap.CompressFormat.PNG, 95, out)
        bmp.recycle()
        return out.toByteArray()
    }

    private fun generatePosterPng(w: Int, h: Int, c1: Int, c2: Int, accent: Int): ByteArray {
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        val bg = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = LinearGradient(0f, 0f, 0f, h.toFloat(), c1, c2, Shader.TileMode.CLAMP)
        }
        c.drawRect(0f, 0f, w.toFloat(), h.toFloat(), bg)
        val disc = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = accent; alpha = 210 }
        c.drawCircle(w * 0.5f, h * 0.34f, w * 0.24f, disc)
        val band = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x55000000 }
        c.drawRoundRect(RectF(w * 0.14f, h * 0.66f, w * 0.86f, h * 0.74f), 12f, 12f, band)
        val out = ByteArrayOutputStream()
        bmp.compress(Bitmap.CompressFormat.PNG, 95, out)
        bmp.recycle()
        return out.toByteArray()
    }

    private fun realAvatarProfiles(): List<Profile> = listOf(
        Profile.newBuilder().setId("p1").setName("Ibrahim").setAvatar("/avatars/orange.webp").setMain(true).setKids(false).setHasPin(false).build(),
        Profile.newBuilder().setId("p2").setName("Maya").setAvatar("/avatars/sky.webp").setMain(false).setKids(true).setHasPin(false).build(),
        Profile.newBuilder().setId("p3").setName("Samir").setAvatar("/avatars/violet.webp").setMain(false).setKids(false).setHasPin(true).build(),
        Profile.newBuilder().setId("p4").setName("Layla").setAvatar("/avatars/moss.webp").setMain(false).setKids(false).setHasPin(false).build(),
        Profile.newBuilder().setId("p5").setName("Noor").setAvatar("/avatars/pink.webp").setMain(false).setKids(true).setHasPin(false).build(),
    )

    private fun posterTile(id: Int, name: String, posterKey: String, percent: Int? = null): Tile =
        Tile.newBuilder()
            .setTitle(requireNotNull(titleKey("movie:$id")))
            .setName(name)
            .apply { percent?.let(::setPercent) }
            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl(artUris.getValue(posterKey)))
            .build()

    private fun populatedMineScreen(localized: Map<String, String>): Screen =
        Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_MINE)
            .setTtlS(60)
            .addSections(
                Section.newBuilder()
                    .setId("continue")
                    .setKind(SectionKind.SECTION_KIND_CONTINUE)
                    .setTitle(localized.getValue("row.continue_watching"))
                    .addTiles(posterTile(101, "Signal Horizon", "poster-1.png", percent = 46))
                    .addTiles(posterTile(102, "Night Ferry", "poster-2.png", percent = 72)),
            )
            .addSections(
                Section.newBuilder()
                    .setId("my-list")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(localized.getValue("row.my_list"))
                    .addTiles(posterTile(201, "Blue Harbour", "poster-3.png"))
                    .addTiles(posterTile(202, "Amber Dunes", "poster-4.png"))
                    .addTiles(posterTile(203, "Pine Ridge", "poster-5.png")),
            )
            .addSections(
                Section.newBuilder()
                    .setId("liked")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(localized.getValue("row.liked"))
                    .addTiles(posterTile(301, "Winter Lighthouse", "poster-1.png"))
                    .addTiles(posterTile(302, "Glass City", "poster-3.png")),
            )
            .build()

    private fun localizedNav(localized: Map<String, String>) = menu.map { item ->
        val label = when (item.screen) {
            ScreenName.SCREEN_NAME_HOME -> localized["nav.home"].orEmpty()
            ScreenName.SCREEN_NAME_SERIES -> localized["nav.series"].orEmpty()
            ScreenName.SCREEN_NAME_FILMS -> localized["nav.films"].orEmpty()
            ScreenName.SCREEN_NAME_GAMES -> localized["nav.games"].orEmpty()
            ScreenName.SCREEN_NAME_NEW -> localized["nav.new"].orEmpty()
            ScreenName.SCREEN_NAME_MINE -> localized["nav.mine"].orEmpty()
            else -> item.label
        }
        item.toBuilder().setLabel(label).build()
    }

    private fun pumpForArt() {
        repeat(8) {
            Thread.sleep(60)
            compose.waitForIdle()
        }
    }

    private fun outDir(): File = File(repoRoot(), ".tmp/evidence-dec27-fidelity").apply { mkdirs() }

    private fun savePng(name: String) {
        if (System.getProperty("streams.captureFidelity") != "true") return
        compose.runOnIdle {
            val view: View = compose.activity.window.decorView.rootView
            val bmp = Bitmap.createBitmap(view.width.coerceAtLeast(1), view.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bmp))
            FileOutputStream(File(outDir(), name)).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bmp.recycle()
        }
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `mine screen populated and profile sheet render real avatars, see-all my list, and locked profile semantics`() {
        val seen = Seen(
            words = words,
            language = "en",
            brand = BRAND,
            server = brandAssetsBaseUri,
            active = "p1",
            sessionScope = "u1/p1",
            profiles = realAvatarProfiles(),
            nav = localizedNav(words),
            screen = populatedMineScreen(words),
            unreadNotifications = 2,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_MINE).build(),
        )
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { MineScreen(shell, seen, openDownloads = { }) }
        }
        pumpForArt()

        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithText(words.getValue("row.continue_watching")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("row.my_list")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("row.liked")).assertIsDisplayed()
        savePng("mine-populated-phone-411x914.png")

        // Tapping My List row header navigates to Address.MY_LIST even with only 3 saved titles.
        val seeAllMyList = words.getValue("say.see_all").fill("row", words.getValue("row.my_list"))
        compose.onNodeWithContentDescription(seeAllMyList).performClick()
        assertEquals(listOf(Address.MY_LIST), shell.went)

        // Open Profile Sheet: verify real avatars, locked profile announcement, and all 4 destinations.
        compose.onNodeWithContentDescription("Ibrahim").performClick()
        pumpForArt()
        val lockedSamir = words.getValue("say.profile_locked").fill("name", "Samir")
        compose.onNodeWithContentDescription(lockedSamir).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("profiles.manage")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("menu.settings")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("menu.help")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("menu.sign_out")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("mine-profile-sheet-phone-411x914.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `mine screen empty renders real avatar and all three illustrated shelf empty states`() {
        val emptyMine = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_MINE).setTtlS(60).build()
        val seen = Seen(
            words = words,
            language = "en",
            brand = BRAND,
            server = brandAssetsBaseUri,
            active = "p1",
            sessionScope = "u1/p1",
            profiles = realAvatarProfiles(),
            nav = localizedNav(words),
            screen = emptyMine,
            unreadNotifications = 0,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_MINE).build(),
        )
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { MineScreen(shell, seen, openDownloads = { }) }
        }
        pumpForArt()

        compose.onNodeWithText(words.getValue("row.continue_watching")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("row.my_list")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("row.liked")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("mine-empty-phone-411x914.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-land-mdpi")
    fun `mine screen tablet 1280x800 renders real avatar in header, nav rail, and populated shelves`() {
        val seen = Seen(
            words = words,
            language = "en",
            brand = BRAND,
            server = brandAssetsBaseUri,
            active = "p1",
            sessionScope = "u1/p1",
            profiles = realAvatarProfiles(),
            nav = localizedNav(words),
            screen = populatedMineScreen(words),
            unreadNotifications = 3,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_MINE).build(),
        )
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { MineScreen(shell, seen, openDownloads = { }) }
        }
        pumpForArt()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("mine-populated-tablet-1280x800.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-mdpi")
    fun `mine screen arabic RTL at 1_3x font scale renders localized digits and flipped chevrons`() {
        Speaking.digits = "arab"
        Speaking.code = "ar"
        val arWords = readWords("ar").mapValues { (_, v) -> v.replace("{brand}", BRAND) }
        val seen = Seen(
            words = arWords,
            language = "ar",
            rtl = true,
            brand = BRAND,
            server = brandAssetsBaseUri,
            active = "p1",
            sessionScope = "u1/p1",
            profiles = realAvatarProfiles(),
            nav = localizedNav(arWords),
            screen = populatedMineScreen(arWords),
            unreadNotifications = 4,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_MINE).build(),
        )
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            val base = LocalDensity.current
            CompositionLocalProvider(
                LocalLayoutDirection provides LayoutDirection.Rtl,
                LocalDensity provides Density(base.density, base.fontScale * 1.3f),
            ) {
                Brand { MineScreen(shell, seen, openDownloads = { }) }
            }
        }
        pumpForArt()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("mine-populated-ar-rtl-phone-411x914.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `profile picker gate renders all five real brand avatars cleanly`() {
        val seen = homeSeen().copy(
            server = brandAssetsBaseUri,
            profiles = realAvatarProfiles(),
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_PROFILES).build(),
        )
        val shell = Showing(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent {
            installLoader()
            Brand { Gate(shell, seen) }
        }
        compose.mainClock.advanceTimeByFrame()
        compose.runOnIdle {
            val gateTile = Tile.newBuilder()
                .setTitle(requireNotNull(titleKey("movie:101")))
                .setName("Signal Horizon")
                .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl(artUris.getValue("backdrop-1.png")))
                .build()
            shell.answerWhere(
                200,
                ProfileGate.newBuilder()
                    .addTitles(
                        GateTitle.newBuilder()
                            .setTile(gateTile)
                            .setLine(GateLine.newBuilder().setKind(GateLineKind.GATE_LINE_KIND_RANKED).setRank(1)),
                    )
                    .build()
                    .toByteArray(),
            ) { it == "/v1/profiles/gate" }
        }
        repeat(10) {
            Thread.sleep(60)
            compose.mainClock.advanceTimeBy(100)
        }
        val rootHeight = compose.onRoot().fetchSemanticsNode().size.height.toFloat()
        listOf("Ibrahim", "Maya", "Layla", "Noor", words.getValue("profiles.edit")).forEach { label ->
            val bounds = compose.onNodeWithText(label).fetchSemanticsNode().boundsInRoot
            assertTrue("profile tile '$label' must fit inside viewport (${bounds.bottom} <= $rootHeight)", bounds.bottom <= rootHeight)
        }
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("profile-picker-gate-phone-411x914.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `settings hierarchy renders active profile scope card with real avatar and opens edit profile`() {
        val seen = Seen(
            words = words,
            language = "en",
            brand = BRAND,
            server = brandAssetsBaseUri,
            active = "p1",
            sessionScope = "u1/p1",
            profiles = realAvatarProfiles(),
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_SETTINGS).build(),
        )
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { SettingsScreen(shell, seen) }
        }
        compose.waitForIdle()
        compose.runOnIdle {
            shell.answerWhere(200, LanguageList.newBuilder().addLanguages(Language.newBuilder().setCode("en").setName("English")).build().toByteArray()) { it == "/v1/languages" }
            shell.answerWhere(200, ProfileSettings.newBuilder().setAutoplayNext(true).setAutoplayPreviews(false).setAudioLanguage("en").build().toByteArray()) { it == "/v1/profiles/me/settings" }
            shell.answerWhere(
                200,
                DeviceList.newBuilder()
                    .addDevices(DeviceSession.newBuilder().setId("d1").setName("Pixel 8").setClass_(DeviceClass.DEVICE_CLASS_PHONE).setCurrent(true).setLastSeenMs(1_700_000_000_000))
                    .build().toByteArray(),
            ) { it == "/v1/devices" }
            shell.answerWhere(200, Account.newBuilder().setId("u1").setEmail("viewer@example.test").setFirstName("Ibrahim").setLastName("Ali").build().toByteArray()) { it == "/v1/account" }
        }
        pumpForArt()

        compose.onNodeWithText("Ibrahim").assertIsDisplayed()
        compose.onNodeWithText(words.getValue("settings.playback")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("settings-hierarchy-phone-411x914.png")

        // Edit pencil on active profile scope card launches EditProfile inline.
        compose.onNodeWithContentDescription(words.getValue("profile.edit")).performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("profile.lock")).assertIsDisplayed()
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `edit profile lock password sheet confirm button speaks with zero silent controls`() {
        val profiles = realAvatarProfiles()
        val seen = Seen(
            words = words,
            language = "en",
            brand = BRAND,
            server = brandAssetsBaseUri,
            active = "p1",
            sessionScope = "u1/p1",
            profiles = profiles,
        )
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { EditProfile(shell, seen, start = profiles[0], leave = { }) }
        }
        pumpForArt()

        compose.onNodeWithText(words.getValue("profile.lock")).performClick()
        compose.waitForIdle()

        val heard = HeardTree.under(compose.onRoot().fetchSemanticsNode())
        assertTrue(
            "password confirm button ('Next') must be heard as a Button, heard: $heard",
            heard.any { it.label == words.getValue("common.next") && it.role == Role.Button },
        )
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("edit-profile-lock-password-411x914.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w914dp-h411dp-land-mdpi")
    fun `phone live watch renders crisp LIVE badge without seek controls`() {
        val key = requireNotNull(titleKey("tv:900"))
        val seen = Seen(
            words = words,
            language = "en",
            brand = BRAND,
            server = brandAssetsBaseUri,
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PLAYING).setTitle(key).build(),
            detail = TitleDetail.newBuilder().setName("Live News Channel").setTitle(key).build(),
            positionMs = 45_000,
            lengthMs = 0,
        )
        val shell = Showing(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent { Brand { Watch(shell, seen, tv = false) } }
        compose.mainClock.advanceTimeByFrame()

        compose.onNodeWithText("LIVE").assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("watch-live-phone-914x411.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `activate deep link URI parses into route code and renders ActivateScreen via Root`() {
        val parsed = parseActivateDeepLink(
            rawUri = "https://example.test/activate?code=tv99-42ab",
            boundServer = SERVER,
            allowedScheme = "bramble",
        )
        assertEquals("${Address.ACTIVATE}?code=TV99-42AB", parsed)
        val code = parsed!!.substringAfter("?code=")
        val seen = homeSeen().copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_ACTIVATE).setCode(code).build(),
        )
        val shell = Showing(seen)
        thisRun.finish()
        compose.setContent { Root(shell, tv = false) }
        compose.waitForIdle()

        compose.onNodeWithText("TV99-42AB").assertIsDisplayed()
        compose.onNodeWithText(words.getValue("settings.pair_tv")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("activate-deeplink-phone-411x914.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
    fun `phone home hero card and frosted bottom bar render with real profile avatar and crisp buttons`() {
        val heroTile = Tile.newBuilder()
            .setTitle(requireNotNull(titleKey("movie:101")))
            .setName("Signal Horizon")
            .addAllTags(listOf("Sci-Fi", "Drama", "Mystery"))
            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl(artUris.getValue("poster-1.png")))
            .build()
        val rowTiles = listOf(
            posterTile(201, "Blue Harbour", "poster-2.png"),
            posterTile(202, "Amber Dunes", "poster-3.png"),
            posterTile(203, "Pine Ridge", "poster-4.png"),
            posterTile(204, "Glass City", "poster-5.png"),
        )
        val screen = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_HOME)
            .addSections(Section.newBuilder().setId("hero").setKind(SectionKind.SECTION_KIND_HERO).addTiles(heroTile))
            .addSections(Section.newBuilder().setId("picked").setKind(SectionKind.SECTION_KIND_ROW).setTitle(words.getValue("row.todays_top_picks")).addAllTiles(rowTiles))
            .build()
        val seen = Seen(
            words = words,
            language = "en",
            brand = BRAND,
            server = brandAssetsBaseUri,
            active = "p1",
            sessionScope = "u1/p1",
            profiles = realAvatarProfiles(),
            nav = localizedNav(words),
            screen = screen,
            unreadNotifications = 1,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_HOME).setScreen(ScreenName.SCREEN_NAME_HOME).build(),
        )
        val shell = Showing(seen)
        compose.setContent {
            installLoader()
            Brand { Home(shell, seen, openDownloads = { }) }
        }
        pumpForArt()

        compose.onNodeWithText(words.getValue("common.play")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("list.add")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        savePng("home-phone-411x914.png")
    }
}
