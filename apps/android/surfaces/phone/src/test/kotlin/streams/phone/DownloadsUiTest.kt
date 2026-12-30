package streams.phone

import androidx.compose.runtime.collectAsState
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import contract.v1.DownloadOffer
import contract.v1.DownloadOp
import contract.v1.DownloadState
import contract.v1.DownloadView
import contract.v1.RouteTarget
import contract.v1.Target
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.phone.downloads.DownloadsScreen
import streams.ports.Downloads
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.phone.downloads.stateWords
import streams.shared.Brand

/**
 * Downloads on the phone, over the list the core sends: every state in its words, a series as one
 * row, what a tap and a menu ask for, and the page with no connection, when only the words built
 * into the app are there. The screens never move or delete a file: [Room] throws if one tries.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xxhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class DownloadsUiTest {
    @get:Rule val compose = createComposeRule()

    private class Holding(seen: Seen, private val opens: Boolean = true, val under: Showing = Showing(seen)) : Shell by under {
        override val downloads: Downloads = Room()
        val opened = mutableListOf<String>()
        override fun openDownload(key: String, onError: () -> Unit) {
            opened += key
            if (!opens) onError()
        }
        /** What was asked of the core about downloads: the act and the title's or episode's key. */
        val asked get() = under.acted.filter { it.hasDownload() }.map { it.download }
    }

    /** The words the app is built with, read where the build reads them. */
    private val offlineBundle = words.filterKeys(
        java.io.File("../../../../strings/built-in.txt").readLines().map(String::trim).toSet().also { check("downloads.title" in it) }::contains,
    )

    private val ferry = kept("movie:1", "Night Ferry", DownloadState.DOWNLOAD_STATE_DONE, minutes = 108, bytes = 1_240_000_000, total = 1_240_000_000)
    private val one = kept("tv:2", "Signal Horizon", DownloadState.DOWNLOAD_STATE_DONE, 1 to 1, "First Light", minutes = 44, bytes = 600_000_000, total = 600_000_000)
    private val two = kept("tv:2", "Signal Horizon", DownloadState.DOWNLOAD_STATE_RUNNING, 1 to 2, "Low Water", minutes = 46, bytes = 210_000_000, total = 620_000_000)

    private fun away(vararg items: DownloadView) = Seen(
        server = "https://stream.example", active = "p1", sessionScope = "u1/p1", words = emptyMap(), offlineWords = offlineBundle,
        brand = "Name", downloads = list(*items),
    )

    /** The page without the marks that keep a value's own order inside a line. */
    private fun plain(text: String) = text.replace("\u2068", "").replace("\u2069", "")
    private fun said() = compose.onAllNodes(isRoot()).fetchSemanticsNodes().flatMap(::textsOf).map(::plain)
    private fun textsOf(node: androidx.compose.ui.semantics.SemanticsNode): List<String> =
        node.config.getOrElse(androidx.compose.ui.semantics.SemanticsProperties.Text) { emptyList() }.map { it.text } + node.children.flatMap(::textsOf)

    @Test
    fun `with no connection a whole film plays, and one that cannot is said to`() {
        val shell = Holding(away(ferry), opens = false)
        var backed = false
        compose.setContent { Brand { DownloadsScreen(shell, shell.seen.value, offline = true) { backed = true } } }
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("downloads.offline")).assertIsDisplayed()
        assertTrue("its length and its size are said: ${said()}", said().containsAll(listOf("1h 48m", "1.2 GB")))
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
        compose.onNodeWithText("Night Ferry").performClick()
        compose.waitForIdle()
        assertEquals(listOf(ferry.key), shell.opened)
        compose.onNodeWithText(words.getValue("downloads.open_error")).assertIsDisplayed()
        compose.onNodeWithContentDescription(words.getValue("common.back")).performClick()
        assertTrue(backed)
    }

    @Test
    fun `every state says itself in its own words`() {
        val total = 1_000_000_000L
        val states = mapOf(
            DownloadState.DOWNLOAD_STATE_QUEUED to words.getValue("downloads.queued"),
            DownloadState.DOWNLOAD_STATE_RUNNING to "250 MB of 1 GB",
            DownloadState.DOWNLOAD_STATE_PAUSED to "${words.getValue("player.paused")} · 250 MB of 1 GB",
            DownloadState.DOWNLOAD_STATE_WAITING_WIFI to words.getValue("downloads.waiting_wifi"),
            DownloadState.DOWNLOAD_STATE_WAITING_CONNECTION to words.getValue("downloads.waiting_connection"),
            DownloadState.DOWNLOAD_STATE_NO_ROOM to words.getValue("downloads.no_room"),
            DownloadState.DOWNLOAD_STATE_FAILED to words.getValue("player.download_failed"),
            DownloadState.DOWNLOAD_STATE_EXPIRED to words.getValue("downloads.expired"),
            DownloadState.DOWNLOAD_STATE_DONE to "1 GB",
        )
        assertEquals("a new state needs words", DownloadState.entries.size - 2, states.size)
        states.forEach { (state, want) ->
            assertEquals(want, plain(kept("movie:1", "A", state, bytes = 250_000_000, total = total).stateWords(words)))
        }
        assertEquals("no size is made up while none is known", words.getValue("player.downloading"), kept("movie:1", "A", DownloadState.DOWNLOAD_STATE_RUNNING).stateWords(words))
    }

    @Test
    fun `a series is one row that opens its episodes, and each has its own menu`() {
        val shell = Holding(away(two, ferry, one))
        compose.setContent { Brand { DownloadsScreen(shell, shell.seen.value) {} } }
        compose.waitForIdle()
        assertEquals("a series is not drawn twice", 1, compose.onAllNodesWithText("Signal Horizon").fetchSemanticsNodes().size)
        compose.onNodeWithText("Signal Horizon").performClick()
        compose.waitForIdle()
        val names = said().filter { it.startsWith("1. ") || it.startsWith("2. ") }
        assertEquals(listOf("1. First Light", "2. Low Water"), names)

        compose.onNodeWithText("2. Low Water").performClick()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("downloads.pause")).performClick()
        compose.waitForIdle()
        assertEquals(listOf(DownloadOp.DOWNLOAD_OP_PAUSE to two.episode), shell.asked.map { it.op to it.episode })
        compose.onNodeWithText("1. First Light").performClick()
        assertEquals("a whole one plays at a tap", listOf(one.key), shell.opened)
    }

    @Test
    fun `edit takes away what was picked and nothing else`() {
        val shell = Holding(away(ferry, one, two))
        compose.setContent { Brand { DownloadsScreen(shell, shell.seen.value) {} } }
        compose.waitForIdle()
        compose.onNodeWithContentDescription(words.getValue("profiles.edit")).performClick()
        compose.waitForIdle()
        compose.onNodeWithText("Signal Horizon").performClick()
        compose.waitForIdle()
        assertEquals("nothing goes before it is confirmed", emptyList<Any>(), shell.asked)
        compose.onNodeWithText("${words.getValue("say.delete")} (2)").performClick()
        assertEquals(
            listOf(one.episode, two.episode).map { DownloadOp.DOWNLOAD_OP_REMOVE to it },
            shell.asked.map { it.op to it.episode },
        )
        assertTrue("picking never plays", shell.opened.isEmpty())
    }

    @Test
    fun `a download that disappears while editing no longer counts towards delete`() {
        val seen = away(ferry, one)
        val shell = Holding(seen)
        compose.setContent { Brand { DownloadsScreen(shell, shell.seen.collectAsState().value) {} } }

        compose.onNodeWithContentDescription(words.getValue("profiles.edit")).performClick()
        compose.onNodeWithText("Night Ferry").performClick()
        val delete = words.getValue("say.delete")
        compose.onNodeWithText("$delete (1)").assertIsDisplayed()

        compose.runOnIdle { shell.under.show(seen.copy(downloads = list(one))) }
        compose.onNodeWithText("$delete (1)").assertDoesNotExist()
        compose.onNodeWithText(delete).assertIsNotEnabled()
        assertTrue(shell.asked.isEmpty())
    }

    @Test
    fun `an empty page says what it is for and leads to something to download`() {
        val shell = Holding(homeSeen().copy(active = "p1", sessionScope = "u1/p1", downloads = list()))
        compose.setContent { Brand { DownloadsScreen(shell, shell.seen.value) {} } }
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("downloads.empty")).assertIsDisplayed()
        assertEquals("there is nothing to edit", 0, compose.onAllNodesWithContentDescription(words.getValue("profiles.edit")).fetchSemanticsNodes().size)
        compose.onNodeWithText(words.getValue("downloads.find")).performClick()
        assertEquals(listOf(contract.Address.HOME), shell.under.went)
    }

    @Test
    fun `a title carries a download only when the server offers one`() {
        val seen = homeSeen().copy(
            active = "p1", sessionScope = "u1/p1", downloads = list(), detail = filmDetail,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_TITLE).setTitle(filmDetail.title).build(),
        )
        val shell = Holding(seen)
        val label = words.getValue("player.download")
        compose.setContent { Brand { Title(shell, shell.seen.collectAsState().value) } }
        compose.waitForIdle()
        assertEquals("not before the server answered", 0, compose.onAllNodesWithText(label).fetchSemanticsNodes().size)
        shell.under.answerWhere(200, DownloadOffer.newBuilder().setTotalBytes(5).build().toByteArray()) { it.endsWith("/download") }
        compose.waitForIdle()
        compose.onNodeWithText(label).performClick()
        val ask = shell.asked.single()
        assertEquals(DownloadOp.DOWNLOAD_OP_ADD to filmDetail.title, ask.op to ask.title)
        assertEquals("the list can draw it with no connection", filmDetail.name, ask.card.name)

        shell.under.show(seen.copy(downloads = list(ferry.toBuilder().setTitle(filmDetail.title).build())))
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("player.downloaded")).assertIsDisplayed()
    }

    @Test
    fun `a title the server does not offer has no download`() {
        val seen = homeSeen().copy(
            active = "p1", sessionScope = "u1/p1", downloads = list(), detail = filmDetail,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_TITLE).setTitle(filmDetail.title).build(),
        )
        val shell = Holding(seen)
        compose.setContent { Brand { Title(shell, seen) } }
        compose.waitForIdle()
        shell.under.answerWhere(200, DownloadOffer.getDefaultInstance().toByteArray()) { it.endsWith("/download") }
        compose.waitForIdle()
        assertEquals(0, compose.onAllNodesWithText(words.getValue("player.download")).fetchSemanticsNodes().size)
    }

    @Test
    fun `downloads are an arrow in the home header and never a place on the bar`() {
        val seen = homeSeen().copy(active = "p1", sessionScope = "u1/p1", offlineWords = offlineBundle)
        var opened = false
        compose.setContent { Brand { Home(Showing(seen), seen, openDownloads = { opened = true }) } }
        compose.waitForIdle()

        val bar = phoneBottomBar(Showing(seen), seen, "home").map { it.word }
        assertEquals(listOf(words.getValue("nav.home"), words.getValue("nav.search"), seen.nav.first { it.screen.text == "mine" }.label), bar)
        assertEquals(0, compose.onAllNodesWithText(words.getValue("downloads.title")).fetchSemanticsNodes().size)
        compose.onNodeWithContentDescription(words.getValue("downloads.title")).assertIsDisplayed().performClick()
        assertTrue("the header's arrow should open Downloads", opened)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
    }

    @Test
    fun `watch is not overlapped by floating downloads overlay`() {
        val watchSeen = watchSeen().copy(
            active = "p1",
            sessionScope = "u1/p1",
            offlineWords = offlineBundle,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_WATCH).build(),
        )
        thisRun.finish()
        compose.setContent { Root(Holding(watchSeen), tv = false) }
        compose.waitForIdle()
        assertEquals(
            "Watch must not have a floating Downloads button overlapping player controls",
            0,
            compose.onAllNodesWithText(words.getValue("downloads.title")).fetchSemanticsNodes().size,
        )
    }

    @Test
    fun `cold start waiting screen offers offline downloads pill when signed in`() {
        val waitSeen = Seen(
            server = "https://stream.example",
            active = "p1",
            sessionScope = "u1/p1",
            words = emptyMap(),
            offlineWords = offlineBundle,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_WAIT).build(),
        )
        thisRun.finish()
        compose.setContent { Root(Holding(waitSeen), tv = false) }
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("downloads.title")).assertIsDisplayed().performClick()
        compose.waitUntil(timeoutMillis = 5_000) {
            compose.onAllNodesWithText(words.getValue("downloads.empty")).fetchSemanticsNodes().isNotEmpty()
        }
        compose.onNodeWithText(words.getValue("downloads.empty")).assertIsDisplayed()
    }
}
