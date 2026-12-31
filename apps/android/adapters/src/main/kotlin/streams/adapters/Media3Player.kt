package streams.adapters

import android.app.Activity
import android.app.Application
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.res.Configuration
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.View
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player as Media
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.TrackSelectionParameters
import androidx.media3.common.Tracks
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.LoadControl
import androidx.media3.exoplayer.RenderersFactory
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.ui.CaptionStyleCompat
import androidx.media3.ui.PlayerView
import androidx.media3.ui.SubtitleView
import contract.v1.DriverCommand
import contract.v1.DriverEvent
import contract.v1.ErrorClass
import contract.v1.Track
import streams.ports.Player

private const val LIFT_MS = 240L

/** Buffered media before start: halves start wait on slow links without causing stalls. */
internal const val START_BUFFER_MS = 500

/** Buffered media after a stall: held higher than start so shaky links recover cleanly. */
internal const val REBUFFER_BUFFER_MS = 2_500

/** Subtitle sizes against the toolkit's own default, for size 0, 1 and 2. */
private val Sizes = listOf(0.8f, 1f, 1.3f)

private data class Look(val size: Int, val color: String, val background: String)

internal fun playerLoadControl(): LoadControl =
    DefaultLoadControl.Builder()
        .setBufferDurationsMs(
            DefaultLoadControl.DEFAULT_MIN_BUFFER_MS,
            DefaultLoadControl.DEFAULT_MAX_BUFFER_MS,
            START_BUFFER_MS,
            REBUFFER_BUFFER_MS,
        )
        .build()

/**
 * The player port, on Media3. It reports facts, and the core picks every next step.
 *
 * The underlying [ExoPlayer] is built lazily on the first [DriverCommand.OpCase.OPEN] and kept
 * between films after [DriverCommand.OpCase.CLOSE] so switching titles skips player creation.
 * Closing stops and resets the engine (clearing media, surface, tracks, speed, volume and source
 * headers) which releases hardware decoders while `foregroundMode` stays false; the idle engine is
 * released outright when the app goes to the back, memory runs short, or [release] is called.
 */
class Media3Player internal constructor(
    context: Context,
    private val renderersFactory: RenderersFactory?,
) : Player {
    constructor(context: Context) : this(context, null)

    private val app = context.applicationContext
    private val main = Handler(Looper.getMainLooper())
    private var engine: ExoPlayer? = null
    private var defaultTracks: TrackSelectionParameters? = null
    private var report: (Long, DriverEvent) -> Unit = { _, _ -> }
    private var generation = 0L
    private var firstFrame = false
    private var open = false
    private var released = false
    private var view: PlayerView? = null
    private var look = Look(1, "#ffffff", "none")
    private var speed = 1f
    private var volume = 1f
    private var startedActivities = 0

    internal val hasEngine: Boolean get() = engine != null
    internal val currentEngine: ExoPlayer? get() = engine
    internal var engineBuildCount = 0
        private set
    internal var engineReleaseCount = 0
        private set

    private val viewAttachListener = object : View.OnAttachStateChangeListener {
        override fun onViewAttachedToWindow(v: View) = Unit

        override fun onViewDetachedFromWindow(v: View) {
            val detached = v as? PlayerView ?: return
            detached.keepScreenOn = false
            detached.player = null
            if (view === detached) {
                view = null
                if (!open) engine?.clearVideoSurface()
            }
        }
    }

    private val memoryCallbacks = object : ComponentCallbacks2 {
        override fun onConfigurationChanged(newConfig: Configuration) = Unit

        override fun onTrimMemory(level: Int) {
            // Reclaim the idle engine when backgrounded (UI_HIDDEN+) or short on memory (RUNNING_LOW+).
            if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW) {
                releaseIfIdle()
            }
        }

        @Deprecated("Deprecated in Java")
        override fun onLowMemory() {
            releaseIfIdle()
        }
    }

    internal val activityCallbacks = object : Application.ActivityLifecycleCallbacks {
        override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) = Unit

        override fun onActivityStarted(activity: Activity) {
            startedActivities++
        }

        override fun onActivityResumed(activity: Activity) = Unit
        override fun onActivityPaused(activity: Activity) = Unit

        override fun onActivityStopped(activity: Activity) {
            if (startedActivities > 0) startedActivities--
            if (startedActivities == 0 && !activity.isChangingConfigurations) {
                releaseIfIdle()
            }
        }

        override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) = Unit
        override fun onActivityDestroyed(activity: Activity) = Unit
    }

    init {
        app.registerComponentCallbacks(memoryCallbacks)
        (app as? Application)?.registerActivityLifecycleCallbacks(activityCallbacks)
    }

    private val tick = object : Runnable {
        override fun run() {
            val active = engine ?: return
            if (released || !open || !active.isPlaying) return
            val length = active.duration.takeIf { it > 0 }
            report(generation, position(active.currentPosition, length))
            main.postDelayed(this, 1000)
        }
    }

    private val listener = object : Media.Listener {
        override fun onRenderedFirstFrame() {
            if (!open || firstFrame) return
            firstFrame = true
            report(generation, DriverEvent.newBuilder().setFirstFrame(DriverEvent.FirstFrame.getDefaultInstance()).build())
        }

        override fun onIsPlayingChanged(isPlaying: Boolean) {
            view?.keepScreenOn = isPlaying && open
            main.removeCallbacks(tick)
            val active = engine
            if (isPlaying && open && !released && active != null) {
                report(generation, position(active.currentPosition, active.duration.takeIf { it > 0 }))
                main.postDelayed(tick, 1000)
            }
        }

        override fun onTracksChanged(tracks: Tracks) {
            if (!open) return
            val listing = DriverEvent.Tracks.newBuilder()
                .addAllAudio(listed(tracks, C.TRACK_TYPE_AUDIO))
                .addAllText(listed(tracks, C.TRACK_TYPE_TEXT))
            report(generation, DriverEvent.newBuilder().setTracks(listing).build())
        }

        // A paused picture reports no time, so a finished seek says where it landed.
        override fun onPositionDiscontinuity(old: Media.PositionInfo, new: Media.PositionInfo, reason: Int) {
            if (!open || reason != Media.DISCONTINUITY_REASON_SEEK) return
            val active = engine ?: return
            report(generation, position(active.currentPosition, active.duration.takeIf { it > 0 }))
        }

        override fun onPlaybackStateChanged(state: Int) {
            if (!open) return
            when (state) {
                Media.STATE_READY -> {
                    val active = engine
                    if (active != null && !released) {
                        report(generation, position(active.currentPosition, active.duration.takeIf { it > 0 }))
                    }
                }
                Media.STATE_BUFFERING -> report(generation, DriverEvent.newBuilder().setStalled(DriverEvent.Stalled.getDefaultInstance()).build())
                Media.STATE_ENDED -> report(generation, DriverEvent.newBuilder().setEnded(DriverEvent.Ended.getDefaultInstance()).build())
                else -> Unit
            }
        }

        override fun onPlayerError(error: PlaybackException) {
            if (!open) return
            val kind = when (error.errorCode) {
                PlaybackException.ERROR_CODE_DECODING_FAILED -> ErrorClass.ERROR_CLASS_DECODE
                PlaybackException.ERROR_CODE_PARSING_MANIFEST_MALFORMED -> ErrorClass.ERROR_CLASS_MANIFEST
                else -> ErrorClass.ERROR_CLASS_NETWORK
            }
            report(generation, DriverEvent.newBuilder().setError(DriverEvent.ErrorEvent.newBuilder().setClass_(kind)).build())
        }
    }

    private fun onMain(action: () -> Unit) {
        if (Looper.myLooper() == Looper.getMainLooper()) action() else main.post(action)
    }

    private fun releaseIfIdle() {
        onMain {
            if (!released && !open) destroyEngine()
        }
    }

    private fun ensureEngine(): ExoPlayer {
        engine?.let { return it }
        val builder = renderersFactory?.let { ExoPlayer.Builder(app, it) } ?: ExoPlayer.Builder(app)
        val built = builder
            .setLoadControl(playerLoadControl())
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(C.USAGE_MEDIA)
                    .setContentType(C.AUDIO_CONTENT_TYPE_MOVIE)
                    .build(),
                /* handleAudioFocus = */ true,
            )
            .setHandleAudioBecomingNoisy(true)
            .build()
        defaultTracks = built.trackSelectionParameters
        engine = built
        engineBuildCount++
        return built
    }

    private fun resetEngine() {
        main.removeCallbacks(tick)
        open = false
        firstFrame = false
        speed = 1f
        volume = 1f
        view?.keepScreenOn = false
        view?.player = null
        val active = engine ?: return
        active.removeListener(listener)
        active.clearVideoSurface()
        // With foregroundMode false, stop() resets renderers and releases hardware codecs.
        active.stop()
        active.clearMediaItems()
        active.setPlaybackSpeed(1f)
        active.volume = 1f
        defaultTracks?.let { active.trackSelectionParameters = it }
    }

    private fun destroyEngine() {
        resetEngine()
        val active = engine ?: return
        engine = null
        defaultTracks = null
        engineReleaseCount++
        active.release()
    }

    override fun listen(report: (Long, DriverEvent) -> Unit) {
        this.report = report
    }

    override fun picture(context: Any): Any =
        PlayerView(context as Context).apply {
            view?.let { previous ->
                previous.removeOnAttachStateChangeListener(viewAttachListener)
                previous.keepScreenOn = false
                previous.player = null
            }
            addOnAttachStateChangeListener(viewAttachListener)
            player = if (open) engine else null
            useController = false
            keepScreenOn = open && engine?.isPlaying == true
            view = this
            dress(this)
        }

    override fun wordsLook(size: Int, color: String, background: String) {
        look = Look(size, color, background)
        view?.let(::dress)
    }

    private fun dress(view: PlayerView) {
        val words = view.subtitleView ?: return
        val paint = fun(text: String, otherwise: Int) = runCatching { Color.parseColor(text) }.getOrDefault(otherwise)
        words.setApplyEmbeddedStyles(false)
        words.setApplyEmbeddedFontSizes(false)
        words.setFractionalTextSize(SubtitleView.DEFAULT_TEXT_SIZE_FRACTION * Sizes.getOrElse(look.size) { 1f })
        words.setStyle(
            CaptionStyleCompat(
                paint(look.color, Color.WHITE),
                paint(look.background, Color.TRANSPARENT),
                Color.TRANSPARENT,
                CaptionStyleCompat.EDGE_TYPE_DROP_SHADOW,
                Color.BLACK,
                null,
            ),
        )
    }

    override fun now(): Long = if (open) engine?.currentPosition ?: 0L else 0L

    override fun lift(share: Float) {
        val words = view?.subtitleView ?: return
        words.animate().translationY(-share * words.height).setDuration(LIFT_MS).start()
    }

    override fun command(given: DriverCommand) {
        main.post {
            if (released) return@post
            when (given.opCase) {
                DriverCommand.OpCase.OPEN -> open(given.open)
                DriverCommand.OpCase.PLAY -> if (open) engine?.play()
                DriverCommand.OpCase.PAUSE -> if (open) engine?.pause()
                DriverCommand.OpCase.SEEK -> if (open) engine?.seekTo(given.seek.toMs)
                DriverCommand.OpCase.VOLUME -> {
                    volume = (given.volume.percent / 100f).coerceIn(0f, 1f)
                    if (open) engine?.volume = volume
                }
                DriverCommand.OpCase.RATE -> {
                    speed = (given.rate.percent / 100f).coerceIn(0.25f, 4f)
                    if (open) engine?.setPlaybackSpeed(speed)
                }
                DriverCommand.OpCase.SELECT_AUDIO -> if (open) choose(C.TRACK_TYPE_AUDIO, given.selectAudio.track)
                DriverCommand.OpCase.SELECT_TEXT ->
                    if (open) choose(C.TRACK_TYPE_TEXT, given.selectText.takeIf { it.hasTrack() }?.track)
                DriverCommand.OpCase.CLOSE -> resetEngine()
                else -> Unit
            }
        }
    }

    override fun release() {
        main.post {
            if (released) return@post
            released = true
            app.unregisterComponentCallbacks(memoryCallbacks)
            (app as? Application)?.unregisterActivityLifecycleCallbacks(activityCallbacks)
            destroyEngine()
            view?.removeOnAttachStateChangeListener(viewAttachListener)
            view = null
        }
    }

    /** A track's id is its place in the engine's list, so it holds only until the list changes. */
    private fun listed(tracks: Tracks, type: Int): List<Track> =
        tracks.groups.flatMapIndexed { group, found ->
            if (found.type != type) return@flatMapIndexed emptyList()
            (0 until found.length).filter(found::isTrackSupported).map { index ->
                val format = found.getTrackFormat(index)
                Track.newBuilder()
                    .setId("$group:$index")
                    .apply { format.label?.let(::setLabel) }
                    .apply { format.language?.let(::setLang) }
                    .setSelected(found.isTrackSelected(index))
                    .build()
            }
        }

    private fun choose(type: Int, id: String?) {
        val active = engine ?: return
        val change = active.trackSelectionParameters.buildUpon().clearOverridesOfType(type)
        change.setTrackTypeDisabled(type, id == null)
        if (id != null) {
            val (group, index) = id.split(':').map(String::toInt)
            val found = active.currentTracks.groups.getOrNull(group) ?: return
            change.setOverrideForType(TrackSelectionOverride(found.mediaTrackGroup, index))
        }
        active.trackSelectionParameters = change.build()
    }

    private fun position(timeMs: Long, durationMs: Long?): DriverEvent {
        val at = DriverEvent.Position.newBuilder().setTimeMs(timeMs).apply { durationMs?.let(::setDurationMs) }
        return DriverEvent.newBuilder().setPosition(at).build()
    }

    private fun open(given: DriverCommand.Open) {
        if (open) resetEngine()
        generation = given.generation.toLong()
        firstFrame = false
        val active = ensureEngine()
        open = true
        val headers = buildMap {
            for ((name, value) in given.headers.valuesMap) {
                if ('\r' in value || '\n' in value) continue
                val field = when (name.lowercase()) {
                    "referer" -> "Referer"
                    "origin" -> "Origin"
                    "user-agent" -> "User-Agent"
                    else -> continue
                }
                put(field, value)
            }
        }
        // A late request from the previous source must keep its own headers.
        val http = DefaultHttpDataSource.Factory().setDefaultRequestProperties(headers)
        val source = DefaultMediaSourceFactory(http).createMediaSource(MediaItem.fromUri(given.url))
        active.setPlaybackSpeed(speed)
        active.volume = volume
        active.addListener(listener)
        view?.let { pv ->
            pv.player = active
            dress(pv)
        }
        active.setMediaSource(source, given.startAtMs)
        active.prepare()
        active.play()
    }
}
