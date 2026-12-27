package streams.shared

import contract.v1.AgeMark
import contract.v1.AgeTone

/**
 * The eight colours of a maturity ticket, each a fill and the ink that reads on it at 4.5 to 1 or
 * better (`AgeInkTest` measures every pair). They are the mark's own and not the brand's: a green
 * ticket means the same thing in every app this is built into, so none of them is in `brand.json`.
 *
 * ARGB integers, for the reason `Colour` gives in `Theme.kt`: Compose and Views both take one.
 */
enum class AgeInk(@JvmField val fill: Int, @JvmField val ink: Int) {
    GREEN(0xFF00A826.toInt(), 0xFF0B0B0C.toInt()),
    YELLOW(0xFFF5A800.toInt(), 0xFF0B0B0C.toInt()),
    ORANGE(0xFFF05A1A.toInt(), 0xFF0B0B0C.toInt()),
    PINK(0xFFEB287F.toInt(), 0xFF0B0B0C.toInt()),
    RED(0xFFDC1420.toInt(), 0xFFFFFFFF.toInt()),
    DARK_RED(0xFF7F1D1D.toInt(), 0xFFFFFFFF.toInt()),
    BLUE(0xFF0060CF.toInt(), 0xFFFFFFFF.toInt()),
    GREY(0xFF6B6B72.toInt(), 0xFFFFFFFF.toInt()),
    ;

    companion object {
        /**
         * The colours of a title's mark. The server picks the tone, because it knows which system
         * the viewer reads and which certificates the title holds
         * (`server/crates/server-rules/src/age.rs`), so a tone that arrives is painted and never
         * worked out again. Only a tone newer than this build falls back on the label.
         */
        fun of(mark: AgeMark): AgeInk = when (mark.tone) {
            AgeTone.AGE_TONE_GREEN -> GREEN
            AgeTone.AGE_TONE_YELLOW -> YELLOW
            AgeTone.AGE_TONE_ORANGE -> ORANGE
            AgeTone.AGE_TONE_PINK -> PINK
            AgeTone.AGE_TONE_RED -> RED
            AgeTone.AGE_TONE_DARK_RED -> DARK_RED
            AgeTone.AGE_TONE_BLUE -> BLUE
            AgeTone.AGE_TONE_GREY -> GREY
            else -> ofLabel(mark.label)
        }

        /**
         * The colours of a published label that came without a tone: the player's age card and a
         * profile's limit are a label and nothing else. The British certificates, the American ones
         * for films and for series, and the neutral ages. Anything else is grey, which is what "not
         * rated" wears: nothing is guessed, and nothing becomes another system's certificate.
         */
        fun ofLabel(label: String): AgeInk = when (label.trim().uppercase(java.util.Locale.ROOT)) {
            "U", "G", "TV-Y", "TV-G", "ALL" -> GREEN
            "PG", "TV-PG", "TV-Y7", "TV-Y7-FV", "8+" -> YELLOW
            "12", "12A", "PG-13", "TV-14", "12+" -> ORANGE
            "15", "15+" -> PINK
            "18", "R", "TV-MA", "16+", "18+" -> RED
            "NC-17" -> DARK_RED
            "R18" -> BLUE
            else -> GREY
        }
    }
}
