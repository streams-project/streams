package streams.phone.search

import streams.ports.text
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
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
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.v1.BadgeKind
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Suggestions
import contract.v1.Tile
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import streams.phone.BottomBar
import streams.phone.NavigationRailBar
import streams.phone.PhoneTokens
import streams.phone.TOP_BAR
import streams.phone.TileGap
import streams.phone.TileHigh
import streams.phone.TileWide
import streams.phone.WidthClass
import streams.phone.pageEdge
import streams.phone.phoneBottomBar
import streams.phone.searchColumns
import streams.phone.useNavigationRail
import streams.phone.widthClass
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Accent
import streams.shared.Art
import streams.shared.PhoneBack as Back
import streams.shared.BrandFont
import streams.shared.Corner
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.decoration
import streams.shared.fill
import streams.shared.isSeries
import streams.shared.read
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.tall
import streams.shared.titleAddress
import streams.shared.watchAddress
import streams.shared.wide

internal const val SUGGEST_DEBOUNCE_MS = 200L
private const val OFFERED_LIMIT = 24
private const val TILE_ASPECT = 119f / 166.6f

/** Reference pre-query recommended row: 140.5 x 79.2 dp 16:9 thumbnail, 87 dp pitch. */
private val PREQUERY_THUMB_WIDE = PhoneTokens.SEARCH_THUMB_WIDTH
private val PREQUERY_THUMB_HIGH = PhoneTokens.SEARCH_ROW_HEIGHT
private val PREQUERY_ROW_GAP = PhoneTokens.SEARCH_ROW_GAP

private val SearchFootFade = Brush.verticalGradient(
    0f to Color.Transparent,
    0.35f to Back.copy(alpha = 0.35f),
    0.75f to Back.copy(alpha = 0.88f),
    1f to Back,
)

/** Search state kept across title visits so Back returns to the query and results as left. */
@Stable
class SearchState {
    var text by mutableStateOf("")
    var offered by mutableStateOf<List<Tile>>(emptyList())
    var offeredTitle by mutableStateOf("")
    var offeredLoaded by mutableStateOf(false)
    var results by mutableStateOf<List<Tile>>(emptyList())
    var suggestions by mutableStateOf<List<String>>(emptyList())
    var suggestionsOpen by mutableStateOf(false)
    var searching by mutableStateOf(false)
    var searched by mutableStateOf(false)
    var suggestSeq by mutableIntStateOf(0)
        internal set
    internal var searchSeq by mutableIntStateOf(0)
    internal var submittedQuery by mutableStateOf<String?>(null)
    internal var initialSuggestStarted by mutableStateOf(false)

    fun nextSuggestSeq(): Int {
        suggestSeq += 1
        return suggestSeq
    }

    fun invalidateSuggestions() {
        suggestSeq += 1
    }

    fun dismissSuggestions() {
        suggestSeq += 1
        suggestionsOpen = false
    }

    fun landSuggestions(seq: Int, items: List<String>) {
        if (seq != suggestSeq) return
        val clean = items.filter { it.isNotBlank() }.distinct()
        suggestions = clean
        suggestionsOpen = clean.isNotEmpty()
    }

    internal fun nextSearchSeq(): Int {
        searchSeq += 1
        return searchSeq
    }

    internal fun invalidateSearch() {
        searchSeq += 1
    }
}

internal data class RecommendedOffer(
    val title: String,
    val tiles: List<Tile>,
)

internal fun recommendedOf(screen: Screen?): RecommendedOffer? {
    if (screen == null) return null
    val section = screen.sectionsList.firstOrNull { it.id == "recommended" && it.tilesList.isNotEmpty() }
        ?: screen.sectionsList.firstOrNull { it.tilesList.isNotEmpty() }
        ?: return null
    return RecommendedOffer(
        title = section.title.orEmpty(),
        tiles = section.tilesList.distinctBy { it.title }.take(OFFERED_LIMIT),
    )
}

internal fun recommendedOf(body: ByteArray): RecommendedOffer? =
    runCatching { recommendedOf(Screen.parseFrom(body)) }.getOrNull()

internal fun tilesOf(body: ByteArray, limit: Int): List<Tile> =
    runCatching {
        Screen.parseFrom(body).sectionsList
            .flatMap { it.tilesList.orEmpty() }
            .distinctBy { it.title }
            .take(limit)
    }.getOrDefault(emptyList())

internal fun suggestionsOf(body: ByteArray): List<String> =
    runCatching { Suggestions.parseFrom(body).itemsList }
        .getOrDefault(emptyList())

internal fun encodeQuery(raw: String): String =
    Uri.encode(raw) ?: buildString {
        for (byte in raw.toByteArray(Charsets.UTF_8)) {
            val b = byte.toInt() and 0xFF
            val safe = b in 'A'.code..'Z'.code ||
                b in 'a'.code..'z'.code ||
                b in '0'.code..'9'.code ||
                b == '-'.code ||
                b == '_'.code ||
                b == '.'.code ||
                b == '~'.code
            if (safe) {
                append(b.toChar())
            } else {
                append('%')
                append("0123456789ABCDEF"[b ushr 4])
                append("0123456789ABCDEF"[b and 0x0F])
            }
        }
    }

private suspend fun fetchSuggestions(shell: Shell, state: SearchState, encodedQuery: String) {
    val mine = state.nextSuggestSeq()
    val body = shell.read("/v1/search/suggest?q=$encodedQuery")
    val items = body?.let(::suggestionsOf).orEmpty()
    state.landSuggestions(mine, items)
}

private suspend fun fetchResults(shell: Shell, state: SearchState, encodedQuery: String) {
    val mine = state.nextSearchSeq()
    val body = shell.read("/v1/search?q=$encodedQuery")
    if (mine == state.searchSeq) {
        state.results = body?.let { tilesOf(it, Int.MAX_VALUE) }.orEmpty()
        state.searching = false
        state.searched = true
    }
}

/**
 * Phone and tablet search screen matching Netflix Android (`REF/05`):
 * - Single 52 dp top bar with back arrow, inline search field, and clear action.
 * - Pre-query recommendations fetched from `/v1/screens/search` (no Home fallback on 404),
 *   rendered on compact phones as 16:9 horizontal rows (140.5 x 79 dp thumb + title + round play)
 *   and on tablets as a responsive poster grid.
 * - Live `/v1/search/suggest` type-ahead chips, `/v1/search` poster grid, and top-aligned empty state.
 */
@Composable
fun SearchScreen(
    shell: Shell,
    seen: Seen,
    state: SearchState = remember { SearchState() },
) {
    val words = seen.words
    val scope = rememberCoroutineScope()
    val gridState = rememberLazyGridState()
    val listState = rememberLazyListState()
    val layoutDirection = LocalLayoutDirection.current
    val density = LocalDensity.current
    val compact = widthClass() == WidthClass.COMPACT
    val rail = useNavigationRail()
    val barItems = phoneBottomBar(shell, seen, activeScreen = "search")
    var footHigh by remember { mutableStateOf(0.dp) }

    BackHandler { shell.back() }

    LaunchedEffect(seen.screen) {
        val currentScreen = seen.screen
        if (currentScreen?.takeIf { it.hasName() }?.name == ScreenName.SCREEN_NAME_SEARCH) {
            val fromCore = recommendedOf(currentScreen)
            if (fromCore != null) {
                state.offered = fromCore.tiles
                state.offeredTitle = fromCore.title
                state.offeredLoaded = true
                return@LaunchedEffect
            }
        }
        if (state.offered.isEmpty() && !state.offeredLoaded) {
            val loaded = shell.read("/v1/screens/search")?.let(::recommendedOf)
            state.offeredLoaded = true
            if (loaded != null) {
                state.offered = loaded.tiles
                state.offeredTitle = loaded.title
            }
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            state.invalidateSuggestions()
            state.invalidateSearch()
        }
    }

    LaunchedEffect(state.text) {
        val current = state.text
        if (current == state.submittedQuery) return@LaunchedEffect
        state.submittedQuery = null
        val trimmed = current.trim()
        if (trimmed.isEmpty()) {
            state.results = emptyList()
            state.searching = false
            state.searched = false
            state.invalidateSearch()
            if (!state.initialSuggestStarted) {
                state.initialSuggestStarted = true
                fetchSuggestions(shell, state, "")
            } else {
                state.invalidateSuggestions()
                delay(SUGGEST_DEBOUNCE_MS)
                fetchSuggestions(shell, state, "")
            }
            return@LaunchedEffect
        }
        if (state.initialSuggestStarted) {
            state.invalidateSuggestions()
        } else {
            state.initialSuggestStarted = true
        }
        state.invalidateSearch()
        state.searching = true
        state.searched = false
        delay(SUGGEST_DEBOUNCE_MS)
        val query = encodeQuery(trimmed)
        coroutineScope {
            launch { fetchSuggestions(shell, state, query) }
            launch { fetchResults(shell, state, query) }
        }
    }

    fun submitQuery(chosen: String, updateField: Boolean) {
        state.dismissSuggestions()
        state.submittedQuery = chosen
        if (updateField) state.text = chosen
        val trimmed = chosen.trim()
        if (trimmed.isEmpty()) {
            state.invalidateSearch()
            state.results = emptyList()
            state.searching = false
            state.searched = false
            return
        }
        val query = encodeQuery(trimmed)
        val mine = state.nextSearchSeq()
        state.searching = true
        state.searched = false
        scope.launch {
            val body = shell.read("/v1/search?q=$query")
            if (mine == state.searchSeq) {
                state.results = body?.let { tilesOf(it, Int.MAX_VALUE) }.orEmpty()
                state.searching = false
                state.searched = true
            }
        }
    }

    val isBlank = state.text.isBlank()
    val shown = if (isBlank) state.offered else state.results
    val showSuggestions = state.suggestionsOpen && state.suggestions.isNotEmpty()
    val searchLabel = words["nav.search"].orEmpty()
    val edge = pageEdge().dp

    val searchBody: @Composable (Modifier) -> Unit = { areaModifier ->
        Column(
            areaModifier
                .statusBarsPadding()
                .then(if (rail) Modifier.navigationBarsPadding() else Modifier)
                .imePadding(),
        ) {
            // Single 52 dp Netflix Android search top bar: back arrow + inline search input + clear X.
            Row(
                Modifier
                    .fillMaxWidth()
                    .background(Plate)
                    .height(TOP_BAR.dp)
                    .padding(horizontal = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier
                        .size(48.dp)
                        .clickable { shell.back() }
                        .says(words["common.back"].orEmpty()),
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
                Icon(
                    painterResource(R.drawable.icon_search),
                    contentDescription = null,
                    modifier = Modifier
                        .padding(start = 2.dp, end = 10.dp)
                        .size(20.dp)
                        .decoration(),
                    tint = Muted,
                )
                Box(
                    Modifier.weight(1f),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    BasicTextField(
                        value = state.text,
                        onValueChange = { next ->
                            state.submittedQuery = null
                            state.text = next
                        },
                        modifier = Modifier
                            .fillMaxWidth()
                            .let {
                                if (searchLabel.isEmpty()) it else it.semantics { contentDescription = searchLabel }
                            },
                        textStyle = TextStyle(
                            color = Color.White,
                            fontSize = 16.sp,
                            fontFamily = BrandFont,
                        ),
                        singleLine = true,
                        cursorBrush = SolidColor(Color.White),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                        keyboardActions = KeyboardActions(onSearch = { submitQuery(state.text, updateField = false) }),
                    )
                    if (state.text.isEmpty()) {
                        Text(
                            text = searchLabel,
                            color = Muted,
                            fontSize = 16.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                if (state.text.isNotEmpty()) {
                    Box(
                        Modifier
                            .size(48.dp)
                            .clickable {
                                state.submittedQuery = null
                                state.text = ""
                                state.results = emptyList()
                                state.searching = false
                                state.searched = false
                                state.invalidateSearch()
                            }
                            .says(words["say.delete"].orEmpty()),
                        contentAlignment = Alignment.Center,
                    ) {
                        Canvas(Modifier.size(14.dp)) {
                            val stroke = 2.dp.toPx()
                            drawLine(
                                color = Color.White,
                                start = Offset(0f, 0f),
                                end = Offset(size.width, size.height),
                                strokeWidth = stroke,
                                cap = StrokeCap.Round,
                            )
                            drawLine(
                                color = Color.White,
                                start = Offset(0f, size.height),
                                end = Offset(size.width, 0f),
                                strokeWidth = stroke,
                                cap = StrokeCap.Round,
                            )
                        }
                    }
                }
            }
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(1.dp)
                    .background(Color.White.copy(alpha = 0.08f)),
            )

            if (showSuggestions) {
                val chipShape = RoundedCornerShape(Corner.CHIP.dp)
                LazyRow(
                    Modifier
                        .fillMaxWidth()
                        .padding(top = 12.dp),
                    contentPadding = PaddingValues(horizontal = edge),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(state.suggestions, key = { it }) { item ->
                        Box(
                            Modifier
                                .height(PhoneTokens.SEARCH_CHIP_HEIGHT)
                                .clip(chipShape)
                                .background(Color.White.copy(alpha = 0.08f))
                                .border(1.dp, Color.White.copy(alpha = 0.14f), chipShape)
                                .clickable { submitQuery(item, updateField = true) }
                                .saysItsWords()
                                .padding(horizontal = PhoneTokens.SEARCH_CHIP_PAD_X),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = item,
                                color = Color.White,
                                fontSize = PhoneTokens.SEARCH_CHIP_TEXT_SIZE,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    }
                }
            }

            if (isBlank && state.offered.isNotEmpty()) {
                val heading = state.offeredTitle.ifBlank { words["search.recommended"].orEmpty() }
                if (heading.isNotBlank()) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(
                                start = edge,
                                end = edge,
                                top = PhoneTokens.SEARCH_HEADING_TOP,
                                bottom = PhoneTokens.SEARCH_HEADING_BOTTOM,
                            )
                            .defaultMinSize(minHeight = PhoneTokens.SEARCH_HEADING_HEIGHT),
                        contentAlignment = Alignment.CenterStart,
                    ) {
                        Text(
                            text = heading,
                            color = Color.White,
                            fontSize = PhoneTokens.SEARCH_HEADING_SIZE,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            } else {
                Spacer(Modifier.height(8.dp))
            }

            val listBottom = if (rail) 24.dp else footHigh + 24.dp
            when {
                !isBlank && state.searching && state.results.isEmpty() -> {
                    val loadingWord = words["say.loading"].orEmpty()
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        CircularProgressIndicator(
                            color = Accent,
                            modifier = if (loadingWord.isEmpty()) Modifier else Modifier.semantics { contentDescription = loadingWord },
                        )
                    }
                }
                !isBlank && state.searched && !state.searching && state.results.isEmpty() -> {
                    // Top-aligned above the keyboard, matching Netflix Android empty search state.
                    val detailCopy = words["search.empty"].orEmpty().fill("query", state.text.trim())
                    Column(
                        Modifier
                            .fillMaxSize()
                            .widthIn(max = 560.dp)
                            .padding(horizontal = edge + 8.dp, vertical = 28.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Text(
                            text = words["error.not_found"].orEmpty(),
                            color = Color.White,
                            fontSize = 20.sp,
                            fontWeight = FontWeight.Bold,
                        )
                        if (detailCopy.isNotBlank()) {
                            Text(
                                text = detailCopy,
                                color = Muted,
                                fontSize = 15.sp,
                                lineHeight = 22.sp,
                            )
                        }
                    }
                }
                isBlank && compact && state.offered.isNotEmpty() -> {
                    // Netflix Android pre-query list: 16:9 140.5x79dp still + centered title + round play button.
                    LazyColumn(
                        state = listState,
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = edge, end = edge, bottom = listBottom),
                        verticalArrangement = Arrangement.spacedBy(PREQUERY_ROW_GAP),
                    ) {
                        items(state.offered, key = { it.title.text }) { tile ->
                            RecommendedSearchRow(
                                tile = tile,
                                words = words,
                                onOpen = { shell.go(titleAddress(tile.title)) },
                                onPlay = {
                                    shell.go(if (tile.isSeries()) titleAddress(tile.title) else watchAddress(tile.title))
                                },
                            )
                        }
                    }
                }
                else -> {
                    val columns = searchColumns()
                    LazyVerticalGrid(
                        columns = GridCells.Fixed(columns),
                        state = gridState,
                        contentPadding = PaddingValues(start = edge, end = edge, top = 6.dp, bottom = listBottom),
                        horizontalArrangement = Arrangement.spacedBy(TileGap),
                        verticalArrangement = Arrangement.spacedBy(TileGap),
                        modifier = Modifier.fillMaxSize(),
                    ) {
                        items(shown, key = { it.title.text }) { tile ->
                            Box(
                                Modifier
                                    .fillMaxWidth()
                                    .aspectRatio(TILE_ASPECT)
                                    .clip(RoundedCornerShape(Corner.CARD.dp))
                                    .background(Raised)
                                    .clickable { shell.go(titleAddress(tile.title)) }
                                    .says(tile.name),
                            ) {
                                Art(tall(tile.imagesList, with(LocalDensity.current) { TileWide.roundToPx() }), Modifier.fillMaxSize(), TileWide, TileHigh, fallbackTitle = tile.name)
                            }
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
                searchBody(Modifier.weight(1f).fillMaxHeight())
            }
        } else {
            searchBody(Modifier.fillMaxSize())
            Box(
                Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .onSizeChanged { footHigh = with(density) { it.height.toDp() } }
                    .background(SearchFootFade)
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
private fun RecommendedSearchRow(
    tile: Tile,
    words: Map<String, String>,
    onOpen: () -> Unit,
    onPlay: () -> Unit,
) {
    val thumbShape = RoundedCornerShape(Corner.CARD.dp)
    val playShape = RoundedCornerShape(Corner.BUTTON.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .height(PREQUERY_THUMB_HIGH),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier
                .weight(1f)
                .fillMaxHeight()
                .clip(thumbShape)
                .clickable(onClick = onOpen)
                .says(tile.name),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                Modifier
                    .size(PREQUERY_THUMB_WIDE, PREQUERY_THUMB_HIGH)
                    .clip(thumbShape)
                    .background(Raised),
            ) {
                Art(
                    wide(tile.imagesList, with(LocalDensity.current) { PREQUERY_THUMB_WIDE.roundToPx() }),
                    Modifier.fillMaxSize(),
                    PREQUERY_THUMB_WIDE,
                    PREQUERY_THUMB_HIGH,
                    fallbackTitle = tile.name,
                    fallbackTextSize = 12.sp,
                )
                val rank = tile.badgesList.orEmpty().firstOrNull { it.hasRank() }?.rank
                if (rank != null) {
                    val dir = if (LocalLayoutDirection.current == LayoutDirection.Rtl) TextDirection.Rtl else TextDirection.Ltr
                    Text(
                        words["badge.ranked"].orEmpty().fill("rank", rank),
                        Modifier
                            .align(Alignment.TopStart)
                            .padding(4.dp)
                            .background(Accent, RoundedCornerShape((Corner.CHIP / 3).dp))
                            .padding(horizontal = 5.dp, vertical = 1.dp),
                        color = Color.White,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                        style = LocalTextStyle.current.copy(textDirection = dir),
                    )
                } else if (tile.badgesList.orEmpty().any { it.kind == BadgeKind.BADGE_KIND_NEW }) {
                    Text(
                        words["badge.new"].orEmpty(),
                        Modifier
                            .align(Alignment.TopStart)
                            .padding(4.dp)
                            .background(Accent, RoundedCornerShape((Corner.CHIP / 3).dp))
                            .padding(horizontal = 5.dp, vertical = 1.dp),
                        color = Color.White,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }
            Spacer(Modifier.width(PhoneTokens.SEARCH_THUMB_GAP))
            Text(
                text = tile.name,
                color = Color.White,
                fontSize = 16.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f).padding(end = 6.dp),
            )
        }
        Box(
            Modifier
                .size(48.dp)
                .clip(playShape)
                .clickable(onClick = onPlay)
                .says(words["common.play"].orEmpty()),
            contentAlignment = Alignment.Center,
        ) {
            Box(
                Modifier
                    .size(34.dp)
                    .background(Color.Black.copy(alpha = 0.45f), playShape)
                    .border(1.5.dp, Color.White.copy(alpha = 0.85f), playShape),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    painterResource(R.drawable.icon_play),
                    contentDescription = null,
                    modifier = Modifier.size(16.dp),
                    tint = Color.White,
                )
            }
        }
    }
}
