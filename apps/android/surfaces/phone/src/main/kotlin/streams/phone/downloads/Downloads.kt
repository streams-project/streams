package streams.phone.downloads

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import streams.phone.pageEdge
import streams.ports.SavedDownload
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.shared.Accent
import streams.shared.Back
import streams.shared.Corner
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.decoration
import streams.shared.number
import streams.shared.says
import streams.shared.saysItsWords

@Composable
fun DownloadsScreen(shell: Shell, seen: Seen, onBack: () -> Unit) {
    val words = seen.words
    fun word(key: String) = words[key]?.takeIf { it.isNotBlank() }
        ?: seen.offlineWords[key].orEmpty()
    var items by remember { mutableStateOf<List<SavedDownload>>(emptyList()) }
    var loading by remember { mutableStateOf(true) }
    var message by remember { mutableStateOf<String?>(null) }
    val scope = seen.sessionScope
    val active = seen.active
    val server = seen.server.trimEnd('/')
    val adapter = shell.downloads
    val io = rememberCoroutineScope()
    val layoutDirection = LocalLayoutDirection.current

    fun sameScope(): Boolean {
        val now = shell.seen.value
        return now.server.trimEnd('/') == server && now.sessionScope == scope && now.active == active
    }

    LaunchedEffect(adapter, server, scope, active) {
        loading = true
        items = emptyList()
        message = null
        if (adapter != null && !scope.isNullOrBlank() && !active.isNullOrBlank() && server.isNotBlank()) {
            val found = withContext(Dispatchers.IO) { adapter.list("$server/$scope") }
            if (sameScope()) items = found
        }
        loading = false
    }
    BackHandler(onBack = onBack)

    Column(
        Modifier
            .fillMaxSize()
            .background(Back)
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .height(52.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                Modifier
                    .padding(start = 4.dp)
                    .size(48.dp)
                    .clickable(onClick = onBack)
                    .says(word("common.back")),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    painterResource(R.drawable.icon_back),
                    contentDescription = null,
                    // icon_back.xml sets android:autoMirrored="true", so Compose mirrors it in RTL.
                    modifier = Modifier.size(24.dp),
                    tint = Color.White,
                )
            }
            Text(
                word("downloads.title"),
                color = Color.White,
                fontSize = 22.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (items.isNotEmpty()) {
                Spacer(Modifier.width(10.dp))
                Box(
                    Modifier
                        .clip(RoundedCornerShape(Corner.BUTTON.dp))
                        .background(Raised)
                        .padding(horizontal = 10.dp, vertical = 3.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        number(items.size),
                        color = Color.White,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }
        }

        message?.takeIf { it.isNotBlank() }?.let { error ->
            Box(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 8.dp)
                    .clip(RoundedCornerShape(Corner.CARD.dp))
                    .background(Plate)
                    .padding(horizontal = 16.dp, vertical = 12.dp),
            ) {
                Text(error, color = Color.White, fontSize = 14.sp)
            }
        }

        when {
            loading -> {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(
                        modifier = Modifier.says(word("say.loading")),
                        color = Accent,
                    )
                }
            }
            items.isEmpty() -> {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Box(
                            Modifier
                                .size(88.dp)
                                .clip(CircleShape)
                                .background(Plate)
                                .border(1.dp, Color.White.copy(alpha = 0.08f), CircleShape),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                painterResource(R.drawable.icon_download),
                                contentDescription = null,
                                modifier = Modifier.size(48.dp).decoration(),
                                tint = Muted,
                            )
                        }
                        Spacer(Modifier.height(16.dp))
                        Text(word("downloads.empty"), color = Muted, fontSize = 16.sp)
                    }
                }
            }
            else -> {
                val edge = pageEdge().dp
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
                LazyColumn(
                    modifier = Modifier.fillMaxSize().widthIn(max = 760.dp),
                    contentPadding = PaddingValues(horizontal = edge, vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(items, key = { "${it.title.text}:${it.episode?.season}:${it.episode?.episode}" }) { item ->
                        val title = item.label?.takeIf { it.isNotBlank() } ?: item.title.text
                        val subtitle = item.episode?.let { "S${it.season} · E${it.episode}" }
                        val cardShape = RoundedCornerShape(Corner.CARD.dp)
                        val thumbShape = RoundedCornerShape(Corner.CHIP.dp)
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .clip(cardShape)
                                .background(Plate)
                                .border(1.dp, Color.White.copy(alpha = 0.10f), cardShape),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Row(
                                Modifier
                                    .weight(1f)
                                    .clickable {
                                        if (!sameScope()) return@clickable
                                        message = null
                                        shell.openSavedDownload(item) {
                                            io.launch { message = word("downloads.open_error") }
                                        }
                                    }
                                    .saysItsWords()
                                    .padding(start = 12.dp, end = 8.dp, top = 12.dp, bottom = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(
                                    Modifier
                                        .size(width = 64.dp, height = 42.dp)
                                        .clip(thumbShape)
                                        .background(Raised)
                                        .border(1.dp, Color.White.copy(alpha = 0.14f), thumbShape),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Box(
                                        Modifier
                                            .size(28.dp)
                                            .clip(CircleShape)
                                            .background(Color.Black.copy(alpha = 0.55f))
                                            .border(1.dp, Color.White.copy(alpha = 0.8f), CircleShape),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(
                                            painterResource(R.drawable.icon_play),
                                            contentDescription = null,
                                            modifier = Modifier.size(14.dp).decoration(),
                                            tint = Color.White,
                                        )
                                    }
                                }
                                Spacer(Modifier.width(14.dp))
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        title,
                                        color = Color.White,
                                        fontSize = 16.sp,
                                        fontWeight = FontWeight.Bold,
                                        maxLines = 2,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    if (subtitle != null) {
                                        Spacer(Modifier.height(2.dp))
                                        Text(subtitle, color = Muted, fontSize = 13.sp, maxLines = 1)
                                    }
                                }
                            }
                            if (adapter != null && !scope.isNullOrBlank() && server.isNotBlank()) {
                                Box(
                                    Modifier
                                        .size(48.dp)
                                        .clickable {
                                            if (!sameScope()) return@clickable
                                            message = null
                                            shell.removeSavedDownload(item) { removed ->
                                                io.launch {
                                                    if (removed && sameScope()) {
                                                        items = items.filterNot {
                                                            it.title == item.title && it.episode == item.episode
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        .says(word("player.delete_download")),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        painterResource(R.drawable.icon_erase),
                                        contentDescription = null,
                                        modifier = Modifier.size(20.dp),
                                        tint = Muted,
                                    )
                                }
                            }
                        }
                    }
                }
                }
            }
        }
    }
}

/** How many titles are kept on this phone for the profile in use: the count on the header's arrow. */
@Composable
internal fun rememberSavedCount(shell: Shell, seen: Seen): Int {
    val adapter = shell.downloads
    val scope = seen.sessionScope
    val server = seen.server.trimEnd('/')
    val count by produceState(0, adapter, server, scope, seen.active) {
        value = if (adapter == null || scope.isNullOrBlank() || server.isBlank()) 0 else withContext(Dispatchers.IO) { adapter.list("$server/$scope").size }
    }
    return count
}
