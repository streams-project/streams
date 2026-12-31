package streams.tv

import streams.shared.number
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.runtime.CompositionLocalProvider
import android.view.View
import androidx.compose.ui.platform.LocalContext
import streams.shared.REPORT_HEADING
import streams.shared.Trouble
import streams.shared.reportBody
import streams.shared.reportBuild
import streams.shared.reportOffered
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DontMemoize
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.viewinterop.AndroidView
import coil3.compose.AsyncImage
import streams.ports.ActionCommand
import streams.ports.ActionNextSubtitleFile
import streams.ports.ActionPause
import streams.ports.ActionPlay
import streams.ports.ActionSeek
import streams.ports.ActionSelectAudio
import streams.ports.ActionSelectText
import streams.ports.ActionStop
import streams.ports.ActionUnpause
import contract.Address
import streams.ports.CommandRate
import contract.v1.ImageRole
import contract.v1.PlayState
import contract.v1.ProfileSettings
import contract.v1.Rating
import contract.v1.TitleDetail
import contract.v1.Track
import contract.v1.WindowKind
import kotlinx.coroutines.delay
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.shared.Accent
import streams.shared.Back
import streams.shared.Join
import streams.shared.fill
import streams.shared.R
import streams.shared.ref
import streams.shared.refType

private const val SHOWN_MS = 3000L
private const val SEEK_MS = 10_000L

/** How long the bar waits for the next press before it seeks, and for the picture to catch up. */
private const val SEEK_SETTLE_MS = 350L
private const val SEEK_CATCH_UP_MS = 1500L

/** How long the end waits, so the next episode can start before the page goes back. */
private const val ENDED_WAIT_MS = 800L

/** How far subtitles rise, as a share of the picture's height. */
private const val WORDS_LOW = 0f
private const val WORDS_HIGH = 0.2f

private enum class Reach { TOP, RATE, BAR, TRACKS }
private enum class Control { BACK, RESTART, NEXT, EPISODES, REPORT }

/**
 * The key a top control's word is under. Written once because it is asked for twice -- by the
 * drawing and by the saying -- and a second copy is how a control comes to draw one word and say
 * another.
 */
private fun wordOf(control: Control): String = when (control) {
    Control.BACK -> "player.back"
    Control.RESTART -> "player.restart"
    Control.NEXT -> "player.next"
    Control.EPISODES -> "title.episodes"
    Control.REPORT -> REPORT_HEADING
}

/**
 * The transport control's word: what pressing it would do, which is also the only thing that tells
 * a person whether the film is playing or paused.
 *
 * Measured 2026-11-13 on a Google TV Streamer: the player drew its glyph, focus moved visibly
 * across its controls, and the focused node's `content-desc` was `''` at every stop (notes/239).
 * The glyph says play or pause to an eye and nothing to a reader. Naming the control by its action
 * is what a reader has instead of the glyph: "Pause" means it is playing.
 */
private fun transportWord(playing: Boolean): String = if (playing) "say.pause" else "common.play"

private val Shade = Brush.verticalGradient(
    0f to Color.Black.copy(alpha = 0.55f),
    0.3f to Color.Transparent,
    0.6f to Color.Transparent,
    1f to Color.Black.copy(alpha = 0.7f),
)

private class RateChoice(val rating: Rating, val word: String, val icon: Int)

private val Rates = listOf(
    RateChoice(Rating.RATING_DOWN, "player.down", R.drawable.icon_thumb_down),
    RateChoice(Rating.RATING_UP, "player.up", R.drawable.icon_thumb_up),
    RateChoice(Rating.RATING_LOVE, "player.love", R.drawable.icon_love),
)

private fun clock(ms: Long): String {
    val seconds = ms / 1000
    val body = "%d:%02d".format(seconds / 60 % 60, seconds % 60)
    return number(if (seconds >= 3600) "${seconds / 3600}:" + "%02d:%02d".format(seconds / 60 % 60, seconds % 60) else body)
}

@Composable
private fun TopIcons(controls: List<Control>, focus: Int, words: Map<String, String>) {
    controls.forEachIndexed { index, control ->
        val on = index == focus
        val x = 120 + index * 124
        Box(
            Modifier
                .offset(x.ref, 112.ref)
                .size(72.ref)
                .background(if (on) Color.White else Color.Transparent, CircleShape)
                // The word under the glyph is drawn only for the control the remote is on; the
                // name is carried by every one of them, so the tree can be read and explored.
                .says(words[wordOf(control)], on),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                painterResource(
                    when (control) {
                        Control.BACK -> R.drawable.icon_back
                        Control.RESTART -> R.drawable.icon_restart
                        Control.NEXT -> R.drawable.icon_next
                        Control.EPISODES -> R.drawable.icon_episodes
                        Control.REPORT -> R.drawable.icon_report
                    },
                ),
                null,
                Modifier.size(46.ref),
                tint = if (on) Back else Color.White,
            )
        }
        if (on) {
            Text(
                words[wordOf(control)].orEmpty(),
                Modifier.offset((x - 90).ref, 202.ref).width(252.ref),
                fontSize = 28.refType,
                textAlign = TextAlign.Center,
            )
        }
    }
}

@Composable
private fun RatePills(focus: Int, chosen: Rating?, words: Map<String, String>) {
    Row(Modifier.offset(122.ref, 596.ref)) {
        Rates.forEachIndexed { index, rate ->
            val on = index == focus
            val ink = if (on) Back else Color.White
            Row(
                Modifier
                    .padding(end = 22.ref)
                    .height(62.ref)
                    .background(if (on) Color.White else Color.White.copy(alpha = if (chosen == rate.rating) 0.4f else 0.2f), CircleShape)
                    .padding(horizontal = 22.ref)
                    // A rating that is already given is drawn a shade brighter and said as chosen:
                    // the shade is the whole of what an eye gets and none of what a reader gets.
                    .says(sayBoth(words[rate.word], words["say.chosen"]?.takeIf { chosen == rate.rating }), on),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(painterResource(rate.icon), null, Modifier.size(34.ref), tint = ink)
                Spacer(Modifier.width(12.ref))
                Text(words[rate.word].orEmpty(), color = ink, fontSize = 28.refType, fontWeight = FontWeight.Bold)
            }
        }
    }
    Text(words["player.hint"].orEmpty(), Modifier.offset(122.ref, 694.ref), fontSize = 28.refType)
}

@Composable
private fun Bar(seen: Seen, at: Long, playing: Boolean, on: Boolean, live: Boolean, words: Map<String, String>) {
    val done = if (!live && seen.lengthMs > 0) (at.toFloat() / seen.lengthMs).coerceIn(0f, 1f) else 1f
    Box(
        Modifier
            .offset(262.ref, 874.ref)
            .size(78.ref)
            .background(if (on) Color.White else Color.Transparent, CircleShape)
            .says(words[transportWord(playing)], on),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painterResource(if (playing) R.drawable.icon_pause else R.drawable.icon_play),
            null,
            Modifier.size(48.ref),
            tint = if (on) Back else Color.White,
        )
    }
    val barSaid = if (live) {
        clock(at)
    } else {
        words["say.position"].orEmpty().fill("at", clock(at)).fill("length", clock(seen.lengthMs))
    }
    if (live) {
        Row(
            Modifier
                .offset(356.ref, 888.ref)
                .clip(shapeOf(Round.chip))
                .background(Join.copy(alpha = 0.25f))
                .border(2.ref, Join, shapeOf(Round.chip))
                .padding(horizontal = 14.ref, vertical = 6.ref),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.ref),
        ) {
            Box(Modifier.size(12.ref).background(Join, CircleShape))
            Text(words["player.live"].orEmpty(), color = Color.White, fontSize = 24.refType, fontWeight = FontWeight.ExtraBold)
        }
    } else {
        Text(
            clock(at),
            Modifier.offset(344.ref, 894.ref).width(120.ref),
            fontSize = 30.refType,
            textAlign = TextAlign.End,
            maxLines = 1,
            softWrap = false,
        )
    }
    val barX = if (live) 492 else 476
    val barW = if (live) 1036 else 1052
    Box(
        Modifier
            .offset(barX.ref, 910.ref)
            .size(barW.ref, 6.ref)
            .background(if (live) Join else Color.White.copy(alpha = 0.4f), CircleShape)
            .says(barSaid),
    ) {
        if (!live) {
            Box(Modifier.fillMaxWidth(done).fillMaxHeight().background(Accent, CircleShape))
        }
    }
    if (!live && on) {
        val knobX = (barX + (barW * done) - 10f).coerceIn(barX.toFloat(), (barX + barW - 20).toFloat())
        Box(
            Modifier
                .offset(knobX.toInt().ref, 903.ref)
                .size(20.ref)
                .background(Color.White, CircleShape),
        )
    }
    if (live) {
        if (at > 0L) {
            Text(clock(at), Modifier.offset(1548.ref, 894.ref), fontSize = 30.refType)
        }
    } else {
        Text(clock(seen.lengthMs), Modifier.offset(1548.ref, 894.ref), fontSize = 30.refType)
    }
}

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

/** The picture, and the controls that rise over it when the viewer reaches for the remote. */
@Composable
fun Watch(shell: Shell, seen: Seen) {
    val play = seen.play
    val words = seen.words
    val paused = play?.state == PlayState.PLAY_STATE_PAUSED
    val playing = play?.state == PlayState.PLAY_STATE_PLAYING
    val failed = play?.state == PlayState.PLAY_STATE_FAILED
    val live = isLiveStream(seen)
    var awake by remember { mutableIntStateOf(1) }
    var shown by remember { mutableStateOf(true) }
    var zone by remember { mutableStateOf(Reach.BAR) }
    var top by remember { mutableIntStateOf(0) }
    var rate by remember { mutableIntStateOf(1) }
    val detail by produceState(seen.detail?.takeIf { it.title == play?.title }, play?.title) {
        val key = play?.title ?: return@produceState
        if (value == null) {
            value = shell.read("/v1/titles/" + key.text.replace(':', '/'), TitleDetail::parseFrom)
        }
    }
    val givenRating = detail?.takeIf { it.hasRating() }?.rating
    var rated by remember(givenRating) { mutableStateOf(givenRating) }
    val asking = play?.stillAsking == true
    var stay by remember { mutableIntStateOf(0) }
    // Try Again first, and first again at every new failure.
    var failedAt by remember(failed) { mutableIntStateOf(0) }
    var track by remember { mutableIntStateOf(0) }
    var aim by remember { mutableStateOf<Long?>(null) }
    val panel = remember { TrackPanelState() }
    val report = remember { ReportState() }
    // The episodes over the film, which waits for them. They close when the film moves on.
    var browsing by remember(play?.title, play?.episode) { mutableStateOf(false) }
    var waited by remember(play?.title, play?.episode) { mutableStateOf(false) }
    val context = LocalContext.current
    val episode = play?.takeIf { it.hasEpisode() }?.episode
    val side = remember(play?.title, episode) { SideWords() }
    val sideTracks = sidecarTracksOf(play)
    val choices = choicesOf(seen, sideTracks)
    val part = if (!live) seen.windowNow(setOf(WindowKind.WINDOW_KIND_INTRO, WindowKind.WINDOW_KIND_RECAP)) else null
    val next = play?.takeIf { it.hasNextEpisode() }?.nextEpisode
    val closing = if (!live) seen.windowNow(setOf(WindowKind.WINDOW_KIND_CREDITS))?.takeIf { next != null } else null
    val age = seen.windowNow(setOf(WindowKind.WINDOW_KIND_AGE_CARD))?.takeIf { it.hasText() }?.text
    val controls = buildList {
        add(Control.BACK)
        if (!live) add(Control.RESTART)
        if (!live && next != null) add(Control.NEXT)
        if (!live && play?.hasEpisode() == true && (detail?.seasonsCount ?: 0) > 0) add(Control.EPISODES)
        if (reportOffered(seen.profiles.size, words)) add(Control.REPORT)
    }
    val topIndex = top.coerceIn(0, controls.lastIndex)
    LaunchedEffect(awake, paused, panel.open, report.open, browsing) {
        shown = true
        if (!paused && !panel.open && !report.open && !browsing) {
            delay(SHOWN_MS)
            shown = false
            zone = Reach.BAR
        }
    }
    LaunchedEffect(shown) { shell.player.lift(if (shown) WORDS_HIGH else WORDS_LOW) }
    val kept by produceState<ProfileSettings?>(null, seen.sessionScope) {
        value = if (seen.sessionScope != null) {
            shell.read("/v1/profiles/me/settings", ProfileSettings::parseFrom)
        } else {
            null
        }
    }
    LaunchedEffect(kept) {
        val look = kept?.subtitleStyleMap.orEmpty()
        shell.player.wordsLook(
            look["size"]?.toIntOrNull() ?: 1,
            look["color"] ?: "#ffffff",
            look["background"] ?: "none",
        )
    }
    // Fetch cues for the Core-selected sidecar subtitle file whenever it changes.
    val activeSubtitleFile = play?.takeIf { it.hasActiveSubtitleFile() }?.activeSubtitleFile?.takeIf { it.isNotBlank() }
    LaunchedEffect(activeSubtitleFile) {
        side.loadFile(shell, activeSubtitleFile)
    }
    // When the next episode is starting, the state moves on and this never reaches the back.
    LaunchedEffect(play?.state, asking) {
        if (play?.state == PlayState.PLAY_STATE_ENDED && !asking) {
            delay(ENDED_WAIT_MS)
            shell.back()
        }
    }
    LaunchedEffect(aim) {
        val target = aim ?: return@LaunchedEffect
        delay(SEEK_SETTLE_MS)
        shell.act(ActionSeek(toMs = target))
        delay(SEEK_CATCH_UP_MS)
        aim = null
    }
    val title = play?.title

    fun toggle() = shell.act(if (paused) ActionUnpause else ActionPause)

    fun leave() {
        shell.act(ActionStop)
        shell.back()
    }

    /** The same film, or the same episode of the series, asked for again. */
    fun tryAgain() {
        play?.takeIf { it.hasTitle() }?.let { shell.act(ActionPlay(it.title, it.takeIf { film -> film.hasEpisode() }?.episode)) }
    }

    /** Presses add up from where the last one aimed, as the position only moves once a second. */
    fun seek(by: Long) {
        if (live) return
        val end = if (seen.lengthMs > 0) seen.lengthMs else Long.MAX_VALUE
        aim = ((aim ?: seen.positionMs) + by).coerceIn(0, end)
    }

    fun goNext() {
        val episode = next ?: return
        shell.swap(Address.WATCH + play.title.text.replace(':', '/') + "/${episode.season}/${episode.episode}")
    }

    fun chooseLine(line: Track?) {
        shell.act(ActionSelectText(track = line?.id))
    }

    fun choose(choice: Choice) {
        if (choice.speed) {
            panel.showSpeed(seen)
            return
        }
        if (choice.nextSubtitle) {
            shell.act(ActionNextSubtitleFile)
            return
        }
        if (choice.other) {
            panel.show(seen)
            return
        }
        val sound = choice.audio
        if (sound != null && !sound.playing) shell.act(ActionSelectAudio(track = sound.id))
        chooseLine(choice.text)
    }

    fun sendReport(trouble: Trouble, answered: (Boolean) -> Unit) {
        val now = play ?: return
        val body = reportBody(trouble, reportBuild(context, "android-tv"), now, seen.positionMs)
        shell.send("POST", "/v1/reports", body) { status, _ -> answered(status in 200..299) }
    }

    fun browse() {
        waited = play?.state == PlayState.PLAY_STATE_PLAYING
        if (waited) shell.act(ActionPause)
        browsing = true
    }

    /** Back to the film, playing again if it was playing when the episodes opened. */
    fun stopBrowsing() {
        browsing = false
        if (waited) shell.act(ActionUnpause)
        awake += 1
    }

    fun press(word: Word): Boolean {
        if (report.open) {
            report.press(word, ::sendReport)
            if (!report.open) awake += 1
            return true
        }
        if (panel.open) {
            panel.press(word, shell, seen, sideTracks, ::chooseLine)
            if (!panel.open) awake += 1
            return true
        }
        if (word == Word.BACK) {
            if (!failed && !asking && !paused && shown && zone != Reach.BAR) {
                shown = false
                zone = Reach.BAR
                return true
            }
            leave()
            return true
        }
        if (asking) {
            when (word) {
                Word.LEFT -> stay = 0
                Word.RIGHT -> stay = 1
                Word.OK -> if (stay == 0) {
                    goNext()
                } else {
                    leave()
                }
                else -> Unit
            }
            return true
        }
        val wasHidden = !shown
        awake += 1
        if (failed) {
            when (word) {
                Word.LEFT -> failedAt = 0
                Word.RIGHT -> failedAt = 1
                Word.OK -> if (failedAt == 0) tryAgain() else leave()
                else -> Unit
            }
            return true
        }
        if (word == Word.OK && zone == Reach.BAR && wasHidden) {
            when {
                part != null -> shell.act(ActionSeek(toMs = if (part.hasSeekToMs()) part.seekToMs else part.endMs))
                closing != null -> goNext()
                else -> toggle()
            }
            return true
        }
        when (zone) {
            Reach.BAR -> when (word) {
                Word.OK -> toggle()
                Word.LEFT -> seek(-SEEK_MS)
                Word.RIGHT -> seek(SEEK_MS)
                Word.UP -> if (!wasHidden) zone = if (paused) Reach.RATE else Reach.TOP
                Word.DOWN -> if (!wasHidden && choices.isNotEmpty()) {
                    zone = Reach.TRACKS
                    track = choices.indexOfFirst { it.ticked }.coerceAtLeast(0)
                }
                else -> Unit
            }
            Reach.TRACKS -> when (word) {
                Word.LEFT -> if (track > 0) track -= 1
                Word.RIGHT -> if (track < choices.lastIndex) track += 1
                Word.UP -> zone = Reach.BAR
                Word.OK -> choices.getOrNull(track)?.let(::choose)
                else -> Unit
            }
            Reach.RATE -> when (word) {
                Word.LEFT -> if (rate > 0) rate -= 1
                Word.RIGHT -> if (rate < Rates.lastIndex) rate += 1
                Word.UP -> zone = Reach.TOP
                Word.DOWN -> zone = Reach.BAR
                Word.OK -> title?.let {
                    val asked = Rates[rate].rating
                    rated = if (rated == asked) null else asked
                    shell.act(ActionCommand(CommandRate(rating = rated, title = it)))
                }
                else -> Unit
            }
            Reach.TOP -> when (word) {
                Word.LEFT -> if (topIndex > 0) top = topIndex - 1
                Word.RIGHT -> if (topIndex < controls.lastIndex) top = topIndex + 1
                Word.DOWN -> zone = if (paused) Reach.RATE else Reach.BAR
                Word.OK -> when (controls[topIndex]) {
                    Control.BACK -> leave()
                    Control.RESTART -> if (!live) shell.act(ActionSeek(toMs = 0))
                    Control.NEXT -> if (!live) goNext()
                    Control.EPISODES -> browse()
                    Control.REPORT -> report.show()
                }
                else -> Unit
            }
        }
        return true
    }

    fun mediaKey(key: Key): Boolean {
        if (browsing || report.open || panel.open || asking || failed) return false
        return when (key) {
            Key.MediaPlayPause -> { awake += 1; toggle(); true }
            Key.MediaPlay -> { awake += 1; shell.act(ActionUnpause); true }
            Key.MediaPause -> { awake += 1; shell.act(ActionPause); true }
            Key.MediaRewind -> { awake += 1; if (!live) seek(-SEEK_MS); true }
            Key.MediaFastForward -> { awake += 1; if (!live) seek(SEEK_MS); true }
            Key.MediaNext -> if (!live && next != null) { goNext(); true } else false
            Key.MediaStop -> { leave(); true }
            else -> false
        }
    }

    BackHandler(enabled = report.open || panel.open || (!failed && !asking && !paused && shown && zone != Reach.BAR)) {
        if (report.open) {
            report.open = false
            awake += 1
        } else if (panel.open) {
            panel.open = false
            awake += 1
        } else {
            shown = false
            zone = Reach.BAR
        }
    }

    /**
     * What the remote is on now, for a screen reader.
     *
     * This surface paints its own focus from plain state, so the one node the toolkit really
     * focuses is this screen's box (`app/Remote.kt`). Every other screen here passes it a word and
     * the player did not, which is why five moves across the player's controls on a Google TV
     * Streamer on 2026-11-13 read `content-desc=''` five times while the ring moved on screen
     * (notes/239). The word is read again each time it changes, because the box is a live region.
     *
     * With the controls down there is nothing to be on, so what is said is what is playing: a
     * reader that lands here is told the film's name rather than nothing. That name is catalogue
     * text and already in the viewer's language, so it needs no key.
     */
    val saying = when {
        report.open -> report.saying(words)
        panel.open -> panel.saying(seen, sideTracks)
        asking -> words[if (stay == 0) "player.still.yes" else "player.still.no"]
        failed -> sayBoth(seen.notice ?: words["error.no_source"], words[if (failedAt == 0) "problem.retry" else "player.back"])
        !shown -> detail?.name
        zone == Reach.TOP -> words[wordOf(controls[topIndex])]
        zone == Reach.RATE -> words[Rates[rate].word]
        zone == Reach.TRACKS -> choices.getOrNull(track)?.word
        else -> words[transportWord(!paused)]
    }

    val covered = LocalCovered.current
    // The player keeps left to right in every language: its timeline and seek keys follow the film,
    // not the reading direction.
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black)
            .onPreviewKeyEvent { event ->
                !covered && event.type == KeyEventType.KeyDown && mediaKey(event.key)
            }
            .remote(!browsing, saying.orEmpty(), @DontMemoize { press(it) }),
    ) {
        AndroidView({ shell.player.picture(it) as View }, Modifier.fillMaxSize())
        when (play?.state) {
            null, PlayState.PLAY_STATE_RESOLVING, PlayState.PLAY_STATE_STARTING, PlayState.PLAY_STATE_STALLED, PlayState.PLAY_STATE_SWITCHING ->
                CircularProgressIndicator(Modifier.align(Alignment.Center).size(96.ref), color = Color.White)
            else -> Unit
        }
        if (failed) {
            Column(
                Modifier.align(Alignment.Center).width(1100.ref),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    seen.notice ?: words["error.no_source"].orEmpty(),
                    fontSize = 40.refType,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                )
                Row(Modifier.padding(top = 40.ref), horizontalArrangement = Arrangement.spacedBy(24.ref)) {
                    Pill(words["problem.retry"].orEmpty(), failedAt == 0)
                    Pill(words["player.back"].orEmpty(), failedAt == 1)
                }
            }
        } else if (shown && !panel.open && !report.open) {
            Box(Modifier.fillMaxSize().background(Shade))
            TopIcons(controls, if (zone == Reach.TOP) topIndex else -1, words)
            Column(Modifier.align(Alignment.TopEnd).padding(top = 96.ref, end = 124.ref), horizontalAlignment = Alignment.End) {
                Text(detail?.name.orEmpty(), fontSize = 34.refType, fontWeight = FontWeight.Bold)
                episode?.let {
                    Text(
                        "S${number(it.season)}: E${number(it.episode)}",
                        fontSize = 30.refType,
                        color = Color.White.copy(alpha = 0.75f),
                    )
                }
            }
            if (paused) {
                val logo = detail?.imagesList?.firstOrNull { it.role == ImageRole.IMAGE_ROLE_LOGO }?.url
                var logoFailed by remember(logo) { mutableStateOf(false) }
                if (logo != null && !logoFailed) {
                    Box(Modifier.offset(122.ref, 446.ref).size(440.ref, 120.ref), contentAlignment = Alignment.BottomStart) {
                        AsyncImage(
                            logo,
                            null,
                            Modifier.sizeIn(maxWidth = 440.ref, maxHeight = 120.ref),
                            alignment = Alignment.BottomStart,
                            contentScale = ContentScale.Fit,
                            onError = { logoFailed = true },
                        )
                    }
                }
                RatePills(if (zone == Reach.RATE) rate else -1, rated, words)
            }
            Bar(seen, aim ?: seen.positionMs, !paused, zone == Reach.BAR, live, words)
            TrackStrip(choices, if (zone == Reach.TRACKS) track else -1)
        }
        if (!failed && !panel.open && !report.open) {
            age?.let { AgeNote(it, words) }
            val moment = when {
                part?.kind == WindowKind.WINDOW_KIND_INTRO -> words["player.skip_intro"]
                part != null -> words["player.skip_recap"]
                closing != null -> words["player.next"]
                else -> null
            }
            moment?.let { MomentPill(it, !shown, shown) }
            SideLine(side, shell, aim ?: seen.positionMs, playing, shown, sideLook(kept?.subtitleStyleMap.orEmpty()))
        }
        if (panel.open) TrackPanel(panel, seen, sideTracks)
        // The report is words to read, so it follows the language though the film's controls do not.
        if (report.open) CompositionLocalProvider(LocalLayoutDirection provides if (seen.rtl) LayoutDirection.Rtl else LayoutDirection.Ltr) { report.Panel(words) }
        if (asking) StillAsking(words, stay)
        val series = detail
        if (browsing && series != null) {
            val playingNow = play?.episode
            val here = play?.title?.text?.replace(':', '/')
            // The page over the player reads as it does on the title page; only the film's controls stay left to right.
            CompositionLocalProvider(LocalLayoutDirection provides if (seen.rtl) LayoutDirection.Rtl else LayoutDirection.Ltr) {
                Episodes(
                    shell,
                    seen,
                    series,
                    on = playingNow,
                    open = { address ->
                        // Choosing the one that is playing goes back to it rather than starting it again.
                        if (address == "${Address.WATCH}$here/${playingNow?.season}/${playingNow?.episode}") stopBrowsing() else shell.swap(address)
                    },
                    leave = ::stopBrowsing,
                )
            }
        }
    }
    }
}
