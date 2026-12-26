package streams.shared

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import contract.v1.Image
import contract.v1.ImageRole

private fun find(images: List<Image>?, role: ImageRole): String? =
    images?.firstOrNull { it.role == role }?.url

/** The picture for a wide place. */
fun wide(images: List<Image>?): String? =
    find(images, ImageRole.IMAGE_ROLE_BACKDROP) ?: find(images, ImageRole.IMAGE_ROLE_STILL) ?: find(images, ImageRole.IMAGE_ROLE_POSTER)

/** The picture for a tall place. */
fun tall(images: List<Image>?): String? = find(images, ImageRole.IMAGE_ROLE_POSTER) ?: wide(images)

private val FallbackTones = listOf(
    Color(0xFF1A233A) to Color(0xFF111521),
    Color(0xFF1E2236) to Color(0xFF12131E),
    Color(0xFF172736) to Color(0xFF101720),
    Color(0xFF231F36) to Color(0xFF14121E),
)

/**
 * A picture filling its box, with an optional Streams typographic fallback when artwork is absent
 * or fails to load.
 *
 * Given the box's size it asks for that size, which is what lets a tile read ahead of the viewer be
 * the same tile that is drawn. Nothing fades in: the reference paints a flat tile and then the
 * artwork, with no shimmer and no crossfade.
 *
 * [says] is the words a screen reader is given for it. The default is none, which is the right
 * answer for most of them: the art inside a tile is the tile, and the tile says the title's name,
 * so the picture is decoration and marking it so keeps a reader from stopping twice on one thing
 * (`Says.kt`). A picture that is the only thing carrying its meaning passes its words here.
 */
@Composable
fun Art(
    url: String?,
    modifier: Modifier = Modifier,
    wide: Dp = Dp.Unspecified,
    high: Dp = Dp.Unspecified,
    says: String? = null,
    fallbackTitle: String? = null,
    fallbackTextSize: TextUnit = 13.sp,
) {
    val context = LocalContext.current
    val density = LocalDensity.current
    val cleanUrl = url?.takeIf { it.isNotBlank() }
    val model: Any? = if (cleanUrl == null || wide == Dp.Unspecified || high == Dp.Unspecified) {
        cleanUrl
    } else {
        val box = with(density) { wide.roundToPx() to high.roundToPx() }
        remember(context, cleanUrl, box) { sized(context, cleanUrl, box.first, box.second) }
    }
    if (fallbackTitle.isNullOrBlank()) {
        AsyncImage(model, says, modifier, contentScale = ContentScale.Crop)
        return
    }
    var loaded by remember(cleanUrl) { mutableStateOf(false) }
    val (topTone, bottomTone) = remember(fallbackTitle) {
        FallbackTones[Math.floorMod(fallbackTitle.hashCode(), FallbackTones.size)]
    }
    Box(modifier) {
        if (!loaded) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Brush.verticalGradient(listOf(topTone, bottomTone)))
                    .clearAndSetSemantics {},
            ) {
                Column(
                    Modifier
                        .align(Alignment.BottomStart)
                        .padding(12.dp),
                ) {
                    Box(
                        Modifier
                            .width(24.dp)
                            .height(3.dp)
                            .background(Accent.copy(alpha = 0.85f), CircleShape),
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = fallbackTitle,
                        color = Color.White.copy(alpha = 0.92f),
                        fontSize = fallbackTextSize,
                        fontWeight = FontWeight.Bold,
                        maxLines = 3,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
        if (model != null) {
            AsyncImage(
                model = model,
                contentDescription = says,
                modifier = Modifier.fillMaxSize(),
                contentScale = ContentScale.Crop,
                onSuccess = { loaded = true },
                onError = { loaded = false },
            )
        }
    }
}
