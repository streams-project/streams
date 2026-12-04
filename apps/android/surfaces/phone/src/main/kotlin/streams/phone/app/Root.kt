package streams.phone

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import streams.ports.ActionStop
import contract.v1.ScreenName
import contract.v1.Target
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
import streams.ports.Shell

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
            val target = seen.route?.target
            val run = thisRun
            // Under the opening the first screen is built and loading, and drawn under its cover once
            // the lockup rests; the cover lifts as the opening hands over.
            Box(
                Modifier.fillMaxSize().graphicsLayer { alpha = if (run.under) 1f else 0f }
                    .then(if (run.over) Modifier else Modifier.clearAndSetSemantics {}),
            ) {
            when {
                target == null || target == Target.TARGET_WAIT -> if (run.over) Waiting(seen.words)
                target == Target.TARGET_START -> Door(shell, seen)
                target == Target.TARGET_SIGN_IN -> if (tv) Code(shell, seen) else SignIn(shell, seen)
                target == Target.TARGET_PROFILES -> Gate(shell, seen)
                target == Target.TARGET_TITLE -> Title(shell, seen, tv = false)
                target == Target.TARGET_WATCH -> Watch(shell, seen, tv)
                target == Target.TARGET_SCREEN && seen.route?.screen == ScreenName.SCREEN_NAME_NOTIFICATIONS ->
                    NotificationsScreen(shell, seen)
                target == Target.TARGET_SCREEN && seen.route?.screen == ScreenName.SCREEN_NAME_SEARCH ->
                    SearchScreen(shell, seen, search)
                target == Target.TARGET_HOME || target == Target.TARGET_KIDS_HOME || target == Target.TARGET_SCREEN ->
                    Home(shell, seen)
                else -> Text(seen.words["error.not_found"].orEmpty(), Modifier.align(Alignment.Center))
            }
            if (target == Target.TARGET_TITLE) BackHandler { shell.back() }
            if (target == Target.TARGET_WATCH) {
                BackHandler {
                    shell.act(ActionStop)
                    shell.back()
                }
            }
            }
            if (!run.over) Opening(seen, run)
        }
        }
    }
}
