package streams.tv

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import contract.v1.Rating
import streams.shared.Back
import streams.shared.R
import streams.shared.ref
import streams.shared.refType

/** `word` is the key of what this rating is called; the player's rating pills say the same three. */
private class Face(val rating: Rating, val plain: Int, val filled: Int, val word: String)

private val Faces = listOf(
    Face(Rating.RATING_DOWN, R.drawable.icon_thumb_down, R.drawable.icon_thumb_down_filled, "player.down"),
    Face(Rating.RATING_UP, R.drawable.icon_thumb_up, R.drawable.icon_thumb_up_filled, "player.up"),
    Face(Rating.RATING_LOVE, R.drawable.icon_love, R.drawable.icon_love_filled, "player.love"),
)

/** How many ratings the row offers. */
val ReactionCount = Faces.size

/** The rating at a place in the row. */
fun reactionAt(index: Int): Rating = Faces[index].rating

/**
 * What the rating at a place in the row is called, in the viewer's language. Three faces and no
 * words at all is the clearest case on this surface of a control a person cannot hear.
 */
fun reactionWord(index: Int, words: Map<String, String>): String =
    Faces.getOrNull(index)?.let { words[it.word] }.orEmpty()

/** Three ways to rate a title. `focus` is -1 when the row has no focus. */
@Composable
fun Reactions(chosen: Rating?, focus: Int, left: Int, top: Int, words: Map<String, String> = emptyMap()) {
    val focusedLabel = Faces.getOrNull(focus)?.let { words[it.word] }.orEmpty()
    if (focus in Faces.indices && focusedLabel.isNotEmpty()) {
        val density = LocalDensity.current
        val centerPx = with(density) { (left + focus * 90 + 32).ref.roundToPx() }
        val minXPx = with(density) { PAGE_EDGE.ref.roundToPx() }
        Layout(
            modifier = Modifier.offset(0.ref, (top - 66).ref),
            content = {
                Box(
                    Modifier
                        .height(46.ref)
                        .background(Color.White, CircleShape)
                        .padding(horizontal = 22.ref),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        focusedLabel,
                        color = Back,
                        fontSize = 24.refType,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
                Canvas(Modifier.size(16.ref, 9.ref)) {
                    val path = Path().apply {
                        moveTo(0f, 0f)
                        lineTo(size.width, 0f)
                        lineTo(size.width / 2f, size.height)
                        close()
                    }
                    drawPath(path, Color.White)
                }
            },
        ) { measurables, constraints ->
            val pill = measurables[0].measure(constraints.copy(minWidth = 0, minHeight = 0))
            val tip = measurables[1].measure(constraints.copy(minWidth = 0, minHeight = 0))
            val pillX = maxOf(minXPx, centerPx - pill.width / 2)
            val tipX = (centerPx - tip.width / 2).coerceIn(pillX + tip.width, pillX + pill.width - tip.width * 2)
            layout(pillX + pill.width, pill.height + tip.height) {
                pill.placeRelative(pillX, 0)
                tip.placeRelative(tipX, pill.height - 1)
            }
        }
    }
    Faces.forEachIndexed { index, face ->
        val on = index == focus
        Box(
            Modifier
                .offset((left + index * 90).ref, top.ref)
                .size(64.ref)
                .background(if (on) Color.White else Color.Transparent, CircleShape)
                .says(words[face.word], on),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                painterResource(if (chosen == face.rating) face.filled else face.plain),
                null,
                Modifier.size(38.ref),
                tint = if (on) Back else Color.White,
            )
        }
    }
}
