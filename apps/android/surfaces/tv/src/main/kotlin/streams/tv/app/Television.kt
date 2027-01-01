package streams.tv

import streams.shared.Speaking
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.material3.LocalTextStyle
import androidx.compose.ui.unit.Density
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import streams.ports.ActionStop
import contract.v1.Target
import streams.ports.Shell
import streams.ports.text
import streams.shared.Back
import streams.shared.Brand
import streams.shared.BrandFont
import streams.shared.installLoader

/** The text every television screen starts from: the brand's face, letters at their own spacing. */
internal val TelevisionType = TextStyle(fontFamily = BrandFont, letterSpacing = 0.sp)

/** The one place that picks a television screen. */
@Composable
fun Television(shell: Shell) {
    // Share the configured disk/memory Coil image cache on TV, before any AsyncImage composes.
    installLoader()
    val seen by shell.seen.collectAsStateWithLifecycle()
    val search = rememberSearch(seen.active)
    val pages = remember { HashMap<String, Any>() }
    val opening = remember { OpeningState() }
    val looked = remember(opening) { { opening.looked = true } }
    // Whether this run has been past the profile chooser, so Back there returns rather than leaves.
    var inside by remember { mutableStateOf(false) }
    Brand {
        // The brand's face with no added tracking: Material's body style carries 0.5 sp, which
        // spaced every unstyled line (title page, Search) wider than Home's (TelevisionTypeTest).
        ProvideTextStyle(TelevisionType) {
            Box(Modifier.fillMaxSize().background(Back)) {
                // Who is watching is asked again in place of whatever is up, which makes way for it.
                val target = if (seen.asksWho) Target.TARGET_PROFILES else seen.route?.target
                // Under the opening the first screen is built and loading, and drawn once the first stage is over.
                Box(Modifier.fillMaxSize().graphicsLayer { alpha = if (opening.shown || opening.opened) 1f else 0f }) {
                // A right to left language mirrors every screen; the player keeps its own way (Watch).
                val way = if (seen.rtl) LayoutDirection.Rtl else LayoutDirection.Ltr
                Speaking.digits = seen.words["language.digits"] ?: "latn"
                Speaking.code = seen.language.ifEmpty { "en" }
                // A language may ask for larger text (Arabic letters read small beside Latin at one size).
                val scale = seen.words["language.text_scale"]?.toFloatOrNull()?.coerceIn(0.8f, 1.4f) ?: 1f
                val density = LocalDensity.current
                CompositionLocalProvider(
                    LocalCovered provides !opening.opened,
                    LocalLooked provides looked,
                    LocalPages provides pages,
                    LocalLayoutDirection provides way,
                    LocalDensity provides Density(density.density, density.fontScale * scale),
                    // Interface words run the interface's way; catalog text sets its own (storyStyle).
                    LocalTextStyle provides LocalTextStyle.current.merge(
                        TextStyle(textDirection = if (seen.rtl) TextDirection.Rtl else TextDirection.Ltr),
                    ),
                ) {
                if (target != null && target != Target.TARGET_WAIT && target != Target.TARGET_PROFILES && target != Target.TARGET_START &&
                    target != Target.TARGET_SIGN_IN
                ) {
                    inside = true
                }
                when {
                    // A route with no answer behind it yet: the page waits with its destination
                    // lit, as the reference does, instead of drawing nothing at all (Waiting.kt).
                    // It waits for a bounded time and then says it cannot reach the server, which
                    // is what it used to do never: on 2026-11-13 a signed-in television whose
                    // server had gone drew 9 nodes, 0 focusable and 0 words, for as long as anyone
                    // looked at it (notes/239). `Reaching` is `Waiting` plus an end to the wait.
                    target == null || target == Target.TARGET_WAIT -> Reaching(shell, seen)
                    target == Target.TARGET_START && seen.words.isEmpty() -> Reaching(shell, seen)
                    target == Target.TARGET_START -> Door(shell, seen, opening)
                    target == Target.TARGET_SIGN_IN -> SignIn(shell, seen)
                    target == Target.TARGET_PROFILES -> key(seen.asksWho) { Profiles(shell, seen, inside && !seen.asksWho) }
                    target == Target.TARGET_TITLE -> TitlePage(shell, seen)
                    target == Target.TARGET_WATCH -> Watch(shell, seen)
                    target == Target.TARGET_NOT_FOUND -> NotFoundProblem(shell, seen)
                    target == Target.TARGET_UPGRADE -> UpgradeProblem(seen)
                    target == Target.TARGET_SCREEN && seen.route?.screen?.text == "search" -> Search(shell, seen, search)
                    target == Target.TARGET_SCREEN && seen.route?.screen?.text == "help" -> GetHelp(shell, seen)
                    target == Target.TARGET_SCREEN && seen.route?.screen?.text == "settings" -> Settings(shell, seen)
                    // The notifications feed. Reached from the bell at the end of the bar
                    // (`browse/BarView.java`), and nowhere else on this surface. Before the
                    // `Target.TARGET_SCREEN` branch below, which would draw it as a page of rows: the
                    // server sends no rows for this screen, so what the viewer would get is the
                    // empty-page word with a bar over it and no feed at all.
                    target == Target.TARGET_SCREEN && seen.route?.screen?.text == "notifications" ->
                        NoticesPage(shell, seen)
                    target == Target.TARGET_HOME || target == Target.TARGET_KIDS_HOME || target == Target.TARGET_SCREEN ->
                        BrowseOrProblem(shell, seen)
                    else -> Text("", Modifier.align(Alignment.Center))
                }
                if (target == Target.TARGET_TITLE) BackHandler { shell.back() }
                if (target == Target.TARGET_WATCH) {
                    BackHandler {
                        shell.act(ActionStop)
                        shell.back()
                    }
                }
                }
                }
                OpeningLayer(shell, seen, opening)
            }
        }
    }
}
