package streams.tv

import androidx.compose.ui.test.junit4.createComposeRule
import contract.v1.TitleDetail
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import streams.ports.Seen
import streams.ports.titleKey
import streams.shared.detailOf
import streams.shared.rememberDetails

/** What a page has read of a title is one profile's: whether it is in their list, and how far they are. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class DetailsTest {
    @get:Rule val compose = createComposeRule()

    @Test
    fun `what one profile read of a title is not shown to the next`() {
        val title = requireNotNull(titleKey("movie:7"))
        val shell = Watching(Seen(sessionScope = "u1/p1"))
        var shown: TitleDetail? = null
        // The page stays on screen through the switch, as Home does.
        compose.setContent { shown = detailOf(shell, rememberDetails(), title).value }
        compose.mainClock.advanceTimeBy(300)
        val theirs = TitleDetail.newBuilder().setTitle(title).setInList(true).build()
        shell.answer(200, theirs.toByteArray())
        compose.waitForIdle()
        assertEquals(theirs, shown)

        shell.show(Seen(sessionScope = "u1/p2"))
        compose.waitForIdle()
        assertNull(shown)
        compose.mainClock.advanceTimeBy(300)
        compose.waitForIdle()
        assertEquals("the next profile reads its own", 2, shell.asks.size)
    }
}
