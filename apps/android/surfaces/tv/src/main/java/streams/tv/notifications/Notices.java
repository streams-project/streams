package streams.tv.notifications;

import com.google.protobuf.InvalidProtocolBufferException;
import contract.v1.Notifications;
import contract.v1.NoticeItem;
import contract.v1.Tile;
import contract.v1.NoticeKind;
import streams.ports.WireKt;
import streams.shared.ArtKt;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** One page of notifications, flattened for the television. */
public final class Notices {
    /** An empty feed: what the screen draws before its first answer. */
    public static final Notices NOTHING =
            new Notices(Collections.<Notice>emptyList(), "", false);

    /** One line of the feed. */
    public static final class Notice {
        /** The notice's own id, which is what {@code POST /v1/notifications/read} is told. */
        public final String id;

        /** The title's key as a plain string, for the seam to turn back into an address. */
        public final String key;

        /** The title's own name, from the catalogue, already in the viewer's language. */
        public final String name;

        /** The picture for this line's still, or empty. */
        public final String still;

        /**
         * The <em>key</em> for what kind of notice this is, never the words. Empty for a kind this
         * build does not know, and an empty key reads as no words at all rather than as the kind's
         * wire value, which is {@code Words.of}'s rule: a viewer must never be shown
         * {@code new_season}.
         */
        public final String kind;

        /** The day the server put on it, as it sent it. */
        public final String day;

        public final boolean unread;

        public Notice(String id, String key, String name, String still, String kind, String day,
                boolean unread) {
            this.id = id == null ? "" : id;
            this.key = key == null ? "" : key;
            this.name = name == null ? "" : name;
            this.still = still == null ? "" : still;
            this.kind = kind == null ? "" : kind;
            this.day = day == null ? "" : day;
            this.unread = unread;
        }

        /** The same line, read. Drawn muted and no longer said as unread. */
        public Notice read() {
            return unread ? new Notice(id, key, name, still, kind, day, false) : this;
        }
    }

    public final List<Notice> items;

    /** The cursor for the next page, or empty when there is none. */
    public final String cursor;

    /** Whether the server says there is more behind that cursor. */
    public final boolean more;

    public Notices(List<Notice> items, String cursor, boolean more) {
        this.items = items == null ? Collections.<Notice>emptyList() : items;
        this.cursor = cursor == null ? "" : cursor;
        this.more = more;
    }

    public int size() {
        return items.size();
    }

    /** The last line's place, or -1 for an empty feed. */
    public int last() {
        return items.size() - 1;
    }

    /** The line at a place, or null past the end. */
    public Notice at(int index) {
        return index >= 0 && index < items.size() ? items.get(index) : null;
    }

    /** Where a notice sits now, or -1 when it is not in this feed. */
    public int placeOf(String id) {
        if (id == null || id.isEmpty()) {
            return -1;
        }
        for (int at = 0; at < items.size(); at++) {
            if (items.get(at).id.equals(id)) {
                return at;
            }
        }
        return -1;
    }

    /**
     * The next page joined on the end. The cursor and the flag come from the later answer, because
     * they describe what is left rather than what has arrived.
     */
    public Notices and(Notices later) {
        if (later == null) {
            return this;
        }
        List<Notice> all = new ArrayList<Notice>(items);
        all.addAll(later.items);
        return new Notices(all, later.cursor, later.more);
    }

    /** The same feed with everything down to and including a notice marked read. */
    public Notices readTo(String id) {
        int to = placeOf(id);
        if (to < 0) {
            return this;
        }
        List<Notice> all = new ArrayList<Notice>(items.size());
        for (int at = 0; at < items.size(); at++) {
            all.add(at <= to ? items.get(at).read() : items.get(at));
        }
        return new Notices(all, cursor, more);
    }

    /** How many are unread, for the count a reader is given on the way in. */
    public int unread() {
        int count = 0;
        for (int at = 0; at < items.size(); at++) {
            if (items.get(at).unread) {
                count += 1;
            }
        }
        return count;
    }

    /**
     * One answer to {@code GET /v1/notifications}, read.
     *
     * A body this build cannot read answers {@link #NOTHING} rather than throwing: the screen is
     * already the one that says there is nothing, and a parse failure that killed the screen would
     * turn a server that sent one bad field into a television with no way back.
     */
    public static Notices read(byte[] body) {
        return read(body, 0);
    }

    /** Same as {@link #read(byte[])}, choosing each still for {@code stillWidthPx} rendered pixels. */
    public static Notices read(byte[] body, int stillWidthPx) {
        if (body == null || body.length == 0) {
            return NOTHING;
        }
        Notifications answer;
        try {
            answer = Notifications.parseFrom(body);
        } catch (InvalidProtocolBufferException broken) {
            return NOTHING;
        }
        if (!answer.hasHasMore()) {
            return NOTHING;
        }
        List<NoticeItem> sent = answer.getItemsList();
        List<Notice> lines = new ArrayList<Notice>(sent.size());
        for (int at = 0; at < sent.size(); at++) {
            NoticeItem item = sent.get(at);
            Tile tile = item.getTile();
            if (!item.hasId() || !item.hasTile() || !tile.hasTitle() || !tile.hasName()
                    || !item.hasDate() || !item.hasKind() || !item.hasUnread()) {
                return NOTHING;
            }
            lines.add(new Notice(
                    item.getId(),
                    WireKt.getText(tile.getTitle()),
                    tile.getName(),
                    ArtKt.wide(tile.getImagesList(), stillWidthPx),
                    kindKey(item.getKind()),
                    WireKt.getText(item.getDate()),
                    item.getUnread()));
        }
        return new Notices(lines, answer.getCursor(), answer.getHasMore());
    }

    /**
     * The words key for a kind, or empty for one this build does not know.
     *
     * The five are {@code contract.NoticeKind}'s own five, and the keys are the five the
     * phone reads at {@code phone/notifications/Notifications.kt:228-234}. A sixth kind arriving
     * from a newer server falls to empty here and draws no chip, which is what the phone's
     * {@code else -> ""} does; the notice itself still draws its name and its day, so a viewer sees
     * the thing that happened even when this build has no word for what kind it was.
     */
    static String kindKey(NoticeKind kind) {
        if (kind == null) {
            return "";
        }
        if (NoticeKind.NOTICE_KIND_COMING.equals(kind)) {
            return "notification.coming";
        }
        if (NoticeKind.NOTICE_KIND_REMINDER_LIVE.equals(kind)) {
            return "notification.reminder_live";
        }
        if (NoticeKind.NOTICE_KIND_NEW_ARRIVAL.equals(kind)) {
            return "notification.new_arrival";
        }
        if (NoticeKind.NOTICE_KIND_NEW_SEASON.equals(kind)) {
            return "notification.new_season";
        }
        if (NoticeKind.NOTICE_KIND_NEW_EPISODE.equals(kind)) {
            return "notification.new_episode";
        }
        return "";
    }

}
