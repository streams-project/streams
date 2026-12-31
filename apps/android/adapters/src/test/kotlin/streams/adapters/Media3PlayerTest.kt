package streams.adapters

import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.Timeline
import androidx.media3.exoplayer.LoadControl
import androidx.media3.exoplayer.analytics.PlayerId
import androidx.media3.exoplayer.source.MediaSource
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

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
            period.set("p0", "p0", 0, 60_000_000L, 0L)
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
}
