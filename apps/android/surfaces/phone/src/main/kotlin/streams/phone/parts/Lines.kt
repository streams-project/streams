package streams.phone

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import streams.shared.Corner
import streams.shared.Plate
import streams.shared.R
import streams.shared.decoration
import streams.shared.saysItsWords

/** The name of a group of lines. */
@Composable
internal fun GroupName(word: String) {
    Say(word, 16, Modifier.padding(start = 16.dp, end = 16.dp, top = 20.dp, bottom = 4.dp).semantics { heading() }, weight = FontWeight.Bold)
}

/** The picture at the start of a line. Those the brand has no icon for are drawn here. */
internal enum class LineMark { PAGE, ANTENNA, QUESTION }

/**
 * A line that opens something: a picture, a name, a quieter line under it and an arrow on. Edge to
 * edge it stands [card] false, a hair of ground between it and the next; in a card it stands alone.
 */
@Composable
internal fun OpenLine(mark: LineMark, name: String, help: String = "", card: Boolean = false, go: () -> Unit) {
    val shape = RoundedCornerShape(if (card) Corner.CARD.dp else 0.dp)
    Row(
        Modifier.fillMaxWidth().clip(shape).background(Plate)
            .then(if (card) Modifier.border(1.dp, Color.White.copy(alpha = 0.08f), shape) else Modifier)
            .clickable(onClick = go).saysItsWords()
            .heightIn(min = if (card) 64.dp else 59.7.dp)
            .padding(horizontal = if (card) 14.dp else 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.padding(end = if (card) 12.dp else 16.dp).size(24.dp).decoration(), contentAlignment = Alignment.Center) {
            when (mark) {
                LineMark.PAGE -> Canvas(Modifier.size(15.dp, 19.dp)) { page() }
                LineMark.ANTENNA -> Canvas(Modifier.size(22.dp, 20.dp)) { antenna(Color.White, 1.7.dp.toPx()) }
                LineMark.QUESTION -> Icon(painterResource(R.drawable.icon_question), null, Modifier.size(24.dp), tint = Color.White)
            }
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
            Say(name, 16, weight = if (card) FontWeight.Bold else FontWeight.Medium)
            if (help.isNotBlank()) Say(help, 13, ink = QuietInk, gap = 3)
        }
        Icon(painterResource(R.drawable.icon_onward), null, Modifier.padding(start = 12.dp).size(24.dp), tint = Color.White)
    }
}

private fun DrawScope.page() {
    val fold = size.width * 0.36f
    val line = Path().apply {
        moveTo(0f, 0f)
        lineTo(size.width - fold, 0f)
        lineTo(size.width, fold)
        lineTo(size.width, size.height)
        lineTo(0f, size.height)
        close()
        for (at in listOf(0.5f, 0.74f)) {
            moveTo(size.width * 0.26f, size.height * at)
            lineTo(size.width * 0.74f, size.height * at)
        }
    }
    drawPath(line, Color.White, style = Stroke(1.7.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
}

/** A mast with waves on both sides, in the box it is given. */
internal fun DrawScope.antenna(ink: Color, wide: Float) {
    val r = minOf(size.width / 2, size.height * 0.42f)
    val at = Offset(size.width / 2, r * 0.9f)
    val line = Stroke(wide, cap = StrokeCap.Round, join = StrokeJoin.Round)
    drawCircle(ink, r * 0.24f, at, style = line)
    for (reach in listOf(0.6f, 1f)) for (side in listOf(0f, 180f)) {
        drawArc(ink, side - 42f, 84f, false, at - Offset(r * reach, r * reach), Size(r * reach * 2, r * reach * 2), style = line)
    }
    drawLine(ink, at + Offset(0f, r * 0.24f), Offset(at.x, size.height), wide, StrokeCap.Round)
}
