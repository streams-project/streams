package streams.phone

import streams.ports.titleKey
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextInput
import coil3.SingletonImageLoader
import coil3.annotation.DelicateCoilApi
import contract.v1.RouteTarget
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.Suggestions
import contract.v1.Target
import contract.v1.Tile
import contract.v1.TitleKey
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.phone.search.SUGGEST_DEBOUNCE_MS
import streams.phone.search.SearchScreen
import streams.phone.search.SearchState
import streams.ports.Seen
import streams.shared.Brand
import streams.shared.titleAddress

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xxhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class SearchTest {
    @get:Rule val compose = createComposeRule()

    private fun searchSeen(): Seen = homeSeen().copy(
        route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_SEARCH).build(),
        screen = null,
    )

    private fun suggestBody(vararg items: String): ByteArray =
        Suggestions.newBuilder().addAllItems(items.toList()).build().toByteArray()

    private fun screenBody(vararg names: String): ByteArray = Screen.newBuilder()
            .setName(ScreenName.SCREEN_NAME_SEARCH)
            .setTtlS(60)
            .addAllSections(listOf(
                Section.newBuilder()
                    .setId("results")
                    .setKind(SectionKind.SECTION_KIND_GRID)
                    .addAllTiles(names.mapIndexed { index, name ->
                        Tile.newBuilder().setName(name).setTitle(requireNotNull(titleKey("movie:${index + 1}"))).build()
                    })
                    .build(),
            ))
            .build().toByteArray()

    private fun recommendedBody(vararg names: String, title: String = words.getValue("search.recommended")): ByteArray = Screen.newBuilder()
        .setName(ScreenName.SCREEN_NAME_SEARCH)
        .setTtlS(60)
        .addSections(
            Section.newBuilder()
                .setId("recommended")
                .setKind(SectionKind.SECTION_KIND_GRID)
                .setTitle(title)
                .addAllTiles(names.mapIndexed { index, name ->
                    Tile.newBuilder().setName(name).setTitle(requireNotNull(titleKey("movie:${index + 1}"))).build()
                })
                .build(),
        )
        .build().toByteArray()

    private fun answerBlankSetup(shell: Showing, vararg recommended: String) {
        shell.answerWhere(200, recommendedBody("Home Offer One", "Home Offer Two")) { it == "/v1/screens/search" }
        shell.answerWhere(200, suggestBody(*recommended)) { it == "/v1/search/suggest?q=" }
    }

    @Test
    fun `blank query loads recommended titles from search screen and never falls back to home`() {
        val seen = searchSeen()
        val shell = Showing(seen)
        val state = SearchState()
        compose.mainClock.autoAdvance = false
        compose.setContent { Brand { SearchScreen(shell, seen, state) } }
        compose.mainClock.advanceTimeByFrame()

        assertTrue("expected /v1/screens/search in ${shell.asks}", "/v1/screens/search" in shell.asks)
        assertFalse("must never borrow /v1/screens/home: ${shell.asks}", "/v1/screens/home" in shell.asks)
        assertTrue("expected /v1/search/suggest?q= in ${shell.asks}", "/v1/search/suggest?q=" in shell.asks)
        answerBlankSetup(shell, "Lantern Hill", "The Long Quiet")
        compose.mainClock.advanceTimeByFrame()

        compose.onNodeWithText(words.getValue("search.recommended")).assertIsDisplayed()
        compose.onNodeWithText("Lantern Hill").assertIsDisplayed()
        compose.onNodeWithText("The Long Quiet").assertIsDisplayed()
        compose.onNodeWithContentDescription("Home Offer One").assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        compose.onNodeWithContentDescription("Home Offer One").performClick()
        assertEquals(listOf(titleAddress(requireNotNull(titleKey("movie:1")))), shell.went)
    }

    @Test
    fun `search screen handles 404 on recommended endpoint without falling back to home`() {
        val seen = searchSeen()
        val shell = Showing(seen)
        val state = SearchState()
        compose.mainClock.autoAdvance = false
        compose.setContent { Brand { SearchScreen(shell, seen, state) } }
        compose.mainClock.advanceTimeByFrame()

        shell.answerWhere(404, ByteArray(0)) { it == "/v1/screens/search" }
        shell.answerWhere(200, suggestBody()) { it == "/v1/search/suggest?q=" }
        compose.mainClock.advanceTimeByFrame()

        assertTrue(state.offered.isEmpty())
        assertFalse("/v1/screens/home" in shell.asks)
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))
    }

    @Test
    fun `typing debounces 200ms and cancels intermediate requests`() {
        val seen = searchSeen()
        val shell = Showing(seen)
        val state = SearchState()
        compose.mainClock.autoAdvance = false
        compose.setContent { Brand { SearchScreen(shell, seen, state) } }
        compose.mainClock.advanceTimeByFrame()
        answerBlankSetup(shell, "Initial Offer")
        compose.mainClock.advanceTimeByFrame()

        compose.onNode(hasSetTextAction()).performTextInput("t")
        compose.mainClock.advanceTimeBy(100)
        compose.onNode(hasSetTextAction()).performTextInput("w")
        compose.mainClock.advanceTimeBy(SUGGEST_DEBOUNCE_MS - 20)

        assertTrue(
            "suggest and search must wait ${SUGGEST_DEBOUNCE_MS}ms before firing: ${shell.asks}",
            shell.asks.none { it.startsWith("/v1/search/suggest?q=t") || it.startsWith("/v1/search?q=t") },
        )

        compose.mainClock.advanceTimeBy(40)
        compose.waitForIdle()
        assertFalse("intermediate 't' must not fire", "/v1/search/suggest?q=t" in shell.asks)
        assertTrue("/v1/search/suggest?q=tw" in shell.asks)
        assertTrue("/v1/search?q=tw" in shell.asks)
    }

    @Test
    fun `stale out-of-order suggest and search responses are dropped`() {
        val seen = searchSeen()
        val shell = Showing(seen)
        val state = SearchState()
        compose.mainClock.autoAdvance = false
        compose.setContent { Brand { SearchScreen(shell, seen, state) } }
        compose.mainClock.advanceTimeByFrame()
        answerBlankSetup(shell, "Initial")
        compose.mainClock.advanceTimeByFrame()

        compose.onNode(hasSetTextAction()).performTextInput("t")
        compose.mainClock.advanceTimeBy(SUGGEST_DEBOUNCE_MS + 20)
        compose.waitForIdle()
        assertTrue("/v1/search/suggest?q=t" in shell.asks)
        assertTrue("/v1/search?q=t" in shell.asks)

        compose.onNode(hasSetTextAction()).performTextInput("w")
        compose.mainClock.advanceTimeBy(SUGGEST_DEBOUNCE_MS + 20)
        compose.waitForIdle()
        assertTrue("/v1/search/suggest?q=tw" in shell.asks)
        assertTrue("/v1/search?q=tw" in shell.asks)

        // Newer "tw" answers first
        shell.answerLatestWhere(200, suggestBody("Twin Film")) { it == "/v1/search/suggest?q=tw" }
        shell.answerLatestWhere(200, screenBody("Twin Film Movie")) { it == "/v1/search?q=tw" }
        compose.waitForIdle()
        assertEquals(listOf("Twin Film"), state.suggestions)
        assertEquals(listOf("Twin Film Movie"), state.results.map { it.name })

        // Older "t" arrives late and must be dropped for both suggest and search
        shell.answerWhere(200, suggestBody("Titanic")) { it == "/v1/search/suggest?q=t" }
        shell.answerWhere(200, screenBody("Titanic Movie")) { it == "/v1/search?q=t" }
        compose.waitForIdle()
        assertEquals(listOf("Twin Film"), state.suggestions)
        assertEquals(listOf("Twin Film Movie"), state.results.map { it.name })
    }

    @Test
    fun `clicking suggestion submits search immediately and clearing restores offered titles`() {
        val seen = searchSeen()
        val shell = Showing(seen)
        val state = SearchState()
        compose.mainClock.autoAdvance = false
        compose.setContent { Brand { SearchScreen(shell, seen, state) } }
        compose.mainClock.advanceTimeByFrame()
        answerBlankSetup(shell, "Initial")
        compose.mainClock.advanceTimeByFrame()

        compose.onNode(hasSetTextAction()).performTextInput("tw")
        compose.mainClock.advanceTimeBy(SUGGEST_DEBOUNCE_MS + 20)
        compose.waitForIdle()
        shell.answerLatestWhere(200, suggestBody("Twin Film", "Twin Peaks")) { it == "/v1/search/suggest?q=tw" }
        shell.answerLatestWhere(200, screenBody("Draft")) { it == "/v1/search?q=tw" }
        compose.waitForIdle()

        shell.asks.clear()
        compose.onNodeWithText("Twin Film").performClick()
        compose.waitForIdle()

        assertFalse(state.suggestionsOpen)
        assertEquals("Twin Film", state.text)
        assertTrue("/v1/search?q=Twin%20Film" in shell.asks)

        compose.mainClock.advanceTimeBy(SUGGEST_DEBOUNCE_MS + 100)
        compose.waitForIdle()
        assertTrue(
            "tapping a suggestion must not re-fire suggest: ${shell.asks}",
            shell.asks.none { it.startsWith("/v1/search/suggest") },
        )

        shell.answerLatestWhere(200, screenBody("Twin Film Feature")) { it == "/v1/search?q=Twin%20Film" }
        compose.mainClock.advanceTimeByFrame()
        compose.waitForIdle()
        compose.onNodeWithContentDescription("Twin Film Feature").assertIsDisplayed()
        compose.onNodeWithContentDescription("Twin Film Feature").performClick()
        assertEquals(listOf(titleAddress(requireNotNull(titleKey("movie:1")))), shell.went)

        // Clear button resets query back to blank, restores home fallback titles, and debounces suggest mix
        shell.asks.clear()
        compose.onNodeWithContentDescription(words.getValue("say.delete")).performClick()
        compose.waitForIdle()
        compose.mainClock.advanceTimeByFrame()
        compose.waitForIdle()
        assertEquals("", state.text)
        assertTrue(state.results.isEmpty())
        compose.onNodeWithContentDescription("Home Offer One").assertIsDisplayed()

        compose.mainClock.advanceTimeBy(SUGGEST_DEBOUNCE_MS + 20)
        compose.waitForIdle()
        assertEquals(listOf("/v1/search/suggest?q="), shell.asks)
    }

    @Test
    fun `empty search results show localized error_not_found and back button navigates back`() {
        val seen = searchSeen()
        val shell = Showing(seen)
        val state = SearchState()
        compose.mainClock.autoAdvance = false
        compose.setContent { Brand { SearchScreen(shell, seen, state) } }
        compose.mainClock.advanceTimeByFrame()
        answerBlankSetup(shell, "Initial")
        compose.mainClock.advanceTimeByFrame()

        compose.onNode(hasSetTextAction()).performTextInput("zzzz")
        compose.onNode(hasSetTextAction()).performImeAction()
        compose.waitForIdle()
        assertTrue("/v1/search?q=zzzz" in shell.asks)

        shell.answerLatestWhere(200, screenBody()) { it == "/v1/search?q=zzzz" }
        compose.mainClock.advanceTimeByFrame()
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("error.not_found")).assertIsDisplayed()
        assertEquals(emptyList<String>(), silentControls(compose.onRoot().fetchSemanticsNode()))

        compose.onNodeWithContentDescription(words.getValue("common.back")).performClick()
        assertEquals(listOf("back"), shell.went)
    }

    @OptIn(DelicateCoilApi::class)
    @Test
    fun `root routes ScreenName SEARCH to SearchScreen`() {
        SingletonImageLoader.reset()
        thisRun.finish()
        val seen = searchSeen()
        val shell = Showing(seen)
        compose.setContent { Root(shell, tv = false) }
        compose.waitForIdle()
        assertTrue("/v1/screens/search" in shell.asks)
        assertTrue("/v1/search/suggest?q=" in shell.asks)
        assertTrue(compose.onAllNodesWithText(words.getValue("nav.search")).fetchSemanticsNodes().isNotEmpty())
    }
}
