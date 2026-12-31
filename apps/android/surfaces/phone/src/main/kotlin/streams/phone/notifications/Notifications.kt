package streams.phone.notifications

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import contract.v1.NoticeItem
import contract.v1.NoticeKind
import contract.v1.NotificationRead
import contract.v1.Notifications
import streams.phone.BellArt
import streams.phone.BottomBar
import streams.phone.FootFade
import streams.phone.NavigationRailBar
import streams.phone.PhoneTokens
import streams.phone.PageBar
import streams.phone.PlainProblem
import streams.phone.QuietInk
import streams.phone.Say
import streams.phone.dayInFull
import streams.phone.phoneBottomBar
import streams.phone.useNavigationRail
import streams.phone.word
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.readOrNull
import streams.ports.text
import streams.shared.Accent
import streams.shared.Art
import streams.shared.Corner
import streams.shared.Muted
import streams.shared.PhoneBack as Back
import streams.shared.Plate
import streams.shared.decoration
import streams.shared.saysItsWords
import streams.shared.tall
import streams.shared.titleAddress
import streams.shared.wide

/** How a read of the notices went: still waiting, answered, refused, or never reached a server. */
private enum class Feed { WAITING, READ, REFUSED, OFFLINE }

/**
 * The notices (`Address.NOTIFICATIONS`): a line for each, newest first, with a dot while it is not
 * read. A tap marks it read and opens its title.
 */
@Composable
fun NotificationsScreen(shell: Shell, seen: Seen) {
    var items by remember { mutableStateOf<List<NoticeItem>>(emptyList()) }
    var cursor by remember { mutableStateOf<String?>(null) }
    var feed by remember { mutableStateOf(Feed.WAITING) }
    var loadingMore by remember { mutableStateOf(false) }

    fun load(from: String?) {
        if (from == null) feed = Feed.WAITING else loadingMore = true
        shell.ask(if (from == null) "/v1/notifications" else "/v1/notifications?cursor=$from") { status, body ->
            loadingMore = false
            val page = if (status in 200..299) readOrNull { Notifications.parseFrom(body) } else null
            if (page != null) {
                cursor = page.cursor.takeIf { page.hasMore && page.hasCursor() }
                items = if (from == null) page.itemsList else items + page.itemsList
            }
            if (from == null) {
                feed = when {
                    // Someone who may not read them has none.
                    page != null || status == 401 || status == 403 -> Feed.READ
                    status == 0 -> Feed.OFFLINE
                    else -> Feed.REFUSED
                }
            }
        }
    }
    LaunchedEffect(Unit) { load(null) }
    BackHandler { shell.back() }

    val list = rememberLazyListState()
    val atEnd by remember {
        derivedStateOf { cursor != null && !loadingMore && (list.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0) >= items.lastIndex }
    }
    LaunchedEffect(atEnd) { if (atEnd) cursor?.let(::load) }

    fun open(item: NoticeItem) {
        if (item.unread) {
            shell.send("POST", "/v1/notifications/read", NotificationRead.newBuilder().setUpTo(item.id).build().toByteArray()) { _, _ ->
                shell.refreshNotifications()
            }
            items = items.map { if (it.id == item.id) it.toBuilder().setUnread(false).build() else it }
        }
        shell.go(titleAddress(item.tile.title))
    }

    val rail = useNavigationRail()
    val page: @Composable (Modifier) -> Unit = { room ->
        Column(room.statusBarsPadding(), horizontalAlignment = Alignment.CenterHorizontally) {
            PageBar(seen.word("notifications.title"), seen.word("common.back"), { shell.back() })
            val whole = Modifier.weight(1f).navigationBarsPadding()
            when {
                items.isNotEmpty() -> LazyColumn(
                    Modifier.weight(1f).widthIn(max = 720.dp).fillMaxWidth(),
                    state = list,
                    contentPadding = PaddingValues(top = 4.dp, bottom = if (rail) 24.dp else PhoneTokens.BAR_ROOM),
                ) {
                    items(items, key = { it.id }) { NoticeLine(it, seen) { open(it) } }
                }
                feed == Feed.WAITING -> WaitingLines(seen.word("say.loading"))
                feed == Feed.READ -> PlainProblem(seen.word("notifications.empty"), whole, art = { BellArt() })
                else -> {
                    val offline = feed == Feed.OFFLINE
                    PlainProblem(
                        if (offline) seen.word("problem.offline") else seen.word("problem-failed"),
                        whole,
                        help = if (offline) seen.word("problem.offline.help") else "",
                        action = seen.word("problem.retry"),
                    ) { load(null) }
                }
            }
        }
    }
    val places = phoneBottomBar(shell, seen, activeScreen = "home")
    Box(Modifier.fillMaxSize().background(Back)) {
        if (rail) {
            Row(Modifier.fillMaxSize()) {
                NavigationRailBar(places)
                page(Modifier.weight(1f).fillMaxHeight().navigationBarsPadding())
            }
        } else {
            page(Modifier.fillMaxSize())
            Box(
                Modifier.align(Alignment.BottomCenter).fillMaxWidth().background(FootFade).navigationBarsPadding().padding(top = 16.dp, bottom = 9.dp)
                    .semantics { isTraversalGroup = true; traversalIndex = 1f },
                contentAlignment = Alignment.Center,
            ) { BottomBar(places) }
        }
    }
}

/** What each kind of notice is called. A kind this app does not know has no name to say. */
private fun kindKey(kind: NoticeKind): String? = when (kind) {
    NoticeKind.NOTICE_KIND_COMING -> "notification.coming"
    NoticeKind.NOTICE_KIND_REMINDER_LIVE -> "notification.reminder_live"
    NoticeKind.NOTICE_KIND_NEW_ARRIVAL -> "notification.new_arrival"
    NoticeKind.NOTICE_KIND_NEW_SEASON -> "notification.new_season"
    NoticeKind.NOTICE_KIND_NEW_EPISODE -> "notification.new_episode"
    else -> null
}

/** One notice: its dot, the title's wide picture, what happened in bold, to which title, and when. */
@Composable
private fun NoticeLine(item: NoticeItem, seen: Seen, go: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = go)
            // The dot is the one thing on the line a person listening cannot see at all, so it is
            // read as the line's state.
            .saysItsWords(if (item.unread) seen.word("say.unread") else "")
            .heightIn(min = 88.dp).padding(vertical = 11.dp),
    ) {
        Box(Modifier.size(19.dp, 62.dp).decoration(), contentAlignment = Alignment.Center) {
            if (item.unread) Box(Modifier.size(7.dp).background(Accent, CircleShape))
        }
        val thumbPx = with(androidx.compose.ui.platform.LocalDensity.current) { 110.dp.roundToPx() }
        Art(
            wide(item.tile.imagesList, thumbPx) ?: tall(item.tile.imagesList, thumbPx),
            Modifier.size(110.dp, 62.dp).clip(RoundedCornerShape(Corner.CARD.dp)).background(Plate),
            wide = 110.dp,
            high = 62.dp,
        )
        Column(Modifier.weight(1f).padding(start = 16.dp, end = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            kindKey(item.kind)?.let { Say(seen.word(it), 16, weight = FontWeight.Bold) }
            Say(item.tile.name, 16, ink = QuietInk, most = 2)
            val day = dayInFull(item.date.text, seen.language)
            if (day.isNotEmpty()) Say(day, 14, ink = Muted)
        }
    }
}

/** The lines before they arrive: flat plates at their own size, still. */
@Composable
private fun WaitingLines(says: String) {
    BoxWithConstraints(Modifier.fillMaxSize().clipToBounds().clearAndSetSemantics { contentDescription = says }) {
        val lines = (maxHeight / 87.dp).toInt() + 1
        Column(Modifier.padding(start = 12.dp, top = 10.dp), verticalArrangement = Arrangement.spacedBy(8.5.dp)) {
            repeat(lines) {
                Row(horizontalArrangement = Arrangement.spacedBy(9.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(140.dp, 79.dp).background(Plate, RoundedCornerShape(Corner.CARD.dp)))
                    Box(Modifier.size(130.dp, 16.dp).background(Plate, RoundedCornerShape(Corner.CARD.dp)))
                }
            }
        }
    }
}
