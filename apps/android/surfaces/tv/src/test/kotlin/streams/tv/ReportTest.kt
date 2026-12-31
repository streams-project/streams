package streams.tv

import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import contract.v1.EpisodeRef
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Profile
import contract.v1.Report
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
import streams.ports.Seen
import streams.shared.HttpReply
import streams.shared.Speaking

/** A viewer says something is wrong with what is playing, without leaving it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ReportTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.digits = "latn"
        Speaking.code = "en"
    }

    private val book: Map<String, String> by lazy { readWords(File(repoRoot(), "strings/en.json")) }
    private fun word(key: String) = book.getValue(key)

    private fun press(vararg codes: Int) = codes.forEach { code ->
        compose.activity.window.decorView.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        compose.waitForIdle()
    }

    private fun shown(key: String): Boolean = runCatching {
        compose.onNodeWithText(word(key), useUnmergedTree = true).assertExists()
    }.isSuccess

    /** Paused, so the controls stay up. */
    private fun open(members: Int = 1, rtl: Boolean = false): Watching {
        val seen = Seen(
            rtl = rtl,
            words = book,
            language = "en",
            profiles = List(members) { Profile.newBuilder().setId("p1").setName("Ada").build() },
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PAUSED).setTitle(keyOf("tv:102"))
                .setEpisode(EpisodeRef.newBuilder().setSeason(1).setEpisode(3)).build(),
            positionMs = 61_250,
            lengthMs = 634_000,
        )
        val shell = Watching(seen)
        compose.setContent { Watch(shell, seen) }
        compose.waitForIdle()
        return shell
    }

    /** From the bar, past the ratings, to the flag at the end of the top row. */
    private fun openReport() {
        press(KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_UP)
        press(KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_DPAD_RIGHT)
        press(KeyEvent.KEYCODE_DPAD_CENTER)
    }

    @Test fun `the kind chosen is sent, with where the film was`() {
        val shell = open()
        shell.changeAnswer = { HttpReply(204, ByteArray(0)) }
        openReport()
        assertTrue("the report did not open", shown("report.problem"))
        press(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_CENTER)
        assertEquals(listOf("POST /v1/reports"), shell.sent)
        val report = Report.parseFrom(shell.bodies.single())
        assertEquals("viewer_audio", report.code)
        assertEquals("title=tv:102 episode=1x3 at_ms=61250 state=paused", report.detail)
        assertTrue(report.build, report.build.startsWith("android-tv "))
        assertTrue("no thanks were said", shown("report.sent"))
        // OK puts the thanks away, and the film was never asked to do anything.
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertFalse(shown("report.sent"))
        assertEquals(emptyList<Any>(), shell.acted)
    }

    @Test fun `a report the server refuses is not thanked for`() {
        val shell = open()
        shell.changeAnswer = { HttpReply(500, ByteArray(0)) }
        openReport()
        press(KeyEvent.KEYCODE_DPAD_CENTER)
        assertTrue("the failure was not said", shown("problem-failed"))
        assertFalse(shown("report.sent"))
    }

    @Test fun `Back closes the report and stays in the player, and the arrows never seek`() {
        val shell = open()
        openReport()
        press(KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_RIGHT)
        compose.runOnIdle { compose.activity.onBackPressedDispatcher.onBackPressed() }
        compose.waitForIdle()
        assertFalse("the report is still open", shown("problem-failed") || shown("player.other"))
        assertEquals(emptyList<String>(), shell.went)
        assertEquals(emptyList<Any>(), shell.acted)
    }

    @Test fun `a viewer who is no member is offered no flag`() {
        val shell = open(members = 0)
        openReport()
        assertFalse(shown("report.problem"))
        assertEquals(emptyList<String>(), shell.sent)
    }

    @Test fun `in a right to left language the report is read that way`() {
        open(rtl = true)
        openReport()
        val heading = compose.onNodeWithText(word("report.problem"), useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
        val page = compose.onRoot().fetchSemanticsNode().boundsInRoot
        assertTrue("the heading begins on the left: $heading in $page", heading.center.x > page.center.x)
    }
}
