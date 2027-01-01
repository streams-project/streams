package streams.phone

import androidx.activity.ComponentActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import contract.v1.EpisodeRef
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.SeasonSummary
import contract.v1.TitleDetail
import org.junit.Assert.assertEquals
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
import streams.shared.fill

/** The app's language may read the other way from the phone's own, which is all a new window knows. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w914dp-h411dp-xhdpi")
class DirectionTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.arabicDigits = false
        Speaking.digits = "latn"
    }

    private val book: Map<String, String> by lazy { readWords("en") }

    private fun rightToLeft(content: @Composable () -> Unit) {
        compose.setContent { CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) { Brand { content() } } }
        compose.waitForIdle()
    }

    @Test fun `a window over an Arabic page reads the way the page does`() {
        var dialog: LayoutDirection? = null
        var popup: LayoutDirection? = null
        rightToLeft {
            PageDialog(onDismissRequest = {}) { dialog = LocalLayoutDirection.current }
            PagePopup { popup = LocalLayoutDirection.current }
        }
        assertEquals(LayoutDirection.Rtl, dialog)
        assertEquals(LayoutDirection.Rtl, popup)
    }

    private fun paused(words: Map<String, String>, language: String): Seen {
        val title = requireNotNull(titleKey("tv:102"))
        return Seen(
            words = words, language = language, rtl = language == "ar", active = "p1", sessionScope = "u1/p1",
            detail = TitleDetail.newBuilder().setTitle(title).setName("Lantern Hill")
                .addSeasons(SeasonSummary.newBuilder().setNumber(1).setEpisodeCount(2)).build(),
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PAUSED).setTitle(title)
                .setEpisode(EpisodeRef.newBuilder().setSeason(1).setEpisode(1)).build(),
            positionMs = 61_250,
            lengthMs = 634_000,
        )
    }

    @Test fun `the player writes episode and speed in the language's own words and digits`() {
        val arabic = readWords("ar")
        Speaking.digits = arabic.getValue("language.digits")
        val seen = paused(arabic, "ar")
        rightToLeft { Watch(Showing(seen), seen, tv = false) }
        val expected = arabic.getValue("title.season.number").fill("n", 1) + " · " + arabic.getValue("title.episode").fill("n", 1)
        compose.onNodeWithText(expected, useUnmergedTree = true).assertExists()
        compose.onNodeWithText("١.٠x", useUnmergedTree = true).assertExists()
    }

    @Test fun `the buttons under the scrub bar stand on one line`() {
        val seen = paused(book, "en")
        compose.setContent { Brand { Watch(Showing(seen), seen, tv = false) } }
        compose.waitForIdle()
        fun middle(key: String) = compose.onNodeWithText(book.getValue(key), useUnmergedTree = true)
            .getUnclippedBoundsInRoot().let { (it.top + it.bottom).value / 2 }
        val first = middle("player.restart")
        for (key in listOf("title.episodes_more", "player.lock", "player.speed", "player.audio_subtitles")) {
            assertEquals(key, first, middle(key), 1f)
        }
    }

    @Test fun `an Arabic player keeps left to right and its episodes read right to left`() {
        val title = requireNotNull(titleKey("tv:102"))
        val series = TitleDetail.newBuilder().setTitle(title).setName("Lantern Hill")
            .addSeasons(SeasonSummary.newBuilder().setNumber(1).setEpisodeCount(2)).build()
        val seen = Seen(
            words = book, language = "ar", rtl = true, active = "p1", sessionScope = "u1/p1", detail = series,
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PAUSED).setTitle(title)
                .setEpisode(EpisodeRef.newBuilder().setSeason(1).setEpisode(1)).build(),
            positionMs = 61_250,
            lengthMs = 634_000,
        )
        val shell = Showing(seen)
        rightToLeft { Watch(shell, seen, tv = false) }
        val back = compose.onNodeWithContentDescription(book.getValue("player.back")).getUnclippedBoundsInRoot()
        assertTrue("the way back moved to the right: $back", back.left < 457.dp)
        compose.onNodeWithText(book.getValue("title.episodes_more"), useUnmergedTree = true).performClick()
        compose.waitForIdle()
        val close = compose.onNodeWithContentDescription(book.getValue("say.close")).getUnclippedBoundsInRoot()
        assertTrue("the episodes read left to right: $close", close.left > 457.dp)
    }
}
