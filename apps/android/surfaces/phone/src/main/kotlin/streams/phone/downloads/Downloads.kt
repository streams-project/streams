package streams.phone.downloads

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import streams.ports.SavedDownload
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.says
import streams.shared.saysItsWords

@Composable
fun DownloadsScreen(shell: Shell, seen: Seen, onBack: () -> Unit) {
    val words = seen.words
    fun word(key: String) = words[key]?.takeIf { it.isNotBlank() }
        ?: seen.offlineWords[key].orEmpty()
    var items by remember { mutableStateOf<List<SavedDownload>>(emptyList()) }
    var message by remember { mutableStateOf<String?>(null) }
    val scope = seen.sessionScope
    val active = seen.active
    val server = seen.server.trimEnd('/')
    val adapter = shell.downloads
    val io = rememberCoroutineScope()

    LaunchedEffect(adapter, server, scope, active) {
        items = emptyList()
        if (adapter != null && !scope.isNullOrBlank() && !active.isNullOrBlank() && server.isNotBlank()) {
            val found = withContext(Dispatchers.IO) { adapter.list("$server/$scope") }
            val now = shell.seen.value
            if (now.server.trimEnd('/') == server && now.sessionScope == scope && now.active == active) items = found
        }
    }
    BackHandler(onBack = onBack)

    Column(Modifier.fillMaxSize().padding(horizontal = 24.dp, vertical = 18.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text(
            word("common.back"),
            Modifier.clickable(onClick = onBack).says(word("common.back")).padding(vertical = 8.dp),
            color = Muted,
            fontSize = 14.sp,
        )
        Text(word("downloads.title"), color = Plate, fontSize = 25.sp, fontWeight = FontWeight.Bold)
        if (items.isEmpty()) {
            Text(word("downloads.empty"), color = Muted, fontSize = 16.sp)
        } else {
            LazyColumn(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                items(items, key = { "${it.title.value}:${it.episode?.season}:${it.episode?.episode}" }) { item ->
                    val title = item.label?.takeIf { it.isNotBlank() } ?: item.title.value
                    val subtitle = item.episode?.let { "${it.season} · ${it.episode}" }
                    Row(
                        Modifier.fillMaxWidth().clickable {
                            val now = shell.seen.value
                            if (now.server.trimEnd('/') != server || now.sessionScope != scope || now.active != active) return@clickable
                            message = null
                            shell.openSavedDownload(item) { io.launch { message = word("downloads.open_error") } }
                        }.saysItsWords().padding(vertical = 14.dp, horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column(Modifier.weight(1f)) {
                            Text(title, color = Plate, fontSize = 17.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                            if (subtitle != null) Text(subtitle, color = Muted, fontSize = 13.sp)
                        }
                    }
                }
            }
        }
        message?.let { Text(it, color = Muted, fontSize = 14.sp) }
    }
}
