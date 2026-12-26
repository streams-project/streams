package streams.shared

import contract.v1.Track
import java.util.Locale

private val INTERNAL_TRACK_ID = Regex("""^\d+:\d+$""")
private val RAW_LANG_TAG = Regex("""^[a-zA-Z]{2,3}(?:[-_][a-zA-Z0-9]{2,8})*$""")
private val TECHNICAL_LABEL = Regex(
    """^(?:und|unk|zxx|mul|qaa|track[_ -]?\d+|audio[_ -]?\d+|subtitle[_ -]?\d+|stream[_ -]?\d+|mp4a\..*|avc1\..*|hevc.*|hvc1\..*|aac|opus|ac-?3|eac-?3)$""",
    RegexOption.IGNORE_CASE,
)
private val UNKNOWN_LANG_TAGS = setOf("und", "unk", "zxx", "mul", "qaa")

/**
 * Normalizes a track's language tag for grouping/matching, returning null for blank or
 * undetermined tags (`und`, `unk`, `zxx`, `mul`, `qaa`).
 */
fun normalizedTrackLanguage(raw: String?): String? {
    val clean = raw?.trim()?.replace('_', '-').orEmpty()
    if (clean.isEmpty()) return null
    val primary = clean.substringBefore('-').lowercase(Locale.ROOT)
    if (primary in UNKNOWN_LANG_TAGS) return null
    return clean.lowercase(Locale.ROOT)
}

/**
 * Resolves a BCP-47 / ISO-639 language tag (such as `en`, `ar`, `pt-BR`, `zh-Hans`) into a
 * viewer-localized display name, or null when the tag is undetermined or unrecognized.
 */
fun localizedLanguageDisplay(rawTag: String?, uiLanguage: String): String? {
    val clean = rawTag?.trim()?.replace('_', '-').orEmpty()
    if (clean.isEmpty()) return null
    val primary = clean.substringBefore('-').lowercase(Locale.ROOT)
    if (primary in UNKNOWN_LANG_TAGS) return null

    val uiLocale = Locale.forLanguageTag(uiLanguage.ifBlank { "en" })
    val target = Locale.forLanguageTag(clean)
    val parsedLang = target.language.lowercase(Locale.ROOT)
    if (parsedLang.isBlank() || parsedLang in UNKNOWN_LANG_TAGS) return null

    val rawDisplay = if (target.country.isNotEmpty() || target.script.isNotEmpty()) {
        target.getDisplayName(uiLocale)
    } else {
        target.getDisplayLanguage(uiLocale)
    }.trim()
    if (rawDisplay.isEmpty()) return null
    // Reject unrecognized codes that ICU echoes back verbatim (e.g. "qq" -> "qq").
    if (rawDisplay.equals(clean, ignoreCase = true) || rawDisplay.equals(parsedLang, ignoreCase = true)) {
        return null
    }
    return rawDisplay.replaceFirstChar { ch ->
        if (ch.isLowerCase()) ch.titlecase(uiLocale) else ch.toString()
    }
}

private fun isHumanTrackLabel(rawLabel: String): Boolean =
    rawLabel.isNotBlank() &&
        !INTERNAL_TRACK_ID.matches(rawLabel) &&
        !RAW_LANG_TAG.matches(rawLabel) &&
        !TECHNICAL_LABEL.matches(rawLabel)

/**
 * Formats one audio or subtitle track into a clean, localized viewer label.
 *
 * Raw language codes (`en`, `pt-br`), technical labels (`und`, `mp4a.40.2`), and internal engine
 * identifiers (`1:0`) are never exposed when a localized language name or localized [fallback]
 * (such as `words["player.audio"]`) is available.
 */
fun formatTrackLabel(
    lang: String?,
    label: String?,
    id: String,
    uiLanguage: String,
    fallback: String,
): String {
    val displayFromLang = localizedLanguageDisplay(lang, uiLanguage)
    val cleanLabel = label?.trim().orEmpty()

    if (displayFromLang != null) {
        if (isHumanTrackLabel(cleanLabel)) {
            val englishDisplay = localizedLanguageDisplay(lang, "en")
            val nativeDisplay = lang?.trim()?.replace('_', '-')?.let { localizedLanguageDisplay(it, it) }
            val repeatsLanguageOnly =
                cleanLabel.equals(displayFromLang, ignoreCase = true) ||
                    (englishDisplay != null && cleanLabel.equals(englishDisplay, ignoreCase = true)) ||
                    (nativeDisplay != null && cleanLabel.equals(nativeDisplay, ignoreCase = true))
            if (!repeatsLanguageOnly) {
                return cleanLabel
            }
        }
        return displayFromLang
    }

    if (RAW_LANG_TAG.matches(cleanLabel)) {
        localizedLanguageDisplay(cleanLabel, uiLanguage)?.let { return it }
    }
    if (isHumanTrackLabel(cleanLabel)) {
        return cleanLabel
    }
    if (fallback.isNotBlank()) {
        return fallback
    }
    return id.takeIf { it.isNotBlank() && !INTERNAL_TRACK_ID.matches(it) }.orEmpty()
}

/**
 * Formats a list of tracks for display, disambiguating multiple unlabeled tracks using localized
 * numerals (e.g. `Audio 1`, `Audio 2`) while keeping a single unlabeled track clean (`Audio`).
 */
fun formatTrackLabels(
    tracks: List<Track>,
    uiLanguage: String,
    fallback: String,
): List<String> {
    val raw = tracks.map { track ->
        formatTrackLabel(
            lang = track.takeIf { it.hasLang() }?.lang,
            label = track.label,
            id = track.id,
            uiLanguage = uiLanguage,
            fallback = fallback,
        )
    }
    if (fallback.isBlank() || raw.count { it == fallback } <= 1) return raw
    var ordinal = 0
    return raw.map { label ->
        if (label == fallback) {
            ordinal += 1
            "$fallback ${number(ordinal)}"
        } else {
            label
        }
    }
}
