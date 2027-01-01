package streams.phone

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import contract.Address
import contract.v1.ScreenName
import contract.v1.Target
import streams.ports.ActionStop
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import streams.shared.PhoneBack as Back
import streams.shared.Brand
import streams.shared.BrandType
import streams.shared.PlainType
import streams.shared.Corner
import streams.shared.Plate
import streams.shared.R
import streams.shared.installLoader
import streams.shared.Speaking
import streams.phone.help.HelpScreen
import streams.phone.help.ProblemScreen
import streams.phone.mine.MineScreen
import streams.phone.notifications.NotificationsScreen
import streams.phone.profiles.Gate
import streams.phone.search.SearchScreen
import streams.phone.search.SearchState
import streams.phone.settings.SettingsScreen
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
    // Whether the way in chosen at the door was to join. Any other way there starts at signing in.
    var joining by remember { mutableStateOf(false) }
    // The language decides direction, digits, plural forms and text size, as on the TV; the
    // system's own text size is kept and multiplied, never replaced.
    Speaking.arabicDigits = seen.words["language.digits"] == "arab"
    Speaking.code = seen.language.ifEmpty { "en" }
    val scale = seen.words["language.text_scale"]?.toFloatOrNull()?.coerceIn(0.8f, 1.4f) ?: 1f
    val density = LocalDensity.current
    // The brand's file holds the Western European letters. A language that needs more is drawn whole
    // in the system's face: half a word in each, or an Arabic heading that lost its weight, is worse.
    val held = remember(seen.words) { seen.words.values.all { word -> word.none { it.isLetter() && it.code > 0xFF } } }
    Brand(if (held) BrandType else PlainType, Back) {
        CompositionLocalProvider(
            LocalLayoutDirection provides if (seen.rtl) LayoutDirection.Rtl else LayoutDirection.Ltr,
            LocalDensity provides Density(density.density, density.fontScale * scale),
        ) {
        Box(Modifier.fillMaxSize().background(Back)) {
            // Who is watching is asked again over whatever is up: the page, its sheets and the saved
            // films make way, so nothing of them is seen, read or gone back to.
            LaunchedEffect(seen.asksWho) { if (seen.asksWho) downloadsOpen = false }
            if (!tv && downloadsOpen && !seen.asksWho) {
                // It lies over the page that opened it, so going anywhere closes it first.
                val leaving = remember(shell) {
                    object : Shell by shell {
                        override fun go(address: String) { downloadsOpen = false; shell.go(address) }
                    }
                }
                val apart = seen.route?.target.let { it == null || it == Target.TARGET_WAIT || it == Target.TARGET_START }
                key(seen.server, seen.active, seen.sessionScope) {
                    DownloadsScreen(leaving, seen, offline = apart) { downloadsOpen = false }
                }
                return@Box
            }
            val target = if (seen.asksWho) Target.TARGET_PROFILES else seen.route?.target
            LaunchedEffect(target) { if (target != Target.TARGET_START && target != Target.TARGET_SIGN_IN) joining = false }
            val canBrowseDownloads = !tv && !seen.active.isNullOrBlank() && !seen.sessionScope.isNullOrBlank() && shell.downloads != null
            val openDownloads: (() -> Unit)? = if (canBrowseDownloads) ({ downloadsOpen = true }) else null
            val run = thisRun
            // Under the opening the first screen is built and loading, and drawn under its cover once
            // the lockup rests; the cover lifts as the opening hands over.
            Box(
                Modifier.fillMaxSize().graphicsLayer { alpha = if (run.under) 1f else 0f }
                    .then(if (run.over) Modifier else Modifier.clearAndSetSemantics {}),
            ) {
            when {
                target == null || target == Target.TARGET_WAIT -> if (run.over) Waiting(seen.words)
                target == Target.TARGET_START -> Door(shell, seen) { joining = it }
                target == Target.TARGET_SIGN_IN -> if (tv) Code(shell, seen) else SignIn(shell, seen, joining)
                target == Target.TARGET_ACTIVATE -> ActivateScreen(shell, seen)
                // A PIN half typed in the picker of before goes with it.
                target == Target.TARGET_PROFILES -> key(seen.asksWho) { Gate(shell, seen) }
                target == Target.TARGET_TITLE -> Title(shell, seen, tv = false, openDownloads = openDownloads)
                target == Target.TARGET_WATCH -> Watch(shell, seen, tv)
                target == Target.TARGET_NOT_FOUND -> ProblemScreen(
                    heading = seen.words["problem.not_found"].orEmpty(),
                    body = seen.words["problem.not_found.help"].orEmpty(),
                    action = seen.words["nav.home"].orEmpty(),
                    onAction = { shell.go(Address.HOME) },
                )
                target == Target.TARGET_UPGRADE -> ProblemScreen(
                    heading = seen.words["problem.upgrade"].orEmpty(),
                    body = seen.words["problem.upgrade.help"].orEmpty(),
                    action = null,
                    onAction = null,
                )
                target == Target.TARGET_SCREEN && seen.route?.screen == ScreenName.SCREEN_NAME_NEW ->
                    NewPopularScreen(shell, seen)
                target == Target.TARGET_SCREEN && seen.route?.screen == ScreenName.SCREEN_NAME_NOTIFICATIONS ->
                    NotificationsScreen(shell, seen)
                target == Target.TARGET_SCREEN && seen.route?.screen == ScreenName.SCREEN_NAME_SEARCH ->
                    SearchScreen(shell, seen, search)
                target == Target.TARGET_SCREEN && seen.route?.screen == ScreenName.SCREEN_NAME_MINE ->
                    MineScreen(shell, seen, openDownloads)
                target == Target.TARGET_SCREEN && seen.route?.screen == ScreenName.SCREEN_NAME_SETTINGS ->
                    SettingsScreen(shell, seen)
                target == Target.TARGET_SCREEN && seen.route?.screen == ScreenName.SCREEN_NAME_HELP ->
                    HelpScreen(shell, seen)
                target == Target.TARGET_HOME || target == Target.TARGET_KIDS_HOME || target == Target.TARGET_SCREEN ->
                    Home(shell, seen, openDownloads)
                else -> ProblemScreen(
                    heading = seen.words["problem.not_found"].orEmpty(),
                    body = seen.words["error.not_found"].orEmpty(),
                    action = seen.words["nav.home"].orEmpty(),
                    onAction = { shell.go(Address.HOME) },
                )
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
            // Cold-start offline entry point: reachable while waiting for an unreachable server
            // without overlapping Door's Sign In button, Watch, Title, or Home's floating BottomBar.
            val showOfflinePill = canBrowseDownloads && run.over &&
                (target == null || target == Target.TARGET_WAIT)
            if (showOfflinePill) {
                val shape = RoundedCornerShape(Corner.BUTTON.dp)
                val label = seen.words["downloads.title"]?.takeIf { it.isNotBlank() }
                    ?: seen.offlineWords["downloads.title"].orEmpty()
                Row(
                    Modifier
                        .align(Alignment.BottomCenter)
                        .navigationBarsPadding()
                        .padding(bottom = 24.dp)
                        .clip(shape)
                        .background(Plate)
                        .border(1.dp, Color.White.copy(alpha = 0.18f), shape)
                        .clickable { downloadsOpen = true }
                        .saysItsWords()
                        .padding(horizontal = 20.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Icon(painterResource(R.drawable.icon_download), null, Modifier.size(20.dp), tint = Color.White)
                    Text(label, color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
        }
    }
}
