package streams.phone

import android.text.format.DateFormat
import java.time.DateTimeException
import java.time.LocalDate
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale
import streams.shared.number

/**
 * A day that has been, in full, as the interface's language orders it: 29 December 2026. Our
 * English is British. A day that cannot be read is nothing, never the bare numbers it came as.
 */
internal fun dayInFull(day: String?, language: String): String = displayDay(day, language, null)

/** Include the year only beyond eleven calendar months. */
internal fun formatGateDate(day: String?, language: String, today: LocalDate = LocalDate.now(ZoneOffset.UTC)): String =
    displayDay(day, language, today.plusMonths(11))

private fun displayDay(day: String?, language: String, omitYearThrough: LocalDate?): String = try {
    val date = LocalDate.parse(day.orEmpty())
    val locale = Locale.forLanguageTag(if (language.isEmpty() || language == "en") "en-GB" else language)
    val pattern = if (omitYearThrough != null && date <= omitYearThrough) "dMMMM" else "dMMMMy"
    val order = DateFormat.getBestDateTimePattern(locale, pattern)
    number(date.format(DateTimeFormatter.ofPattern(order, locale)))
} catch (_: DateTimeException) {
    ""
}
