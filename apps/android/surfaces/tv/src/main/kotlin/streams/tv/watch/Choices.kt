package streams.tv

import contract.v1.PlayView
import contract.v1.Track
import java.util.Locale
import streams.ports.Seen
import streams.shared.fill

val PLAYBACK_RATES = listOf(50, 75, 100, 125, 150, 200)

fun activeRatePercent(play: PlayView?): Int =
    if (play?.hasRatePercent() == true && play.ratePercent > 0) play.ratePercent else 100

fun formatRate(percent: Int): String {
    val whole = percent / 100
    val frac = percent % 100
    return when {
        frac == 0 -> "$whole.0x"
        frac % 10 == 0 -> "$whole.${frac / 10}x"
        else -> "$whole.${frac.toString().padStart(2, '0')}x"
    }
}

fun canCycleSubtitleFile(play: PlayView?): Boolean {
    val activeId = play?.takeIf { it.hasActiveSubtitleFile() }?.activeSubtitleFile?.takeIf { it.isNotBlank() }
        ?: return false
    val languages = play.takeIf { it.hasSubtitles() }?.subtitles?.languagesList.orEmpty()
    return languages.any { lang -> lang.filesList.size > 1 && lang.filesList.any { it.id == activeId } }
}

/** Core-discovered sidecar subtitle languages mapped to selectable tracks carrying real file IDs. */
fun sidecarTracksOf(play: PlayView?): List<Track> {
    val activeId = play?.takeIf { it.hasActiveSubtitleFile() }?.activeSubtitleFile?.takeIf { it.isNotBlank() }
    val languages = play?.takeIf { it.hasSubtitles() }?.subtitles?.languagesList.orEmpty()
    return languages.mapNotNull { lang ->
        val activeFile = lang.filesList.firstOrNull { it.id == activeId }
        val file = activeFile ?: lang.filesList.firstOrNull() ?: return@mapNotNull null
        Track.newBuilder()
            .setId(file.id)
            .setLabel(lang.label)
            .setLang(lang.lang)
            .setSelected(activeFile != null)
            .build()
    }
}

/** One choice under the bar: a sound, with or without subtitles, speed, or the way to the full lists. */
class Choice(
    val word: String,
    val audio: Track?,
    val text: Track?,
    val ticked: Boolean,
    val other: Boolean = false,
    val speed: Boolean = false,
    val nextSubtitle: Boolean = false,
)

/** True for the track in play. */
val Track.playing: Boolean get() = selected == true

/** What a viewer reads for a track: its language, as sources often label tracks for machines. */
fun nameOf(track: Track, language: String): String {
    val locale = Locale.forLanguageTag(language.ifEmpty { "en" })
    val word = track.lang.takeIf { track.hasLang() && track.lang.isNotBlank() }
        ?.let { Locale.forLanguageTag(it).getDisplayLanguage(locale) }
    return track.label.takeIf { it.isNotBlank() && !track.id.contains(':') }
        ?: word?.takeIf { it.isNotBlank() }
        ?: track.label.takeIf { it.isNotBlank() }
        ?: track.id
}

/** One line per language, keeping the track in play when several share a language. */
fun oneOfEach(tracks: List<Track>): List<Track> =
    tracks.groupBy { if (it.hasLang()) it.lang else it.id }.values.map { same -> same.firstOrNull { it.playing } ?: same.first() }

/** The stream's own subtitles, then the server's sidecar files for languages the stream lacks. */
fun linesOf(seen: Seen, files: List<Track> = sidecarTracksOf(seen.play)): List<Track> {
    val own = oneOfEach(seen.text)
    val activeSidecar = files.firstOrNull { it.playing }
    val kept = own
        .filter { emb -> activeSidecar == null || !emb.hasLang() || !emb.lang.equals(activeSidecar.lang, ignoreCase = true) }
        .map { if (activeSidecar != null) it.toBuilder().setSelected(false).build() else it }
    val extra = files.filter { file ->
        file.playing || kept.none { it.hasLang() && it.lang.equals(file.lang, ignoreCase = true) }
    }
    return kept + extra
}

/** The short list: this sound alone, this sound with its subtitles, speed, and everything else. */
fun choicesOf(seen: Seen, files: List<Track> = sidecarTracksOf(seen.play)): List<Choice> {
    val sounds = oneOfEach(seen.audio)
    val lines = linesOf(seen, files)
    val rate = activeRatePercent(seen.play)
    val speedWord = seen.words["player.speed"].orEmpty()
    val speedLabel = if (speedWord.isNotEmpty()) "$speedWord ${formatRate(rate)}" else formatRate(rate)
    return buildList {
        val sound = sounds.firstOrNull { it.playing } ?: sounds.firstOrNull()
        if (sound != null && (sounds.size >= 2 || lines.isNotEmpty())) {
            val reading = lines.firstOrNull { it.playing }
            val name = nameOf(sound, seen.language)
            val same = lines.firstOrNull { it.lang == sound.lang } ?: lines.firstOrNull { it.lang == seen.language }
            add(Choice(name, sound, null, reading == null))
            same?.let {
                val word = seen.words["player.with_subtitles"].orEmpty().fill("audio", name)
                add(Choice(word, sound, it, reading?.id == it.id))
            }
            val elsewhere = reading != null && reading.id != same?.id
            if (sounds.size > 1 || lines.size > 1) {
                add(Choice(seen.words["player.other"].orEmpty(), null, null, elsewhere, other = true))
            }
        } else if (lines.isNotEmpty()) {
            add(Choice(seen.words["player.subtitles"].orEmpty(), null, null, lines.any { it.playing }, other = true))
        }
        if (canCycleSubtitleFile(seen.play)) {
            add(Choice(seen.words["player.next_subtitle"].orEmpty(), null, null, false, nextSubtitle = true))
        }
        add(Choice(speedLabel, null, null, ticked = rate != 100, speed = true))
    }
}
