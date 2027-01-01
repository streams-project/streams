package streams.phone

import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.performSemanticsAction
import contract.v1.GateView
import contract.v1.Profile
import contract.v1.RouteTarget
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.Target
import contract.v1.View
import org.junit.Assert.assertFalse
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.Seen
import streams.ports.after
import streams.ports.titleKey

/** Who is watching, asked again after time away: over whatever is up, and no way round it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h891dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class IdlePickerTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private val book by lazy { readWords("en") }
    private val who get() = book.getValue("profiles.choose.phone")

    private fun person(id: String, name: String, pin: Boolean = false) =
        Profile.newBuilder().setId(id).setName(name).setHasPin(pin).build()

    private fun at(target: Target) = Seen(
        words = book,
        language = "en",
        server = "https://example.test",
        active = "p1",
        sessionScope = "u1/p1",
        profiles = listOf(person("p1", "Ada"), person("p2", "Bo", pin = true)),
        route = RouteTarget.newBuilder().setTarget(target).setTitle(requireNotNull(titleKey("movie:7"))).build(),
        screen = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_HOME).addSections(
            Section.newBuilder().setId("one").setTitle("Picked for Ada").setKind(SectionKind.SECTION_KIND_ROW)
                .addTiles(tile(7, "North Road")),
        ).build(),
    )

    private fun words(node: SemanticsNode): List<String> =
        node.config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text } +
            node.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty() + node.children.flatMap(::words)

    private fun said(): List<String> {
        compose.waitForIdle()
        return compose.onAllNodes(isRoot()).fetchSemanticsNodes().flatMap(::words)
    }

    private fun Showing.hear(view: View.Builder) {
        show(seen.value.after(view.build()))
        compose.waitForIdle()
    }

    private fun gate(ask: Boolean) = View.newBuilder().setGate(GateView.newBuilder().setAsk(ask))

    private fun shown(seen: Seen): Showing {
        val shell = Showing(seen)
        thisRun.finish()
        // The picker's pictures turn for as long as it is up, so the clock is turned by hand.
        compose.mainClock.autoAdvance = false
        compose.setContent { Root(shell, tv = false) }
        compose.mainClock.advanceTimeBy(500)
        return shell
    }

    private fun turn() {
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(500)
        compose.waitForIdle()
    }

    private fun pickerUp(): Boolean { turn(); return said().any { it == who } }

    @Test
    fun `the picker stands in place of the page until it is answered`() {
        val shell = shown(at(Target.TARGET_HOME))
        assertTrue("the page is up first: ${said()}", said().any { "Picked for Ada" in it })

        shell.hear(gate(true))
        assertTrue("${said()}", pickerUp())
        assertTrue(said().any { "Ada" in it } && said().any { "Bo" in it })
        assertFalse("the page is still there to be read", said().any { "Picked for Ada" in it || "North Road" in it })

        // A later word of the core that says nothing of it, and a page that comes meanwhile.
        shell.hear(View.newBuilder())
        assertTrue(pickerUp())

        shell.hear(gate(false))
        turn()
        assertFalse(said().any { it == who })
        assertTrue("the page that was up is back", said().any { "Picked for Ada" in it })
    }

    @Test
    fun `back does not get past it to a title or a film`() {
        for (target in listOf(Target.TARGET_TITLE, Target.TARGET_WATCH)) {
            if (!::held.isInitialized) held = shown(at(target)) else held.show(at(target))
            turn()
            compose.waitForIdle()
            assertTrue("$target goes back", compose.activity.onBackPressedDispatcher.hasEnabledCallbacks())
            held.hear(gate(true))
            turn()
            compose.waitForIdle()
            assertTrue("$target", pickerUp())
            assertFalse("$target: a page below still hears Back", compose.activity.onBackPressedDispatcher.hasEnabledCallbacks())
            assertEquals(emptyList<String>(), held.went)
            held.hear(gate(false))
        }
    }

    private lateinit var held: Showing

    @Test
    fun `a PIN that was being typed is dropped when it asks`() {
        val shell = shown(at(Target.TARGET_PROFILES))
        compose.onNode(hasClickAction() and hasAnyDescendant(hasText("Bo")), useUnmergedTree = true).performSemanticsAction(SemanticsActions.OnClick)
        turn()
        assertTrue("the PIN is asked for: ${said()}", compose.activity.onBackPressedDispatcher.hasEnabledCallbacks())
        shell.hear(gate(true))
        assertTrue(pickerUp())
        assertFalse("the PIN sheet is still open", compose.activity.onBackPressedDispatcher.hasEnabledCallbacks())
    }
}
