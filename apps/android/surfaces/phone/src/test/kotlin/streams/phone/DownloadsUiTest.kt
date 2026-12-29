package streams.phone

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import contract.v1.DownloadGrant
import contract.v1.EpisodeRef
import contract.v1.RouteTarget
import contract.v1.Target
import contract.v1.TitleKey
import streams.ports.titleKey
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
import streams.ports.SavedDownload
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.shared.Brand

/**
 * Offline downloads UI lifecycle on phone:
 * - bundled offlineWords render full UI (Back, Title, Delete, Empty, Error) before server strings load
 * - play action opens saved download and surfaces honest error state when open fails
 * - delete action removes saved download from the profile scope and transitions to empty state
 * - Home BottomBar exposes Downloads cleanly, while Watch is never overlapped by a floating overlay
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xxhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class DownloadsUiTest {
    @get:Rule val compose = createComposeRule()

    private class MemoryDownloads(initial: Map<String, List<SavedDownload>>) : Downloads {
        val byScope = initial.mapValues { it.value.toMutableList() }.toMutableMap()
        val removed = mutableListOf<Pair<String, SavedDownload>>()

        override fun list(scope: String): List<SavedDownload> = byScope[scope]?.toList().orEmpty()
        override fun download(scope: String, grant: DownloadGrant, label: String?): Boolean = false
        override fun ready(scope: String, title: TitleKey, episode: EpisodeRef?): String? = null
        override fun remove(scope: String, title: TitleKey, episode: EpisodeRef?): Boolean {
            val list = byScope[scope] ?: return false
            val found = list.firstOrNull { it.title == title && it.episode == episode } ?: return false
            list.remove(found)
            removed += scope to found
            return true
        }
    }

    private class OfflineShell(
        seen: Seen,
        override val downloads: Downloads,
        private val failOpen: Boolean = false,
    ) : Shell by Showing(seen) {
        val opened = mutableListOf<SavedDownload>()
        val removedFromHost = mutableListOf<SavedDownload>()

        override fun openSavedDownload(item: SavedDownload, onError: () -> Unit) {
            opened += item
            if (failOpen) onError()
        }

        override fun removeSavedDownload(item: SavedDownload, onDone: (Boolean) -> Unit) {
            val s = seen.value
            val fullScope = "${s.server.trimEnd('/')}/${s.sessionScope.orEmpty()}"
            val removed = downloads.remove(fullScope, item.title, item.episode)
            if (removed) removedFromHost += item
            onDone(removed)
        }
    }

    private val offlineBundle = mapOf(
        "downloads.title" to words.getValue("downloads.title"),
        "downloads.empty" to words.getValue("downloads.empty"),
        "downloads.open_error" to words.getValue("downloads.open_error"),
        "common.back" to words.getValue("common.back"),
        "player.delete_download" to words.getValue("player.delete_download"),
        "say.loading" to words.getValue("say.loading"),
    )

    @Test
    fun `downloads screen works cold-start offline with play error, delete, and empty state`() {
        val server = "https://stream.example"
        val scope = "u1/p1"
        val film = SavedDownload(requireNotNull(titleKey("movie:1")), null, "Cold Start Film")
        val otherProfileFilm = SavedDownload(requireNotNull(titleKey("movie:2")), null, "Other Profile Film")
        val store = MemoryDownloads(
            mapOf(
                "$server/$scope" to listOf(film),
                "$server/u1/p2" to listOf(otherProfileFilm),
            ),
        )
        // Server words are EMPTY (cold start offline); only bundled offlineWords are available.
        val seen = Seen(
            server = server,
            active = "p1",
            sessionScope = scope,
            words = emptyMap(),
            offlineWords = offlineBundle,
        )
        val shell = OfflineShell(seen, store, failOpen = true)
        var backed = false
        compose.setContent { Brand { DownloadsScreen(shell, seen) { backed = true } } }
        compose.waitUntil(timeoutMillis = 5_000) {
            compose.onAllNodesWithText("Cold Start Film").fetchSemanticsNodes().isNotEmpty()
        }

        // Only this profile's download is visible (profile scope isolation).
        compose.onNodeWithText("Cold Start Film").assertIsDisplayed()
        assertEquals(0, compose.onAllNodesWithText("Other Profile Film").fetchSemanticsNodes().size)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        // Tapping item attempts playback and surfaces honest offline open error.
        compose.onNodeWithText("Cold Start Film").performClick()
        compose.waitForIdle()
        assertEquals(listOf(film), shell.opened)
        compose.onNodeWithText(words.getValue("downloads.open_error")).assertIsDisplayed()

        // Deleting removes item from scoped store and reveals honest empty state.
        compose.onNodeWithContentDescription(words.getValue("player.delete_download")).performClick()
        compose.waitUntil(timeoutMillis = 5_000) {
            compose.onAllNodesWithText(words.getValue("downloads.empty")).fetchSemanticsNodes().isNotEmpty()
        }
        assertEquals(listOf("$server/$scope" to film), store.removed)
        assertEquals(listOf(film), shell.removedFromHost)
        compose.onNodeWithText(words.getValue("downloads.empty")).assertIsDisplayed()

        // Back button uses bundled offline word and returns cleanly.
        compose.onNodeWithContentDescription(words.getValue("common.back")).performClick()
        assertTrue(backed)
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
        val store = MemoryDownloads(emptyMap())
        thisRun.finish()
        compose.setContent { Root(OfflineShell(watchSeen, store), tv = false) }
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
        val store = MemoryDownloads(emptyMap())
        thisRun.finish()
        compose.setContent { Root(OfflineShell(waitSeen, store), tv = false) }
        compose.waitForIdle()

        compose.onNodeWithText(words.getValue("downloads.title")).assertIsDisplayed().performClick()
        compose.waitUntil(timeoutMillis = 5_000) {
            compose.onAllNodesWithText(words.getValue("downloads.empty")).fetchSemanticsNodes().isNotEmpty()
        }
        compose.onNodeWithText(words.getValue("downloads.empty")).assertIsDisplayed()
    }
}
