package streams.shared

import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import contract.v1.TitleDetail
import contract.v1.TitleKey
import kotlinx.coroutines.delay
import streams.ports.Shell
import streams.ports.text

private const val SETTLE_MS = 240L

/** What has been read already, for this run of the screen. */
class DetailStore {
    val kept = HashMap<TitleKey, TitleDetail>()
}

@Composable
fun rememberDetails() = remember { DetailStore() }

/** The details of whatever has focus, once the viewer settles on it. */
@Composable
fun detailOf(shell: Shell, store: DetailStore, title: TitleKey): State<TitleDetail?> =
    produceState(store.kept[title], title) {
        value = store.kept[title]
        if (value != null) return@produceState
        delay(SETTLE_MS)
        value = shell.read("/v1/titles/" + title.text.replace(':', '/'), TitleDetail::parseFrom)
            ?.also { store.kept[title] = it }
    }
