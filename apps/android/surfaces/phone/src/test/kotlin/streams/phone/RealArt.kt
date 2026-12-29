package streams.phone

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Rect
import java.io.File
import java.io.FileOutputStream
import org.json.JSONObject

/**
 * Pictures a poster and a billboard can be judged by: the painted scenes this repository already
 * carries for its own game, cropped to a poster's shape.
 *
 * A gradient with a disc on it cannot show whether a name reads over a face, whether a crop keeps
 * its subject, or whether the page's tint is too bright, and one of the drawn placeholders had a
 * dark band painted into it that was read as a box the billboard draws behind its name
 * (2026-12-27). These have faces, bright skies and dark caves, which is what the scrim is for.
 */
internal object RealArt {
    private const val ASSETS = "platform/games/breakwater-hd/assets"

    /** What to cut: the picture, and where across it the poster's middle falls (0 to 1). */
    private val CUTS = mapOf(
        "tower" to ("scenes/bg_signal_tower.webp" to 0.66f),
        "ferry" to ("photos/photo_02.webp" to 0.52f),
        "rift" to ("photos/photo_03.webp" to 0.48f),
        "bridge" to ("photos/photo_04.webp" to 0.56f),
        "harbour" to ("photos/photo_06.webp" to 0.45f),
        "crossing" to ("photos/photo_07.webp" to 0.48f),
        "fire" to ("photos/photo_01.webp" to 0.30f),
        "vault" to ("scenes/bg_keepers_vault.webp" to 0.61f),
        "pines" to ("scenes/bg_pine_ridge.webp" to 0.20f),
        "viaduct" to ("scenes/bg_relay_viaduct.webp" to 0.80f),
    )

    /** Every cut written into [folder] at a poster's 0.712 to 1, as the address a picture is asked by. */
    fun posters(folder: File): Map<String, String> = CUTS.mapValues { (name, cut) ->
        val (path, middle) = cut
        val whole = requireNotNull(BitmapFactory.decodeFile(File(repoRoot(), "$ASSETS/$path").path)) { "$path does not decode" }
        val wide = minOf(whole.width, (whole.height * 0.712f).toInt())
        val left = (whole.width * middle - wide / 2f).toInt().coerceIn(0, whole.width - wide)
        val cropped = Bitmap.createBitmap(whole, left, 0, wide, whole.height)
        val file = File(folder, "real-$name.png")
        FileOutputStream(file).use { cropped.compress(Bitmap.CompressFormat.PNG, 100, it) }
        cropped.recycle()
        whole.recycle()
        file.toURI().toString()
    }

    /** Every scene written into [folder] at a 16:9 widescreen shape for backdrops, stills, and cards. */
    fun backdrops(folder: File): Map<String, String> = CUTS.mapValues { (name, cut) ->
        val (path, _) = cut
        val whole = requireNotNull(BitmapFactory.decodeFile(File(repoRoot(), "$ASSETS/$path").path)) { "$path does not decode" }
        val targetHigh = minOf(whole.height, (whole.width * 9f / 16f).toInt())
        val top = ((whole.height - targetHigh) / 2).coerceAtLeast(0)
        val cropped = Bitmap.createBitmap(whole, 0, top, whole.width, targetHigh)
        val file = File(folder, "real-wide-$name.png")
        FileOutputStream(file).use { cropped.compress(Bitmap.CompressFormat.PNG, 100, it) }
        cropped.recycle()
        whole.recycle()
        file.toURI().toString()
    }
}

private val brandFile by lazy { JSONObject(File(repoRoot(), "brand.json").readText()) }

/**
 * The name a viewer sees, for a picture a person judges. Read, never written: every other test
 * keeps [BRAND]'s made-up word, so a hardcoded name still fails them.
 */
internal val shownBrand: String get() = brandFile.getString("name")

/** The brand's own folder when its avatars are on this disk, in this checkout or the one it is a worktree of. */
internal fun brandAssets(): File? {
    val path = brandFile.getString("assets")
    return listOfNotNull(repoRoot(), primaryCheckout()).map { File(it, path) }.firstOrNull { File(it, "avatars/orange.webp").isFile }
}

/** The checkout this one is a worktree of: the avatars are not tracked, so only that one holds them. */
private fun primaryCheckout(): File? {
    val marker = File(repoRoot(), ".git").takeIf { it.isFile } ?: return null
    val line = marker.readLines().firstOrNull { it.startsWith("gitdir:") } ?: return null
    val own = repoRoot().resolve(line.removePrefix("gitdir:").trim()).canonicalFile
    val common = File(own, "commondir").takeIf { it.isFile } ?: return null
    return own.resolve(common.readText().trim()).canonicalFile.parentFile
}
