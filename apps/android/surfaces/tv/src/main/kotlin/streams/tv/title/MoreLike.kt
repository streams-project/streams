package streams.tv

import streams.shared.titleAddress
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import contract.v1.TitleDetail
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Back
import streams.shared.ref
import streams.shared.refType

/** Titles like this one, as portrait posters to the right of its name. */
@Composable
internal fun MoreLike(
    shell: Shell,
    seen: Seen,
    data: TitleDetail,
    memory: TitleMemory? = null,
    leave: () -> Unit,
) {
    val tiles = data.moreLikeThisList
    var at by remember { mutableIntStateOf(if (tiles.isEmpty()) 0 else (memory?.moreAt ?: 0).coerceIn(0, tiles.lastIndex)) }
    BackHandler(onBack = leave)
    val here = tiles.getOrNull(at)?.name ?: seen.words["title.more_like"]
    Box(
        Modifier.fillMaxSize().background(Back).remote(here.orEmpty()) { word ->
            when (word) {
                Word.OK -> tiles.getOrNull(at)?.let {
                    memory?.moreAt = at
                    shell.go(titleAddress(it.title))
                }
                Word.BACK -> leave()
                // The first column sits at the title's name: Left there returns to the title.
                Word.LEFT -> if (tiles.isEmpty() || at % POSTERS_ACROSS == 0) leave() else {
                    at = gridMove(at, word, tiles.lastIndex)
                    memory?.moreAt = at
                }
                else -> if (tiles.isNotEmpty()) {
                    at = gridMove(at, word, tiles.lastIndex)
                    memory?.moreAt = at
                }
            }
            true
        },
    ) {
        PosterGrid(tiles, at, 566, 232, words = seen.words)
        // The facts follow the name, however many lines it takes.
        Column(Modifier.offset(PAGE_EDGE.ref, 70.ref).width(440.ref), verticalArrangement = Arrangement.spacedBy(20.ref)) {
            Text(
                data.name,
                fontSize = 56.refType,
                lineHeight = 62.refType,
                fontWeight = FontWeight.ExtraBold,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
                style = storyStyle(),
            )
            Facts(data, seen.words)
        }
        Text(seen.words["title.more_like"].orEmpty(), Modifier.offset(566.ref, 150.ref), fontSize = 40.refType)
    }
}
