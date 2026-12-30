// What one step of the core changes in what the screens see. Pure, so it is tested on a plain JVM:
// the host that calls it (`core/Host.kt`) runs on a device thread and has no tests of its own.
//
// Every part is read through its presence check. A protobuf message hands back a default instance
// for a part it does not carry, so a missed check does not fail: it quietly replaces the route with
// an empty one, or schedules a wake at time zero, on every step (decision 82, D2b).
package streams.ports

import contract.v1.CoreOut
import contract.v1.SessionState
import contract.v1.View

/** The screens' state after a view: a part the view carries replaces the old one, an absent part keeps it. */
fun Seen.after(view: View): Seen {
    val nextRoute = if (view.hasRoute()) view.route else route
    val nextPlay = if (view.hasPlay()) view.play else play
    val signedOut = view.hasSession() && view.session.state == SessionState.SESSION_STATE_SIGNED_OUT
    val nextActive = when {
        signedOut -> null
        view.hasSession() && view.session.hasProfile() -> view.session.profile
        else -> active
    }
    val nextScope = when {
        signedOut -> null
        view.hasSession() && view.session.hasScope() -> view.session.scope
        else -> sessionScope
    }
    val nextEp = nextPlay?.takeIf { it.hasEpisode() }?.episode
    val prevEp = play?.takeIf { it.hasEpisode() }?.episode
    val playChanged = view.hasPlay() && (nextPlay?.title != play?.title || nextEp != prevEp)
    val clearLocal = (view.hasSession() && nextScope != sessionScope) ||
        (view.hasRoute() && nextRoute != route) ||
        playChanged
    return copy(
        route = nextRoute,
        device = if (view.hasDeviceSignIn()) view.deviceSignIn else device,
        account = if (view.hasAccount()) view.account else account,
        limits = if (view.hasHello() && view.hello.hasLimits()) view.hello.limits else limits,
        profiles = if (view.hasProfiles()) view.profiles.profilesList else profiles,
        play = nextPlay,
        brand = if (view.hasHello() && view.hello.hasBrand()) view.hello.brand.name else brand,
        accountsRequired = accountsRequiredAfter(if (view.hasHello()) view.hello else null, accountsRequired),
        active = nextActive,
        sessionScope = nextScope,
        positionMs = if (playChanged) 0L else positionMs,
        lengthMs = if (playChanged) 0L else lengthMs,
        audio = if (playChanged) emptyList() else audio,
        text = if (playChanged) emptyList() else text,
        downloads = if (view.hasDownloads()) view.downloads else downloads,
        localPlayback = if (clearLocal) null else localPlayback,
    )
}

/** How long until the core asks to be stepped again, capped, or null when it asks for no wake. */
fun wakeAfter(out: CoreOut, nowMonoMs: Long, capMs: Long): Long? =
    if (out.hasNextWakeMs()) (out.nextWakeMs - nowMonoMs).coerceIn(0, capMs) else null
