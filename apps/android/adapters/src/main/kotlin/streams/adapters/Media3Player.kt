package streams.adapters

import android.content.Context
import android.graphics.Color
import android.os.Handler
import android.os.Looper
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player as Media
import androidx.media3.common.TrackSelectionOverride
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
 * The underlying [ExoPlayer] is constructed lazily on [DriverCommand.OpCase.OPEN] and fully released on
 * [DriverCommand.OpCase.CLOSE] so cold start pays zero decoder/Media3 initialization cost and exiting Watch
 * immediately returns hardware video codecs and Graphics buffers to the OS.
 */
class Media3Player internal constructor(
    context: Context,
    private val renderersFactory: RenderersFactory?,
) : Player {
    constructor(context: Context) : this(context, null)

    private val app = context.applicationContext
    private val main = Handler(Looper.getMainLooper())
    private val http = DefaultHttpDataSource.Factory()
    private var engine: ExoPlayer? = null
    private var report: (Long, DriverEvent) -> Unit = { _, _ -> }
    private var generation = 0L
    private var firstFrame = false
    private var released = false
    private var view: PlayerView? = null
    private var look = Look(1, "#ffffff", "none")
    private var speed = 1f

    private val tick = object : Runnable {
        override fun run() {
            val active = engine ?: return
            if (released || !active.isPlaying) return
            val length = active.duration.takeIf { it > 0 }
            report(generation, position(active.currentPosition, length))
            main.postDelayed(this, 1000)
        }
    }

    private val listener = object : Media.Listener {
        override fun onRenderedFirstFrame() {
            if (firstFrame) return
            firstFrame = true
            report(generation, DriverEvent.newBuilder().setFirstFrame(DriverEvent.FirstFrame.getDefaultInstance()).build())
        }

        override fun onIsPlayingChanged(isPlaying: Boolean) {
            view?.keepScreenOn = isPlaying
            main.removeCallbacks(tick)
            val active = engine
            if (isPlaying && !released && active != null) {
                report(generation, position(active.currentPosition, active.duration.takeIf { it > 0 }))
                main.postDelayed(tick, 1000)
            }
        }

        override fun onTracksChanged(tracks: Tracks) {
            val listing = DriverEvent.Tracks.newBuilder()
                .addAllAudio(listed(tracks, C.TRACK_TYPE_AUDIO))
                .addAllText(listed(tracks, C.TRACK_TYPE_TEXT))
            report(generation, DriverEvent.newBuilder().setTracks(listing).build())
        }

        // A paused picture reports no time, so a finished seek says where it landed.
        override fun onPositionDiscontinuity(old: Media.PositionInfo, new: Media.PositionInfo, reason: Int) {
            if (reason == Media.DISCONTINUITY_REASON_SEEK) {
                val active = engine ?: return
                report(generation, position(active.currentPosition, active.duration.takeIf { it > 0 }))
            }
        }

        override fun onPlaybackStateChanged(state: Int) {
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
            val kind = when (error.errorCode) {
                PlaybackException.ERROR_CODE_DECODING_FAILED -> ErrorClass.ERROR_CLASS_DECODE
                PlaybackException.ERROR_CODE_PARSING_MANIFEST_MALFORMED -> ErrorClass.ERROR_CLASS_MANIFEST
                else -> ErrorClass.ERROR_CLASS_NETWORK
            }
            report(generation, DriverEvent.newBuilder().setError(DriverEvent.ErrorEvent.newBuilder().setClass_(kind)).build())
        }
    }

    private fun ensureEngine(): ExoPlayer {
        engine?.let { return it }
        val builder = renderersFactory?.let { ExoPlayer.Builder(app, it) } ?: ExoPlayer.Builder(app)
        val built = builder
            .setMediaSourceFactory(DefaultMediaSourceFactory(app).setDataSourceFactory(http))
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
        built.addListener(listener)
        built.setPlaybackSpeed(speed)
        engine = built
        view?.let { pv ->
            pv.player = built
            dress(pv)
        }
        return built
    }

    private fun teardownEngine() {
        main.removeCallbacks(tick)
        speed = 1f
        view?.keepScreenOn = false
        view?.player = null
        val active = engine ?: return
        engine = null
        active.removeListener(listener)
        active.stop()
        active.clearMediaItems()
        active.release()
    }

    override fun listen(report: (Long, DriverEvent) -> Unit) {
        this.report = report
    }

    override fun picture(context: Any): Any =
        PlayerView(context as Context).apply {
            player = engine
            useController = false
            keepScreenOn = engine?.isPlaying == true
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

    override fun now(): Long = engine?.currentPosition ?: 0L

    override fun lift(share: Float) {
        val words = view?.subtitleView ?: return
        words.animate().translationY(-share * words.height).setDuration(LIFT_MS).start()
    }

    override fun command(given: DriverCommand) {
        main.post {
            if (released) return@post
            when (given.opCase) {
                DriverCommand.OpCase.OPEN -> open(given.open)
                DriverCommand.OpCase.PLAY -> engine?.play()
                DriverCommand.OpCase.PAUSE -> engine?.pause()
                DriverCommand.OpCase.SEEK -> engine?.seekTo(given.seek.toMs)
                DriverCommand.OpCase.VOLUME -> engine?.volume = given.volume.percent / 100f
                DriverCommand.OpCase.RATE -> {
                    speed = (given.rate.percent / 100f).coerceIn(0.25f, 4f)
                    engine?.setPlaybackSpeed(speed)
                }
                DriverCommand.OpCase.SELECT_AUDIO -> choose(C.TRACK_TYPE_AUDIO, given.selectAudio.track)
                DriverCommand.OpCase.SELECT_TEXT ->
                    choose(C.TRACK_TYPE_TEXT, given.selectText.takeIf { it.hasTrack() }?.track)
                DriverCommand.OpCase.CLOSE -> teardownEngine()
                else -> Unit
            }
        }
    }

    override fun release() {
        main.post {
            if (released) return@post
            released = true
            teardownEngine()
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
        generation = given.generation.toLong()
        firstFrame = false
        val active = ensureEngine()
        http.setDefaultRequestProperties(given.headers.valuesMap)
        active.setMediaItem(MediaItem.fromUri(given.url), given.startAtMs)
        active.prepare()
        active.play()
    }
}
