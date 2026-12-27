package streams.tv

import streams.shared.counted
import streams.shared.number
import streams.shared.fill
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import contract.v1.TitleDetail
import streams.shared.AgeInk
import streams.shared.AgeTicket
import streams.shared.Muted
import streams.shared.ref
import streams.shared.refType
import streams.tv.parts.AgeLabel

private fun formatLength(words: Map<String, String>, minutes: Long): String {
    val h = (minutes / 60).toInt()
    val m = (minutes % 60).toInt()
    return when {
        h > 0 && m > 0 -> {
            val hText = words.counted("title.length.hours", h)
            val mText = words.counted("title.length.minutes", m)
            val pattern = words["title.length.both"] ?: "{hours} {minutes}"
            pattern.replace("{hours}", hText).replace("{minutes}", mText)
        }
        h > 0 -> words.counted("title.length.hours", h)
        else -> words.counted("title.length.minutes", m)
    }
}

internal fun facts(detail: TitleDetail, words: Map<String, String>): List<String> = buildList {
    detail.genresList.firstOrNull()?.let(::add)
    if (detail.hasYear()) add(number(detail.year.toLong()))
    val seasons = detail.seasonsCount
    val minutes = detail.runtimeMin.toLong()
    when {
        seasons > 0 -> add(words.counted("title.season", seasons))
        detail.hasRuntimeMin() && minutes > 0 -> add(formatLength(words, minutes))
    }
}

/** A title's age mark: what it says in the viewer's language, and the colours of its rank. */
internal class Age(val label: String, val colours: AgeInk)

internal fun ageOf(detail: TitleDetail, words: Map<String, String>): Age? =
    detail.takeIf { it.hasAge() }?.age?.let { Age(ageWords(it.label, words), AgeInk.of(it)) }

/** A mark's label in the viewer's language and digits. Its rank is read before this, off the label as sent. */
internal fun ageWords(label: String, words: Map<String, String>): String = words["age.$label"] ?: number(label)

/**
 * The line of facts about a title, in one order on every screen: genre, year, length, age. The age
 * is a ticket and not a word, so it stands apart by its shape and takes no dot.
 * Uses [FlowRow] with unbreakable tokens so compact age ratings like `TV-14` never split mid-token
 * inside narrow sidebars (e.g. More Like This on 720p/1080p TVs).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Facts(detail: TitleDetail, words: Map<String, String>, modifier: Modifier = Modifier) {
    val said = facts(detail, words)
    FlowRow(
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(8.ref),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        said.forEachIndexed { index, word ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (index > 0) {
                    Box(Modifier.padding(horizontal = 14.ref).size(6.ref).background(Muted, CircleShape))
                }
                Text(word, fontSize = 24.refType, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
            }
        }
        ageOf(detail, words)?.let {
            AgeTicket(it.label, it.colours, AgeLabel.TYPE.refType, Modifier.padding(start = if (said.isEmpty()) 0.ref else AgeLabel.BEFORE.ref), 1.ref)
        }
    }
}
