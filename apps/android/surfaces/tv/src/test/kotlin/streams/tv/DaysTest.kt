package streams.tv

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

    @Test fun a_day_that_does_not_read_is_drawn_as_nothing_never_raw() {
        assertEquals("", dayWords("2026-13-45"))
        assertEquals("", dayWords(""))
        assertEquals("", dayWords(null))
    }

    @Test fun a_moment_never_comes_out_in_the_machine_spelling() {
        Speaking.code = "en"
        val said = momentWords(1_798_000_000_000L)
        assertFalse(said, Regex("\\d{4}-\\d{2}-\\d{2}").containsMatchIn(said))
        assertTrue(said, said.isNotEmpty())
    }
}
