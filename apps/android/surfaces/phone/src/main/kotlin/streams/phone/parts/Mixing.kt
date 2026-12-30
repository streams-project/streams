package streams.phone

import androidx.compose.ui.graphics.Color
import kotlin.math.floor

/** A colour part of the way from one of the brand's to another, by their red, green and blue. */
internal fun mix(from: Color, to: Color, part: Float) = Color(
    from.red + (to.red - from.red) * part,
    from.green + (to.green - from.green) * part,
    from.blue + (to.blue - from.blue) * part,
)

/** The hue in turns, the strength and the brightness of a colour. */
private fun wheel(of: Color): Triple<Float, Float, Float> {
    val most = maxOf(of.red, of.green, of.blue)
    val span = most - minOf(of.red, of.green, of.blue)
    val hue = when {
        span == 0f -> 0f
        most == of.red -> (of.green - of.blue) / span / 6f
        most == of.green -> ((of.blue - of.red) / span + 2f) / 6f
        else -> ((of.red - of.green) / span + 4f) / 6f
    }
    return Triple(hue - floor(hue), if (most == 0f) 0f else span / most, most)
}

/**
 * A colour part of the way round from one of the brand's to another, by the short way of the colour
 * wheel. Blue and red mixed straight are a dull mauve; this way they pass through violet and pink.
 */
internal fun turn(from: Color, to: Color, part: Float): Color {
    val a = wheel(from)
    val b = wheel(to)
    val way = (b.first - a.first).let { if (it > 0.5f) it - 1 else if (it < -0.5f) it + 1 else it }
    val hue = a.first + way * part
    return Color.hsv((hue - floor(hue)) * 360f, a.second + (b.second - a.second) * part, a.third + (b.third - a.third) * part)
}
