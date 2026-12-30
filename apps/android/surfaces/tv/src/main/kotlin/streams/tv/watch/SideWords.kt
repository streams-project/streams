package streams.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import contract.v1.Cue
import contract.v1.SubtitleBody
import kotlinx.coroutines.delay
import streams.ports.Shell
import streams.shared.ref
import streams.shared.refType

private const val POLL_MS = 200L
private const val RAISED = 220
private const val RESTING = 70

/** Cues of the Core-selected sidecar subtitle file. */
class SideWords {
    var cues by mutableStateOf<List<Cue>>(emptyList())
        private set

    fun off() {
        cues = emptyList()
    }

    suspend fun loadFile(shell: Shell, fileId: String?) {
        if (fileId.isNullOrBlank()) {
            cues = emptyList()
            return
        }
        val body = shell.read("/v1/subtitles/$fileId", SubtitleBody::parseFrom)
        cues = body?.cuesList.orEmpty()
    }
}

fun cueAt(cues: List<Cue>, ms: Long): Cue? =
    cues.firstOrNull { ms >= it.startMs && ms < it.endMs }

/** How the line of the moment is drawn: its size against the middle one, its ink and its plate. */
data class SideLook(val scale: Float, val yellow: Boolean, val dark: Float)

/** The look saved in Settings, as `SubtitleStyleConfig` in `Subtitles.swift` reads it. */
fun sideLook(style: Map<String, String>) = SideLook(
    scale = when (style["size"]) {
        "0" -> 0.8f
        "2" -> 1.3f
        else -> 1f
    },
    yellow = isYellow(style["color"].orEmpty()),
    dark = if (style["background"] == "black") 0.92f else 0.6f,
)

/** The line of the moment, drawn over the picture. */
@Composable
fun BoxScope.SideLine(
    words: SideWords,
    shell: Shell,
    positionMs: Long,
    playing: Boolean,
    raised: Boolean,
    look: SideLook = sideLook(emptyMap()),
) {
    var line by remember { mutableStateOf<String?>(null) }
    val latestPos by rememberUpdatedState(positionMs)
    fun currentMs(): Long {
        val live = shell.player.now()
        return if (live > 0L) live else latestPos
    }
    LaunchedEffect(words.cues, playing) {
        if (words.cues.isEmpty()) {
            line = null
            return@LaunchedEffect
        }
        line = cueAt(words.cues, currentMs())?.text?.takeIf { it.isNotBlank() }
        if (playing) {
            while (true) {
                delay(POLL_MS)
                line = cueAt(words.cues, currentMs())?.text?.takeIf { it.isNotBlank() }
            }
        }
    }
    LaunchedEffect(words.cues, positionMs, playing) {
        if (!playing) {
            line = if (words.cues.isEmpty()) null else cueAt(words.cues, currentMs())?.text?.takeIf { it.isNotBlank() }
        }
    }
    line?.let {
        Box(
            Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = (if (raised) RAISED else RESTING).ref)
                .widthIn(max = 1500.ref)
                .background(Color.Black.copy(alpha = look.dark), shapeOf(Round.chip))
                .padding(horizontal = 20.ref, vertical = 8.ref),
        ) {
            Text(
                it,
                color = if (look.yellow) Color.Yellow else Color.White,
                fontSize = 40.refType * look.scale,
                lineHeight = 50.refType * look.scale,
                textAlign = TextAlign.Center,
            )
        }
    }
}
