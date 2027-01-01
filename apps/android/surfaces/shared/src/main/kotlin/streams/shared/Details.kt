package streams.shared

import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import contract.v1.TitleDetail
import contract.v1.TitleKey
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import streams.ports.Shell
import streams.ports.text

private const val SETTLE_MS = 240L

/** What has been read already, for this run of the screen, by who read it: it says what is in their list. */
class DetailStore {
    val kept = HashMap<Pair<String?, TitleKey>, TitleDetail>()
}

@Composable
fun rememberDetails() = remember { DetailStore() }

/** Reads a title's details before anything shows them, unless they are kept already. */
suspend fun keepDetail(shell: Shell, store: DetailStore, title: TitleKey) {
    val mine = shell.seen.value.sessionScope to title
    if (mine in store.kept) return
    shell.read("/v1/titles/" + title.text.replace(':', '/'), TitleDetail::parseFrom)?.also { store.kept[mine] = it }
}

/** The details of whatever has focus, once the viewer settles on it. */
@Composable
fun detailOf(shell: Shell, store: DetailStore, title: TitleKey): State<TitleDetail?> {
    val who by remember(shell) { shell.seen.map { it.sessionScope }.distinctUntilChanged() }
        .collectAsState(shell.seen.value.sessionScope)
    return key(who) {
        val mine = who to title
        produceState(store.kept[mine], title) {
            value = store.kept[mine]
            if (value != null) return@produceState
            delay(SETTLE_MS)
            value = shell.read("/v1/titles/" + title.text.replace(':', '/'), TitleDetail::parseFrom)
                ?.also { store.kept[mine] = it }
        }
    }
}
