package streams.tv

import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import contract.v1.Episode
import contract.v1.EpisodeRef
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Season
import contract.v1.SeasonSummary
import contract.v1.TitleDetail
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.ActionPause
import streams.ports.ActionUnpause
import streams.ports.Seen
import streams.shared.Speaking

/** Another episode is chosen from the player, over the one that is playing. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class PlayerEpisodesTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.digits = "latn"
        Speaking.code = "en"
    }

    private val book: Map<String, String> by lazy { readWords(File(repoRoot(), "strings/en.json")) }

    /** The clock is held, so the controls stay up while a film plays. */
    private fun press(vararg codes: Int) = codes.forEach { code ->
        compose.activity.window.decorView.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        frames()
    }

    private fun frames() = repeat(3) {
        compose.waitForIdle()
        compose.mainClock.advanceTimeByFrame()
    }

    private fun shown(text: String): Boolean = runCatching {
        compose.onNodeWithText(text, useUnmergedTree = true).assertExists()
    }.isSuccess

    private fun open(rtl: Boolean = false): Watching {
        val seen = Seen(
            rtl = rtl,
            words = book,
            language = "en",
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PLAYING).setTitle(keyOf("tv:102"))
                .setEpisode(EpisodeRef.newBuilder().setSeason(1).setEpisode(1)).build(),
            detail = TitleDetail.newBuilder().setTitle(keyOf("tv:102")).setName("Lantern Hill")
                .addSeasons(SeasonSummary.newBuilder().setNumber(1).setEpisodeCount(2)).build(),
            positionMs = 61_250,
            lengthMs = 634_000,
        )
        val shell = Watching(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent { Watch(shell, seen) }
        frames()
        return shell
    }

    /** From the bar to the top row, past Back and Start Over to Episodes. */
    private fun browse(shell: Watching) {
        press(KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_DPAD_CENTER)
        val season = Season.newBuilder().setNumber(1)
            .addEpisodes(Episode.newBuilder().setNumber(1).setName("The Door"))
            .addEpisodes(Episode.newBuilder().setNumber(2).setName("The Stair"))
            .build()
        compose.runOnIdle { shell.answerWhere(200, season.toByteArray()) { it.endsWith("/seasons/1") } }
        frames()
    }

    @Test fun `another episode takes the place of the one playing`() {
        val shell = open()
        browse(shell)
        assertEquals(listOf(ActionPause), shell.acted)
        assertTrue("the episodes are not shown", shown("The Stair"))
        press(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_CENTER)
        assertEquals(listOf("/watch/tv/102/1/2"), shell.swapped)
        assertEquals(shell.swapped, shell.went)
    }

    @Test fun `a title with no wordmark is headed in capitals`() {
        browse(open())
        assertTrue("the episodes are not headed in capitals", shown("LANTERN HILL"))
    }

    @Test fun `Back returns to the film and plays it on`() {
        val shell = open()
        browse(shell)
        compose.runOnIdle { compose.activity.onBackPressedDispatcher.onBackPressed() }
        frames()
        assertFalse("the episodes are still shown", shown("The Stair"))
        assertEquals(listOf(ActionPause, ActionUnpause), shell.acted)
        assertEquals(emptyList<String>(), shell.went)
    }

    @Test fun `in a right to left language the episodes are read that way`() {
        val shell = open(rtl = true)
        browse(shell)
        // Right is towards the start of the line, where the seasons are; Down stays among them.
        press(KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_CENTER)
        assertEquals(emptyList<String>(), shell.swapped)
    }
}
