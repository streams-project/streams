@file:JvmName("Days")

package streams.tv

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import streams.shared.Speaking
import streams.shared.number

/**
 * A calendar day as a viewer reads it: "29 December 2026" in English, the month in the viewer's own
 * language and the digits in the language's own figures. The wire carries the day as `2026-12-29`
 * (`CalendarDay`), and that spelling is for machines: no screen draws it.
 *
 * A day that does not read as one is drawn as nothing, never as the raw text.
 */
fun dayWords(day: String?): String {
    val parsed = day?.trim()?.takeIf { it.isNotEmpty() }?.let { runCatching { LocalDate.parse(it) }.getOrNull() } ?: return ""
    return number(DateTimeFormatter.ofLocalizedDate(FormatStyle.LONG).withLocale(speakingLocale()).format(parsed))
}

/** A moment, as a day and a time in the viewer's language, for lists of devices and viewing. */
fun momentWords(ms: Long): String =
    runCatching {
        number(
            DateTimeFormatter.ofLocalizedDateTime(FormatStyle.MEDIUM, FormatStyle.SHORT)
                .withLocale(speakingLocale())
                .withZone(ZoneId.systemDefault())
                .format(Instant.ofEpochMilli(ms)),
        )
    }.getOrDefault("")

/**
 * The locale a day is written in. The product's English is British (Films, Series, as the phones
 * write "14 January"), so plain `en`, which Java writes the American way, reads as `en-GB`: day
 * before month.
 */
internal fun speakingLocale(): Locale =
    Speaking.code.ifBlank { "en" }.let { if (it == "en") Locale.UK else Locale.forLanguageTag(it) }
