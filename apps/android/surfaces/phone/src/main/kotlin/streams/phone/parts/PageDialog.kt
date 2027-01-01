package streams.phone

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.Popup

/*
 * A window of its own starts from the way the phone reads, and the app's language may read the
 * other way, so each one is handed the direction of the page that opened it.
 */

@Composable
internal fun PageDialog(onDismissRequest: () -> Unit, properties: DialogProperties = DialogProperties(), content: @Composable () -> Unit) {
    val way = LocalLayoutDirection.current
    Dialog(onDismissRequest, properties) { CompositionLocalProvider(LocalLayoutDirection provides way, content = content) }
}

@Composable
internal fun PagePopup(alignment: Alignment = Alignment.TopStart, offset: IntOffset = IntOffset(0, 0), onDismissRequest: (() -> Unit)? = null, content: @Composable () -> Unit) {
    val way = LocalLayoutDirection.current
    Popup(alignment = alignment, offset = offset, onDismissRequest = onDismissRequest) {
        CompositionLocalProvider(LocalLayoutDirection provides way, content = content)
    }
}
