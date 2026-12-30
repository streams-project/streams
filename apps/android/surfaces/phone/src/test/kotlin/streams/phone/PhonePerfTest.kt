package streams.phone

import android.graphics.Bitmap
import android.graphics.Color as AndroidColor
import coil3.size.Dimension
import coil3.size.Precision
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Repeatable host-side performance measurements and falsifiable assertions for Android Phone
 * (`:surfaces:phone`).
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class PhonePerfTest {
    @Test
    fun measureBillboardRequestSizeAndOffMainHeroColor() {
        val context = RuntimeEnvironment.getApplication()
        val url = "https://img.example/billboard/hero-1.jpg"
        val req = billboardArtRequest(context, url, 380, 534)
        val resolvedSize = runBlocking { req.sizeResolver.size() }
        assertEquals(Dimension(380), resolvedSize.width)
        assertEquals(Dimension(534), resolvedSize.height)
        assertEquals(Precision.INEXACT, req.precision)

        // Representative full-resolution portrait poster (1080 x 1516 ARGB_8888 = ~6.55 MB)
        // vs box-sized decode (380 x 534 ARGB_8888 = ~0.81 MB, 8.1x smaller)
        val fullBmp = Bitmap.createBitmap(1080, 1516, Bitmap.Config.ARGB_8888)
        fullBmp.eraseColor(AndroidColor.rgb(42, 88, 164))
        val sizedBmp = Bitmap.createBitmap(380, 534, Bitmap.Config.ARGB_8888)
        sizedBmp.eraseColor(AndroidColor.rgb(42, 88, 164))

        val expectedColor = pickHeroColor(sizedBmp)
        clearHeroColorCache()
        val callerThread = Thread.currentThread().name
        var workerThread = ""
        val extracted = runBlocking {
            extractHeroColorOffMain(url, sizedBmp) { workerThread = it }
        }
        assertEquals(expectedColor, extracted)
        assertNotEquals("Billboard hero colour extraction must run off main/caller thread", callerThread, workerThread)
        assertNotNull(cachedHeroColor(url))

        // Measure cached vs uncached hero colour extraction
        val t0 = System.nanoTime()
        repeat(20) {
            clearHeroColorCache()
            runBlocking { extractHeroColorOffMain(url, sizedBmp) }
        }
        val uncachedMs = (System.nanoTime() - t0) / 1_000_000.0 / 20.0

        val t1 = System.nanoTime()
        repeat(1000) { cachedHeroColor(url) }
        val cachedUs = (System.nanoTime() - t1) / 1_000.0 / 1000.0

        fullBmp.recycle()
        sizedBmp.recycle()
        println(
            "PHONE_PERF_METRICS " +
                "billboardRequestSize=${resolvedSize.width}x${resolvedSize.height} " +
                "billboardPrecision=${req.precision} " +
                "fullResBitmapBytes=${1080 * 1516 * 4} " +
                "sizedBitmapBytes=${380 * 534 * 4} " +
                "heroExtractThread=$workerThread " +
                "uncachedExtractMs=${"%.2f".format(uncachedMs)} " +
                "cachedLookupUs=${"%.3f".format(cachedUs)}"
        )
    }
}
