package streams.tv

import java.time.LocalDate
import java.time.ZoneOffset
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import streams.shared.Speaking

/** No screen draws the wire's spelling of a day (`2026-12-29`): the viewer reads it in words. */
class DaysTest {
    @After fun reset() {
        Speaking.code = "en"
        Speaking.digits = "latn"
    }

    @Test fun a_day_reads_as_words_in_english_day_before_month_as_the_phones() {
        Speaking.code = "en"
        assertEquals("29 December 2026", dayWords("2026-12-29"))
    }

    @Test fun a_day_reads_in_the_viewers_language_and_figures() {
        Speaking.code = "ar"
        Speaking.digits = "arab"
        val said = dayWords("2026-12-29")
        assertTrue(said, said.contains("ديسمبر"))
        assertFalse(said, said.any { it in '0'..'9' })
    }

    @Test fun coming_soon_omits_the_year_unless_more_than_eleven_months_away() {
        Speaking.code = "en"
        val today = LocalDate.of(2026, 12, 29)
        assertEquals("14 January", comingDayWords("2027-01-14", today))
        assertEquals("29 November", comingDayWords("2027-11-29", today))
        assertEquals("30 November 2027", comingDayWords("2027-11-30", today))
        assertEquals("14 January 2028", comingDayWords("2028-01-14", today))
    }

    @Test fun coming_soon_keeps_each_languages_order_and_digits() {
        val today = LocalDate.of(2026, 12, 29)
        Speaking.code = "ar"
        Speaking.digits = "arab"
        val ar = comingDayWords("2027-01-14", today)
        assertEquals("١٤ يناير", ar)

        Speaking.code = "ja"
        Speaking.digits = "latn"
        assertEquals("1月14日", comingDayWords("2027-01-14", today))

        Speaking.code = "es"
        assertEquals("14 de enero", comingDayWords("2027-01-14", today))

        Speaking.code = "ru"
        assertEquals("14 января", comingDayWords("2027-01-14", today))
    }

    @Test fun a_day_that_does_not_read_is_drawn_as_nothing_never_raw() {
        assertEquals("", dayWords("2026-13-45"))
        assertEquals("", dayWords(""))
        assertEquals("", dayWords(null))
        assertEquals("", comingDayWords("2026-13-45"))
        assertEquals("", comingDayWords(""))
        assertEquals("", comingDayWords(null))
    }

    @Test fun a_moment_reads_as_day_full_month_and_year_never_raw() {
        Speaking.code = "en"
        assertEquals("", momentWords(0L, ZoneOffset.UTC))
        val said = momentWords(1_798_000_000_000L, ZoneOffset.UTC)
        assertEquals("23 December 2026", said)
        assertFalse(said, Regex("\\d{4}-\\d{2}-\\d{2}").containsMatchIn(said))
    }
}
