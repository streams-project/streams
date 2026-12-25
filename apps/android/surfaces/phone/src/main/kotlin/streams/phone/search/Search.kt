package streams.phone.search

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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.Screen
import contract.Suggestions
import contract.Tile
import contract.contractJson
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import streams.phone.RowStart
import streams.phone.TOP_BAR
import streams.phone.TileGap
import streams.phone.TileHigh
import streams.phone.TileWide
import streams.phone.pageEdge
import streams.phone.searchColumns
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Accent
import streams.shared.Art
import streams.shared.Back
import streams.shared.BrandFont
import streams.shared.Corner
import streams.shared.Muted
import streams.shared.R
import streams.shared.Raised
import streams.shared.decoration
import streams.shared.read
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.tall
import streams.shared.titleAddress

internal const val SUGGEST_DEBOUNCE_MS = 200L
private const val OFFERED = 12
private const val TILE_ASPECT = 119f / 166.6f

/** Search state kept across title visits so Back returns to the query and results as left. */
@Stable
class SearchState {
    var text by mutableStateOf("")
    var offered by mutableStateOf<List<Tile>>(emptyList())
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

internal fun tilesOf(text: String, limit: Int): List<Tile> =
    runCatching {
        contractJson.decodeFromString(Screen.serializer(), text).sections
            .flatMap { it.tiles.orEmpty() }
            .distinctBy { it.title }
            .take(limit)
    }.getOrDefault(emptyList())

internal fun suggestionsOf(text: String): List<String> =
    runCatching { contractJson.decodeFromString(Suggestions.serializer(), text).items }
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

/** Phone search screen with live `/v1/search/suggest` type-ahead, `/v1/search` grid, and home fallback. */
@Composable
fun SearchScreen(
    shell: Shell,
    seen: Seen,
    state: SearchState = remember { SearchState() },
) {
    val words = seen.words
    val scope = rememberCoroutineScope()
    val gridState = rememberLazyGridState()
    val layoutDirection = LocalLayoutDirection.current

    BackHandler { shell.back() }

    LaunchedEffect(Unit) {
        if (state.offered.isEmpty()) {
            state.offered = shell.read("/v1/screens/home")?.let { tilesOf(it, OFFERED) }.orEmpty()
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

    Column(
        Modifier
            .fillMaxSize()
            .background(Back)
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding(),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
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
                    modifier = Modifier
                        .size(24.dp)
                        .graphicsLayer {
                            if (layoutDirection == LayoutDirection.Rtl) scaleX = -1f
                        },
                    tint = Color.White,
                )
            }
            Spacer(Modifier.width(8.dp))
            Text(
                text = searchLabel,
                color = Color.White,
                fontSize = 22.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
        }

        val edge = pageEdge().dp
        val fieldShape = RoundedCornerShape(Corner.FIELD.dp)
        Row(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = edge)
                .height(48.dp)
                .clip(fieldShape)
                .background(Raised)
                .border(1.dp, Color.White.copy(alpha = 0.14f), fieldShape)
                .padding(start = 12.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painterResource(R.drawable.icon_search),
                contentDescription = null,
                modifier = Modifier.size(20.dp).decoration(),
                tint = Muted,
            )
            Spacer(Modifier.width(10.dp))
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
                            color = Muted,
                            start = Offset(0f, 0f),
                            end = Offset(size.width, size.height),
                            strokeWidth = stroke,
                            cap = StrokeCap.Round,
                        )
                        drawLine(
                            color = Muted,
                            start = Offset(0f, size.height),
                            end = Offset(size.width, 0f),
                            strokeWidth = stroke,
                            cap = StrokeCap.Round,
                        )
                    }
                }
            }
        }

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
                            .defaultMinSize(minHeight = 40.dp)
                            .clip(chipShape)
                            .background(Color.White.copy(alpha = 0.10f))
                            .border(1.dp, Color.White.copy(alpha = 0.16f), chipShape)
                            .clickable { submitQuery(item, updateField = true) }
                            .saysItsWords()
                            .padding(horizontal = 14.dp, vertical = 8.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = item,
                            color = Color.White,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            softWrap = false,
                        )
                    }
                }
            }
        }

        if (isBlank && state.offered.isNotEmpty()) {
            Text(
                text = words["search.recommended"].orEmpty(),
                color = Color.White,
                fontSize = 18.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(start = edge, end = edge, top = 16.dp, bottom = 8.dp),
            )
        } else {
            Spacer(Modifier.height(8.dp))
        }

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
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Icon(
                            painterResource(R.drawable.icon_search),
                            contentDescription = null,
                            modifier = Modifier.size(44.dp).decoration(),
                            tint = Muted,
                        )
                        Spacer(Modifier.height(12.dp))
                        Text(
                            text = words["error.not_found"].orEmpty(),
                            color = Muted,
                            fontSize = 16.sp,
                        )
                    }
                }
            }
            else -> {
                val columns = searchColumns()
                LazyVerticalGrid(
                    columns = GridCells.Fixed(columns),
                    state = gridState,
                    contentPadding = PaddingValues(horizontal = edge, vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(TileGap),
                    verticalArrangement = Arrangement.spacedBy(TileGap),
                    modifier = Modifier.fillMaxSize(),
                ) {
                    items(shown, key = { it.title.value }) { tile ->
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .aspectRatio(TILE_ASPECT)
                                .clip(RoundedCornerShape(Corner.CARD.dp))
                                .background(Raised)
                                .clickable { shell.go(titleAddress(tile.title)) }
                                .says(tile.name),
                        ) {
                            Art(tall(tile.images), Modifier.fillMaxSize(), TileWide, TileHigh)
                        }
                    }
                }
            }
        }
    }
}
