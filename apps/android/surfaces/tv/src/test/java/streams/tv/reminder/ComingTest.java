package streams.tv.reminder;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertSame;
import static org.junit.Assert.assertTrue;

import org.junit.Test;
import contract.v1.CalendarDay;
import contract.v1.Image;
import contract.v1.ImageRole;
import contract.v1.TitleDetail;
import streams.ports.WireKt;
import streams.shared.ArtKt;

/** The reminder screen reads title details from protobuf. */
public class ComingTest {
    private static final TitleDetail HERE = TitleDetail.newBuilder()
            .setTitle(WireKt.titleKey("movie:7")).setName("Dune").build();
    private static final TitleDetail DUNE = HERE.toBuilder()
            .setAvailableFrom(CalendarDay.newBuilder().setYmd(20261225))
            .setReminderSet(true)
            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_BACKDROP).setUrl("http://box/b7.jpg"))
            .addImages(Image.newBuilder().setRole(ImageRole.IMAGE_ROLE_POSTER).setUrl("http://box/p7.jpg"))
            .build();

    @Test
    public void a_body_from_the_server_becomes_the_title_the_screen_draws() {
        Coming coming = Coming.read(DUNE.toByteArray());
        assertEquals("movie:7", coming.key);
        assertEquals("Dune", coming.name);
        assertEquals("2026-12-25", coming.day);
        assertTrue(coming.set);
        assertTrue(coming.known());
    }

    /**
     * A title already available carries no {@code available_from} and nothing to be reminded of, so
     * the screen says it knows nothing rather than offering a reminder for a thing to watch now.
     * The same condition the phone's button hangs on at {@code Title.kt:300}.
     */
    @Test
    public void a_title_that_has_already_arrived_is_not_something_to_be_reminded_of() {
        Coming here = Coming.read(HERE.toByteArray());
        assertEquals("", here.day);
        assertFalse(here.set);
        assertFalse(here.known());
    }

    @Test
    public void a_body_this_build_cannot_read_is_a_screen_that_knows_nothing() {
        assertFalse(Coming.read(new byte[] {10}).known());
        assertFalse(Coming.read(DUNE.toBuilder().clearTitle().build().toByteArray()).known());
        assertFalse(Coming.read(new byte[0]).known());
        assertFalse(Coming.read(null).known());
    }

    @Test
    public void the_poster_wins_over_the_wide_pictures() {
        assertEquals("http://box/p7.jpg", Coming.read(DUNE.toByteArray()).poster);
        assertEquals("the backdrop is the fallback",
                "http://box/b7.jpg",
                Coming.read(DUNE.toBuilder().removeImages(1).build().toByteArray()).poster);
        assertEquals("", Coming.read(HERE.toByteArray()).poster);
    }

    @Test
    public void the_poster_matches_shared_art() {
        assertEquals(ArtKt.tall(DUNE.getImagesList()), Coming.read(DUNE.toByteArray()).poster);
    }

    @Test
    public void turning_a_reminder_the_other_way_leaves_everything_else_alone() {
        Coming coming = Coming.read(DUNE.toByteArray());
        Coming off = coming.turned(false);
        assertFalse(off.set);
        assertEquals("Dune", off.name);
        assertEquals("2026-12-25", off.day);
        assertEquals("http://box/p7.jpg", off.poster);
        assertSame("and turning it the way it already is changes nothing",
                coming, coming.turned(true));
    }
}
