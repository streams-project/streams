package streams.adapters

import android.content.Context
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import android.widget.Button
import android.widget.FrameLayout
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.datasource.FileDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.ProgressiveMediaSource
import androidx.media3.ui.PlayerView
import java.io.File

/** A separate local player with no network data source or online playback events. */
class LocalMediaPlayback private constructor(
    private val engine: ExoPlayer,
    private val picture: PlayerView,
    val view: View,
) {
    fun release() {
        picture.keepScreenOn = false
        picture.player = null
        engine.release()
    }

    companion object {
        fun open(
            context: Context,
            address: String,
            close: () -> Unit,
            closeLabel: String? = null,
            onError: () -> Unit = close,
        ): LocalMediaPlayback? {
            val uri = Uri.parse(address)
            if (uri.scheme != "file" || !uri.authority.isNullOrEmpty()) return null
            val path = uri.path ?: return null
            val file = runCatching { File(path).canonicalFile }.getOrNull() ?: return null
            val root = runCatching { File(context.filesDir, "offline-downloads").canonicalFile }.getOrNull()
                ?: return null
            if (file.parentFile != root || !file.isFile || !file.name.matches(Regex("[0-9a-f]{64}\\.media"))) return null

            val engine = ExoPlayer.Builder(context)
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(C.USAGE_MEDIA)
                        .setContentType(C.AUDIO_CONTENT_TYPE_MOVIE)
                        .build(),
                    /* handleAudioFocus = */ true,
                )
                .setHandleAudioBecomingNoisy(true)
                .build()
            val density = context.resources.displayMetrics.density
            fun dp(value: Int) = (value * density).toInt()
            val picture = PlayerView(context).apply {
                player = engine
                keepScreenOn = false
                setBackgroundColor(Color.BLACK)
            }
            engine.addListener(object : Player.Listener {
                override fun onIsPlayingChanged(isPlaying: Boolean) {
                    picture.keepScreenOn = isPlaying
                }

                override fun onPlayerError(error: PlaybackException) = onError()
            })
            val view = FrameLayout(context).apply {
                setBackgroundColor(Color.BLACK)
                addView(picture, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
                val done = Button(context).apply {
                    text = closeLabel?.takeIf { it.isNotBlank() } ?: context.getString(android.R.string.cancel)
                    isAllCaps = false
                    setTextColor(Color.WHITE)
                    minHeight = dp(48)
                    minWidth = dp(48)
                    setPadding(dp(18), dp(10), dp(18), dp(10))
                    background = GradientDrawable().apply {
                        setColor(Color.argb(204, 20, 20, 24))
                        cornerRadius = dp(24).toFloat()
                        setStroke(dp(1), Color.argb(140, 255, 255, 255))
                    }
                    setOnClickListener { close() }
                }
                val baseMargin = dp(16)
                val params = FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.TOP or Gravity.END).apply {
                    topMargin = baseMargin
                    marginEnd = baseMargin
                }
                addView(done, params)
                setOnApplyWindowInsetsListener { _, insets ->
                    val topInset = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                        insets.getInsetsIgnoringVisibility(WindowInsets.Type.statusBars() or WindowInsets.Type.displayCutout()).top
                    } else {
                        @Suppress("DEPRECATION")
                        insets.systemWindowInsetTop
                    }
                    val rightInset = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                        insets.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout()).right
                    } else {
                        @Suppress("DEPRECATION")
                        insets.systemWindowInsetRight
                    }
                    params.topMargin = baseMargin + topInset
                    params.marginEnd = baseMargin + rightInset
                    done.layoutParams = params
                    insets
                }
            }
            // The media source uses the file extractor and cannot resolve HTTP manifests.
            val source = ProgressiveMediaSource.Factory { FileDataSource() }
                .createMediaSource(MediaItem.fromUri(Uri.fromFile(file)))
            engine.setMediaSource(source)
            engine.prepare()
            engine.play()
            return LocalMediaPlayback(engine, picture, view)
        }
    }
}
