package streams.phone.help

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import streams.phone.PlainProblem
import streams.shared.PhoneBack as Back

/** A page with only a reason on it (`Target.NOT_FOUND`, `Target.UPGRADE`), on phones and tablets. */
@Composable
fun ProblemScreen(
    heading: String,
    body: String,
    action: String?,
    onAction: (() -> Unit)?,
) {
    Box(
        Modifier.fillMaxSize().background(Back).statusBarsPadding().navigationBarsPadding(),
        contentAlignment = Alignment.Center,
    ) {
        PlainProblem(
            heading,
            // Words twice as large can be taller than a phone on its side.
            Modifier.verticalScroll(rememberScrollState()).padding(vertical = 32.dp),
            help = body,
            action = if (onAction == null) "" else action.orEmpty(),
        ) { onAction?.invoke() }
    }
}
