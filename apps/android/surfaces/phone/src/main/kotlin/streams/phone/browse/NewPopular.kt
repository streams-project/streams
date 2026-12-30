package streams.phone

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
import androidx.compose.foundation.layout.aspectRatio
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
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import contract.v1.BadgeKind
import contract.v1.ImageRole
import contract.v1.ScreenName
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.Tile
import kotlinx.coroutines.launch
import streams.phone.reminder.ReminderScheduler
import streams.ports.ActionCommand
import streams.ports.CommandList
import streams.ports.CommandRemind
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.shared.AgeInk
import streams.shared.AgeTicket
import streams.shared.Art
import streams.shared.Corner
import streams.shared.DetailStore
import streams.shared.Muted
import streams.shared.PhoneBack as Back
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.detailOf
import streams.shared.fill
import streams.shared.isSeries
import streams.shared.number
import streams.shared.rememberDetails
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.tall
import streams.shared.titleAddress
import streams.shared.wide

private val NewPopularFootFade = Brush.verticalGradient(
    0f to Color.Transparent,
    0.35f to Back.copy(alpha = 0.35f),
    0.75f to Back.copy(alpha = 0.88f),
    1f to Back,
)

/** Between two cards, and between a card and the name of the next section. */
private const val CARD_GAP = 17

/** A pill's height; its row is 52 with the room to press it. */
private const val PILL_HIGH = 36
private const val PILL_ROW = 52

/** A card's own margin, inside its edge. */
private const val CARD_PAD = 12
private const val CARD_BUTTON = 48

/** On a wide window that still shows one card a line, the card stops here. */
private const val CARD_WIDE = 640

/** One line of the page: the name of a section, or a card (two on a tablet). */
internal sealed interface NewLine {
    val section: Section

    data class Name(override val section: Section) : NewLine

    data class Cards(override val section: Section, val tiles: List<Tile>, val from: Int) : NewLine
}

/**
 * The page as one list, every section after the one before. The first has no name: its pill is lit
 * straight above it.
 */
internal fun newLines(sections: List<Section>, across: Int): List<NewLine> = sections.flatMapIndexed { index, section ->
    // One title twice in a section would be one key twice, which a lazy list refuses.
    val tiles = section.tilesList.distinctBy { it.title }
    val cards = tiles.chunked(across).mapIndexed { row, few -> NewLine.Cards(section, few, row * across) }
    if (index == 0) cards else listOf(NewLine.Name(section)) + cards
}

/**
 * Whose pill is lit: the section the topmost line in view belongs to. At the end of the list it is
 * the last one, which may be too short ever to reach the top.
 */
internal fun litSection(lines: List<NewLine>, top: Int, atEnd: Boolean): String? =
    (if (atEnd) lines.lastOrNull() else lines.getOrNull(top) ?: lines.firstOrNull())?.section?.id

/**
 * New & Popular (`ScreenName.SCREEN_NAME_NEW`): a pill for each of the server's sections over one
 * long list of wide cards. A tapped pill goes to its section, and the pill of the section in view is
 * lit (reference: pills 36 high, 8.5 apart; cards the page wide less 12 a side). Two cards a line on
 * a tablet.
 */
@Composable
fun NewPopularScreen(
    shell: Shell,
    seen: Seen,
) {
    val words = seen.words
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()
    val rail = useNavigationRail()
    val expanded = widthClass() == WidthClass.EXPANDED
    val edge = pageEdge().dp
    var footHigh by remember { mutableStateOf(0.dp) }

    val hasNewScreen = seen.screen?.takeIf { it.hasName() }?.name == ScreenName.SCREEN_NAME_NEW
    val stamp = pageStamp("new:${seen.active.orEmpty()}", seen.screen)
    val allSections = rememberPage(shell, seen.screen, stamp, listState)
    val lines = remember(allSections, hasNewScreen, expanded) {
        newLines(if (hasNewScreen) allSections.filter { it.tilesList.isNotEmpty() } else emptyList(), if (expanded) 2 else 1)
    }
    val sections = remember(lines) { lines.map { it.section }.distinctBy { it.id } }
    val store = rememberDetails()

    // A tapped pill stays lit until the viewer moves the list by hand: what passes by on the way to
    // its section lights nothing.
    var tapped by remember(stamp) { mutableStateOf<String?>(null) }
    var travelling by remember { mutableStateOf(false) }
    LaunchedEffect(listState, stamp) {
        snapshotFlow { listState.isScrollInProgress && !travelling }.collect { if (it) tapped = null }
    }
    val inView by remember(lines) {
        derivedStateOf {
            litSection(lines, listState.firstVisibleItemIndex, listState.canScrollBackward && !listState.canScrollForward)
        }
    }
    val lit = tapped ?: inView

    val pageTitle = seen.nav.firstOrNull { it.screen == ScreenName.SCREEN_NAME_NEW }
        ?.label?.takeIf { it.isNotBlank() }
        ?: words["nav.new"].orEmpty()

    BackHandler { shell.back() }

    val barItems = phoneBottomBar(shell, seen, activeScreen = "home")

    val pageContent: @Composable (Modifier) -> Unit = { areaModifier ->
        Column(
            areaModifier
                .statusBarsPadding()
                .then(if (rail) Modifier.navigationBarsPadding() else Modifier),
        ) {
            PageBar(pageTitle, words["common.back"].orEmpty(), { shell.back() })

            if (sections.isNotEmpty()) {
                SectionPills(sections, lit, edge) { section ->
                    tapped = section.id
                    scope.launch {
                        travelling = true
                        try {
                            listState.animateScrollToItem(lines.indexOfFirst { it.section.id == section.id }.coerceAtLeast(0))
                        } finally {
                            travelling = false
                        }
                    }
                }
            }

            val bottomRoom = if (rail) 32.dp else footHigh + 24.dp
            val room = PaddingValues(start = edge, end = edge, top = 8.dp, bottom = bottomRoom)

            when {
                !hasNewScreen -> NewPopularWaiting(room, Modifier.weight(1f).fillMaxWidth())
                lines.isEmpty() -> {
                    Box(
                        Modifier.weight(1f).fillMaxWidth().padding(horizontal = 24.dp, vertical = 48.dp),
                        contentAlignment = Alignment.TopCenter,
                    ) {
                        Text(
                            text = words["error.not_found"].orEmpty(),
                            color = Muted,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                }
                else -> {
                    LazyColumn(
                        state = listState,
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                        contentPadding = room,
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(CARD_GAP.dp),
                    ) {
                        newPopularLines(lines, expanded) { line, place -> NewPopularCard(shell, seen, line, place, store) }
                    }
                }
            }
        }
    }

    Box(Modifier.fillMaxSize().background(Back)) {
        if (rail) {
            Row(Modifier.fillMaxSize()) {
                NavigationRailBar(barItems)
                pageContent(Modifier.weight(1f).fillMaxHeight())
            }
        } else {
            pageContent(Modifier.fillMaxSize())
            Box(
                Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .onSizeChanged { footHigh = with(density) { it.height.toDp() } }
                    .background(NewPopularFootFade)
                    .navigationBarsPadding()
                    .padding(top = 16.dp, bottom = 9.dp)
                    .semantics { isTraversalGroup = true; traversalIndex = 1f },
                contentAlignment = Alignment.Center,
            ) {
                BottomBar(barItems)
            }
        }
    }
}

private fun LazyListScope.newPopularLines(
    lines: List<NewLine>,
    expanded: Boolean,
    card: @Composable (Tile, Int?) -> Unit,
) = items(
    lines,
    key = { line ->
        when (line) {
            is NewLine.Name -> line.section.id
            is NewLine.Cards -> line.section.id + "|" + line.tiles.joinToString(",") { it.title.text }
        }
    },
) { line ->
    val wide = Modifier.widthIn(max = if (expanded) Dp.Unspecified else CARD_WIDE.dp).fillMaxWidth()
    when (line) {
        is NewLine.Name -> Text(
            line.section.title.orEmpty(),
            wide.padding(top = 6.dp).semantics { heading() },
            color = Color.White,
            fontSize = 22.sp,
            fontWeight = FontWeight.Bold,
        )
        is NewLine.Cards -> Row(wide, horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.Top) {
            line.tiles.forEachIndexed { at, tile ->
                Box(Modifier.weight(1f)) { card(tile, placeOf(line, at)) }
            }
            if (expanded && line.tiles.size == 1) Spacer(Modifier.weight(1f))
        }
    }
}

/** A title's place in a chart: the server's, or where it stands. Null outside a chart. */
private fun placeOf(line: NewLine.Cards, at: Int): Int? {
    if (line.section.kind != SectionKind.SECTION_KIND_RANKED) return null
    return line.tiles[at].badgesList.firstOrNull { it.kind == BadgeKind.BADGE_KIND_RANKED && it.rank > 0 }?.rank ?: (line.from + at + 1)
}

/** The page's sections, each with its picture. The lit one is brought to the middle of its line. */
@Composable
private fun SectionPills(sections: List<Section>, lit: String?, edge: Dp, open: (Section) -> Unit) {
    val state = rememberLazyListState()
    val shape = RoundedCornerShape(Corner.BUTTON.dp)
    LaunchedEffect(lit, sections.size) {
        val at = sections.indexOfFirst { it.id == lit }
        if (at < 0) return@LaunchedEffect
        val info = state.layoutInfo
        val wide = info.visibleItemsInfo.firstOrNull { it.index == at }?.size ?: 0
        val room = info.viewportEndOffset - info.beforeContentPadding * 2
        state.animateScrollToItem(at, -((room - wide) / 2).coerceAtLeast(0))
    }
    LazyRow(
        modifier = Modifier.fillMaxWidth().heightIn(min = PILL_ROW.dp),
        state = state,
        contentPadding = PaddingValues(horizontal = edge),
        horizontalArrangement = Arrangement.spacedBy(8.5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        items(sections, key = { it.id }) { section ->
            val on = section.id == lit
            Row(
                Modifier
                    .heightIn(min = PILL_HIGH.dp)
                    .clip(shape)
                    .background(if (on) Color.White else Color.Transparent)
                    .border(1.dp, if (on) Color.Transparent else Color.White.copy(alpha = 0.4f), shape)
                    .clickable { open(section) }
                    .saysItsWords()
                    .semantics { selected = on }
                    .padding(horizontal = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                PillArtwork(PillArt.of(section), 21.dp)
                Text(
                    text = section.title.orEmpty(),
                    color = if (on) Back else Color.White,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    softWrap = false,
                )
            }
        }
    }
}

/**
 * One title of the page: its wide picture with its age, its name, the day it comes or its place
 * today, what it is about, and what can be done now. What can be done waits for the title's details,
 * its room kept: until they are here nobody knows whether it can be played yet.
 */
@Composable
private fun NewPopularCard(
    shell: Shell,
    seen: Seen,
    tile: Tile,
    place: Int?,
    store: DetailStore,
) {
    val words = seen.words
    val context = LocalContext.current
    val detail by detailOf(shell, store, tile.title)
    val cardShape = RoundedCornerShape(Corner.PANEL.dp)

    var savedOverride by remember(tile.title) { mutableStateOf<Boolean?>(null) }
    var remindOverride by remember(tile.title) { mutableStateOf<Boolean?>(null) }
    val inList = savedOverride ?: detail?.inList ?: false
    val reminded = remindOverride ?: detail?.reminderSet ?: false

    val availableFrom = detail?.takeIf { it.hasAvailableFrom() }?.availableFrom?.text
    val cardWidePx = with(LocalDensity.current) { minOf(640.dp, androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp.dp - pageEdge().dp * 2).roundToPx() }
    val artUrl = wide(tile.imagesList, cardWidePx) ?: tall(tile.imagesList, cardWidePx)
    val logoUrl = (detail?.imagesList ?: tile.imagesList)
        .firstOrNull { it.role == ImageRole.IMAGE_ROLE_LOGO }?.url?.takeIf { it.isNotBlank() }
    var logoFailed by remember(logoUrl) { mutableStateOf(false) }
    val ageMark = detail?.takeIf { it.hasAge() }?.age

    val release = formatGateDate(availableFrom, seen.language.ifEmpty { "en" })
    val line = when {
        availableFrom != null && release.isEmpty() -> null
        availableFrom != null -> words[if (tile.isSeries() && (detail?.seasonsCount ?: 0) > 1) "gate.seasons_coming" else "gate.coming"]
            ?.fill("date", release)
        place != null -> words[if (tile.isSeries()) "gate.ranked.series" else "gate.ranked.films"]?.fill("rank", number(place))
        else -> null
    }

    Column(
        Modifier
            .fillMaxWidth()
            .clip(cardShape)
            .background(Back)
            .border(1.dp, Color.White.copy(alpha = 0.28f), cardShape)
            .clickable { shell.go(titleAddress(tile.title)) }
            .says(tile.name),
    ) {
        Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f).background(Plate)) {
            Art(
                url = artUrl,
                modifier = Modifier.fillMaxSize(),
                fallbackTitle = tile.name,
                fallbackTextSize = 18.sp,
            )
            if (ageMark != null) {
                Box(Modifier.align(Alignment.TopEnd).padding(8.dp)) {
                    // A ticket is 1.7 of its letters high, so this one stands 18.
                    AgeTicket(ageMark.label, AgeInk.of(ageMark), 10.6.sp)
                }
            }
        }

        Column(
            Modifier.fillMaxWidth().padding(start = CARD_PAD.dp, end = CARD_PAD.dp, top = CARD_PAD.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (logoUrl != null && !logoFailed) {
                AsyncImage(
                    model = logoUrl,
                    contentDescription = null,
                    contentScale = ContentScale.Fit,
                    alignment = Alignment.CenterStart,
                    modifier = Modifier.widthIn(max = 200.dp).heightIn(max = 58.dp),
                    onError = { logoFailed = true },
                )
            } else {
                Text(
                    text = tile.name,
                    color = Color.White,
                    fontSize = 24.sp,
                    lineHeight = 28.sp,
                    fontWeight = FontWeight.ExtraBold,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            if (!line.isNullOrBlank()) {
                Text(text = line, color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.Bold)
            }

            detail?.overview?.takeIf { it.isNotBlank() }?.let { story ->
                Text(
                    text = story,
                    color = SecondInk,
                    fontSize = 16.sp,
                    lineHeight = 24.sp,
                    maxLines = 3,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            Row(
                Modifier.padding(top = 6.dp).heightIn(min = CARD_BUTTON.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (detail == null) return@Row
                if (availableFrom != null) {
                    CardButton(
                        if (reminded) R.drawable.icon_check else R.drawable.icon_bell,
                        words[if (reminded) "remind.set" else "remind.me"].orEmpty(),
                        light = !reminded,
                    ) {
                        val next = !reminded
                        remindOverride = next
                        shell.act(ActionCommand(CommandRemind(on = next, title = tile.title)))
                        if (next) {
                            ReminderScheduler.schedule(context, tile.title, tile.name, availableFrom)
                        } else {
                            ReminderScheduler.cancel(context, tile.title)
                        }
                    }
                } else {
                    CardButton(R.drawable.icon_play, words["common.play"].orEmpty(), light = true) { detail?.let { playTitle(shell, it) } }
                    CardButton(
                        if (inList) R.drawable.icon_check else R.drawable.icon_plus,
                        words[if (inList) "list.added" else "list.add"].orEmpty(),
                        light = false,
                    ) {
                        val next = !inList
                        savedOverride = next
                        shell.act(ActionCommand(CommandList(inList = next, title = tile.title)))
                    }
                }
            }
        }
    }
}

/** What can be done with a title: white for the first, the raised grey for the second. */
@Composable
private fun CardButton(icon: Int, word: String, light: Boolean, press: () -> Unit) {
    val ink = if (light) Back else Color.White
    Row(
        Modifier
            .heightIn(min = CARD_BUTTON.dp)
            .clip(RoundedCornerShape(Corner.BUTTON.dp))
            .background(if (light) Color.White else Raised)
            .clickable(onClick = press)
            .saysItsWords()
            .padding(horizontal = 17.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(painterResource(icon), contentDescription = null, modifier = Modifier.size(22.dp), tint = ink)
        Text(text = word, color = ink, fontSize = 16.sp, fontWeight = FontWeight.Bold, maxLines = 1)
    }
}

/** The cards before the page arrives. */
@Composable
private fun NewPopularWaiting(room: PaddingValues, modifier: Modifier = Modifier) {
    LazyColumn(
        modifier = modifier,
        contentPadding = room,
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(CARD_GAP.dp),
    ) {
        items(2, key = { "wait-$it" }) {
            Column(
                Modifier.widthIn(max = CARD_WIDE.dp).fillMaxWidth().clip(RoundedCornerShape(Corner.PANEL.dp)).background(Plate),
            ) {
                Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f))
                Spacer(Modifier.height(190.dp))
            }
        }
    }
}
