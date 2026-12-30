package streams.tv.browse;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import java.util.regex.Matcher;
import org.junit.Test;
import contract.v1.Tile;
import streams.ports.WireKt;
import streams.shared.AddressesKt;
import streams.shared.Ink;
import streams.tv.views.Ref;
import streams.tv.views.Round;

/**
 * Every measured number this port had to carry, read out of the Kotlin and out of the Java and held
 * equal.
 *
 * <h2>Why this shape and not {@code assertEquals(328, STEP)}</h2>
 * {@code src/test/kotlin/streams/tv/NumbersTest.kt}'s own rule, which is the owner's: "a number is
 * never asserted against itself. {@code assertEquals(328, STEP)} passes forever." Its ten tests hold
 * the Kotlin against {@code reference/netflix-on-the-tv.md}'s reference table and against the derivations written
 * beside each number, and they still pass, because the Kotlin they read is still there.
 *
 * What they cannot see is whether the number came across. {@code Sources.kt:18-22} predicted exactly
 * this: "porting this surface to Java and Views will break them. That is intended... Re-pointing
 * each of these at the Java form is how a rewriter states, in the diff, that the number came
 * across." This is that statement, in the form that is honest while both languages are in the tree:
 * each number is read from the Kotlin line it was measured onto and from the Java constant that
 * replaced it, and the two have to agree. Neither side is trusted and neither is copied into this
 * file.
 *
 * So there are three failure modes and all three are wanted: a number edited in the Kotlin and not
 * the Java fails; a number edited in the Java and not the Kotlin fails; and a number deleted from
 * either fails, with a message naming the pattern that stopped matching.
 *
 * When the lead deletes the dead Kotlin, every assertion in this file has to lose its Kotlin half
 * deliberately, in that diff. That is the point.
 *
 * <h2>2026-11-13: the hero's half was lost deliberately, and replaced</h2>
 * {@code browse/HeroCard.kt} was deleted. Its five coordinates, its border stroke and its white
 * share were held here against that file and against nothing else, so the deletion would have left
 * them asserted against literals typed into this file. They are held against
 * {@code apps/apple/Sources/SurfacesTV/browse/HeroCard.swift} now: the other television this
 * project draws, from the same reference, at the same numbers. The two cannot both be edited by
 * accident, which is more than the pair of files inside one port could say.
 *
 * {@code browse/Rows.kt} is still here and is still read below. It has no code caller either, but
 * {@code src/test/java/streams/tv/views/RefLayoutTest.java} reads it by a hard-coded path for four
 * fragments it has not been re-pointed off, so deleting it today would take seven passing tests
 * with it. Its Kotlin halves stay until that file moves.
 */
public class NumbersTest {
    private final String rowsSaid = Source.text(Source.KOTLIN + "/browse/Rows.kt");
    private final String rows = Source.bare(rowsSaid);
    private final String hero = Source.code(Source.APPLE + "/browse/HeroCard.swift");
    private final String bar = Source.code(Source.KOTLIN + "/browse/TopBar.kt");
    private final String browse = Source.code(Source.KOTLIN + "/browse/Browse.kt");
    private final String round = Source.code(Source.KOTLIN + "/app/Round.kt");
    private final String theme = Source.code(Source.SHARED + "/Theme.kt");

    private final String rowsJava = Source.code(Source.JAVA + "/browse/RowsView.java");
    private final String cardsJava = Source.code(Source.JAVA + "/browse/Cards.java");
    private final String heroJava = Source.code(Source.JAVA + "/browse/HeroView.java");
    private final String barJava = Source.code(Source.JAVA + "/browse/BarView.java");
    private final String viewJava = Source.code(Source.JAVA + "/browse/BrowseView.java");
    private final String partsJava = Source.code(Source.JAVA + "/browse/Parts.java");
    private final String roundJava = Source.code(Source.JAVA + "/views/Round.java");
    // The canvas moved to `shared/Scale.java` on 2026-11-13, with the halving it derives (note 251).
    private final String scaleJava = Source.code(Source.SHARED_JAVA + "/Scale.java");

    /** The size a named composable of {@code Rows.kt} draws itself at, as {@code .size(w, h)}. */
    private int[] kotlinSize(String part) {
        Matcher found = Source.theOne(
                "fun " + part + "\\([\\s\\S]*?\\.size\\((\\d+)\\.ref,\\s*(\\d+)\\.ref\\)",
                rows, part + "'s own size in Rows.kt");
        return new int[] {Integer.parseInt(found.group(1)), Integer.parseInt(found.group(2))};
    }

    // --- the three sizes the whole surface rests on ---------------------------------------------

    /**
     * The closed tile is 311 by 504 in both languages. {@code Rows.kt:61} and
     * {@code Cards.java}'s {@code Poster}.
     *
     * A raw Netflix measurement with no derivation, so the Kotlin side of it is pinned to the
     * reference table by {@code NumbersTest.kt}'s first test and this only has to prove the port.
     */
    @Test
    public void the_closed_tile_came_across() {
        int[] said = kotlinSize("Poster");
        assertEquals("the closed tile's width", said[0], Cards.Poster.WIDE);
        assertEquals("the closed tile's height", said[1], Cards.Poster.HIGH);
        assertTrue("and both stay integer literals in the Java, not a computed pair",
                cardsJava.contains("WIDE = " + said[0] + ";")
                        && cardsJava.contains("HIGH = " + said[1] + ";"));
    }

    /** And the card the focused tile opens into is 904 by 508. {@code Rows.kt:88}. */
    @Test
    public void the_open_card_came_across() {
        int[] said = kotlinSize("OpenCard");
        assertEquals("the focused card's width", said[0], Cards.Open.WIDE);
        assertEquals("the focused card's height", said[1], Cards.Open.HIGH);
    }

    /**
     * The page margin is 72 in both, and the Java reaches it through a constant as every Kotlin page
     * does.
     *
     * 72 is a decision and not a measurement -- {@code reference/netflix-on-the-tv.md:23} records the reference's
     * own safe margin as 68 px at 1920 and this project choosing 72 in note 188 -- so what is worth
     * checking is the relationship: no page writes it again, which is what makes it changeable at
     * all. {@code NumbersTest.kt}'s last test scans the Kotlin for a bare margin literal;
     * {@link #no_java_part_writes_the_page_margin_again} does the same for the Java.
     */
    @Test
    public void the_page_margin_came_across() {
        assertEquals(Source.number("const val PAGE_EDGE = (\\d+)", round, "PAGE_EDGE in Round.kt"),
                Round.PAGE_EDGE);
        assertEquals(Source.number("const val SUB_EDGE = (\\d+)", round, "SUB_EDGE in Round.kt"),
                Round.SUB_EDGE);
        assertEquals(72, Round.PAGE_EDGE);
    }

    /**
     * No Java part of this page writes the page margin as a literal either.
     *
     * The Java twin of {@code NumbersTest.kt:246-270}, and the reason that test exists: a margin
     * written out at one call site is a margin that stops following when it changes. The scan looks
     * for the number in a coordinate position, which is what {@code RefLayout.at(} takes, so a 72
     * that is a height or a square would not be caught -- the same exemption the Kotlin scan makes
     * for {@code watch/Moments.kt}'s {@code .height(72.ref)}.
     */
    @Test
    public void no_java_part_writes_the_page_margin_again() {
        StringBuilder written = new StringBuilder();
        for (String name : Source.filesUnder(Source.JAVA + "/browse", ".java")) {
            String text = Source.code(Source.JAVA + "/browse/" + name);
            int at = Source.count("RefLayout\\.at\\(\\s*" + Round.PAGE_EDGE + "\\b", text);
            if (at > 0) {
                written.append(name).append(" x").append(at).append(" ");
            }
        }
        assertEquals("every page margin has to go through the constant", "", written.toString());
    }

    // --- the derivations, which are the ones worth having ---------------------------------------

    /**
     * The pitch is the tile plus the gutter beside it, in both languages.
     *
     * {@code NumbersTest.kt}'s third test: 328 is not a measurement, it is 311 and 17 added up, and
     * a tile resized without the pitch following leaves a row with the wrong gap at every tile.
     */
    @Test
    public void the_tile_pitch_came_across() {
        int said = Source.number("private const val STEP = (\\d+)", rows, "STEP in Rows.kt");
        assertEquals("the pitch", said, RowsView.STEP);
        assertEquals(328, RowsView.STEP);
        assertEquals("and it is still the tile plus the 17 gutter beside it",
                Cards.Poster.WIDE + 17, RowsView.STEP);
    }

    /**
     * The first poster beside the open card clears it by the gutter, and both languages still write
     * the three-part derivation rather than the answer.
     *
     * This is the number {@code NumbersTest.kt}'s rule was written for, in its own words: "The card's
     * width appears twice in that file -- once as the card's size and once inside this sum -- and
     * nothing but this test ties them together. A card widened to 920 with the sum left at 904 would
     * overlap the poster by 16 reference pixels, which looks like a drawing bug and is a
     * transcription one."
     *
     * The gutter here is 19 and not the 17 the closed row steps by. {@code
     * reference/netflix-on-the-tv.md:49} measures 17, and 19 is inside the two px that reference
     * allows, so both are held. What this test guards is that the port did not change it: 19
     * came across as 19. Narrowing it to 17 is a drawing change on a surface nobody ran, and it
     * belongs to whoever owns the television's geometry, not to its port.
     */
    @Test
    public void the_nineteen_gutter_came_across_as_a_derivation() {
        Matcher said = Source.theOne("\\(PAGE_EDGE \\+ (\\d+) \\+ (\\d+)\\)\\.ref", rows,
                "the next poster's x in Rows.kt");
        int card = Integer.parseInt(said.group(1));
        int gutter = Integer.parseInt(said.group(2));
        assertEquals("the Kotlin sum has to use the card's own width", Cards.Open.WIDE, card);
        assertEquals(19, gutter);

        Matcher mine = Source.theOne(
                "AHEAD_X = Round\\.PAGE_EDGE \\+ Cards\\.Open\\.WIDE \\+ (\\d+);", rowsJava,
                "the next poster's x in RowsView.java");
        assertEquals("the Java has to keep the same three-part sum, not the 995 it comes to",
                gutter, Integer.parseInt(mine.group(1)));
        assertEquals(Round.PAGE_EDGE + card + gutter, RowsView.Open.AHEAD_X);
        assertEquals(995, RowsView.Open.AHEAD_X);
    }

    /**
     * The open card's name is the card less its inset on each side, in both languages.
     *
     * {@code NumbersTest.kt}'s seventh test is the exact defect a reviewer caught on 2026-11-11: a
     * stated derivation giving a different number from the one the code used. Three things have to
     * agree on the Kotlin side -- the comment's stated card width, the card's actual size, and the
     * text width against the inset -- and on the Java side the width is written as the subtraction,
     * so there is nothing to disagree with.
     */
    @Test
    public void the_cards_name_width_came_across_as_a_derivation() {
        Matcher text = Source.theOne(
                "\\.padding\\(start = (\\d+)\\.ref, bottom = \\d+\\.ref\\)\\.width\\((\\d+)\\.ref\\)",
                rows, "the name's box in Rows.kt");
        int inset = Integer.parseInt(text.group(1));
        int wide = Integer.parseInt(text.group(2));
        assertEquals("the inset", inset, Cards.Open.INSET);
        assertEquals("the name's width", wide, Cards.Open.NAME_WIDE);
        assertTrue("the Java has to write it as the subtraction and not as 856",
                cardsJava.contains("NAME_WIDE = WIDE - 2 * INSET"));
        assertEquals(Cards.Open.WIDE - 2 * Cards.Open.INSET, Cards.Open.NAME_WIDE);
        assertEquals(856, Cards.Open.NAME_WIDE);
    }

    /**
     * The hero is the page less its two margins, and both languages still write that and not 888.
     *
     * {@code NumbersTest.kt}'s sixth test says why in one sentence: "A rewrite that writes the
     * answer loses the reason, and the next person to change the margin finds the hero does not
     * follow." This is the rewrite, so the sentence is now a check on two files.
     */
    @Test
    public void the_hero_width_came_across_as_a_derivation() {
        assertTrue("the other television has to keep the derivation",
                hero.contains("heroWide = pageWide - 2 * pageEdge"));
        assertTrue("and so does this one, on the page and on the card",
                viewJava.contains("Ref.W - 2 * Round.PAGE_EDGE")
                        && heroJava.contains("Ref.W - 2 * Round.PAGE_EDGE"));
        assertEquals("the canvas is the width Scale.java writes out, which NumbersTest.kt holds "
                        + "against the width the reference measured at",
                Source.number("CANVAS_W = (\\d+);", scaleJava, "the reference canvas in Scale.java"),
                Ref.W);
        assertEquals("and the width the other television lays out on",
                Source.number("let pageWide: CGFloat = (\\d+)",
                        Source.code(Source.APPLE + "/app/Round.swift"), "pageWide in Round.swift"),
                Ref.W);
        assertEquals(1776, Ref.W - 2 * Round.PAGE_EDGE);
        assertEquals("which is the 888 dp it comes to", 888f, Ref.dp(Ref.W - 2 * Round.PAGE_EDGE), 0f);
    }

    // --- every remaining number of note 210 section 6 that belongs to this page ------------------

    /**
     * Top 10 row geometry, derived from {@code 04-top10-row-1920x1080.jpg}: 146 px gutter leaves
     * room for each giant outlined rank numeral tucked 24 px behind its tile's start edge.
     */
    @Test
    public void the_top10_row_geometry_is_derived_from_tile_and_rank_widths() {
        assertEquals(146, RowsView.TOP10_GUTTER);
        assertEquals("Top 10 pitch is closed tile plus Top 10 gutter",
                Cards.Poster.WIDE + RowsView.TOP10_GUTTER, RowsView.TOP10_STEP);
        assertEquals(457, RowsView.TOP10_STEP);
        assertEquals("Rank shift equals rank box width minus tile overlap",
                Cards.Rank.WIDE - Cards.Rank.OVERLAP, RowsView.TOP10_RANK_OFFSET);
        assertEquals(122, RowsView.TOP10_RANK_OFFSET);
        assertEquals("Focused Top 10 card starts at margin plus rank offset",
                Round.PAGE_EDGE + RowsView.TOP10_RANK_OFFSET, RowsView.TOP10_CARD_X);
        assertEquals(194, RowsView.TOP10_CARD_X);
        assertEquals("First closed Top 10 tile clears the open card by the Top 10 gutter",
                RowsView.TOP10_CARD_X + Cards.Open.WIDE + RowsView.TOP10_GUTTER,
                RowsView.Open.TOP10_AHEAD_X);
        assertEquals(1244, RowsView.Open.TOP10_AHEAD_X);
    }

    /** The four row constants beside the pitch. {@code Rows.kt:45-48}. */
    @Test
    public void the_row_constants_came_across() {
        assertEquals(Source.number("private const val AHEAD = (\\d+)", rows, "AHEAD"),
                RowsView.AHEAD);
        assertEquals(Source.number("private const val NEXT_POSTERS = (\\d+)", rows, "NEXT_POSTERS"),
                RowsView.NEXT_POSTERS);
        assertEquals(Source.number("private const val SLIDE_MS = (\\d+)", rows, "SLIDE_MS"),
                RowsView.SLIDE_MS);
        assertEquals(Source.number("private const val FADE_MS = (\\d+)", rows, "FADE_MS"),
                RowsView.FADE_MS);
        assertEquals(5, RowsView.AHEAD);
        assertEquals(6, RowsView.NEXT_POSTERS);
    }

    /**
     * The row's own coordinates: where the posters sit, where the card sits, where the tile the
     * viewer came from peeks in, and where the dim row below goes.
     * {@code Rows.kt:87}, {@code :132}, {@code :137}, {@code :164}, {@code :169}, {@code :173}.
     */
    @Test
    public void the_row_coordinates_came_across() {
        assertEquals(Source.number(
                "fun OpenCard\\([\\s\\S]*?\\.offset\\(PAGE_EDGE\\.ref, (\\d+)\\.ref\\)", rows,
                "the open card's y"), RowsView.Open.CARD_Y);
        Matcher peek = Source.theOne("\\.offset\\(\\((-\\d+)\\)\\.ref, (\\d+)\\.ref\\)", rows,
                "the peeking poster in Rows.kt");
        assertEquals("the tile the viewer came from", Integer.parseInt(peek.group(1)),
                RowsView.Open.BEHIND_X);
        assertEquals("and the band the posters sit in", Integer.parseInt(peek.group(2)),
                RowsView.Open.POSTER_Y);
        assertEquals(-264, RowsView.Open.BEHIND_X);
        assertEquals(202, RowsView.Open.POSTER_Y);
        assertEquals(200, RowsView.Open.CARD_Y);

        Matcher tops = Source.theOne("val top = if \\(high\\) (\\d+) else (\\d+)", rows,
                "the dim row's two tops");
        assertEquals(Integer.parseInt(tops.group(1)), RowsView.Next.HIGH_Y);
        assertEquals(Integer.parseInt(tops.group(2)), RowsView.Next.LOW_Y);
        Matcher names = Source.theOne("\\(if \\(high\\) (\\d+) else (\\d+)\\)\\.ref", rows,
                "the dim row's two name tops");
        assertEquals(Integer.parseInt(names.group(1)), RowsView.Next.HIGH_NAME_Y);
        assertEquals(Integer.parseInt(names.group(2)), RowsView.Next.LOW_NAME_Y);

        assertTrue("the closed row still steps back by one pitch for the tile before",
                rows.contains("(PAGE_EDGE - STEP).ref"));
        assertTrue("and the Java does the same",
                rowsJava.contains("Round.PAGE_EDGE - STEP"));
        assertTrue("and still starts on the margin and steps by the pitch",
                rows.contains("(PAGE_EDGE + index * STEP).ref"));
        assertTrue(rowsJava.contains("Round.PAGE_EDGE + slot * STEP"));
    }

    /**
     * The curve every move on this page uses, with its four control points unchanged.
     *
     * Note 210 section 6's own row: {@code CubicBezierEasing(0.22f, 0.61f, 0.2f, 1f)} becomes
     * {@code new PathInterpolator(0.22f, 0.61f, 0.2f, 1f)}, "the same four control points, exact".
     * Both are a cubic Bezier through (0,0) and (1,1) with those two handles, so this is the one
     * animation number in the port where nothing is approximated -- which is worth a check, because
     * a reader cannot tell a wrong curve from a right one by looking at a screen.
     */
    @Test
    public void the_glide_curve_came_across_exactly() {
        Matcher said = Source.theOne(
                "CubicBezierEasing\\((0\\.\\d+)f, (0\\.\\d+)f, (0\\.\\d+)f, (\\d+)f\\)", rows,
                "the Glide easing in Rows.kt");
        Matcher mine = Source.theOne(
                "new PathInterpolator\\((0\\.\\d+)f, (0\\.\\d+)f, (0\\.\\d+)f, (\\d+)f\\)", rowsJava,
                "the Glide interpolator in RowsView.java");
        for (int point = 1; point <= 4; point++) {
            assertEquals("control point " + point, said.group(point), mine.group(point));
        }
        assertEquals("0.22", said.group(1));
    }

    /**
     * The hero's own coordinates and the three gaps inside it, held against the other television
     * this project draws. {@code apps/apple/Sources/SurfacesTV/browse/HeroCard.swift:16-138}.
     *
     * <h2>Why these moved from the Kotlin to the Swift on 2026-11-13</h2>
     * Until today these five were read out of {@code browse/HeroCard.kt}, which had no code caller
     * and was deleted with this diff. Five numbers with one home left would have had to be asserted
     * against literals written here, which is the {@code assertEquals(328, STEP)} form
     * {@code Sources.kt} calls worthless. They have a second home that is not a dead file: the
     * Apple television draws the same measured screen, from the same reference, at the same
     * numbers. Holding the two televisions together catches what no check inside one port could --
     * a hero moved on Android and left where it was on Apple, or the reverse.
     *
     * None of these five is in {@code reference/netflix-on-the-tv.md}: the capture's hero is
     * 1790 x 772 at y 140-911 and this project's is 1776 x 767 at y 143, which is further from the
     * capture than the 2 px that file allows. The width is a derivation from this project's own
     * 72 px margin ({@link #the_hero_width_came_across_as_a_derivation}); the y, the height and the
     * three gaps are transcriptions that no file in this repository derives. That is recorded here
     * rather than papered over with a reference pin that would not hold.
     */
    @Test
    public void the_hero_coordinates_came_across() {
        assertEquals(Source.number("\\.offset\\(x: pageEdge\\.ref, y: (\\d+)\\.ref\\)", hero,
                "the hero's y in HeroCard.swift"), HeroView.Y);
        assertEquals(Source.number("let heroHigh: CGFloat = (\\d+)", hero, "the hero's height"),
                HeroView.HIGH);
        assertEquals(143, HeroView.Y);
        assertEquals(767, HeroView.HIGH);

        Matcher column = Source.theOne(
                "frame\\(width: (\\d+)\\.ref, alignment: \\.leading\\)\\s*"
                        + "\\.padding\\(\\.leading, (\\d+)\\.ref\\)\\s*"
                        + "\\.padding\\(\\.bottom, (\\d+)\\.ref\\)",
                hero, "the hero's column in HeroCard.swift");
        assertEquals(Integer.parseInt(column.group(1)), HeroView.COLUMN);
        assertEquals(Integer.parseInt(column.group(2)), HeroView.INSET);
        assertEquals(Integer.parseInt(column.group(3)), HeroView.FOOT);
        assertEquals(30, HeroView.INSET);
        assertEquals(34, HeroView.FOOT);
        assertEquals(760, HeroView.COLUMN);
    }

    /** The bar's centre line, the height of its round parts, the face, and the two columns. */
    @Test
    public void the_bar_numbers_came_across() {
        assertEquals(Source.number("private const val BAR_MID = (\\d+)", bar, "BAR_MID"),
                BarView.BAR_MID);
        assertEquals(Source.number("private const val BAR_HIGH = (\\d+)", bar, "BAR_HIGH"),
                BarView.BAR_HIGH);
        assertEquals(Source.number("private const val FACE = (\\d+)", bar, "FACE"), BarView.FACE);
        assertEquals(68, BarView.BAR_MID);
        assertEquals(64, BarView.BAR_HIGH);
        assertEquals(48, BarView.FACE);

        assertEquals(Source.number("\\.offset\\((\\d+)\\.ref, \\(BAR_MID - BAR_HIGH / 2\\)\\.ref\\)\\s*\\.size",
                bar, "search's x"), BarView.SEARCH_X);
        assertEquals(Source.number("Row\\(Modifier\\.offset\\((\\d+)\\.ref", bar, "the tabs' x"),
                BarView.TABS_X);
        assertEquals(Source.number("Spacer\\(Modifier\\.width\\((\\d+)\\.ref\\)\\)", bar,
                "the gap between tabs"), BarView.TAB_GAP);
        assertEquals(539, BarView.SEARCH_X);
        assertEquals(609, BarView.TABS_X);
        assertEquals(8, BarView.TAB_GAP);

        assertEquals("six tabs fit the bar",
                Source.number("\\.take\\((\\d+)\\)", bar, "how many tabs fit"), BarView.TABS);
        assertTrue("and a genre is not one of them",
                bar.contains("it.screen.text != \"genre\""));
        assertEquals("genre", BarView.NOT_A_TAB);

        assertTrue("the mark still sits a margin and a bar height in from the far edge",
                bar.contains("(1920 - PAGE_EDGE - BAR_HIGH).ref"));
        assertTrue(barJava.contains("Ref.W - Round.PAGE_EDGE - BAR_HIGH"));
    }

    /** The bar's two negative places. {@code TopBar.kt:31} and {@code :34}. */
    @Test
    public void the_two_negative_bar_places_came_across() {
        assertEquals(Source.number("const val SEARCH_TAB = (-\\d+)", bar, "SEARCH_TAB"),
                Feed.SEARCH_TAB);
        assertEquals(Source.number("const val WHO_TAB = (-\\d+)", bar, "WHO_TAB"), Feed.WHO_TAB);
        assertEquals(-2, Feed.SEARCH_TAB);
        assertEquals(-3, Feed.WHO_TAB);
    }

    /**
     * The third negative place, the bell, has exactly one home and no Kotlin twin.
     *
     * The Compose bar never had a bell, so unlike the two above there is nothing to hold this
     * against. Asserted in both directions, as {@link #the_rise_and_the_reach_have_exactly_one_home}
     * does and for the same reason: if somebody adds a Kotlin copy there are two homes and this
     * fails; if somebody deletes the Java constant the literal is gone and this fails.
     *
     * <p>And the thing that makes it more than bookkeeping: it must not collide with a tab, and it
     * must not be a place {@code tab < tabs - 1} can walk onto from the right. Both are asserted.
     */
    @Test
    public void the_bell_place_has_exactly_one_home() {
        assertTrue("the Java holds the bell's place as a literal",
                Source.code(Source.JAVA + "/browse/Feed.java").contains("BELL_TAB = -4;"));
        assertFalse("and the Kotlin bar must not grow a second copy of it",
                bar.contains("BELL_TAB"));
        assertEquals(-4, Feed.BELL_TAB);
        assertTrue("it is not a tab number", Feed.BELL_TAB < 0);
        assertTrue("and it is not either of the two places on the left either",
                Feed.BELL_TAB != Feed.SEARCH_TAB && Feed.BELL_TAB != Feed.WHO_TAB);
    }

    /**
     * The bell's geometry is derived from the bar's own numbers and invents none.
     *
     * The mark's place is the far edge less a page margin and a bar height; the bell is the round
     * part before it, and the distance between two round parts of this bar is already measured as
     * {@link BarView#TAB_GAP}. So three of the four numbers below are arithmetic over numbers that
     * already had a home, and the fourth -- the glyph -- is the size this bar already draws the
     * search glass at.
     */
    @Test
    public void the_bells_geometry_is_derived_and_not_invented() {
        assertEquals("the bell stands a round part and a tab gap in from the mark",
                Ref.W - Round.PAGE_EDGE - BarView.BAR_HIGH - BarView.TAB_GAP - BarView.BAR_HIGH,
                BarView.BELL_X);
        assertEquals(1712, BarView.BELL_X);
        assertTrue("and it clears the last tab", BarView.BELL_X > BarView.TABS_X);
        assertTrue("the glyph in the bell is the size of the search glass",
                barJava.contains("BAR_HIGH - 34) / 2") && BarView.GLYPH == 34);
        assertEquals("the count plate is half a round part high", BarView.BAR_HIGH / 2,
                BarView.COUNT_HIGH);
        assertEquals("the bar writes in one size", Source.number("fontSize = (\\d+)\\.refType", bar,
                "a tab's label size"), BarView.TAB_TYPE);
        assertEquals(26, BarView.TAB_TYPE);
    }

    /**
     * The row rise and the read-ahead reach, which are the three numbers this port left with one
     * home instead of two.
     *
     * {@code RISE = 810}, {@code RISE_MS = 320} and {@code REACH = 2} were {@code Browse.kt:42-43}
     * and {@code :53}. Converting that file removed the Compose {@code AnimatedContent} they drove,
     * so unlike every other number in this test there is no Kotlin left to hold them against. Their
     * Kotlin home is gone, not their value: {@code BrowseView.RISE}, {@code BrowseView.RISE_MS} and
     * {@code Place.REACH} carry them with the citation and the derivation.
     *
     * So this asserts the end state note 210 wants for every one of these numbers -- exactly one
     * home -- in both directions. If somebody re-adds a Kotlin copy, there are two homes and this
     * fails; if somebody deletes the Java constant, the literal is gone and this fails. It is the
     * weakest test in this file and it is the honest one, and the report names these three as the
     * numbers whose cross-check was spent.
     */
    @Test
    public void the_rise_and_the_reach_have_exactly_one_home() {
        assertTrue("the Java holds the rise as a literal",
                viewJava.contains("RISE = 810;") && viewJava.contains("RISE_MS = 320;"));
        assertTrue("and the reach",
                Source.code(Source.JAVA + "/browse/Place.java").contains("REACH = 2;"));
        assertEquals(810, BrowseView.RISE);
        assertEquals(320, BrowseView.RISE_MS);
        assertEquals(2, Place.REACH);
        assertEquals("and the Kotlin must not hold a second copy of any of the three", "",
                (browse.contains("RISE") ? "RISE " : "")
                        + (browse.contains("RISE_MS") ? "RISE_MS " : "")
                        + (browse.contains("const val REACH") ? "REACH " : ""));
    }

    /** The brand's corner scale on a television. {@code Round.kt:18}. */
    @Test
    public void the_corner_scale_came_across() {
        Matcher said = Source.theOne("private const val TV_SCALE = (\\d\\.\\d)f", round, "TV_SCALE");
        assertEquals(Float.parseFloat(said.group(1)), Round.TV_SCALE, 0f);
        assertEquals(1.5f, Round.TV_SCALE, 0f);
        assertTrue("the Java rounds it the same way the Kotlin does",
                round.contains("(brand * TV_SCALE).roundToInt()")
                        && roundJava.contains("Math.round(brand * TV_SCALE)"));
        assertEquals("and the roles are still derived from the field and not restated",
                Round.FIELD / 2, Round.CHIP);
        assertEquals(Round.FIELD * 2 / 3, Round.KEY);
    }

    /**
     * Every brand colour a television screen draws is the colour {@code brand.json} gives for that
     * role, and the Compose value beside it reads the same role.
     *
     * Until 2026-11-12 this test held two copies of each colour together -- the Compose literal in
     * {@code Theme.kt} against the ARGB literal in {@link Ink} -- because a Compose {@code Color} is
     * a {@code @JvmInline value class} Java cannot name, so the Views surface restated all six.
     * {@code shared/build.gradle.kts:30-40} now writes them into {@code BuildConfig}, which both
     * languages read, so there is one copy and nothing for a test to hold against a second one.
     * What is worth holding is the end of the chain against its start: {@link Ink}'s constants are
     * {@code const val}s inlined by the Kotlin compiler, so reading one here reads what the
     * generator wrote, and asserting it against {@code brand.json} proves the whole path
     * (brand file, gradle, {@code BuildConfig}, {@code Colour}, {@code Ink}) carried the value.
     *
     * Three failure modes, all wanted: a colour edited in {@code brand.json} that does not reach the
     * screens fails; a literal pasted back into either language fails (the last two assertions);
     * and a role renamed on one side only fails, naming the role.
     */
    @Test
    public void the_brand_colours_are_the_brand_file_colours() {
        assertEquals("background", brandColour("background"), Ink.BACK);
        assertEquals("surface", brandColour("surface"), Ink.PLATE);
        assertEquals("raised", brandColour("raised"), Ink.RAISED);
        assertEquals("muted", brandColour("muted"), Ink.MUTED);
        assertEquals("accent", brandColour("accent"), Ink.ACCENT);
        assertEquals("join", brandColour("join"), Ink.JOIN);
        assertEquals("Back is the page's colour on the Compose side too", "BACKGROUND", role("Back"));
        assertEquals("SURFACE", role("Plate"));
        assertEquals("RAISED", role("Raised"));
        assertEquals("MUTED", role("Muted"));
        assertEquals("ACCENT", role("Accent"));
        assertEquals("JOIN", role("Join"));
        assertEquals("no colour in Theme.kt is a literal", 0, Source.count("Color\\(0x", theme));
        assertEquals("and none in Ink.java is either", 0,
                Source.count("= 0x[0-9A-Fa-f]{8};", Source.code(Source.SHARED_JAVA + "/Ink.java")));
    }

    /**
     * One colour of {@code brand.json} {@code colors}, as the ARGB integer a drawable takes.
     *
     * The three forms {@code launcher/src/brand.rs:69-72} accepts are all read here, so a brand file
     * that writes {@code #fff} or {@code #rrggbbaa} is checked and not failed over its spelling.
     * This is the one place in the test that does what the generator does, which is what makes the
     * assertion a check and not a copy.
     */
    private int brandColour(String name) {
        Matcher said = Source.theOne("\"" + name + "\": \"#([0-9A-Fa-f]{3,8})\"",
                Source.text("brand.json"), name + " in brand.json");
        String hex = said.group(1);
        if (hex.length() == 3) {
            StringBuilder wide = new StringBuilder();
            for (char one : hex.toCharArray()) {
                wide.append(one).append(one);
            }
            hex = wide.toString();
        }
        assertTrue(name + " is not a colour: #" + hex, hex.length() == 6 || hex.length() == 8);
        if (hex.length() == 8) {
            hex = hex.substring(6) + hex.substring(0, 6);
            return (int) Long.parseLong(hex, 16);
        }
        return 0xFF000000 | (int) Long.parseLong(hex, 16);
    }

    /** The brand role a Compose colour of {@code Theme.kt} reads, through the generated object. */
    private String role(String name) {
        return Source.theOne("val " + name + " = Color\\(Colour\\.([A-Z_]+)\\)", theme,
                name + " in Theme.kt").group(1);
    }

    /**
     * White and black at a share of their strength, as hundredths, read the same by both
     * televisions.
     *
     * The stroke and the share were read out of {@code browse/HeroCard.kt} until 2026-11-13 and are
     * read out of the Apple television's hero now, for the reason
     * {@link #the_hero_coordinates_came_across} states. Swift writes the share as an opacity and
     * Java as hundredths of full strength, so the two forms are not a copy of one another and the
     * arithmetic between them is what the rest of this test checks.
     */
    @Test
    public void a_share_of_a_colour_is_the_share_the_kotlin_asks_for() {
        Matcher edge = Source.theOne(
                "stroke\\(\\.white\\.opacity\\(0\\.(\\d+)\\), lineWidth: (\\d+)\\.ref\\)",
                hero, "the hero's border in HeroCard.swift");
        assertTrue("the Java draws the hero plate behind the art",
                heroJava.contains("setBackground(Round.plate(context, Round.PANEL, Ink.PLATE))"));
        assertTrue("the Java asks for the same stroke and the same share on the foreground",
                heroJava.contains("setForeground(Round.edged(context, Round.PANEL, Color.TRANSPARENT, "
                        + edge.group(2) + ", Ink.white(" + edge.group(1) + ")))"));
        assertEquals("and a share in hundredths is that share of full strength",
                Math.round(255 * 0.28f), Ink.white(28) >>> 24);
        assertEquals(255, Ink.white(100) >>> 24);
        assertEquals(0, Ink.white(0) >>> 24);
        assertEquals("white is white at every share", 0xFFFFFF, Ink.white(40) & 0xFFFFFF);
        assertEquals("and black is black", 0, Ink.black(40) & 0xFFFFFF);
        assertEquals("a dimmed colour keeps its own colour and loses its strength",
                Ink.MUTED & 0xFFFFFF, Ink.dim(Ink.MUTED, 50) & 0xFFFFFF);
        assertEquals(128, Ink.dim(Ink.MUTED, 50) >>> 24);
    }

    @Test
    public void the_series_test_came_across() {
        Tile series = Tile.newBuilder().setTitle(WireKt.titleKey("tv:9")).build();
        Tile film = Tile.newBuilder().setTitle(WireKt.titleKey("movie:9")).build();
        Feed.Card seriesCard = new Feed.Card(WireKt.getText(series.getTitle()), "", "", "", null);
        Feed.Card filmCard = new Feed.Card(WireKt.getText(film.getTitle()), "", "", "", null);
        assertTrue(seriesCard.series());
        assertFalse(filmCard.series());
        assertEquals(AddressesKt.isSeries(series), seriesCard.series());
        assertEquals(AddressesKt.isSeries(film), filmCard.series());
    }

    // --- the parts duplicated from tv/parts, held to their originals -----------------------------

    /**
     * The three numbers of a badge, the two of a facts dot, and the four of a pill, held against
     * {@code tv/parts/}.
     *
     * {@link Parts} duplicates four composables that belong to wave 2's package T4, because a
     * composable cannot be a child of a {@code ViewGroup} and the hero needs its buttons before T4
     * lands. This is what makes the duplication safe until then: a badge or a pill resized in one
     * place and not the other fails here, and when T4 lands this test is what tells it which numbers
     * it has to carry.
     */
    @Test
    public void the_borrowed_parts_kept_their_numbers() {
        String badge = Source.code(Source.KOTLIN + "/parts/Badge.kt");
        String facts = Source.code(Source.KOTLIN + "/parts/Facts.kt");
        String pill = Source.code(Source.KOTLIN + "/parts/Pill.kt");

        int gap = Source.number("spacedBy\\((\\d+)\\.ref\\)", badge, "a badge's gap");
        assertTrue("a badge row still spaces its badges by " + gap,
                partsJava.contains("spot.leftMargin = Ref.px(context, " + gap + ");"));
        Matcher chip = Source.theOne(
                "padding\\(horizontal = (\\d+)\\.ref, vertical = (\\d+)\\.ref\\)", badge,
                "a badge's padding");
        assertTrue("a badge still pads " + chip.group(1) + " and " + chip.group(2),
                partsJava.contains("Ref.px(context, " + chip.group(1) + "), Ref.px(context, "
                        + chip.group(2) + "), Ref.px(context, " + chip.group(1) + "),"));
        int badgeType = Source.number("fontSize = (\\d+)\\.refType", badge, "a badge's size");
        assertTrue("a badge's words are still " + badgeType + " reference pixels",
                partsJava.contains("chip = Type.line(context, " + badgeType + ", Type.BOLD"));

        int factType = Source.number("fontSize = (\\d+)\\.refType", facts, "a fact's size");
        assertTrue("and a fact's are still " + factType,
                partsJava.contains("fact = Type.line(context, " + factType + ", Type.BOLD"));

        Matcher dot = Source.theOne(
                "padding\\(horizontal = (\\d+)\\.ref\\)\\.size\\((\\d+)\\.ref\\)", facts,
                "the dot between two facts");
        assertTrue("the dot is still " + dot.group(2) + " across",
                partsJava.contains("Ref.px(context, " + dot.group(2) + "), Ref.px(context, "
                        + dot.group(2) + ")"));
        assertTrue("and still " + dot.group(1) + " from each fact",
                partsJava.contains("leftMargin = Ref.px(context, " + dot.group(1) + ")")
                        && partsJava.contains("rightMargin = Ref.px(context, " + dot.group(1) + ")"));

        Matcher shape = Source.theOne(
                "height\\((\\d+)\\.ref\\)\\.background\\(back, CircleShape\\)\\.padding\\(horizontal = (\\d+)\\.ref\\)",
                pill, "a pill's height and padding");
        assertTrue("a pill is still " + shape.group(1) + " high",
                partsJava.contains("Round.pill(getContext(), " + shape.group(1) + ","));
        assertTrue("and still pads " + shape.group(2),
                partsJava.contains("setPadding(Ref.px(context, " + shape.group(2) + "), 0,"));
    }
}
