package streams.phone

import android.graphics.Bitmap
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlin.math.floor
import kotlin.math.pow
import streams.shared.PhoneBack as Back

// The colour a main page takes from its billboard, and how both it and the pinned header answer the
// page's scroll. Read off the owner's five frames of the reference on a phone (2026-12-27, 900 px
// for 421.5 dp, the side gutters sampled at eight heights): the colour stays where it is on the
// screen while the page moves over it, is a dark grey brown at the start edge and lighter at the
// end edge, reaches the page's own colour about 800 dp down, and dims to nothing by the time the billboard has
// gone. The header is a sheet of the page's colour over it: clear until the page has moved 52 dp,
// then evenly more solid, and whole at 200 dp.

/**
 * The light (relative luminance) the colour has at the page's two sides. The end side is the
 * brightest the chips' grey words still read at, 4.5 to 1, on a chip's own white film.
 */
private const val START_LIGHT = 0.011
private const val END_LIGHT = 0.040

/** The strongest the colour may be, and the most a dark picture's colour is lifted. */
private const val MOST_COLOUR = 0.45
private const val MOST_LIFT = 3.0

/** Where the header starts to darken and where it is black; where the colour has gone. */
private val HeaderClear = 52.dp
private val HeaderBlack = 200.dp
private val ColourWhole = 120.dp
private val ColourGone = 520.dp

private fun roundByte(unit: Double): Int = floor(unit * 255.0 + 0.5).toInt().coerceIn(0, 255)

private fun srgbToLinear(v: Double): Double =
    if (v <= 0.04045) v / 12.92 else ((v + 0.055) / 1.055).pow(2.4)

private fun linearToSrgb(v: Double): Double {
    val l = v.coerceIn(0.0, 1.0)
    return if (l <= 0.0031308) l * 12.92 else 1.055 * l.pow(1.0 / 2.4) - 0.055
}

/**
 * Deterministic 12-bin chroma-weighted dominant hue extraction over RGBA bytes.
 * Shared identically across Android (`Ambient.kt`), iPhone (`Ambient.swift`), and Harmony (`Ambient.ets`)
 * so the same hero picture yields the exact same two ambient colours on every phone app.
 */
internal fun pickHeroColor(rgba: ByteArray): Color {
    val count = rgba.size / 4
    if (count <= 0) return Color.Black
    val hues = Array(12) { DoubleArray(4) }
    var sumR = 0.0
    var sumG = 0.0
    var sumB = 0.0
    for (i in 0 until count) {
        val r = (rgba[i * 4].toInt() and 0xFF) / 255.0
        val g = (rgba[i * 4 + 1].toInt() and 0xFF) / 255.0
        val b = (rgba[i * 4 + 2].toInt() and 0xFF) / 255.0
        sumR += r
        sumG += g
        sumB += b
        val most = maxOf(r, g, b)
        val least = minOf(r, g, b)
        val colour = most - least
        if (colour <= 0.0) continue
        val sixth = when (most) {
            r -> {
                val s = (g - b) / colour
                if (s < 0.0) s + 6.0 else s
            }
            g -> (b - r) / colour + 2.0
            else -> (r - g) / colour + 4.0
        }
        val hue = (floor(sixth * 2.0).toInt() % 12).coerceIn(0, 11)
        hues[hue][0] += colour
        hues[hue][1] += r * colour
        hues[hue][2] += g * colour
        hues[hue][3] += b * colour
    }
    var best = hues[0]
    for (h in 1 until 12) {
        if (hues[h][0] > best[0]) best = hues[h]
    }
    val (r, g, b) = if (best[0] / count < 0.01) {
        Triple(sumR / count, sumG / count, sumB / count)
    } else {
        Triple(best[1] / best[0], best[2] / best[0], best[3] / best[0])
    }
    return Color(roundByte(r), roundByte(g), roundByte(b))
}

/** Downsamples [bitmap] to 32x18 sRGB RGBA and runs [pickHeroColor]. */
internal fun pickHeroColor(bitmap: Bitmap): Color {
    val safe = if (bitmap.config == Bitmap.Config.ARGB_8888) bitmap else bitmap.copy(Bitmap.Config.ARGB_8888, false)
    val scaled = Bitmap.createScaledBitmap(safe, 32, 18, true)
    val argb = IntArray(32 * 18)
    scaled.getPixels(argb, 0, 32, 0, 0, 32, 18)
    if (scaled !== safe) scaled.recycle()
    if (safe !== bitmap) safe.recycle()
    val rgba = ByteArray(32 * 18 * 4)
    for (i in argb.indices) {
        val p = argb[i]
        rgba[i * 4] = ((p ushr 16) and 0xFF).toByte()
        rgba[i * 4 + 1] = ((p ushr 8) and 0xFF).toByte()
        rgba[i * 4 + 2] = (p and 0xFF).toByte()
        rgba[i * 4 + 3] = ((p ushr 24) and 0xFF).toByte()
    }
    return pickHeroColor(rgba)
}

/** [color], a picture's own, held to [light] and to a quiet strength, so no artwork lights the page up. */
internal fun ambient(color: Color, light: Float): Color = ambient(color, light.toDouble())

internal fun ambient(color: Color, light: Double): Color {
    val r = roundByte(color.red.toDouble()) / 255.0
    val g = roundByte(color.green.toDouble()) / 255.0
    val b = roundByte(color.blue.toDouble()) / 255.0
    val most = maxOf(r, g, b)
    val least = minOf(r, g, b)
    if (most <= 0.0) return Color.Black
    val strength = (most - least) / most
    val keep = if (strength > MOST_COLOUR) MOST_COLOUR / strength else 1.0
    val lr = srgbToLinear(most - (most - r) * keep)
    val lg = srgbToLinear(most - (most - g) * keep)
    val lb = srgbToLinear(most - (most - b) * keep)
    val lum = 0.2126 * lr + 0.7152 * lg + 0.0722 * lb
    if (lum <= 0.0) return Color.Black
    // Scaled as light and not as the numbers of a colour, so the hue holds while it darkens.
    val by = minOf(light / lum, MOST_LIFT)
    return Color(
        roundByte(linearToSrgb(lr * by)),
        roundByte(linearToSrgb(lg * by)),
        roundByte(linearToSrgb(lb * by)),
    )
}

/** The colour at the page's start side and at its end side. */
internal fun ambientSides(color: Color): Pair<Color, Color> = ambient(color, START_LIGHT) to ambient(color, END_LIGHT)

/** How far the page has moved while its first item is on it, in pixels; endless once that has gone. */
internal fun LazyListState.moved(): Float =
    if (firstVisibleItemIndex == 0) firstVisibleItemScrollOffset.toFloat() else Float.MAX_VALUE

/**
 * From 0 to 1 while the page moves from [from] to [to]. A page whose first item is shorter than
 * [to] does the same over that item's height, so nothing jumps as the item leaves.
 */
private fun LazyListState.along(density: Density, from: Dp, to: Dp): Float {
    val moved = moved()
    val high = layoutInfo.visibleItemsInfo.firstOrNull { it.index == 0 }?.size?.toFloat()
        ?: return if (moved > 0f) 1f else 0f
    val end = with(density) { minOf(to.toPx(), high) }
    val start = end * (from / to)
    return ((moved - start) / (end - start)).coerceIn(0f, 1f)
}

/**
 * How black the pinned header is: by how far the page has moved, and also by how much of the page
 * the chips stand over. Chips pulled back down near the top of a page would otherwise lie on the
 * billboard's bare picture, whatever its brightness. On the way up they never lie over anything, so
 * only the page's own move counts then.
 */
internal fun headerBlack(list: LazyListState, chips: ChipSlide, density: Density): Float =
    maxOf(list.along(density, HeaderClear, HeaderBlack), chips.over(density))

/** How much of the page's colour has gone. */
internal fun colourGone(list: LazyListState, density: Density): Float = list.along(density, ColourWhole, ColourGone)

/** The billboard's colour behind the top of a page. The scroll is read while drawing, so moving the page composes nothing. */
internal fun Modifier.ambientWash(color: () -> Color, list: LazyListState): Modifier = drawBehind {
    val gone = colourGone(list, this)
    if (gone >= 1f) return@drawBehind
    val (start, end) = ambientSides(color())
    val across = if (layoutDirection == LayoutDirection.Rtl) listOf(end, start) else listOf(start, end)
    drawRect(Brush.horizontalGradient(across))
    drawRect(
        Brush.verticalGradient(
            0f to Color.Transparent,
            0.20f to Color.Transparent,
            0.45f to Back.copy(alpha = 0.26f),
            0.72f to Back.copy(alpha = 0.60f),
            1f to Back,
        ),
    )
    if (gone > 0f) drawRect(Back, alpha = gone)
}
