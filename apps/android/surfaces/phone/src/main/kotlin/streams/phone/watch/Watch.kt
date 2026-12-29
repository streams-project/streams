package streams.phone

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.media.AudioManager
import android.provider.Settings
import streams.ports.text
import android.view.View
import android.view.WindowManager
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.foundation.layout.width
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
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import contract.Address
import contract.v1.Cue
import contract.v1.DownloadGrant
import contract.v1.DownloadGrantRequest
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.SubtitleBody
import contract.v1.TimeWindow
import contract.v1.Track
import contract.v1.WindowKind
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.math.roundToLong
import kotlinx.coroutines.delay
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import streams.ports.ActionNextSubtitleFile
import streams.ports.ActionPause
import streams.ports.ActionSeek
import streams.ports.ActionSelectAudio
import streams.ports.ActionSelectText
import streams.ports.ActionSetRate
import streams.ports.ActionStop
import streams.ports.ActionUnpause
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.readOrNull
import streams.shared.Accent
import streams.shared.Corner
import streams.shared.Join
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.decoration
import streams.shared.fill
import streams.shared.formatTrackLabel
import streams.shared.formatTrackLabels
import streams.shared.normalizedTrackLanguage
import streams.shared.number
import streams.shared.read
import streams.shared.says
import streams.shared.saysItsWords

private const val CONTROLS_MS = 3000L
private const val SEEK_MS = 10_000L
private const val SEEK_SETTLE_HOLD_MS = 1500L
private const val GESTURE_HUD_MS = 750L
private const val CUE_POLL_MS = 200L

internal val PLAYBACK_RATES = listOf(50, 75, 100, 125, 150, 200)

internal fun isLiveStream(seen: Seen): Boolean {
    val state = seen.play?.state ?: return false
    if (state in setOf(
            PlayState.PLAY_STATE_RESOLVING,
            PlayState.PLAY_STATE_STARTING,
            PlayState.PLAY_STATE_FAILED,
        )
    ) {
        return false
    }
    return seen.lengthMs <= 0L
}

internal fun activeRatePercent(play: PlayView?): Int =
    if (play?.hasRatePercent() == true && play.ratePercent > 0) play.ratePercent else 100

internal fun formatRate(percent: Int): String {
    val whole = percent / 100
    val frac = percent % 100
    return when {
        frac == 0 -> "$whole.0x"
        frac % 10 == 0 -> "$whole.${frac / 10}x"
        else -> "$whole.${frac.toString().padStart(2, '0')}x"
    }
}

internal fun activeCueAt(cues: List<Cue>, positionMs: Long): Cue? =
    cues.firstOrNull { positionMs >= it.startMs && positionMs < it.endMs }

internal data class SubtitleOption(
    val id: String,
    val label: String,
    val selected: Boolean,
    val sidecar: Boolean,
)

internal fun subtitleOptions(seen: Seen): List<SubtitleOption> {
    val play = seen.play
    val activeSidecarId = play?.takeIf { it.hasActiveSubtitleFile() }?.activeSubtitleFile?.takeIf { it.isNotBlank() }
    val sidecarLanguages = play?.takeIf { it.hasSubtitles() }?.subtitles?.languagesList.orEmpty()
        .filter { it.filesList.isNotEmpty() }
    val activeSidecarLang = sidecarLanguages.firstOrNull { lang -> lang.filesList.any { it.id == activeSidecarId } }
    val activeSidecarNorm = normalizedTrackLanguage(activeSidecarLang?.lang)
    val fallbackSubtitle = seen.words["player.subtitles"].orEmpty()

    val embedded = distinctTracks(seen.text).filter { emb ->
        val embLang = normalizedTrackLanguage(emb.takeIf { it.hasLang() }?.lang)
        activeSidecarNorm == null || embLang == null || embLang != activeSidecarNorm
    }
    val embeddedLabels = formatTrackLabels(embedded, seen.language, fallbackSubtitle)
    val embeddedOptions = embedded.mapIndexed { idx, track ->
        SubtitleOption(
            id = track.id,
            label = embeddedLabels[idx],
            selected = activeSidecarId == null && track.selected == true,
            sidecar = false,
        )
    }
    val sidecarOptions = sidecarLanguages.mapNotNull { lang ->
        val isActiveLang = lang == activeSidecarLang
        val langNorm = normalizedTrackLanguage(lang.lang)
        if (!isActiveLang && langNorm != null && embedded.any { normalizedTrackLanguage(it.takeIf { t -> t.hasLang() }?.lang) == langNorm }) {
            return@mapNotNull null
        }
        val fileId = if (isActiveLang) activeSidecarId!! else lang.filesList.first().id
        val label = formatTrackLabel(
            lang = lang.lang,
            label = lang.label,
            id = fileId,
            uiLanguage = seen.language,
            fallback = fallbackSubtitle,
        )
        SubtitleOption(
            id = fileId,
            label = label,
            selected = isActiveLang,
            sidecar = true,
        )
    }
    return embeddedOptions + sidecarOptions
}

internal fun canCycleSubtitleFile(play: PlayView?): Boolean {
    val activeId = play?.takeIf { it.hasActiveSubtitleFile() }?.activeSubtitleFile?.takeIf { it.isNotBlank() }
        ?: return false
    val languages = play.takeIf { it.hasSubtitles() }?.subtitles?.languagesList.orEmpty()
    return languages.any { lang -> lang.filesList.size > 1 && lang.filesList.any { it.id == activeId } }
}

private enum class DragKind { BRIGHTNESS, VOLUME }

private fun findActivity(context: Context): Activity? {
    var cur: Context? = context
    while (cur is ContextWrapper) {
        if (cur is Activity) return cur
        cur = cur.baseContext
    }
    return null
}

/**
 * Classifies horizontal double-tap position into rewind (-1), center toggle (0), or forward (+1).
 */
internal fun doubleTapZone(x: Float, width: Float): Int {
    if (width <= 0f) return 0
    val ratio = x / width
    return when {
        ratio < 0.35f -> -1
        ratio > 0.65f -> 1
        else -> 0
    }
}

/**
 * Computes a clamped [minLevel, 1f] level from a vertical drag delta (upward drag is negative dy).
 */
internal fun adjustedLevel(current: Float, dragDy: Float, height: Float, minLevel: Float = 0f): Float {
    val span = (height * 0.65f).coerceAtLeast(1f)
    return (current - (dragDy / span)).coerceIn(minLevel, 1f)
}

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
    seen.play?.windowsList?.firstOrNull { it.kind in kinds && seen.positionMs in it.startMs until it.endMs }

internal fun skipTargetMs(window: TimeWindow): Long = if (window.hasSeekToMs()) window.seekToMs else window.endMs

internal fun seekTargetMs(positionMs: Long, lengthMs: Long, deltaMs: Long): Long {
    val next = positionMs + deltaMs
    return if (lengthMs > 0) next.coerceIn(0L, lengthMs) else next.coerceAtLeast(0L)
}

internal fun distinctTracks(tracks: List<Track>): List<Track> =
    tracks.groupBy { track ->
        normalizedTrackLanguage(track.takeIf { it.hasLang() }?.lang) ?: track.id
    }.values.map { same -> same.firstOrNull { it.selected == true } ?: same.first() }

internal fun trackName(track: Track, language: String, fallback: String = ""): String =
    formatTrackLabel(
        lang = track.takeIf { it.hasLang() }?.lang,
        label = track.label,
        id = track.id,
        uiLanguage = language,
        fallback = fallback,
    )

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun Watch(shell: Shell, seen: Seen, tv: Boolean) {
    val words = seen.words
    val play = seen.play
    var woke by remember { mutableIntStateOf(1) }
    var shown by remember { mutableStateOf(true) }
    var locked by remember { mutableStateOf(false) }
    var showTracks by remember { mutableStateOf(false) }
    var showSpeed by remember { mutableStateOf(false) }
    var sidecarCues by remember { mutableStateOf<List<Cue>>(emptyList()) }
    var activeCueText by remember { mutableStateOf<String?>(null) }
    var dragging by remember { mutableStateOf(false) }
    var dragMs by remember { mutableLongStateOf(0L) }
    var pendingSeekMs by remember { mutableStateOf<Long?>(null) }
    var downloadMessage by remember { mutableStateOf<String?>(null) }
    var downloadBusy by remember { mutableStateOf(false) }
    var downloadsChanged by remember { mutableIntStateOf(0) }
    var savedPath by remember { mutableStateOf<String?>(null) }
    var seekFlashDir by remember { mutableIntStateOf(0) }
    var seekFlashSeconds by remember { mutableIntStateOf(0) }
    var seekFlashNonce by remember { mutableIntStateOf(0) }
    var activeDrag by remember { mutableStateOf<DragKind?>(null) }
    var dragLevel by remember { mutableFloatStateOf(0f) }
    var dragHudNonce by remember { mutableIntStateOf(0) }
    var brightnessOverridden by remember { mutableStateOf(false) }
    val context = LocalContext.current
    val layoutDirection = LocalLayoutDirection.current
    val work = androidx.compose.runtime.rememberCoroutineScope()
    val focus = remember { FocusRequester() }

    DisposableEffect(context) {
        val activity = findActivity(context)
        val initialBrightness = activity?.window?.attributes?.screenBrightness
            ?: WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
        onDispose {
            if (brightnessOverridden && activity != null) {
                val params = activity.window.attributes
                params.screenBrightness = initialBrightness
                activity.window.attributes = params
            }
        }
    }

    val playing = play?.state == PlayState.PLAY_STATE_PLAYING
    val failed = play?.state == PlayState.PLAY_STATE_FAILED
    val live = isLiveStream(seen)
    val stillAsking = play?.stillAsking == true && !failed
    val buffering = play?.state in setOf(
        PlayState.PLAY_STATE_RESOLVING,
        PlayState.PLAY_STATE_STARTING,
        PlayState.PLAY_STATE_STALLED,
        PlayState.PLAY_STATE_SWITCHING,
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
        if (live) return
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
        val episode = play?.takeIf { it.hasNextEpisode() }?.nextEpisode ?: return
        val path = play.title.text.replace(':', '/')
        shell.swap("${Address.WATCH}$path/${episode.season}/${episode.episode}")
    }

    fun retryCurrent() {
        val current = play ?: return
        val path = current.title.text.replace(':', '/')
        val ep = current.takeIf { it.hasEpisode() }?.episode
        val address = if (ep != null) "${Address.WATCH}$path/${ep.season}/${ep.episode}" else "${Address.WATCH}$path"
        shell.swap(address)
    }

    val downloadScope = seen.server.trimEnd('/') + "/" + seen.sessionScope.orEmpty()
    val download = shell.downloads
    LaunchedEffect(download, downloadScope, seen.active, play?.title, play?.takeIf { it.hasEpisode() }?.episode, downloadsChanged, tv) {
        val title = play?.title
        val episode = play?.takeIf { it.hasEpisode() }?.episode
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
        val playId = current.takeIf { it.hasDownloadPlayId() }?.downloadPlayId ?: return
        val profile = seen.active ?: return
        val sessionScope = seen.sessionScope ?: return
        val server = seen.server.trimEnd('/')
        val adapter = download ?: return
        val attemptId = current.takeIf { it.hasAttempt() }?.attempt ?: return
        if (!playId.matches(Regex("[A-Za-z0-9_-]{1,128}"))) return
        downloadBusy = true
        downloadMessage = null
        val expectedTitle = current.title
        val expectedEpisode = current.takeIf { it.hasEpisode() }?.episode
        val expectedAttemptId = attemptId
        val reqBytes = DownloadGrantRequest.newBuilder().setAttemptId(attemptId).build().toByteArray()
        shell.send("POST", "/v1/play/$playId/download", reqBytes) { status, body ->
            val latest = shell.seen.value
            val latestPlay = latest.play
            val latestPlayId = latestPlay?.takeIf { it.hasDownloadPlayId() }?.downloadPlayId
            val latestAttempt = latestPlay?.takeIf { it.hasAttempt() }?.attempt
            val latestEpisode = latestPlay?.takeIf { it.hasEpisode() }?.episode
            if (status !in 200..299 || latest.server.trimEnd('/') != server || latest.active != profile || latest.sessionScope != sessionScope || latestPlayId != playId || latestAttempt != expectedAttemptId || latestPlay.title != expectedTitle || latestEpisode != expectedEpisode) {
                work.launch { downloadBusy = false; downloadMessage = words["player.download_failed"].orEmpty() }
                return@send
            }
            val grant = readOrNull { DownloadGrant.parseFrom(body) }
            val grantEpisode = grant?.takeIf { it.hasEpisode() }?.episode
            if (grant == null || grant.profileId != profile || grant.title != expectedTitle || grantEpisode != expectedEpisode) {
                work.launch { downloadBusy = false; downloadMessage = words["player.download_failed"].orEmpty() }
                return@send
            }
            work.launch {
                val transferred = withContext(Dispatchers.IO) {
                    val before = shell.seen.value
                    val beforePlay = before.play
                    val beforePlayId = beforePlay?.takeIf { it.hasDownloadPlayId() }?.downloadPlayId
                    val beforeAttempt = beforePlay?.takeIf { it.hasAttempt() }?.attempt
                    val beforeEpisode = beforePlay?.takeIf { it.hasEpisode() }?.episode
                    before.server.trimEnd('/') == server && before.active == profile && before.sessionScope == sessionScope && beforePlayId == playId && beforeAttempt == expectedAttemptId && beforePlay.title == expectedTitle && beforeEpisode == expectedEpisode && adapter.download(downloadScope, grant, before.detail?.takeIf { it.title == expectedTitle }?.name)
                }
                val after = shell.seen.value
                val afterPlay = after.play
                val afterPlayId = afterPlay?.takeIf { it.hasDownloadPlayId() }?.downloadPlayId
                val afterAttempt = afterPlay?.takeIf { it.hasAttempt() }?.attempt
                val stillCurrent = after.server.trimEnd('/') == server && after.active == profile && after.sessionScope == sessionScope && afterPlayId == playId && afterAttempt == expectedAttemptId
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
    val activeSubtitleFile = play?.takeIf { it.hasActiveSubtitleFile() }?.activeSubtitleFile?.takeIf { it.isNotBlank() }
    LaunchedEffect(activeSubtitleFile) {
        if (activeSubtitleFile == null) {
            sidecarCues = emptyList()
            activeCueText = null
            return@LaunchedEffect
        }
        val body = shell.read("/v1/subtitles/$activeSubtitleFile", SubtitleBody::parseFrom)
        sidecarCues = body?.cuesList.orEmpty()
    }
    val latestCuePositionMs by rememberUpdatedState(activeMs)
    fun currentCueMs(): Long {
        val live = shell.player.now()
        return if (live > 0L) live else latestCuePositionMs
    }
    LaunchedEffect(sidecarCues, activeSubtitleFile, playing) {
        if (sidecarCues.isEmpty() || activeSubtitleFile == null) {
            activeCueText = null
            return@LaunchedEffect
        }
        activeCueText = activeCueAt(sidecarCues, currentCueMs())?.text?.takeIf { it.isNotBlank() }
        if (playing) {
            while (true) {
                delay(CUE_POLL_MS)
                activeCueText = activeCueAt(sidecarCues, currentCueMs())?.text?.takeIf { it.isNotBlank() }
            }
        }
    }
    LaunchedEffect(sidecarCues, activeSubtitleFile, activeMs, playing) {
        if (!playing) {
            activeCueText = if (sidecarCues.isEmpty() || activeSubtitleFile == null) {
                null
            } else {
                activeCueAt(sidecarCues, currentCueMs())?.text?.takeIf { it.isNotBlank() }
            }
        }
    }
    LaunchedEffect(pendingSeekMs) {
        if (pendingSeekMs != null) {
            delay(SEEK_SETTLE_HOLD_MS)
            pendingSeekMs = null
        }
    }
    LaunchedEffect(woke, playing, dragging, showTracks, showSpeed, locked) {
        if (locked) {
            shown = false
            return@LaunchedEffect
        }
        shown = true
        if (playing && !dragging && !showTracks && !showSpeed) {
            delay(CONTROLS_MS)
            shown = false
        }
    }
    LaunchedEffect(seekFlashNonce) {
        if (seekFlashNonce > 0) {
            delay(GESTURE_HUD_MS)
            seekFlashDir = 0
            seekFlashSeconds = 0
        }
    }
    LaunchedEffect(dragHudNonce) {
        if (dragHudNonce > 0) {
            delay(GESTURE_HUD_MS)
            activeDrag = null
        }
    }
    LaunchedEffect(Unit) { focus.requestFocus() }

    val latestShown by rememberUpdatedState(shown)
    val latestPlaying by rememberUpdatedState(playing)
    val latestLive by rememberUpdatedState(live)
    val latestActiveMs by rememberUpdatedState(activeMs)
    val latestLengthMs by rememberUpdatedState(seen.lengthMs)
    val latestGesturesAllowed by rememberUpdatedState(!tv && !locked && !failed && !showTracks && !showSpeed && !stillAsking)

    BackHandler(enabled = showTracks || showSpeed || locked) {
        if (showSpeed) {
            showSpeed = false
            woke += 1
        } else if (showTracks) {
            showTracks = false
            woke += 1
        }
    }

    val part = if (!failed && !live) windowNow(seen, setOf(WindowKind.WINDOW_KIND_INTRO, WindowKind.WINDOW_KIND_RECAP)) else null
    val closing = if (!failed && !live && play?.hasNextEpisode() == true) windowNow(seen, setOf(WindowKind.WINDOW_KIND_CREDITS)) else null
    val skipWord = when {
        part?.kind == WindowKind.WINDOW_KIND_INTRO -> words["player.skip_intro"]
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
                if (locked || showTracks || showSpeed || event.type != KeyEventType.KeyDown) return@onKeyEvent false
                woke += 1
                when (event.key) {
                    Key.DirectionCenter, Key.Enter, Key.MediaPlayPause -> toggle()
                    Key.DirectionLeft -> if (!live) seekTo(seekTargetMs(activeMs, seen.lengthMs, -SEEK_MS))
                    Key.DirectionRight -> if (!live) seekTo(seekTargetMs(activeMs, seen.lengthMs, SEEK_MS))
                    else -> return@onKeyEvent false
                }
                true
            }
            .then(
                if (!locked && !shown && !showTracks && !showSpeed) {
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

        if (!failed && !stillAsking) {
            val shortLandscape = LocalConfiguration.current.screenHeightDp < 540
            activeCueText?.let { cueText ->
                val cueModifier = if (shown && !locked && shortLandscape) {
                    Modifier
                        .align(Alignment.TopCenter)
                        .statusBarsPadding()
                        .padding(horizontal = 24.dp)
                        .padding(top = 64.dp)
                } else {
                    Modifier
                        .align(Alignment.BottomCenter)
                        .navigationBarsPadding()
                        .padding(horizontal = 24.dp)
                        .padding(bottom = if (shown && !locked) 172.dp else 32.dp)
                }
                Box(
                    cueModifier
                        .widthIn(max = 640.dp)
                        .clip(RoundedCornerShape(Corner.CHIP.dp))
                        .background(Color.Black.copy(alpha = 0.72f))
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                ) {
                    Text(
                        cueText,
                        color = Color.White,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Medium,
                        textAlign = TextAlign.Center,
                    )
                }
            }
        }

        if (!tv && !locked && !failed && !showTracks && !showSpeed && !stillAsking) {
            Box(
                Modifier
                    .fillMaxSize()
                    .pointerInput(Unit) {
                        detectTapGestures(
                            onTap = {
                                if (!latestGesturesAllowed) return@detectTapGestures
                                if (latestShown) {
                                    shown = false
                                } else {
                                    woke += 1
                                    shell.act(if (latestPlaying) ActionPause else ActionUnpause)
                                }
                            },
                            onDoubleTap = { offset ->
                                if (!latestGesturesAllowed) return@detectTapGestures
                                when (val zone = doubleTapZone(offset.x, size.width.toFloat())) {
                                    -1, 1 -> {
                                        if (!latestLive) {
                                            val delta = if (zone < 0) -SEEK_MS else SEEK_MS
                                            seekTo(seekTargetMs(latestActiveMs, latestLengthMs, delta))
                                            seekFlashSeconds = if (seekFlashDir == zone) seekFlashSeconds + 10 else 10
                                            seekFlashDir = zone
                                            seekFlashNonce += 1
                                        }
                                    }
                                    else -> {
                                        woke += 1
                                        shell.act(if (latestPlaying) ActionPause else ActionUnpause)
                                    }
                                }
                            },
                        )
                    }
                    .pointerInput(Unit) {
                        var kind: DragKind? = null
                        var level = 0.5f
                        var audioManager: AudioManager? = null
                        var maxVol = 1
                        var lastAppliedVol = -1
                        detectVerticalDragGestures(
                            onDragStart = { start ->
                                if (!latestGesturesAllowed) {
                                    kind = null
                                    return@detectVerticalDragGestures
                                }
                                if (start.x < size.width / 2f) {
                                    kind = DragKind.BRIGHTNESS
                                    val win = findActivity(context)?.window
                                    val current = win?.attributes?.screenBrightness ?: -1f
                                    level = if (current >= 0f) {
                                        current.coerceIn(0.05f, 1f)
                                    } else {
                                        val sys = runCatching {
                                            Settings.System.getInt(
                                                context.contentResolver,
                                                Settings.System.SCREEN_BRIGHTNESS,
                                            ) / 255f
                                        }.getOrDefault(0.5f)
                                        sys.coerceIn(0.05f, 1f)
                                    }
                                } else {
                                    kind = DragKind.VOLUME
                                    val am = context.getSystemService(Context.AUDIO_SERVICE) as? AudioManager
                                    audioManager = am
                                    maxVol = (am?.getStreamMaxVolume(AudioManager.STREAM_MUSIC) ?: 15).coerceAtLeast(1)
                                    val curVol = am?.getStreamVolume(AudioManager.STREAM_MUSIC) ?: (maxVol / 2)
                                    lastAppliedVol = curVol
                                    level = (curVol.toFloat() / maxVol.toFloat()).coerceIn(0f, 1f)
                                }
                                activeDrag = kind
                                dragLevel = level
                            },
                            onVerticalDrag = { _, dragAmount ->
                                val active = kind ?: return@detectVerticalDragGestures
                                val minVal = if (active == DragKind.BRIGHTNESS) 0.05f else 0f
                                level = adjustedLevel(level, dragAmount, size.height.toFloat(), minLevel = minVal)
                                dragLevel = level
                                activeDrag = active
                                when (active) {
                                    DragKind.BRIGHTNESS -> {
                                        findActivity(context)?.window?.let { win ->
                                            val params = win.attributes
                                            params.screenBrightness = level
                                            win.attributes = params
                                            brightnessOverridden = true
                                        }
                                    }
                                    DragKind.VOLUME -> {
                                        val target = (level * maxVol).roundToInt().coerceIn(0, maxVol)
                                        if (target != lastAppliedVol) {
                                            lastAppliedVol = target
                                            audioManager?.setStreamVolume(AudioManager.STREAM_MUSIC, target, 0)
                                        }
                                    }
                                }
                            },
                            onDragEnd = {
                                if (kind != null) {
                                    kind = null
                                    dragHudNonce += 1
                                }
                            },
                            onDragCancel = {
                                if (kind != null) {
                                    kind = null
                                    dragHudNonce += 1
                                }
                            },
                        )
                    },
            )
        }

        if (seekFlashDir != 0 && seekFlashSeconds > 0 && !locked && !failed) {
            val isBack = seekFlashDir < 0
            Row(
                Modifier
                    .align(if (isBack) Alignment.CenterStart else Alignment.CenterEnd)
                    .padding(horizontal = 36.dp, vertical = 12.dp)
                    .padding(bottom = if (shown) 164.dp else 0.dp)
                    .clip(RoundedCornerShape(Corner.PANEL.dp))
                    .background(Color.Black.copy(alpha = 0.68f))
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    painterResource(if (isBack) R.drawable.icon_back_10 else R.drawable.icon_forward_10),
                    null,
                    Modifier.size(24.dp),
                    tint = Color.White,
                )
                Text(
                    (if (isBack) "-" else "+") + number(abs(seekFlashSeconds).toString()),
                    color = Color.White,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                )
            }
        }

        activeDrag?.let { kind ->
            if (!locked && !failed) {
                val pct = (dragLevel * 100f).roundToInt().coerceIn(0, 100)
                Column(
                    Modifier
                        .align(if (kind == DragKind.BRIGHTNESS) Alignment.CenterStart else Alignment.CenterEnd)
                        .padding(horizontal = 28.dp)
                        .clip(RoundedCornerShape(Corner.PANEL.dp))
                        .background(Color.Black.copy(alpha = 0.72f))
                        .padding(horizontal = 12.dp, vertical = 14.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Box(
                        Modifier
                            .width(6.dp)
                            .height(110.dp)
                            .clip(CircleShape)
                            .background(Color.White.copy(alpha = 0.25f)),
                        contentAlignment = Alignment.BottomCenter,
                    ) {
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .fillMaxHeight(dragLevel.coerceIn(0f, 1f))
                                .background(if (kind == DragKind.BRIGHTNESS) Accent else Color.White, CircleShape),
                        )
                    }
                    Text(
                        number("$pct%"),
                        color = Color.White,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }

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
                    .background(ControlsShade),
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
                        // icon_back.xml sets android:autoMirrored="true", so Compose mirrors it in RTL.
                        Modifier
                            .size(24.dp),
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
                    play?.takeIf { it.hasEpisode() }?.episode?.let { ep ->
                        Text(
                            "S${ep.season}: E${ep.episode}",
                            color = Color.White.copy(alpha = 0.75f),
                            fontSize = 13.sp,
                            maxLines = 1,
                        )
                    }
                }
            }

            // Center transport controls: play/pause, plus back/forward 10s when seekable (not live).
            if (!failed) {
                Row(
                    Modifier.align(Alignment.Center),
                    horizontalArrangement = Arrangement.spacedBy(36.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (!live) {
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
                    if (!live) {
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
            }

            // Bottom bar: LIVE status or clock + scrubber Slider, and action controls.
            Column(
                Modifier
                    .align(Alignment.BottomStart)
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(24.dp),
            ) {
                if (live) {
                    Row(
                        Modifier.padding(bottom = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Row(
                            Modifier
                                .clip(RoundedCornerShape((Corner.CHIP / 3).dp))
                                .background(Join.copy(alpha = 0.22f))
                                .border(1.dp, Join, RoundedCornerShape((Corner.CHIP / 3).dp))
                                .padding(horizontal = 8.dp, vertical = 3.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Box(Modifier.size(7.dp).background(Join, CircleShape))
                            Text(
                                words["player.live"].orEmpty(),
                                color = Color.White,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.ExtraBold,
                            )
                        }
                        if (activeMs > 0L) {
                            Text(
                                clock(activeMs),
                                color = Color.White.copy(alpha = 0.85f),
                                fontSize = 14.sp,
                            )
                        }
                    }
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .height(4.dp)
                            .background(Join, CircleShape),
                    )
                } else {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .padding(bottom = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Text(
                            clock(activeMs),
                            color = Color.White,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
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
                            thumb = {
                                Box(Modifier.size(20.dp), contentAlignment = Alignment.Center) {
                                    Box(
                                        Modifier
                                            .size(16.dp)
                                            .background(Accent, CircleShape)
                                            .border(2.dp, Color.White.copy(alpha = 0.30f), CircleShape),
                                    )
                                }
                            },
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
                                .weight(1f)
                                .semantics {
                                    contentDescription = position
                                    stateDescription = position
                                },
                        )
                        Text(
                            clock(seen.lengthMs),
                            color = Color.White.copy(alpha = 0.85f),
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                        )
                    }
                }
                FlowRow(
                    Modifier
                        .fillMaxWidth()
                        .padding(top = 8.dp),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    if (!live) {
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
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium,
                            )
                        }
                    }
                    if (!live && play?.hasNextEpisode() == true) {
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
                                fontSize = 13.sp,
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
                                showSpeed = false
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
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                    if (!live) {
                        val ratePercent = activeRatePercent(play)
                        val rateLabel = formatRate(ratePercent)
                        Row(
                            Modifier
                                .clip(RoundedCornerShape(Corner.BUTTON.dp))
                                .clickable {
                                    showSpeed = true
                                    showTracks = false
                                    woke += 1
                                }
                                .saysItsWords()
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                rateLabel,
                                color = if (ratePercent != 100) Accent else Color.White,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Bold,
                            )
                            Text(
                                words["player.speed"].orEmpty(),
                                color = Color.White,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium,
                            )
                        }
                    }
                    Row(
                        Modifier
                            .clip(RoundedCornerShape(Corner.BUTTON.dp))
                            .clickable {
                                showTracks = true
                                showSpeed = false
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
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                    if (!tv && download != null && play != null && seen.active != null && !seen.sessionScope.isNullOrBlank() && (play.hasDownloadPlayId() || savedPath != null)) {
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
                                        work.launch(Dispatchers.IO) { download.remove(downloadScope, play.title, play.takeIf { it.hasEpisode() }?.episode); downloadsChanged += 1 }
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
        if (!locked && !showTracks && !showSpeed && !stillAsking && !skipWord.isNullOrEmpty()) {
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

        // Playback speed picker modal sheet
        if (showSpeed && !locked) {
            SpeedPickerSheet(
                shell = shell,
                seen = seen,
                onDismiss = {
                    showSpeed = false
                    woke += 1
                },
            )
        }
    }
}

@Composable
private fun SpeedPickerSheet(
    shell: Shell,
    seen: Seen,
    onDismiss: () -> Unit,
) {
    val words = seen.words
    val activeRate = activeRatePercent(seen.play)
    val chosenState = words["say.chosen"].orEmpty()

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
                .widthIn(max = 680.dp)
                .pointerInput(Unit) {
                    detectTapGestures {}
                }
                .background(
                    Plate,
                    RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp),
                )
                .border(
                    1.dp,
                    Color.White.copy(alpha = 0.12f),
                    RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp),
                )
                .navigationBarsPadding()
                .padding(horizontal = 24.dp, vertical = 20.dp),
        ) {
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    words["player.speed"].orEmpty(),
                    color = Color.White,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Bold,
                )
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

            Spacer(Modifier.height(16.dp))

            // Netflix horizontal speed track: all 6 speeds visible without clipping on landscape.
            Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
                Box(
                    Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 28.dp)
                        .padding(top = 21.dp)
                        .height(2.dp)
                        .background(Color.White.copy(alpha = 0.28f), CircleShape),
                )
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceEvenly,
                    verticalAlignment = Alignment.Top,
                ) {
                    PLAYBACK_RATES.forEach { rate ->
                        val chosen = rate == activeRate
                        Column(
                            Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(Corner.CARD.dp))
                                .clickable {
                                    shell.act(ActionSetRate(percent = rate))
                                    onDismiss()
                                }
                                .saysItsWords(if (chosen) chosenState else "")
                                .padding(vertical = 8.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Box(Modifier.size(28.dp), contentAlignment = Alignment.Center) {
                                if (chosen) {
                                    Box(
                                        Modifier
                                            .size(24.dp)
                                            .background(Plate, CircleShape)
                                            .border(2.dp, Color.White, CircleShape),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Box(Modifier.size(12.dp).background(Accent, CircleShape))
                                    }
                                } else {
                                    Box(
                                        Modifier
                                            .size(12.dp)
                                            .background(Color.White.copy(alpha = 0.72f), CircleShape),
                                    )
                                }
                            }
                            Text(
                                text = formatRate(rate),
                                color = if (chosen) Color.White else Muted,
                                fontSize = 14.sp,
                                fontWeight = if (chosen) FontWeight.Bold else FontWeight.Medium,
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    }
                }
            }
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
    val soundLabels = formatTrackLabels(sounds, seen.language, words["player.audio"].orEmpty())
    val lines = subtitleOptions(seen)
    val noneSelected = lines.none { it.selected }
    val showNextSubtitle = canCycleSubtitleFile(seen.play)

    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.78f))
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
                .border(
                    1.dp,
                    Color.White.copy(alpha = 0.12f),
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
                        color = Color.White,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(start = 10.dp, bottom = 10.dp),
                    )
                    sounds.forEachIndexed { index, sound ->
                        val chosen = sound.selected == true
                        TrackOptionRow(
                            label = soundLabels[index],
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
                        color = Color.White,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(start = 10.dp, bottom = 10.dp),
                    )
                    TrackOptionRow(
                        label = words["player.subtitles_off"].orEmpty(),
                        chosen = noneSelected,
                        chosenState = words["say.chosen"].orEmpty(),
                        onClick = { shell.act(ActionSelectText(track = null)) },
                    )
                    lines.forEach { line ->
                        TrackOptionRow(
                            label = line.label,
                            chosen = line.selected,
                            chosenState = words["say.chosen"].orEmpty(),
                            onClick = { shell.act(ActionSelectText(track = line.id)) },
                        )
                    }
                    if (showNextSubtitle) {
                        Spacer(Modifier.height(8.dp))
                        TrackOptionRow(
                            label = words["player.next_subtitle"].orEmpty(),
                            chosen = false,
                            chosenState = "",
                            onClick = { shell.act(ActionNextSubtitleFile) },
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
            .background(if (chosen) Color.White.copy(alpha = 0.08f) else Color.Transparent)
            .clickable(onClick = onClick)
            .saysItsWords(if (chosen) chosenState else "")
            .padding(horizontal = 10.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(Modifier.size(18.dp), contentAlignment = Alignment.Center) {
            if (chosen) {
                Icon(
                    painterResource(R.drawable.icon_check),
                    null,
                    Modifier.size(18.dp),
                    tint = Accent,
                )
            }
        }
        Text(
            label,
            color = if (chosen) Color.White else Muted,
            fontSize = 15.sp,
            fontWeight = if (chosen) FontWeight.Bold else FontWeight.Normal,
            modifier = Modifier.weight(1f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
