package streams.shared

import android.app.ActivityManager
import android.app.UiModeManager
import android.content.res.Configuration
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.SingletonImageLoader
import coil3.disk.DiskCache
import coil3.memory.MemoryCache
import coil3.request.ImageRequest
import coil3.request.allowRgb565
import coil3.size.Precision
import java.util.concurrent.atomic.AtomicBoolean
import okio.Path.Companion.toOkioPath

/**
 * One loader for every picture on Android, sized by device class so low-RAM TV sticks keep bitmap
 * heap pressure low while phones retain a larger scrolling cache.
 */
data class ImageCacheBudget(
    val memoryShare: Double,
    val diskBytes: Long,
    val allowRgb565: Boolean,
)

private const val LOW_RAM_MEMORY_SHARE = 0.10
private const val LOW_RAM_DISK_BYTES = 24L * 1024 * 1024

private const val TV_MEMORY_SHARE = 0.12
private const val TV_DISK_BYTES = 36L * 1024 * 1024

private const val PHONE_MEMORY_SHARE = 0.18
private const val PHONE_DISK_BYTES = 64L * 1024 * 1024

/** Pure device-class picture cache budget, tested directly on host without an Android device. */
fun imageCacheBudget(isLowRam: Boolean, isTelevision: Boolean): ImageCacheBudget = when {
    isLowRam -> ImageCacheBudget(LOW_RAM_MEMORY_SHARE, LOW_RAM_DISK_BYTES, allowRgb565 = false)
    isTelevision -> ImageCacheBudget(TV_MEMORY_SHARE, TV_DISK_BYTES, allowRgb565 = false)
    else -> ImageCacheBudget(PHONE_MEMORY_SHARE, PHONE_DISK_BYTES, allowRgb565 = false)
}

/**
 * Points every picture in this process at one loader, once per process.
 *
 * `setSafe` is not the no-op its name suggests: it ignores a second call only while nothing has
 * asked for the singleton yet, and throws `IllegalStateException` once anything has. Moving this
 * call from the surface's composable body into a `SideEffect` was tried on 2026-11-11 and crashed
 * the app on its first frame, because side effects are dispatched after the composition they
 * belong to has composed -- by which time an `AsyncImage` has already asked Coil for the loader.
 * So it is called from the body, before any picture composes, and the flag keeps it to one call
 * whatever recomposes.
 */
fun installLoader() {
    if (installed.compareAndSet(false, true)) {
        runCatching { SingletonImageLoader.setSafe { context -> loader(context) } }
    }
}

private val installed = AtomicBoolean(false)

private fun loader(context: PlatformContext): ImageLoader {
    val activityManager = context.getSystemService(ActivityManager::class.java)
    val uiModeManager = context.getSystemService(UiModeManager::class.java)
    val budget = imageCacheBudget(
        isLowRam = activityManager?.isLowRamDevice == true,
        isTelevision = uiModeManager?.currentModeType == Configuration.UI_MODE_TYPE_TELEVISION,
    )
    return ImageLoader.Builder(context)
        .allowRgb565(budget.allowRgb565)
        .memoryCache { MemoryCache.Builder().maxSizePercent(context, budget.memoryShare).build() }
        .diskCache {
            DiskCache.Builder()
                .directory(context.cacheDir.resolve("art").toOkioPath())
                .maxSizeBytes(budget.diskBytes)
                .build()
        }
        .build()
}

/**
 * A picture asked for at the size of the box it will fill.
 *
 * The size is in the request and not left to the layout for two reasons: the request starts before
 * the first measure instead of a frame after it, and a tile read ahead of the viewer lands under the
 * same cache key as the tile that will be drawn, so reading ahead is worth something. `INEXACT` lets
 * the decoder take the nearest sample size, so a w342 poster is not re-encoded to fit exactly.
 */
fun sized(context: PlatformContext, url: String, wide: Int, high: Int): ImageRequest =
    ImageRequest.Builder(context)
        .data(url)
        .size(wide, high)
        .precision(Precision.INEXACT)
        .build()

/**
 * Reads a picture into the cache before anything draws it, at the size the tile will ask for.
 *
 * The reference's rows are sometimes already painted the instant a fling stops -- one of five
 * measured flings filled in 0.0 s -- because it fetched them before the viewer arrived.
 */
fun warm(context: PlatformContext, url: String?, wide: Int, high: Int) {
    if (url.isNullOrEmpty()) return
    SingletonImageLoader.get(context).enqueue(sized(context, url, wide, high))
}
