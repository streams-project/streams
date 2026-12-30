package streams.phone

import android.text.format.DateFormat
import java.time.DateTimeException
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale
import streams.shared.number

/**
 * A day that has been, in full, as the interface's language orders it: 29 December 2026. Our
 * English is British. A day that cannot be read is nothing, never the bare numbers it came as.
 */
internal fun dayInFull(day: String?, language: String): String = try {
    val locale = Locale.forLanguageTag(if (language.isEmpty() || language == "en") "en-GB" else language)
    val order = DateFormat.getBestDateTimePattern(locale, "dMMMMy")
    number(LocalDate.parse(day.orEmpty()).format(DateTimeFormatter.ofPattern(order, locale)))
} catch (_: DateTimeException) {
    ""
}
