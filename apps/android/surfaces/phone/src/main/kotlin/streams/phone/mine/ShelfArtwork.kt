package streams.phone.mine

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import streams.shared.Accent
import streams.shared.Join
import streams.shared.decoration

/** The personal-library empty-state illustrations, drawn in Streams brand blues and white. */
enum class ShelfArt {
    CLOCK,
    CHEST,
    THUMBS_UP,
}

private val BrandGlow = Color(0xFF60A5FA)
private val BrandSoft = Color(0xFF3B82F6)
private val BrandBright = Color(0xFF2563EB)
private val BrandDeep = Color(0xFF1D4ED8)
private val BrandActive = Color(0xFF1E3A8A)

/**
 * Vector illustrations for empty personal shelves (Continue Watching clock, My List chest,
 * Liked titles thumbs-up), ported directly from the original Streams shelf artwork using brand
 * blue tokens and white highlights.
 */
@Composable
fun ShelfArtwork(
    art: ShelfArt,
    modifier: Modifier = Modifier,
    size: Dp = 72.dp,
) {
    Canvas(modifier.size(size).decoration()) {
        val sx = this.size.width / 80f
        val sy = this.size.height / 80f
        fun p(x: Float, y: Float) = Offset(x * sx, y * sy)
        fun s(w: Float, h: Float) = Size(w * sx, h * sy)

        when (art) {
            ShelfArt.CLOCK -> {
                drawCircle(
                    brush = Brush.radialGradient(
                        colors = listOf(BrandGlow, BrandDeep),
                        center = p(28f, 24f),
                        radius = 64f * sx,
                    ),
                    radius = 34f * sx,
                    center = p(40f, 40f),
                )
                drawCircle(
                    color = Color.White.copy(alpha = 0.35f),
                    radius = 27f * sx,
                    center = p(40f, 40f),
                    style = Stroke(width = 2f * sx),
                )
                val tick = Color.White.copy(alpha = 0.8f)
                val tickStroke = 2f * sx
                drawLine(tick, p(40f, 17f), p(40f, 21f), tickStroke, StrokeCap.Round)
                drawLine(tick, p(40f, 59f), p(40f, 63f), tickStroke, StrokeCap.Round)
                drawLine(tick, p(17f, 40f), p(21f, 40f), tickStroke, StrokeCap.Round)
                drawLine(tick, p(59f, 40f), p(63f, 40f), tickStroke, StrokeCap.Round)
                drawLine(Color.White, p(40f, 40f), p(40f, 25f), 3.5f * sx, StrokeCap.Round)
                drawLine(Color.White, p(40f, 40f), p(52f, 46f), 3.5f * sx, StrokeCap.Round)
                drawCircle(Color.White, radius = 3.5f * sx, center = p(40f, 40f))
            }

            ShelfArt.CHEST -> {
                val lid = Path().apply {
                    moveTo(12f * sx, 38f * sy)
                    cubicTo(12f * sx, 22f * sy, 24f * sx, 14f * sy, 40f * sx, 14f * sy)
                    cubicTo(56f * sx, 14f * sy, 68f * sx, 22f * sy, 68f * sx, 38f * sy)
                    close()
                }
                drawPath(
                    path = lid,
                    brush = Brush.verticalGradient(listOf(BrandSoft, Accent), 14f * sy, 38f * sy),
                )
                drawRoundRect(
                    brush = Brush.verticalGradient(listOf(BrandBright, BrandDeep), 38f * sy, 68f * sy),
                    topLeft = p(12f, 38f),
                    size = s(56f, 30f),
                    cornerRadius = CornerRadius(5f * sx, 5f * sy),
                )
                drawRect(
                    color = Color.White.copy(alpha = 0.35f),
                    topLeft = p(12f, 34f),
                    size = s(56f, 8f),
                )
                drawRoundRect(
                    color = Color.White.copy(alpha = 0.9f),
                    topLeft = p(33f, 40f),
                    size = s(14f, 16f),
                    cornerRadius = CornerRadius(3f * sx, 3f * sy),
                )
                drawCircle(BrandActive, radius = 2.6f * sx, center = p(40f, 47f))
                // Two subtle four-point sparkles above the chest.
                drawSparkle(p(60f, 17f), 7f * sx)
                drawSparkle(p(20f, 31f), 4.8f * sx)
            }

            ShelfArt.THUMBS_UP -> {
                val grad = Brush.verticalGradient(listOf(BrandGlow, BrandActive), 14f * sy, 68f * sy)
                drawRoundRect(
                    brush = grad,
                    topLeft = p(14f, 36f),
                    size = s(12f, 32f),
                    cornerRadius = CornerRadius(3f * sx, 3f * sy),
                )
                val hand = Path().apply {
                    moveTo(30f * sx, 36f * sy)
                    cubicTo(38f * sx, 30f * sy, 40f * sx, 22f * sy, 40f * sx, 14f * sy)
                    cubicTo(47f * sx, 14f * sy, 52f * sx, 20f * sy, 50f * sx, 30f * sy)
                    lineTo(49f * sx, 34f * sy)
                    lineTo(64f * sx, 34f * sy)
                    cubicTo(70f * sx, 34f * sy, 73f * sx, 39f * sy, 71f * sx, 45f * sy)
                    lineTo(67f * sx, 62f * sy)
                    cubicTo(66f * sx, 66f * sy, 63f * sx, 68f * sy, 59f * sx, 68f * sy)
                    lineTo(30f * sx, 68f * sy)
                    close()
                }
                drawPath(path = hand, brush = grad)
                drawLine(
                    color = Color.White.copy(alpha = 0.35f),
                    start = p(30f, 40f),
                    end = p(30f, 66f),
                    strokeWidth = 2f * sx,
                    cap = StrokeCap.Round,
                )
            }
        }
    }
}

private fun androidx.compose.ui.graphics.drawscope.DrawScope.drawSparkle(center: Offset, r: Float) {
    val inner = r * 0.28f
    val path = Path().apply {
        moveTo(center.x, center.y - r)
        lineTo(center.x + inner, center.y - inner)
        lineTo(center.x + r, center.y)
        lineTo(center.x + inner, center.y + inner)
        lineTo(center.x, center.y + r)
        lineTo(center.x - inner, center.y + inner)
        lineTo(center.x - r, center.y)
        lineTo(center.x - inner, center.y - inner)
        close()
    }
    drawPath(path, Color.White, style = Stroke(width = 0.5f, join = StrokeJoin.Round))
    drawPath(path, Color.White)
}
