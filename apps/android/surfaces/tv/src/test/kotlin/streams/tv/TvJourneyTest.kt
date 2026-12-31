package streams.tv

import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.KeyEvent
import android.view.View
import androidx.activity.ComponentActivity
import java.io.FileOutputStream
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onRoot
import contract.Address
import contract.v1.Cue
import contract.v1.Episode
import contract.v1.EpisodeRef
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Profile
import contract.v1.RouteTarget
import contract.v1.ScreenName
import contract.v1.Season
import contract.v1.SeasonSummary
import contract.v1.SubtitleBody
import contract.v1.SubtitleFile
import contract.v1.SubtitleLanguage
import contract.v1.SubtitleList
import contract.v1.Target
import contract.v1.TitleDetail
import contract.v1.Track
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.ActionNextSubtitleFile
import streams.ports.ActionPause
import streams.ports.ActionPlay
import streams.ports.ActionSelectText
import streams.ports.ActionSetRate
import streams.ports.ActionStop
import streams.ports.Seen
import streams.ports.titleKey
import streams.shared.Speaking
import streams.tv.views.RemoteHost

/**
 * End-to-end TV remote / D-pad / gamepad user journeys across Browse, ProfileMenu, Settings,
 * TitlePage -> Episodes -> Watch -> Back focus restoration, and Watch controls.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class TvJourneyTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.digits = "latn"
        Speaking.code = "en"
    }

    private val book: Map<String, String> by lazy {
        readWords(File(repoRoot(), "strings/en.json"))
    }

    private fun press(code: Int) {
        compose.activity.window.decorView.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        compose.waitForIdle()
    }

    private fun up() = press(KeyEvent.KEYCODE_DPAD_UP)
    private fun down() = press(KeyEvent.KEYCODE_DPAD_DOWN)
    private fun left() = press(KeyEvent.KEYCODE_DPAD_LEFT)
    private fun right() = press(KeyEvent.KEYCODE_DPAD_RIGHT)
    private fun ok() = press(KeyEvent.KEYCODE_DPAD_CENTER)
    private fun back() = press(KeyEvent.KEYCODE_BACK)

    private fun heard(): List<HeardScreen> = HeardScreen.under(compose.onRoot().fetchSemanticsNode())

    @Test
    fun `remote host restores focusableInTouchMode when returning from an overlay`() {
        val host = RemoteHost(compose.activity)
        assertTrue(host.isFocusable)
        assertTrue(host.isFocusableInTouchMode)
        host.setLive(false)
        assertFalse(host.isFocusable)
        host.setLive(true)
        assertTrue(host.isFocusable)
        assertTrue("setLive(true) must restore focusableInTouchMode", host.isFocusableInTouchMode)
    }

    @Test
    fun `profile menu reaches settings directly and announces focused item`() {
        val adult = Profile.newBuilder().setId("p1").setName("Ibrahim").setKids(false).setHasPin(false).setMain(true).build()
        val seen = Seen(
            words = book,
            server = "http://box",
            active = adult.id,
            profiles = listOf(adult),
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_HOME).setScreen(ScreenName.SCREEN_NAME_HOME).build(),
        )
        val shell = Watching(seen)
        var closed = false
        compose.setContent { ProfileMenu(shell, seen, adult) { closed = true } }
        compose.waitForIdle()

        // First item is Switch Profiles; Down reaches Settings directly.
        down()
        val focusedWord = heard().firstOrNull { it.focusable }?.label.orEmpty()
        assertEquals(book["menu.settings"], focusedWord)

        // Controller Button A also activates Settings.
        press(KeyEvent.KEYCODE_BUTTON_A)
        assertTrue("choosing Settings closes the menu overlay", closed)
        assertEquals(listOf(Address.SETTINGS), shell.went)
    }

    @Test
    fun `settings announces focused row, remembers focus across remount, and steps back cleanly`() {
        val pages = HashMap<String, Any>()
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            active = "p1",
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_SETTINGS).build(),
        )
        val shell = Watching(seen)
        val mounted = mutableStateOf(true)
        compose.setContent {
            CompositionLocalProvider(LocalPages provides pages) {
                if (mounted.value) Settings(shell, seen)
            }
        }
        compose.waitForIdle()

        // Down twice to Subtitles section, Right into right-hand rows, Down to Text color.
        down()
        down()
        right()
        down()
        val liveLabel = heard().firstOrNull { it.focusable }?.label.orEmpty()
        assertTrue("Settings live region should announce Text color, got: $liveLabel",
            liveLabel.contains(book.getValue("settings.subtitle_color")))

        // Unmount and remount with the same LocalPages map (round-trip navigation).
        compose.runOnIdle { mounted.value = false }
        compose.waitForIdle()
        compose.runOnIdle { mounted.value = true }
        compose.waitForIdle()

        val restoredLabel = heard().firstOrNull { it.focusable }?.label.orEmpty()
        assertTrue("Settings should restore section and row after remount, got: $restoredLabel",
            restoredLabel.contains(book.getValue("settings.subtitle_color")))

        // First Back returns from rows to section rail; second Back leaves Settings.
        press(KeyEvent.KEYCODE_BUTTON_B)
        assertEquals(emptyList<String>(), shell.went)
        back()
        assertEquals(listOf("back"), shell.went)
    }

    @Test
    fun `title episodes focus restores after watching and back returns to title menu`() {
        val key = requireNotNull(titleKey("tv:9"))
        val detail = TitleDetail.newBuilder()
            .setName("Signal")
            .setTitle(key)
            .addSeasons(SeasonSummary.newBuilder().setEpisodeCount(4).setNumber(1))
            .addSeasons(SeasonSummary.newBuilder().setEpisodeCount(4).setNumber(2))
            .build()
        val pages = HashMap<String, Any>()
        val titleSeen = Seen(
            words = book,
            server = "http://box",
            active = "p1",
            detail = detail,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_TITLE).setTitle(key).build(),
        )
        val shell = Watching(titleSeen)
        val onTitle = mutableStateOf(true)
        compose.setContent {
            CompositionLocalProvider(LocalPages provides pages) {
                if (onTitle.value) TitlePage(shell, titleSeen)
            }
        }
        compose.waitForIdle()

        // Open Episodes & More (second menu row under Play).
        down()
        ok()
        val s1Body = Season.newBuilder()
            .setNumber(1)
            .addAllEpisodes((1..4).map { Episode.newBuilder().setName("S1E$it").setNumber(it).build() })
            .build().toByteArray()
        compose.runOnIdle { shell.answer(200, s1Body) }
        compose.waitForIdle()

        // Switch to Season 2 and move to Episode 3, then launch Watch.
        left()
        down()
        ok()
        val s2Body = Season.newBuilder()
            .setNumber(2)
            .addAllEpisodes((1..4).map { Episode.newBuilder().setName("S2E$it").setNumber(it).build() })
            .build().toByteArray()
        compose.runOnIdle { shell.answer(200, s2Body) }
        compose.waitForIdle()

        down()
        down()
        ok()
        assertEquals(listOf("/watch/tv/9/2/3"), shell.went)

        // Unmount TitlePage (as Television does when Target.WATCH mounts) and return.
        compose.runOnIdle { onTitle.value = false }
        compose.waitForIdle()
        compose.runOnIdle { onTitle.value = true }
        compose.waitForIdle()
        compose.runOnIdle { shell.answer(200, s2Body) }
        compose.waitForIdle()

        val selected = heard().filter { it.selected == true }.map { it.label }
        assertTrue("returning from Watch should restore focus on S2E3, got: $selected",
            selected.any { it.contains("S2E3") })

        // Back closes Episodes subpage back to Title summary with Episodes & More still focused.
        back()
        val summarySelected = heard().filter { it.selected == true }.map { it.label }
        assertTrue("Back from Episodes returns to Title summary on Episodes & More, got: $summarySelected",
            summarySelected.any { it.contains(book.getValue("title.episodes_more")) })
    }

    @Test
    fun `watch Back from top dismisses controls first and second Back exits`() {
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PLAYING).setTitle(requireNotNull(titleKey("movie:12"))).build(),
            positionMs = 41_000,
            lengthMs = 634_000,
        )
        val shell = Watching(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent { Watch(shell, seen) }
        compose.waitForIdle()

        // Up moves from BAR to TOP (Control.BACK); Back dismisses controls while playing.
        up()
        back()
        assertEquals("Back from TOP while playing should dismiss controls without leaving", emptyList<String>(), shell.went)

        // Second Back leaves the player cleanly.
        back()
        assertEquals(listOf(ActionStop), shell.acted)
        assertEquals(listOf("back"), shell.went)
    }

    @Test
    fun `watch top back icon stops and exits on OK`() {
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PLAYING).setTitle(requireNotNull(titleKey("movie:12"))).build(),
            positionMs = 41_000,
            lengthMs = 634_000,
        )
        val shell = Watching(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent { Watch(shell, seen) }
        compose.waitForIdle()

        up()
        ok()
        assertEquals(listOf(ActionStop), shell.acted)
        assertEquals(listOf("back"), shell.went)
    }

    @Test
    fun `watch handles hardware media keys and empty audio track panel without trapping focus`() {
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PLAYING).setTitle(requireNotNull(titleKey("movie:12"))).build(),
            positionMs = 30_000,
            lengthMs = 600_000,
            audio = emptyList(),
            text = listOf(
                Track.newBuilder().setId("t1").setLabel("English").setLang("en").setSelected(false).build(),
                Track.newBuilder().setId("t2").setLabel("French").setLang("fr").setSelected(false).build(),
            ),
        )
        val shell = Watching(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent { Watch(shell, seen) }
        compose.waitForIdle()

        // Media play/pause pauses playback directly.
        press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE)
        assertEquals(listOf(ActionPause), shell.acted)

        // Media fast-forward seeks forward after settle delay.
        press(KeyEvent.KEYCODE_MEDIA_FAST_FORWARD)
        compose.mainClock.advanceTimeBy(400)
        compose.waitForIdle()
        assertTrue("expected forward seek, got ${shell.acted}",
            shell.acted.any { it.hasSeek() && it.seek.toMs == 40_000L })

        // TrackPanel with empty audio opens directly on subtitles and never traps on LEFT.
        val panel = TrackPanelState()
        panel.show(seen)
        assertEquals("empty audio must open on subtitles column", 1, panel.column)
        panel.press(streams.tv.Word.LEFT, shell, seen, emptyList()) { }
        assertEquals("LEFT must not trap focus on empty audio column", 1, panel.column)
        var picked: Track? = null
        panel.press(streams.tv.Word.DOWN, shell, seen, emptyList()) { picked = it }
        panel.press(streams.tv.Word.OK, shell, seen, emptyList()) { picked = it }
        assertEquals("t1", picked?.id)
    }

    private fun failedFilm() = Seen(
        words = book,
        language = "en",
        server = "http://box",
        play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_FAILED)
            .setTitle(requireNotNull(titleKey("tv:12"))).setEpisode(EpisodeRef.newBuilder().setSeason(2).setEpisode(3)).build(),
    )

    @Test
    fun `a film that will not play opens on Try Again, which asks for the same episode`() {
        val shell = Watching(failedFilm())
        compose.setContent { Watch(shell, shell.seen.value) }
        compose.waitForIdle()
        val offered = heard().filter { it.role == Role.Button }
        assertEquals(listOf(book["problem.retry"], book["player.back"]), offered.map { it.label })
        assertEquals("the remote starts on Try Again", listOf(true, false), offered.map { it.selected })
        val here = heard().first { it.focusable }.label
        assertTrue("why and where are both said: $here", here.contains(book.getValue("error.no_source")) && here.contains(book.getValue("problem.retry")))
        ok()
        val play = shell.seen.value.play!!
        assertEquals(listOf(ActionPlay(play.title, play.episode)), shell.acted)
        assertEquals(emptyList<String>(), shell.went)
    }

    @Test
    fun `a film that will not play is left from the Back beside Try Again`() {
        val shell = Watching(failedFilm())
        compose.setContent { Watch(shell, shell.seen.value) }
        compose.waitForIdle()
        right()
        assertTrue(heard().first { it.focusable }.label.contains(book.getValue("player.back")))
        ok()
        assertEquals(listOf(ActionStop), shell.acted)
        assertEquals(listOf("back"), shell.went)
    }

    @Test
    fun `a second failure starts on Try Again again`() {
        val shell = Watching(failedFilm())
        compose.setContent { val now by shell.seen.collectAsState(); Watch(shell, now) }
        compose.waitForIdle()
        right()
        val failed = shell.seen.value
        shell.show(failed.copy(play = failed.play!!.toBuilder().setState(PlayState.PLAY_STATE_PLAYING).build()))
        compose.waitForIdle()
        shell.show(failed)
        compose.waitForIdle()
        assertTrue(heard().first { it.focusable }.label.contains(book.getValue("problem.retry")))
    }

    @Test
    fun `tv watch speed panel emits ActionSetRate and sidecar subtitles fetch cue and cycle files`() {
        val cues = listOf(
            Cue.newBuilder().setStartMs(1_000).setEndMs(5_000).setText("Opening cue").build(),
            Cue.newBuilder().setStartMs(10_000).setEndMs(20_000).setText("TV sidecar caption").build(),
        )
        assertNull(cueAt(cues, 5_000))
        assertEquals("TV sidecar caption", cueAt(cues, 15_000)?.text)

        val subtitles = SubtitleList.newBuilder()
            .addLanguages(
                SubtitleLanguage.newBuilder()
                    .setLang("en")
                    .setLabel("English")
                    .addFiles(SubtitleFile.newBuilder().setId("tv-en-1"))
                    .addFiles(SubtitleFile.newBuilder().setId("tv-en-2")),
            )
            .addLanguages(
                SubtitleLanguage.newBuilder()
                    .setLang("fr")
                    .setLabel("French")
                    .addFiles(SubtitleFile.newBuilder().setId("tv-fr-1")),
            )
            .build()
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            play = PlayView.newBuilder()
                .setState(PlayState.PLAY_STATE_PAUSED)
                .setTitle(requireNotNull(titleKey("movie:12")))
                .setRatePercent(125)
                .setSubtitles(subtitles)
                .setActiveSubtitleFile("tv-en-1")
                .build(),
            positionMs = 15_000,
            lengthMs = 600_000,
        )
        val shell = Watching(seen)
        compose.setContent { Watch(shell, seen) }
        compose.waitForIdle()

        compose.runOnIdle {
            shell.answerWhere(
                200,
                SubtitleBody.newBuilder().addAllCues(cues).setLastEndMs(20_000).build().toByteArray(),
            ) { it == "/v1/subtitles/tv-en-1" }
        }
        compose.waitForIdle()

        // Active sidecar cue renders on the TV video stage.
        assertTrue(
            "expected TV sidecar caption to render, heard: ${heard()}",
            heard().any { it.label == "TV sidecar caption" },
        )

        // TrackPanel speed column emits ActionSetRate(150), and subtitles column selects sidecar + cycles files.
        val sideTracks = sidecarTracksOf(seen.play)
        val panel = TrackPanelState()
        panel.showSpeed(seen)
        assertEquals(2, panel.column)
        assertEquals("1.25x", panel.saying(seen, sideTracks))
        panel.press(Word.DOWN, shell, seen, sideTracks) { shell.act(ActionSelectText(it?.id)) }
        panel.press(Word.OK, shell, seen, sideTracks) { shell.act(ActionSelectText(it?.id)) }
        assertTrue(shell.acted.contains(ActionSetRate(percent = 150)))

        // Move LEFT from Speed (2) to Subtitles (1), step to French ("tv-fr-1") and then player.next_subtitle.
        panel.press(Word.LEFT, shell, seen, sideTracks) { shell.act(ActionSelectText(it?.id)) }
        assertEquals(1, panel.column)
        panel.press(Word.DOWN, shell, seen, sideTracks) { shell.act(ActionSelectText(it?.id)) }
        panel.press(Word.OK, shell, seen, sideTracks) { shell.act(ActionSelectText(it?.id)) }
        panel.press(Word.DOWN, shell, seen, sideTracks) { shell.act(ActionSelectText(it?.id)) }
        assertEquals(book["player.next_subtitle"], panel.saying(seen, sideTracks))
        panel.press(Word.OK, shell, seen, sideTracks) { shell.act(ActionSelectText(it?.id)) }

        assertTrue(shell.acted.contains(ActionSelectText(track = "tv-fr-1")))
        assertTrue(shell.acted.contains(ActionNextSubtitleFile))
    }

    @Test
    fun `tv track panel localizes raw codes, hides internal audio id, scrolls long list, and suppresses OSD`() {
        val rawLangs = listOf("ar", "cs", "da", "de", "en", "es", "fa", "fr", "hu", "id", "ja", "ko", "ms", "nl", "tr", "vi")
        val subtitles = SubtitleList.newBuilder().apply {
            rawLangs.forEach { code ->
                addLanguages(
                    SubtitleLanguage.newBuilder()
                        .setLang(code)
                        .setLabel(code)
                        .addFiles(SubtitleFile.newBuilder().setId("sub-$code-1"))
                        .apply {
                            if (code == "en") addFiles(SubtitleFile.newBuilder().setId("sub-$code-2"))
                        },
                )
            }
        }.build()
        val key = requireNotNull(titleKey("movie:100"))
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            play = PlayView.newBuilder()
                .setState(PlayState.PLAY_STATE_PLAYING)
                .setTitle(key)
                .setRatePercent(100)
                .setSubtitles(subtitles)
                .setActiveSubtitleFile("sub-en-1")
                .build(),
            detail = TitleDetail.newBuilder().setName("Copsun Lanbel").setTitle(key).build(),
            positionMs = 31_000,
            lengthMs = 634_000,
            audio = listOf(Track.newBuilder().setId("1:0").setSelected(true).build()),
        )

        // TrackStrip never exposes raw "1:0" internal Media3 track identifier.
        val choices = choicesOf(seen)
        assertTrue("TrackStrip must never show raw '1:0', got: ${choices.map { it.word }}",
            choices.none { it.word.contains("1:0") })
        assertEquals(book["player.audio"], choices.first().word)

        // Watch opens TrackPanel via Other... and suppresses underlying OSD controls while open.
        val shell = Watching(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent { streams.shared.Brand { Watch(shell, seen) } }
        compose.waitForIdle()

        // Navigate BAR -> TRACKS (lands on ticked "Audio with Subtitles" index 1) -> Right to "Other…" -> open TrackPanel.
        compose.mainClock.advanceTimeByFrame()
        compose.waitForIdle()
        down()
        compose.mainClock.advanceTimeByFrame()
        right()
        compose.mainClock.advanceTimeByFrame()
        ok()
        compose.mainClock.advanceTimeByFrame()
        compose.waitForIdle()
        val panelLabels = heard().map { it.label }
        assertTrue("TrackPanel must show localized Audio, got: $panelLabels",
            panelLabels.any { it == book["player.audio"] })
        assertTrue("TrackPanel must localize raw 'ar' to Arabic, got: $panelLabels",
            panelLabels.any { it == "Arabic" })
        assertFalse("TrackPanel must not expose raw '1:0' id, got: $panelLabels",
            panelLabels.any { it == "1:0" })
        assertFalse("TrackPanel must not expose raw 'ar' code, got: $panelLabels",
            panelLabels.any { it == "ar" })
        assertFalse("Underlying OSD Play/Pause transport must be hidden while TrackPanel is open, got: $panelLabels",
            panelLabels.any { it == book["say.pause"] })

        // Move right to Subtitles column and scroll all the way down to Vietnamese & Try another subtitle.
        right()
        repeat(rawLangs.size + 2) {
            down()
            compose.mainClock.advanceTimeByFrame()
        }
        compose.waitForIdle()
        val bottomLabels = heard().map { it.label }
        assertTrue("Scrolling long subtitle list must reach Try another subtitle, got: $bottomLabels",
            bottomLabels.any { it == book["player.next_subtitle"] })
        assertTrue("Scrolling long subtitle list must reach Vietnamese, got: $bottomLabels",
            bottomLabels.any { it == "Vietnamese" })

        // Back closes TrackPanel cleanly WITHOUT exiting Watch and restores OSD.
        back()
        compose.mainClock.advanceTimeByFrame()
        compose.waitForIdle()
        assertEquals("Back from TrackPanel must not exit Watch", emptyList<String>(), shell.went)
        assertTrue("Closing TrackPanel must restore Watch OSD transport",
            heard().any { it.label == book["say.pause"] })
    }

    @Test
    @Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
    fun `tv 1080p bounded track panel LTR and RTL and empty artwork fallback render cleanly`() {
        val dir = File(repoRoot(), ".tmp/evidence").apply { mkdirs() }
        val rawLangs = listOf("ar", "cs", "da", "de", "en", "es", "fa", "fr", "hu", "id", "ja", "ko", "ms", "nl", "tr", "vi")
        val subtitles = SubtitleList.newBuilder().apply {
            rawLangs.forEach { code ->
                addLanguages(
                    SubtitleLanguage.newBuilder()
                        .setLang(code)
                        .setLabel(code)
                        .addFiles(SubtitleFile.newBuilder().setId("sub-$code-1")),
                )
            }
        }.build()
        val key = requireNotNull(titleKey("movie:100"))
        val enSeen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            play = PlayView.newBuilder()
                .setState(PlayState.PLAY_STATE_PLAYING)
                .setTitle(key)
                .setRatePercent(150)
                .setSubtitles(subtitles)
                .setActiveSubtitleFile("sub-en-1")
                .build(),
            detail = TitleDetail.newBuilder().setName("Copsun Lanbel").setTitle(key).build(),
            positionMs = 31_000,
            lengthMs = 634_000,
            audio = listOf(Track.newBuilder().setId("1:0").setSelected(true).build()),
        )
        val arBook = readWords(File(repoRoot(), "strings/ar.json"))
        val arSeen = enSeen.copy(words = arBook, language = "ar", rtl = true)
        val mode = mutableStateOf("en-panel")
        val panelState = TrackPanelState().apply {
            show(enSeen)
            column = 1
            line = 14 // Scrolled deep into the 16-language list
        }
        compose.setContent {
            streams.shared.Brand {
                when (mode.value) {
                    "en-panel" -> TrackPanel(panelState, enSeen, sidecarTracksOf(enSeen.play))
                    "ar-panel" -> TrackPanel(panelState, arSeen, sidecarTracksOf(arSeen.play))
                    else -> {
                        val emptyTiles = (1..8).map { i ->
                            contract.v1.Tile.newBuilder()
                                .setTitle(requireNotNull(titleKey("movie:${100 + i}")))
                                .setName("Sample Film $i")
                                .build()
                        }
                        androidx.compose.foundation.layout.Box(
                            androidx.compose.ui.Modifier
                                .fillMaxSize()
                                .background(androidx.compose.ui.graphics.Color.Black),
                        ) {
                            PosterGrid(emptyTiles, focus = 1, left = 566, top = 232)
                        }
                    }
                }
            }
        }
        compose.waitForIdle()
        fun snap(name: String) {
            compose.runOnIdle {
                val view: View = compose.activity.window.decorView.rootView
                val bmp = Bitmap.createBitmap(view.width.coerceAtLeast(1), view.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
                view.draw(Canvas(bmp))
                FileOutputStream(File(dir, name)).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
                bmp.recycle()
            }
        }
        snap("host-tv-trackpanel-en-1920x1080.png")
        compose.runOnIdle {
            Speaking.digits = "arab"
            Speaking.code = "ar"
            mode.value = "ar-panel"
        }
        compose.waitForIdle()
        snap("host-tv-trackpanel-ar-rtl-1920x1080.png")
        compose.runOnIdle {
            Speaking.digits = "latn"
            Speaking.code = "en"
            mode.value = "empty-art"
        }
        compose.waitForIdle()
        snap("host-tv-postergrid-empty-art-1920x1080.png")
    }

    @Test
    @Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
    fun `tv 1080p watch controls and settings render cleanly for visual inspection`() {
        val dir = File(repoRoot(), ".notes/streams-client-readiness/screenshots").apply { mkdirs() }
        val key = requireNotNull(titleKey("movie:12"))
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            active = "p1",
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PAUSED).setTitle(key).build(),
            detail = TitleDetail.newBuilder().setName("Signal at Breakwater").setTitle(key).build(),
            positionMs = 1_240_000,
            lengthMs = 5_400_000,
            audio = listOf(Track.newBuilder().setId("a1").setLabel("English").setLang("en").setSelected(true).build()),
            text = listOf(Track.newBuilder().setId("t1").setLabel("English").setLang("en").setSelected(true).build()),
        )
        val showSettings = mutableStateOf(false)
        compose.setContent {
            streams.shared.Brand {
                if (showSettings.value) Settings(Watching(seen), seen) else Watch(Watching(seen), seen)
            }
        }
        compose.waitForIdle()
        compose.runOnIdle {
            val view: View = compose.activity.window.decorView.rootView
            val bmp = Bitmap.createBitmap(view.width.coerceAtLeast(1), view.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bmp))
            FileOutputStream(File(dir, "tv-watch-1920x1080.png")).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bmp.recycle()
        }
        compose.runOnIdle { showSettings.value = true }
        compose.waitForIdle()
        down()
        down()
        right()
        compose.runOnIdle {
            val view: View = compose.activity.window.decorView.rootView
            val bmp = Bitmap.createBitmap(view.width.coerceAtLeast(1), view.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bmp))
            FileOutputStream(File(dir, "tv-settings-1920x1080.png")).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bmp.recycle()
        }
    }

    @Test
    @Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
    fun `tv live stream with zero duration shows LIVE state, disables seek and skip controls, and allows pause`() {
        val key = requireNotNull(titleKey("tv:900"))
        val intro = contract.v1.TimeWindow.newBuilder()
            .setKind(contract.v1.WindowKind.WINDOW_KIND_INTRO)
            .setStartMs(0)
            .setEndMs(120_000)
            .setSeekToMs(120_000)
            .build()
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            play = PlayView.newBuilder()
                .setState(PlayState.PLAY_STATE_PLAYING)
                .setTitle(key)
                .addWindows(intro)
                .setNextEpisode(contract.v1.EpisodeRef.newBuilder().setSeason(1).setEpisode(2))
                .build(),
            detail = TitleDetail.newBuilder().setName("Live News Channel").setTitle(key).build(),
            positionMs = 45_000,
            lengthMs = 0,
            audio = listOf(Track.newBuilder().setId("a1").setLabel("English").setLang("en").setSelected(true).build()),
        )
        assertTrue(isLiveStream(seen))
        assertFalse(isLiveStream(seen.copy(play = seen.play!!.toBuilder().setState(PlayState.PLAY_STATE_STARTING).build())))
        assertFalse(isLiveStream(seen.copy(play = seen.play!!.toBuilder().setState(PlayState.PLAY_STATE_RESOLVING).build())))
        assertTrue("live stream choices must omit playback speed", choicesOf(seen).none { it.speed })

        // TrackPanel on a live stream must never enter column 2 (Speed) or emit ActionSetRate.
        val livePanel = TrackPanelState()
        val livePanelShell = Watching(seen)
        livePanel.showSpeed(seen)
        assertTrue("showSpeed on live stream must not open Speed column", livePanel.column != 2)
        livePanel.column = 1
        livePanel.press(Word.RIGHT, livePanelShell, seen, emptyList()) { }
        assertEquals("RIGHT from Subtitles on live stream must stay on Subtitles", 1, livePanel.column)
        livePanel.press(Word.OK, livePanelShell, seen, emptyList()) { }
        assertTrue("live TrackPanel must never emit ActionSetRate", livePanelShell.acted.none { it.hasSetRate() })

        val shell = Watching(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent { streams.shared.Brand { Watch(shell, seen) } }
        compose.waitForIdle()

        val labels = heard().map { it.label }
        assertTrue("TV live player must show LIVE state, heard: $labels", labels.any { it == "LIVE" })
        assertFalse("TV live player must not offer Start Over, heard: $labels", labels.any { it == book["player.restart"] })
        assertFalse("TV live player must not offer Skip Intro, heard: $labels", labels.any { it == book["player.skip_intro"] })
        assertFalse("TV live player must not offer Next Episode, heard: $labels", labels.any { it == book["player.next"] })

        if (System.getProperty("streams.captureFidelity") == "true") {
            val outDir = File(repoRoot(), ".tmp/evidence-dec27-fidelity").apply { mkdirs() }
            compose.runOnIdle {
                val view: View = compose.activity.window.decorView.rootView
                val bmp = Bitmap.createBitmap(view.width.coerceAtLeast(1), view.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
                view.draw(Canvas(bmp))
                FileOutputStream(File(outDir, "watch-live-tv-1920x1080.png")).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
                bmp.recycle()
            }
        }

        // D-pad Left/Right and hardware Rewind/FF/Next must never emit ActionSeek or navigate.
        left()
        right()
        press(KeyEvent.KEYCODE_MEDIA_REWIND)
        press(KeyEvent.KEYCODE_MEDIA_FAST_FORWARD)
        press(KeyEvent.KEYCODE_MEDIA_NEXT)
        compose.mainClock.advanceTimeBy(500)
        compose.waitForIdle()
        assertTrue("live stream must never emit ActionSeek, got ${shell.acted}", shell.acted.none { it.hasSeek() })
        assertEquals("live stream must not navigate on MediaNext", emptyList<String>(), shell.went)

        // Pause/play on live stream still works.
        ok()
        assertEquals(listOf(ActionPause), shell.acted)
    }

    @Test
    fun `help centre does not flash unavailable while loading and shows it only on failure`() {
        val seen = Seen(words = book, language = "en", server = "http://box")
        val shell = Watching(seen)
        compose.setContent { HelpCentre(shell, seen) { } }
        compose.waitForIdle()

        assertTrue(
            "HelpCentre must not flash help.off while /v1/help is still pending",
            heard().none { it.label == book["help.off"] },
        )

        compose.runOnIdle { shell.answer(500, byteArrayOf()) }
        compose.waitForIdle()
        assertTrue(
            "HelpCentre must show help.off after /v1/help fails",
            heard().any { it.label == book["help.off"] },
        )
    }

    @Test
    fun `sign in shows verification url and auto sign in note, and remote mode shows recover hint`() {
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            device = contract.v1.DeviceSignInView.newBuilder()
                .setState(contract.v1.DeviceSignInState.DEVICE_SIGN_IN_STATE_WAITING)
                .setUserCode("ABCD-1234")
                .setVerificationUri("https://streams.example/tv2")
                .build(),
        )
        val shell = Watching(seen)
        compose.setContent { SignIn(shell, seen) }
        compose.waitForIdle()

        val phoneLabels = heard().map { it.label }
        assertTrue("expected verificationUri on phone sign-in", "https://streams.example/tv2" in phoneLabels)
        assertTrue("expected signin.phone.tv note on phone sign-in", book["signin.phone.tv"] in phoneLabels)

        right()
        val remoteLabels = heard().map { it.label }
        assertTrue("expected recover.tv hint on remote sign-in", book["recover.tv"] in remoteLabels)
    }

    @Test
    fun `profiles screen announces focused profile and displays kids badge and pin prompt`() {
        val kids = Profile.newBuilder().setId("p-kids").setName("Mina").setKids(true).setHasPin(false).build()
        val locked = Profile.newBuilder().setId("p-lock").setName("Sam").setKids(false).setHasPin(true).build()
        val seen = Seen(words = book, language = "en", server = "http://box", profiles = listOf(kids, locked))
        val shell = Watching(seen)
        compose.setContent { Profiles(shell, seen, fromInside = false) }
        compose.waitForIdle()

        val gateLabels = heard().map { it.label }
        assertTrue("expected kids badge on kids profile face", gateLabels.any { it.equals(book["profile.badge.kids"], ignoreCase = true) })
        assertEquals("Mina", heard().firstOrNull { it.focusable }?.label)

        // Move to locked profile and open PIN panel
        down()
        ok()
        val pinLabels = heard().map { it.label }
        assertTrue("expected profile.pin.enter prompt on PinPanel", book["profile.pin.enter"] in pinLabels)
    }
}
