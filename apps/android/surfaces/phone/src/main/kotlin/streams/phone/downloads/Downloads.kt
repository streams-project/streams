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
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.Address
import contract.v1.DownloadOp
import contract.v1.DownloadState
import contract.v1.DownloadView
import contract.v1.TitleKey
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import streams.phone.BottomBar
import streams.phone.FootFade
import streams.phone.NavigationRailBar
import streams.phone.TOP_BAR
import streams.phone.formatMinutes
import streams.phone.pageEdge
import streams.phone.phoneBottomBar
import streams.phone.useNavigationRail
import streams.ports.ActionDownload
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.Storage
import streams.ports.text
import streams.shared.Accent
import streams.shared.Art
import streams.shared.PhoneBack as Back
import streams.shared.Corner
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.decoration
import streams.shared.fill
import streams.shared.number
import streams.shared.says
import streams.shared.saysItsWords

/**
 * What this phone keeps for the profile in use: films, and a series as one row that opens its
 * episodes. The list is the core's; nothing here knows what may be kept or for how long. The
 * reference's own page was not captured, so rows take the sizes of its episode rows and the storage
 * bar those of its settings.
 */
@Composable
fun DownloadsScreen(shell: Shell, seen: Seen, offline: Boolean = false, onBack: () -> Unit) {
    val words = remember(seen.words, seen.offlineWords) { seen.anyWords() }
    val all = seen.saved()
    var series by remember { mutableStateOf<TitleKey?>(null) }
    var editing by remember { mutableStateOf(false) }
    var picked by remember { mutableStateOf(setOf<String>()) }
    var asked by remember { mutableStateOf<String?>(null) }
    var failedToOpen by remember { mutableStateOf(false) }
    var footHigh by remember { mutableStateOf(0.dp) }

    val inside = all.filter { it.title == series }.sortedWith(compareBy({ it.episode.season }, { it.episode.episode }))
    // The last episode of a series was deleted: its page has nothing left to show.
    LaunchedEffect(inside.isEmpty()) { if (inside.isEmpty()) series = null }
    LaunchedEffect(all.isEmpty()) { if (all.isEmpty()) editing = false }
    fun leaveEdit() { editing = false; picked = emptySet() }
    fun back() = when {
        editing -> leaveEdit()
        series != null -> series = null
        else -> onBack()
    }
    BackHandler { back() }

    val open = series?.takeIf { inside.isNotEmpty() }
    val rows: List<List<DownloadView>> =
        if (open != null) inside.map(::listOf) else all.groupBy { it.title.text }.values.toList()
    fun play(item: DownloadView) {
        failedToOpen = false
        shell.openDownload(item.key) { failedToOpen = true }
    }

    val density = LocalDensity.current
    val edge = pageEdge().dp
    val rail = useNavigationRail()
    // With no answer from a server yet there is no menu to draw, so there is no bar either.
    val barItems = if (seen.nav.isEmpty()) emptyList() else phoneBottomBar(shell, seen, activeScreen = "mine")

    val page: @Composable (Modifier) -> Unit = { area ->
        Column(area.statusBarsPadding()) {
            Row(Modifier.fillMaxWidth().height(TOP_BAR.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(
                    Modifier.padding(start = 4.dp).size(48.dp).clickable { back() }.says(words["common.back"].orEmpty()),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(painterResource(R.drawable.icon_back), null, Modifier.size(24.dp), tint = Color.White)
                }
                Text(
                    if (open != null) inside.first().card.name else words["downloads.title"].orEmpty(),
                    Modifier.weight(1f),
                    color = Color.White,
                    fontSize = 24.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (editing) {
                    Text(
                        words["common.done"].orEmpty(),
                        Modifier
                            .heightIn(min = 48.dp)
                            .clickable { leaveEdit() }
                            .saysItsWords()
                            .padding(horizontal = 16.dp, vertical = 13.dp),
                        color = Color.White,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                    )
                } else if (all.isNotEmpty()) {
                    Box(
                        Modifier.padding(end = 4.dp).size(48.dp).clickable { editing = true }.says(words["profiles.edit"].orEmpty()),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(painterResource(R.drawable.icon_pencil), null, Modifier.size(24.dp), tint = Color.White)
                    }
                }
            }
            val noConnection = offline || all.any { it.state == DownloadState.DOWNLOAD_STATE_WAITING_CONNECTION }
            if (noConnection) Notice(words["downloads.offline"].orEmpty(), edge.value.toInt())
            if (failedToOpen) Notice(words["downloads.open_error"].orEmpty(), edge.value.toInt())

            if (all.isEmpty()) {
                Nothing(words, Modifier.weight(1f).padding(bottom = footHigh), find = if (barItems.isEmpty()) null else ({ shell.go(Address.HOME) }))
                return@Column
            }
            if (open == null) {
                Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                    StorageBar(
                        shell,
                        seen,
                        words,
                        Modifier
                            .widthIn(max = 760.dp)
                            .padding(horizontal = edge)
                            .padding(top = 4.dp, bottom = 8.dp),
                        framed = true,
                    )
                }
            }
            LazyColumn(
                Modifier.weight(1f).fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
                contentPadding = PaddingValues(top = 8.dp, bottom = footHigh + 24.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                items(rows, key = { it.first().key }) { held ->
                    val keys = held.map(DownloadView::getKey)
                    val whole = open == null && held.first().hasEpisode()
                    DownloadRow(
                        held, words, isSeries = whole, edge = edge.value.toInt(),
                        picked = if (editing) picked.containsAll(keys) else null,
                        mark = { asked = held.first().key },
                    ) {
                        when {
                            editing -> picked = if (picked.containsAll(keys)) picked - keys.toSet() else picked + keys
                            whole -> series = held.first().title
                            held.first().state == DownloadState.DOWNLOAD_STATE_DONE -> play(held.first())
                            else -> asked = held.first().key
                        }
                    }
                }
            }
        }
    }

    Box(Modifier.fillMaxSize().background(Back)) {
        if (rail && barItems.isNotEmpty()) {
            Row(Modifier.fillMaxSize()) {
                NavigationRailBar(barItems)
                page(Modifier.weight(1f).fillMaxHeight())
            }
        } else {
            page(Modifier.fillMaxSize())
        }
        Column(
            Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .onSizeChanged { footHigh = with(density) { it.height.toDp() } }
                .background(FootFade)
                .navigationBarsPadding()
                .padding(top = 16.dp, bottom = 9.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            if (editing) {
                val some = picked.isNotEmpty()
                Text(
                    words["say.delete"].orEmpty() + if (some) " (${number(picked.size)})" else "",
                    Modifier
                        .padding(horizontal = edge)
                        .widthIn(max = 480.dp)
                        .fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .clip(RoundedCornerShape(Corner.BUTTON.dp))
                        .background(if (some) Color.White else Raised)
                        .clickable(enabled = some) {
                            all.filter { it.key in picked }.forEach { item ->
                                shell.act(ActionDownload(DownloadOp.DOWNLOAD_OP_REMOVE, item.title, item.takeIf(DownloadView::hasEpisode)?.episode))
                            }
                            leaveEdit()
                        }
                        .saysItsWords()
                        .padding(vertical = 13.dp),
                    color = if (some) Color.Black else Muted,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                )
            } else if (!rail && barItems.isNotEmpty()) {
                BottomBar(barItems)
            }
        }
    }

    all.firstOrNull { it.key == asked }?.let { item ->
        DownloadSheet(shell, words, item, play = { play(item) }) { asked = null }
    }
}

/** One download, or one series and what is kept of it. [picked] is null while nothing is being chosen. */
@Composable
private fun DownloadRow(
    held: List<DownloadView>,
    words: Map<String, String>,
    isSeries: Boolean,
    edge: Int,
    picked: Boolean?,
    mark: () -> Unit,
    open: () -> Unit,
) {
    val item = held.first()
    val whole = item.state == DownloadState.DOWNLOAD_STATE_DONE
    val episode = item.takeIf(DownloadView::hasEpisode)?.episode
    val name = when {
        isSeries || episode == null -> item.card.name
        else -> "${number(episode.episode)}. ${item.card.episodeName.ifBlank { item.card.name }}"
    }
    val facts = when {
        isSeries && held.size > 1 -> words["title.episodes.count"].orEmpty().fill("n", held.size)
        isSeries && episode != null -> episodeMark(episode)
        else -> listOfNotNull(
            episode?.let { words["title.season.number"].orEmpty().fill("n", it.season) }?.takeIf { it.isNotEmpty() },
            item.card.runtimeMin.takeIf { it > 0 }?.let { formatMinutes(it, words) },
        ).joinToString(" · ")
    }
    // A series says what its unfinished episode is doing, or how much it takes once all are here.
    val loud = held.firstOrNull { it.state == DownloadState.DOWNLOAD_STATE_RUNNING } ?: held.firstOrNull { it.state != DownloadState.DOWNLOAD_STATE_DONE }
    val state = if (isSeries && loud == null) fileSize(words, held.sumOf { it.totalBytes }) else (loud ?: item).stateWords(words)
    val dim = !isSeries && !whole
    Row(
        Modifier.widthIn(max = 760.dp).fillMaxWidth().clickable(onClick = open).saysItsWords(if (picked == true) words["say.chosen"].orEmpty() else "").padding(start = edge.dp, end = (edge - 8).dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(130.dp, 80.dp).clip(RoundedCornerShape(Corner.CARD.dp)).background(Plate)) {
            Art(item.card.image, Modifier.fillMaxSize().graphicsLayer { alpha = if (dim) 0.5f else 1f }, 130.dp, 80.dp, fallbackTitle = item.card.name, fallbackTextSize = 11.sp)
            if (!isSeries && whole && picked == null) {
                val ring = RoundedCornerShape(Corner.BUTTON.dp)
                Box(
                    Modifier.align(Alignment.Center).size(36.dp).background(Color.Black.copy(alpha = 0.5f), ring).border(1.5.dp, Color.White.copy(alpha = 0.85f), ring).decoration(),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(painterResource(R.drawable.icon_play), null, Modifier.size(16.dp), tint = Color.White)
                }
            }
        }
        Column(Modifier.weight(1f).padding(start = 12.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(name, color = Color.White, fontSize = 14.sp, lineHeight = 18.sp, fontWeight = FontWeight.Bold, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (facts.isNotEmpty()) Text(facts, color = Muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(state, color = if ((loud ?: item).state.stopped()) Color.White else Muted, fontSize = 12.sp, lineHeight = 15.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
        when {
            picked != null -> Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) { Pick(picked) }
            isSeries -> Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) {
                Icon(painterResource(R.drawable.icon_onward), null, Modifier.size(24.dp), tint = Color.White)
            }
            else -> Box(
                Modifier.size(48.dp).clickable(onClick = mark).says(words["say.more_options"].orEmpty(), state),
                contentAlignment = Alignment.Center,
            ) { DownloadMark(item) }
        }
    }
}

/** A round place for a tick, filled once chosen. */
@Composable
private fun Pick(on: Boolean) {
    val round = RoundedCornerShape(Corner.BUTTON.dp)
    Box(
        Modifier.size(24.dp).clip(round).background(if (on) Accent else Color.Transparent).border(1.5.dp, if (on) Accent else Muted, round),
        contentAlignment = Alignment.Center,
    ) {
        if (on) Icon(painterResource(R.drawable.icon_check), null, Modifier.size(14.dp), tint = Color.White)
    }
}

@Composable
private fun Notice(says: String, edge: Int) {
    if (says.isBlank()) return
    Text(
        says,
        Modifier
            .fillMaxWidth()
            .padding(horizontal = edge.dp, vertical = 8.dp)
            .clip(RoundedCornerShape(Corner.CARD.dp))
            .background(Plate)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        color = Color.White,
        fontSize = 14.sp,
        lineHeight = 19.sp,
    )
}

@Composable
private fun Nothing(words: Map<String, String>, modifier: Modifier, find: (() -> Unit)?) {
    Column(
        modifier.fillMaxWidth().padding(horizontal = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(Modifier.size(120.dp).clip(RoundedCornerShape(Corner.BUTTON.dp)).background(Plate), contentAlignment = Alignment.Center) {
            Icon(painterResource(R.drawable.icon_download), null, Modifier.size(56.dp), tint = Muted)
        }
        Spacer(Modifier.height(24.dp))
        Text(words["downloads.empty"].orEmpty(), color = Color.White, fontSize = 20.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
        Spacer(Modifier.height(8.dp))
        Text(words["downloads.help"].orEmpty(), color = Muted, fontSize = 16.sp, lineHeight = 21.sp, textAlign = TextAlign.Center)
        if (find != null) {
            Spacer(Modifier.height(24.dp))
            Text(
                words["downloads.find"].orEmpty(),
                Modifier
                    .heightIn(min = 48.dp)
                    .clip(RoundedCornerShape(Corner.BUTTON.dp))
                    .background(Color.White)
                    .clickable(onClick = find)
                    .saysItsWords()
                    .padding(horizontal = 24.dp, vertical = 13.dp),
                color = Color.Black,
                fontSize = 16.sp,
                fontWeight = FontWeight.Bold,
                textAlign = TextAlign.Center,
            )
        }
    }
}

/**
 * What fills this phone: everything else, this app's downloads, and what is free. The numbers are
 * the device's. Measured on the reference's settings (`user_phone_screens` 055): a bar 12 high with
 * squares of 8 under it.
 */
@Composable
internal fun StorageBar(
    shell: Shell,
    seen: Seen,
    words: Map<String, String>,
    modifier: Modifier = Modifier,
    framed: Boolean = false,
) {
    val port = shell.downloads ?: return
    // Read again as files come and go, and every hundred megabytes while one is moving.
    val step = seen.saved().sumOf { it.bytes } / 100_000_000
    val storage by produceState<Storage?>(null, port, step, seen.saved().map { it.state }) {
        value = withContext(Dispatchers.IO) { runCatching { port.storage() }.getOrNull() }
    }
    val found = storage?.takeIf { it.total > 0 } ?: return
    val other = (found.total - found.free - found.used).coerceAtLeast(0)
    val parts = listOf(
        Triple(Color.White, words["downloads.used"].orEmpty(), other),
        Triple(Accent, seen.brand, found.used),
        Triple(Muted, words["downloads.free"].orEmpty(), found.free),
    )
    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    val frame = if (framed) {
        modifier
            .fillMaxWidth()
            .clip(cardShape)
            .background(Plate)
            .border(1.dp, Color.White.copy(alpha = 0.08f), cardShape)
            .padding(horizontal = 16.dp, vertical = 14.dp)
    } else {
        modifier.fillMaxWidth()
    }
    Column(frame, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(Modifier.fillMaxWidth().height(12.dp).clip(RoundedCornerShape((Corner.CHIP / 3).dp)).decoration()) {
            parts.forEach { (ink, _, bytes) ->
                if (bytes > 0) Box(Modifier.weight(bytes.toFloat() / found.total).fillMaxHeight().background(ink))
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            parts.forEach { (ink, word, bytes) ->
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    Box(Modifier.size(8.dp).background(ink))
                    Text("$word • ${fileSize(words, bytes)}", color = Muted, fontSize = 13.sp, maxLines = 1)
                }
            }
        }
    }
}
