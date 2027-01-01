package streams.phone

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import androidx.activity.ComponentActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import contract.v1.Episode
import contract.v1.EpisodeRef
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Season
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
import org.robolectric.annotation.GraphicsMode
import streams.ports.Seen
import streams.ports.titleKey
import streams.shared.Back
import streams.shared.Brand
import streams.shared.PlainType
import streams.shared.Speaking
import streams.shared.fill

/** The app's language may read the other way from the phone's own, which is all a new window knows. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w914dp-h411dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class DirectionTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.arabicDigits = false
        Speaking.digits = "latn"
    }

    private val book: Map<String, String> by lazy { readWords("en") }

    private fun rightToLeft(content: @Composable () -> Unit) {
        compose.setContent { CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) { Brand(PlainType, Back) { content() } } }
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

    @Test fun `a story written left to right keeps its full stop at the end on an Arabic episodes panel`() {
        val story = "The hill."
        val arabic = readWords("ar")
        Speaking.digits = arabic.getValue("language.digits")
        val seen = paused(arabic, "ar")
        val shell = Showing(seen)
        rightToLeft { Watch(shell, seen, tv = false) }
        compose.onNodeWithText(arabic.getValue("title.episodes_more"), useUnmergedTree = true).performClick()
        compose.waitForIdle()
        val season = Season.newBuilder().setNumber(1)
            .addEpisodes(Episode.newBuilder().setNumber(1).setName("Low Tide").setRuntimeMin(48).setOverview(story))
            .build()
        compose.runOnIdle { shell.answerWhere(200, season.toByteArray()) { it.endsWith("/seasons/1") } }
        compose.waitForIdle()
        val bounds = compose.onNodeWithText(story, useUnmergedTree = true).getUnclippedBoundsInRoot()
        val density = compose.density.density
        // Compose's GetTextLayoutResult skips resolveDefaults and reports LTR even when the drawn
        // paragraph is RTL, so check the pixels of the dialog window itself.
        lateinit var shot: Bitmap
        compose.runOnIdle {
            val view = (compose.onAllNodes(isRoot()).fetchSemanticsNodes().last().root as ViewRootForTest).view.rootView
            shot = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
            view.draw(Canvas(shot))
        }
        val left = (bounds.left.value * density).toInt().coerceIn(0, shot.width - 1)
        val right = (bounds.right.value * density).toInt().coerceIn(left + 1, shot.width)
        val top = (bounds.top.value * density).toInt().coerceIn(0, shot.height - 1)
        val bottom = (bounds.bottom.value * density).toInt().coerceIn(top + 1, shot.height)
        var minY = bottom
        var maxY = top
        var minX = right
        var maxX = left
        for (y in top until bottom) {
            for (x in left until right) {
                if (AndroidColor.red(shot.getPixel(x, y)) > 40) {
                    if (y < minY) minY = y
                    if (y > maxY) maxY = y
                    if (x < minX) minX = x
                    if (x > maxX) maxX = x
                }
            }
        }
        // 'T' and 'l' reach the upper half of the line; the full stop sits only near the foot.
        val upperBottom = minY + (maxY - minY) / 2
        var upperMinX = right
        var upperMaxX = left
        for (y in minY until upperBottom) {
            for (x in minX..maxX) {
                if (AndroidColor.red(shot.getPixel(x, y)) > 40) {
                    if (x < upperMinX) upperMinX = x
                    if (x > upperMaxX) upperMaxX = x
                }
            }
        }
        assertTrue(
            "the full stop was drawn before the text (minX=$minX upperMinX=$upperMinX upperMaxX=$upperMaxX maxX=$maxX)",
            upperMinX - minX <= 2 && maxX - upperMaxX >= 4,
        )
        // Aligned to the Arabic card's leading (right) edge.
        assertTrue("the story sat on the left edge ($minX..$maxX in $left..$right)", maxX > (left + right) / 2)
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
