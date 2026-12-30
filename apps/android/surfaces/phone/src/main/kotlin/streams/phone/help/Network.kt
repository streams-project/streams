package streams.phone.help

import android.animation.ValueAnimator
import android.os.SystemClock
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import streams.phone.LightButton
import streams.phone.PageBar
import streams.phone.QuietInk
import streams.phone.Say
import streams.phone.antenna
import streams.phone.word
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Accent
import streams.shared.Join
import streams.shared.PhoneBack as Back
import streams.shared.decoration
import streams.shared.fill
import streams.shared.read

private sealed interface Found {
    data object Nothing : Found
    data object Looking : Found
    data class Answered(val ms: Long) : Found
    data object Silent : Found
}

/** Whether the service can be reached from here, and how long it took to answer. */
@Composable
internal fun CheckNetwork(shell: Shell, seen: Seen, back: () -> Unit) {
    var found by remember { mutableStateOf<Found>(Found.Nothing) }
    val scope = rememberCoroutineScope()
    fun look() {
        found = Found.Looking
        val from = SystemClock.elapsedRealtime()
        scope.launch {
            val answer = shell.read("/v1/ready")
            found = if (answer == null) Found.Silent else Found.Answered((SystemClock.elapsedRealtime() - from).coerceAtLeast(1))
        }
    }

    Column(Modifier.fillMaxSize().background(Back).statusBarsPadding().navigationBarsPadding()) {
        PageBar(seen.word("help.check"), seen.word("common.back"), back)
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            val page = maxHeight
            Column(
                Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).heightIn(min = page),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.SpaceBetween,
            ) {
                // The picture stands in the middle of what the words under it leave.
                Column(Modifier.heightIn(min = 24.dp)) {}
                Antenna(found, minOf(252.dp, page * 0.4f))
                Column(Modifier.padding(top = 24.dp, bottom = 40.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Say(seen.word("help.network"), 20, weight = FontWeight.SemiBold)
                    val said = when (val now = found) {
                        Found.Nothing, Found.Looking -> seen.word("help.check.hint")
                        is Found.Answered -> seen.word("help.check.ok").fill("brand", seen.brand).fill("ms", now.ms)
                        Found.Silent -> seen.word("help.check.fail").fill("brand", seen.brand)
                    }
                    Say(
                        said,
                        16,
                        Modifier.padding(start = 24.dp, end = 24.dp, top = 14.dp, bottom = 28.dp).semantics { liveRegion = LiveRegionMode.Polite },
                        QuietInk,
                        align = TextAlign.Center,
                    )
                    val word = when (found) {
                        Found.Nothing -> "help.check"
                        Found.Looking -> "say.loading"
                        else -> "say.try_again"
                    }
                    LightButton(seen.word(word), enabled = found != Found.Looking, go = ::look)
                }
            }
        }
    }
}

@Composable
private fun Antenna(found: Found, high: androidx.compose.ui.unit.Dp) {
    val ink = when (found) {
        is Found.Answered -> Accent
        Found.Silent -> Join
        else -> Color.White.copy(alpha = 0.28f)
    }
    val moves = remember { ValueAnimator.areAnimatorsEnabled() }
    val dim = if (found == Found.Looking && moves) {
        rememberInfiniteTransition().animateFloat(1f, 0.45f, infiniteRepeatable(tween(700), RepeatMode.Reverse)).value
    } else {
        1f
    }
    Canvas(Modifier.size(226.dp, high).graphicsLayer { alpha = dim }.decoration()) { antenna(ink, 6.dp.toPx()) }
}
