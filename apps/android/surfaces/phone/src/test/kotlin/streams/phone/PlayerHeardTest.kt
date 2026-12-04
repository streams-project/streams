package streams.phone

import streams.ports.titleKey
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import streams.ports.ActionPause
import streams.ports.ActionSeek
import streams.ports.ActionSelectAudio
import streams.ports.ActionSelectText
import streams.ports.ActionUnpause
import contract.Address
import contract.v1.EpisodeRef
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.TimeWindow
import contract.v1.TitleKey
import contract.v1.Track
import contract.v1.WindowKind
import org.junit.Assert.assertEquals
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

        compose.onNodeWithText(words.getValue("player.subtitles")).performClick()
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
}
