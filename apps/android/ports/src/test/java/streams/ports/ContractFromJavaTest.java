package streams.ports;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import contract.v1.AgeTone;
import contract.v1.Tile;
import contract.v1.TitleKey;
import contract.v1.TitleKind;
import org.junit.jupiter.api.Test;

/** Java callers and Kotlin surfaces share the same generated message classes. */
class ContractFromJavaTest {
    private static final TitleKey KEY = TitleKey.newBuilder()
            .setKind(TitleKind.TITLE_KIND_TV)
            .setId(81040344)
            .build();

    @Test
    void constructsATileWithOptionalFields() {
        Tile tile = Tile.newBuilder()
                .setName("A Name")
                .setTitle(KEY)
                .setPercent(42)
                .addTags("resume")
                .addTags("top10")
                .build();

        assertEquals("A Name", tile.getName());
        assertEquals(KEY, tile.getTitle());
        assertTrue(tile.hasPercent());
        assertEquals(42L, tile.getPercent());
        assertEquals(2, tile.getTagsCount());
        assertEquals("resume", tile.getTags(0));
        assertFalse(tile.hasEpisode());
        assertEquals(0, tile.getBadgesCount());
    }

    @Test
    void aTileRoundTripsThroughTheWire() throws Exception {
        Tile tile = Tile.newBuilder().setName("A Name").setPercent(0).setTitle(KEY).build();
        Tile back = Tile.parseFrom(tile.toByteArray());

        assertEquals(tile, back);
        assertTrue(back.hasPercent());
    }

    @Test
    void theKeyKeepsItsShapeRule() {
        assertNull(WireKt.titleKey("tv:0"));
        assertNull(WireKt.titleKey("book:12"));
        assertNull(WireKt.titleKey("movie:01"));
        assertEquals("movie:1", WireKt.getText(WireKt.titleKey("movie:1")));
    }

    @Test
    void anAgeToneKeepsItsWireValue() {
        assertEquals(AgeTone.AGE_TONE_DARK_RED, AgeTone.forNumber(AgeTone.AGE_TONE_DARK_RED_VALUE));
    }
}
