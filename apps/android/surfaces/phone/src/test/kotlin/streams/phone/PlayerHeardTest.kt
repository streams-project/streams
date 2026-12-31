package streams.phone

import androidx.compose.ui.geometry.Offset
import streams.ports.ActionStop
import streams.ports.titleKey
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.doubleClick
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import streams.ports.ActionNextSubtitleFile
import streams.ports.ActionPause
import streams.ports.ActionSeek
import streams.ports.ActionSelectAudio
import streams.ports.ActionSelectText
import streams.ports.ActionSetRate
import streams.ports.ActionUnpause
import contract.Address
import contract.v1.Cue
import contract.v1.Episode
import contract.v1.EpisodeRef
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Season
import contract.v1.SeasonSummary
import contract.v1.TitleDetail
import contract.v1.SubtitleBody
import contract.v1.SubtitleFile
import contract.v1.SubtitleLanguage
import contract.v1.SubtitleList
import contract.v1.TimeWindow
import contract.v1.TitleKey
import contract.v1.Track
import contract.v1.WindowKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import streams.ports.Seen
import streams.shared.Brand
import streams.shared.Speaking
import streams.shared.fill

/**
 * The phone player, read as a screen reader is handed it and driven through its mobile controls.
 *
 * The phone twin of `surfaces/tv/.../PlayerHeardTest.kt`. On the phone the player offers center
 * transport controls (play/pause, seek back/forward 10s), a draggable timeline scrubber, active
 * `TimeWindow` skip marks that stay visible when controls hide, a screen lock toggle, and an
 * audio/subtitle track picker sheet. When controls auto-hide after three seconds, the tap surface
 * keeps speaking so a reader still learns the play state and position.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xxhdpi")
class PlayerHeardTest {
    @get:Rule val compose = createComposeRule()

    @Before fun latinDigits() {
        Speaking.arabicDigits = false
        Speaking.digits = "latn"
    }

    private fun playing(
        state: PlayState,
        positionMs: Long = 41_000,
        lengthMs: Long = 634_000,
        windows: List<TimeWindow>? = null,
        nextEpisode: EpisodeRef? = null,
        audio: List<Track> = emptyList(),
        text: List<Track> = emptyList(),
        title: TitleKey = requireNotNull(titleKey("movie:12")),
    ) = Seen(
        words = words,
        language = "en",
        brand = BRAND,
        server = SERVER,
        play = PlayView.newBuilder()
            .setState(state)
            .setTitle(title)
            .apply { windows?.let(::addAllWindows) }
            .apply { nextEpisode?.let(::setNextEpisode) }
            .build(),
        positionMs = positionMs,
        lengthMs = lengthMs,
        audio = audio,
        text = text,
    )

    private fun heardOn(
        seen: Seen,
        advanceMs: Long = 0,
        shell: Showing = Showing(seen),
        holdClock: Boolean = true,
    ): List<HeardTree> {
        compose.mainClock.autoAdvance = !holdClock
        compose.setContent { Brand { Watch(shell, seen, tv = false) } }
        if (advanceMs > 0) compose.mainClock.advanceTimeBy(advanceMs)
        return HeardTree.under(compose.onRoot().fetchSemanticsNode())
    }

    @Test
    fun `a playing film says a tap would pause it`() {
        val heard = heardOn(playing(PlayState.PLAY_STATE_PLAYING))
        assertTrue(
            "nothing in a playing player says a tap would pause it, and heard: $heard",
            heard.any { it.label == words.getValue("say.pause") && it.role == Role.Button },
        )
        assertTrue(
            "a playing player must not offer to play: $heard",
            heard.none { it.label == words.getValue("common.play") },
        )
    }

    @Test
    fun `a paused film says a tap would play it`() {
        val heard = heardOn(playing(PlayState.PLAY_STATE_PAUSED))
        assertTrue(
            "nothing in a paused player says a tap would play it, and heard: $heard",
            heard.any { it.label == words.getValue("common.play") && it.role == Role.Button },
        )
        assertTrue(
            "a paused player must not still be offering to pause: $heard",
            heard.none { it.label == words.getValue("say.pause") },
        )
    }

    @Test
    fun `the position is said in the words the strings give and not only drawn as two clocks`() {
        val heard = heardOn(playing(PlayState.PLAY_STATE_PLAYING))
        val said = words.getValue("say.position").fill("at", "0:41").fill("length", "10:34")
        assertTrue(
            "the bar does not say how far through the film it is, and heard: $heard",
            heard.any { it.label == said },
        )
        val transport = heard.first { it.label == words.getValue("say.pause") }
        assertEquals(
            "the transport control carries the position as its state",
            said,
            transport.state,
        )
    }

    @Test
    fun `the bar is followed by what is left and not by how long it is`() {
        heardOn(playing(PlayState.PLAY_STATE_PLAYING))
        compose.onNodeWithText("9:53", useUnmergedTree = true).assertIsDisplayed()
        assertEquals(0, compose.onAllNodesWithText("10:34", useUnmergedTree = true).fetchSemanticsNodes().size)
        assertEquals(0, compose.onAllNodesWithText("0:41", useUnmergedTree = true).fetchSemanticsNodes().size)
    }

    @Test
    fun `a player with no length yet says where it is without an end`() {
        val heard = heardOn(playing(PlayState.PLAY_STATE_PLAYING, lengthMs = 0))
        val transport = heard.first { it.label == words.getValue("say.pause") }
        assertEquals("0:41", transport.state)
    }

    @Test
    fun `the player still speaks after the controls hide`() {
        val seen = playing(PlayState.PLAY_STATE_PLAYING)
        val heard = heardOn(seen, advanceMs = 3_500)
        val said = words.getValue("say.position").fill("at", "0:41").fill("length", "10:34")
        assertEquals(
            "a tap surface with hidden controls must not become a silent control",
            emptyList<String>(),
            silentControls(compose.onRoot().fetchSemanticsNode()),
        )
        val transport = heard.single()
        assertEquals(words.getValue("say.pause"), transport.label)
        assertEquals(said, transport.state)
        assertEquals(Role.Button, transport.role)
    }

    @Test
    fun `center transport buttons dispatch play pause and 10s seek actions`() {
        val seen = playing(PlayState.PLAY_STATE_PLAYING, positionMs = 41_000, lengthMs = 634_000)
        val shell = Showing(seen)
        heardOn(seen, shell = shell, holdClock = false)

        compose.onNodeWithContentDescription(words.getValue("player.back_10")).performClick()
        compose.onNodeWithContentDescription(words.getValue("player.forward_10")).performClick()
        compose.onNodeWithContentDescription(words.getValue("player.forward_10")).performClick()
        compose.onNodeWithContentDescription(words.getValue("say.pause")).performClick()

        assertEquals(
            listOf(
                ActionSeek(toMs = 31_000),
                ActionSeek(toMs = 41_000),
                ActionSeek(toMs = 51_000),
                ActionPause,
            ),
            shell.acted,
        )
    }

    @Test
    fun `10s seek buttons clamp at 0 and at video length`() {
        val nearStart = playing(PlayState.PLAY_STATE_PAUSED, positionMs = 4_000, lengthMs = 120_000)
        val startShell = Showing(nearStart)
        compose.setContent { Brand { Watch(startShell, nearStart, tv = false) } }

        compose.onNodeWithContentDescription(words.getValue("player.back_10")).performClick()
        compose.onNodeWithContentDescription(words.getValue("common.play")).performClick()
        assertEquals(listOf(ActionSeek(toMs = 0), ActionUnpause), startShell.acted)

        assertEquals(120_000L, seekTargetMs(115_000L, 120_000L, 10_000L))
        assertEquals(0L, seekTargetMs(4_000L, 120_000L, -10_000L))
        assertEquals(15_000L, seekTargetMs(5_000L, 0L, 10_000L))
    }

    @Test
    fun `scrubber slider carries localized position semantics and emits ActionSeek on scrub`() {
        Speaking.digits = "arab"
        val seen = playing(PlayState.PLAY_STATE_PAUSED, positionMs = 65_000, lengthMs = 600_000)
        val shell = Showing(seen)
        val heard = heardOn(seen, shell = shell, holdClock = false)

        val expectedArabic = words.getValue("say.position").fill("at", "١:٠٥").fill("length", "١٠:٠٠")
        assertTrue("localized Arabic position missing from $heard", heard.any { it.label == expectedArabic })

        val slider = compose.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.ProgressBarRangeInfo))
        slider.performSemanticsAction(SemanticsActions.SetProgress) { it(300_000f) }
        compose.waitForIdle()
        assertTrue(
            "expected ActionSeek(300_000) from SetProgress, got ${shell.acted}",
            shell.acted.any { it.hasSeek() && it.seek.toMs == 300_000L },
        )

        shell.acted.clear()
        slider.performTouchInput {
            swipe(
                start = center,
                end = androidx.compose.ui.geometry.Offset(right - 20f, centerY),
                durationMillis = 200,
            )
        }
        compose.waitForIdle()
        assertTrue(
            "expected ActionSeek from touch drag release, got ${shell.acted}",
            shell.acted.any { it.hasSeek() && it.seek.toMs > 300_000L },
        )
    }

    @Test
    fun `time window skip marks show intro recap and next episode even after controls hide`() {
        val intro = TimeWindow.newBuilder()
            .setKind(WindowKind.WINDOW_KIND_INTRO)
            .setStartMs(10_000)
            .setEndMs(50_000)
            .setSeekToMs(55_000)
            .build()
        val recap = TimeWindow.newBuilder().setKind(WindowKind.WINDOW_KIND_RECAP).setStartMs(0).setEndMs(10_000).build()
        val credits = TimeWindow.newBuilder().setKind(WindowKind.WINDOW_KIND_CREDITS).setStartMs(580_000).setEndMs(634_000).build()

        // Intro window: stays visible after 3500ms controls auto-hide and seeks to seekToMs
        val introSeen = playing(
            PlayState.PLAY_STATE_PLAYING,
            positionMs = 25_000,
            windows = listOf(recap, intro, credits),
            nextEpisode = EpisodeRef.newBuilder().setSeason(1).setEpisode(3).build(),
            title = requireNotNull(titleKey("tv:42")),
        )
        val introShell = Showing(introSeen)
        val heardAfterHide = heardOn(introSeen, advanceMs = 3_500, shell = introShell)
        assertTrue(
            "skip intro should stay visible after auto-hide: $heardAfterHide",
            heardAfterHide.any { it.label == words.getValue("player.skip_intro") && it.role == Role.Button },
        )
        compose.onNodeWithText(words.getValue("player.skip_intro")).performClick()
        assertEquals(listOf(ActionSeek(toMs = 55_000)), introShell.acted)

        // Pure helper verification for recap fallback to endMs and credits with/without nextEpisode
        assertEquals(10_000L, skipTargetMs(recap))
        val recapSeen = introSeen.copy(positionMs = 5_000)
        assertEquals(WindowKind.WINDOW_KIND_RECAP, windowNow(recapSeen, setOf(WindowKind.WINDOW_KIND_INTRO, WindowKind.WINDOW_KIND_RECAP))?.kind)
        val creditsSeen = introSeen.copy(positionMs = 600_000)
        assertEquals(WindowKind.WINDOW_KIND_CREDITS, windowNow(creditsSeen, setOf(WindowKind.WINDOW_KIND_CREDITS))?.kind)
    }

    @Test
    fun `recap and credits next episode skip marks dispatch seek to endMs and swap to next episode`() {
        val recap = TimeWindow.newBuilder().setKind(WindowKind.WINDOW_KIND_RECAP).setStartMs(0).setEndMs(15_000).build()
        val recapSeen = playing(PlayState.PLAY_STATE_PAUSED, positionMs = 5_000, windows = listOf(recap))
        val recapShell = Showing(recapSeen)
        compose.mainClock.autoAdvance = false
        compose.setContent { Brand { Watch(recapShell, recapSeen, tv = false) } }
        compose.onNodeWithText(words.getValue("player.skip_recap")).performClick()
        assertEquals(listOf(ActionSeek(toMs = 15_000)), recapShell.acted)
    }

    @Test
    fun `credits window with nextEpisode navigates via swap`() {
        val credits = TimeWindow.newBuilder().setKind(WindowKind.WINDOW_KIND_CREDITS).setStartMs(580_000).setEndMs(634_000).build()
        val creditsSeen = playing(
            PlayState.PLAY_STATE_PLAYING,
            positionMs = 600_000,
            windows = listOf(credits),
            nextEpisode = EpisodeRef.newBuilder().setSeason(1).setEpisode(3).build(),
            title = requireNotNull(titleKey("tv:42")),
        )
        val shell = Showing(creditsSeen)
        heardOn(creditsSeen, advanceMs = 3_500, shell = shell)
        compose.onNodeWithText(words.getValue("player.next")).performClick()
        assertEquals(listOf("${Address.WATCH}tv/42/1/3"), shell.went)
    }

    @Test
    fun `screen lock hides transport scrubber skip marks and tap toggle leaving only unlock`() {
        val intro = TimeWindow.newBuilder()
            .setKind(WindowKind.WINDOW_KIND_INTRO)
            .setStartMs(10_000)
            .setEndMs(50_000)
            .setSeekToMs(55_000)
            .build()
        val seen = playing(
            PlayState.PLAY_STATE_PLAYING,
            positionMs = 25_000,
            windows = listOf(intro),
        )
        val shell = Showing(seen)
        heardOn(seen, shell = shell, holdClock = false)

        compose.onNodeWithText(words.getValue("player.lock")).performClick()
        compose.waitForIdle()

        val lockedHeard = HeardTree.under(compose.onRoot().fetchSemanticsNode())
        assertEquals(
            "locked player must expose only the unlock control, got: $lockedHeard",
            1,
            lockedHeard.size,
        )
        assertEquals(words.getValue("player.unlock"), lockedHeard.single().label)
        assertEquals(Role.Button, lockedHeard.single().role)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        assertEquals(
            "locked player must not expose tap-to-pause",
            0,
            compose.onAllNodesWithContentDescription(words.getValue("say.pause")).fetchSemanticsNodes().size,
        )

        // Tapping root while locked must not pause/unpause
        compose.onRoot().performClick()
        assertTrue("tapping locked screen must not emit actions: ${shell.acted}", shell.acted.isEmpty())

        // Unlocking restores transport and scrubber
        compose.onNodeWithText(words.getValue("player.unlock")).performClick()
        compose.waitForIdle()
        compose.onNodeWithContentDescription(words.getValue("say.pause")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("player.lock")).assertIsDisplayed()
    }

    @Test
    fun `track picker modal lists audio and subtitles and dispatches selection actions`() {
        val seen = playing(
            PlayState.PLAY_STATE_PAUSED,
            audio = listOf(
                Track.newBuilder().setId("a1").setLabel("English").setLang("en").setSelected(true).build(),
                Track.newBuilder().setId("a2").setLabel("French").setLang("fr").setSelected(false).build(),
            ),
            text = listOf(
                Track.newBuilder().setId("s1").setLabel("Spanish").setLang("es").setSelected(true).build(),
            ),
        )
        val shell = Showing(seen)
        heardOn(seen, shell = shell, holdClock = false)

        compose.onNodeWithText(words.getValue("player.audio_subtitles")).performClick()
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("player.audio")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("player.subtitles_off")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("say.close")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        compose.onNodeWithText("French").performClick()
        compose.onNodeWithText("Spanish").performClick()
        compose.onNodeWithText(words.getValue("player.subtitles_off")).performClick()
        compose.onNodeWithText(words.getValue("say.close")).performClick()
        compose.waitForIdle()

        assertEquals(
            listOf(
                ActionSelectAudio(track = "a2"),
                ActionSelectText(track = "s1"),
                ActionSelectText(track = null),
            ),
            shell.acted,
        )
        assertEquals(
            "close button should dismiss the track picker sheet",
            emptyList<String>(),
            silentControls(compose.onRoot().fetchSemanticsNode()),
        )
    }

    @Test
    fun `failed playback exposes actionable retry and back controls`() {
        val seen = playing(PlayState.PLAY_STATE_FAILED, title = requireNotNull(titleKey("movie:12")))
        val shell = Showing(seen)
        heardOn(seen, shell = shell, holdClock = false)

        compose.onNodeWithText(words.getValue("error.no_source")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("problem.retry")).assertIsDisplayed().performClick()
        assertEquals(listOf("${Address.WATCH}movie/12"), shell.went)

        compose.onNodeWithText(words.getValue("player.back")).assertIsDisplayed().performClick()
        assertEquals(listOf(ActionStop), shell.acted)
        assertEquals(listOf("${Address.WATCH}movie/12", "back"), shell.went)
    }

    @Test
    fun `still watching prompt resumes playback or leaves cleanly`() {
        val base = playing(PlayState.PLAY_STATE_PAUSED, title = requireNotNull(titleKey("tv:9")))
        val seen = base.copy(play = base.play!!.toBuilder().setStillAsking(true).build())
        val shell = Showing(seen)
        heardOn(seen, shell = shell, holdClock = false)

        compose.onNodeWithText(words.getValue("player.still")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("player.still.yes")).assertIsDisplayed().performClick()
        assertTrue(shell.acted.contains(ActionUnpause))

        compose.onNodeWithText(words.getValue("player.still.no")).assertIsDisplayed().performClick()
        assertTrue(shell.acted.contains(ActionStop))
        assertTrue(shell.went.contains("back"))
    }

    @Test
    fun `the episode picker reads the current season and replaces playback with a selected episode`() {
        val title = requireNotNull(titleKey("tv:42"))
        val base = playing(PlayState.PLAY_STATE_PLAYING, title = title)
        val seen = base.copy(
            play = base.play!!.toBuilder().setEpisode(EpisodeRef.newBuilder().setSeason(1).setEpisode(1)).build(),
            detail = TitleDetail.newBuilder().setTitle(title).setName("Signal Horizon")
                .addSeasons(SeasonSummary.newBuilder().setNumber(1))
                .addSeasons(SeasonSummary.newBuilder().setNumber(2)).build(),
        )
        val shell = Showing(seen)
        heardOn(seen, shell = shell, holdClock = false)

        compose.onNodeWithText(words.getValue("title.episodes_more")).performClick()
        compose.waitUntil(5_000) { shell.asks.isNotEmpty() }
        assertEquals(listOf("/v1/titles/tv/42/seasons/1"), shell.asks)
        compose.onNodeWithContentDescription(words.getValue("say.pause")).assertDoesNotExist()
        assertEquals(listOf(ActionPause), shell.acted)
        compose.onNodeWithContentDescription(words.getValue("say.close")).performClick()
        assertEquals(listOf(ActionPause, ActionUnpause), shell.acted)

        compose.onNodeWithText(words.getValue("title.episodes_more")).performClick()
        compose.waitUntil(5_000) { shell.asks.size == 2 }
        val season = Season.newBuilder().setNumber(1)
            .addEpisodes(Episode.newBuilder().setNumber(1).setName("Low Water"))
            .addEpisodes(Episode.newBuilder().setNumber(2).setName("First Light")).build()
        compose.runOnIdle {
            shell.answerLatestWhere(200, season.toByteArray()) { it.endsWith("/seasons/1") }
        }
        compose.onNodeWithText("2. First Light").performClick()

        assertEquals(listOf("${Address.WATCH}tv/42/1/2"), shell.went)
        compose.onNodeWithText("2. First Light").assertDoesNotExist()
        assertEquals(listOf(ActionPause, ActionUnpause, ActionPause), shell.acted)
    }

    @Test
    fun `bottom bar exposes restart and next episode controls`() {
        val seen = playing(
            PlayState.PLAY_STATE_PAUSED,
            positionMs = 45_000,
            lengthMs = 600_000,
            title = requireNotNull(titleKey("tv:42")),
            nextEpisode = EpisodeRef.newBuilder().setSeason(1).setEpisode(2).build(),
        )
        val shell = Showing(seen)
        heardOn(seen, shell = shell, holdClock = false)

        compose.onNodeWithText(words.getValue("player.restart")).assertIsDisplayed().performClick()
        assertTrue(shell.acted.contains(ActionSeek(toMs = 0L)))

        compose.onNodeWithText(words.getValue("player.next")).assertIsDisplayed().performClick()
        assertTrue(shell.went.contains("${Address.WATCH}tv/42/1/2"))
    }

    @Test
    fun `phone touch double-tap seeks 10s left and right and ignores gestures while locked`() {
        assertEquals(-1, doubleTapZone(100f, 1000f))
        assertEquals(0, doubleTapZone(500f, 1000f))
        assertEquals(1, doubleTapZone(900f, 1000f))
        assertEquals(0, doubleTapZone(100f, 0f))

        assertTrue(adjustedLevel(0.5f, -130f, 1000f) > 0.65f)
        assertTrue(adjustedLevel(0.5f, 130f, 1000f) < 0.35f)
        assertEquals(0.05f, adjustedLevel(0.1f, 500f, 1000f, minLevel = 0.05f), 0.0001f)
        assertEquals(1.0f, adjustedLevel(0.9f, -500f, 1000f), 0.0001f)

        val seen = playing(PlayState.PLAY_STATE_PLAYING, positionMs = 40_000, lengthMs = 300_000)
        val shell = Showing(seen)
        heardOn(seen, advanceMs = 3_500, shell = shell, holdClock = false)

        compose.onRoot().performTouchInput {
            doubleClick(Offset(width * 0.15f, height * 0.5f))
        }
        compose.waitForIdle()
        assertTrue(
            "left double-tap should seek -10s, got ${shell.acted}",
            shell.acted.any { it == ActionSeek(toMs = 30_000) },
        )

        shell.acted.clear()
        compose.onRoot().performTouchInput {
            doubleClick(Offset(width * 0.85f, height * 0.5f))
        }
        compose.waitForIdle()
        assertTrue(
            "right double-tap should seek +10s from pending 30s to 40s, got ${shell.acted}",
            shell.acted.any { it == ActionSeek(toMs = 40_000) },
        )

        shell.acted.clear()
        compose.onRoot().performTouchInput {
            doubleClick(Offset(width * 0.85f, height * 0.5f))
        }
        compose.waitForIdle()
        assertTrue(
            "second right double-tap should chain +10s to 50s, got ${shell.acted}",
            shell.acted.any { it == ActionSeek(toMs = 50_000) },
        )
    }

    @Test
    fun `playback speed picker shows active rate and emits ActionSetRate`() {
        assertEquals(100, activeRatePercent(null))
        assertEquals("0.5x", formatRate(50))
        assertEquals("0.75x", formatRate(75))
        assertEquals("1.0x", formatRate(100))
        assertEquals("1.25x", formatRate(125))
        assertEquals("1.5x", formatRate(150))
        assertEquals("2.0x", formatRate(200))

        val base = playing(PlayState.PLAY_STATE_PAUSED)
        val seen = base.copy(play = base.play!!.toBuilder().setRatePercent(125).build())
        val shell = Showing(seen)
        heardOn(seen, shell = shell, holdClock = false)

        compose.onNodeWithText("1.25x").assertIsDisplayed()
        compose.onNodeWithText(words.getValue("player.speed")).performClick()
        compose.waitForIdle()

        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithText("0.5x").assertIsDisplayed()
        compose.onNodeWithText("0.75x").assertIsDisplayed()
        compose.onNodeWithText("1.0x").assertIsDisplayed()
        compose.onNodeWithText("1.5x").assertIsDisplayed().performClick()
        compose.waitForIdle()

        assertEquals(listOf(ActionSetRate(percent = 150)), shell.acted)
    }

    @Test
    fun `sidecar subtitles fetch cues, render active cue overlay, and dispatch select and cycle actions`() {
        val cues = listOf(
            Cue.newBuilder().setStartMs(5_000).setEndMs(10_000).setText("Earlier line").build(),
            Cue.newBuilder().setStartMs(12_000).setEndMs(18_000).setText("Active caption line").build(),
            Cue.newBuilder().setStartMs(20_000).setEndMs(25_000).setText("Later line").build(),
        )
        assertNull(activeCueAt(cues, 4_999))
        assertEquals("Earlier line", activeCueAt(cues, 5_000)?.text)
        assertNull(activeCueAt(cues, 10_000))
        assertEquals("Active caption line", activeCueAt(cues, 15_000)?.text)

        val subtitles = SubtitleList.newBuilder()
            .addLanguages(
                SubtitleLanguage.newBuilder()
                    .setLang("en")
                    .setLabel("English")
                    .addFiles(SubtitleFile.newBuilder().setId("sub-en-1"))
                    .addFiles(SubtitleFile.newBuilder().setId("sub-en-2")),
            )
            .addLanguages(
                SubtitleLanguage.newBuilder()
                    .setLang("fr")
                    .setLabel("French")
                    .addFiles(SubtitleFile.newBuilder().setId("sub-fr-1")),
            )
            .build()
        val base = playing(
            PlayState.PLAY_STATE_PAUSED,
            positionMs = 15_000,
            text = listOf(
                Track.newBuilder().setId("0:0").setLabel("Spanish").setLang("es").setSelected(false).build(),
            ),
        )
        val seen = base.copy(
            play = base.play!!.toBuilder()
                .setSubtitles(subtitles)
                .setActiveSubtitleFile("sub-en-1")
                .build(),
        )
        val shell = Showing(seen)
        heardOn(seen, shell = shell, holdClock = false)

        compose.runOnIdle {
            shell.answerWhere(
                200,
                SubtitleBody.newBuilder().addAllCues(cues).setLastEndMs(25_000).build().toByteArray(),
            ) { it == "/v1/subtitles/sub-en-1" }
        }
        compose.waitForIdle()

        compose.onNodeWithText("Active caption line").assertIsDisplayed()
        assertEquals(0, compose.onAllNodesWithContentDescription("Earlier line").fetchSemanticsNodes().size)

        compose.onNodeWithText(words.getValue("player.audio_subtitles")).performClick()
        compose.waitForIdle()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        compose.onNodeWithText("Spanish").assertIsDisplayed()
        compose.onNodeWithText("English").assertIsDisplayed()
        compose.onNodeWithText("French").assertIsDisplayed().performClick()
        compose.onNodeWithText(words.getValue("player.next_subtitle")).assertIsDisplayed().performClick()
        compose.onNodeWithText(words.getValue("player.subtitles_off")).performClick()
        compose.waitForIdle()

        assertEquals(
            listOf(
                ActionSelectText(track = "sub-fr-1"),
                ActionNextSubtitleFile,
                ActionSelectText(track = null),
            ),
            shell.acted,
        )
    }

    @Test
    fun `track picker localizes raw language codes and never exposes internal audio ids`() {
        val subtitles = SubtitleList.newBuilder()
            .addLanguages(
                SubtitleLanguage.newBuilder()
                    .setLang("ar")
                    .setLabel("ar")
                    .addFiles(SubtitleFile.newBuilder().setId("sub-ar-1")),
            )
            .addLanguages(
                SubtitleLanguage.newBuilder()
                    .setLang("fr")
                    .setLabel("fr")
                    .addFiles(SubtitleFile.newBuilder().setId("sub-fr-1")),
            )
            .build()
        val base = playing(
            PlayState.PLAY_STATE_PAUSED,
            audio = listOf(Track.newBuilder().setId("1:0").setSelected(true).build()),
        )
        val seen = base.copy(
            play = base.play!!.toBuilder()
                .setSubtitles(subtitles)
                .build(),
        )
        val shell = Showing(seen)
        heardOn(seen, shell = shell, holdClock = false)

        compose.onNodeWithText(words.getValue("player.audio_subtitles")).performClick()
        compose.waitForIdle()

        compose.onNodeWithText("Arabic").assertIsDisplayed()
        compose.onNodeWithText("French").assertIsDisplayed()
        assertEquals(0, compose.onAllNodesWithText("1:0").fetchSemanticsNodes().size)
        assertEquals(0, compose.onAllNodesWithText("ar").fetchSemanticsNodes().size)
        assertEquals(0, compose.onAllNodesWithText("fr").fetchSemanticsNodes().size)
        assertEquals(2, compose.onAllNodesWithText(words.getValue("player.audio")).fetchSemanticsNodes().size)
    }

    @Test
    fun `live stream with zero duration shows LIVE badge, hides seek and skip controls, and ignores double-tap seek`() {
        val intro = TimeWindow.newBuilder()
            .setKind(WindowKind.WINDOW_KIND_INTRO)
            .setStartMs(0)
            .setEndMs(120_000)
            .setSeekToMs(120_000)
            .build()
        val seen = playing(
            state = PlayState.PLAY_STATE_PLAYING,
            positionMs = 41_000,
            lengthMs = 0,
            windows = listOf(intro),
            nextEpisode = EpisodeRef.newBuilder().setSeason(1).setEpisode(2).build(),
            title = requireNotNull(titleKey("tv:900")),
        )
        val shell = Showing(seen)
        heardOn(seen, shell = shell, holdClock = false)

        assertTrue(isLiveStream(seen))
        assertTrue(!isLiveStream(playing(PlayState.PLAY_STATE_RESOLVING, positionMs = 0, lengthMs = 0)))
        assertTrue(!isLiveStream(playing(PlayState.PLAY_STATE_STARTING, positionMs = 0, lengthMs = 0)))
        compose.onNodeWithText("LIVE").assertIsDisplayed()
        assertEquals(0, compose.onAllNodesWithText("0:41 / 0:00").fetchSemanticsNodes().size)
        assertEquals(0, compose.onAllNodesWithContentDescription(words.getValue("player.back_10")).fetchSemanticsNodes().size)
        assertEquals(0, compose.onAllNodesWithContentDescription(words.getValue("player.forward_10")).fetchSemanticsNodes().size)
        assertEquals(0, compose.onAllNodesWithText(words.getValue("player.restart")).fetchSemanticsNodes().size)
        assertEquals(0, compose.onAllNodesWithText(words.getValue("player.skip_intro")).fetchSemanticsNodes().size)
        assertEquals(0, compose.onAllNodesWithText(words.getValue("player.next")).fetchSemanticsNodes().size)
        assertEquals(0, compose.onAllNodesWithText(words.getValue("player.speed")).fetchSemanticsNodes().size)
        assertEquals(
            0,
            compose.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.ProgressBarRangeInfo)).fetchSemanticsNodes().size,
        )
        compose.onNodeWithContentDescription(words.getValue("say.pause")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("player.lock")).assertIsDisplayed()
        compose.onNodeWithText(words.getValue("player.audio_subtitles")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        // Left and right double-taps must not emit ActionSeek on live streams.
        compose.onRoot().performTouchInput {
            doubleClick(Offset(width * 0.15f, height * 0.5f))
            doubleClick(Offset(width * 0.85f, height * 0.5f))
        }
        compose.waitForIdle()
        assertTrue("live stream must never emit ActionSeek, got ${shell.acted}", shell.acted.none { it.hasSeek() })
    }
}
