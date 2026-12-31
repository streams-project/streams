package streams.phone.downloads

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import contract.v1.DownloadCard
import contract.v1.DownloadOffer
import contract.v1.DownloadOp
import contract.v1.DownloadState
import contract.v1.DownloadView
import contract.v1.Episode
import contract.v1.EpisodeRef
import contract.v1.TitleDetail
import contract.v1.TitleKey
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import java.text.DecimalFormatSymbols
import java.util.Locale
import streams.phone.MenuRow
import streams.phone.MenuSheet
import streams.ports.ActionDownload
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.shared.Accent
import streams.shared.R
import streams.shared.Speaking
import streams.shared.fill
import streams.shared.number
import streams.shared.read
import streams.shared.wide

/** The words of the interface, or the ones built in for a run that has not reached the server. */
internal fun Seen.anyWords(): Map<String, String> = offlineWords + words.filterValues { it.isNotBlank() }

internal fun Seen.saved(): List<DownloadView> = downloads?.itemsList.orEmpty()

internal fun Seen.savedOf(title: TitleKey, episode: EpisodeRef? = null): DownloadView? =
    saved().firstOrNull { it.title == title && it.takeIf(DownloadView::hasEpisode)?.episode == episode }

/** Whether the server lets this title, or every episode of it, be kept here. The answer is the server's. */
@Composable
internal fun canSave(shell: Shell, seen: Seen, title: TitleKey): Boolean {
    val offered by produceState(false, shell, title, seen.active, seen.downloads == null) {
        value = false
        if (shell.downloads != null && seen.downloads != null) {
            value = shell.read("/v1/titles/${title.text.replace(':', '/')}/download", DownloadOffer::parseFrom)?.hasTotalBytes() == true
        }
    }
    return offered
}

/** What the list draws for it with no connection. */
internal fun cardOf(detail: TitleDetail, episode: Episode?, thumbWidthPx: Int = 0): DownloadCard = DownloadCard.newBuilder().apply {
    name = detail.name
    (episode?.let { wide(it.imagesList, thumbWidthPx) } ?: wide(detail.imagesList, thumbWidthPx))?.let(::setImage)
    if (episode != null) {
        if (episode.name.isNotBlank()) episodeName = episode.name
        if (episode.runtimeMin > 0) runtimeMin = episode.runtimeMin
    } else if (detail.hasRuntimeMin() && detail.runtimeMin > 0) {
        runtimeMin = detail.runtimeMin
    }
}.build()

internal fun episodeMark(episode: EpisodeRef): String = "S${number(episode.season)}:E${number(episode.episode)}"

/** A size as the phone's own settings count it: a thousand to the next step, a tenth only in GB. */
internal fun fileSize(words: Map<String, String>, bytes: Long): String {
    val tenths = (bytes + 50_000_000) / 100_000_000
    if (tenths < 10) return words["size.mb"].orEmpty().fill("n", (bytes + 999_999) / 1_000_000)
    val dot = DecimalFormatSymbols.getInstance(Locale.forLanguageTag(Speaking.code)).decimalSeparator
    return words["size.gb"].orEmpty().fill("n", number(if (tenths >= 100 || tenths % 10 == 0L) "${(tenths + 5) / 10}" else "${tenths / 10}$dot${tenths % 10}"))
}

/** The share of the file that is here, or null while its size is not known. */
internal fun DownloadView.share(): Float? =
    if (hasTotalBytes() && totalBytes > 0) (bytes.toFloat() / totalBytes).coerceIn(0f, 1f) else null

/** How a download is doing, in words. A whole one says its size. */
internal fun DownloadView.stateWords(words: Map<String, String>): String {
    val part = if (hasTotalBytes()) {
        words["downloads.progress"].orEmpty().fill("at", fileSize(words, bytes)).fill("size", fileSize(words, totalBytes))
    } else {
        ""
    }
    return when (state) {
        DownloadState.DOWNLOAD_STATE_QUEUED -> words["downloads.queued"].orEmpty()
        DownloadState.DOWNLOAD_STATE_RUNNING -> part.ifEmpty { words["player.downloading"].orEmpty() }
        DownloadState.DOWNLOAD_STATE_PAUSED -> listOf(words["player.paused"].orEmpty(), part).filter { it.isNotEmpty() }.joinToString(" · ")
        DownloadState.DOWNLOAD_STATE_WAITING_WIFI -> words["downloads.waiting_wifi"].orEmpty()
        DownloadState.DOWNLOAD_STATE_WAITING_CONNECTION -> words["downloads.waiting_connection"].orEmpty()
        DownloadState.DOWNLOAD_STATE_NO_ROOM -> words["downloads.no_room"].orEmpty()
        DownloadState.DOWNLOAD_STATE_FAILED -> words["player.download_failed"].orEmpty()
        DownloadState.DOWNLOAD_STATE_DONE -> if (hasTotalBytes()) fileSize(words, totalBytes) else words["player.downloaded"].orEmpty()
        DownloadState.DOWNLOAD_STATE_EXPIRED -> words["downloads.expired"].orEmpty()
        else -> ""
    }
}

/** True for a state that waits for the viewer to do something about it. */
internal fun DownloadState.stopped(): Boolean =
    this == DownloadState.DOWNLOAD_STATE_NO_ROOM || this == DownloadState.DOWNLOAD_STATE_FAILED || this == DownloadState.DOWNLOAD_STATE_EXPIRED

/**
 * The mark of one download: a plain arrow for none, a ring that fills with the bytes that came, a
 * tick in a full ring when it is whole, and the arrow round again when it needs another try.
 */
@Composable
internal fun DownloadMark(item: DownloadView?, size: Dp = 24.dp, tint: Color = Color.White) {
    val state = item?.state
    if (state == null || state.stopped()) {
        Icon(painterResource(if (state == null) R.drawable.icon_download else R.drawable.icon_restart), null, Modifier.size(size), tint = tint)
        return
    }
    val whole = state == DownloadState.DOWNLOAD_STATE_DONE
    val share = if (whole) 1f else item.share() ?: 0f
    Box(Modifier.size(size), contentAlignment = Alignment.Center) {
        Canvas(Modifier.size(size)) {
            val line = 2.dp.toPx()
            val box = Size(this.size.width - line, this.size.height - line)
            val at = Offset(line / 2, line / 2)
            drawArc(tint.copy(alpha = 0.3f), 0f, 360f, false, at, box, style = Stroke(line))
            if (share > 0f) drawArc(Accent, -90f, 360f * share, false, at, box, style = Stroke(line, cap = StrokeCap.Round))
        }
        val inside = when {
            whole -> R.drawable.icon_check
            state == DownloadState.DOWNLOAD_STATE_RUNNING -> R.drawable.icon_pause
            else -> R.drawable.icon_download
        }
        Icon(painterResource(inside), null, Modifier.size(size * 0.54f), tint = tint)
    }
}

/** What can be done with a download, by how it is doing. */
@Composable
internal fun DownloadSheet(shell: Shell, words: Map<String, String>, item: DownloadView, play: () -> Unit, close: () -> Unit) {
    val episode = item.takeIf(DownloadView::hasEpisode)?.episode
    fun row(icon: Int, word: String, op: DownloadOp) =
        MenuRow(icon, words[word].orEmpty()) { shell.act(ActionDownload(op, item.title, episode, item.card)) }
    val rows = when (item.state) {
        DownloadState.DOWNLOAD_STATE_DONE -> listOf(
            MenuRow(R.drawable.icon_play, words["player.open_download"].orEmpty(), play),
            row(R.drawable.icon_erase, "player.delete_download", DownloadOp.DOWNLOAD_OP_REMOVE),
        )
        DownloadState.DOWNLOAD_STATE_PAUSED -> listOf(
            row(R.drawable.icon_download, "downloads.resume", DownloadOp.DOWNLOAD_OP_RESUME),
            row(R.drawable.icon_erase, "downloads.cancel", DownloadOp.DOWNLOAD_OP_REMOVE),
        )
        DownloadState.DOWNLOAD_STATE_EXPIRED -> listOf(
            row(R.drawable.icon_restart, "downloads.again", DownloadOp.DOWNLOAD_OP_ADD),
            row(R.drawable.icon_erase, "player.delete_download", DownloadOp.DOWNLOAD_OP_REMOVE),
        )
        DownloadState.DOWNLOAD_STATE_FAILED, DownloadState.DOWNLOAD_STATE_NO_ROOM -> listOf(
            row(R.drawable.icon_restart, "say.try_again", DownloadOp.DOWNLOAD_OP_ADD),
            row(R.drawable.icon_erase, "downloads.cancel", DownloadOp.DOWNLOAD_OP_REMOVE),
        )
        else -> listOf(
            row(R.drawable.icon_pause, "downloads.pause", DownloadOp.DOWNLOAD_OP_PAUSE),
            row(R.drawable.icon_erase, "downloads.cancel", DownloadOp.DOWNLOAD_OP_REMOVE),
        )
    }
    val name = if (episode != null) listOf(episodeMark(episode), item.card.episodeName).filter { it.isNotBlank() }.joinToString(" ") else item.card.name
    MenuSheet(name, words["say.close"].orEmpty(), rows, close)
}
