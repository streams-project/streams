package streams.tv.notifications;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import contract.v1.CalendarDay;
import contract.v1.Image;
import contract.v1.ImageRole;
import contract.v1.NoticeItem;
import contract.v1.NoticeKind;
import contract.v1.Notifications;
import contract.v1.Tile;
import streams.ports.WireKt;
import streams.shared.ArtKt;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.junit.Test;

/** The notifications screen reads feed pages from protobuf. */
public class NoticesTest {
    private static final Notifications TWO = Notifications.newBuilder().setCursor("c2").setHasMore(true)
            .addItems(NoticeItem.newBuilder().setId("n1").setUnread(true)
                    .setDate(CalendarDay.newBuilder().setYmd(20261201))
                    .setKind(NoticeKind.NOTICE_KIND_COMING)
                    .setTile(Tile.newBuilder().setTitle(WireKt.titleKey("movie:7")).setName("Dune")
                            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl("http://box/p7.jpg"))
                            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl("http://box/b7.jpg"))))
            .addItems(NoticeItem.newBuilder().setId("n2").setUnread(false)
                    .setDate(CalendarDay.newBuilder().setYmd(20261130))
                    .setKind(NoticeKind.NOTICE_KIND_NEW_SEASON)
                    .setTile(Tile.newBuilder().setTitle(WireKt.titleKey("tv:9")).setName("Stranger Things")))
            .build();

    @Test
    public void a_body_from_the_server_becomes_the_lines_the_screen_draws() {
        Notices feed = Notices.read(TWO.toByteArray());
        assertEquals(2, feed.size());
        assertEquals("c2", feed.cursor);
        assertTrue(feed.more);

        Notices.Notice first = feed.at(0);
        assertEquals("n1", first.id);
        assertEquals("movie:7", first.key);
        assertEquals("Dune", first.name);
        assertEquals("2026-12-01", first.day);
        assertTrue(first.unread);
        assertEquals("notification.coming", first.kind);
    }

    @Test
    public void a_tile_with_no_pictures_asks_for_none() {
        assertEquals("", Notices.read(TWO.toByteArray()).at(1).still);
    }

    @Test
    public void past_the_end_is_nothing_rather_than_a_crash() {
        Notices feed = Notices.read(TWO.toByteArray());
        assertNull(feed.at(2));
        assertNull(feed.at(-1));
        assertEquals(1, feed.last());
    }

    /**
     * A body this build cannot read is an empty screen and not a dead one.
     *
     * The screen is already the one that says there is nothing here. A parse failure that threw
     * would leave a television showing a blank page with no way back, which is the defect note 239
     * measured on a signed in television whose server had gone: 9 nodes, 0 focusable, 0 words, for
     * as long as anyone looked at it.
     */
    @Test
    public void a_body_this_build_cannot_read_is_an_empty_screen() {
        assertEquals(0, Notices.read(new byte[] {10}).size());
        assertEquals(0, Notices.read(TWO.toBuilder().setItems(0, TWO.getItems(0).toBuilder().clearTile()).build().toByteArray()).size());
        assertEquals(0, Notices.read(new byte[0]).size());
        assertEquals(0, Notices.read(null).size());
    }

    // --- the five kinds, and the sixth ----------------------------------------------------------

    /**
     * Every kind the contract has, and its key. Read off {@code NoticeKind} rather than
     * listed here, so a sixth kind added to the contract fails this test instead of silently
     * arriving on the television with no words.
     */
    @Test
    public void every_kind_the_contract_has_is_given_a_key() {
        List<NoticeKind> all = Arrays.asList(
                NoticeKind.NOTICE_KIND_NEW_ARRIVAL, NoticeKind.NOTICE_KIND_COMING,
                NoticeKind.NOTICE_KIND_REMINDER_LIVE, NoticeKind.NOTICE_KIND_NEW_SEASON,
                NoticeKind.NOTICE_KIND_NEW_EPISODE);
        List<String> keys = new ArrayList<String>();
        for (int at = 0; at < all.size(); at++) {
            String key = Notices.kindKey(all.get(at));
            assertFalse(all.get(at).name() + " has no key", key.isEmpty());
            keys.add(key);
        }
        assertEquals(Arrays.asList(
                "notification.new_arrival", "notification.coming", "notification.reminder_live",
                "notification.new_season", "notification.new_episode"), keys);
        assertEquals("the contract holds five kinds; a sixth needs a key and a word",
                all.size(), Arrays.stream(NoticeKind.values())
                        .filter(kind -> kind != NoticeKind.NOTICE_KIND_UNSPECIFIED && kind != NoticeKind.UNRECOGNIZED)
                        .count());
    }

    @Test
    public void a_kind_from_a_newer_server_is_drawn_with_no_words_rather_than_its_wire_value() {
        assertEquals("", Notices.kindKey(NoticeKind.UNRECOGNIZED));
        assertEquals("", Notices.kindKey(null));
        byte[] body = TWO.toBuilder().setItems(0, TWO.getItems(0).toBuilder().setKindValue(99))
                .build().toByteArray();
        Notices.Notice odd = Notices.read(body).at(0);
        assertEquals("", odd.kind);
        assertEquals("and the notice still carries what happened", "Dune", odd.name);
    }

    // --- the picture ----------------------------------------------------------------------------

    @Test
    public void the_still_is_the_wide_picture_and_the_poster_is_the_last_resort() {
        assertEquals("http://box/b7.jpg", Notices.read(TWO.toByteArray()).at(0).still);
        NoticeItem first = TWO.getItems(0);
        Tile poster = first.getTile().toBuilder().removeImages(1).build();
        byte[] body = TWO.toBuilder().setItems(0, first.toBuilder().setTile(poster)).build().toByteArray();
        assertEquals("http://box/p7.jpg", Notices.read(body).at(0).still);
    }

    @Test
    public void the_still_matches_shared_art() {
        assertEquals(ArtKt.wide(TWO.getItems(0).getTile().getImagesList()),
                Notices.read(TWO.toByteArray()).at(0).still);
    }

    // --- what a page of a feed does with the next one -------------------------------------------

    @Test
    public void the_next_page_joins_on_the_end_and_brings_the_cursor_with_it() {
        Notices first = Notices.read(TWO.toByteArray());
        Notices later = Notices.read(TWO.toBuilder().setCursor("c3").setHasMore(false)
                .setItems(0, TWO.getItems(0).toBuilder().setId("n3"))
                .setItems(1, TWO.getItems(1).toBuilder().setId("n4")).build().toByteArray());
        Notices whole = first.and(later);
        assertEquals(4, whole.size());
        assertEquals("the later answer describes what is left", "c3", whole.cursor);
        assertFalse(whole.more);
        assertEquals("n3", whole.at(2).id);
    }

    @Test
    public void reading_a_notice_reads_everything_newer_than_it() {
        Notices feed = Notices.read(TWO.toBuilder().setItems(1, TWO.getItems(1).toBuilder().setUnread(true)).build().toByteArray());
        assertEquals(2, feed.unread());
        Notices after = feed.readTo("n1");
        assertFalse(after.at(0).unread);
        assertTrue("and leaves the older ones alone", after.at(1).unread);
        assertEquals(1, after.unread());
        assertEquals("a notice that is not here changes nothing", 1, after.readTo("n9").unread());
    }

    @Test
    public void a_notice_is_found_by_its_id() {
        Notices feed = Notices.read(TWO.toByteArray());
        assertEquals(1, feed.placeOf("n2"));
        assertEquals(-1, feed.placeOf("n9"));
        assertEquals(-1, feed.placeOf(""));
        assertEquals(-1, feed.placeOf(null));
    }
}
