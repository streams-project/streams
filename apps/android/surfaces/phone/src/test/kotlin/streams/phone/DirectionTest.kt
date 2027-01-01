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
