package streams.tv.reminder;

import com.google.protobuf.InvalidProtocolBufferException;
import contract.v1.TitleDetail;
import streams.ports.WireKt;
import streams.shared.ArtKt;

/** The title and its release date as displayed by the reminder screen. */
public final class Coming {
    /** Nothing known yet: what the screen draws before its answer. */
    public static final Coming NOTHING = new Coming("", "", "", "", false);

    /** The title's key as a plain string, for the host to turn back into an address or a command. */
    public final String key;

    /** The title's own name, from the catalogue. */
    public final String name;

    /** The poster, or empty. */
    public final String poster;

    /** The day it arrives, as the server sent it. Empty when the title is already here. */
    public final String day;

    /** Whether this profile has already asked to be told. */
    public final boolean set;

    public Coming(String key, String name, String poster, String day, boolean set) {
        this.key = key == null ? "" : key;
        this.name = name == null ? "" : name;
        this.poster = poster == null ? "" : poster;
        this.day = day == null ? "" : day;
        this.set = set;
    }

    /**
     * True when there is something to ask about: a title with a name that has not arrived.
     *
     * A title already available has no {@code available_from} and nothing to be reminded of, so the
     * screen says it knows nothing rather than offering a reminder for a thing a viewer can watch
     * now. That is the same condition the phone's button hangs on
     * ({@code Title.kt:300}, {@code if (availableFrom != null)}).
     */
    public boolean known() {
        return !name.isEmpty() && !day.isEmpty();
    }

    /** The same title with the reminder the other way, for drawing the answer before the server has it. */
    public Coming turned(boolean on) {
        return on == set ? this : new Coming(key, name, poster, day, on);
    }

    /**
     * One answer to {@code GET /v1/titles/{key}}, read.
     *
     * A body this build cannot read answers {@link #NOTHING}, for the reason {@code Notices.read}
     * gives: this screen is already the one that says it knows nothing, and a parse failure that
     * threw would leave a television with a dead screen and no way back.
     */
    public static Coming read(byte[] body) {
        if (body == null || body.length == 0) {
            return NOTHING;
        }
        TitleDetail detail;
        try {
            detail = TitleDetail.parseFrom(body);
        } catch (InvalidProtocolBufferException broken) {
            return NOTHING;
        }
        return from(detail, detail.getReminderSet());
    }

    /** The reminder for a title the caller already loaded. */
    public static Coming from(TitleDetail detail, boolean set) {
        return from(detail, set, 0);
    }

    /** Same as {@link #from(TitleDetail, boolean)}, choosing the poster for {@code posterWidthPx} pixels. */
    public static Coming from(TitleDetail detail, boolean set, int posterWidthPx) {
        if (!detail.hasTitle() || !detail.hasName()) {
            return NOTHING;
        }
        return new Coming(
                WireKt.getText(detail.getTitle()),
                detail.getName(),
                ArtKt.tall(detail.getImagesList(), posterWidthPx),
                detail.hasAvailableFrom() ? WireKt.getText(detail.getAvailableFrom()) : "",
                set);
    }
}
