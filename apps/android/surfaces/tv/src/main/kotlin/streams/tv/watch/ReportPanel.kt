package streams.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import streams.shared.Back
import streams.shared.Plate
import streams.shared.REPORT_HEADING
import streams.shared.REPORT_SENT
import streams.shared.Trouble
import streams.shared.ref
import streams.shared.refType

private enum class Stands { CHOOSING, SENDING, SENT, FAILED }

/** The report over a film: which kind the remote is on, and how sending it went. OK on a kind sends it. */
internal class ReportState {
    var open by mutableStateOf(false)
    private var at by mutableIntStateOf(0)
    private var stands by mutableStateOf(Stands.CHOOSING)

    /** Which opening or sending an answer belongs to: one that comes late says nothing. */
    private var turn = 0

    fun show() {
        at = 0
        stands = Stands.CHOOSING
        turn += 1
        open = true
    }

    fun press(word: Word, send: (Trouble, answered: (Boolean) -> Unit) -> Unit) {
        when {
            word == Word.BACK -> open = false
            stands == Stands.SENT -> if (word == Word.OK) open = false
            stands == Stands.SENDING -> Unit
            word == Word.UP -> at = (at - 1).coerceAtLeast(0)
            word == Word.DOWN -> at = (at + 1).coerceAtMost(Trouble.entries.lastIndex)
            word == Word.OK -> {
                stands = Stands.SENDING
                val mine = ++turn
                send(Trouble.entries[at]) { good ->
                    if (open && mine == turn) stands = if (good) Stands.SENT else Stands.FAILED
                }
            }
        }
    }

    fun saying(words: Map<String, String>): String? = when (stands) {
        Stands.SENT -> words[REPORT_SENT]
        Stands.FAILED -> sayBoth(words["problem-failed"], words[Trouble.entries[at].word])
        else -> words[Trouble.entries[at].word]
    }

    @Composable
    fun Panel(words: Map<String, String>) {
        val panelShape = shapeOf(Round.panel)
        Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.82f)), contentAlignment = Alignment.Center) {
            Column(
                Modifier
                    .width(760.ref)
                    .clip(panelShape)
                    .background(Plate.copy(alpha = 0.96f), panelShape)
                    .border(2.ref, Color.White.copy(alpha = 0.14f), panelShape)
                    .padding(44.ref),
                verticalArrangement = Arrangement.spacedBy(8.ref),
            ) {
                Text(words[REPORT_HEADING].orEmpty(), Modifier.padding(horizontal = 24.ref), fontSize = 34.refType, fontWeight = FontWeight.Bold)
                if (stands == Stands.SENT) {
                    Line(words[REPORT_SENT].orEmpty(), false)
                } else {
                    Trouble.entries.forEachIndexed { index, kind -> Line(words[kind.word].orEmpty(), index == at) }
                    if (stands == Stands.FAILED) Line(words["problem-failed"].orEmpty(), false)
                }
            }
        }
    }

    @Composable
    private fun Line(text: String, on: Boolean) {
        Box(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 64.ref)
                .background(if (on) Color.White else Color.Transparent, shapeOf(Round.field))
                .padding(horizontal = 24.ref, vertical = 12.ref),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(text, fontSize = 30.refType, fontWeight = if (on) FontWeight.Bold else FontWeight.Normal, color = if (on) Back else Color.White)
        }
    }
}
