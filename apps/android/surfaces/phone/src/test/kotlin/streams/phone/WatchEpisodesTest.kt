package streams.phone

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import contract.v1.DownloadOffer
import contract.v1.DownloadOp
import contract.v1.Episode
import contract.v1.EpisodeRef
import contract.v1.Season
import contract.v1.SeasonSummary
import contract.v1.TitleDetail
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import streams.ports.Downloads
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.titleKey
import streams.shared.Brand
import streams.shared.Speaking
import streams.shared.fill

/** The episodes over the player say how long each runs and can keep one here, as the title page does. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w914dp-h411dp-xhdpi")
class WatchEpisodesTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.arabicDigits = false
        Speaking.digits = "latn"
    }

    private val book: Map<String, String> by lazy { readWords("en") }

    private class Keeping(seen: Seen, val under: Showing = Showing(seen)) : Shell by under {
        override val downloads: Downloads = Room()
    }

    private val series = TitleDetail.newBuilder().setTitle(requireNotNull(titleKey("tv:102"))).setName("Lantern Hill")
        .addSeasons(SeasonSummary.newBuilder().setNumber(1).setEpisodeCount(2)).build()

    private var left: Boolean? = null

    private fun open(offered: Boolean): Keeping {
        val seen = Seen(words = book, language = "en", active = "p1", sessionScope = "u1/p1", downloads = list(), detail = series)
        val shell = Keeping(seen)
        compose.setContent {
            Brand { WatchEpisodes(shell, seen, series, EpisodeRef.newBuilder().setSeason(1).setEpisode(1).build()) { left = it } }
        }
        compose.waitForIdle()
        val offer = DownloadOffer.newBuilder().apply { if (offered) totalBytes = 5 }.build()
        val season = Season.newBuilder().setNumber(1)
            .addEpisodes(Episode.newBuilder().setNumber(1).setName("The Door").setRuntimeMin(43))
            .addEpisodes(Episode.newBuilder().setNumber(2).setName("The Stair").setRuntimeMin(42))
            .build()
        compose.runOnIdle {
            if (shell.under.asks.any { it.endsWith("/download") }) shell.under.answerWhere(200, offer.toByteArray()) { it.endsWith("/download") }
            shell.under.answerWhere(200, season.toByteArray()) { it.endsWith("/seasons/1") }
        }
        compose.waitForIdle()
        return shell
    }

    private fun arrow(mark: String) = book.getValue("downloads.episode").fill("episode", mark)

    @Test fun `each episode says how long it runs`() {
        open(offered = true)
        for (minutes in listOf(43, 42)) {
            compose.onNodeWithText(book.getValue("title.length.minutes").fill("m", minutes), useUnmergedTree = true).assertExists()
        }
    }

    @Test fun `the arrow keeps that episode and leaves the one playing alone`() {
        val shell = open(offered = true)
        compose.onNodeWithContentDescription(arrow("S1:E2")).performClick()
        compose.waitForIdle()
        val asked = shell.under.acted.single().download
        assertEquals(DownloadOp.DOWNLOAD_OP_ADD, asked.op)
        assertEquals(EpisodeRef.newBuilder().setSeason(1).setEpisode(2).build(), asked.episode)
        assertEquals(emptyList<String>(), shell.under.went)
        assertEquals(null, left)
    }

    @Test fun `no arrow where the title cannot be kept`() {
        open(offered = false)
        compose.onNodeWithContentDescription(arrow("S1:E2")).assertDoesNotExist()
        compose.onNodeWithText("The Stair", substring = true).assertExists()
    }
}
