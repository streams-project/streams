package streams.phone

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.v1.DownloadOp
import contract.v1.DownloadState
import contract.v1.DownloadView
import contract.v1.Episode
import contract.v1.EpisodeRef
import contract.v1.Season
import contract.v1.TitleDetail
import streams.phone.downloads.DownloadMark
import streams.phone.downloads.DownloadSheet
import streams.phone.downloads.cardOf
import streams.phone.downloads.episodeMark
import streams.phone.downloads.savedOf
import streams.phone.downloads.stateWords
import streams.ports.ActionDownload
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.shared.Corner
import streams.shared.Raised
import streams.shared.fill
import streams.shared.read
import streams.shared.says
import streams.shared.saysItsWords

/**
 * Keeps the title here, under Play and as wide as it: a film, or the episode Play would start. Once
 * it is on the list the button says how it is doing and opens what can be done about it.
 */
@Composable
internal fun SaveButton(shell: Shell, seen: Seen, data: TitleDetail) {
    val words = seen.words
    val series = data.title.text.startsWith("tv:")
    val next = data.takeIf { it.hasResume() }?.resume?.takeIf { it.hasEpisode() }?.episode
    val season = next?.season ?: data.seasonsList.orEmpty().firstOrNull()?.number
    val episode by produceState<Episode?>(null, data.title, season, next?.episode) {
        value = if (!series || season == null) null else {
            val found = shell.read("/v1/titles/${data.title.text.replace(':', '/')}/seasons/$season", Season::parseFrom)?.episodesList.orEmpty()
            if (next == null) found.firstOrNull() else found.firstOrNull { it.number == next.episode }
        }
    }
    val here = episode
    // The episode's own name and picture go on the list with it, so the button waits for them.
    if (series && (here == null || season == null)) return
    val which = here?.let { EpisodeRef.newBuilder().setSeason(season!!).setEpisode(it.number).build() }
    val held = seen.savedOf(data.title, which)
    var open by remember { mutableStateOf(false) }
    val thumbPx = with(androidx.compose.ui.platform.LocalDensity.current) { 130.dp.roundToPx() }
    val label = when {
        held == null && which != null -> words["downloads.episode"].orEmpty().fill("episode", episodeMark(which))
        held == null -> words["player.download"].orEmpty()
        held.state == DownloadState.DOWNLOAD_STATE_DONE -> words["player.downloaded"].orEmpty()
        else -> held.stateWords(words)
    }
    Row(
        Modifier
            .padding(top = 8.dp)
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(RoundedCornerShape(Corner.BUTTON.dp))
            .background(Raised)
            .clickable {
                if (held != null) open = true else shell.act(ActionDownload(DownloadOp.DOWNLOAD_OP_ADD, data.title, which, cardOf(data, here, thumbPx)))
            }
            .saysItsWords()
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
    ) {
        DownloadMark(held, 22.dp)
        Text(label, color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
    if (open && held != null) DownloadSheet(shell, words, held, play = { shell.openDownload(held.key) }) { open = false }
}

/** The arrow at the end of an episode's row, or how its download is doing. */
@Composable
internal fun SaveArrow(shell: Shell, seen: Seen, data: TitleDetail, season: Int, episode: Episode) {
    val words = seen.words
    val which = EpisodeRef.newBuilder().setSeason(season).setEpisode(episode.number).build()
    val held: DownloadView? = seen.savedOf(data.title, which)
    var open by remember { mutableStateOf(false) }
    val thumbPx = with(androidx.compose.ui.platform.LocalDensity.current) { 130.dp.roundToPx() }
    Box(
        Modifier
            .size(48.dp)
            .clickable {
                if (held != null) open = true else shell.act(ActionDownload(DownloadOp.DOWNLOAD_OP_ADD, data.title, which, cardOf(data, episode, thumbPx)))
            }
            .says(words["downloads.episode"].orEmpty().fill("episode", episodeMark(which)), held?.stateWords(words).orEmpty()),
        contentAlignment = Alignment.Center,
    ) { DownloadMark(held) }
    if (open && held != null) DownloadSheet(shell, words, held, play = { shell.openDownload(held.key) }) { open = false }
}
