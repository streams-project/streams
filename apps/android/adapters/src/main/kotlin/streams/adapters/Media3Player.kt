package streams.adapters

import android.content.Context
import android.graphics.Color
import android.os.Handler
import android.os.Looper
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
import contract.v1.DriverCommand
import contract.v1.DriverEvent
import contract.v1.ErrorClass
import contract.v1.Track
import streams.ports.Player

private const val LIFT_MS = 240L

/** Subtitle sizes against the toolkit's own default, for size 0, 1 and 2. */
private val Sizes = listOf(0.8f, 1f, 1.3f)

private data class Look(val size: Int, val color: String, val background: String)

/** The player port, on Media3. It reports facts, and the core picks every next step. */
class Media3Player(context: Context) : Player {
    private val main = Handler(Looper.getMainLooper())
    private val http = DefaultHttpDataSource.Factory()
    private val engine = ExoPlayer.Builder(context)
        .setMediaSourceFactory(DefaultMediaSourceFactory(context).setDataSourceFactory(http))
        .build()
    private var report: (Long, DriverEvent) -> Unit = { _, _ -> }
    private var generation = 0L
    private var firstFrame = false
    private var view: PlayerView? = null
    private var look = Look(1, "#ffffff", "none")

    private val tick = object : Runnable {
        override fun run() {
            if (engine.isPlaying) {
                val length = engine.duration.takeIf { it > 0 }
                report(generation, position(engine.currentPosition, length))
            }
            main.postDelayed(this, 1000)
        }
    }

    init {
        engine.addListener(object : Media.Listener {
            override fun onRenderedFirstFrame() {
                if (firstFrame) return
                firstFrame = true
                report(generation, DriverEvent.newBuilder().setFirstFrame(DriverEvent.FirstFrame.getDefaultInstance()).build())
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
                    report(generation, position(engine.currentPosition, engine.duration.takeIf { it > 0 }))
                }
            }

            override fun onPlaybackStateChanged(state: Int) {
                when (state) {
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
        })
        main.post(tick)
    }

    override fun listen(report: (Long, DriverEvent) -> Unit) {
        this.report = report
    }

    override fun picture(context: Any): Any =
        PlayerView(context as Context).apply {
            player = engine
            useController = false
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

    override fun now(): Long = engine.currentPosition

    override fun lift(share: Float) {
        val words = view?.subtitleView ?: return
        words.animate().translationY(-share * words.height).setDuration(LIFT_MS).start()
    }

    override fun command(given: DriverCommand) {
        main.post {
            when (given.opCase) {
                DriverCommand.OpCase.OPEN -> open(given.open)
                DriverCommand.OpCase.PLAY -> engine.play()
                DriverCommand.OpCase.PAUSE -> engine.pause()
                DriverCommand.OpCase.SEEK -> engine.seekTo(given.seek.toMs)
                DriverCommand.OpCase.VOLUME -> engine.volume = given.volume.percent / 100f
                DriverCommand.OpCase.RATE -> engine.setPlaybackSpeed(given.rate.percent / 100f)
                DriverCommand.OpCase.SELECT_AUDIO -> choose(C.TRACK_TYPE_AUDIO, given.selectAudio.track)
                DriverCommand.OpCase.SELECT_TEXT ->
                    choose(C.TRACK_TYPE_TEXT, given.selectText.takeIf { it.hasTrack() }?.track)
                DriverCommand.OpCase.CLOSE -> engine.stop()
                else -> Unit
            }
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
        val change = engine.trackSelectionParameters.buildUpon().clearOverridesOfType(type)
        change.setTrackTypeDisabled(type, id == null)
        if (id != null) {
            val (group, index) = id.split(':').map(String::toInt)
            val found = engine.currentTracks.groups.getOrNull(group) ?: return
            change.setOverrideForType(TrackSelectionOverride(found.mediaTrackGroup, index))
        }
        engine.trackSelectionParameters = change.build()
    }

    private fun position(timeMs: Long, durationMs: Long?): DriverEvent {
        val at = DriverEvent.Position.newBuilder().setTimeMs(timeMs).apply { durationMs?.let(::setDurationMs) }
        return DriverEvent.newBuilder().setPosition(at).build()
    }

    private fun open(given: DriverCommand.Open) {
        generation = given.generation.toLong()
        firstFrame = false
        http.setDefaultRequestProperties(given.headers.valuesMap)
        engine.setMediaItem(MediaItem.fromUri(given.url), given.startAtMs)
        engine.prepare()
        engine.play()
    }
}
