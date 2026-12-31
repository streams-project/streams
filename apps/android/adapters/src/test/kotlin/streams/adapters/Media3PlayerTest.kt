package streams.adapters

import android.app.Activity
import android.content.ComponentCallbacks2
import android.os.Looper
import androidx.media3.common.AdPlaybackState
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.Player as Media
import androidx.media3.common.Timeline
import androidx.media3.common.TrackGroup
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.TrackSelectionParameters
import androidx.media3.decoder.DecoderInputBuffer
import androidx.media3.exoplayer.BaseRenderer
import androidx.media3.exoplayer.LoadControl
import androidx.media3.exoplayer.Renderer
import androidx.media3.exoplayer.RendererCapabilities
import androidx.media3.exoplayer.RenderersFactory
import androidx.media3.exoplayer.analytics.PlayerId
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.ui.PlayerView
import contract.v1.DriverCommand
import contract.v1.DriverEvent
import contract.v1.Headers
import java.io.BufferedInputStream
import java.io.ByteArrayInputStream
import java.io.OutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketException
import java.nio.charset.StandardCharsets
import java.util.Base64
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.zip.GZIPInputStream
import javax.crypto.Cipher
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/**
 * Minimal [BaseRenderer] consuming samples from the real HLS extractor so ExoPlayer enables,
 * disables, resets and releases renderers cleanly under Robolectric without a hardware codec.
 */
private class CountingSampleRenderer(trackType: Int) : BaseRenderer(trackType) {
    private val buffer = DecoderInputBuffer(DecoderInputBuffer.BUFFER_REPLACEMENT_MODE_NORMAL)
    private var pendingSampleUs = C.TIME_UNSET
    private var sawEnd = false
    var resetCount = 0
        private set
    var disableCount = 0
        private set
    var releaseCount = 0
        private set
    var sampleCount = 0
        private set

    override fun getName(): String = "CountingSampleRenderer($trackType)"

    override fun supportsFormat(format: Format): Int {
        val mime = format.sampleMimeType ?: return RendererCapabilities.create(C.FORMAT_UNSUPPORTED_TYPE)
        val matches = when (trackType) {
            C.TRACK_TYPE_VIDEO -> MimeTypes.isVideo(mime)
            C.TRACK_TYPE_AUDIO -> MimeTypes.isAudio(mime)
            else -> false
        }
        return RendererCapabilities.create(if (matches) C.FORMAT_HANDLED else C.FORMAT_UNSUPPORTED_TYPE)
    }

    override fun onPositionReset(positionUs: Long, joining: Boolean, sampleStreamIsResetToKeyFrame: Boolean) {
        pendingSampleUs = C.TIME_UNSET
        sawEnd = false
    }

    override fun onDisabled() {
        disableCount++
        pendingSampleUs = C.TIME_UNSET
        sawEnd = false
    }

    override fun onReset() {
        resetCount++
        pendingSampleUs = C.TIME_UNSET
        sawEnd = false
    }

    override fun onRelease() {
        releaseCount++
    }

    override fun isEnded(): Boolean = sawEnd && pendingSampleUs == C.TIME_UNSET

    override fun isReady(): Boolean = pendingSampleUs != C.TIME_UNSET || isSourceReady

    override fun render(positionUs: Long, elapsedRealtimeUs: Long) {
        if (pendingSampleUs != C.TIME_UNSET && pendingSampleUs <= positionUs) {
            pendingSampleUs = C.TIME_UNSET
        }
        while (!sawEnd && pendingSampleUs == C.TIME_UNSET) {
            buffer.clear()
            when (readSource(formatHolder, buffer, 0)) {
                C.RESULT_FORMAT_READ -> continue
                C.RESULT_NOTHING_READ -> break
                C.RESULT_BUFFER_READ -> {
                    if (buffer.isEndOfStream) {
                        sawEnd = true
                    } else {
                        sampleCount++
                        if (buffer.timeUs > positionUs) pendingSampleUs = buffer.timeUs
                    }
                }
            }
        }
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class Media3PlayerTest {
    private fun remoteTimeline(): Timeline = object : Timeline() {
        override fun getWindowCount(): Int = 1
        override fun getPeriodCount(): Int = 1
        override fun getIndexOfPeriod(uid: Any): Int = if (uid == "p0") 0 else C.INDEX_UNSET
        override fun getUidOfPeriod(periodIndex: Int): Any = "p0"
        override fun getWindow(windowIndex: Int, window: Window, defaultPositionProjectionUs: Long): Window =
            window.set(
                "w0",
                MediaItem.fromUri("https://cdn.example/film.m3u8"),
                null,
                C.TIME_UNSET,
                C.TIME_UNSET,
                C.TIME_UNSET,
                true,
                false,
                null,
                0L,
                60_000_000L,
                0,
                0,
                0L,
            )

        override fun getPeriod(periodIndex: Int, period: Period, setIds: Boolean): Period =
            period.set("p0", "p0", 0, 60_000_000L, 0L, AdPlaybackState.NONE, false)
    }

    private fun params(bufferedMs: Long, rebuffering: Boolean): LoadControl.Parameters =
        LoadControl.Parameters(
            PlayerId.UNSET,
            remoteTimeline(),
            MediaSource.MediaPeriodId("p0"),
            0L,
            bufferedMs * 1_000L,
            1f,
            true,
            rebuffering,
            C.TIME_UNSET,
            C.TIME_UNSET,
        )

    private fun openCmd(
        url: String,
        generation: Int,
        startAtMs: Long = 0L,
        headers: Map<String, String> = emptyMap(),
    ): DriverCommand = DriverCommand.newBuilder()
        .setOpen(
            DriverCommand.Open.newBuilder()
                .setUrl(url)
                .setGeneration(generation)
                .setStartAtMs(startAtMs)
                .setHeaders(Headers.newBuilder().putAllValues(headers)),
        )
        .build()

    private fun closeCmd(): DriverCommand = DriverCommand.newBuilder()
        .setClose(DriverCommand.Close.getDefaultInstance())
        .build()

    private fun rateCmd(percent: Int): DriverCommand = DriverCommand.newBuilder()
        .setRate(DriverCommand.Rate.newBuilder().setPercent(percent))
        .build()

    private fun volumeCmd(percent: Int): DriverCommand = DriverCommand.newBuilder()
        .setVolume(DriverCommand.Volume.newBuilder().setPercent(percent))
        .build()

    private fun seekCmd(toMs: Long): DriverCommand = DriverCommand.newBuilder()
        .setSeek(DriverCommand.Seek.newBuilder().setToMs(toMs))
        .build()

    private fun selectTextOffCmd(): DriverCommand = DriverCommand.newBuilder()
        .setSelectText(DriverCommand.SelectText.getDefaultInstance())
        .build()

    private fun drainMain(player: Media3Player? = null, steps: Int = 5) {
        shadowOf(Looper.getMainLooper()).idle()
        repeat(steps) {
            player?.currentEngine?.playbackLooper?.let {
                shadowOf(it).idleFor(10, TimeUnit.MILLISECONDS)
            }
            shadowOf(Looper.getMainLooper()).idle()
        }
    }

    private fun waitFor(what: String, player: Media3Player? = null, timeoutMs: Long = 5_000L, check: () -> Boolean) {
        val end = System.nanoTime() + timeoutMs * 1_000_000L
        while (!check()) {
            assertTrue("timed out waiting for: $what", System.nanoTime() < end)
            drainMain(player, steps = 2)
            Thread.sleep(5)
        }
    }

    private class TinyHlsServer(private val cdnPort: Int? = null) : AutoCloseable {
        data class Req(val connId: Int, val path: String, val headers: Map<String, String>)

        private val server = ServerSocket(0, 16, InetAddress.getByName("127.0.0.1"))
        private val running = AtomicBoolean(true)
        private val pool = Executors.newCachedThreadPool()
        val port: Int get() = server.localPort
        val acceptedConnections = AtomicInteger(0)
        val requests = CopyOnWriteArrayList<Req>()

        private val master = """
            #EXTM3U
            #EXT-X-VERSION:3
            #EXT-X-STREAM-INF:BANDWIDTH=100000
            media.m3u8
        """.trimIndent().toByteArray(StandardCharsets.UTF_8)

        private val media = if (cdnPort == null) """
            #EXTM3U
            #EXT-X-VERSION:3
            #EXT-X-TARGETDURATION:1
            #EXT-X-MEDIA-SEQUENCE:0
            #EXTINF:1.0,
            seg0.ts
            #EXTINF:1.0,
            seg1.ts
            #EXT-X-ENDLIST
        """.trimIndent().toByteArray(StandardCharsets.UTF_8)
        else """
            #EXTM3U
            #EXT-X-VERSION:3
            #EXT-X-TARGETDURATION:1
            #EXT-X-MEDIA-SEQUENCE:0
            #EXTINF:1.0,
            http://127.0.0.1:$cdnPort/seg0.ts
            #EXT-X-KEY:METHOD=AES-128,URI="http://127.0.0.1:$cdnPort/key.bin",IV=0x00000000000000000000000000000000
            #EXTINF:1.0,
            redirect.ts
            #EXT-X-ENDLIST
        """.trimIndent().toByteArray(StandardCharsets.UTF_8)

        private val acceptThread = Thread {
            while (running.get()) {
                val socket = try {
                    server.accept()
                } catch (_: SocketException) {
                    break
                }
                val id = acceptedConnections.incrementAndGet()
                pool.execute { serve(socket, id) }
            }
        }.apply {
            isDaemon = true
            start()
        }

        fun reset() {
            acceptedConnections.set(0)
            requests.clear()
        }

        private fun serve(socket: Socket, connId: Int) {
            socket.use { sock ->
                sock.soTimeout = 10_000
                val input = BufferedInputStream(sock.getInputStream())
                val output: OutputStream = sock.getOutputStream()
                while (running.get()) {
                    val line = readLine(input) ?: break
                    if (line.isEmpty()) continue
                    val path = line.split(' ').getOrNull(1)?.substringBefore('?') ?: break
                    val headers = LinkedHashMap<String, String>()
                    while (true) {
                        val h = readLine(input) ?: return
                        if (h.isEmpty()) break
                        val colon = h.indexOf(':')
                        if (colon > 0) headers[h.substring(0, colon).trim().lowercase()] = h.substring(colon + 1).trim()
                    }
                    requests += Req(connId, path, headers)
                    val (contentType, body) = when {
                        path.endsWith("/master.m3u8") -> "application/vnd.apple.mpegurl" to master
                        path.endsWith("/media.m3u8") -> "application/vnd.apple.mpegurl" to media
                        path == "/key.bin" -> "application/octet-stream" to testKey
                        path == "/encrypted.ts" -> "video/mp2t" to encryptedTs
                        path.endsWith(".ts") -> "video/mp2t" to tinyTs
                        else -> "text/plain" to ByteArray(0)
                    }
                    val location = cdnPort?.takeIf { path.endsWith("/redirect.ts") }
                        ?.let { "http://127.0.0.1:$it/encrypted.ts" }
                    val close = headers["connection"]?.equals("close", ignoreCase = true) == true
                    val status = when {
                        location != null -> "302 Found"
                        body.isEmpty() -> "404 Not Found"
                        else -> "200 OK"
                    }
                    val payload = if (location == null) body else ByteArray(0)
                    val head = "HTTP/1.1 $status\r\n" +
                        "Content-Type: $contentType\r\n" +
                        "Content-Length: ${payload.size}\r\n" +
                        (location?.let { "Location: $it\r\n" } ?: "") +
                        "Connection: ${if (close) "close" else "keep-alive"}\r\n\r\n"
                    output.write(head.toByteArray(StandardCharsets.US_ASCII))
                    if (payload.isNotEmpty()) output.write(payload)
                    output.flush()
                    if (close) break
                }
            }
        }

        private fun readLine(input: BufferedInputStream): String? {
            val out = StringBuilder()
            while (true) {
                val b = input.read()
                if (b == -1) return if (out.isEmpty()) null else out.toString()
                if (b == '\n'.code) {
                    if (out.isNotEmpty() && out[out.length - 1] == '\r') out.setLength(out.length - 1)
                    return out.toString()
                }
                out.append(b.toChar())
            }
        }

        override fun close() {
            running.set(false)
            runCatching { server.close() }
            pool.shutdownNow()
            acceptThread.join(1000)
        }
    }

    @Test
    fun loadControlBuffers500msBeforeStartAnd2500msAfterStall() {
        val control = playerLoadControl()
        control.onPrepared(PlayerId.UNSET)

        // Start buffer is 500 ms (halved from Media3 1.11.1's 1,000 ms default).
        assertFalse("must not start before 500 ms", control.shouldStartPlayback(params(499L, rebuffering = false)))
        assertTrue("must start once 500 ms is buffered", control.shouldStartPlayback(params(500L, rebuffering = false)))

        // Rebuffer recovery is held higher at 2,500 ms (above Media3 1.11.1's 2,000 ms default).
        assertFalse("must not resume after stall before 2,500 ms", control.shouldStartPlayback(params(2_499L, rebuffering = true)))
        assertTrue("must resume after stall once 2,500 ms is buffered", control.shouldStartPlayback(params(2_500L, rebuffering = true)))

        control.onReleased(PlayerId.UNSET)
    }

    @Test
    fun engineIsBuiltLazilyReusedAcrossFilmsAndFullyResetOnClose() {
        val app = RuntimeEnvironment.getApplication()
        val videoRenderer = CountingSampleRenderer(C.TRACK_TYPE_VIDEO)
        val audioRenderer = CountingSampleRenderer(C.TRACK_TYPE_AUDIO)
        val factory = RenderersFactory { _, _, _, _, _ -> arrayOf<Renderer>(videoRenderer, audioRenderer) }

        TinyHlsServer().use { server ->
            val player = Media3Player(app, factory)
            val events = CopyOnWriteArrayList<DriverEvent>()
            player.listen { _, event -> events += event }
            try {
                // Lazy cold start: no engine built until the first OPEN.
                assertEquals(0, player.engineBuildCount)
                assertFalse(player.hasEngine)

                val view1 = player.picture(app) as PlayerView
                assertNull("idle view must not attach before OPEN", view1.player)

                // Film 1 with real H.264/AAC segments, custom speed, volume, start position, tracks, and headers.
                player.command(
                    openCmd(
                        "http://127.0.0.1:${server.port}/film1/master.m3u8",
                        generation = 1,
                        startAtMs = 500L,
                        headers = mapOf("Referer" to "https://player.example/film-one"),
                    ),
                )
                drainMain(player)
                val firstEngine = requireNotNull(player.currentEngine)
                assertEquals(1, player.engineBuildCount)
                assertEquals(0, player.engineReleaseCount)
                assertSame(firstEngine, view1.player)
                val baselineTracks = TrackSelectionParameters.DEFAULT.buildUpon().build()

                waitFor("film1 video and audio samples consumed", player) {
                    firstEngine.duration >= 2_000L && videoRenderer.sampleCount >= 1 && audioRenderer.sampleCount >= 1
                }
                assertTrue(
                    "film1 header must reach its request",
                    server.requests.any {
                        it.path == "/film1/master.m3u8" && it.headers["referer"] == "https://player.example/film-one"
                    },
                )

                player.command(rateCmd(175))
                player.command(volumeCmd(25))
                player.command(seekCmd(1_500L))
                player.command(selectTextOffCmd())
                val dummyTrackGroup = TrackGroup(
                    "override-group",
                    Format.Builder().setSampleMimeType("audio/mp4a-latm").build(),
                )
                firstEngine.trackSelectionParameters = firstEngine.trackSelectionParameters.buildUpon()
                    .setOverrideForType(TrackSelectionOverride(dummyTrackGroup, 0))
                    .build()
                drainMain(player)

                assertEquals(1.75f, firstEngine.playbackParameters.speed, 0.001f)
                assertEquals(0.25f, firstEngine.volume, 0.001f)
                assertTrue(firstEngine.trackSelectionParameters.disabledTrackTypes.contains(C.TRACK_TYPE_TEXT))
                assertFalse(firstEngine.trackSelectionParameters.overrides.isEmpty())
                assertTrue("seek moved position off zero (got ${player.now()})", player.now() >= 1_000L)

                // Close film 1: engine stays alive, renderers reset (releasing codecs), all film state gone.
                events.clear()
                player.command(closeCmd())
                drainMain(player)

                assertTrue("engine must stay alive between films", player.hasEngine)
                assertEquals(1, player.engineBuildCount)
                assertEquals(0, player.engineReleaseCount)
                assertEquals(Media.STATE_IDLE, firstEngine.playbackState)
                assertEquals(0, firstEngine.mediaItemCount)
                assertEquals(0L, player.now())
                assertEquals(0L, firstEngine.currentPosition)
                assertEquals(1f, firstEngine.playbackParameters.speed, 0.001f)
                assertEquals(1f, firstEngine.volume, 0.001f)
                assertFalse(
                    "disabled text track must be cleared",
                    firstEngine.trackSelectionParameters.disabledTrackTypes.contains(C.TRACK_TYPE_TEXT),
                )
                assertTrue(
                    "track overrides must be cleared",
                    firstEngine.trackSelectionParameters.overrides.isEmpty(),
                )
                assertNull("old PlayerView must be detached on CLOSE", view1.player)
                assertFalse(view1.keepScreenOn)
                assertTrue("video renderer must be disabled on CLOSE", videoRenderer.disableCount >= 1)
                assertTrue("video renderer must be reset on CLOSE (onReset releases codecs)", videoRenderer.resetCount >= 1)
                assertTrue("audio renderer must be disabled on CLOSE", audioRenderer.disableCount >= 1)
                assertTrue("audio renderer must be reset on CLOSE", audioRenderer.resetCount >= 1)
                assertEquals("engine itself must not be released on CLOSE", 0, videoRenderer.releaseCount)
                assertTrue("closing must not emit spurious events for old film: $events", events.isEmpty())

                // A new PlayerView created while closed stays detached until OPEN.
                val view2 = player.picture(app) as PlayerView
                assertNull(view2.player)

                // Open film 2: reuses the exact same ExoPlayer instance with zero carry-over from film 1.
                server.reset()
                player.command(openCmd("http://127.0.0.1:${server.port}/film2/master.m3u8", generation = 2, startAtMs = 0L))
                drainMain(player)
                val secondEngine = requireNotNull(player.currentEngine)
                assertSame("second film must reuse the kept engine", firstEngine, secondEngine)
                assertEquals(1, player.engineBuildCount)
                assertSame(secondEngine, view2.player)
                assertEquals(1f, secondEngine.playbackParameters.speed, 0.001f)
                assertEquals(1f, secondEngine.volume, 0.001f)
                assertFalse(secondEngine.trackSelectionParameters.disabledTrackTypes.contains(C.TRACK_TYPE_TEXT))
                assertEquals(baselineTracks.disabledTrackTypes, secondEngine.trackSelectionParameters.disabledTrackTypes)

                waitFor("film2 requests", player) {
                    server.requests.any { it.path == "/film2/master.m3u8" }
                }
                assertTrue(
                    "film1 headers must never leak into film2",
                    server.requests.none { it.path.startsWith("/film2/") && it.headers.containsKey("referer") },
                )

                // Film 2 accepts its own rate and volume as requested by the core.
                player.command(rateCmd(125))
                player.command(volumeCmd(60))
                drainMain(player)
                assertEquals(1.25f, secondEngine.playbackParameters.speed, 0.001f)
                assertEquals(0.60f, secondEngine.volume, 0.001f)
            } finally {
                player.release()
                drainMain()
            }
        }
    }

    @Test
    fun idleEngineIsReleasedWhenAppGoesToBackgroundOrMemoryIsShort() {
        val app = RuntimeEnvironment.getApplication()
        val videoRenderer = CountingSampleRenderer(C.TRACK_TYPE_VIDEO)
        val audioRenderer = CountingSampleRenderer(C.TRACK_TYPE_AUDIO)
        val factory = RenderersFactory { _, _, _, _, _ -> arrayOf<Renderer>(videoRenderer, audioRenderer) }

        TinyHlsServer().use { server ->
            val player = Media3Player(app, factory)
            try {
                // 1. TRIM_MEMORY_UI_HIDDEN while a film IS open keeps it alive.
                player.command(openCmd("http://127.0.0.1:${server.port}/open/master.m3u8", generation = 1))
                drainMain(player)
                assertTrue(player.hasEngine)
                app.onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN)
                drainMain(player)
                assertTrue("open film must not be torn down on UI_HIDDEN", player.hasEngine)

                // 2. TRIM_MEMORY_UI_HIDDEN while idle releases the kept engine.
                player.command(closeCmd())
                drainMain(player)
                assertTrue(player.hasEngine)
                app.onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN)
                drainMain()
                assertFalse("idle engine must be released on UI_HIDDEN", player.hasEngine)
                assertEquals(1, player.engineReleaseCount)
                assertTrue("renderers must be released with engine", videoRenderer.releaseCount >= 1)

                // 3. Re-opening builds a fresh engine; short memory (RUNNING_LOW) releases it when idle.
                player.command(openCmd("http://127.0.0.1:${server.port}/mem/master.m3u8", generation = 2))
                drainMain(player)
                player.command(closeCmd())
                drainMain(player)
                assertEquals(2, player.engineBuildCount)
                app.onTrimMemory(ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW)
                drainMain()
                assertFalse("idle engine must be released on TRIM_MEMORY_RUNNING_LOW", player.hasEngine)
                assertEquals(2, player.engineReleaseCount)

                // 4. onLowMemory() releases an idle engine.
                player.command(openCmd("http://127.0.0.1:${server.port}/low/master.m3u8", generation = 3))
                drainMain(player)
                player.command(closeCmd())
                drainMain(player)
                app.onLowMemory()
                drainMain()
                assertFalse("idle engine must be released on onLowMemory()", player.hasEngine)
                assertEquals(3, player.engineReleaseCount)

                // 5. Activity stopping due to configuration change keeps the idle engine; real stop releases it.
                player.command(openCmd("http://127.0.0.1:${server.port}/stop/master.m3u8", generation = 4))
                drainMain(player)
                player.command(closeCmd())
                drainMain(player)
                val changingActivity = object : Activity() {
                    override fun isChangingConfigurations(): Boolean = true
                }
                player.activityCallbacks.onActivityStarted(changingActivity)
                player.activityCallbacks.onActivityStopped(changingActivity)
                drainMain()
                assertTrue("config-change stop must keep the idle engine", player.hasEngine)
                assertEquals(3, player.engineReleaseCount)

                val controller = Robolectric.buildActivity(Activity::class.java).create().start()
                controller.stop()
                drainMain()
                assertFalse("idle engine must be released when last activity stops", player.hasEngine)
                assertEquals(4, player.engineReleaseCount)

                // 6. Severe memory trim levels release the idle engine.
                for ((idx, level) in listOf(
                    ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL,
                    ComponentCallbacks2.TRIM_MEMORY_BACKGROUND,
                    ComponentCallbacks2.TRIM_MEMORY_MODERATE,
                    ComponentCallbacks2.TRIM_MEMORY_COMPLETE,
                ).withIndex()) {
                    player.command(openCmd("http://127.0.0.1:${server.port}/trim$idx/master.m3u8", generation = 10 + idx))
                    drainMain(player)
                    player.command(closeCmd())
                    drainMain(player)
                    app.onTrimMemory(level)
                    drainMain()
                    assertFalse("idle engine must be released on trim level $level", player.hasEngine)
                }
                assertEquals(8, player.engineReleaseCount)
            } finally {
                player.release()
                drainMain()
            }
        }
    }

    @Test
    fun releaseStopsEngineAndIgnoresSubsequentCommands() {
        val app = RuntimeEnvironment.getApplication()
        TinyHlsServer().use { server ->
            val player = Media3Player(app)
            val view = player.picture(app) as PlayerView
            player.command(openCmd("http://127.0.0.1:${server.port}/rel/master.m3u8", generation = 1))
            drainMain(player)
            assertEquals(1, player.engineBuildCount)

            player.release()
            drainMain()
            assertFalse(player.hasEngine)
            assertEquals(1, player.engineReleaseCount)
            assertNull(view.player)

            // Subsequent commands after release must do nothing.
            player.command(openCmd("http://127.0.0.1:${server.port}/after/master.m3u8", generation = 2))
            drainMain()
            assertFalse(player.hasEngine)
            assertEquals(1, player.engineBuildCount)
        }
    }

    @Test
    fun defaultHttpDataSourceReusesTcpConnectionAcrossRequestsOfOneFilm() {
        val app = RuntimeEnvironment.getApplication()
        TinyHlsServer().use { server ->
            val player = Media3Player(app)
            try {
                player.command(openCmd("http://127.0.0.1:${server.port}/reuse/master.m3u8", generation = 1))
                waitFor("master, media playlist, and first segment fetched", player) {
                    server.requests.any { it.path == "/reuse/seg0.ts" }
                }
                val connIds = server.requests.map { it.connId }.distinct()
                assertTrue("expected at least 3 requests for one film, got ${server.requests}", server.requests.size >= 3)
                assertEquals(
                    "expected all requests of one film to reuse 1 TCP connection, got conns=$connIds reqs=${server.requests}",
                    1,
                    connIds.size,
                )
            } finally {
                player.release()
                drainMain()
            }
        }
    }

    @Test
    fun sourceHeadersFollowTheFilmAcrossOriginsAndRedirects() {
        val factory = RenderersFactory { _, _, _, _, _ ->
            arrayOf(CountingSampleRenderer(C.TRACK_TYPE_VIDEO), CountingSampleRenderer(C.TRACK_TYPE_AUDIO))
        }
        TinyHlsServer().use { cdn ->
            TinyHlsServer(cdn.port).use { playlist ->
                val player = Media3Player(RuntimeEnvironment.getApplication(), factory)
                val referer = "https://player.example/film"
                val userAgent = "Playback test"
                val playlistPaths = listOf("/master.m3u8", "/media.m3u8", "/redirect.ts")
                val cdnPaths = listOf("/seg0.ts", "/key.bin", "/encrypted.ts")
                try {
                    player.command(
                        openCmd(
                            "http://127.0.0.1:${playlist.port}/master.m3u8",
                            generation = 1,
                            headers = mapOf("rEfErEr" to referer, "User-Agent" to userAgent, "X-Source-Token" to "test"),
                        ),
                    )
                    waitFor("playlists, segments, key and redirected segment", player) {
                        playlistPaths.all { path -> playlist.requests.any { it.path == path } } &&
                            cdnPaths.all { path -> cdn.requests.any { it.path == path } }
                    }
                    for (req in playlist.requests + cdn.requests) {
                        assertEquals(req.path, referer, req.headers["referer"])
                        assertEquals(req.path, userAgent, req.headers["user-agent"])
                        assertFalse(req.path, req.headers.containsKey("x-source-token"))
                    }
                } finally {
                    player.release()
                    drainMain()
                }
            }
        }
    }

    companion object {
        private val testKey = ByteArray(16) { it.toByte() }
        private val encryptedTs: ByteArray by lazy {
            Cipher.getInstance("AES/CBC/PKCS5Padding").run {
                init(Cipher.ENCRYPT_MODE, SecretKeySpec(testKey, "AES"), IvParameterSpec(ByteArray(16)))
                doFinal(tinyTs)
            }
        }

        // 1 s 64x64 black H.264 + silent 48 kHz mono AAC MPEG-TS segment, gzipped and base64-encoded.
        private const val TINY_TS_GZIP_B64 =
            "H4sIAAAAAAAC/9WX32scRRzAZxPbEEtN7po2CSqMiiLS7O3u/TA9Xbhr2lweqkQKvslmbnfubs3+yuwmlysl3oMPfVDQBwXNSyv+" +
                "Aak+iIIQEcGI+GChTaUPyYs/XjQBXwqB63duK1nQUnzb2TtmvzPznZ3vzvfz/d73apXMKDq79yySvkGoJ/WQdNAdm8tKR2dn3YA2" +
                "hy9StmKbVFHbl2d+6KXrqlXQKEIbx/u2I2kPvXD9kc96Yly1ebB9YGO8b/su2kOP82ZkF94id+7L9XTbXkXK0DxCaz+u8XPfQajb" +
                "PfIUGvqN8O7wHm+bZzcf/WV0XQIHDXIvDUpz+0+/yWdaP418D7ejR3q9V++c/+PrX2/PffHh6W18+5k//1rVSgU8hU2fUayWipjl" +
                "NU3D9XyxpBQJTMzJoJB7Zf58baqAq6/PgKZFTZiY8YOOQxsR1hQlP6UpWhEGW1EUlHO5drstr9gW9R3iyTUJZXzWzPGd5FbkOqDn" +
                "B5Hte2EZm6ROTF3BjDZ0FVu07vjmoq6U4YOJR5xOSHkPu1S3bILD5TpICg7CDqhDazBLV2UFVKDBrr1KLYM/i68wGPGaVFdL2Gwx" +
                "3yUGLFVxxKjj2CFoTK9OW2YEgrnkQmtRYl3yPapr6mlVxQ0SRgbYng3CRTuAhfcfshQYfqMRUr4wajFYFMKk4/uLpAUd43AsdCCM" +
                "DwcU7LH+NqbtkoibYnsRZQ4BJRivO8uMdAzTdwPSNwrOJ2LE9uARoMgI12kw4lL+qDa1m60oAGmRdmBaV/+RDNf2+OYm2J7Po//P" +
                "GvWoucwt6O/KT5PRsMV9ZOoma2C3DkfInQAdXcvLCl7iRuuKXAIx4Nv372RVL50BIYxooBewHYA/wOvgrgL4dklXUBegpFfeLj/3" +
                "PBoe2NrauvXGcvzdgTyTETjPZATOM4WPIHe8t7CG0mddIvMNT10/zHzVj3Hm6jvATFZgZrICM1PkzFz7O+3MRFKSmUq2z8wJgZk5" +
                "ITAzJc7M51fSzsxXryWZWeDMVCVFqkB3E/0cV2HbpLd/oTJoHNxBF8iKWcrLqqwqGhpQKo/xGemtA2kCD6VArEmS+gFKIxEPfwuI" +
                "1TGBY3VM4Fh9kcfqd0+kPFaPoWvJWO3283smI/B/7ZMC835SYN6nOe83N9LO++x+kvercT1zSmBmTgnMzBnOzO/n0s7Mu9UkM5sx" +
                "M+MCMzMuMDNlzszd7bQzc+P9JDM7cQ2s3a+Bv43r5FskXZXug0WogfOfIgHg/u8aeELgWJ0QOFZfgliVjjkpj9Xjk7uJWF1HcX6f" +
                "FJiZSYGZeZkz8yRKOzMLapIZHOf3wkjlXys20SfxL8LNFGf7e3sMYvFgHQAA"

        private val tinyTs: ByteArray by lazy {
            GZIPInputStream(ByteArrayInputStream(Base64.getDecoder().decode(TINY_TS_GZIP_B64))).use { it.readBytes() }
        }
    }
}
