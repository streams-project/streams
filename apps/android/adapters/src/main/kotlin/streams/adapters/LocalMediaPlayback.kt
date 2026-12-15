package streams.adapters

import android.content.Context
import android.net.Uri
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.FrameLayout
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
    val view: View,
) {
    fun release() = engine.release()

    companion object {
        fun open(context: Context, address: String, close: () -> Unit): LocalMediaPlayback? {
            val uri = Uri.parse(address)
            if (uri.scheme != "file" || !uri.authority.isNullOrEmpty()) return null
            val path = uri.path ?: return null
            val file = runCatching { File(path).canonicalFile }.getOrNull() ?: return null
            val root = runCatching { File(context.filesDir, "offline-downloads").canonicalFile }.getOrNull()
                ?: return null
            if (file.parentFile != root || !file.isFile || !file.name.matches(Regex("[0-9a-f]{64}\\.media"))) return null

            val engine = ExoPlayer.Builder(context).build()
            engine.addListener(object : Player.Listener {
                override fun onPlayerError(error: PlaybackException) = close()
            })
            val picture = PlayerView(context).apply { player = engine }
            val view = FrameLayout(context).apply {
                addView(picture, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
                val done = Button(context).apply {
                    setText(android.R.string.cancel)
                    setOnClickListener { close() }
                }
                addView(done, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.TOP or Gravity.END))
            }
            // The media source uses the file extractor and cannot resolve HTTP manifests.
            val source = ProgressiveMediaSource.Factory { FileDataSource() }
                .createMediaSource(MediaItem.fromUri(Uri.fromFile(file)))
            engine.setMediaSource(source)
            engine.prepare()
            engine.play()
            return LocalMediaPlayback(engine, view)
        }
    }
}
