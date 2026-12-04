package streams.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import contract.v1.HelpBlock
import contract.v1.HelpBlockKind
import contract.v1.HelpLine
import contract.v1.HelpSection
import streams.shared.ref
import streams.shared.refType

private fun marked(line: HelpLine): AnnotatedString = buildAnnotatedString {
    line.runsList.forEach { run ->
        if (run.bold == true) {
            withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(run.text) }
        } else {
            append(run.text)
        }
    }
}

@Composable
private fun Words(line: HelpLine, modifier: Modifier = Modifier) {
    Text(marked(line), modifier, fontSize = 30.refType, lineHeight = 44.refType, color = Color.White.copy(alpha = 0.9f))
}

@Composable
private fun Marked(lines: List<HelpLine>, mark: (Int) -> String) {
    Column(verticalArrangement = Arrangement.spacedBy(12.ref)) {
        lines.forEachIndexed { index, line ->
            Row {
                Text(mark(index), Modifier.width(52.ref), fontSize = 30.refType, lineHeight = 44.refType, fontWeight = FontWeight.Bold)
                Words(line)
            }
        }
    }
}

@Composable
private fun Block(block: HelpBlock) {
    val lines = block.linesList
    when (block.kind) {
        HelpBlockKind.HELP_BLOCK_KIND_HEADING -> Text(
            lines.firstOrNull()?.let(::marked) ?: AnnotatedString(""),
            fontSize = 36.refType,
            fontWeight = FontWeight.Bold,
        )
        HelpBlockKind.HELP_BLOCK_KIND_STEPS -> Marked(lines) { "${it + 1}." }
        HelpBlockKind.HELP_BLOCK_KIND_LIST -> Marked(lines) { "•" }
        HelpBlockKind.HELP_BLOCK_KIND_NOTE -> Box(
            Modifier
                .background(Color.White.copy(alpha = 0.1f), shapeOf(Round.field))
                .padding(24.ref),
        ) { lines.firstOrNull()?.let { Words(it) } }
        HelpBlockKind.HELP_BLOCK_KIND_PARAGRAPH -> lines.firstOrNull()?.let { Words(it) }
        // The actions are for apps that have them, and folds stay open on a television.
        else -> Unit
    }
}

/** The sections of an article or policy, as every family receives them from the server. */
@Composable
fun HelpBody(sections: List<HelpSection>, modifier: Modifier = Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(28.ref)) {
        sections.forEach { section ->
            section.title?.let { Text(it, fontSize = 36.refType, fontWeight = FontWeight.Bold) }
            section.blocksList.forEach { Block(it) }
        }
    }
}
