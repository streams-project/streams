package streams.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import contract.v1.Track
import streams.ports.ActionNextSubtitleFile
import streams.ports.ActionSelectAudio
import streams.ports.ActionSetRate
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Accent
import streams.shared.Back
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.number
import streams.shared.ref
import streams.shared.refType

private const val PANEL_PAD_V = 96
private const val PANEL_INNER_H = 44
private const val PANEL_INNER_V = 36
private const val COL_GAP = 36
private const val ROW_HIGH = 64
private const val ROW_GAP = 8
private const val FADE_HIGH = 36

/** Where the focus is in the full lists: Audio (0), Subtitles (1, with Off first), and Speed (2). */
class TrackPanelState {
    var open by mutableStateOf(false)
    var column by mutableIntStateOf(0)
    var line by mutableIntStateOf(0)

    fun show(seen: Seen) {
        open = true
        val sounds = oneOfEach(seen.audio)
        if (sounds.isNotEmpty()) {
            column = 0
            line = sounds.indexOfFirst { it.playing }.coerceAtLeast(0)
        } else {
            column = 1
            line = linesOf(seen, sidecarTracksOf(seen.play)).indexOfFirst { it.playing } + 1
        }
    }

    fun showSpeed(seen: Seen) {
        if (isLiveStream(seen)) {
            show(seen)
            return
        }
        open = true
        column = 2
        val current = activeRatePercent(seen.play)
        line = PLAYBACK_RATES.indexOf(current).coerceAtLeast(0)
    }

    /** The panel takes every key while it is open. */
    fun press(word: Word, shell: Shell, seen: Seen, files: List<Track>, chooseLine: (Track?) -> Unit) {
        val sounds = oneOfEach(seen.audio)
        val lines = linesOf(seen, files)
        val hasNextSub = canCycleSubtitleFile(seen.play)
        val allowSpeed = !isLiveStream(seen)
        if (!allowSpeed && column == 2) {
            column = 1
            line = lines.indexOfFirst { it.playing } + 1
        }
        if (column == 0 && sounds.isEmpty()) {
            column = 1
            line = lines.indexOfFirst { it.playing } + 1
        }
        val last = when (column) {
            0 -> sounds.lastIndex
            1 -> lines.size + (if (hasNextSub) 1 else 0)
            else -> PLAYBACK_RATES.lastIndex
        }.coerceAtLeast(0)
        line = line.coerceIn(0, last)
        when (word) {
            Word.BACK -> open = false
            Word.UP -> if (line > 0) line -= 1
            Word.DOWN -> if (line < last) line += 1
            Word.LEFT -> when {
                column == 2 -> {
                    column = 1
                    line = (lines.indexOfFirst { it.playing } + 1).coerceIn(0, lines.size + if (hasNextSub) 1 else 0)
                }
                column == 1 && sounds.isNotEmpty() -> {
                    column = 0
                    line = sounds.indexOfFirst { it.playing }.coerceAtLeast(0)
                }
            }
            Word.RIGHT -> when (column) {
                0 -> {
                    column = 1
                    line = (lines.indexOfFirst { it.playing } + 1).coerceIn(0, lines.size + if (hasNextSub) 1 else 0)
                }
                1 -> if (allowSpeed) {
                    column = 2
                    line = PLAYBACK_RATES.indexOf(activeRatePercent(seen.play)).coerceAtLeast(0)
                }
            }
            Word.OK -> when (column) {
                0 -> sounds.getOrNull(line)?.let { shell.act(ActionSelectAudio(track = it.id)) }
                1 -> when {
                    line == 0 -> chooseLine(null)
                    line <= lines.size -> chooseLine(lines.getOrNull(line - 1))
                    hasNextSub -> shell.act(ActionNextSubtitleFile)
                }
                else -> if (allowSpeed) PLAYBACK_RATES.getOrNull(line)?.let { shell.act(ActionSetRate(percent = it)) }
            }
        }
    }

    /**
     * The line the remote is on, for a screen reader.
     *
     * The panel takes every key while it is open, so the player's own word for what the remote is
     * on is wrong the whole time it is up. It is read from the same lists the drawing reads,
     * in the same order, so the two cannot name different lines.
     */
    fun saying(seen: Seen, files: List<Track>): String? {
        val words = seen.words
        val effectiveColumn = if (isLiveStream(seen) && column == 2) 1 else column
        return when (effectiveColumn) {
            0 -> {
                val sounds = oneOfEach(seen.audio)
                val labels = namesOf(sounds, seen.language, words["player.audio"].orEmpty())
                labels.getOrNull(line.coerceIn(0, sounds.lastIndex.coerceAtLeast(0)))
            }
            1 -> {
                val lines = linesOf(seen, files)
                val lineLabels = namesOf(lines, seen.language, words["player.subtitles"].orEmpty())
                val maxIndex = lines.size + (if (canCycleSubtitleFile(seen.play)) 1 else 0)
                val clamped = line.coerceIn(0, maxIndex)
                when {
                    clamped == 0 -> words["player.subtitles_off"]
                    clamped <= lineLabels.size -> lineLabels.getOrNull(clamped - 1)
                    canCycleSubtitleFile(seen.play) -> words["player.next_subtitle"]
                    else -> null
                }
            }
            else -> PLAYBACK_RATES.getOrNull(line.coerceIn(0, PLAYBACK_RATES.lastIndex))?.let(::formatRate)
        }
    }
}

@Composable
private fun TrackColumn(
    head: String,
    lines: List<String>,
    focus: Int,
    kept: Int,
    activeColumn: Boolean,
    rtl: Boolean,
    modifier: Modifier = Modifier,
) {
    val listState = rememberLazyListState()
    val clampedFocus = if (activeColumn && lines.isNotEmpty()) focus.coerceIn(0, lines.lastIndex) else -1
    val scrollTarget = when {
        clampedFocus >= 0 -> clampedFocus
        kept in lines.indices -> kept
        else -> -1
    }
    LaunchedEffect(scrollTarget, lines.size) {
        if (scrollTarget !in lines.indices) return@LaunchedEffect
        val info = listState.layoutInfo
        val visible = info.visibleItemsInfo
        if (visible.isEmpty()) {
            listState.scrollToItem((scrollTarget - 2).coerceAtLeast(0))
            return@LaunchedEffect
        }
        val firstFull = visible.firstOrNull { it.offset >= info.viewportStartOffset }?.index ?: visible.first().index
        val lastFull = visible.lastOrNull { it.offset + it.size <= info.viewportEndOffset }?.index ?: visible.last().index
        val span = (lastFull - firstFull + 1).coerceAtLeast(1)
        when {
            scrollTarget <= firstFull && firstFull > 0 ->
                listState.scrollToItem((scrollTarget - 1).coerceAtLeast(0))
            scrollTarget >= lastFull && lastFull < lines.lastIndex ->
                listState.scrollToItem((scrollTarget - span + 2).coerceAtLeast(0))
        }
    }

    val panelSurface = Plate.copy(alpha = 0.96f)
    Column(modifier.fillMaxHeight()) {
        Row(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = 24.ref, vertical = 4.ref),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            val counter: (@Composable () -> Unit)? =
                if (lines.size > 1 && (listState.canScrollForward || listState.canScrollBackward)) {
                    {
                        val shownIndex = (if (clampedFocus >= 0) clampedFocus else kept.coerceAtLeast(0)) + 1
                        Text(
                            text = "${number(shownIndex)} / ${number(lines.size)}",
                            color = if (activeColumn) Accent else Muted,
                            fontSize = 22.refType,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                        )
                    }
                } else {
                    null
                }
            if (rtl && counter != null) {
                counter()
                Spacer(Modifier.width(12.ref))
            }
            Text(
                text = head,
                color = if (activeColumn) Color.White else Color.White.copy(alpha = 0.68f),
                fontSize = 34.refType,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                style = LocalTextStyle.current.merge(TextStyle(textDirection = TextDirection.Content)),
                modifier = if (rtl) Modifier.weight(1f) else Modifier.weight(1f, fill = false),
            )
            if (!rtl && counter != null) {
                Spacer(Modifier.width(12.ref))
                counter()
            }
        }
        Spacer(Modifier.height(14.ref))
        Box(
            Modifier
                .fillMaxWidth()
                .height(3.ref)
                .background(if (activeColumn) Accent else Color.White.copy(alpha = 0.14f), CircleShape),
        )
        Spacer(Modifier.height(14.ref))
        Box(
            Modifier
                .weight(1f)
                .fillMaxWidth()
                .clipToBounds(),
        ) {
            LazyColumn(
                state = listState,
                modifier = Modifier.fillMaxSize(),
                verticalArrangement = Arrangement.spacedBy(ROW_GAP.ref),
                contentPadding = PaddingValues(vertical = 6.ref),
                userScrollEnabled = false,
            ) {
                itemsIndexed(lines, key = { index, label -> "$index:$label" }) { index, label ->
                    val on = index == clampedFocus
                    val isKept = index == kept
                    val ink = if (on) Back else Color.White
                    val rowBg = when {
                        on -> Color.White
                        isKept -> Accent.copy(alpha = 0.22f)
                        else -> Color.Transparent
                    }
                    CompositionLocalProvider(
                        LocalLayoutDirection provides if (rtl) LayoutDirection.Rtl else LayoutDirection.Ltr,
                    ) {
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .height(ROW_HIGH.ref)
                                .clip(CircleShape)
                                .background(rowBg, CircleShape)
                                .then(
                                    if (isKept && !on) {
                                        Modifier.border(2.ref, Accent.copy(alpha = 0.55f), CircleShape)
                                    } else {
                                        Modifier
                                    },
                                )
                                .padding(horizontal = 24.ref)
                                .saysItsWords(on),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(Modifier.size(28.ref), contentAlignment = Alignment.Center) {
                                if (isKept) {
                                    Icon(
                                        painterResource(R.drawable.icon_check),
                                        null,
                                        Modifier.size(24.ref),
                                        tint = if (on) Back else Accent,
                                    )
                                }
                            }
                            Spacer(Modifier.width(14.ref))
                            Text(
                                text = label,
                                color = ink,
                                fontSize = 28.refType,
                                fontWeight = if (on || isKept) FontWeight.SemiBold else FontWeight.Normal,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                style = LocalTextStyle.current.merge(TextStyle(textDirection = TextDirection.Content)),
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }
            }
            if (listState.canScrollBackward) {
                Box(
                    Modifier
                        .align(Alignment.TopCenter)
                        .fillMaxWidth()
                        .height(FADE_HIGH.ref)
                        .background(Brush.verticalGradient(listOf(panelSurface, Color.Transparent))),
                )
            }
            if (listState.canScrollForward) {
                Box(
                    Modifier
                        .align(Alignment.BottomCenter)
                        .fillMaxWidth()
                        .height(FADE_HIGH.ref)
                        .background(Brush.verticalGradient(listOf(Color.Transparent, panelSurface))),
                )
            }
        }
    }
}

/** Every sound, every subtitle, and playback speed, in a bounded scrollable panel over the picture. */
@Composable
fun TrackPanel(state: TrackPanelState, seen: Seen, files: List<Track>) {
    val words = seen.words
    val sounds: List<Track> = oneOfEach(seen.audio)
    val lines: List<Track> = linesOf(seen, files)
    val hasNextSub = canCycleSubtitleFile(seen.play)
    val soundLabels = namesOf(sounds, seen.language, words["player.audio"].orEmpty())
    val lineLabels = namesOf(lines, seen.language, words["player.subtitles"].orEmpty())
    val subtitleLabels = buildList {
        add(words["player.subtitles_off"].orEmpty())
        addAll(lineLabels)
        if (hasNextSub) add(words["player.next_subtitle"].orEmpty())
    }
    val rateIndex = PLAYBACK_RATES.indexOf(activeRatePercent(seen.play))
    val panelShape = shapeOf(Round.panel)

    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.82f))
            .padding(horizontal = PAGE_EDGE.ref, vertical = PANEL_PAD_V.ref),
        contentAlignment = Alignment.Center,
    ) {
        Row(
            Modifier
                .fillMaxSize()
                .clip(panelShape)
                .background(Plate.copy(alpha = 0.96f), panelShape)
                .border(2.ref, Color.White.copy(alpha = 0.14f), panelShape)
                .padding(horizontal = PANEL_INNER_H.ref, vertical = PANEL_INNER_V.ref),
            horizontalArrangement = Arrangement.spacedBy(COL_GAP.ref),
        ) {
            if (sounds.isNotEmpty()) {
                TrackColumn(
                    head = words["player.audio"].orEmpty(),
                    lines = soundLabels,
                    focus = state.line,
                    kept = sounds.indexOfFirst { it.playing },
                    activeColumn = state.column == 0,
                    rtl = seen.rtl,
                    modifier = Modifier.weight(0.9f),
                )
            }
            TrackColumn(
                head = words["player.subtitles"].orEmpty(),
                lines = subtitleLabels,
                focus = state.line,
                kept = lines.indexOfFirst { it.playing } + 1,
                activeColumn = state.column == 1,
                rtl = seen.rtl,
                modifier = Modifier.weight(1.25f),
            )
            if (!isLiveStream(seen)) {
                TrackColumn(
                    head = words["player.speed"].orEmpty(),
                    lines = PLAYBACK_RATES.map(::formatRate),
                    focus = state.line,
                    kept = rateIndex,
                    activeColumn = state.column == 2,
                    rtl = seen.rtl,
                    modifier = Modifier.weight(0.85f),
                )
            }
        }
    }
}
