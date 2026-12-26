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
import streams.shared.Muted
import streams.shared.ref
import streams.shared.refType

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
    detail.takeIf { it.hasAge() }?.age?.let {
        val translated = words["age.${it.label}"] ?: number(it.label)
        add(translated)
    }
}

/**
 * The line of facts about a title, in one order on every screen: genre, year, length, age.
 * Uses [FlowRow] with unbreakable tokens so compact age ratings like `TV-14` never split mid-token
 * inside narrow sidebars (e.g. More Like This on 720p/1080p TVs).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Facts(detail: TitleDetail, words: Map<String, String>, modifier: Modifier = Modifier) {
    FlowRow(
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(8.ref),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        facts(detail, words).forEachIndexed { index, word ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (index > 0) {
                    Box(Modifier.padding(horizontal = 14.ref).size(6.ref).background(Muted, CircleShape))
                }
                Text(word, fontSize = 24.refType, fontWeight = FontWeight.Bold, maxLines = 1, softWrap = false)
            }
        }
    }
}
