// What one step of the core changes in what the screens see. Pure, so it is tested on a plain JVM:
// the host that calls it (`core/Host.kt`) runs on a device thread and has no tests of its own.
//
// Every part is read through its presence check. A protobuf message hands back a default instance
// for a part it does not carry, so a missed check does not fail: it quietly replaces the route with
// an empty one, or schedules a wake at time zero, on every step (decision 82, D2b).
package streams.ports

import contract.v1.CoreOut
import contract.v1.View

/** The screens' state after a view: a part the view carries replaces the old one, an absent part keeps it. */
fun Seen.after(view: View): Seen = copy(
    route = if (view.hasRoute()) view.route else route,
    device = if (view.hasDeviceSignIn()) view.deviceSignIn else device,
    profiles = if (view.hasProfiles()) view.profiles.profilesList else profiles,
    play = if (view.hasPlay()) view.play else play,
    brand = if (view.hasHello() && view.hello.hasBrand()) view.hello.brand.name else brand,
    accountsRequired = accountsRequiredAfter(if (view.hasHello()) view.hello else null, accountsRequired),
    active = if (view.hasSession() && view.session.hasProfile()) view.session.profile else active,
)

/** How long until the core asks to be stepped again, capped, or null when it asks for no wake. */
fun wakeAfter(out: CoreOut, nowMonoMs: Long, capMs: Long): Long? =
    if (out.hasNextWakeMs()) (out.nextWakeMs - nowMonoMs).coerceIn(0, capMs) else null
