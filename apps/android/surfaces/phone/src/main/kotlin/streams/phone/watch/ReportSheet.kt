package streams.phone

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Corner
import streams.shared.Join
import streams.shared.Plate
import streams.shared.REPORT_HEADING
import streams.shared.REPORT_SENT
import streams.shared.Trouble
import streams.shared.reportBody
import streams.shared.reportBuild
import streams.shared.saysItsWords

private enum class Stands { CHOOSING, SENDING, SENT, FAILED }

/** The sheet over the player that says something is wrong with what is playing: `POST /v1/reports`. */
@Composable
internal fun ReportSheet(shell: Shell, seen: Seen, onDismiss: () -> Unit) {
    val words = seen.words
    val context = LocalContext.current
    var chosen by remember { mutableStateOf(Trouble.PLAYBACK) }
    var stands by remember { mutableStateOf(Stands.CHOOSING) }
    val shape = RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp)

    fun send() {
        val play = seen.play ?: return
        if (stands == Stands.SENDING) return
        stands = Stands.SENDING
        val body = reportBody(chosen, reportBuild(context, "android"), play, seen.positionMs)
        shell.send("POST", "/v1/reports", body) { status, _ ->
            stands = if (status in 200..299) Stands.SENT else Stands.FAILED
        }
    }

    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.72f))
            .pointerInput(Unit) { detectTapGestures { onDismiss() } },
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .widthIn(max = 680.dp)
                .pointerInput(Unit) { detectTapGestures {} }
                .background(Plate, shape)
                .navigationBarsPadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp, vertical = 20.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(words[REPORT_HEADING].orEmpty(), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
            if (stands == Stands.SENT) {
                Text(words[REPORT_SENT].orEmpty(), color = Color.White, fontSize = 15.sp)
                Answer(words["common.done"].orEmpty(), true, onDismiss)
            } else {
                Trouble.entries.forEach { kind ->
                    TrackOptionRow(words[kind.word].orEmpty(), kind == chosen, words["say.chosen"].orEmpty()) { chosen = kind }
                }
                if (stands == Stands.FAILED) Text(words["problem-failed"].orEmpty(), color = Join, fontSize = 14.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Answer(words["common.done"].orEmpty(), true, ::send)
                    Answer(words["common.cancel"].orEmpty(), false, onDismiss)
                }
            }
        }
    }
}

@Composable
private fun Answer(word: String, solid: Boolean, act: () -> Unit) {
    Box(
        Modifier
            .background(if (solid) Color.White else Color.White.copy(alpha = 0.16f), RoundedCornerShape(Corner.BUTTON.dp))
            .clickable(onClick = act)
            .saysItsWords()
            .padding(horizontal = 20.dp, vertical = 12.dp),
    ) {
        Text(word, color = if (solid) Color.Black else Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
    }
}
