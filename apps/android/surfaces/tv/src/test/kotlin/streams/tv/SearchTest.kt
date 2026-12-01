package streams.tv

import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.NativeKeyEvent
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyPress
import contract.NavItem
import contract.Screen
import contract.ScreenName
import contract.Section
import contract.SectionKind
import contract.Suggestions
import contract.Tile
import contract.TitleKey
import contract.contractJson
import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.Seen

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class SearchTest {
    @get:Rule val compose = createComposeRule()

    private val book: Map<String, String> by lazy {
        Json.parseToJsonElement(File(repoRoot(), "strings/en.json").readText()).jsonObject
            .mapValues { (_, word) -> word.jsonPrimitive.content }
    }

    private fun baseSeen() = Seen(
        words = book,
        language = "en",
        server = "https://example.test",
        nav = listOf(NavItem(id = "n-home", label = book.getValue("nav.home"), screen = ScreenName.HOME)),
    )

    private fun suggestJson(vararg items: String): String =
        contractJson.encodeToString(Suggestions.serializer(), Suggestions(items = items.toList()))

    private fun screenJson(vararg names: String): String = contractJson.encodeToString(
        Screen.serializer(),
        Screen(
            name = ScreenName.SEARCH,
            ttlS = 60,
            sections = listOf(
                Section(
                    id = "results",
                    kind = SectionKind.GRID,
                    tiles = names.mapIndexed { index, name ->
                        Tile(name = name, title = TitleKey("movie:${index + 1}"))
                    },
                ),
            ),
        ),
    )

    private fun press(code: Int) {
        compose.onRoot().performKeyPress(KeyEvent(NativeKeyEvent(android.view.KeyEvent.ACTION_DOWN, code)))
        compose.waitForIdle()
    }

    private fun setQuery(state: SearchState, next: String) {
        Snapshot.withMutableSnapshot { state.text = next }
        compose.waitForIdle()
    }

    private fun answerBlankSetup(shell: Watching, vararg recommended: String) {
        shell.answerWhere(200, screenJson("Home Offer")) { it == "/v1/screens/home" }
        shell.answerWhere(200, suggestJson(*recommended)) { it == "/v1/search/suggest?q=" }
    }

    @Test
    fun `blank query requests recommended mix from suggest endpoint and displays items`() {
        val seen = baseSeen()
        val shell = Watching(seen)
        val state = SearchState()
        compose.mainClock.autoAdvance = false
        compose.setContent { Search(shell, seen, state) }
        compose.mainClock.advanceTimeByFrame()

        assertTrue(
            "expected initial /v1/search/suggest?q= ask, got ${shell.asks}",
            "/v1/search/suggest?q=" in shell.asks,
        )
        answerBlankSetup(shell, "Lantern Hill", "The Long Quiet")
        compose.mainClock.advanceTimeByFrame()

        assertTrue(state.suggestionsOpen)
        assertEquals(listOf("Lantern Hill", "The Long Quiet"), state.suggestions)
        compose.onNodeWithText("Lantern Hill").assertIsDisplayed()
        compose.onNodeWithText("The Long Quiet").assertIsDisplayed()
    }

    @Test
    fun `query change debounces 350 ms and cancels intermediate typing`() {
        val seen = baseSeen()
        val shell = Watching(seen)
        val state = SearchState()
        compose.mainClock.autoAdvance = false
        compose.setContent { Search(shell, seen, state) }
        compose.mainClock.advanceTimeByFrame()
        answerBlankSetup(shell, "Initial Offer")
        compose.mainClock.advanceTimeByFrame()

        setQuery(state, "t")
        compose.mainClock.advanceTimeBy(150)
        setQuery(state, "tw")
        compose.mainClock.advanceTimeBy(340)

        assertTrue(
            "suggest must wait 350 ms settle before firing; asks=${shell.asks}",
            shell.asks.none { it.startsWith("/v1/search/suggest?q=t") },
        )

        compose.mainClock.advanceTimeBy(20)
        compose.waitForIdle()
        assertFalse("intermediate 't' must be cancelled", "/v1/search/suggest?q=t" in shell.asks)
        assertTrue("expected settled 'tw' suggest ask in ${shell.asks}", "/v1/search/suggest?q=tw" in shell.asks)
        assertTrue("expected settled 'tw' search ask in ${shell.asks}", "/v1/search?q=tw" in shell.asks)
    }

    @Test
    fun `stale generation responses are dropped when out of order or dismissed`() {
        val seen = baseSeen()
        val shell = Watching(seen)
        val state = SearchState()
        compose.mainClock.autoAdvance = false
        compose.setContent { Search(shell, seen, state) }
        compose.mainClock.advanceTimeByFrame()
        answerBlankSetup(shell, "Initial")
        compose.mainClock.advanceTimeByFrame()

        // Fire request for "t"
        setQuery(state, "t")
        compose.mainClock.advanceTimeBy(360)
        compose.waitForIdle()
        assertTrue("/v1/search/suggest?q=t" in shell.asks)

        // Before "t" responds, user advances to "tw" and settles
        setQuery(state, "tw")
        compose.mainClock.advanceTimeBy(360)
        compose.waitForIdle()
        assertTrue("/v1/search/suggest?q=tw" in shell.asks)

        // Newer "tw" answers first
        shell.answerLatestWhere(200, suggestJson("Twin Film")) { it == "/v1/search/suggest?q=tw" }
        compose.waitForIdle()
        assertEquals(listOf("Twin Film"), state.suggestions)
        assertTrue(state.suggestionsOpen)

        // Older "t" arrives late and must be dropped
        shell.answerWhere(200, suggestJson("Toy Story", "Titanic")) { it == "/v1/search/suggest?q=t" }
        compose.waitForIdle()
        assertEquals(listOf("Twin Film"), state.suggestions)

        // Start a newer "twi" request, dismiss suggestions before it answers, then deliver it late
        setQuery(state, "twi")
        compose.mainClock.advanceTimeBy(360)
        compose.waitForIdle()
        assertTrue("/v1/search/suggest?q=twi" in shell.asks)

        Snapshot.withMutableSnapshot { state.zone = Zone.SUGGESTIONS }
        compose.waitForIdle()
        press(android.view.KeyEvent.KEYCODE_BACK)
        assertFalse(state.suggestionsOpen)

        shell.answerLatestWhere(200, suggestJson("Twilight")) { it == "/v1/search/suggest?q=twi" }
        compose.waitForIdle()
        assertFalse(
            "dismissed suggestions must stay closed when stale response lands",
            state.suggestionsOpen,
        )
        assertEquals(listOf("Twin Film"), state.suggestions)
    }

    @Test
    fun `clearing query back to blank debounces and requests recommended mix`() {
        val seen = baseSeen()
        val shell = Watching(seen)
        val state = SearchState()
        compose.mainClock.autoAdvance = false
        compose.setContent { Search(shell, seen, state) }
        compose.mainClock.advanceTimeByFrame()
        answerBlankSetup(shell, "Initial")
        compose.mainClock.advanceTimeByFrame()

        setQuery(state, "tw")
        compose.mainClock.advanceTimeBy(360)
        compose.waitForIdle()
        shell.answerLatestWhere(200, suggestJson("Twin Film")) { it == "/v1/search/suggest?q=tw" }
        shell.answerLatestWhere(200, screenJson("Twin Film")) { it == "/v1/search?q=tw" }
        compose.waitForIdle()
        assertEquals(1, state.results.size)

        shell.asks.clear()
        setQuery(state, "")
        compose.mainClock.advanceTimeBy(300)
        compose.waitForIdle()
        assertTrue(state.results.isEmpty())
        assertTrue("blank query after clear must debounce 350ms: ${shell.asks}", shell.asks.isEmpty())

        compose.mainClock.advanceTimeBy(60)
        compose.waitForIdle()
        assertEquals(listOf("/v1/search/suggest?q="), shell.asks)
        shell.answerWhere(200, suggestJson("Recommended Mix")) { it == "/v1/search/suggest?q=" }
        compose.waitForIdle()
        assertEquals(listOf("Recommended Mix"), state.suggestions)
    }

    @Test
    fun `clicking or selecting a suggestion submits search without reopening suggestions`() {
        val seen = baseSeen()
        val shell = Watching(seen)
        val state = SearchState()
        compose.mainClock.autoAdvance = false
        compose.setContent { Search(shell, seen, state) }
        compose.mainClock.advanceTimeByFrame()
        answerBlankSetup(shell, "Initial")
        compose.mainClock.advanceTimeByFrame()

        setQuery(state, "tw")
        compose.mainClock.advanceTimeBy(360)
        compose.waitForIdle()
        shell.answerLatestWhere(200, suggestJson("Twin Film", "Twin Peaks")) { it == "/v1/search/suggest?q=tw" }
        compose.waitForIdle()

        // Click suggestion directly
        shell.asks.clear()
        compose.onNodeWithText("Twin Film").performClick()
        compose.waitForIdle()

        assertFalse(state.suggestionsOpen)
        assertEquals("Twin Film", state.text)
        assertTrue(
            "expected immediate /v1/search?q=Twin%20Film ask, got ${shell.asks}",
            "/v1/search?q=Twin%20Film" in shell.asks,
        )

        // Waiting past 350 ms must not reopen suggestions for the submitted text
        compose.mainClock.advanceTimeBy(400)
        compose.waitForIdle()
        assertTrue(
            "selecting suggestion must not trigger a follow-up suggest call: ${shell.asks}",
            shell.asks.none { it.startsWith("/v1/search/suggest") },
        )

        shell.answerLatestWhere(200, screenJson("Twin Film Result")) { it == "/v1/search?q=Twin%20Film" }
        compose.waitForIdle()
        assertEquals(listOf("Twin Film Result"), state.results.map { it.name })
        assertTrue(compose.onAllNodesWithText("Twin Film").fetchSemanticsNodes().isNotEmpty())
    }

    @Test
    fun `dpad navigation reaches suggestions and OK activates highlighted suggestion`() {
        val seen = baseSeen()
        val shell = Watching(seen)
        val state = SearchState()
        compose.mainClock.autoAdvance = false
        compose.setContent { Search(shell, seen, state) }
        compose.mainClock.advanceTimeByFrame()
        answerBlankSetup(shell, "First Pick", "Second Pick")
        compose.mainClock.advanceTimeByFrame()

        // From LetterPlace(1, 0), move across to column 6 then Right into suggestions
        repeat(6) { press(android.view.KeyEvent.KEYCODE_DPAD_RIGHT) }
        press(android.view.KeyEvent.KEYCODE_DPAD_RIGHT)
        assertEquals(Zone.SUGGESTIONS, state.zone)
        assertEquals(0, state.suggestion)

        press(android.view.KeyEvent.KEYCODE_DPAD_RIGHT)
        assertEquals(1, state.suggestion)

        shell.asks.clear()
        press(android.view.KeyEvent.KEYCODE_DPAD_CENTER)
        compose.mainClock.advanceTimeByFrame()

        assertFalse(state.suggestionsOpen)
        assertEquals("Second Pick", state.text)
        assertTrue("/v1/search?q=Second%20Pick" in shell.asks)
        shell.answerLatestWhere(200, screenJson("Second Pick Movie")) { it == "/v1/search?q=Second%20Pick" }
        compose.mainClock.advanceTimeByFrame()
        assertEquals(Zone.RESULTS, state.zone)
        assertEquals(listOf("Second Pick Movie"), state.results.map { it.name })
    }
}
