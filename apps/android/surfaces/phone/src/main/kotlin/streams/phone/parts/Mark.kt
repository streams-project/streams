package streams.phone

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import kotlin.math.roundToInt
import streams.shared.BIG
import streams.shared.MARK_H
import streams.shared.openingArtAt

/**
 * The brand's mark, [size] square, from the art the opening already ships (`opening.json`, made
 * from the brand's own `mark.svg`). It is in the app, so the page never opens on a gap where the
 * mark should be, as it did while this was a picture asked of the server. The mark is a logo and
 * does not turn with the reading direction; only its place does.
 */
@Composable
fun Mark(size: Dp, modifier: Modifier = Modifier) {
    val resources = LocalContext.current.resources
    Spacer(
        modifier.size(size).drawWithCache {
            val box = this.size
            // `openingArtAt` makes room for the opening's largest moment, `BIG` and its settle, which a
            // resting mark does not have: without that the pictures come out at the size drawn.
            val art = openingArtAt(resources, box.height / MARK_H / (BIG * 1.03f))
            // The pictures hold the mark and a little room around it, both parts on one grid.
            val fit = minOf(box.width / art.markWide, box.height / MARK_H) * art.unit / art.bake
            val whole = IntSize((art.arrow.width * fit).roundToInt(), (art.arrow.height * fit).roundToInt())
            val corner = IntOffset(((box.width - whole.width) / 2).roundToInt(), ((box.height - whole.height) / 2).roundToInt())
            onDrawBehind {
                drawImage(art.ribbon, dstOffset = corner, dstSize = whole, filterQuality = FilterQuality.High)
                drawImage(art.arrow, dstOffset = corner, dstSize = whole, filterQuality = FilterQuality.High)
            }
        },
    )
}
