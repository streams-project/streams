package streams.tv.browse;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import streams.shared.AgeInk;
import streams.shared.ThemeKt;
import streams.shared.Words;

/**
 * What a page of rows draws, flattened out of the contract into plain Java.
 *
 * Kotlin supplies the view data from the current published state. {@link Place} and
 * {@code RowMemory} retain remote focus across arrivals by row ID and title.
 *
 * Every string here is either a title's name from the catalogue, which is already in the viewer's
 * language, or a word the Kotlin seam read out of {@code seen.words}. Nothing in this file is
 * written in English, which is the rule {@code platform/tools/check_strings.py} enforces and
 * {@code Words.java} explains.
 */
public final class Feed {
    /** Where the top bar's focus goes to the left of the first tab. {@code tv/browse/TopBar.kt:31}. */
    public static final int SEARCH_TAB = -2;

    /** And to the left of search. {@code tv/browse/TopBar.kt:34}. */
    public static final int WHO_TAB = -3;

    /**
     * Where the bar's focus goes to the <em>right</em> of the last tab: the bell.
     *
     * <h2>Why it is here and not in {@code TopBar.kt}, unlike the two above</h2>
     * The two above are transcriptions and {@code NumbersTest} holds each against the Kotlin line
     * it came from. This one has no Kotlin line: the Compose bar never had a bell, so this is its
     * only home, and {@code NumbersTest} asserts that in both directions the way it does for
     * {@code BrowseView.RISE} and {@link Place#REACH}.
     *
     * <h2>Why the bell sits at the end of the bar</h2>
     * The phone's bell is at the trailing end of its header
     * ({@code phone/browse/Header.kt:99-112}), and so is the browser's. This bar's trailing end is
     * the brand's mark, so the bell takes the place beside it. Putting it between the face and
     * search was rejected: it would move search and the tabs, which are transcribed coordinates
     * ({@link BarView#SEARCH_X}, {@link BarView#TABS_X}) and are not this pass's to move.
     *
     * <p>Negative like the other two because it is not a tab, and -4 and not 3 because a place past
     * the last tab would collide with a real tab on a bar that gained one. {@link Place#press}
     * answers it before {@code tab < tabs - 1}, which -4 also satisfies.
     */
    public static final int BELL_TAB = -4;

    /** One tab of the bar. */
    public static final class Tab {
        /** The name the server sent with it, so it is never written in the code. */
        public final String label;

        /** The screen it opens, for {@code shell.go}. Read through the seam. */
        public final String screen;

        public Tab(String label, String screen) {
            this.label = label == null ? "" : label;
            this.screen = screen == null ? "" : screen;
        }
    }

    /** Who is watching, for the face at the left of the bar. */
    public static final class Who {
        public final String name;

        /** The picture, already made absolute against the server, or empty for the letter. */
        public final String picture;

        /** True for a child's profile, which changes the plate behind the letter. */
        public final boolean kids;

        public Who(String name, String picture, boolean kids) {
            this.name = name == null ? "" : name;
            this.picture = picture == null ? "" : picture;
            this.kids = kids;
        }
    }

    /** One title in a row. */
    public static final class Card {
        /**
         * The title's key as a plain string, which is what {@code RowMemory} keeps a row's place
         * under and what the seam turns back into an address when the viewer chooses.
         */
        public final String key;

        /** The title's own name, from the catalogue. */
        public final String name;

        /** The picture for a tall place: {@code tall(tile.images)}, {@code shared/Art.kt:22}. */
        public final String tall;

        /** And for a wide one: {@code wide(tile.images)}, {@code shared/Art.kt:19}. */
        public final String wide;

        /** The title's name drawn as a picture, for an open card or hero, or empty. */
        public final String logo;

        /**
         * What the badges on this tile say, already translated and counted by the seam.
         * {@code parts/Badge.kt:23-30} is where the two kinds become words.
         */
        public final String[] badges;

        /** Whole percent watched (0-100), or 0 when not in progress. */
        public final int percent;

        /** Resume season number when in progress on a series, or 0. */
        public final int season;

        /** Resume episode number when in progress on a series, or 0. */
        public final int episode;

        public Card(String key, String name, String tall, String wide, String[] badges) {
            this(key, name, tall, wide, "", badges, 0, 0, 0);
        }

        public Card(String key, String name, String tall, String wide, String logo,
                String[] badges, int percent, int season, int episode) {
            this.key = key == null ? "" : key;
            this.name = name == null ? "" : name;
            this.tall = tall == null ? "" : tall;
            this.wide = wide == null ? "" : wide;
            this.logo = logo == null ? "" : logo;
            this.badges = badges == null ? new String[0] : badges;
            this.percent = Math.max(0, Math.min(100, percent));
            this.season = Math.max(0, season);
            this.episode = Math.max(0, episode);
        }

        /**
         * True for a series, which is what decides whether the hero's Play opens the title's page
         * or starts playing ({@code tv/browse/Browse.kt:227}).
         *
         * The test is the one at {@code shared/Addresses.kt:17}, {@code title.value.startsWith("tv:")},
         * and it is a wire prefix rather than a word, so it is the same four characters in every
         * language. It is answered here and not by the seam so that the whole of what a key does --
         * including what OK chooses -- is one pure Java state machine with a unit test, which is
         * note 210's own mitigation for the largest risk in this programme. {@code NumbersTest} holds
         * this prefix against that line.
         */
        public boolean series() {
            return key.startsWith("tv:");
        }
    }

    /** One row of titles. */
    public static final class Row {
        /** The visual kind of row, mapped from the contract's {@code SectionKind}. */
        public enum Kind {
            STANDARD,
            RANKED,
            CONTINUE
        }

        /** The section's own id, which is the key a row's place is kept under. */
        public final String id;

        /** The row's name, from the server. */
        public final String title;

        public final Kind kind;

        public final List<Card> cards;

        public Row(String id, String title, List<Card> cards) {
            this(id, title, Kind.STANDARD, cards);
        }

        public Row(String id, String title, Kind kind, List<Card> cards) {
            this.id = id == null ? "" : id;
            this.title = title == null ? "" : title;
            this.kind = kind == null ? Kind.STANDARD : kind;
            this.cards = cards == null ? Collections.<Card>emptyList() : cards;
        }

        public boolean isRanked() {
            return kind == Kind.RANKED;
        }

        public boolean isContinue() {
            return kind == Kind.CONTINUE;
        }

        /** The title keys of this row, in the order it draws them, for {@code RowMemory}. */
        public String[] keys() {
            String[] keys = new String[cards.size()];
            for (int at = 0; at < keys.length; at++) {
                keys[at] = cards.get(at).key;
            }
            return keys;
        }

        /** The card at a place, or null past the end. */
        public Card at(int index) {
            return index >= 0 && index < cards.size() ? cards.get(index) : null;
        }
    }

    /**
     * What is known about the title the remote is on: the line of facts and the story.
     *
     * Built by the seam because both halves need the words and the plural rules
     * ({@code shared/Theme.kt:131}), and note 210 section 3's reason for not re-writing the CLDR
     * table in Java holds for the facts line too: one statement of one rule.
     */
    public static final class Story {
        /** Genre, year, length, in that order on every screen. {@code parts/Facts.kt}. */
        public final String[] facts;

        /** The title's own description. */
        public final String overview;

        /** The title's name drawn as a picture, for the hero, or empty. */
        public final String logo;

        /** What the age mark after the facts says, or empty for a title with none. */
        public final String age;

        /** The colours of its rank. */
        public final AgeInk ageInk;

        public Story(String[] facts, String overview, String logo) {
            this(facts, overview, logo, "", null);
        }

        public Story(String[] facts, String overview, String logo, String age, AgeInk ageInk) {
            this.facts = facts == null ? new String[0] : facts;
            this.overview = overview == null ? "" : overview;
            this.logo = logo == null ? "" : logo;
            this.age = age == null || ageInk == null ? "" : age;
            this.ageInk = ageInk;
        }

        /** True when there is a line of facts to draw at all. */
        boolean hasLine() {
            return facts.length > 0 || !age.isEmpty();
        }

        /**
         * True when another story draws the same line. The mark counts: two titles of one genre,
         * year and length can still be rated apart.
         */
        boolean sameLine(Story other) {
            return other != null && Arrays.equals(facts, other.facts) && age.equals(other.age)
                    && ageInk == other.ageInk;
        }
    }

    /** Nothing known yet: what a page draws before its first answer. */
    public static final Feed NOTHING =
            new Feed(new ArrayList<Tab>(), -1, null, "", new ArrayList<Row>(), null, "", 0);

    public final List<Tab> tabs;

    /** Which tab this page is, or -1 when the page is not one of them. */
    public final int active;

    public final Who who;

    /** Where the pictures come from, for the face and the mark. */
    public final String server;

    public final List<Row> rows;

    /** The title the top of the page opens with, or null for a page with no hero of its own. */
    public final Card hero;

    /**
     * What a page with nothing at all says, already read from the words: {@code games.soon} or
     * {@code mine.empty} ({@code tv/browse/Browse.kt:291}). Empty when the page has rows.
     */
    public final String empty;

    /**
     * How many notices are waiting, for the bell.
     *
     * The server's own number, read off {@code seen.unreadNotifications}, which
     * {@code core/Host.kt:278-283} fills from {@code GET /v1/notifications/count}. Never counted
     * here and never counted from the feed the notifications screen holds: that screen holds one
     * page of the feed and would under-report every count past its first page, and a bar that
     * disagreed with the page it opens is worse than a bar with no number on it.
     */
    public final int unread;

    public Feed(List<Tab> tabs, int active, Who who, String server, List<Row> rows, Card hero,
            String empty, int unread) {
        this.tabs = tabs == null ? Collections.<Tab>emptyList() : tabs;
        this.active = active;
        this.who = who;
        this.server = server == null ? "" : server;
        this.rows = rows == null ? Collections.<Row>emptyList() : rows;
        this.hero = hero;
        this.empty = empty == null ? "" : empty;
        this.unread = Math.max(0, unread);
    }

    /**
     * What the bell says: how many notices are waiting, or the screen's own name when none are.
     *
     * The same two keys, in the same order, as every other bell this project has:
     * {@code phone/browse/Header.kt:101-105}, {@code SurfacesPhone/browse/Header.swift} and
     * {@code web/src/surfaces/notifications.rs}'s {@code bell_says}. Both keys are in all eighteen
     * languages; neither is new. {@code say.notifications_unread} had no television caller on
     * either family until this, which is the one thing a bell is for -- the count is drawn on it,
     * so a person who cannot see it has nowhere else to get it.
     *
     * <p>Filled through {@code shared/Theme.kt:66}'s {@code fill}, which wraps the number in the
     * bidirectional isolates and writes it in the language's own digits, and not by
     * {@code String.replace}: a Western numeral dropped into an Arabic sentence comes out in the
     * wrong place on screen. {@code reminder/Ask.comingWords} calls the same function for the same
     * reason.
     *
     * <p>A run that has not read its language yet holds neither key and says nothing, which is
     * {@link Words#of}'s rule: never English, never the key.
     *
     * <p>Static, and the count passed in rather than read off {@code this}, because the bar draws
     * this reading from two places that arrive at different moments -- the words when a run reads
     * its language, the count and the focus on every answer -- and the second of them has no feed
     * in hand. {@code BarView.words} is that place, and it is the same split search already has.
     */
    public static String bellSays(Words words, int unread) {
        if (unread <= 0) {
            return words.of("notifications.title");
        }
        String said = words.of("say.notifications_unread");
        return said.isEmpty() ? words.of("notifications.title") : ThemeKt.fill(said, "n", unread);
    }

    /** The row at a place, or null past the end. {@code rows.getOrNull(index)}. */
    public Row row(int index) {
        return index >= 0 && index < rows.size() ? rows.get(index) : null;
    }

    /** The last row's place, or -1 for a page with no rows. {@code rows.lastIndex}. */
    public int lastRow() {
        return rows.size() - 1;
    }

    /** The tab at a place, or null, which is what the bar's three negative places need. */
    public Tab tab(int index) {
        return index >= 0 && index < tabs.size() ? tabs.get(index) : null;
    }
}
