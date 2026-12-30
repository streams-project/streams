package streams.phone

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.unit.dp
import streams.shared.Accent
import streams.shared.Join
import streams.shared.PhoneBack as Back
import streams.shared.decoration

private val warm = mix(turn(Accent, Join, 0.8f), Join, 0.25f)
private val blush = mix(turn(Accent, Join, 0.42f), Color.White, 0.18f)
private val dusk = mix(turn(Accent, Join, 0.7f), Back, 0.6f)
private val pale = mix(Accent, Color.White, 0.28f)
private val deep = mix(Accent, Back, 0.55f)

/** Light from the top left to the foot. */
private fun fall(colours: List<Color>, box: Rect) =
    Brush.linearGradient(colours, box.topLeft, Offset(box.right * 0.7f + box.left * 0.3f, box.bottom))

/**
 * A bell, for a page with no notices on it. Drawn from the brand's two colours, their mixes, white
 * and the ground, so a new `brand.json` repaints it. It does not turn round with the language.
 */
@Composable
internal fun BellArt() {
    Canvas(Modifier.size(112.dp).decoration()) {
        scale(size.width / 100f, size.height / 100f, Offset.Zero) { bell() }
    }
}

private fun DrawScope.bell() {
    drawCircle(
        Brush.radialGradient(0f to warm.copy(alpha = 0.42f), 0.5f to Accent.copy(alpha = 0.16f), 1f to Accent.copy(alpha = 0f), center = Offset(50f, 48f), radius = 56f),
        56f,
        Offset(50f, 50f),
    )
    val clapper = Rect(40f, 72f, 60f, 90f)
    drawOval(fall(listOf(blush, warm, dusk), clapper), clapper.topLeft, clapper.size)
    val body = Path().apply {
        moveTo(50f, 12f)
        cubicTo(66f, 13f, 75f, 24f, 75f, 40f)
        cubicTo(75f, 58f, 80f, 64f, 84f, 72f)
        quadraticTo(86f, 78f, 80f, 78f)
        lineTo(20f, 78f)
        quadraticTo(14f, 78f, 16f, 72f)
        cubicTo(20f, 64f, 25f, 58f, 25f, 40f)
        cubicTo(25f, 24f, 34f, 13f, 50f, 12f)
        close()
    }
    drawPath(body, fall(listOf(pale, Accent, deep), Rect(Offset(15.5f, 12f), Size(69f, 66f))))
    val shine = Path().apply {
        moveTo(34f, 52f)
        cubicTo(34f, 38f, 36f, 27f, 45f, 22f)
    }
    drawPath(shine, Color.White.copy(alpha = 0.55f), style = Stroke(4f, cap = StrokeCap.Round))
    star(82f, 22f, 8f, 1f)
    star(14f, 34f, 4.5f, 0.8f)
}

private fun DrawScope.star(x: Float, y: Float, far: Float, strength: Float) {
    val path = Path().apply {
        moveTo(x, y - far)
        quadraticTo(x, y, x + far, y)
        quadraticTo(x, y, x, y + far)
        quadraticTo(x, y, x - far, y)
        quadraticTo(x, y, x, y - far)
        close()
    }
    drawPath(path, Color.White.copy(alpha = strength))
}
