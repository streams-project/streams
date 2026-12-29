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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import contract.v1.BadgeKind
import contract.v1.ImageRole
import contract.v1.ScreenName
import contract.v1.Tile
import kotlinx.coroutines.launch
import streams.phone.profiles.formatGateDate
import streams.phone.reminder.ReminderScheduler
import streams.ports.ActionCommand
import streams.ports.CommandList
import streams.ports.CommandRemind
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.shared.Accent
import streams.shared.AgeInk
import streams.shared.AgeTicket
import streams.shared.Art
import streams.shared.Back
import streams.shared.Corner
import streams.shared.DetailStore
import streams.shared.Muted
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
import streams.shared.watchAddress
import streams.shared.wide

private val NewPopularFootFade = Brush.verticalGradient(
    0f to Color.Transparent,
    0.35f to Back.copy(alpha = 0.35f),
    0.75f to Back.copy(alpha = 0.88f),
    1f to Back,
)

private val CardArtFade = Brush.verticalGradient(
    0.55f to Color.Transparent,
    1f to Plate,
)

private val TagColor = Color(0xFFD4D4D1)

/**
 * New & Popular (`ScreenName.SCREEN_NAME_NEW`): matches Netflix Android's New & Hot editorial feed.
 * Displays a solid top bar, horizontal full-pill section filter chips built strictly from the
 * server's sections, and vertical bordered 16:9 editorial cards (2-column grid on expanded tablets)
 * with logo/title, coming date, tags, synopsis, and Remind Me / Play + My List actions.
 */
@Composable
fun NewPopularScreen(
    shell: Shell,
    seen: Seen,
    openDownloads: (() -> Unit)? = null,
) {
    val words = seen.words
    val layoutDirection = LocalLayoutDirection.current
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
    val depth = rememberDepth(shell, stamp)
    val sections = remember(allSections, hasNewScreen) {
        if (hasNewScreen) allSections.filter { it.tilesList.isNotEmpty() } else emptyList()
    }

    var selectedSectionId by remember(stamp) { mutableStateOf<String?>(null) }
    val activeSection = sections.firstOrNull { it.id == selectedSectionId } ?: sections.firstOrNull()
    val activeTiles = activeSection?.let { depth.tiles(it) }.orEmpty()
    val store = rememberDetails()

    val pageTitle = seen.nav.firstOrNull { it.screen == ScreenName.SCREEN_NAME_NEW }
        ?.label?.takeIf { it.isNotBlank() }
        ?: words["nav.new"].orEmpty()

    BackHandler { shell.back() }

    val barItems = phoneBottomBar(shell, seen, activeScreen = "home", openDownloads = openDownloads)

    val pageContent: @Composable (Modifier) -> Unit = { areaModifier ->
        Column(
            areaModifier
                .statusBarsPadding()
                .then(if (rail) Modifier.navigationBarsPadding() else Modifier),
        ) {
            // Solid Back top bar (52 dp): RTL-mirrored back arrow + page title.
            Row(
                Modifier
                    .fillMaxWidth()
                    .height(TOP_BAR.dp)
                    .padding(horizontal = 4.dp)
                    .semantics { isTraversalGroup = true; traversalIndex = -1f },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier
                        .size(48.dp)
                        .clip(RoundedCornerShape(Corner.BUTTON.dp))
                        .clickable { shell.back() }
                        .says(words["common.back"].orEmpty()),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painterResource(R.drawable.icon_back),
                        contentDescription = null,
                        modifier = Modifier
                            .size(24.dp)
                            .graphicsLayer { if (layoutDirection == LayoutDirection.Rtl) scaleX = -1f },
                        tint = Color.White,
                    )
                }
                Text(
                    text = pageTitle,
                    modifier = Modifier.weight(1f).padding(end = 16.dp),
                    color = Color.White,
                    fontSize = 22.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            // Sticky horizontal section filter chips derived directly from server sections.
            if (sections.isNotEmpty()) {
                val pillShape = RoundedCornerShape(Corner.BUTTON.dp)
                LazyRow(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
                    contentPadding = PaddingValues(horizontal = edge),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    items(sections, key = { it.id }) { section ->
                        val chosen = section.id == activeSection?.id
                        Box(
                            Modifier
                                .height(36.dp)
                                .clip(pillShape)
                                .background(if (chosen) Color.White else Color.Transparent)
                                .border(
                                    1.dp,
                                    if (chosen) Color.Transparent else Color.White.copy(alpha = 0.35f),
                                    pillShape,
                                )
                                .clickable {
                                    selectedSectionId = section.id
                                    scope.launch { listState.scrollToItem(0) }
                                }
                                .saysItsWords()
                                .padding(horizontal = 16.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = section.title.orEmpty(),
                                color = if (chosen) Color.Black else Color.White,
                                fontSize = 14.sp,
                                fontWeight = if (chosen) FontWeight.Bold else FontWeight.SemiBold,
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    }
                }
            }

            val bottomRoom = if (rail) 32.dp else footHigh + 24.dp

            when {
                !hasNewScreen -> {
                    NewPopularWaiting(
                        edge = edge,
                        bottomPad = bottomRoom,
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                    )
                }
                activeTiles.isEmpty() -> {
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
                expanded -> {
                    val pairs = activeTiles.chunked(2)
                    LazyColumn(
                        state = listState,
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                        contentPadding = PaddingValues(start = edge, end = edge, top = 8.dp, bottom = bottomRoom),
                        verticalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        items(pairs, key = { pair -> pair.joinToString(",") { it.title.text } }) { pair ->
                            Row(
                                Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(16.dp),
                                verticalAlignment = Alignment.Top,
                            ) {
                                pair.forEach { tile ->
                                    Box(Modifier.weight(1f)) {
                                        NewPopularCard(shell = shell, seen = seen, tile = tile, store = store)
                                    }
                                }
                                if (pair.size == 1) {
                                    Spacer(Modifier.weight(1f))
                                }
                            }
                        }
                    }
                }
                else -> {
                    LazyColumn(
                        state = listState,
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                        contentPadding = PaddingValues(start = edge, end = edge, top = 8.dp, bottom = bottomRoom),
                        verticalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        items(activeTiles, key = { "${activeSection?.id}:${it.title.text}" }) { tile ->
                            NewPopularCard(shell = shell, seen = seen, tile = tile, store = store)
                        }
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

@Composable
private fun NewPopularCard(
    shell: Shell,
    seen: Seen,
    tile: Tile,
    store: DetailStore,
) {
    val words = seen.words
    val context = LocalContext.current
    val detail by detailOf(shell, store, tile.title)
    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    val buttonShape = RoundedCornerShape(Corner.BUTTON.dp)

    var savedOverride by remember(tile.title) { mutableStateOf<Boolean?>(null) }
    var remindOverride by remember(tile.title) { mutableStateOf<Boolean?>(null) }
    val inList = savedOverride ?: detail?.inList ?: false
    val reminded = remindOverride ?: detail?.reminderSet ?: false

    val availableFrom = detail?.takeIf { it.hasAvailableFrom() }?.availableFrom?.text?.takeIf { it.isNotBlank() }
    val isUpcoming = availableFrom != null
    val artUrl = wide(tile.imagesList) ?: tall(tile.imagesList)
    val logoUrl = (detail?.imagesList ?: tile.imagesList)
        .firstOrNull { it.role == ImageRole.IMAGE_ROLE_LOGO }?.url?.takeIf { it.isNotBlank() }
    var logoFailed by remember(logoUrl) { mutableStateOf(false) }

    val badge = tile.badgesList.firstOrNull {
        it.kind == BadgeKind.BADGE_KIND_RANKED ||
            it.kind == BadgeKind.BADGE_KIND_NEW
    }
    val ageMark = detail?.takeIf { it.hasAge() }?.age
    val tags = detail?.genresList?.takeIf { it.isNotEmpty() } ?: tile.tagsList

    Column(
        Modifier
            .fillMaxWidth()
            .clip(cardShape)
            .background(Plate)
            .border(1.dp, Color.White.copy(alpha = 0.14f), cardShape)
            .clickable { shell.go(titleAddress(tile.title)) }
            .says(tile.name),
    ) {
        // 16:9 artwork with optional badge (top-start) and AgeTicket (top-end).
        Box(
            Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 9f)
                .background(Raised),
        ) {
            Art(
                url = artUrl,
                modifier = Modifier.fillMaxSize(),
                fallbackTitle = tile.name,
                fallbackTextSize = 18.sp,
            )
            Box(Modifier.fillMaxSize().background(CardArtFade))

            if (badge != null) {
                val badgeText = when (badge.kind) {
                    BadgeKind.BADGE_KIND_RANKED -> if (badge.rank > 0) {
                        words["badge.ranked"].orEmpty().fill("rank", number(badge.rank))
                    } else ""
                    BadgeKind.BADGE_KIND_NEW -> words["badge.new"].orEmpty()
                    else -> ""
                }
                if (badgeText.isNotEmpty()) {
                    Box(
                        Modifier
                            .align(Alignment.TopStart)
                            .padding(10.dp)
                            .clip(RoundedCornerShape((Corner.CHIP / 3).dp))
                            .background(Accent)
                            .padding(horizontal = 8.dp, vertical = 3.dp),
                    ) {
                        Text(
                            text = badgeText,
                            color = Color.White,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.ExtraBold,
                            maxLines = 1,
                        )
                    }
                }
            }

            if (ageMark != null) {
                Box(Modifier.align(Alignment.TopEnd).padding(10.dp)) {
                    AgeTicket(ageMark.label, AgeInk.of(ageMark), 12.sp)
                }
            }
        }

        // Card editorial body: logo/name, coming date, tags, synopsis, and action buttons.
        Column(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (logoUrl != null && !logoFailed) {
                AsyncImage(
                    model = logoUrl,
                    contentDescription = null,
                    contentScale = ContentScale.Fit,
                    alignment = Alignment.CenterStart,
                    modifier = Modifier.widthIn(max = 220.dp).heightIn(max = 52.dp),
                    onError = { logoFailed = true },
                )
            } else {
                Text(
                    text = tile.name,
                    color = Color.White,
                    fontSize = 22.sp,
                    lineHeight = 26.sp,
                    fontWeight = FontWeight.ExtraBold,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            if (availableFrom != null) {
                val formattedDate = formatGateDate(availableFrom, seen.language.ifEmpty { "en" })
                val comingText = words["gate.coming"].orEmpty().fill("date", formattedDate)
                if (comingText.isNotBlank()) {
                    Text(
                        text = comingText,
                        color = Color.White,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            if (tags.isNotEmpty()) {
                val kind = words[if (tile.isSeries()) "title.kind.series" else "title.kind.film"].orEmpty()
                val line = (listOfNotNull(kind.takeIf { it.isNotBlank() }) + tags.take(4)).joinToString("  •  ")
                Text(
                    text = line,
                    color = TagColor,
                    fontSize = 13.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            val overview = detail?.overview?.takeIf { it.isNotBlank() }
            if (overview != null) {
                Text(
                    text = overview,
                    color = Color.White.copy(alpha = 0.78f),
                    fontSize = 14.sp,
                    lineHeight = 20.sp,
                    maxLines = 3,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            Spacer(Modifier.height(2.dp))

            Row(
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (isUpcoming) {
                    Row(
                        Modifier
                            .height(42.dp)
                            .clip(buttonShape)
                            .background(if (reminded) Raised else Color.White)
                            .clickable {
                                val next = !reminded
                                remindOverride = next
                                shell.act(ActionCommand(CommandRemind(on = next, title = tile.title)))
                                if (next) {
                                    ReminderScheduler.schedule(context, tile.title, tile.name, availableFrom)
                                } else {
                                    ReminderScheduler.cancel(context, tile.title)
                                }
                            }
                            .saysItsWords()
                            .padding(horizontal = 18.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            painterResource(if (reminded) R.drawable.icon_check else R.drawable.icon_bell),
                            contentDescription = null,
                            modifier = Modifier.size(18.dp),
                            tint = if (reminded) Color.White else Color.Black,
                        )
                        Text(
                            text = words[if (reminded) "remind.set" else "remind.me"].orEmpty(),
                            color = if (reminded) Color.White else Color.Black,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                        )
                    }
                } else {
                    Row(
                        Modifier
                            .height(42.dp)
                            .clip(buttonShape)
                            .background(Color.White)
                            .clickable {
                                shell.go(if (tile.isSeries()) titleAddress(tile.title) else watchAddress(tile.title))
                            }
                            .saysItsWords()
                            .padding(horizontal = 20.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Icon(
                            painterResource(R.drawable.icon_play),
                            contentDescription = null,
                            modifier = Modifier.size(18.dp),
                            tint = Color.Black,
                        )
                        Text(
                            text = words["common.play"].orEmpty(),
                            color = Color.Black,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                        )
                    }
                    Row(
                        Modifier
                            .height(42.dp)
                            .clip(buttonShape)
                            .background(Raised)
                            .clickable {
                                val next = !inList
                                savedOverride = next
                                shell.act(ActionCommand(CommandList(inList = next, title = tile.title)))
                            }
                            .saysItsWords()
                            .padding(horizontal = 16.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Icon(
                            painterResource(if (inList) R.drawable.icon_check else R.drawable.icon_plus),
                            contentDescription = null,
                            modifier = Modifier.size(18.dp),
                            tint = Color.White,
                        )
                        Text(
                            text = words[if (inList) "list.added" else "list.add"].orEmpty(),
                            color = Color.White,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun NewPopularWaiting(
    edge: androidx.compose.ui.unit.Dp,
    bottomPad: androidx.compose.ui.unit.Dp,
    modifier: Modifier = Modifier,
) {
    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    val pillShape = RoundedCornerShape(Corner.BUTTON.dp)
    LazyColumn(
        modifier = modifier,
        contentPadding = PaddingValues(start = edge, end = edge, top = 8.dp, bottom = bottomPad),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        items(2) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(cardShape)
                    .background(Plate)
                    .border(1.dp, Color.White.copy(alpha = 0.08f), cardShape),
            ) {
                Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f).background(Raised))
                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Box(Modifier.fillMaxWidth(0.55f).height(24.dp).clip(cardShape).background(Raised))
                    Box(Modifier.fillMaxWidth().height(14.dp).clip(cardShape).background(Raised))
                    Box(Modifier.fillMaxWidth(0.82f).height(14.dp).clip(cardShape).background(Raised))
                    Box(Modifier.width(120.dp).height(40.dp).clip(pillShape).background(Raised))
                }
            }
        }
    }
}
