package streams.phone

import streams.phone.downloads.rememberSavedCount
import streams.ports.text
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import streams.ports.ActionCommand
import contract.Address
import streams.ports.CommandHide
import streams.ports.CommandList
import contract.v1.SectionKind
import contract.v1.Target
import contract.v1.Tile
import java.text.Collator
import java.util.Locale
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Back
import streams.shared.Corner
import streams.shared.R
import streams.shared.detailOf
import streams.shared.isSeries
import streams.shared.rememberDetails
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.tabAddress
import streams.shared.titleAddress
import streams.shared.watchAddress

/** Before the billboard's colours are read, the page wears our blue, darkened. */
private val FirstTint = Color(0xFF1A2A55)

/** The pages the chips offer, in the reference's order; the rest of the menu lives in the bar. */
private val ChipScreens = listOf("series", "films", "games", "new")

/** The page's foot behind the floating bar: clear above it, black under it. */
private val FootFade = Brush.verticalGradient(
    0f to Color.Transparent,
    0.35f to Back.copy(alpha = 0.35f),
    0.75f to Back.copy(alpha = 0.88f),
    1f to Back,
)

/**
 * The chip row's slide behind the top bar. It goes up with the page, as far as the page went, and
 * comes back as soon as the page is pulled down, wherever on the page that is. Let go part way, it
 * settles to whichever end is nearer, except at the very top of the page, where the chips are simply
 * the first thing on it and stay where the page left them.
 */
internal class ChipSlide(private val list: LazyListState, private val high: Float, private val scope: CoroutineScope) : NestedScrollConnection {
    private var slid by mutableFloatStateOf(0f)
    private var settling: Job? = null

    /** How far up the row is, from [high] negative to 0: never further than the page has moved. */
    fun up(): Float = maxOf(slid, -list.moved())

    /**
     * How much the row stands over the page, from 0 to 1: the page is clear of it at rest, and past
     * 24 dp of page under it the header stops being clear, as far as the row is out.
     */
    fun over(density: Density): Float {
        val under = (up() + list.moved()) / with(density) { 24.dp.toPx() }
        return (1f + up() / high) * under.coerceIn(0f, 1f)
    }

    override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
        if (consumed.y != 0f) {
            settling?.cancel()
            slid = (up() + consumed.y).coerceIn(-high, 0f)
        }
        return Offset.Zero
    }

    override suspend fun onPostFling(consumed: Velocity, available: Velocity): Velocity {
        val from = up()
        if (from > -high && from < 0f && list.moved() >= high) {
            settling?.cancel()
            settling = scope.launch {
                animate(from, if (from < -high / 2) -high else 0f, animationSpec = tween(220)) { value, _ -> slid = value }
            }
        }
        return Velocity.Zero
    }
}

/**
 * A main page (Home, Series, Films): the pinned header, the billboard, the rows, and the floating
 * bar, laid out and behaving as the reference's. The page behind the header takes the billboard's
 * colour at the top and turns black as it scrolls; the chips slide away while the page scrolls down
 * and come back as soon as it scrolls up.
 */
@Composable
fun Home(shell: Shell, seen: Seen, openDownloads: (() -> Unit)? = null) {
    val words = seen.words
    val activePerson = seen.profiles.firstOrNull { it.id == seen.active }
    val isKids = seen.route?.target == Target.TARGET_KIDS_HOME || activePerson?.kids == true
    val here = seen.route?.takeIf { it.hasScreen() }?.screen?.text ?: "home"
    val onHome = here == "home" || here == "kids"
    val pickedGenre = if (here == "genre") {
        seen.nav.firstOrNull { it.screen.text == "genre" && it.genre == seen.route?.genre }
    } else null
    // Ends on the brand, as the Apple surface does (`SurfacesPhone/browse/Home.swift:55`). Before
    // 2026-11-12 this ended on `words["app.title"].orEmpty()`, so a page the menu has no label for
    // and a language with no `app.title` drew a header with nothing in it. `app.title` is still not
    // in `strings/` and is still listed as a deliberate gap by `WordsTest.kt`; the brand is the
    // answer either way, and it is what a person would call this app out loud.
    val savedCount = rememberSavedCount(shell, seen)
    val title = pickedGenre?.label
        ?: seen.nav.firstOrNull { it.screen.text == here }?.label
        ?: words["app.title"]?.takeIf { it.isNotEmpty() }
        ?: seen.brand

    val screenKey = if (onHome) "home" else "$here:${seen.route?.genre.orEmpty()}"
    val scrollStates = remember { mutableMapOf<String, LazyListState>() }
    val list = scrollStates.getOrPut(screenKey) { LazyListState() }

    // The rows this page has, which is more than the answer carried: twelve arrive and the server
    // has built up to fifty, so the page reads the rest through the screen's own cursor as the
    // viewer travels down it. The same for a row's depth, which is held per page so a row keeps it.
    // One stamp for both halves of the reading, so a rebuilt answer resets the page's extra rows
    // and each row's depth together rather than leaving the depths pointing into the old answer.
    val stamp = pageStamp(screenKey, seen.screen)
    val sections = rememberPage(shell, seen.screen, stamp, list)
    val depth = rememberDepth(shell, stamp)
    val lead = sections.firstOrNull { it.kind == SectionKind.SECTION_KIND_HERO }?.tilesList?.firstOrNull()
    val rows = sections.filter { it.kind in RowKinds }

    // Whether what is on screen is this route's page. Until it is, the page draws the placeholder
    // rows the reference draws, and goes on drawing them: the reference puts nothing else in an
    // empty body, however long it stays empty (`netflix-reference/00-gaps.md:128-132`).
    val wanted = when (seen.route?.target) {
        Target.TARGET_HOME -> "home"
        Target.TARGET_KIDS_HOME -> "kids"
        else -> seen.route?.takeIf { it.hasScreen() }?.screen?.text
    }
    val hasScreen = seen.screen != null && (wanted == null || seen.screen?.name?.text == wanted)

    var tint by remember { mutableStateOf(FirstTint) }
    val shownTint by animateColorAsState(tint, tween(600), label = "tint")
    val density = LocalDensity.current
    val chipHigh = with(density) { CHIP_ROW.dp.toPx() }
    val scope = rememberCoroutineScope()
    val chipSlide = remember(list, chipHigh) { ChipSlide(list, chipHigh, scope) }
    val store = rememberDetails()
    val detail = lead?.let { detailOf(shell, store, it.title).value }
    var saved by remember(lead?.title) { mutableStateOf<Boolean?>(null) }
    val inList = saved ?: detail?.inList ?: false
    var categories by remember { mutableStateOf(false) }
    val top = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    // How much of the page's foot the floating bar covers, so the last row can be scrolled clear of it.
    var footHigh by remember { mutableStateOf(0.dp) }

    BackHandler(enabled = categories || !onHome) {
        if (categories) {
            categories = false
        } else {
            shell.back()
        }
    }

    fun open(tile: Tile) = shell.go(titleAddress(tile.title))

    val collator = remember(seen.language) {
        Collator.getInstance(Locale.forLanguageTag(seen.language.ifEmpty { "en" }))
    }
    val genres = remember(seen.nav, collator) {
        seen.nav.filter { it.screen.text == "genre" }
            .sortedWith { a, b -> collator.compare(a.label, b.label) }
    }

    val rail = useNavigationRail()
    val barItems = phoneBottomBar(shell, seen, activeScreen = if (onHome) "home" else here)

    val pageContent: @Composable (Modifier) -> Unit = { areaModifier ->
        Box(areaModifier.nestedScroll(chipSlide)) {
            // The billboard's colour behind the top of the page, held dark and fading to black, both
            // down the page and as the page scrolls past the billboard.
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(top + 640.dp)
                    .ambientWash({ shownTint }, list),
            )
            val headroom = PaddingValues(top = top + TOP_BAR.dp + CHIP_ROW.dp, bottom = footHigh + 24.dp)
            val gridCols = searchColumns()
            val gridEdge = pageEdge().dp
            if (!hasScreen && rows.isEmpty()) {
                WaitingRows(Modifier.padding(headroom))
            }
            LazyColumn(
                state = list,
                contentPadding = headroom,
            ) {
                if (lead != null) {
                    item(key = "billboard") {
                        Billboard(
                            lead,
                            words,
                            inList,
                            play = { shell.go(if (lead.isSeries()) titleAddress(lead.title) else watchAddress(lead.title)) },
                            list = {
                                saved = !inList
                                shell.act(ActionCommand(CommandList(inList = !inList, title = lead.title)))
                            },
                            open = { open(lead) },
                            tint = { tint = it },
                            age = detail?.takeIf { it.hasAge() }?.age,
                            overview = detail?.overview,
                        )
                    }
                    item(key = "billboard-gap") { Box(Modifier.height(16.dp)) }
                }
                val singleGrid = lead == null && rows.size == 1 && rows[0].kind == SectionKind.SECTION_KIND_GRID
                if (singleGrid) {
                    val gridSection = rows[0]
                    val gridTiles = depth.tiles(gridSection)
                    itemsIndexed(
                        gridTiles.chunked(gridCols),
                        key = { idx, rowTiles -> "grid-$idx-${rowTiles.firstOrNull()?.title?.text.orEmpty()}" },
                    ) { _, rowTiles ->
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .padding(horizontal = gridEdge, vertical = TileGap / 2),
                            horizontalArrangement = Arrangement.spacedBy(TileGap),
                        ) {
                            rowTiles.forEach { tile ->
                                Box(
                                    Modifier
                                        .weight(1f)
                                        .height(TileHigh)
                                        .clip(RoundedCornerShape(Corner.CARD.dp))
                                        .background(streams.shared.Raised)
                                        .clickable { open(tile) }
                                        .says(tile.name),
                                ) {
                                    streams.shared.Art(
                                        streams.shared.tall(tile.imagesList),
                                        Modifier.fillMaxSize(),
                                        TileWide,
                                        TileHigh,
                                        fallbackTitle = tile.name,
                                    )
                                }
                            }
                            repeat(gridCols - rowTiles.size) {
                                Box(Modifier.weight(1f))
                            }
                        }
                    }
                } else {
                    // The kind is the item's type, so the toolkit reuses a row of one kind for the next row
                    // of that kind instead of building a new one in the middle of a fling.
                    itemsIndexed(
                        rows,
                        key = { _, section -> section.id },
                        contentType = { _, section -> section.kind },
                    ) { _, section ->
                        SectionRow(
                            section = section,
                            words = words,
                            depth = depth,
                            open = ::open,
                            openInfo = { shell.go(titleAddress(it.title)) },
                            onRemove = { shell.act(ActionCommand(CommandHide(it.title))) },
                        )
                    }
                }
            }
            // The pinned header: clear over the colour at the top, darker as the billboard passes
            // under it, black once it has.
            Column(
                Modifier
                    .fillMaxWidth()
                    .drawBehind { drawRect(Back, alpha = headerBlack(list, chipSlide, this)) }
                    .statusBarsPadding()
                    // One stop of the page for a screen reader, and the first one.
                    //
                    // This header is drawn after the list on purpose, so that it draws over it. With
                    // no semantics of its own it was not a node at all: the page's name, the bell and
                    // the chip row were loose leaves sorted against the list's subtree by where each
                    // one sat, and they lost -- the list's box is the whole window and takes the top
                    // of the page with it. A reader began on the billboard and reached the chips at
                    // stop 18 of 30 with three rows in hand, behind several hundred on a page that has
                    // grown. Two phones with two vendors' screen readers never reached them at all
                    // (note 239).
                    //
                    // Both halves of this are load bearing and neither is enough on its own, which was
                    // established by deleting each one and watching `HomeReachTest` go red:
                    //
                    // `isTraversalGroup` makes the header one node instead of three loose leaves, so
                    // there is something for an order to be stated about and the block stays together.
                    // Without it the index has nothing to hold: 2 tests fail.
                    //
                    // `traversalIndex` states the order outright. Without it the order falls back to
                    // where the boxes are, and the toolkit compares left, then top, then bottom, then
                    // right: on a window with no status bar the header and the list tie at y = 0 and
                    // the header wins on `bottom` by luck, while on a phone the header's top is the
                    // status bar's height against the list's 0, the list wins on `top`, and nothing
                    // the page says is ever reached. That is a fix that passes its tests and does
                    // nothing on every real phone -- it was shipped once, in cebb0b3. 4 tests fail.
                    .semantics { isTraversalGroup = true; traversalIndex = -1f },
            ) {
                TopBar(
                    title,
                    back = if (onHome) null else ({ shell.back() }),
                    bell = if (isKids) null else ({ shell.go(Address.NOTIFICATIONS) }),
                    unreadCount = seen.unreadNotifications,
                    words = words,
                    downloads = openDownloads.takeIf { onHome },
                    savedCount = savedCount,
                )
                SlidesUp(chipSlide::up) {
                    ChipRow(chips(seen, onHome, here, pickedGenre?.label, { shell.go(tabAddress(it)) }) { categories = true })
                }
            }
        }
    }

    // The brand's own page colour, as every other page wears. The header and the billboard's colour
    // both fade to it, so nothing shows where one stops.
    Box(Modifier.fillMaxSize().background(Back)) {
        if (rail) {
            Row(Modifier.fillMaxSize()) {
                NavigationRailBar(barItems)
                pageContent(Modifier.weight(1f).fillMaxHeight())
            }
        } else {
            pageContent(Modifier.fillMaxSize())
            // The bar floats over the page, which runs on behind it to the foot of the screen and
            // darkens there, as the reference's does.
            Box(
                Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .onSizeChanged { footHigh = with(density) { it.height.toDp() } }
                    .background(FootFade)
                    .navigationBarsPadding()
                    .padding(top = 16.dp, bottom = 9.dp)
                    // Read after the page it floats over, whatever is behind it.
                    .semantics { isTraversalGroup = true; traversalIndex = 1f },
                contentAlignment = Alignment.Center,
            ) {
                BottomBar(barItems)
            }
        }

        // Categories full-screen overlay (replacing DropdownMenu):
        AnimatedVisibility(
            visible = categories,
            enter = fadeIn(tween(250)),
            exit = fadeOut(tween(200)),
        ) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Back.copy(alpha = 0.90f)),
            ) {
                LazyColumn(
                    Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(top = top + 40.dp, bottom = 120.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    items(genres, key = { it.id }) { item ->
                        val isChosen = here == "genre" && item.genre == seen.route?.genre
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .clickable {
                                    categories = false
                                    shell.go(Address.GENRE + item.genre.orEmpty())
                                }
                                .saysItsWords()
                                .padding(vertical = 12.dp, horizontal = 24.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = item.label,
                                color = if (isChosen) Color.White else Color(0xFFC0C0C0),
                                fontSize = 21.sp,
                                fontWeight = if (isChosen) FontWeight.Bold else FontWeight.Medium,
                                textAlign = TextAlign.Center,
                            )
                        }
                    }
                }
                // Round white/grey close button (X) at bottom center (56 dp round circle)
                Box(
                    Modifier
                        .align(Alignment.BottomCenter)
                        .navigationBarsPadding()
                        .padding(bottom = 24.dp)
                        .size(56.dp)
                        .clip(RoundedCornerShape(Corner.BUTTON.dp))
                        .background(Color.White)
                        .clickable { categories = false }
                        // The cross is two lines on a canvas: there is nothing here for a reader to
                        // gather, so this control is given words.
                        .says(words["say.close"].orEmpty()),
                    contentAlignment = Alignment.Center,
                ) {
                    Canvas(Modifier.size(20.dp)) {
                        val strokeWidth = 2.5f.dp.toPx()
                        drawLine(
                            color = Back,
                            start = Offset(0f, 0f),
                            end = Offset(size.width, size.height),
                            strokeWidth = strokeWidth,
                            cap = StrokeCap.Round,
                        )
                        drawLine(
                            color = Back,
                            start = Offset(0f, size.height),
                            end = Offset(size.width, 0f),
                            strokeWidth = strokeWidth,
                            cap = StrokeCap.Round,
                        )
                    }
                }
            }
        }
    }
}

/** The chips: on Home the pages the reference lists, on a page the Categories menu alone. */
private fun chips(
    seen: Seen,
    onHome: Boolean,
    here: String,
    pickedGenreLabel: String?,
    go: (String) -> Unit,
    openCategories: () -> Unit,
): List<Chip> {
    if (onHome) {
        val pages = ChipScreens.mapNotNull { screen ->
            seen.nav.firstOrNull { it.screen.text == screen }?.let { item ->
                Chip(item.label, chosen = false) { go(screen) }
            }
        }
        return pages + Chip(seen.words["nav.categories"].orEmpty(), chosen = false, drops = true, go = openCategories)
    }
    val label = pickedGenreLabel ?: seen.words["nav.categories"].orEmpty()
    return listOf(Chip(label, chosen = false, drops = true, go = openCategories))
}

/**
 * The bar, the same on every phone app: Home, Clips when the server's menu has it, Search, and the
 * personal tab. Downloads are an arrow in the header and a card in the personal tab, never a place here.
 */
internal fun phoneBottomBar(shell: Shell, seen: Seen, activeScreen: String): List<BarItem> = buildList {
    val home = seen.nav.firstOrNull { it.screen.text == "home" || it.screen.text == "kids" }
    val homeLabel = home?.label?.takeIf { it.isNotBlank() } ?: seen.words["nav.home"].orEmpty()
    add(BarItem(R.drawable.icon_home, homeLabel, activeScreen == "home") { shell.go(if (home?.screen?.text == "kids") Address.KIDS else Address.HOME) })
    seen.nav.firstOrNull { it.screen.text == "clips" }?.let { add(BarItem(R.drawable.icon_clips, it.label, activeScreen == "clips") { shell.go(Address.CLIPS) }) }
    add(BarItem(R.drawable.icon_search, seen.words["nav.search"].orEmpty(), activeScreen == "search") { shell.go(Address.SEARCH) })
    val person = seen.profiles.firstOrNull { it.id == seen.active } ?: seen.profiles.firstOrNull()
    seen.nav.firstOrNull { it.screen.text == "mine" }?.let {
        add(BarItem(R.drawable.icon_user, it.label, activeScreen == "mine", face = person, server = seen.server) { shell.go(Address.MINE) })
    }
}
