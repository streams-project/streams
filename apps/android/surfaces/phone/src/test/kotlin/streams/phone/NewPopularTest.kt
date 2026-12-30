package streams.phone

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isSelected
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import contract.v1.CalendarDay
import contract.v1.EpisodeRef
import contract.v1.Resume
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.Tile
import contract.v1.TitleDetail
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import streams.ports.Seen
import streams.ports.titleKey
import streams.shared.Brand

/** The New & Popular page: one list, and the pill of the section in view. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w411dp-h914dp-xxhdpi")
class NewPopularTest {
    @Test fun releaseDatesUseCalendarMonthsAndRejectImpossibleDays() {
        val today = java.time.LocalDate.of(2026, 3, 31)
        assertEquals("28 February", formatGateDate("2027-02-28", "en", today))
        assertEquals("1 March 2027", formatGateDate("2027-03-01", "en", today))
        assertEquals("", formatGateDate("2027-02-29", "en", today))
        assertEquals("", formatGateDate("bad", "en", today))
    }

    @get:Rule val compose = createComposeRule()

    private fun section(id: String, titles: IntRange, kind: SectionKind = SectionKind.SECTION_KIND_ROW) = Section.newBuilder()
        .setId(id).setKind(kind).setTitle("Section $id")
        .addAllTiles(titles.map { Tile.newBuilder().setTitle(requireNotNull(titleKey("movie:$it"))).setName("Film $it").build() })
        .build()

    private val sections = listOf(
        section("coming-week", 1..3),
        section("watching", 4..6),
        section("chart", 7..7, SectionKind.SECTION_KIND_RANKED),
    )

    @Test
    fun `the page is one list, and only the first section goes without its name`() {
        val lines = newLines(sections, 1)
        assertEquals(
            listOf("1", "2", "3", "watching", "4", "5", "6", "chart", "7"),
            lines.map { if (it is NewLine.Cards) it.tiles.single().title.id.toString() else it.section.id },
        )
        assertEquals("two a line on a tablet, never one of each section", listOf(2, 1), newLines(sections.take(1), 2).map { (it as NewLine.Cards).tiles.size })
    }

    @Test
    fun `a title twice in a section is drawn once`() {
        val twice = sections[0].toBuilder().addTiles(sections[0].getTiles(0)).build()
        assertEquals(3, newLines(listOf(twice), 1).size)
    }

    @Test
    fun `the pill lit is the one of the topmost line, or the last at the end of the list`() {
        val lines = newLines(sections, 1)
        assertEquals("coming-week", litSection(lines, 0, atEnd = false))
        assertEquals("coming-week", litSection(lines, 2, atEnd = false))
        assertEquals("watching", litSection(lines, 3, atEnd = false))
        assertEquals("watching", litSection(lines, 6, atEnd = false))
        assertEquals("chart", litSection(lines, 6, atEnd = true))
        assertEquals(null, litSection(emptyList(), 0, atEnd = false))
    }

    @Test
    fun `each section's picture comes from what it is and not from its words`() {
        assertEquals(listOf(PillArt.CALENDAR, PillArt.SPARK, PillArt.FLAME), sections.map(PillArt::of))
        assertEquals(PillArt.CALENDAR, PillArt.of(section("worth-the-wait", 1..1)))
    }

    private fun show(sections: List<Section> = this.sections): Showing {
        val shell = Showing(
            Seen(
                words = words, language = "en",
                screen = Screen.newBuilder().setName(ScreenName.SCREEN_NAME_NEW).addAllSections(sections).build(),
            ),
        )
        compose.setContent { Brand { NewPopularScreen(shell, shell.seen.value) } }
        compose.waitForIdle()
        return shell
    }

    private fun pill(id: String) = compose.onNode(hasText("Section $id") and hasClickAction())

    @Test
    fun `the page opens on its first pill, follows the viewer and stays on a tapped one`() {
        show()
        pill("coming-week").assertIsSelected()
        pill("watching").performClick()
        compose.waitForIdle()
        pill("watching").assertIsSelected()
        // The last section is too short to reach the top, and is still the one that was asked for.
        pill("chart").performClick()
        compose.waitForIdle()
        pill("chart").assertIsSelected()
        pill("coming-week").performClick()
        compose.waitForIdle()
        pill("coming-week").assertIsSelected()
        // Moved by hand, every pill is lit in its turn.
        val lit = mutableListOf("Section coming-week")
        repeat(24) {
            compose.onAllNodes(hasScrollToIndexAction()).onLast().performTouchInput { swipeUp(startY = height * 0.6f, endY = height * 0.4f, durationMillis = 400) }
            compose.waitForIdle()
            lit += compose.onAllNodes(isSelected()).fetchSemanticsNodes().single().config[SemanticsProperties.Text].single().text
        }
        assertEquals(sections.map { it.title }, lit.distinct())
    }

    @Test
    fun `a title still to come never offers Play, not even before its details are here`() {
        val shell = show()
        compose.onNodeWithText(words.getValue("common.play")).assertDoesNotExist()
        compose.mainClock.advanceTimeBy(300)
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("common.play")).assertDoesNotExist()
        compose.runOnIdle {
            shell.answerWhere(
                200,
                TitleDetail.newBuilder().setTitle(sections[0].getTiles(0).title).setName("Film 1")
                    .setAvailableFrom(CalendarDay.newBuilder().setYmd(20270112)).build().toByteArray(),
            ) { it == "/v1/titles/movie/1" }
        }
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("remind.me")).assertExists()
        compose.onNodeWithText(words.getValue("common.play")).assertDoesNotExist()
        compose.onNodeWithText("12 January", substring = true).assertExists()
    }

    @Test
    fun `Play on a series goes on from where the viewer was`() {
        val series = requireNotNull(titleKey("tv:9"))
        val row = Section.newBuilder().setId("popular").setTitle("Section popular")
            .addTiles(Tile.newBuilder().setTitle(series).setName("Series 9")).build()
        val shell = show(listOf(row))
        compose.mainClock.advanceTimeBy(300)
        compose.waitForIdle()
        val left = Resume.newBuilder().setPositionS(60)
            .setEpisode(EpisodeRef.newBuilder().setSeason(2).setEpisode(5)).build()
        compose.runOnIdle {
            shell.answerWhere(
                200,
                TitleDetail.newBuilder().setTitle(series).setName("Series 9").setResume(left).build().toByteArray(),
            ) { it == "/v1/titles/tv/9" }
        }
        compose.waitForIdle()
        compose.onNodeWithText(words.getValue("common.play")).performClick()
        assertEquals(listOf("/watch/tv/9/2/5"), shell.went)
    }
}
