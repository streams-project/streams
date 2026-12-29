@file:JvmName("Days")

package streams.tv

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.chrono.IsoChronology
import java.time.format.DateTimeFormatter
import java.time.format.DateTimeFormatterBuilder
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
    val parsed = parseDay(day) ?: return ""
    return number(DateTimeFormatter.ofLocalizedDate(FormatStyle.LONG).withLocale(speakingLocale()).format(parsed))
}

/**
 * A day still to come (coming soon, Remind Me): day and full month with no year ("14 January"),
 * adding the year only when the date is strictly more than 11 months away.
 *
 * A day that does not read as one is drawn as nothing, never as the raw text.
 */
@JvmOverloads
fun comingDayWords(day: String?, today: LocalDate = LocalDate.now()): String {
    val parsed = parseDay(day) ?: return ""
    val locale = speakingLocale()
    val formatter = if (parsed.isAfter(today.plusMonths(11))) {
        DateTimeFormatter.ofLocalizedDate(FormatStyle.LONG).withLocale(locale)
    } else {
        DateTimeFormatter.ofPattern(dayMonthPattern(locale), locale)
    }
    return number(formatter.format(parsed))
}

/** A moment, as day, full month and year in the viewer's language, for lists of devices and viewing. */
@JvmOverloads
fun momentWords(ms: Long, zone: ZoneId = ZoneId.systemDefault()): String {
    if (ms <= 0L) return ""
    return runCatching {
        number(
            DateTimeFormatter.ofLocalizedDate(FormatStyle.LONG)
                .withLocale(speakingLocale())
                .withZone(zone)
                .format(Instant.ofEpochMilli(ms)),
        )
    }.getOrDefault("")
}

private fun parseDay(day: String?): LocalDate? =
    day?.trim()?.takeIf { it.isNotEmpty() }?.let { runCatching { LocalDate.parse(it) }.getOrNull() }

/** The locale's LONG date pattern with the year token and its surrounding joiners removed. */
internal fun dayMonthPattern(locale: Locale): String {
    val full = DateTimeFormatterBuilder.getLocalizedDateTimePattern(
        FormatStyle.LONG, null, IsoChronology.INSTANCE, locale,
    )
    return full
        .replace(Regex("^y+[年년]?[\\s\\u00A0\\u202F]*"), "")
        .replace(Regex("([\\s\\u00A0\\u202F]*'de')?[\\s\\u00A0\\u202F]*,?[\\s\\u00A0\\u202F]*y+([\\s\\u00A0\\u202F]*'г'\\.?)?$"), "")
        .trim()
        .ifEmpty { "d MMMM" }
}

/**
 * The locale a day is written in. The product's English is British (Films, Series, as the phones
 * write "14 January"), so plain `en`, which Java writes the American way, reads as `en-GB`: day
 * before month.
 */
internal fun speakingLocale(): Locale =
    Speaking.code.ifBlank { "en" }.let { if (it == "en") Locale.UK else Locale.forLanguageTag(it) }
