package streams.shared

import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.RectF
import android.graphics.drawable.Drawable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp

/**
 * The maturity ticket: a title's age mark drawn as a cinema ticket, a solid colour with a half
 * round notch cut out of each short side so what is behind it shows through.
 *
 * Its measurements are shares of its type size, so one shape serves every place a mark is drawn.
 * They are the same shares as `.age-ticket` in `apps/web/style.css`, and `AgeTicketTest` holds the
 * two together.
 */
class TicketPlate(private val fill: Int, private val em: Float, private val unit: Float) : Drawable() {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val shape = Path()

    /** The rim is a hair of a design pixel, and never less than one real one. */
    private val rim = maxOf(1f, unit / 2)

    override fun onBoundsChange(bounds: android.graphics.Rect) {
        val left = bounds.left + rim
        val top = bounds.top + rim
        val right = bounds.right - rim
        val bottom = bounds.bottom - rim
        val middle = (top + bottom) / 2
        val corner = CORNER * unit
        val notch = notchOf(em)
        shape.rewind()
        shape.moveTo(left + corner, top)
        shape.lineTo(right - corner, top)
        shape.arcTo(RectF(right - 2 * corner, top, right, top + 2 * corner), 270f, 90f)
        if (notch > 0f) {
            // Turned against the outline, so the arc goes into the ticket and not out of it.
            shape.arcTo(RectF(right - notch, middle - notch, right + notch, middle + notch), 270f, -180f)
        }
        shape.arcTo(RectF(right - 2 * corner, bottom - 2 * corner, right, bottom), 0f, 90f)
        shape.arcTo(RectF(left, bottom - 2 * corner, left + 2 * corner, bottom), 90f, 90f)
        if (notch > 0f) {
            shape.arcTo(RectF(left - notch, middle - notch, left + notch, middle + notch), 90f, -180f)
        }
        shape.arcTo(RectF(left, top, left + 2 * corner, top + 2 * corner), 180f, 90f)
        shape.close()
    }

    override fun draw(canvas: Canvas) {
        // The rim first: the fill covers the inner half of the line and leaves the outer one.
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = 2 * rim
        paint.color = RIM
        canvas.drawPath(shape, paint)
        paint.style = Paint.Style.FILL
        paint.color = fill
        canvas.drawPath(shape, paint)
    }

    override fun setAlpha(alpha: Int) = Unit

    override fun setColorFilter(filter: ColorFilter?) = Unit

    @Deprecated("Deprecated in Java", ReplaceWith("PixelFormat.TRANSLUCENT"))
    override fun getOpacity(): Int = PixelFormat.TRANSLUCENT

    companion object {
        /** A ticket's height, its least width, the room beside its label and a notch, in ems. */
        const val HIGH = 1.7f
        const val LEAST_WIDE = 2.4f
        const val BESIDE = 0.85f
        const val NOTCH = 0.28f

        /** Its corners, in design pixels: crisp, and not `brand.json`'s. */
        const val CORNER = 2f

        /** The type size in real pixels under which a notch cannot be read and is left out. */
        const val NOTCH_FROM = 12f

        /** Black at .55. */
        private const val RIM = 0x8C000000.toInt()

        fun notchOf(em: Float): Float = if (em < NOTCH_FROM) 0f else em * NOTCH
    }
}

/**
 * A mark as a ticket. [label] is what it says and [colours] is its rank; [unit] is one design pixel
 * on this surface, a dp on a phone and a `ref` on a television.
 *
 * Its words run left to right on every page: a label is a mark and not a sentence, so `12+` keeps
 * its sign on the right where the page runs the other way.
 */
@Composable
fun AgeTicket(label: String, colours: AgeInk, size: TextUnit, modifier: Modifier = Modifier, unit: Dp = 1.dp) {
    val density = LocalDensity.current
    val em = with(density) { size.toPx() }
    val ticket = remember(colours, em, density, unit) { TicketPlate(colours.fill, em, with(density) { unit.toPx() }) }
    val wide = with(density) { em.toDp() }
    Box(
        modifier
            .height(wide * TicketPlate.HIGH)
            .defaultMinSize(minWidth = wide * TicketPlate.LEAST_WIDE)
            .drawBehind {
                ticket.setBounds(0, 0, this.size.width.toInt(), this.size.height.toInt())
                drawIntoCanvas { ticket.draw(it.nativeCanvas) }
            }
            .padding(horizontal = wide * TicketPlate.BESIDE),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            color = Color(colours.ink),
            fontSize = size,
            fontWeight = FontWeight.ExtraBold,
            maxLines = 1,
            softWrap = false,
            style = LocalTextStyle.current.merge(
                textDirection = TextDirection.Ltr,
                lineHeight = size,
                lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
                platformStyle = PlatformTextStyle(includeFontPadding = false),
            ),
        )
    }
}
