package streams.tv

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.DontMemoize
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import contract.Address
import contract.v1.Screen
import contract.v1.Suggestions
import contract.v1.Tile
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.shared.Back
import streams.shared.Muted
import streams.shared.R
import streams.shared.fill
import streams.shared.number
import streams.shared.ref
import streams.shared.refType
import streams.shared.titleAddress

private const val SETTLE_MS = 350L
private const val OFFERED = 24
private const val GENRES = 6

internal enum class Zone { TOP, LETTERS, GENRES, SUGGESTIONS, RESULTS }

/** What a search holds. It outlives the page, so Back from a title finds it as it was left. */
@Stable
class SearchState {
    var text by mutableStateOf("")
    var offered by mutableStateOf(emptyList<Tile>())
    var results by mutableStateOf(emptyList<Tile>())
    var suggestions by mutableStateOf(emptyList<String>())
    var suggestionsOpen by mutableStateOf(false)
    var suggestion by mutableIntStateOf(0)
    var suggestGeneration by mutableIntStateOf(0)
        internal set
    internal var searchGeneration by mutableIntStateOf(0)
    internal var submittedQuery by mutableStateOf<String?>(null)
    internal var searchedFor by mutableStateOf<String?>(null)
    internal var initialSuggestStarted by mutableStateOf(false)
    internal var zone by mutableStateOf(Zone.LETTERS)
    var place by mutableStateOf(LetterPlace())
    var tab by mutableIntStateOf(SEARCH_TAB)
    var genre by mutableIntStateOf(0)
    var result by mutableIntStateOf(0)
    /** True while the keyboard shows English letters in place of the profile language's own. */
    var english by mutableStateOf(false)
    /** True while the keyboard shows digits in place of letters. */
    var digits by mutableStateOf(false)

    fun nextSuggestGeneration(): Int {
        suggestGeneration += 1
        return suggestGeneration
    }

    fun invalidateSuggestions() {
        suggestGeneration += 1
    }

    fun dismissSuggestions() {
        suggestGeneration += 1
        suggestionsOpen = false
        suggestion = 0
        if (zone == Zone.SUGGESTIONS) zone = Zone.LETTERS
    }

    fun landSuggestions(generation: Int, items: List<String>) {
        if (generation != suggestGeneration) return
        val clean = items.filter { it.isNotBlank() }
        suggestions = clean
        suggestionsOpen = clean.isNotEmpty()
        suggestion = 0
        if (clean.isEmpty() && zone == Zone.SUGGESTIONS) {
            zone = Zone.LETTERS
        }
    }

    internal fun nextSearchGeneration(): Int {
        searchGeneration += 1
        return searchGeneration
    }
}

private fun tilesOf(text: ByteArray, limit: Int): List<Tile> =
    runCatching {
        Screen.parseFrom(text).sectionsList
            .flatMap { it.tilesList }
            .distinctBy { it.title }
            .take(limit)
    }.getOrDefault(emptyList())

internal fun suggestionsOf(text: ByteArray): List<String> =
    runCatching { Suggestions.parseFrom(text).itemsList }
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

/** What is typed and found lasts for the run of the app, and is only for who typed it. */
@Composable
internal fun rememberSearch(active: String?): SearchState = remember(active) { SearchState() }

private suspend fun fetchSuggestions(shell: Shell, state: SearchState, encodedQuery: String) {
    val mine = state.nextSuggestGeneration()
    val body = shell.read("/v1/search/suggest?q=$encodedQuery")
    val items = body?.let(::suggestionsOf).orEmpty()
    state.landSuggestions(mine, items)
}

/** Search: letters and genres on the left, type-ahead suggestions and posters on the right. */
@Composable
fun Search(shell: Shell, seen: Seen, state: SearchState) {
    val tabs = tabsOf(seen.nav)
    val genres = seen.nav.filter { it.screen.text == "genre" }.take(GENRES)
    val person = seen.profiles.firstOrNull { it.id == seen.active } ?: seen.profiles.firstOrNull()
    // The profile language's letters (search.letters), when it has its own; the globe switches to English.
    val own = seen.words["search.letters"]?.filter { !it.isWhitespace() && it != '\u200F' }.orEmpty()
    val hasOwn = own.isNotEmpty() && own != ENGLISH_LETTERS
    val english = !hasOwn || state.english
    val alphabet = if (english) ENGLISH_LETTERS else own
    // English letters and digits in a right to left screen fill their lines from the left.
    val keys = LetterKeys(
        letters = if (state.digits) DIGIT_KEYS else alphabet,
        globe = hasOwn,
        mirrored = (english || state.digits) && seen.rtl,
        switchWord = if (state.digits) alphabet.take(3) else number("123"),
    )
    val scope = rememberCoroutineScope()
    val suggestionList = rememberLazyListState()
    var menu by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        if (state.offered.isEmpty()) {
            val recommended = shell.read("/v1/screens/search")?.let { tilesOf(it, OFFERED) }.orEmpty()
            state.offered = if (recommended.isNotEmpty()) {
                recommended
            } else {
                shell.read("/v1/screens/home")?.let { tilesOf(it, OFFERED) }.orEmpty()
            }
        }
    }
    DisposableEffect(Unit) {
        onDispose { state.invalidateSuggestions() }
    }
    LaunchedEffect(state.text) {
        val current = state.text
        if (current == state.submittedQuery) return@LaunchedEffect
        state.submittedQuery = null
        val trimmed = current.trim()
        if (trimmed.isEmpty()) {
            state.results = emptyList()
            state.searchedFor = null
            state.result = 0
            if (!state.initialSuggestStarted) {
                state.initialSuggestStarted = true
                fetchSuggestions(shell, state, "")
            } else {
                state.invalidateSuggestions()
                delay(SETTLE_MS)
                fetchSuggestions(shell, state, "")
            }
            return@LaunchedEffect
        }
        if (state.initialSuggestStarted) {
            state.invalidateSuggestions()
        } else {
            state.initialSuggestStarted = true
        }
        delay(SETTLE_MS)
        val query = encodeQuery(trimmed)
        coroutineScope {
            launch { fetchSuggestions(shell, state, query) }
            launch {
                val searchGen = state.nextSearchGeneration()
                val tiles = shell.read("/v1/search?q=$query")?.let { tilesOf(it, Int.MAX_VALUE) }.orEmpty()
                if (searchGen == state.searchGeneration) {
                    state.results = tiles
                    state.searchedFor = trimmed
                    state.result = 0
                }
            }
        }
    }

    val showSuggestions = state.suggestionsOpen && state.suggestions.isNotEmpty()
    val shown = if (state.text.isBlank()) state.offered else state.results
    val showEmpty = state.text.isNotBlank() && state.searchedFor == state.text.trim() && state.results.isEmpty()

    LaunchedEffect(state.zone, state.suggestion, showSuggestions) {
        if (state.zone == Zone.SUGGESTIONS && showSuggestions && state.suggestion in state.suggestions.indices) {
            suggestionList.animateScrollToItem(state.suggestion)
        }
    }

    fun activateSuggestion(chosen: String) {
        state.dismissSuggestions()
        state.submittedQuery = chosen
        state.text = chosen
        val searchGen = state.nextSearchGeneration()
        scope.launch {
            val trimmed = chosen.trim()
            val query = encodeQuery(trimmed)
            val found = if (query.isEmpty()) {
                emptyList()
            } else {
                shell.read("/v1/search?q=$query")?.let { tilesOf(it, Int.MAX_VALUE) }.orEmpty()
            }
            if (searchGen == state.searchGeneration) {
                state.results = found
                state.searchedFor = trimmed.ifEmpty { null }
                state.result = 0
                if (found.isNotEmpty() && state.zone == Zone.LETTERS) {
                    state.zone = Zone.RESULTS
                }
            }
        }
    }

    fun press(word: Word): Boolean {
        when (state.zone) {
            Zone.TOP -> when (word) {
                Word.LEFT -> when {
                    state.tab == SEARCH_TAB -> state.tab = WHO_TAB
                    state.tab == 0 -> state.tab = SEARCH_TAB
                    state.tab > 0 -> state.tab -= 1
                }
                Word.RIGHT -> when {
                    state.tab == WHO_TAB -> state.tab = SEARCH_TAB
                    state.tab == SEARCH_TAB && tabs.isNotEmpty() -> state.tab = 0
                    state.tab >= 0 && state.tab < tabs.lastIndex -> state.tab += 1
                }
                Word.DOWN -> state.zone = Zone.LETTERS
                Word.OK -> when (state.tab) {
                    WHO_TAB -> menu = true
                    SEARCH_TAB -> state.zone = Zone.LETTERS
                    else -> tabs.getOrNull(state.tab)?.let { shell.go(Address.of(it.screen.text)) }
                }
                // From the bar Back returns to the letters first; from the letters it leaves.
                Word.BACK -> {
                    state.tab = SEARCH_TAB
                    state.zone = Zone.LETTERS
                }
                Word.UP -> Unit
            }
            Zone.LETTERS -> when (word) {
                Word.OK -> when (state.place.top(keys)) {
                    TopKey.GLOBE -> {
                        state.english = !state.english
                        state.digits = false
                    }
                    TopKey.DIGITS -> state.digits = !state.digits
                    else -> {
                        val nextText = state.place.press(state.text, keys)
                        if (nextText != state.text) {
                            state.submittedQuery = null
                            state.text = nextText
                        }
                    }
                }
                Word.BACK -> shell.back()
                else -> {
                    val next = state.place.move(word, keys)
                    when {
                        next != null -> state.place = next
                        word == Word.UP -> state.zone = Zone.TOP
                        word == Word.DOWN && genres.isNotEmpty() -> state.zone = Zone.GENRES
                        word == Word.RIGHT && showSuggestions && (state.place.line <= 1 || shown.isEmpty()) -> {
                            state.suggestion = state.suggestion.coerceIn(0, state.suggestions.lastIndex)
                            state.zone = Zone.SUGGESTIONS
                        }
                        word == Word.RIGHT && shown.isNotEmpty() -> state.zone = Zone.RESULTS
                        word == Word.RIGHT && showSuggestions -> {
                            state.suggestion = state.suggestion.coerceIn(0, state.suggestions.lastIndex)
                            state.zone = Zone.SUGGESTIONS
                        }
                    }
                }
            }
            Zone.GENRES -> when (word) {
                Word.UP -> if (state.genre > 0) state.genre -= 1 else state.zone = Zone.LETTERS
                Word.DOWN -> if (state.genre < genres.lastIndex) state.genre += 1
                Word.RIGHT -> when {
                    shown.isNotEmpty() -> state.zone = Zone.RESULTS
                    showSuggestions -> {
                        state.suggestion = state.suggestion.coerceIn(0, state.suggestions.lastIndex)
                        state.zone = Zone.SUGGESTIONS
                    }
                }
                Word.OK -> genres.getOrNull(state.genre)?.genre?.let { shell.go(Address.GENRE + it) }
                Word.BACK -> shell.back()
                Word.LEFT -> Unit
            }
            Zone.SUGGESTIONS -> when (word) {
                Word.LEFT -> if (state.suggestion > 0) state.suggestion -= 1 else state.zone = Zone.LETTERS
                Word.RIGHT -> if (state.suggestion < state.suggestions.lastIndex) state.suggestion += 1
                Word.UP -> state.zone = Zone.TOP
                Word.DOWN -> if (shown.isNotEmpty()) state.zone = Zone.RESULTS
                Word.OK -> state.suggestions.getOrNull(state.suggestion)?.let(::activateSuggestion)
                Word.BACK -> state.dismissSuggestions()
            }
            Zone.RESULTS -> when {
                word == Word.OK -> shown.getOrNull(state.result)?.let { shell.go(titleAddress(it.title)) }
                word == Word.BACK -> state.zone = Zone.LETTERS
                word == Word.LEFT && state.result % POSTERS_ACROSS == 0 -> state.zone = Zone.LETTERS
                word == Word.UP && state.result < POSTERS_ACROSS && showSuggestions -> {
                    state.suggestion = state.suggestion.coerceIn(0, state.suggestions.lastIndex)
                    state.zone = Zone.SUGGESTIONS
                }
                word == Word.UP && state.result < POSTERS_ACROSS -> state.zone = Zone.TOP
                else -> state.result = gridMove(state.result, word, shown.lastIndex)
            }
        }
        return true
    }

    BackHandler { press(Word.BACK) }

    val here = when (state.zone) {
        Zone.TOP -> when (state.tab) {
            SEARCH_TAB -> seen.words["nav.search"]
            WHO_TAB -> person?.name
            else -> tabs.getOrNull(state.tab)?.label
        }
        Zone.LETTERS -> when (state.place.top(keys)) {
            TopKey.SPACE -> seen.words["say.space"]
            TopKey.DELETE -> seen.words["say.delete"]
            TopKey.GLOBE -> seen.words["say.letters"]
            TopKey.DIGITS -> keys.switchWord
            null -> keys.at(state.place.line, state.place.column)?.let { number(it) }
        }
        Zone.GENRES -> genres.getOrNull(state.genre)?.label
        Zone.SUGGESTIONS -> state.suggestions.getOrNull(state.suggestion)
        Zone.RESULTS -> shown.getOrNull(state.result)?.name
    }

    Box(Modifier.fillMaxSize().background(Back).remote(here.orEmpty(), @DontMemoize { press(it) })) {
        if (shown.isNotEmpty()) {
            PosterGrid(
                shown,
                if (state.zone == Zone.RESULTS) state.result else -1,
                566,
                if (showSuggestions) 288 else 232,
                words = seen.words,
            )
        } else if (showEmpty) {
            Text(
                seen.words["search.empty"].orEmpty().fill("query", state.text.trim()),
                Modifier.offset(566.ref, (if (showSuggestions) 304 else 248).ref).width(1200.ref),
                color = Muted,
                fontSize = 30.refType,
                lineHeight = 44.refType,
            )
        }
        TopBar(tabs, SEARCH_TAB, if (state.zone == Zone.TOP) state.tab else -1, person, seen.server, seen.words)
        LetterGrid(if (state.zone == Zone.LETTERS) state.place else null, keys, Modifier.offset(PAGE_EDGE.ref, 160.ref))
        Menu(
            genres.map { MenuLine(it.label) },
            if (state.zone == Zone.GENRES) state.genre else -1,
            // The genres sit under the grid, however many lines its letters take.
            Modifier.offset((PAGE_EDGE - MENU_WORDS).ref, (160 + keys.high + 14).ref),
            width = 440,
        )
        if (state.text.isNotBlank()) {
            Row(
                Modifier.offset(566.ref, 150.ref).width(1280.ref),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(16.ref),
            ) {
                Icon(
                    painterResource(R.drawable.icon_search),
                    null,
                    Modifier.size(34.ref),
                    tint = Color.White.copy(alpha = 0.85f),
                )
                Text(
                    state.text,
                    fontSize = 40.refType,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        } else {
            Text(
                seen.words["search.recommended"].orEmpty(),
                Modifier.offset(566.ref, 150.ref).width(1280.ref),
                fontSize = 40.refType,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (showSuggestions) {
            LazyRow(
                state = suggestionList,
                modifier = Modifier.offset(566.ref, 212.ref).width(1280.ref),
                horizontalArrangement = Arrangement.spacedBy(12.ref),
            ) {
                itemsIndexed(state.suggestions, key = { index, item -> "$index:$item" }) { index, item ->
                    val on = state.zone == Zone.SUGGESTIONS && index == state.suggestion
                    Box(
                        Modifier
                            .height(54.ref)
                            .background(if (on) Color.White else Color.White.copy(alpha = 0.16f), CircleShape)
                            .padding(horizontal = 24.ref)
                            .saysItsWords(on)
                            .semantics {
                                onClick {
                                    activateSuggestion(item)
                                    true
                                }
                            }
                            .pointerInput(item) {
                                detectTapGestures { activateSuggestion(item) }
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            item,
                            color = if (on) Back else Color.White,
                            fontSize = 26.refType,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }
    if (menu) ProfileMenu(shell, seen, person) { menu = false }
}
