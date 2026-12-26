package streams.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import contract.v1.Track
import streams.ports.ActionNextSubtitleFile
import streams.ports.ActionSelectAudio
import streams.ports.ActionSetRate
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.ref
import streams.shared.refType

/** Where the focus is in the full lists: Audio (0), Subtitles (1, with Off first), and Speed (2). */
class TrackPanelState {
    var open by mutableStateOf(false)
    var column by mutableIntStateOf(0)
    var line by mutableIntStateOf(0)

    fun show(seen: Seen) {
        open = true
        val sounds = oneOfEach(seen.audio)
        if (sounds.isNotEmpty()) {
            column = 0
            line = sounds.indexOfFirst { it.playing }.coerceAtLeast(0)
        } else {
            column = 1
            line = linesOf(seen, sidecarTracksOf(seen.play)).indexOfFirst { it.playing } + 1
        }
    }

    fun showSpeed(seen: Seen) {
        open = true
        column = 2
        val current = activeRatePercent(seen.play)
        line = PLAYBACK_RATES.indexOf(current).coerceAtLeast(0)
    }

    /** The panel takes every key while it is open. */
    fun press(word: Word, shell: Shell, seen: Seen, files: List<Track>, chooseLine: (Track?) -> Unit) {
        val sounds = oneOfEach(seen.audio)
        val lines = linesOf(seen, files)
        val hasNextSub = canCycleSubtitleFile(seen.play)
        if (column == 0 && sounds.isEmpty()) {
            column = 1
            line = lines.indexOfFirst { it.playing } + 1
        }
        val last = when (column) {
            0 -> sounds.lastIndex
            1 -> lines.size + (if (hasNextSub) 1 else 0)
            else -> PLAYBACK_RATES.lastIndex
        }
        when (word) {
            Word.BACK -> open = false
            Word.UP -> if (line > 0) line -= 1
            Word.DOWN -> if (line < last) line += 1
            Word.LEFT -> when {
                column == 2 -> {
                    column = 1
                    line = (lines.indexOfFirst { it.playing } + 1).coerceIn(0, lines.size + if (hasNextSub) 1 else 0)
                }
                column == 1 && sounds.isNotEmpty() -> {
                    column = 0
                    line = sounds.indexOfFirst { it.playing }.coerceAtLeast(0)
                }
            }
            Word.RIGHT -> when (column) {
                0 -> {
                    column = 1
                    line = (lines.indexOfFirst { it.playing } + 1).coerceIn(0, lines.size + if (hasNextSub) 1 else 0)
                }
                1 -> {
                    column = 2
                    line = PLAYBACK_RATES.indexOf(activeRatePercent(seen.play)).coerceAtLeast(0)
                }
            }
            Word.OK -> when (column) {
                0 -> sounds.getOrNull(line)?.let { shell.act(ActionSelectAudio(track = it.id)) }
                1 -> when {
                    line == 0 -> chooseLine(null)
                    line <= lines.size -> chooseLine(lines.getOrNull(line - 1))
                    hasNextSub -> shell.act(ActionNextSubtitleFile)
                }
                else -> PLAYBACK_RATES.getOrNull(line)?.let { shell.act(ActionSetRate(percent = it)) }
            }
        }
    }

    /**
     * The line the remote is on, for a screen reader.
     *
     * The panel takes every key while it is open, so the player's own word for what the remote is
     * on is wrong the whole time it is up. It is read from the same lists the drawing reads,
     * in the same order, so the two cannot name different lines.
     */
    fun saying(seen: Seen, files: List<Track>): String? {
        val words = seen.words
        return when (column) {
            0 -> oneOfEach(seen.audio).getOrNull(line)?.let { nameOf(it, seen.language) }
            1 -> {
                val lines = linesOf(seen, files)
                when {
                    line == 0 -> words["player.subtitles_off"]
                    line <= lines.size -> lines.getOrNull(line - 1)?.let { nameOf(it, seen.language) }
                    canCycleSubtitleFile(seen.play) -> words["player.next_subtitle"]
                    else -> null
                }
            }
            else -> PLAYBACK_RATES.getOrNull(line)?.let(::formatRate)
        }
    }
}

@Composable
private fun Tracks(head: String, lines: List<String>, focus: Int, kept: Int, x: Int, width: Int) {
    Column(Modifier.offset(x.ref, 180.ref)) {
        Text(head, Modifier.padding(start = MENU_WORDS.ref, bottom = 24.ref), fontSize = 40.refType, fontWeight = FontWeight.Bold)
        Menu(lines.map { MenuLine(it) }, focus, width = width, kept = kept)
    }
}

/** Every sound, every subtitle, and playback speed, over the picture, which goes on playing. */
@Composable
fun TrackPanel(state: TrackPanelState, seen: Seen, files: List<Track>) {
    val words = seen.words
    val sounds: List<Track> = oneOfEach(seen.audio)
    val lines: List<Track> = linesOf(seen, files)
    val hasNextSub = canCycleSubtitleFile(seen.play)
    val subtitleLabels = buildList {
        add(words["player.subtitles_off"].orEmpty())
        addAll(lines.map { nameOf(it, seen.language) })
        if (hasNextSub) add(words["player.next_subtitle"].orEmpty())
    }
    val rateIndex = PLAYBACK_RATES.indexOf(activeRatePercent(seen.play))
    Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.8f))) {
        Tracks(
            words["player.audio"].orEmpty(),
            sounds.map { nameOf(it, seen.language) },
            if (state.column == 0) state.line else -1,
            sounds.indexOfFirst { it.playing },
            x = 120,
            width = 500,
        )
        Tracks(
            words["player.subtitles"].orEmpty(),
            subtitleLabels,
            if (state.column == 1) state.line else -1,
            lines.indexOfFirst { it.playing } + 1,
            x = 680,
            width = 560,
        )
        Tracks(
            words["player.speed"].orEmpty(),
            PLAYBACK_RATES.map(::formatRate),
            if (state.column == 2) state.line else -1,
            rateIndex,
            x = 1300,
            width = 480,
        )
    }
}
