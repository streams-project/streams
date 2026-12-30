package streams.phone

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.colorspace.ColorSpaces
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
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
private const val START_LIGHT = 0.011f
private const val END_LIGHT = 0.040f

/** The strongest the colour may be, and the most a dark picture's colour is lifted. */
private const val MOST_COLOUR = 0.45f
private const val MOST_LIFT = 3f

/** Where the header starts to darken and where it is black; where the colour has gone. */
private val HeaderClear = 52.dp
private val HeaderBlack = 200.dp
private val ColourWhole = 120.dp
private val ColourGone = 520.dp

/** [color], a picture's own, held to [light] and to a quiet strength, so no artwork lights the page up. */
internal fun ambient(color: Color, light: Float): Color {
    val most = maxOf(color.red, color.green, color.blue)
    val least = minOf(color.red, color.green, color.blue)
    if (most <= 0f) return Color.Black
    val strength = (most - least) / most
    val keep = if (strength > MOST_COLOUR) MOST_COLOUR / strength else 1f
    fun quiet(channel: Float) = most - (most - channel) * keep
    val calm = Color(quiet(color.red), quiet(color.green), quiet(color.blue))
    // Scaled as light and not as the numbers of a colour, so the hue holds while it darkens.
    val by = minOf(light / calm.luminance(), MOST_LIFT)
    val lit = calm.convert(ColorSpaces.LinearSrgb)
    return Color(
        (lit.red * by).coerceIn(0f, 1f),
        (lit.green * by).coerceIn(0f, 1f),
        (lit.blue * by).coerceIn(0f, 1f),
        1f,
        ColorSpaces.LinearSrgb,
    ).convert(ColorSpaces.Srgb)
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
