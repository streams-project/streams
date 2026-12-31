package streams.shared

import android.content.Context
import contract.v1.PlayView
import contract.v1.Report
import java.util.Locale
import streams.ports.text

/**
 * What a viewer says went wrong with what is playing: the website's four kinds, its words for them,
 * the codes the server keeps and its line of detail (`apps/web/src/surfaces/report.rs`).
 */
enum class Trouble(val code: String, val word: String) {
    PLAYBACK("viewer_playback", "settings.playback"),
    SOUND("viewer_audio", "player.audio"),
    SUBTITLES("viewer_subtitles", "player.subtitles"),
    OTHER("viewer_other", "player.other"),
}

const val REPORT_HEADING = "report.problem"
const val REPORT_SENT = "report.sent"

/** The server keeps reports from members only, and the flag waits for its own words. */
fun reportOffered(profiles: Int, words: Map<String, String>): Boolean =
    profiles > 0 && !words[REPORT_HEADING].isNullOrEmpty() && !words[REPORT_SENT].isNullOrEmpty()

/** This build as a report names it: the app's [kind] and its version. */
fun reportBuild(context: Context, kind: String): String {
    val version = context.packageManager.getPackageInfo(context.packageName, 0).versionName
    return "$kind ${version ?: "0"}"
}

/** What the player knows at that moment. It names no profile and no account. */
fun reportBody(trouble: Trouble, build: String, play: PlayView, atMs: Long): ByteArray {
    val episode = if (play.hasEpisode()) " episode=${play.episode.season}x${play.episode.episode}" else ""
    val state = play.state.name.removePrefix("PLAY_STATE_").lowercase(Locale.ROOT)
    return Report.newBuilder()
        .setCode(trouble.code)
        .setBuild(build)
        .setDetail("title=${play.title.text}$episode at_ms=${atMs.coerceAtLeast(0)} state=$state")
        .build()
        .toByteArray()
}
