package streams.phone

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.unit.Dp
import contract.v1.Section
import contract.v1.SectionKind
import streams.shared.Accent
import streams.shared.Join
import streams.shared.decoration

/** The small pictures of the New & Popular pills: a calendar, a flame and a spark. */
enum class PillArt {
    CALENDAR,
    FLAME,
    SPARK,
    ;

    companion object {
        /**
         * A chart has a flame, titles still to come a calendar, the rest a spark. Read from what the
         * section is, never from its words.
         */
        fun of(section: Section): PillArt = when {
            section.kind == SectionKind.SECTION_KIND_RANKED -> FLAME
            "coming" in section.id || "wait" in section.id -> CALENDAR
            else -> SPARK
        }
    }
}


private val Warm = mix(turn(Accent, Join, 0.8f), Join, 0.25f)
private val Hot = mix(Join, Color.White, 0.12f)
private val Pale = mix(Accent, Color.White, 0.55f)
private val Blush = mix(turn(Accent, Join, 0.42f), Color.White, 0.18f)

/** Light from the top left to the foot, the same on every picture so they read as one set. */
private fun fall(box: Rect, colours: List<Color>) =
    Brush.linearGradient(colours, box.topLeft, Offset(box.right * 0.7f + box.left * 0.3f, box.bottom))

/** Drawn on a square of 100 from the brand's two colours, so a new brand.json repaints it. The same on a page that runs from the right. */
@Composable
fun PillArtwork(art: PillArt, size: Dp) {
    Canvas(Modifier.size(size).decoration()) {
        scale(this.size.width / 100f, this.size.height / 100f, Offset.Zero) {
            when (art) {
                PillArt.CALENDAR -> calendar()
                PillArt.FLAME -> flame()
                PillArt.SPARK -> spark()
            }
        }
    }
}

private fun DrawScope.calendar() {
    val page = Rect(14f, 20f, 86f, 88f)
    drawRoundRect(fall(page, listOf(Color.White, Pale)), page.topLeft, page.size, CornerRadius(11f))
    val whole = Path().apply { addRoundRect(RoundRect(page, CornerRadius(11f))) }
    clipPath(whole) { drawRect(fall(Rect(14f, 20f, 86f, 40f), listOf(Blush, Warm)), Offset(14f, 20f), Size(72f, 20f)) }
    for (x in listOf(30f, 64f)) drawRoundRect(mix(Accent, Color.White, 0.2f), Offset(x, 11f), Size(7f, 18f), CornerRadius(3.5f))
    drawPath(
        Path().apply {
            moveTo(42f, 50f)
            lineTo(42f, 78f)
            lineTo(65f, 64f)
            close()
        },
        Accent,
    )
}

private fun DrawScope.flame() {
    val outer = Path().apply {
        moveTo(52f, 8f)
        cubicTo(56f, 28f, 82f, 36f, 82f, 60f)
        cubicTo(82f, 80f, 68f, 92f, 50f, 92f)
        cubicTo(32f, 92f, 18f, 80f, 18f, 60f)
        cubicTo(18f, 48f, 24f, 40f, 32f, 34f)
        cubicTo(32f, 42f, 36f, 46f, 40f, 46f)
        cubicTo(48f, 38f, 46f, 20f, 52f, 8f)
    }
    drawPath(outer, fall(Rect(18f, 8f, 82f, 92f), listOf(Hot, turn(Join, Accent, 0.2f), Warm)))
    val inner = Path().apply {
        moveTo(52f, 48f)
        cubicTo(54f, 57f, 66f, 60f, 66f, 72f)
        cubicTo(66f, 81f, 59f, 86f, 50f, 86f)
        cubicTo(41f, 86f, 34f, 81f, 34f, 72f)
        cubicTo(34f, 62f, 49f, 60f, 52f, 48f)
    }
    drawPath(inner, Brush.linearGradient(listOf(Color.White, mix(Warm, Color.White, 0.45f)), Offset(50f, 48f), Offset(50f, 88f)))
}

private fun DrawScope.spark() {
    val big = Path().apply {
        moveTo(44f, 10f)
        quadraticTo(48f, 50f, 80f, 54f)
        quadraticTo(48f, 58f, 44f, 94f)
        quadraticTo(40f, 58f, 8f, 54f)
        quadraticTo(40f, 50f, 44f, 10f)
    }
    drawPath(big, fall(Rect(8f, 10f, 80f, 94f), listOf(mix(Accent, Color.White, 0.4f), Accent, Warm)))
    val small = Path().apply {
        moveTo(78f, 6f)
        quadraticTo(79f, 23f, 94f, 24f)
        quadraticTo(79f, 25f, 78f, 42f)
        quadraticTo(77f, 25f, 62f, 24f)
        quadraticTo(77f, 23f, 78f, 6f)
    }
    drawPath(small, Blush)
}
