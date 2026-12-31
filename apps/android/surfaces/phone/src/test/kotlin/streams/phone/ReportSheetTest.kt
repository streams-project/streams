package streams.phone

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import contract.v1.EpisodeRef
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Profile
import contract.v1.Report
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import streams.ports.Seen
import streams.ports.titleKey
import streams.shared.Brand
import streams.shared.Speaking

/** A viewer says something is wrong with what is playing, without leaving it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w914dp-h411dp-xhdpi")
class ReportSheetTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.arabicDigits = false
        Speaking.digits = "latn"
    }

    private val book: Map<String, String> by lazy { readWords("en") }
    private fun word(key: String) = book.getValue(key)

    private fun shown(key: String): Boolean =
        runCatching { compose.onNodeWithText(word(key), useUnmergedTree = true).assertExists() }.isSuccess

    private fun tap(key: String) {
        compose.onNodeWithText(word(key), useUnmergedTree = true).performClick()
        compose.waitForIdle()
    }

    /** Paused, so the controls stay up. */
    private fun open(members: Int = 1): Showing {
        val seen = Seen(
            words = book,
            language = "en",
            profiles = List(members) { Profile.newBuilder().setId("p1").setName("Ada").build() },
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PAUSED).setTitle(requireNotNull(titleKey("tv:102")))
                .setEpisode(EpisodeRef.newBuilder().setSeason(1).setEpisode(3)).build(),
            positionMs = 61_250,
            lengthMs = 634_000,
        )
        val shell = Showing(seen)
        compose.setContent { Brand { Watch(shell, seen, tv = false) } }
        compose.waitForIdle()
        return shell
    }

    private fun openReport() {
        compose.onNodeWithContentDescription(word("report.problem")).performClick()
        compose.waitForIdle()
    }

    @Test fun `the kind chosen is sent, with where the film was`() {
        val shell = open()
        shell.changesAnswered = 204
        openReport()
        tap("player.audio")
        tap("common.done")
        assertEquals(listOf("POST /v1/reports"), shell.sent.map { it.first })
        val report = Report.parseFrom(shell.sent.single().second)
        assertEquals("viewer_audio", report.code)
        assertEquals("title=tv:102 episode=1x3 at_ms=61250 state=paused", report.detail)
        assertTrue(report.build, report.build.startsWith("android "))
        assertTrue("no thanks were said", shown("report.sent"))
    }

    @Test fun `a report the server refuses is not thanked for`() {
        val shell = open()
        shell.changesAnswered = 500
        openReport()
        tap("common.done")
        assertTrue("the failure was not said", shown("problem-failed"))
        assertFalse(shown("report.sent"))
    }

    @Test fun `Back closes the report and stays in the player`() {
        val shell = open()
        openReport()
        compose.runOnIdle { compose.activity.onBackPressedDispatcher.onBackPressed() }
        compose.waitForIdle()
        assertFalse("the report is still open", shown("player.other"))
        assertEquals(emptyList<String>(), shell.went)
    }

    @Test fun `a viewer who is no member is offered no flag`() {
        open(members = 0)
        assertFalse(runCatching { compose.onNodeWithContentDescription(word("report.problem")).assertExists() }.isSuccess)
    }
}
