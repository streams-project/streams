package streams.tv

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.viewinterop.AndroidView
import contract.Address
import contract.v1.More
import contract.v1.Section
import contract.v1.Tile
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.shared.ref
import streams.shared.rememberDetails
import streams.shared.tabAddress
import streams.shared.titleAddress
import streams.shared.watchAddress
import streams.tv.browse.BrowseView
import streams.tv.browse.Feed
import streams.tv.browse.Place

/** Where the viewer was on each page, for the run of the app; null outside Television. */
val LocalPages = staticCompositionLocalOf<HashMap<String, Any>?> { null }

/**
 * The rows a page has past its first answer. The server builds up to 50 rows and hands a screen 12
 * with a cursor to read the rest; until this, nothing outside `apps/web` followed that cursor and 38
 * built rows could not be reached from a television (notes/netflix-reference/00-gaps.md, gap 1).
 */
private class PageGrowth {
    /** The cursor the first answer came with. A fresh answer carries a new one and starts the page again. */
    var from: String? = null

    /** The next cursor to read, or nothing when the page has given everything it has. */
    var next by mutableStateOf<String?>(null)
    var busy = false
    var extra by mutableStateOf<List<Section>>(emptyList())

    /** Extra tiles fetched per section id when following a row's own cursor. */
    var rowExtra by mutableStateOf<Map<String, List<Tile>>>(emptyMap())
    val rowCursor = HashMap<String, String?>()
    val rowBusy = HashSet<String>()
}

/**
 * A page of rows.
 *
 * ## What is left in this file, and what moved
 * The page itself is `browse/BrowseView.java`: the layout, the key map, the focus memory, the
 * measured geometry, what a screen reader is handed and the drawing. What is left here is the data
 * seam -- reading the contract, which Java cannot (`browse/Reading.kt` says why, with the `javap`
 * output), and the two pieces of suspending work this page does.
 *
 * The screen is reached through one `AndroidView`. Note 210's "what is easier in Views" item 1
 * already names four such wrappers in this surface that exist only to hold a View which already is
 * one, and says they become `addView` in wave 3, when `app/Main.kt`'s `setContent` becomes
 * `setContentView` of the television root. This is the fifth, with the same stated end. Keeping it
 * for the length of wave 2 is the point of note 210's risk row for diverging surfaces: the APK
 * carries both toolkits and is installable and testable at every commit.
 *
 * ## The two effects, and why they did not move
 * `LaunchedEffect` is a coroutine with cancellation, and both of these need one. The paging read
 * (`:198-216` of the Compose original) is the one note 210 names as the dangerous one, because it
 * cancels and restarts when the focused row changes; the detail read goes through
 * `shared/Details.kt`'s `produceState`, which settles for 240 ms before asking so that holding an
 * arrow along a row does not ask for twenty titles. Rewriting either as explicit lifecycle code is
 * wave 3's work on the shell, where the activity's scope lives, and doing it here would mean this
 * package owning a cancellation model that no other screen has yet.
 *
 * What replaces recomposition in the meantime is one integer: the Java screen calls `moved()` when
 * the remote has gone somewhere, this reads it, and both effects re-key off what the page now holds.
 * That is the explicit redraw note 210 asks for, in the one direction Compose cannot be told about.
 */
@Composable
fun Browse(shell: Shell, seen: Seen) {
    // No answer in hand yet: the page waits with its destination lit, rather than drawing nothing.
    val data = seen.screen ?: return Waiting(shell, seen)
    val current = seen.route?.takeIf { it.hasScreen() }?.screen?.text ?: "home"
    // A page is drawn from what was kept and then from the fresh answer. The focus belongs to the page.
    // Each page keeps where the viewer was for the run of the app, so coming back from a title lands
    // on the tile that opened it, and keeps the rows it has already read past the first twelve.
    val memory = LocalPages.current ?: remember { HashMap() }
    val page = "${seen.active} $current ${seen.route?.genre.orEmpty()}"
    val growth = remember(current, seen.route?.genre) { memory.getOrPut("more $page") { PageGrowth() } as PageGrowth }
    // Which rows this page may draw, and whether the answer in hand is even its own: Games has no
    // rows yet, and the kept page behind it belongs to the tab before. Both answers are in Page.kt,
    // apart from the drawing, because `src/test/kotlin/streams/tv/PageTest.kt` checks them, and both
    // read `SectionKind`, which is one of the 184 getters Java cannot call.
    val asked = seen.route?.takeIf { it.hasScreen() }?.screen?.text
    val mine = answerIsThisPage(current, asked, data.name.text)
    val baseRows = remember(current, asked, data, growth.extra) {
        rowsOn(current, asked, data.name.text, data.sectionsList, growth.extra)
    }
    val rows = remember(baseRows, growth.rowExtra) {
        if (growth.rowExtra.isEmpty()) baseRows
        else baseRows.map { section ->
            val added = growth.rowExtra[section.id].orEmpty()
            if (added.isEmpty()) section
            else section.toBuilder().addAllTiles(added).build()
        }
    }
    val lead = remember(current, data) { heroOn(current, data.sectionsList) }
    val tabs = remember(seen.nav) { tabsOf(seen.nav) }
    val active = remember(tabs, current) { tabs.indexOfFirst { it.screen.text == current }.coerceAtLeast(0) }
    val person = remember(seen.profiles, seen.active) {
        seen.profiles.firstOrNull { it.id == seen.active } ?: seen.profiles.firstOrNull()
    }
    val store = rememberDetails()
    var menu by remember { mutableStateOf(false) }
    // Bumped by the Java screen when the remote has moved, so the two reads below follow it.
    var moved by remember { mutableIntStateOf(0) }
    val look = remember(shell) { FirstLook() }
    val pictures = remember(shell) { ShellArt(shell, look) }
    val looked = LocalLooked.current
    val context = LocalContext.current
    keptWords = seen.words

    val emptyKey = if (rows.isEmpty() && lead == null) {
        if (current == "games") "games.soon" else "mine.empty"
    } else {
        ""
    }
    val density = LocalDensity.current
    val tallPx = with(density) { 311.ref.roundToPx() }
    val widePx = with(density) { 904.ref.roundToPx() }
    val heroPx = with(density) { 1776.ref.roundToPx() }
    val feed = remember(tabs, active, person, seen.server, rows, lead, seen.words, emptyKey, seen.unreadNotifications, tallPx, widePx, heroPx) {
        feedOf(
            tabs, active, person, seen.server, rows, lead, seen.words, emptyKey,
            seen.unreadNotifications,
            tallWidthPx = tallPx,
            wideWidthPx = widePx,
            heroWidthPx = heroPx,
        )
    }
    val place = remember(current, seen.route?.genre) {
        memory.getOrPut(page) { Place(feed, active) } as Place
    }

    // `moved` is a key here and nothing else, and that is the whole of what replaces a
    // recomposition on this page: the Java screen bumps it when the remote has gone somewhere, this
    // reads it, and the detail read below follows the remote. Without `moved` as a key the page
    // would draw correctly and never read another title's details again -- the exact silent failure
    // note 210 names as the largest source of new defects, in the one place it can still happen.
    val onTile = remember(moved, place, rows, lead) {
        if (place.where() == Place.Where.ROW) {
            rows.getOrNull(place.row())?.tilesList.orEmpty().getOrNull(place.columnOf(place.row()))
        } else if (lead == null) {
            rows.getOrNull(0)?.tilesList.orEmpty().getOrNull(place.columnOf(0))
        } else {
            lead
        }
    }

    val screen = remember { mutableStateOf<BrowseView?>(null) }

    // A fresh answer is a fresh page: what was read past its first rows belongs to the answer it came from.
    val cursor = data.cursor.takeIf { data.hasCursor() }
    LaunchedEffect(cursor, mine) {
        if (!mine) return@LaunchedEffect
        if (growth.from != cursor) {
            growth.from = cursor
            growth.next = cursor
            growth.extra = emptyList()
            growth.busy = false
            growth.rowExtra = emptyMap()
            growth.rowCursor.clear()
            growth.rowBusy.clear()
        }
    }
    // The page reads its next rows as the focus comes within reach of the last one it holds. A remote
    // cannot flick past twelve rows, so the rows arrive before they are wanted rather than on a gesture.
    LaunchedEffect(place.wantsMore(), growth.extra.size, growth.next, mine) {
        if (!mine) return@LaunchedEffect
        val cursor = growth.next ?: return@LaunchedEffect
        // A page whose first answer carried no rows at all can only grow by asking; any other page
        // waits until the focus is within reach of the last row it already holds. That answer is
        // `Place.wantsMore`, which carries `REACH = 2` and its derivation.
        if (growth.busy || !place.wantsMore()) return@LaunchedEffect
        growth.busy = true
        try {
            val body = shell.read("/v1/more/$cursor") ?: return@LaunchedEffect
            val more = runCatching { More.parseFrom(body) }.getOrNull()
                ?: return@LaunchedEffect
            // An answer with no rows left is the end, whatever cursor came with it.
            growth.next = more.cursor.takeIf { more.hasCursor() && more.sectionsCount > 0 }
            growth.extra = growth.extra + more.sectionsList.filter { !it.tilesList.isNullOrEmpty() }
        } finally {
            growth.busy = false
        }
    }
    // Horizontal row pagination: follow a row's own cursor before the remote reaches its end.
    val activeRow = if (place.where() == Place.Where.ROW) rows.getOrNull(place.row()) else null
    val activeRowId = activeRow?.id.orEmpty()
    val wantsTiles = moved >= 0 && place.wantsMoreTiles()
    LaunchedEffect(wantsTiles, activeRowId, growth.rowExtra[activeRowId]?.size ?: 0, mine) {
        if (!mine || !wantsTiles || activeRow == null || activeRowId.isEmpty()) return@LaunchedEffect
        val nextCursor = if (growth.rowCursor.containsKey(activeRowId)) {
            growth.rowCursor[activeRowId]
        } else {
            activeRow.cursor.takeIf { activeRow.hasCursor() }
        } ?: return@LaunchedEffect
        if (!growth.rowBusy.add(activeRowId)) return@LaunchedEffect
        try {
            val body = shell.read("/v1/more/$nextCursor") ?: return@LaunchedEffect
            val more = runCatching { More.parseFrom(body) }.getOrNull() ?: return@LaunchedEffect
            growth.rowCursor[activeRowId] = more.cursor.takeIf { more.hasCursor() && more.tilesCount > 0 }
            if (more.tilesCount > 0) {
                val existing = growth.rowExtra[activeRowId].orEmpty()
                growth.rowExtra = growth.rowExtra + (activeRowId to (existing + more.tilesList))
            }
        } finally {
            growth.rowBusy.remove(activeRowId)
        }
    }

    LaunchedEffect(look, looked, mine) {
        if (!mine) return@LaunchedEffect
        look.settled.first { it }
        looked()
    }
    // The next press is read for once what is on screen is there, and dropped when the remote moves.
    LaunchedEffect(place, feed, moved, mine) {
        if (!mine) return@LaunchedEffect
        delay(REST_MS)
        look.settled.first { it }
        readAhead(shell, store, place, context)
    }

    val lastShown = remember { arrayOfNulls<Any>(4) }
    val askedHandler = remember(shell, current, rows, lead) {
        asking(shell, current, rows, lead, { menu = it }, { moved += 1 })
    }
    Box(Modifier.fillMaxSize()) {
        AndroidView(
            factory = { context -> BrowseView(context, pictures).also { screen.value = it } },
            modifier = Modifier.fillMaxSize(),
        ) { view ->
            view.mirror(seen.rtl)
            view.speak(seen.words)
            view.asks(askedHandler)
            // Only re-push feed/place into BrowseView when the data actually changed, never on a
            // D-pad `moved` tick that BrowseView already painted itself.
            if (lastShown[0] !== place || lastShown[1] !== feed || lastShown[2] != emptyKey || lastShown[3] != seen.rtl) {
                lastShown[0] = place
                lastShown[1] = feed
                lastShown[2] = emptyKey
                lastShown[3] = seen.rtl
                view.show(place, feed, emptyKey)
                if (mine) look.placed()
            }
            // The remote goes to the overlay and comes back, and the page keeps its place meanwhile.
            view.setLive(!menu)
        }
    }
    BrowseDetailReader(shell, store, onTile, lead, seen.words, screen.value, look)
    if (menu) ProfileMenu(shell, seen, person) { menu = false }
}

/** Keeps detail arrivals in a child scope so Browse itself never recomposes when a synopsis lands. */
@Composable
private fun BrowseDetailReader(
    shell: Shell,
    store: streams.shared.DetailStore,
    onTile: Tile?,
    lead: Tile?,
    words: Map<String, String>,
    view: BrowseView?,
    look: FirstLook,
) {
    if (onTile != null) {
        val detail by streams.shared.detailOf(shell, store, onTile.title)
        LaunchedEffect(detail, lead, words, view) {
            view?.told(storyOf(detail, lead, words))
            if (view != null && detail != null) look.told()
        }
    } else {
        LaunchedEffect(view) {
            view?.told(null)
            look.told()
        }
    }
}

/**
 * What the screen asks of the shell: where OK goes, and what Back does with nowhere left to go.
 *
 * The five branches are `Browse.kt:219-229`'s as it stood, and the address builders are
 * `shared/Addresses.kt`'s own -- `titleAddress`, `watchAddress` and `tabAddress` take contract value
 * types, so the tile is found again from its key here rather than the address being spelled out in
 * Java. One statement of how an address is built, which is what `check_patterns.py` protects.
 */
private fun asking(
    shell: Shell,
    current: String,
    rows: List<Section>,
    lead: Tile?,
    menu: (Boolean) -> Unit,
    onMoved: () -> Unit,
): BrowseView.Asked = object : BrowseView.Asked {
    override fun chose(what: Place.Chose, tab: Feed.Tab?, card: Feed.Card?) {
        when (what) {
            Place.Chose.MENU -> menu(true)
            Place.Chose.SEARCH -> shell.go(Address.SEARCH)
            // The bell at the end of the bar. The feed is a screen of this surface's own
            // (`notifications/NoticesPage.kt`), routed by `app/Television.kt` like search and
            // settings, so this is the same one line each of those is.
            Place.Chose.NOTIFICATIONS -> shell.go(Address.NOTIFICATIONS)
            Place.Chose.TAB -> tab?.let { shell.go(tabAddress(it.screen)) }
            Place.Chose.TITLE -> tileOf(rows, lead, card)?.let { shell.go(titleAddress(it.title)) }
            Place.Chose.WATCH -> tileOf(rows, lead, card)?.let { shell.go(watchAddress(it.title)) }
            Place.Chose.NOTHING -> Unit
        }
    }

    override fun leave() {
        // Back from the top of any page but Home goes Home, and on Home it stops here: the app stays
        // open. What is measured is the general fact - "Back never exits the app. Exit is a menu item"
        // (netflix-reference/tv/00-netflix-on-the-tv-measured.md, section 10 item 8, with note 184's
        // Exit Netflix line). The four BACK presses in raw/key-probes.csv were on the screen reached
        // after profile selection, not on Home; section 8 of that note says Home was never reached, so
        // nothing here is claimed about Back on Netflix's own Home. The way out is the Exit line at the
        // foot of the profile menu behind the face.
        // OWNER: 00-gaps.md gap 7 keeps "whether Back on Home should exit" as his decision, and this
        // branch also swallows Back on the kids home (Target.TARGET_KIDS_HOME leaves route.screen null, so
        // `current` falls back to "home"), which no capture covers. Left as it stands for him.
        if (current != "home") shell.go(Address.HOME)
    }

    override fun moved() = onMoved()
}

/** The tile a flat card came from, so an address is built from the contract's own key. */
private fun tileOf(rows: List<Section>, lead: Tile?, card: Feed.Card?): Tile? {
    val key = card?.key ?: return null
    rows.forEach { section ->
        section.tilesList.forEach { if (it.title.text == key) return it }
    }
    return lead?.takeIf { it.title.text == key }
}
