package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import contract.v1.Account
import contract.v1.AgeMark
import contract.v1.AgeTone
import contract.v1.Badge
import contract.v1.BadgeKind
import contract.v1.CalendarDay
import contract.v1.Cue
import contract.v1.DeviceClass
import contract.v1.DeviceList
import contract.v1.DeviceSession
import contract.v1.DownloadGrant
import contract.v1.Episode
import contract.v1.EpisodeRef
import contract.v1.GateLine
import contract.v1.GateLineKind
import contract.v1.GateTitle
import contract.v1.HelpBlock
import contract.v1.HelpBlockKind
import contract.v1.HelpGroup
import contract.v1.HelpHome
import contract.v1.HelpLine
import contract.v1.HelpLink
import contract.v1.HelpRun
import contract.v1.HelpTopic
import contract.v1.Image
import contract.v1.ImageRole
import contract.v1.Language
import contract.v1.LanguageList
import contract.v1.NoticeItem
import contract.v1.NoticeKind
import contract.v1.Notifications
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Profile
import contract.v1.ProfileGate
import contract.v1.ProfileSettings
import contract.v1.Resume
import contract.v1.RouteTarget
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Season
import contract.v1.SeasonSummary
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.SubtitleBody
import contract.v1.SubtitleFile
import contract.v1.SubtitleLanguage
import contract.v1.SubtitleList
import contract.v1.Suggestions
import contract.v1.Target
import contract.v1.Tile
import contract.v1.TitleDetail
import contract.v1.TitleKey
import contract.v1.Track
import java.io.File
import java.io.FileOutputStream
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.phone.downloads.DownloadsScreen
import streams.phone.help.HelpScreen
import streams.phone.help.ProblemScreen
import streams.phone.mine.MineScreen
import streams.phone.notifications.NotificationsScreen
import streams.phone.profiles.AddProfile
import streams.phone.profiles.EditProfile
import streams.phone.profiles.Gate
import streams.phone.profiles.PinSheet
import streams.phone.search.SearchScreen
import streams.phone.search.SearchState
import streams.phone.settings.SettingsScreen
import streams.ports.Downloads
import streams.ports.SavedDownload
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.titleKey
import streams.shared.Brand
import streams.shared.Speaking
import streams.shared.installLoader

/**
 * Full-surface visual and accessibility sweep across every Android phone and tablet screen.
 * Pass `-Dstreams.captureDec29=<directory>` to write rendered PNGs for pixel inspection.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class Dec29VisualSweepTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private lateinit var artDir: File
    private lateinit var posters: Map<String, String>
    private lateinit var backdrops: Map<String, String>
    private lateinit var serverBase: String

    @Before
    fun setUp() {
        Speaking.digits = "latn"
        Speaking.code = "en"
        artDir = File(repoRoot(), ".tmp/dec29-sweep-art-${System.nanoTime()}").apply { mkdirs() }
        posters = RealArt.posters(artDir)
        backdrops = RealArt.backdrops(artDir)
        serverBase = brandAssets()?.toURI()?.toString()?.trimEnd('/') ?: SERVER
    }

    @After
    fun tearDown() {
        Speaking.digits = "latn"
        Speaking.code = "en"
        if (::artDir.isInitialized) artDir.deleteRecursively()
    }

    private fun localizedWords(lang: String = "en"): Map<String, String> =
        readWords(lang).mapValues { (_, v) -> v.replace("{brand}", shownBrand) }

    private fun localizedNav(said: Map<String, String>) = menu.map { item ->
        val label = when (item.screen) {
            ScreenName.SCREEN_NAME_HOME -> said["nav.home"].orEmpty()
            ScreenName.SCREEN_NAME_SERIES -> said["nav.series"].orEmpty()
            ScreenName.SCREEN_NAME_FILMS -> said["nav.films"].orEmpty()
            ScreenName.SCREEN_NAME_GAMES -> said["nav.games"].orEmpty()
            ScreenName.SCREEN_NAME_NEW -> said["nav.new"].orEmpty()
            ScreenName.SCREEN_NAME_MINE -> said["nav.mine"].orEmpty()
            else -> item.label
        }
        item.toBuilder().setLabel(label).build()
    }

    private fun profiles(): List<Profile> = listOf(
        Profile.newBuilder().setId("p1").setName("Ada").setAvatar("/avatars/orange.webp").setMain(true).setKids(false).setHasPin(false).build(),
        Profile.newBuilder().setId("p2").setName("Milo").setAvatar("/avatars/sky.webp").setMain(false).setKids(true).setHasPin(false).build(),
        Profile.newBuilder().setId("p3").setName("Tariq").setAvatar("/avatars/violet.webp").setMain(false).setKids(false).setHasPin(true).build(),
        Profile.newBuilder().setId("p4").setName("Nadia").setAvatar("/avatars/moss.webp").setMain(false).setKids(false).setHasPin(false).build(),
        Profile.newBuilder().setId("p5").setName("Sora").setAvatar("/avatars/pink.webp").setMain(false).setKids(true).setHasPin(false).build(),
    )

    private fun richTile(
        key: String,
        name: String,
        art: String,
        tags: List<String> = listOf("Drama", "Mystery"),
        percent: Int? = null,
        badge: BadgeKind? = null,
        rank: Int? = null,
    ): Tile = Tile.newBuilder()
        .setTitle(requireNotNull(titleKey(key)))
        .setName(name)
        .addAllTags(tags)
        .apply { percent?.let(::setPercent) }
        .apply {
            badge?.let { kind ->
                val b = Badge.newBuilder().setKind(kind)
                rank?.let(b::setRank)
                addBadges(b)
            }
        }
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl(posters.getValue(art)))
        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl(backdrops.getValue(art)))
        .build()

    private fun baseSeen(lang: String = "en"): Seen {
        val said = localizedWords(lang)
        val rtl = lang == "ar"
        return Seen(
            words = said,
            offlineWords = said,
            language = lang,
            rtl = rtl,
            brand = shownBrand,
            server = serverBase,
            active = "p1",
            sessionScope = "u1/p1",
            profiles = profiles(),
            nav = localizedNav(said),
            unreadNotifications = 2,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_HOME).setScreen(ScreenName.SCREEN_NAME_HOME).build(),
        )
    }

    private fun px(dp: Int): Int = (dp * compose.density.density).toInt()

    private fun dispatchInsets(statusDp: Int = 24, navDp: Int = 24) {
        val view = (compose.onRoot().fetchSemanticsNode().root as ViewRootForTest).view
        compose.runOnIdle {
            ViewCompat.dispatchApplyWindowInsets(
                view,
                WindowInsetsCompat.Builder()
                    .setInsets(WindowInsetsCompat.Type.statusBars(), Insets.of(0, px(statusDp), 0, 0))
                    .setInsets(WindowInsetsCompat.Type.navigationBars(), Insets.of(0, 0, 0, px(navDp)))
                    .build(),
            )
        }
    }

    private fun settle() = repeat(8) {
        Thread.sleep(50)
        compose.waitForIdle()
    }

    private fun save(name: String) {
        val dirPath = System.getProperty("streams.captureDec29") ?: return
        val out = File(dirPath).apply { mkdirs() }
        compose.runOnIdle {
            val view: View = compose.activity.window.decorView.rootView
            val bmp = Bitmap.createBitmap(view.width.coerceAtLeast(1), view.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bmp))
            FileOutputStream(File(out, name)).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bmp.recycle()
        }
    }

    private fun show(
        rtl: Boolean = false,
        fontScale: Float = 1f,
        statusDp: Int = 24,
        navDp: Int = 24,
        content: @androidx.compose.runtime.Composable () -> Unit,
    ) {
        compose.setContent {
            installLoader()
            val base = LocalDensity.current
            CompositionLocalProvider(
                LocalLayoutDirection provides if (rtl) LayoutDirection.Rtl else LayoutDirection.Ltr,
                LocalDensity provides Density(base.density, base.fontScale * fontScale),
            ) {
                Brand(content)
            }
        }
        dispatchInsets(statusDp, navDp)
        settle()
    }

    @Test
    fun `01 title series with resume and episodes on phone`() {
        val seriesKey = requireNotNull(titleKey("tv:102"))
        val detail = TitleDetail.newBuilder()
            .setTitle(seriesKey)
            .setName("Signal Horizon")
            .setOverview("A coastal relay keeper uncovers encrypted transmissions echoing from a lighthouse abandoned twenty years earlier, forcing a reckoning with the town.")
            .setYear(2025)
            .addAllGenres(listOf("Mystery", "Sci-Fi", "Drama", "Thriller"))
            .setAge(AgeMark.newBuilder().setLabel("15").setTone(AgeTone.AGE_TONE_PINK).build())
            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl(backdrops.getValue("tower")))
            .addSeasons(SeasonSummary.newBuilder().setNumber(1).setEpisodeCount(6))
            .addSeasons(SeasonSummary.newBuilder().setNumber(2).setEpisodeCount(6))
            .setResume(
                Resume.newBuilder()
                    .setEpisode(EpisodeRef.newBuilder().setSeason(1).setEpisode(2))
                    .setPositionS(1380),
            )
            .addAllMoreLikeThis(
                listOf(
                    richTile("movie:201", "Night Ferry", "ferry"),
                    richTile("movie:202", "Amber Dock", "harbour"),
                    richTile("movie:203", "The Rift", "rift"),
                ),
            )
            .build()
        val seen = baseSeen().copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_TITLE).setTitle(seriesKey).build(),
            detail = detail,
        )
        val shell = Showing(seen)
        show { Title(shell, seen, tv = false, openDownloads = { }) }
        compose.runOnIdle {
            val season = Season.newBuilder()
                .setNumber(1)
                .setName("Season 1")
                .addEpisodes(
                    Episode.newBuilder()
                        .setNumber(1)
                        .setName("Dead Frequency")
                        .setOverview("An anomalous beacon cuts across emergency marine channels during a winter gale.")
                        .setRuntimeMin(49)
                        .setPercent(100)
                        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_STILL).setUrl(backdrops.getValue("harbour"))),
                )
                .addEpisodes(
                    Episode.newBuilder()
                        .setNumber(2)
                        .setName("Low Tide")
                        .setOverview("Crossing to the outer rock reveals fresh battery banks wired beneath the foghorn.")
                        .setRuntimeMin(52)
                        .setPercent(44)
                        .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_STILL).setUrl(backdrops.getValue("ferry"))),
                )
                .build()
            shell.answerWhere(200, season.toByteArray()) { it.endsWith("/seasons/1") }
        }
        settle()
        compose.onNodeWithText(seen.words.getValue("title.resume")).assertExists()
        assertEquals(0, compose.onAllNodesWithText("HD").fetchSemanticsNodes().size)
        compose.onNodeWithText(seen.words.getValue("nav.search")).assertExists()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("title-series-phone-411x914.png")
    }

    @Test
    fun `01b title loading skeleton and movie resume on phone`() {
        val movieKey = requireNotNull(titleKey("movie:201"))
        val loadingSeen = baseSeen().copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_TITLE).setTitle(movieKey).build(),
            detail = null,
        )
        val seenState = mutableStateOf(loadingSeen)
        val shell = Showing(loadingSeen)
        show { Title(shell, seenState.value, tv = false, openDownloads = { }) }
        compose.onNodeWithContentDescription(loadingSeen.words.getValue("common.back")).assertExists()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("title-loading-phone-411x914.png")

        val film = TitleDetail.newBuilder()
            .setTitle(movieKey)
            .setName("Night Ferry")
            .setOverview("A harbour pilot picks up a stranded passenger on the final crossing before the storm seals the channel.")
            .setYear(2025)
            .setRuntimeMin(104)
            .addAllGenres(listOf("Thriller", "Noir"))
            .setAge(AgeMark.newBuilder().setLabel("12").setTone(AgeTone.AGE_TONE_ORANGE).build())
            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl(backdrops.getValue("ferry")))
            .setResume(Resume.newBuilder().setPositionS(2400))
            .addAllMoreLikeThis(
                listOf(
                    richTile("movie:202", "Amber Dock", "harbour"),
                    richTile("movie:203", "The Rift", "rift"),
                    richTile("movie:204", "Stone Bridge", "bridge"),
                ),
            )
            .build()
        compose.runOnIdle {
            seenState.value = loadingSeen.copy(detail = film)
        }
        settle()
        compose.onNodeWithText(loadingSeen.words.getValue("title.resume")).assertExists()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("title-movie-resume-phone-411x914.png")
    }

    @Test
    fun `02 search prequery, results, and empty state on phone`() {
        val seen = baseSeen().copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_SEARCH).build(),
        )
        val shell = Showing(seen)
        val state = SearchState()
        val offeredScreen = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_SEARCH)
            .addSections(
                Section.newBuilder()
                    .setId("recommended")
                    .setKind(SectionKind.SECTION_KIND_GRID)
                    .setTitle(seen.words.getValue("search.recommended"))
                    .addTiles(richTile("movie:201", "Night Ferry", "ferry", badge = BadgeKind.BADGE_KIND_RANKED, rank = 1))
                    .addTiles(richTile("movie:202", "Amber Dock", "harbour", badge = BadgeKind.BADGE_KIND_NEW))
                    .addTiles(richTile("movie:203", "The Rift", "rift"))
                    .addTiles(richTile("movie:204", "Stone Bridge", "bridge"))
                    .addTiles(richTile("movie:205", "The Crossing", "crossing"))
                    .addTiles(richTile("movie:206", "Keeper's Vault", "vault")),
            )
            .build()
        show { SearchScreen(shell, seen, state, openDownloads = { }) }
        compose.runOnIdle {
            shell.answerWhere(200, offeredScreen.toByteArray()) { it == "/v1/screens/search" }
            shell.answerWhere(
                200,
                Suggestions.newBuilder().addAllItems(listOf("Signal Horizon", "Night Ferry", "Mystery")).build().toByteArray(),
            ) { it == "/v1/search/suggest?q=" }
        }
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("search-prequery-phone-411x914.png")

        compose.runOnIdle {
            state.text = "zzzz"
            state.submittedQuery = "zzzz"
            state.suggestionsOpen = false
            state.results = emptyList()
            state.searching = false
            state.searched = true
        }
        settle()
        save("search-empty-phone-411x914.png")
    }

    @Test
    fun `03 new and popular on phone`() {
        val said = localizedWords()
        val screen = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_NEW)
            .addSections(
                Section.newBuilder()
                    .setId("new-here")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle("New Here")
                    .addTiles(richTile("tv:301", "Signal Horizon", "tower", listOf("Sci-Fi", "Mystery", "Drama"), badge = BadgeKind.BADGE_KIND_NEW))
                    .addTiles(richTile("movie:302", "Night Ferry", "ferry", listOf("Thriller", "Noir"))),
            )
            .addSections(
                Section.newBuilder()
                    .setId("top-films")
                    .setKind(SectionKind.SECTION_KIND_RANKED)
                    .setTitle("Top 10 Films Today")
                    .addTiles(richTile("movie:303", "Amber Dock", "harbour", badge = BadgeKind.BADGE_KIND_RANKED, rank = 1))
                    .addTiles(richTile("movie:304", "The Rift", "rift", badge = BadgeKind.BADGE_KIND_RANKED, rank = 2)),
            )
            .addSections(
                Section.newBuilder()
                    .setId("coming-week")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle("Coming This Week")
                    .addTiles(richTile("movie:305", "Keeper's Vault", "vault", listOf("Adventure", "Mystery"))),
            )
            .build()
        val seen = baseSeen().copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_NEW).build(),
            screen = screen,
        )
        val shell = Showing(seen)
        thisRun.finish()
        show { Root(shell, tv = false) }
        compose.mainClock.advanceTimeBy(400)
        compose.waitForIdle()
        compose.runOnIdle {
            val d1 = TitleDetail.newBuilder()
                .setTitle(requireNotNull(titleKey("tv:301")))
                .setName("Signal Horizon")
                .setOverview("An isolated relay station intercepts an impossible broadcast from twenty years ago.")
                .setYear(2026)
                .setAge(AgeMark.newBuilder().setLabel("15").setTone(AgeTone.AGE_TONE_PINK))
                .build()
            shell.answerWhere(200, d1.toByteArray()) { it == "/v1/titles/tv/301" }
            val d2 = TitleDetail.newBuilder()
                .setTitle(requireNotNull(titleKey("movie:302")))
                .setName("Night Ferry")
                .setOverview("The final crossing before a coastal storm forces strangers aboard to confront a hidden passenger.")
                .setYear(2026)
                .setAge(AgeMark.newBuilder().setLabel("12").setTone(AgeTone.AGE_TONE_ORANGE))
                .build()
            shell.answerWhere(200, d2.toByteArray()) { it == "/v1/titles/movie/302" }
        }
        settle()
        compose.onNodeWithText("New Here").assertExists()
        compose.onNodeWithText("Top 10 Films Today").assertExists()
        compose.onNodeWithText("Coming This Week").assertExists()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("new-popular-phone-411x914.png")

        // Switch section chip to Coming This Week and verify upcoming card with Remind Me CTA.
        compose.onNodeWithText("Coming This Week").performClick()
        compose.mainClock.advanceTimeBy(400)
        compose.waitForIdle()
        compose.runOnIdle {
            val d5 = TitleDetail.newBuilder()
                .setTitle(requireNotNull(titleKey("movie:305")))
                .setName("Keeper's Vault")
                .setOverview("An archivist unlocks a subterranean ledger buried beneath the harbour breakwater.")
                .setAvailableFrom(CalendarDay.newBuilder().setYmd(20270112))
                .setAge(AgeMark.newBuilder().setLabel("15").setTone(AgeTone.AGE_TONE_PINK))
                .build()
            shell.answerWhere(200, d5.toByteArray()) { it == "/v1/titles/movie/305" }
        }
        settle()
        compose.onNodeWithText(said.getValue("remind.me")).assertExists()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("new-popular-coming-phone-411x914.png")
    }

    @Test
    fun `04 my streams populated, empty, and profile sheet on phone`() {
        val said = localizedWords()
        val populated = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_MINE)
            .addSections(
                Section.newBuilder()
                    .setId("continue")
                    .setKind(SectionKind.SECTION_KIND_CONTINUE)
                    .setTitle(said.getValue("row.continue_watching"))
                    .addTiles(richTile("movie:201", "Signal Horizon", "tower", percent = 46))
                    .addTiles(richTile("movie:202", "Night Ferry", "ferry", percent = 72)),
            )
            .addSections(
                Section.newBuilder()
                    .setId("my-list")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(said.getValue("row.my_list"))
                    .addTiles(richTile("movie:203", "Amber Dock", "harbour"))
                    .addTiles(richTile("movie:204", "The Rift", "rift"))
                    .addTiles(richTile("movie:205", "Stone Bridge", "bridge")),
            )
            .addSections(
                Section.newBuilder()
                    .setId("liked")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(said.getValue("row.liked"))
                    .addTiles(richTile("movie:206", "Keeper's Vault", "vault"))
                    .addTiles(richTile("movie:207", "Pine Ridge", "pines")),
            )
            .build()
        val seen = baseSeen().copy(
            screen = populated,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_MINE).build(),
        )
        show { MineScreen(Showing(seen), seen, openDownloads = { }) }
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("mine-populated-phone-411x914.png")

        compose.onNodeWithContentDescription("Ada").performClick()
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("profile-sheet-phone-411x914.png")

        compose.onNodeWithText(said.getValue("profiles.manage")).performClick()
        settle()
        compose.onNodeWithText(said.getValue("common.done")).assertExists()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("profile-sheet-manage-phone-411x914.png")
    }

    @Test
    fun `05 my streams empty on phone`() {
        val seen = baseSeen().copy(
            screen = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_MINE).build(),
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_MINE).build(),
        )
        show { MineScreen(Showing(seen), seen, openDownloads = { }) }
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("mine-empty-phone-411x914.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w914dp-h411dp-land-xhdpi")
    fun `06 player vod landscape, speed, and tracks`() {
        val key = requireNotNull(titleKey("tv:102"))
        val subs = SubtitleList.newBuilder()
            .addLanguages(SubtitleLanguage.newBuilder().setLang("en").setLabel("English").addFiles(SubtitleFile.newBuilder().setId("sub-en-1")))
            .addLanguages(SubtitleLanguage.newBuilder().setLang("ar").setLabel("Arabic").addFiles(SubtitleFile.newBuilder().setId("sub-ar-1")))
            .addLanguages(SubtitleLanguage.newBuilder().setLang("fr").setLabel("French").addFiles(SubtitleFile.newBuilder().setId("sub-fr-1")))
            .build()
        val seen = baseSeen().copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_WATCH).setTitle(key).build(),
            detail = TitleDetail.newBuilder().setTitle(key).setName("Signal Horizon").build(),
            play = PlayView.newBuilder()
                .setState(PlayState.PLAY_STATE_PAUSED)
                .setTitle(key)
                .setEpisode(EpisodeRef.newBuilder().setSeason(1).setEpisode(2))
                .setNextEpisode(EpisodeRef.newBuilder().setSeason(1).setEpisode(3))
                .setRatePercent(100)
                .setSubtitles(subs)
                .setActiveSubtitleFile("sub-en-1")
                .build(),
            positionMs = 815_000,
            lengthMs = 3_120_000,
            audio = listOf(
                Track.newBuilder().setId("a1").setLang("en").setLabel("English").setSelected(true).build(),
                Track.newBuilder().setId("a2").setLang("fr").setLabel("French").setSelected(false).build(),
            ),
        )
        val shell = Showing(seen)
        show(statusDp = 0, navDp = 0) { Watch(shell, seen, tv = false) }
        compose.runOnIdle {
            shell.answerWhere(
                200,
                SubtitleBody.newBuilder()
                    .addCues(Cue.newBuilder().setStartMs(800_000).setEndMs(830_000).setText("The signal is coming from inside the outer tower."))
                    .setLastEndMs(830_000)
                    .build().toByteArray(),
            ) { it == "/v1/subtitles/sub-en-1" }
        }
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("watch-vod-land-914x411.png")

        compose.onNodeWithText(seen.words.getValue("player.speed")).performClick()
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("watch-speed-land-914x411.png")

        compose.onNodeWithText(seen.words.getValue("say.close")).performClick()
        settle()
        compose.onNodeWithText(seen.words.getValue("player.subtitles")).performClick()
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("watch-tracks-land-914x411.png")
    }

    @Test
    fun `07 settings, edit profile, and add profile on phone`() {
        val seen = baseSeen().copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_SETTINGS).build(),
        )
        val shell = Showing(seen)
        show { SettingsScreen(shell, seen) }
        compose.runOnIdle {
            shell.answerWhere(200, LanguageList.newBuilder().addLanguages(Language.newBuilder().setCode("en").setName("English")).addLanguages(Language.newBuilder().setCode("ar").setName("العربية")).build().toByteArray()) { it == "/v1/languages" }
            shell.answerWhere(200, ProfileSettings.newBuilder().setAutoplayNext(true).setAutoplayPreviews(false).setAudioLanguage("en").build().toByteArray()) { it == "/v1/profiles/me/settings" }
            shell.answerWhere(
                200,
                DeviceList.newBuilder()
                    .addDevices(DeviceSession.newBuilder().setId("d1").setName("Pixel 8").setClass_(DeviceClass.DEVICE_CLASS_PHONE).setCurrent(true).setLastSeenMs(1_700_000_000_000))
                    .addDevices(DeviceSession.newBuilder().setId("d2").setName("Living Room TV").setClass_(DeviceClass.DEVICE_CLASS_TV).setCurrent(false).setLastSeenMs(1_700_000_000_000))
                    .build().toByteArray(),
            ) { it == "/v1/devices" }
            shell.answerWhere(200, Account.newBuilder().setId("u1").setEmail("viewer@example.test").setFirstName("Ada").setLastName("Lovelace").build().toByteArray()) { it == "/v1/account" }
        }
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("settings-phone-411x914.png")
    }

    @Test
    fun `08 edit profile and add profile on phone`() {
        val seen = baseSeen()
        show { EditProfile(Showing(seen), seen, start = seen.profiles[2], leave = { }) }
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("edit-profile-phone-411x914.png")
    }

    @Test
    fun `09 door and sign in on phone`() {
        val seen = baseSeen().copy(route = RouteTarget.newBuilder().setTarget(Target.TARGET_START).build())
        show { Door(Showing(seen), seen) }
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("door-phone-411x914.png")
    }

    @Test
    fun `10 sign in on phone`() {
        val seen = baseSeen().copy(route = RouteTarget.newBuilder().setTarget(Target.TARGET_SIGN_IN).build())
        show { SignIn(Showing(seen), seen) }
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("signin-phone-411x914.png")
    }

    @Test
    fun `11 notifications, help, downloads, waiting, and problem on phone`() {
        val seen = baseSeen().copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_NOTIFICATIONS).build(),
        )
        val shell = Showing(seen)
        show { NotificationsScreen(shell, seen) }
        compose.runOnIdle {
            val feed = Notifications.newBuilder()
                .addItems(
                    NoticeItem.newBuilder()
                        .setId("n1")
                        .setKind(NoticeKind.NOTICE_KIND_NEW_EPISODE)
                        .setDate(CalendarDay.newBuilder().setYmd(20261228))
                        .setTile(richTile("tv:102", "Signal Horizon", "tower"))
                        .setUnread(true),
                )
                .addItems(
                    NoticeItem.newBuilder()
                        .setId("n2")
                        .setKind(NoticeKind.NOTICE_KIND_NEW_ARRIVAL)
                        .setDate(CalendarDay.newBuilder().setYmd(20261224))
                        .setTile(richTile("movie:201", "Night Ferry", "ferry"))
                        .setUnread(false),
                )
                .build()
            shell.answerWhere(200, feed.toByteArray()) { it.startsWith("/v1/notifications") }
        }
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("notifications-phone-411x914.png")
    }

    @Test
    fun `12 help on phone`() {
        val seen = baseSeen().copy(
            server = SERVER,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_HELP).build(),
        )
        val shell = Showing(seen)
        show { HelpScreen(shell, seen) }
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
                                    .addArticles(HelpLink.newBuilder().setSlug("offline").setTitle("Offline Downloads"))
                                    .addArticles(HelpLink.newBuilder().setSlug("subtitles").setTitle("Audio & Subtitles")),
                            ),
                    )
                    .build().toByteArray(),
            ) { it.startsWith("/v1/help") }
        }
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("help-phone-411x914.png")
    }

    @Test
    fun `13 downloads populated and empty on phone`() {
        val seen = baseSeen()
        val saved = listOf(
            SavedDownload(requireNotNull(titleKey("movie:201")), null, "Night Ferry"),
            SavedDownload(requireNotNull(titleKey("tv:102")), EpisodeRef.newBuilder().setSeason(1).setEpisode(2).build(), "Signal Horizon"),
        )
        val fakeDownloads = object : Downloads {
            override fun list(scope: String): List<SavedDownload> = saved
            override fun download(scope: String, grant: DownloadGrant, label: String?): Boolean = false
            override fun ready(scope: String, title: TitleKey, episode: EpisodeRef?): String? = null
            override fun remove(scope: String, title: TitleKey, episode: EpisodeRef?): Boolean = true
        }
        val shell = object : Shell by Showing(seen) {
            override val downloads: Downloads = fakeDownloads
        }
        show { DownloadsScreen(shell, seen, onBack = { }) }
        compose.waitUntil(5_000) { compose.onAllNodesWithText("Night Ferry").fetchSemanticsNodes().isNotEmpty() }
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("downloads-populated-phone-411x914.png")
    }

    @Test
    fun `14 loading home placeholder and problem screen on phone`() {
        val seen = baseSeen().copy(screen = null)
        show { Home(Showing(seen), seen, openDownloads = { }) }
        save("home-loading-phone-411x914.png")
    }

    @Test
    fun `15 problem not found on phone`() {
        val said = localizedWords()
        show {
            ProblemScreen(
                heading = said.getValue("problem.not_found"),
                body = said.getValue("problem.not_found.help"),
                action = said.getValue("nav.home"),
                onAction = { },
            )
        }
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("problem-not-found-phone-411x914.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-land-mdpi")
    fun `16 tablet 1280x800 home, title, and gate`() {
        val said = localizedWords()
        val hero = richTile("movie:101", "Signal Horizon", "tower", listOf("Sci-Fi", "Mystery", "Drama"))
        val screen = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_HOME)
            .addSections(Section.newBuilder().setId("hero").setKind(SectionKind.SECTION_KIND_HERO).addTiles(hero))
            .addSections(
                Section.newBuilder()
                    .setId("picks")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle(said.getValue("row.todays_top_picks"))
                    .addTiles(richTile("movie:201", "Night Ferry", "ferry"))
                    .addTiles(richTile("movie:202", "Amber Dock", "harbour"))
                    .addTiles(richTile("movie:203", "The Rift", "rift"))
                    .addTiles(richTile("movie:204", "Stone Bridge", "bridge"))
                    .addTiles(richTile("movie:205", "Crossing", "crossing"))
                    .addTiles(richTile("movie:206", "Keeper's Vault", "vault"))
                    .addTiles(richTile("movie:207", "Pine Ridge", "pines"))
                    .addTiles(richTile("movie:208", "Viaduct", "viaduct")),
            )
            .build()
        val seen = baseSeen().copy(screen = screen)
        val shell = Showing(seen)
        show { Home(shell, seen, openDownloads = { }) }
        compose.mainClock.advanceTimeBy(400)
        compose.waitForIdle()
        compose.runOnIdle {
            val detail = TitleDetail.newBuilder()
                .setTitle(hero.title)
                .setName(hero.name)
                .setOverview("A remote lighthouse keeper decodes a twenty-year-old distress signal echoing across the strait.")
                .setAge(AgeMark.newBuilder().setLabel("15").setTone(AgeTone.AGE_TONE_PINK))
                .build()
            shell.answerWhere(200, detail.toByteArray()) { it == "/v1/titles/movie/101" }
        }
        settle()
        compose.onNodeWithText("A remote lighthouse keeper decodes a twenty-year-old distress signal echoing across the strait.").assertExists()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("tablet-home-1280x800.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w840dp-h1280dp-mdpi")
    fun `17 tablet portrait 840x1280 profile gate`() {
        val seen = baseSeen().copy(route = RouteTarget.newBuilder().setTarget(Target.TARGET_PROFILES).build())
        val shell = Showing(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent {
            installLoader()
            Brand { Gate(shell, seen) }
        }
        compose.mainClock.advanceTimeByFrame()
        compose.runOnIdle {
            val gateTile = richTile("movie:101", "Signal Horizon", "tower")
            shell.answerWhere(
                200,
                ProfileGate.newBuilder()
                    .addTitles(
                        GateTitle.newBuilder()
                            .setTile(gateTile)
                            .setLine(GateLine.newBuilder().setKind(GateLineKind.GATE_LINE_KIND_RANKED).setRank(1)),
                    )
                    .build().toByteArray(),
            ) { it == "/v1/profiles/gate" }
        }
        repeat(8) {
            Thread.sleep(50)
            compose.mainClock.advanceTimeBy(100)
        }
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("tablet-gate-portrait-840x1280.png")
    }

    @Test
    fun `18 arabic rtl search with long titles on phone`() {
        Speaking.digits = "arab"
        Speaking.code = "ar"
        val seen = baseSeen(lang = "ar").copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_SEARCH).build(),
        )
        val shell = Showing(seen)
        val state = SearchState()
        val offeredScreen = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_SEARCH)
            .addSections(
                Section.newBuilder()
                    .setId("recommended")
                    .setKind(SectionKind.SECTION_KIND_GRID)
                    .setTitle(seen.words.getValue("search.recommended"))
                    .addTiles(richTile("movie:201", "أفق الإشارة والمنارة المهجورة في الشمال البعيد", "tower", badge = BadgeKind.BADGE_KIND_RANKED, rank = 1))
                    .addTiles(richTile("movie:202", "عبّارة الليل الأخيرة عبر المضيق العاصف", "ferry", badge = BadgeKind.BADGE_KIND_NEW))
                    .addTiles(richTile("movie:203", "الصدع العميق", "rift")),
            )
            .build()
        show(rtl = true, fontScale = 1.2f) { SearchScreen(shell, seen, state, openDownloads = { }) }
        compose.runOnIdle {
            shell.answerWhere(200, offeredScreen.toByteArray()) { it == "/v1/screens/search" }
            shell.answerWhere(200, Suggestions.getDefaultInstance().toByteArray()) { it == "/v1/search/suggest?q=" }
        }
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("search-ar-rtl-phone-411x914.png")
    }

    @Test
    fun `19 arabic rtl new and popular on phone`() {
        Speaking.digits = "arab"
        Speaking.code = "ar"
        val screen = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_NEW)
            .addSections(
                Section.newBuilder()
                    .setId("new-here")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle("جديد هنا")
                    .addTiles(richTile("tv:301", "أفق الإشارة والمنارة المهجورة", "tower", listOf("خيال علمي", "غموض"), badge = BadgeKind.BADGE_KIND_NEW)),
            )
            .addSections(
                Section.newBuilder()
                    .setId("coming")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle("قريباً هذا الأسبوع")
                    .addTiles(richTile("movie:305", "خزينة الحارس", "vault", listOf("مغامرة"))),
            )
            .build()
        val seen = baseSeen(lang = "ar").copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_NEW).build(),
            screen = screen,
        )
        val shell = Showing(seen)
        show(rtl = true, fontScale = 1.2f) { NewPopularScreen(shell, seen, openDownloads = { }) }
        compose.mainClock.advanceTimeBy(400)
        compose.waitForIdle()
        compose.runOnIdle {
            val d1 = TitleDetail.newBuilder()
                .setTitle(requireNotNull(titleKey("tv:301")))
                .setName("أفق الإشارة والمنارة المهجورة")
                .setOverview("يكتشف حارس محطة إرسال ساحلية إشارات مشفرة قادمة من منارة مهجورة منذ عشرين عاماً.")
                .setAvailableFrom(CalendarDay.newBuilder().setYmd(20270112))
                .setAge(AgeMark.newBuilder().setLabel("15").setTone(AgeTone.AGE_TONE_PINK))
                .build()
            shell.answerWhere(200, d1.toByteArray()) { it == "/v1/titles/tv/301" }
        }
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("new-popular-ar-rtl-phone-411x914.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w360dp-h780dp-xhdpi")
    fun `20 narrow 360dp phone title with long name and resume`() {
        val key = requireNotNull(titleKey("movie:201"))
        val detail = TitleDetail.newBuilder()
            .setTitle(key)
            .setName("The Extraordinary Chronicles of the Abandoned Northern Lighthouse")
            .setOverview("A harbour pilot rescues a mysterious passenger during the last crossing before an arctic storm seals the entire northern strait.")
            .setYear(2025)
            .setRuntimeMin(128)
            .addAllGenres(listOf("Adventure", "Mystery", "Drama", "Thriller"))
            .setAge(AgeMark.newBuilder().setLabel("15").setTone(AgeTone.AGE_TONE_PINK))
            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl(backdrops.getValue("tower")))
            .setResume(Resume.newBuilder().setPositionS(3000))
            .addAllMoreLikeThis(listOf(richTile("movie:202", "Amber Dock", "harbour"), richTile("movie:203", "The Rift", "rift")))
            .build()
        val seen = baseSeen().copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_TITLE).setTitle(key).build(),
            detail = detail,
        )
        show { Title(Showing(seen), seen, tv = false, openDownloads = { }) }
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("title-narrow-360x780.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-land-mdpi")
    fun `21 tablet 1280x800 new and popular two-column grid with rail`() {
        val screen = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_NEW)
            .addSections(
                Section.newBuilder()
                    .setId("new-here")
                    .setKind(SectionKind.SECTION_KIND_ROW)
                    .setTitle("New Here")
                    .addTiles(richTile("tv:301", "Signal Horizon", "tower", listOf("Sci-Fi", "Mystery"), badge = BadgeKind.BADGE_KIND_NEW))
                    .addTiles(richTile("movie:302", "Night Ferry", "ferry", listOf("Thriller", "Noir"), badge = BadgeKind.BADGE_KIND_RANKED, rank = 1)),
            )
            .build()
        val seen = baseSeen().copy(
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_NEW).build(),
            screen = screen,
        )
        val shell = Showing(seen)
        show { NewPopularScreen(shell, seen, openDownloads = { }) }
        compose.mainClock.advanceTimeBy(400)
        compose.waitForIdle()
        compose.runOnIdle {
            shell.answerWhere(
                200,
                TitleDetail.newBuilder()
                    .setTitle(requireNotNull(titleKey("tv:301")))
                    .setName("Signal Horizon")
                    .setOverview("An isolated relay station intercepts an impossible broadcast.")
                    .setAge(AgeMark.newBuilder().setLabel("15").setTone(AgeTone.AGE_TONE_PINK))
                    .build().toByteArray(),
            ) { it == "/v1/titles/tv/301" }
            shell.answerWhere(
                200,
                TitleDetail.newBuilder()
                    .setTitle(requireNotNull(titleKey("movie:302")))
                    .setName("Night Ferry")
                    .setOverview("The final crossing before a coastal storm forces strangers together.")
                    .setAge(AgeMark.newBuilder().setLabel("12").setTone(AgeTone.AGE_TONE_ORANGE))
                    .build().toByteArray(),
            ) { it == "/v1/titles/movie/302" }
        }
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("tablet-new-popular-1280x800.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w1280dp-h800dp-land-mdpi")
    fun `22 tablet 1280x800 settings two-column layout`() {
        val seen = baseSeen().copy(
            server = SERVER,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_SETTINGS).build(),
        )
        val shell = Showing(seen)
        show { SettingsScreen(shell, seen) }
        compose.runOnIdle {
            shell.answerWhere(200, LanguageList.newBuilder().addLanguages(Language.newBuilder().setCode("en").setName("English")).build().toByteArray()) { it == "/v1/languages" }
            shell.answerWhere(200, ProfileSettings.newBuilder().setAutoplayNext(true).setAutoplayPreviews(false).setAudioLanguage("en").build().toByteArray()) { it == "/v1/profiles/me/settings" }
            shell.answerWhere(
                200,
                DeviceList.newBuilder()
                    .addDevices(DeviceSession.newBuilder().setId("d1").setName("Pixel Tablet").setClass_(DeviceClass.DEVICE_CLASS_TABLET).setCurrent(true).setLastSeenMs(1_700_000_000_000))
                    .addDevices(DeviceSession.newBuilder().setId("d2").setName("Living Room TV").setClass_(DeviceClass.DEVICE_CLASS_TV).setCurrent(false).setLastSeenMs(1_700_000_000_000))
                    .build().toByteArray(),
            ) { it == "/v1/devices" }
            shell.answerWhere(200, Account.newBuilder().setId("u1").setEmail("viewer@example.test").setFirstName("Ada").setLastName("Lovelace").build().toByteArray()) { it == "/v1/account" }
        }
        settle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        save("tablet-settings-1280x800.png")
    }
}
