package streams.phone

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.clickable
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import contract.ActionStop
import contract.Target
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import streams.shared.Back
import streams.shared.Brand
import streams.shared.installLoader
import streams.shared.Speaking
import streams.phone.notifications.NotificationsScreen
import streams.phone.profiles.Gate
import streams.phone.search.SearchScreen
import streams.phone.search.SearchState
import streams.phone.downloads.DownloadsScreen
import streams.ports.Shell
import streams.shared.saysItsWords

/** The one place that picks a surface. `tv` chooses the remote's layouts over the phone's. */
@Composable
fun Root(shell: Shell, tv: Boolean) {
    // One picture loader for the phone, with a memory and a disk cache. This runs here, in the
    // body, and not in a `SideEffect`: Coil refuses the install once anything has asked it for a
    // loader, and a side effect is dispatched after this composition's children -- pictures among
    // them -- have already composed and asked. `installLoader` itself holds it to one call.
    installLoader()
    val seen by shell.seen.collectAsStateWithLifecycle()
    val search = remember(seen.active) { SearchState() }
    var downloadsOpen by remember { mutableStateOf(false) }
    // The language decides direction, digits, plural forms and text size, as on the TV; the
    // system's own text size is kept and multiplied, never replaced.
    Speaking.arabicDigits = seen.words["language.digits"] == "arab"
    Speaking.code = seen.language.ifEmpty { "en" }
    val scale = seen.words["language.text_scale"]?.toFloatOrNull()?.coerceIn(0.8f, 1.4f) ?: 1f
    val density = LocalDensity.current
    Brand {
        CompositionLocalProvider(
            LocalLayoutDirection provides if (seen.rtl) LayoutDirection.Rtl else LayoutDirection.Ltr,
            LocalDensity provides Density(density.density, density.fontScale * scale),
        ) {
        Box(Modifier.fillMaxSize().background(Back)) {
            if (!tv && downloadsOpen) {
                key(seen.server, seen.active, seen.sessionScope) {
                    DownloadsScreen(shell, seen) { downloadsOpen = false }
                }
                return@Box
            }
            val target = seen.route?.target
            val run = thisRun
            // Under the opening the first screen is built and loading, and drawn under its cover once
            // the lockup rests; the cover lifts as the opening hands over.
            Box(
                Modifier.fillMaxSize().graphicsLayer { alpha = if (run.under) 1f else 0f }
                    .then(if (run.over) Modifier else Modifier.clearAndSetSemantics {}),
            ) {
            when {
                target == null || target == Target.WAIT -> if (run.over) Waiting(seen.words)
                target == Target.START -> Door(shell, seen)
                target == Target.SIGN_IN -> if (tv) Code(shell, seen) else SignIn(shell, seen)
                target == Target.PROFILES -> Gate(shell, seen)
                target == Target.TITLE -> Title(shell, seen, tv = false)
                target == Target.WATCH -> Watch(shell, seen, tv)
                target == Target.SCREEN && seen.route?.screen?.value == "notifications" ->
                    NotificationsScreen(shell, seen)
                target == Target.SCREEN && seen.route?.screen?.value == "search" ->
                    SearchScreen(shell, seen, search)
                target == Target.HOME || target == Target.KIDS_HOME || target == Target.SCREEN ->
                    Home(shell, seen)
                else -> Text(seen.words["error.not_found"].orEmpty(), Modifier.align(Alignment.Center))
            }
            if (target == Target.TITLE) BackHandler { shell.back() }
            if (target == Target.WATCH) {
                BackHandler {
                    shell.act(ActionStop)
                    shell.back()
                }
            }
            }
            if (!run.over) Opening(seen, run)
            if (!tv && !seen.active.isNullOrBlank() && !seen.sessionScope.isNullOrBlank() && shell.downloads != null) {
                Text(
                    seen.words["downloads.title"]?.takeIf { it.isNotBlank() } ?: seen.offlineWords["downloads.title"].orEmpty(),
                    Modifier.align(Alignment.BottomEnd).padding(20.dp).clickable { downloadsOpen = true }.saysItsWords().padding(12.dp),
                    color = androidx.compose.ui.graphics.Color.White,
                )
            }
        }
        }
    }
}
