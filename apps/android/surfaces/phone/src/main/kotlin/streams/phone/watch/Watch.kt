package streams.phone

import android.view.View
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import contract.ActionPause
import contract.ActionSeek
import contract.ActionSelectAudio
import contract.ActionSelectText
import contract.ActionStop
import contract.ActionUnpause
import contract.DownloadGrant
import contract.DownloadGrantRequest
import contract.Address
import contract.PlayState
import contract.TimeWindow
import contract.Track
import contract.WindowKind
import java.util.Locale
import kotlin.math.roundToLong
import kotlinx.coroutines.delay
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import contract.contractJson
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Accent
import streams.shared.Corner
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.decoration
import streams.shared.fill
import streams.shared.number
import streams.shared.says
import streams.shared.saysItsWords

private const val CONTROLS_MS = 3000L
private const val SEEK_MS = 10_000L
private const val SEEK_SETTLE_HOLD_MS = 1500L

private val ControlsShade = Brush.verticalGradient(
    0f to Color.Black.copy(alpha = 0.65f),
    0.3f to Color.Black.copy(alpha = 0.25f),
    0.7f to Color.Black.copy(alpha = 0.25f),
    1f to Color.Black.copy(alpha = 0.8f),
)

private fun transportWord(playing: Boolean): String = if (playing) "say.pause" else "common.play"

private fun clock(ms: Long): String {
    val seconds = (ms.coerceAtLeast(0L)) / 1000
    val body = "%d:%02d".format(seconds / 60 % 60, seconds % 60)
    return number(if (seconds >= 3600) "${seconds / 3600}:" + "%02d:%02d".format(seconds / 60 % 60, seconds % 60) else body)
}

internal fun windowNow(seen: Seen, kinds: Set<WindowKind>): TimeWindow? =
    seen.play?.windows?.firstOrNull { it.kind in kinds && seen.positionMs in it.startMs until it.endMs }

internal fun skipTargetMs(window: TimeWindow): Long = window.seekToMs ?: window.endMs

internal fun seekTargetMs(positionMs: Long, lengthMs: Long, deltaMs: Long): Long {
    val next = positionMs + deltaMs
    return if (lengthMs > 0) next.coerceIn(0L, lengthMs) else next.coerceAtLeast(0L)
}

internal fun distinctTracks(tracks: List<Track>): List<Track> =
    tracks.groupBy { it.lang ?: it.id }.values.map { same -> same.firstOrNull { it.selected == true } ?: same.first() }

internal fun trackName(track: Track, language: String): String {
    val locale = Locale.forLanguageTag(language.ifEmpty { "en" })
    val word = track.lang?.let { Locale.forLanguageTag(it).getDisplayLanguage(locale) }
    return word?.takeIf { it.isNotBlank() } ?: track.label?.takeIf { it.isNotBlank() } ?: track.id
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Watch(shell: Shell, seen: Seen, tv: Boolean) {
    val words = seen.words
    val play = seen.play
    var woke by remember { mutableIntStateOf(1) }
    var shown by remember { mutableStateOf(true) }
    var locked by remember { mutableStateOf(false) }
    var showTracks by remember { mutableStateOf(false) }
    var dragging by remember { mutableStateOf(false) }
    var dragMs by remember { mutableLongStateOf(0L) }
    var pendingSeekMs by remember { mutableStateOf<Long?>(null) }
    var downloadMessage by remember { mutableStateOf<String?>(null) }
    var downloadBusy by remember { mutableStateOf(false) }
    var downloadsChanged by remember { mutableIntStateOf(0) }
    var savedPath by remember { mutableStateOf<String?>(null) }
    val work = androidx.compose.runtime.rememberCoroutineScope()
    val focus = remember { FocusRequester() }

    val playing = play?.state == PlayState.PLAYING
    val failed = play?.state == PlayState.FAILED
    val stillAsking = play?.stillAsking == true && !failed
    val buffering = play?.state in setOf(
        PlayState.RESOLVING,
        PlayState.STARTING,
        PlayState.STALLED,
        PlayState.SWITCHING,
    )

    val activeMs = when {
        dragging -> dragMs
        pendingSeekMs != null -> pendingSeekMs!!
        else -> seen.positionMs
    }
    val position = if (seen.lengthMs > 0) {
        words["say.position"].orEmpty()
            .fill("at", clock(activeMs))
            .fill("length", clock(seen.lengthMs))
    } else {
        clock(activeMs)
    }

    fun toggle() = shell.act(if (playing) ActionPause else ActionUnpause)

    fun seekTo(toMs: Long) {
        val clamped = if (seen.lengthMs > 0) toMs.coerceIn(0L, seen.lengthMs) else toMs.coerceAtLeast(0L)
        pendingSeekMs = clamped
        woke += 1
        shell.act(ActionSeek(toMs = clamped))
    }

    fun leave() {
        shell.act(ActionStop)
        shell.back()
    }

    fun goNext() {
        val episode = play?.nextEpisode ?: return
        val path = play.title.value.replace(':', '/')
        shell.swap("${Address.WATCH}$path/${episode.season}/${episode.episode}")
    }

    fun retryCurrent() {
        val current = play ?: return
        val path = current.title.value.replace(':', '/')
        val ep = current.episode
        val address = if (ep != null) "${Address.WATCH}$path/${ep.season}/${ep.episode}" else "${Address.WATCH}$path"
        shell.swap(address)
    }

    val downloadScope = seen.server.trimEnd('/') + "/" + seen.sessionScope.orEmpty()
    val download = shell.downloads
    LaunchedEffect(download, downloadScope, seen.active, play?.title, play?.episode, downloadsChanged, tv) {
        val title = play?.title
        val episode = play?.episode
        savedPath = null
        val before = shell.seen.value
        if (!tv && download != null && seen.active != null && !seen.sessionScope.isNullOrBlank() && title != null &&
            before.server.trimEnd('/') == seen.server.trimEnd('/') && before.active == seen.active && before.sessionScope == seen.sessionScope
        ) {
            val path = withContext(Dispatchers.IO) { download.ready(downloadScope, title, episode) }
            val after = shell.seen.value
            if (after.server.trimEnd('/') == seen.server.trimEnd('/') && after.active == seen.active && after.sessionScope == seen.sessionScope) savedPath = path
        }
    }
    fun saveCurrent() {
        val current = play ?: return
        val playId = current.downloadPlayId ?: return
        val profile = seen.active ?: return
        val sessionScope = seen.sessionScope ?: return
        val server = seen.server.trimEnd('/')
        val adapter = download ?: return
        val attemptId = current.attempt ?: return
        if (!playId.matches(Regex("[A-Za-z0-9_-]{1,128}"))) return
        downloadBusy = true
        downloadMessage = null
        val expectedTitle = current.title
        val expectedEpisode = current.episode
        val expectedAttemptId = current.attempt
        shell.send(
            "POST", "/v1/play/$playId/download",
            contractJson.encodeToString(DownloadGrantRequest.serializer(), DownloadGrantRequest(attemptId)),
        ) { status, body ->
            val latest = shell.seen.value
            val latestPlay = latest.play
            if (status !in 200..299 || latest.server.trimEnd('/') != server || latest.active != profile || latest.sessionScope != sessionScope || latestPlay?.downloadPlayId != playId || latestPlay.attempt != expectedAttemptId || latestPlay.title != expectedTitle || latestPlay.episode != expectedEpisode) {
                work.launch { downloadBusy = false; downloadMessage = words["player.download_failed"].orEmpty() }
                return@send
            }
            val grant = runCatching { contractJson.decodeFromString(DownloadGrant.serializer(), body) }.getOrNull()
            if (grant == null || grant.profileId != profile || grant.title != expectedTitle || grant.episode != expectedEpisode) {
                work.launch { downloadBusy = false; downloadMessage = words["player.download_failed"].orEmpty() }
                return@send
            }
            work.launch {
                val transferred = withContext(Dispatchers.IO) {
                    val before = shell.seen.value
                    val beforePlay = before.play
                    before.server.trimEnd('/') == server && before.active == profile && before.sessionScope == sessionScope && beforePlay?.downloadPlayId == playId && beforePlay.attempt == expectedAttemptId && beforePlay.title == expectedTitle && beforePlay.episode == expectedEpisode && adapter.download(downloadScope, grant, before.detail?.takeIf { it.title == expectedTitle }?.name)
                }
                val after = shell.seen.value
                val afterPlay = after.play
                val stillCurrent = after.server.trimEnd('/') == server && after.active == profile && after.sessionScope == sessionScope && afterPlay?.downloadPlayId == playId && afterPlay.attempt == expectedAttemptId
                val ok = transferred && stillCurrent
                downloadBusy = false
                downloadsChanged += 1
                downloadMessage = words[if (ok) "player.downloaded" else "player.download_failed"].orEmpty()
            }
        }
    }

    LaunchedEffect(seen.positionMs) {
        pendingSeekMs = null
    }
    LaunchedEffect(pendingSeekMs) {
        if (pendingSeekMs != null) {
            delay(SEEK_SETTLE_HOLD_MS)
            pendingSeekMs = null
        }
    }
    LaunchedEffect(woke, playing, dragging, showTracks, locked) {
        if (locked) {
            shown = false
            return@LaunchedEffect
        }
        shown = true
        if (playing && !dragging && !showTracks) {
            delay(CONTROLS_MS)
            shown = false
        }
    }
    LaunchedEffect(Unit) { focus.requestFocus() }

    BackHandler(enabled = showTracks || locked) {
        if (showTracks) {
            showTracks = false
            woke += 1
        }
    }

    val part = if (!failed) windowNow(seen, setOf(WindowKind.INTRO, WindowKind.RECAP)) else null
    val closing = if (!failed && play?.nextEpisode != null) windowNow(seen, setOf(WindowKind.CREDITS)) else null
    val skipWord = when {
        part?.kind == WindowKind.INTRO -> words["player.skip_intro"]
        part != null -> words["player.skip_recap"]
        closing != null -> words["player.next"]
        else -> null
    }

    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black)
            .focusRequester(focus)
            .focusable()
            .onKeyEvent { event ->
                if (locked || showTracks || event.type != KeyEventType.KeyDown) return@onKeyEvent false
                woke += 1
                when (event.key) {
                    Key.DirectionCenter, Key.Enter, Key.MediaPlayPause -> toggle()
                    Key.DirectionLeft -> seekTo(seekTargetMs(activeMs, seen.lengthMs, -SEEK_MS))
                    Key.DirectionRight -> seekTo(seekTargetMs(activeMs, seen.lengthMs, SEEK_MS))
                    else -> return@onKeyEvent false
                }
                true
            }
            .then(
                if (!locked && !shown && !showTracks) {
                    Modifier
                        .clickable {
                            woke += 1
                            if (!tv) toggle()
                        }
                        .says(words[transportWord(playing)].orEmpty(), position)
                } else {
                    Modifier
                },
            ),
    ) {
        AndroidView({ shell.player.picture(it) as View }, Modifier.fillMaxSize().decoration())

        if (buffering && !shown && !failed) {
            CircularProgressIndicator(
                Modifier.align(Alignment.Center).size(44.dp),
                color = Color.White,
            )
        }

        if (failed) {
            Column(
                Modifier
                    .align(Alignment.Center)
                    .widthIn(max = 420.dp)
                    .padding(horizontal = 24.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Text(
                    seen.notice ?: words["error.no_source"].orEmpty(),
                    color = Color.White,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                    textAlign = TextAlign.Center,
                )
                Row(
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    val retryWord = words["problem.retry"].orEmpty()
                    if (retryWord.isNotEmpty()) {
                        Box(
                            Modifier
                                .clip(RoundedCornerShape(Corner.BUTTON.dp))
                                .background(Accent)
                                .clickable { retryCurrent() }
                                .saysItsWords()
                                .padding(horizontal = 20.dp, vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(retryWord, color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                    val backWord = words["player.back"].orEmpty()
                    if (backWord.isNotEmpty()) {
                        Box(
                            Modifier
                                .clip(RoundedCornerShape(Corner.BUTTON.dp))
                                .background(Plate)
                                .border(1.dp, Color.White.copy(alpha = 0.25f), RoundedCornerShape(Corner.BUTTON.dp))
                                .clickable { leave() }
                                .saysItsWords()
                                .padding(horizontal = 20.dp, vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(backWord, color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                        }
                    }
                }
            }
        }

        if (shown && !locked && !failed && !stillAsking) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(ControlsShade)
                    .pointerInput(Unit) {
                        detectTapGestures { shown = false }
                    },
            )

            // Top bar: Back and title info
            Row(
                Modifier
                    .align(Alignment.TopStart)
                    .fillMaxWidth()
                    .statusBarsPadding()
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    Modifier
                        .size(48.dp)
                        .clip(CircleShape)
                        .clickable { leave() }
                        .says(words["player.back"].orEmpty()),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painterResource(R.drawable.icon_back),
                        null,
                        Modifier.size(24.dp),
                        tint = Color.White,
                    )
                }
                Column(Modifier.weight(1f)) {
                    seen.detail?.name?.takeIf { it.isNotBlank() }?.let { titleName ->
                        Text(
                            titleName,
                            color = Color.White,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    play?.episode?.let { ep ->
                        Text(
                            "S${ep.season}: E${ep.episode}",
                            color = Color.White.copy(alpha = 0.75f),
                            fontSize = 13.sp,
                            maxLines = 1,
                        )
                    }
                }
            }

            // Center transport controls: back 10s, play/pause, forward 10s
            if (!failed) {
                Row(
                    Modifier.align(Alignment.Center),
                    horizontalArrangement = Arrangement.spacedBy(36.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        Modifier
                            .size(56.dp)
                            .clip(CircleShape)
                            .background(Color.Black.copy(alpha = 0.45f))
                            .clickable { seekTo(seekTargetMs(activeMs, seen.lengthMs, -SEEK_MS)) }
                            .says(words["player.back_10"].orEmpty()),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painterResource(R.drawable.icon_back_10),
                            null,
                            Modifier.size(32.dp),
                            tint = Color.White,
                        )
                    }
                    Box(
                        Modifier
                            .size(68.dp)
                            .clip(CircleShape)
                            .background(Color.Black.copy(alpha = 0.55f))
                            .clickable {
                                woke += 1
                                toggle()
                            }
                            .says(words[transportWord(playing)].orEmpty(), position),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painterResource(if (playing) R.drawable.icon_pause else R.drawable.icon_play),
                            null,
                            Modifier.size(36.dp),
                            tint = Color.White,
                        )
                    }
                    Box(
                        Modifier
                            .size(56.dp)
                            .clip(CircleShape)
                            .background(Color.Black.copy(alpha = 0.45f))
                            .clickable { seekTo(seekTargetMs(activeMs, seen.lengthMs, SEEK_MS)) }
                            .says(words["player.forward_10"].orEmpty()),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painterResource(R.drawable.icon_forward_10),
                            null,
                            Modifier.size(32.dp),
                            tint = Color.White,
                        )
                    }
                }
            }

            // Bottom bar: clock, scrubber Slider, and action controls (Lock, Audio & Subtitles)
            Column(
                Modifier
                    .align(Alignment.BottomStart)
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(24.dp),
            ) {
                Text(
                    clock(activeMs) + " / " + clock(seen.lengthMs),
                    Modifier.padding(bottom = 14.dp),
                    color = Color.White,
                    fontSize = 14.sp,
                )
                Slider(
                    value = if (seen.lengthMs > 0) activeMs.coerceIn(0L, seen.lengthMs).toFloat() else 0f,
                    onValueChange = { next ->
                        dragging = true
                        dragMs = next.roundToLong().coerceIn(0L, seen.lengthMs)
                        woke += 1
                    },
                    onValueChangeFinished = {
                        if (dragging) {
                            dragging = false
                            seekTo(dragMs)
                        }
                    },
                    valueRange = 0f..maxOf(seen.lengthMs.toFloat(), 1f),
                    enabled = seen.lengthMs > 0,
                    colors = SliderDefaults.colors(
                        thumbColor = Accent,
                        activeTrackColor = Accent,
                        inactiveTrackColor = Color(0x55FFFFFF),
                    ),
                    track = { sliderState ->
                        val span = sliderState.valueRange.endInclusive - sliderState.valueRange.start
                        val fraction = if (span > 0f) {
                            ((sliderState.value - sliderState.valueRange.start) / span).coerceIn(0f, 1f)
                        } else {
                            0f
                        }
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .height(4.dp)
                                .background(Color(0x55FFFFFF), CircleShape),
                        ) {
                            Box(
                                Modifier
                                    .fillMaxWidth(fraction)
                                    .fillMaxHeight()
                                    .background(Accent, CircleShape),
                            )
                        }
                    },
                    modifier = Modifier
                        .fillMaxWidth()
                        .semantics {
                            contentDescription = position
                            stateDescription = position
                        },
                )
                Row(
                    Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(top = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        Modifier
                            .clip(RoundedCornerShape(Corner.BUTTON.dp))
                            .clickable {
                                seekTo(0L)
                                woke += 1
                            }
                            .saysItsWords()
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            painterResource(R.drawable.icon_restart),
                            null,
                            Modifier.size(20.dp),
                            tint = Color.White,
                        )
                        Text(
                            words["player.restart"].orEmpty(),
                            color = Color.White,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                    if (play?.nextEpisode != null) {
                        Row(
                            Modifier
                                .clip(RoundedCornerShape(Corner.BUTTON.dp))
                                .clickable {
                                    goNext()
                                    woke += 1
                                }
                                .saysItsWords()
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Icon(
                                painterResource(R.drawable.icon_next),
                                null,
                                Modifier.size(20.dp),
                                tint = Color.White,
                            )
                            Text(
                                words["player.next"].orEmpty(),
                                color = Color.White,
                                fontSize = 14.sp,
                                fontWeight = FontWeight.Medium,
                            )
                        }
                    }
                    Row(
                        Modifier
                            .clip(RoundedCornerShape(Corner.BUTTON.dp))
                            .clickable {
                                locked = true
                                showTracks = false
                                dragging = false
                            }
                            .saysItsWords()
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            painterResource(R.drawable.icon_lock_open),
                            null,
                            Modifier.size(20.dp),
                            tint = Color.White,
                        )
                        Text(
                            words["player.lock"].orEmpty(),
                            color = Color.White,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                    Row(
                        Modifier
                            .clip(RoundedCornerShape(Corner.BUTTON.dp))
                            .clickable {
                                showTracks = true
                                woke += 1
                            }
                            .saysItsWords()
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            painterResource(R.drawable.icon_subtitles),
                            null,
                            Modifier.size(20.dp),
                            tint = Color.White,
                        )
                        Text(
                            words["player.subtitles"].orEmpty(),
                            color = Color.White,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                    if (!tv && download != null && play != null && seen.active != null && !seen.sessionScope.isNullOrBlank() && (play.downloadPlayId != null || savedPath != null)) {
                        val word = when {
                            downloadBusy -> words["player.downloading"].orEmpty()
                            savedPath != null -> words["player.open_download"].orEmpty()
                            else -> words["player.download"].orEmpty()
                        }
                        Text(
                            word,
                            Modifier.clip(RoundedCornerShape(Corner.BUTTON.dp)).saysItsWords().clickable(enabled = !downloadBusy) {
                                val latest = shell.seen.value
                                val localPath = savedPath
                                if (latest.server.trimEnd('/') == seen.server.trimEnd('/') && latest.active == seen.active && latest.sessionScope == seen.sessionScope) {
                                    if (localPath != null) shell.openLocalPlayback(localPath) else saveCurrent()
                                }
                                woke += 1
                            }.padding(horizontal = 12.dp, vertical = 8.dp),
                            color = Color.White,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                        )
                        downloadMessage?.takeIf { it.isNotBlank() }?.let { message ->
                            Text(message, color = Color.White, fontSize = 12.sp)
                        }
                        if (savedPath != null) {
                            Text(
                                words["player.delete_download"].orEmpty(),
                                Modifier.clip(RoundedCornerShape(Corner.BUTTON.dp)).saysItsWords().clickable {
                                    val shown = shell.seen.value
                                    if (shown.server.trimEnd('/') == seen.server.trimEnd('/') && shown.active == seen.active && shown.sessionScope == seen.sessionScope)
                                        work.launch(Dispatchers.IO) { download.remove(downloadScope, play.title, play.episode); downloadsChanged += 1 }
                                    woke += 1
                                }.padding(horizontal = 12.dp, vertical = 8.dp),
                                color = Color.White,
                                fontSize = 14.sp,
                            )
                        }
                    }
                }
            }
        }

        // "Are you still watching?" prompt when core pauses long binge sessions.
        if (stillAsking) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.82f))
                    .padding(24.dp),
                contentAlignment = Alignment.Center,
            ) {
                Column(
                    Modifier
                        .widthIn(max = 420.dp)
                        .clip(RoundedCornerShape(Corner.CARD.dp))
                        .background(Plate)
                        .border(1.dp, Color.White.copy(alpha = 0.14f), RoundedCornerShape(Corner.CARD.dp))
                        .padding(24.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(18.dp),
                ) {
                    Text(
                        words["player.still"].orEmpty(),
                        color = Color.White,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        textAlign = TextAlign.Center,
                    )
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Box(
                            Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(Corner.BUTTON.dp))
                                .background(Accent)
                                .clickable {
                                    shell.act(ActionUnpause)
                                    woke += 1
                                }
                                .saysItsWords()
                                .padding(vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                words["player.still.yes"].orEmpty(),
                                color = Color.White,
                                fontSize = 14.sp,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Box(
                            Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(Corner.BUTTON.dp))
                                .background(Color.White.copy(alpha = 0.14f))
                                .clickable { leave() }
                                .saysItsWords()
                                .padding(vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                words["player.still.no"].orEmpty(),
                                color = Color.White,
                                fontSize = 14.sp,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }

        // TimeWindow skip marks (visible even when transport controls auto-hide; hidden when locked)
        if (!locked && !showTracks && !stillAsking && !skipWord.isNullOrEmpty()) {
            Row(
                Modifier
                    .align(Alignment.BottomEnd)
                    .navigationBarsPadding()
                    .padding(end = 24.dp, bottom = if (shown) 168.dp else 24.dp)
                    .clip(RoundedCornerShape(Corner.BUTTON.dp))
                    .background(Color.Black.copy(alpha = 0.78f))
                    .border(1.dp, Color.White.copy(alpha = 0.6f), RoundedCornerShape(Corner.BUTTON.dp))
                    .clickable {
                        if (part != null) seekTo(skipTargetMs(part))
                        else if (closing != null) goNext()
                    }
                    .saysItsWords()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (part == null && closing != null) {
                    Icon(
                        painterResource(R.drawable.icon_next),
                        null,
                        Modifier.size(18.dp),
                        tint = Color.White,
                    )
                }
                Text(
                    skipWord,
                    color = Color.White,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                )
            }
        }

        // Screen lock: exposes only the unlock control
        if (locked) {
            Row(
                Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(bottom = 28.dp)
                    .clip(RoundedCornerShape(Corner.BUTTON.dp))
                    .background(Color.Black.copy(alpha = 0.78f))
                    .border(1.dp, Color.White.copy(alpha = 0.6f), RoundedCornerShape(Corner.BUTTON.dp))
                    .clickable {
                        locked = false
                        woke += 1
                    }
                    .saysItsWords()
                    .padding(horizontal = 18.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    painterResource(R.drawable.icon_locked),
                    null,
                    Modifier.size(20.dp),
                    tint = Color.White,
                )
                Text(
                    words["player.unlock"].orEmpty(),
                    color = Color.White,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                )
            }
        }

        // Audio & Subtitle track picker modal sheet
        if (showTracks && !locked) {
            TrackPickerSheet(
                shell = shell,
                seen = seen,
                onDismiss = {
                    showTracks = false
                    woke += 1
                },
            )
        }
    }
}

@Composable
private fun TrackPickerSheet(
    shell: Shell,
    seen: Seen,
    onDismiss: () -> Unit,
) {
    val words = seen.words
    val sounds = distinctTracks(seen.audio)
    val lines = distinctTracks(seen.text)
    val noneSelected = lines.none { it.selected == true }

    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.72f))
            .pointerInput(Unit) {
                detectTapGestures { onDismiss() }
            },
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .widthIn(max = 720.dp)
                .heightIn(max = 460.dp)
                .pointerInput(Unit) {
                    detectTapGestures {}
                }
                .background(
                    Plate,
                    RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp),
                )
                .navigationBarsPadding()
                .padding(horizontal = 24.dp, vertical = 20.dp),
        ) {
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier
                        .clip(RoundedCornerShape(Corner.BUTTON.dp))
                        .clickable(onClick = onDismiss)
                        .saysItsWords()
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                ) {
                    Text(
                        words["say.close"].orEmpty(),
                        color = Color.White,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }

            Spacer(Modifier.height(8.dp))

            Row(
                Modifier
                    .fillMaxWidth()
                    .weight(1f, fill = false),
                horizontalArrangement = Arrangement.spacedBy(24.dp),
            ) {
                Column(
                    Modifier
                        .weight(1f)
                        .verticalScroll(rememberScrollState()),
                ) {
                    Text(
                        words["player.audio"].orEmpty(),
                        color = Muted,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(bottom = 8.dp),
                    )
                    sounds.forEach { sound ->
                        val chosen = sound.selected == true
                        TrackOptionRow(
                            label = trackName(sound, seen.language),
                            chosen = chosen,
                            chosenState = words["say.chosen"].orEmpty(),
                            onClick = { shell.act(ActionSelectAudio(track = sound.id)) },
                        )
                    }
                }

                Column(
                    Modifier
                        .weight(1f)
                        .verticalScroll(rememberScrollState()),
                ) {
                    Text(
                        words["player.subtitles"].orEmpty(),
                        color = Muted,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(bottom = 8.dp),
                    )
                    TrackOptionRow(
                        label = words["player.subtitles_off"].orEmpty(),
                        chosen = noneSelected,
                        chosenState = words["say.chosen"].orEmpty(),
                        onClick = { shell.act(ActionSelectText(track = null)) },
                    )
                    lines.forEach { line ->
                        val chosen = line.selected == true
                        TrackOptionRow(
                            label = trackName(line, seen.language),
                            chosen = chosen,
                            chosenState = words["say.chosen"].orEmpty(),
                            onClick = { shell.act(ActionSelectText(track = line.id)) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun TrackOptionRow(
    label: String,
    chosen: Boolean,
    chosenState: String,
    onClick: () -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Corner.FIELD.dp))
            .clickable(onClick = onClick)
            .saysItsWords(if (chosen) chosenState else "")
            .padding(horizontal = 10.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            label,
            color = if (chosen) Accent else Color.White,
            fontSize = 15.sp,
            fontWeight = if (chosen) FontWeight.Bold else FontWeight.Normal,
            modifier = Modifier.weight(1f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (chosen) {
            Icon(
                painterResource(R.drawable.icon_check),
                null,
                Modifier.size(18.dp),
                tint = Accent,
            )
        }
    }
}
