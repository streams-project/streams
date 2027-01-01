// What one step of the core changes in what the screens see. Pure, so it is tested on a plain JVM:
// the host that calls it (`core/Host.kt`) runs on a device thread and has no tests of its own.
//
// Every part is read through its presence check. A protobuf message hands back a default instance
// for a part it does not carry, so a missed check does not fail: it quietly replaces the route with
// an empty one, or schedules a wake at time zero, on every step (decision 82, D2b).
package streams.ports

import contract.v1.CoreOut
import contract.v1.Effect
import contract.v1.HttpMethod
import contract.v1.Nav
import contract.v1.NotificationCount
import contract.v1.Screen
import contract.v1.SessionState
import contract.v1.TitleDetail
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
    // What the profile before was shown goes with it, and the screens wait as at a first start.
    val left = nextScope != sessionScope
    val nextAsks = when {
        signedOut -> false
        view.hasGate() -> view.gate.ask
        else -> gateAsks
    }
    // A kept film does not play on over the picker; what the core plays, the core has paused.
    val clearLocal = left || (nextAsks && !gateAsks) ||
        (view.hasRoute() && nextRoute != route) ||
        playChanged
    return copy(
        screen = if (left) null else screen,
        nav = if (left) emptyList() else nav,
        detail = if (left) null else detail,
        unreadNotifications = if (left) 0 else unreadNotifications,
        route = nextRoute,
        device = if (view.hasDeviceSignIn()) view.deviceSignIn else device,
        account = if (view.hasAccount()) view.account else account,
        limits = if (view.hasHello() && view.hello.hasLimits()) view.hello.limits else limits,
        profiles = if (view.hasProfiles()) view.profiles.profilesList else profiles,
        play = nextPlay,
        brand = if (view.hasHello() && view.hello.hasBrand()) view.hello.brand.name else brand,
        accountsRequired = accountsRequiredAfter(if (view.hasHello()) view.hello else null, accountsRequired),
        active = nextActive,
        gateAsks = nextAsks,
        sessionScope = nextScope,
        positionMs = if (playChanged) 0L else positionMs,
        lengthMs = if (playChanged) 0L else lengthMs,
        audio = if (playChanged) emptyList() else audio,
        text = if (playChanged) emptyList() else text,
        downloads = if (view.hasDownloads()) view.downloads else downloads,
        localPlayback = if (clearLocal) null else localPlayback,
    )
}

/**
 * The screens' state after a page the core asked for on their behalf while [askedIn] was in use. One
 * that comes after another profile was entered is not theirs to see.
 */
fun Seen.after(path: String, body: ByteArray, askedIn: String?): Seen = when {
    askedIn != sessionScope -> null
    path.startsWith("/v1/nav") -> readOrNull { Nav.parseFrom(body) }?.let { copy(nav = it.itemsList) }
    path.startsWith("/v1/screens/") -> readOrNull { Screen.parseFrom(body) }?.let { copy(screen = it) }
    path.startsWith("/v1/notifications/count") ->
        readOrNull { NotificationCount.parseFrom(body) }?.let { copy(unreadNotifications = it.unread) }
    path.contains("/titles/") && !path.contains("/seasons/") ->
        readOrNull { TitleDetail.parseFrom(body) }?.let { copy(detail = it) }
    else -> null
} ?: this

/** The header the core names a profile in, on the routes that act for one (`PROFILE_HEADER`). */
private const val PROFILE_HEADER = "client-profile"

/**
 * Whether the screen that asked may hear the answer. A read made for a profile is nobody's once
 * another is in use; what is about the account, and what became of a change, is still said.
 */
fun Seen.mayHear(request: Effect.Http, askedIn: String?): Boolean =
    askedIn == sessionScope || request.method != HttpMethod.HTTP_METHOD_GET ||
        request.headersMap.keys.none { it.equals(PROFILE_HEADER, ignoreCase = true) }

/** How long until the core asks to be stepped again, capped, or null when it asks for no wake. */
fun wakeAfter(out: CoreOut, nowMonoMs: Long, capMs: Long): Long? =
    if (out.hasNextWakeMs()) (out.nextWakeMs - nowMonoMs).coerceIn(0, capMs) else null
