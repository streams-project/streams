package streams.phone

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import contract.v1.HelpArticle
import contract.v1.HelpBlock
import contract.v1.HelpBlockKind
import contract.v1.HelpGroup
import contract.v1.HelpHome
import contract.v1.HelpLine
import contract.v1.HelpLink
import contract.v1.HelpResults
import contract.v1.HelpRun
import contract.v1.HelpSection
import contract.v1.HelpTopic
import contract.v1.Notifications
import contract.v1.RouteTarget
import contract.v1.ScreenName
import contract.v1.Target
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.phone.help.HelpScreen
import streams.phone.help.linked
import streams.phone.notifications.NotificationsScreen
import streams.shared.Brand

/** The help's search and its folded parts, and the notices' days and the ways their read can end. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class HelpAndNoticesTest {
    @get:Rule val compose = createAndroidComposeRule<androidx.activity.ComponentActivity>()

    private fun word(key: String) = words.getValue(key)
    private fun link(slug: String, title: String) = HelpLink.newBuilder().setSlug(slug).setTitle(title)
    private fun line(text: String) = HelpLine.newBuilder().addRuns(HelpRun.newBuilder().setText(text))

    private fun help(): Showing {
        val seen = homeSeen().copy(
            language = "en",
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_HELP).build(),
        )
        val shell = Showing(seen)
        compose.setContent { Brand { HelpScreen(shell, seen) } }
        compose.runOnIdle {
            val home = HelpHome.newBuilder().addTopics(
                HelpTopic.newBuilder().setId("t").setTitle("Watching").addGroups(
                    HelpGroup.newBuilder().setId("g").addArticles(link("words", "Subtitles and audio")).addArticles(link("start", "How to watch")),
                ),
            )
            shell.answerWhere(200, home.build().toByteArray()) { it.startsWith("/v1/help?") }
        }
        compose.waitForIdle()
        return shell
    }

    @Test
    fun `the search asks once for the whole word and shows only what it found`() {
        val shell = help()
        compose.mainClock.autoAdvance = false
        val field = compose.onNode(hasSetTextAction())
        for (letter in listOf("s", "u", "b")) {
            field.performTextInput(letter)
            compose.mainClock.advanceTimeBy(100)
        }
        assertTrue("asked before the typing stopped: ${shell.asks}", shell.asks.none { "/search" in it })
        compose.mainClock.advanceTimeBy(400)
        compose.mainClock.autoAdvance = true
        compose.waitForIdle()
        assertEquals(listOf("/v1/help/search?q=sub&lang=en"), shell.asks.filter { "/search" in it })
        compose.runOnIdle {
            shell.answerWhere(200, HelpResults.newBuilder().addArticles(link("words", "Subtitles and audio")).build().toByteArray()) { "/search" in it }
        }
        compose.waitForIdle()
        compose.onNodeWithText("Subtitles and audio").assertIsDisplayed()
        compose.onNodeWithText("How to watch").assertDoesNotExist()

        compose.onNodeWithContentDescription(word("say.close")).performClick()
        compose.waitForIdle()
        compose.onNodeWithText("How to watch").assertIsDisplayed()
    }

    @Test
    fun `a folded part opens and closes on its name, and an answer that failed can be asked for again`() {
        val shell = help()
        compose.onNodeWithText("How to watch").performClick()
        compose.runOnIdle { shell.answerWhere(503, ByteArray(0)) { "/articles/start" in it } }
        compose.waitForIdle()
        compose.onNodeWithText(word("say.try_again")).performClick()
        compose.runOnIdle {
            val article = HelpArticle.newBuilder().setSlug("start").setTitle("How to watch").addSections(
                HelpSection.newBuilder().setTitle("If it does not start").setFolded(true).addBlocks(
                    HelpBlock.newBuilder().setKind(HelpBlockKind.HELP_BLOCK_KIND_PARAGRAPH).addLines(line("Close it and open it again.")),
                ),
            )
            shell.answerWhere(200, article.build().toByteArray()) { "/articles/start" in it }
        }
        compose.waitForIdle()
        compose.onNodeWithText("Close it and open it again.").assertDoesNotExist()
        compose.onNodeWithText("If it does not start").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Close it and open it again.").assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithText("If it does not start").performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Close it and open it again.").assertDoesNotExist()
    }

    @Test
    fun `only a web address or a mailbox is a way out of the app`() {
        fun ways(link: String) = linked(HelpLine.newBuilder().addRuns(HelpRun.newBuilder().setText("here").setLink(link)).build())
            .let { it.getLinkAnnotations(0, it.length).size }
        assertEquals(1, ways("https://example.com/a"))
        assertEquals(1, ways("mailto:help@example.com"))
        for (inside in listOf("", "/help/other", "javascript:alert(1)", "file:///etc/hosts", "http://example.com")) assertEquals(inside, 0, ways(inside))
    }

    @Test
    fun `a day that has been is said in full with its year`() {
        assertEquals("29 December 2026", dayInFull("2026-12-29", "en"))
        assertEquals("29 December 2026", dayInFull("2026-12-29", ""))
        assertEquals("29. Dezember 2026", dayInFull("2026-12-29", "de"))
        assertEquals("2026年12月29日", dayInFull("2026-12-29", "ja"))
        for (bad in listOf(null, "", "2026", "2026-13-40", "soon")) assertEquals("$bad", "", dayInFull(bad, "en"))
    }

    private fun notices(): Showing {
        val shell = Showing(noticesSeen())
        compose.setContent { Brand { NotificationsScreen(shell, noticesSeen()) } }
        compose.waitForIdle()
        return shell
    }

    @Test
    fun `a notice says its day in full`() {
        val shell = notices()
        compose.runOnIdle { shell.answer(200, noticesBody()) }
        compose.waitForIdle()
        compose.onNodeWithText("12 November 2026", substring = true).assertIsDisplayed()
    }

    @Test
    fun `notices that could not be read say so and are asked for again`() {
        val shell = notices()
        compose.runOnIdle { shell.answer(500, ByteArray(0)) }
        compose.waitForIdle()
        compose.onNodeWithText(together(word("problem-failed"))).assertIsDisplayed()
        compose.onNodeWithText(word("problem.retry")).performClick()
        compose.runOnIdle { shell.answer(0, ByteArray(0)) }
        compose.waitForIdle()
        compose.onNodeWithText(word("problem.offline")).assertIsDisplayed()
        compose.onNodeWithText(word("problem.retry")).performClick()
        compose.runOnIdle { shell.answer(200, Notifications.getDefaultInstance().toByteArray()) }
        compose.waitForIdle()
        compose.onNodeWithText(word("notifications.empty")).assertIsDisplayed()
        assertEquals(3, shell.asks.size)
    }
}
