package streams.tv

import streams.shared.fill
import contract.v1.Track
import java.util.Locale
import streams.ports.Seen

/** One choice under the bar: a sound, with or without subtitles, or the way to the full lists. */
class Choice(val word: String, val audio: Track?, val text: Track?, val ticked: Boolean, val other: Boolean = false)

/** True for the track in play. */
val Track.playing: Boolean get() = selected == true

/** What a viewer reads for a track: its language, as sources often label tracks for machines. */
fun nameOf(track: Track, language: String): String {
    val word = track.lang.takeIf { track.hasLang() }?.let { Locale.forLanguageTag(it).getDisplayLanguage(Locale.forLanguageTag(language)) }
    return word?.takeIf { it.isNotBlank() } ?: track.label.takeIf { it.isNotBlank() } ?: track.id
}

/** One line per language, keeping the track in play when several share a language. */
fun oneOfEach(tracks: List<Track>): List<Track> =
    tracks.groupBy { if (it.hasLang()) it.lang else it.id }.values.map { same -> same.firstOrNull { it.playing } ?: same.first() }

/** The stream's own subtitles, then the server's files for languages the stream lacks. */
fun linesOf(seen: Seen, files: List<Track>): List<Track> {
    val own = oneOfEach(seen.text)
    val chosen = files.any { it.playing }
    val kept = if (chosen) own.map { it.toBuilder().setSelected(false).build() } else own
    return kept + files.filter { file -> own.none { it.lang == file.lang } }
}

/** The short list: this sound alone, this sound with its subtitles, and everything else. */
fun choicesOf(seen: Seen, files: List<Track>): List<Choice> {
    val sounds = oneOfEach(seen.audio)
    val lines = linesOf(seen, files)
    if (sounds.size < 2 && lines.isEmpty()) return emptyList()
    val sound = sounds.firstOrNull { it.playing } ?: sounds.firstOrNull() ?: return emptyList()
    val reading = lines.firstOrNull { it.playing }
    val name = nameOf(sound, seen.language)
    val same = lines.firstOrNull { it.lang == sound.lang } ?: lines.firstOrNull { it.lang == seen.language }
    return buildList {
        add(Choice(name, sound, null, reading == null))
        same?.let {
            val word = seen.words["player.with_subtitles"].orEmpty().fill("audio", name)
            add(Choice(word, sound, it, reading?.id == it.id))
        }
        val elsewhere = reading != null && reading.id != same?.id
        if (sounds.size > 1 || lines.size > 1) {
            add(Choice(seen.words["player.other"].orEmpty(), null, null, elsewhere, other = true))
        }
    }
}
