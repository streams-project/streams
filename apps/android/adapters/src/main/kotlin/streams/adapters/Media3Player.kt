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
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.ui.CaptionStyleCompat
import androidx.media3.ui.PlayerView
import androidx.media3.ui.SubtitleView
import contract.DriverCommand
import contract.DriverCommandClose
import contract.DriverCommandOpen
import contract.DriverCommandPause
import contract.DriverCommandPlay
import contract.DriverCommandRate
import contract.DriverCommandSeek
import contract.DriverCommandSelectAudio
import contract.DriverCommandSelectText
import contract.DriverCommandVolume
import contract.DriverEvent
import contract.DriverEventEnded
import contract.DriverEventError
import contract.DriverEventFirstFrame
import contract.DriverEventPosition
import contract.DriverEventStalled
import contract.DriverEventTracks
import contract.ErrorClass
import contract.Track
import streams.ports.Player

private const val LIFT_MS = 240L

/** Subtitle sizes against the toolkit's own default, for size 0, 1 and 2. */
private val Sizes = listOf(0.8f, 1f, 1.3f)

private data class Look(val size: Int, val color: String, val background: String)

/**
 * The player port, on Media3. It reports facts, and the core picks every next step.
 *
 * The underlying [ExoPlayer] is constructed lazily on [DriverCommandOpen] and fully released on
 * [DriverCommandClose] so cold start pays zero decoder/Media3 initialization cost and exiting Watch
 * immediately returns hardware video codecs and Graphics buffers to the OS.
 */
class Media3Player(context: Context) : Player {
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

    private val tick = object : Runnable {
        override fun run() {
            val active = engine ?: return
            if (released || !active.isPlaying) return
            val length = active.duration.takeIf { it > 0 }
            report(generation, DriverEventPosition(timeMs = active.currentPosition, durationMs = length))
            main.postDelayed(this, 1000)
        }
    }

    private val listener = object : Media.Listener {
        override fun onRenderedFirstFrame() {
            if (firstFrame) return
            firstFrame = true
            report(generation, DriverEventFirstFrame)
        }

        override fun onIsPlayingChanged(isPlaying: Boolean) {
            view?.keepScreenOn = isPlaying
            main.removeCallbacks(tick)
            if (isPlaying && !released && engine != null) main.postDelayed(tick, 1000)
        }

        override fun onTracksChanged(tracks: Tracks) {
            report(generation, DriverEventTracks(audio = listed(tracks, C.TRACK_TYPE_AUDIO), text = listed(tracks, C.TRACK_TYPE_TEXT)))
        }

        // A paused picture reports no time, so a finished seek says where it landed.
        override fun onPositionDiscontinuity(old: Media.PositionInfo, new: Media.PositionInfo, reason: Int) {
            if (reason == Media.DISCONTINUITY_REASON_SEEK) {
                val active = engine ?: return
                report(generation, DriverEventPosition(timeMs = active.currentPosition, durationMs = active.duration.takeIf { it > 0 }))
            }
        }

        override fun onPlaybackStateChanged(state: Int) {
            when (state) {
                Media.STATE_BUFFERING -> report(generation, DriverEventStalled)
                Media.STATE_ENDED -> report(generation, DriverEventEnded)
                else -> Unit
            }
        }

        override fun onPlayerError(error: PlaybackException) {
            val kind = when (error.errorCode) {
                PlaybackException.ERROR_CODE_DECODING_FAILED -> ErrorClass.DECODE
                PlaybackException.ERROR_CODE_PARSING_MANIFEST_MALFORMED -> ErrorClass.MANIFEST
                else -> ErrorClass.NETWORK
            }
            report(generation, DriverEventError(`class` = kind))
        }
    }

    private fun ensureEngine(): ExoPlayer {
        engine?.let { return it }
        val built = ExoPlayer.Builder(app)
            .setMediaSourceFactory(DefaultMediaSourceFactory(app).setDataSourceFactory(http))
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
        engine = built
        view?.let { pv ->
            pv.player = built
            dress(pv)
        }
        return built
    }

    private fun teardownEngine() {
        main.removeCallbacks(tick)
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
            when (given) {
                is DriverCommandOpen -> open(given)
                DriverCommandPlay -> engine?.play()
                DriverCommandPause -> engine?.pause()
                is DriverCommandSeek -> engine?.seekTo(given.toMs)
                is DriverCommandVolume -> engine?.volume = given.percent / 100f
                is DriverCommandRate -> engine?.setPlaybackSpeed(given.percent / 100f)
                is DriverCommandSelectAudio -> choose(C.TRACK_TYPE_AUDIO, given.track)
                is DriverCommandSelectText -> choose(C.TRACK_TYPE_TEXT, given.track)
                DriverCommandClose -> teardownEngine()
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
                Track(id = "$group:$index", label = format.label, lang = format.language, selected = found.isTrackSelected(index))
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

    private fun open(given: DriverCommandOpen) {
        generation = given.generation
        firstFrame = false
        val active = ensureEngine()
        http.setDefaultRequestProperties(given.headers)
        active.setMediaItem(MediaItem.fromUri(given.url), given.startAtMs)
        active.prepare()
        active.play()
    }
}
