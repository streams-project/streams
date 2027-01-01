package streams.tv.browse;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;

/**
 * The pictures one more press of the remote would show.
 *
 * A row's pictures used to be asked for when the remote reached it: 13 of them for the first press
 * down, which took 0.4 s on a fast line and 2.6 s on a slow one (emulator, 2027-01-01). Asked for one
 * press early they are there when it comes. One press and no more, so that what is read and never
 * seen is at most one row.
 */
public final class Ahead {
    /** One picture, at the size the part that will draw it asks for, in reference pixels. */
    public static final class Wanted {
        public final String url;
        public final int wide;
        public final int high;

        Wanted(String url, int wide, int high) {
            this.url = url;
            this.wide = wide;
            this.high = high;
        }
    }

    private final LinkedHashMap<String, Wanted> wanted = new LinkedHashMap<>();

    private Ahead() {
    }

    /** The row a press down opens, or -1 when there is none below. */
    private static int below(Place place) {
        Feed feed = place.feed();
        // A page with no hero shows its first row open already, before the remote is on it.
        int next = place.where() == Place.Where.ROW ? place.row() + 1 : feed.hero == null ? 1 : 0;
        return feed.row(next) == null ? -1 : next;
    }

    /** The title a press down puts the remote on, by its key, or null. */
    public static String title(Place place) {
        int next = below(place);
        Feed.Card card = next < 0 ? null : place.feed().row(next).at(place.columnOf(next));
        return card == null ? null : card.key;
    }

    /** What to read, the most needed first. */
    public static List<Wanted> of(Place place) {
        Ahead ahead = new Ahead();
        int next = below(place);
        if (next >= 0) {
            ahead.opened(place.feed().row(next), place.columnOf(next));
            ahead.dim(place.feed().row(next + 1), place.columnOf(next + 1));
        }
        if (place.where() == Place.Where.ROW) {
            ahead.opened(place.feed().row(place.row()), place.column() + 1);
        }
        return new ArrayList<>(ahead.wanted.values());
    }

    /** A row with the remote on it: one open card, and the posters beside it. */
    private void opened(Feed.Row row, int at) {
        Feed.Card card = row == null ? null : row.at(at);
        if (card == null) {
            return;
        }
        add(card.wide, Cards.Open.WIDE, Cards.Open.HIGH);
        add(card.logo, Cards.Open.LOGO_MAX_W, Cards.Open.LOGO_MAX_H);
        for (int slot = 1; slot <= RowsView.AHEAD; slot++) {
            tall(row.at(at + slot));
        }
    }

    /** The row under it: posters alone. */
    private void dim(Feed.Row row, int at) {
        for (int slot = 0; row != null && slot < RowsView.NEXT_POSTERS; slot++) {
            tall(row.at(at + slot));
        }
    }

    private void tall(Feed.Card card) {
        if (card != null) {
            add(card.tall, Cards.Poster.WIDE, Cards.Poster.HIGH);
        }
    }

    private void add(String url, int wide, int high) {
        if (!url.isEmpty()) {
            wanted.putIfAbsent(url, new Wanted(url, wide, high));
        }
    }
}
