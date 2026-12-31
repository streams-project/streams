package streams.tv

import streams.shared.Art
import streams.shared.wide
import streams.shared.isSeries
import streams.shared.fill
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableIntState
import androidx.compose.runtime.DontMemoize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import coil3.compose.AsyncImage
import streams.ports.ActionCommand
import streams.ports.CommandHide
import contract.Address
import streams.ports.CommandList
import streams.ports.CommandRate
import contract.v1.ImageRole
import contract.v1.Rating
import contract.v1.Season
import contract.v1.TitleDetail
import kotlinx.coroutines.launch
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.shared.Back
import streams.shared.Muted
import streams.shared.R
import streams.shared.ref
import streams.shared.refType

// The words' side is the page's own colour and stays dense past where the longest line ends, so a bright
// picture does not show through them.
private val Side = arrayOf(0f to Back.copy(alpha = 0.96f), 0.52f to Back.copy(alpha = 0.77f), 1f to Back.copy(alpha = 0.25f))
private val Foot = Brush.verticalGradient(0.42f to Color.Transparent, 0.92f to Back)

private enum class Part { REACTIONS, MENU }
internal enum class Page { TITLE, EPISODES, MORE, REMIND }
private enum class Row { PLAY, EPISODES, MORE, LIST, REMOVE, REMIND }

/** Focus state kept across Watch / More Like This round-trips for a title. */
internal class TitleMemory {
    var page by mutableStateOf(Page.TITLE)
    val line = mutableIntStateOf(0)
    var seasonNumber: Long? = null
    var episodeCard: Int = 0
    var episodePlaced: Boolean = false
    var moreAt: Int = 0
}

private fun TitleDetail.isSeries() = title.text.startsWith("tv:")

private fun TitleDetail.path() = title.text.replace(':', '/')

/**
 * The artwork and its shades, behind a title's pages. Decoration: the title is named, described and
 * listed on top of it, so a screen reader that announced the picture as well would say it twice.
 */
@Composable
fun TitleBackdrop(data: TitleDetail) {
    val widePx = with(androidx.compose.ui.platform.LocalDensity.current) { 1920.ref.roundToPx() }
    Art(wide(data.imagesList, widePx), Modifier.fillMaxSize().decoration(), 1920.ref, 1080.ref)
    TitleShade()
}

/** The shade over the picture: from the side the words start at, and up from the foot. */
@Composable
internal fun TitleShade() {
    Box(Modifier.fillMaxSize().background(fromStart(*Side)).decoration())
    Box(Modifier.fillMaxSize().background(Foot).decoration())
}

/** One title: its facts, three ratings, and a menu of what to do next. */
/** The first line of the page says what pressing it will do. */
private fun playWord(data: TitleDetail, words: Map<String, String>): String {
    val resume = data.resume.takeIf { data.hasResume() }
    val episode = resume?.takeIf { it.hasEpisode() }?.episode
    val word = when {
        !data.isSeries() && resume != null -> words["title.resume"]
        !data.isSeries() -> words["common.play"]
        episode != null && resume.positionS > 0 -> words["title.continue_episode"]
        else -> words["title.play_episode"]
    }
    return word.orEmpty().fill("n", episode?.episode ?: 1)
}

@Composable
fun TitlePage(shell: Shell, seen: Seen) {
    val data = seen.detail?.takeIf { it.title == seen.route?.title }
    if (data == null) {
        BackHandler { shell.back() }
        Box(Modifier.fillMaxSize().background(Back))
        return
    }
    // Keep the page, menu line and sub-screen focus across Watch round-trips for this profile and title.
    val pages = LocalPages.current
    val memoryKey = "${seen.active} title ${data.title.text}"
    val memory = remember(memoryKey) {
        pages?.getOrPut(memoryKey) { TitleMemory() } as? TitleMemory ?: TitleMemory()
    }
    // The reminder the viewer last set here, so the line that opens the panel and the panel itself
    // say the same thing between an answer and the next one. The shape `saved` already has on this
    // page for `in_list`, which is the same kind of thing: a change the viewer made, drawn before
    // the server has been told.
    var reminded by remember(data.title, data.reminderSet) { mutableStateOf(data.reminderSet == true) }
    when (memory.page) {
        Page.EPISODES -> Episodes(shell, seen, data, memory) { memory.page = Page.TITLE }
        Page.MORE -> MoreLike(shell, seen, data, memory) { memory.page = Page.TITLE }
        Page.REMIND -> ReminderPage(shell, seen, data, reminded, { reminded = it }) { memory.page = Page.TITLE }
        Page.TITLE -> Summary(shell, seen, data, memory.line, reminded) { memory.page = it }
    }
}

@Composable
private fun Summary(
    shell: Shell,
    seen: Seen,
    data: TitleDetail,
    line: MutableIntState,
    reminded: Boolean,
    open: (Page) -> Unit,
) {
    val words = seen.words
    // Taken out of Continue Watching here, before the server's next answer says so.
    var removed by remember(data.title, data.hasResume()) { mutableStateOf(false) }
    val rows = buildList {
        add(Row.PLAY)
        if (!data.seasonsList.isNullOrEmpty()) add(Row.EPISODES)
        if (!data.moreLikeThisList.isNullOrEmpty()) add(Row.MORE)
        add(Row.LIST)
        if (data.hasResume() && !removed) add(Row.REMOVE)
        // A title that has not arrived yet can be asked about. `available_from` is the server's own
        // answer to "is it here", and it is the condition the phone's button hangs on
        // (`phone/title/Title.kt:300-301`) and the one `reminder/Coming.known()` states. Last in
        // the menu because Play is first on every title page and this line is about a day that has
        // not come.
        if (data.hasAvailableFrom()) add(Row.REMIND)
    }
    var part by remember { mutableStateOf(Part.MENU) }
    // The line the remote is on, kept across a fresh answer for the same title and read inside the
    // menu that answer has.
    //
    // No reachable state needs this today, and it is here as a bound and not as a fix. A shorter
    // menu for the title already showing would do it -- the server dropping `more_like_this` while
    // the viewer sits on My List -- but nothing delivers one: `seen.detail` is written only by
    // `keep()`, for an answer marked `BodyTarget.BODY_TARGET_SCREEN`, which for a title comes only from `go()`
    // on `Target::Title`, which returns early when the route has not changed; and the one
    // `shell.go` to a title while this page is composed is `MoreLike.kt`, whose grid never holds
    // the title it is drawn on. The line is not moved by the clamp, only read through it, for the
    // reason `RowMemory.columnOf` gives: a bounds answer is not a focus answer.
    val row = line.intValue.coerceIn(0, rows.lastIndex)
    var reaction by remember { mutableIntStateOf(1) }
    val givenRating = data.rating.takeIf { data.hasRating() }
    var rating by remember(data.title, givenRating) { mutableStateOf(givenRating) }
    var saved by remember(data.title, data.inList) { mutableStateOf(data.inList == true) }
    val scope = rememberCoroutineScope()

    fun play() {
        if (!data.isSeries()) {
            shell.go(Address.WATCH + data.path())
            return
        }
        val next = data.takeIf { it.hasResume() }?.resume?.takeIf { it.hasEpisode() }?.episode
        if (next != null) {
            shell.go("${Address.WATCH}${data.path()}/${next.season}/${next.episode}")
            return
        }
        val number = data.seasonsList.firstOrNull()?.number ?: 1
        scope.launch {
            val season = shell.read("/v1/titles/${data.path()}/seasons/$number", Season::parseFrom)
            shell.go("${Address.WATCH}${data.path()}/$number/${season?.episodesList?.firstOrNull()?.number ?: 1}")
        }
    }

    fun rate() {
        val asked = reactionAt(reaction)
        rating = if (rating == asked) null else asked
        shell.act(ActionCommand(CommandRate(rating = rating, title = data.title)))
    }

    fun toggleList() {
        saved = !saved
        shell.act(ActionCommand(CommandList(inList = saved, title = data.title)))
    }

    fun press(word: Word): Boolean {
        when (word) {
            Word.UP -> when {
                part == Part.MENU && row > 0 -> line.intValue = row - 1
                part == Part.MENU -> part = Part.REACTIONS
                else -> Unit
            }
            Word.DOWN -> when {
                part == Part.REACTIONS -> part = Part.MENU
                row < rows.lastIndex -> line.intValue = row + 1
            }
            // The menu sits at the left edge: Left from it goes back, as Back does.
            Word.LEFT -> when {
                part == Part.REACTIONS && reaction > 0 -> reaction -= 1
                part == Part.MENU -> shell.back()
            }
            Word.RIGHT -> if (part == Part.REACTIONS && reaction < ReactionCount - 1) reaction += 1
            Word.OK -> when {
                part == Part.REACTIONS -> rate()
                rows[row] == Row.PLAY -> play()
                rows[row] == Row.EPISODES -> open(Page.EPISODES)
                rows[row] == Row.LIST -> toggleList()
                rows[row] == Row.REMOVE -> {
                    removed = true
                    shell.act(ActionCommand(CommandHide(data.title)))
                }
                rows[row] == Row.REMIND -> open(Page.REMIND)
                else -> open(Page.MORE)
            }
            // From the ratings Back returns to the menu first, then leaves the title.
            Word.BACK -> if (part == Part.REACTIONS) part = Part.MENU else return false
        }
        return true
    }

    val lines = rows.map { line ->
        when (line) {
            Row.PLAY -> MenuLine(
                playWord(data, words),
                R.drawable.icon_play,
            )
            Row.EPISODES -> MenuLine(words["title.episodes_more"].orEmpty(), R.drawable.icon_episodes)
            Row.MORE -> MenuLine(words["title.more_like"].orEmpty(), R.drawable.icon_grid)
            Row.LIST -> MenuLine(
                words[if (saved) "list.added" else "list.add"].orEmpty(),
                if (saved) R.drawable.icon_check else R.drawable.icon_plus,
            )
            Row.REMOVE -> MenuLine(words["row.continue.remove"].orEmpty(), R.drawable.icon_erase)
            // The phone's own pair, on the phone's own two pictures
            // (`phone/title/Title.kt:335`, `:342-343`): the bell to ask, the tick once asked.
            Row.REMIND -> remindLine(words, reminded).let { (said, picture) -> MenuLine(said, picture) }
        }
    }
    // What the remote is on: a line of the menu, or one of the three reactions.
    val here = if (part == Part.REACTIONS) {
        reactionWord(reaction, words)
    } else {
        sayBoth(lines.getOrNull(row)?.word, data.name)
    }
    Box(Modifier.fillMaxSize().remote(here, @DontMemoize { press(it) })) {
        TitleBackdrop(data)
        val logo = data.imagesList.firstOrNull { it.role == ImageRole.IMAGE_ROLE_LOGO }?.url
        var logoFailed by remember(logo) { mutableStateOf(false) }
        Box(Modifier.offset(PAGE_EDGE.ref, 26.ref).size(900.ref, 200.ref), contentAlignment = Alignment.BottomStart) {
            if (logo != null && !logoFailed) {
                AsyncImage(
                    logo,
                    data.name,
                    Modifier.sizeIn(maxWidth = 600.ref, maxHeight = 200.ref),
                    alignment = Alignment.BottomStart,
                    contentScale = ContentScale.Fit,
                    onError = { logoFailed = true },
                )
            } else {
                Text(
                    data.name,
                    fontSize = 76.refType,
                    lineHeight = 84.refType,
                    fontWeight = FontWeight.ExtraBold,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        Facts(data, words, Modifier.offset(PAGE_EDGE.ref, 244.ref))
        // The story, then who is in it and who made it, one under the other as the reference has them.
        Column(Modifier.offset(PAGE_EDGE.ref, 300.ref).width(820.ref)) {
            Text(
                data.overview.orEmpty(),
                fontSize = 28.refType,
                lineHeight = 38.refType,
                color = Color.White.copy(alpha = 0.85f),
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
                style = storyStyle(),
            )
            credits(data, words, seen.rtl).forEachIndexed { index, line ->
                Text(
                    line,
                    Modifier.padding(top = (if (index == 0) CREDITS_GAP else 0).ref),
                    fontSize = CREDITS_TYPE.refType,
                    lineHeight = CREDITS_LINE.refType,
                    color = Muted,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        // The reactions sit over the menu icons: both centre on 122.
        Reactions(rating, if (part == Part.REACTIONS) reaction else -1, PAGE_EDGE + 18, 504, words)
        Menu(lines, if (part == Part.MENU) row else -1, Modifier.offset(PAGE_EDGE.ref, 581.ref), width = 570)
    }
}

/**
 * The line that opens the reminder panel: its words and the picture beside them.
 *
 * Its own function so a test can read the pair. The picture is the one half of this line a reader
 * of the screen is never handed (`Compose` semantics see words, not drawables), so nothing that
 * reads the page can tell the tick from the bell.
 */
internal fun remindLine(words: Map<String, String>, reminded: Boolean): Pair<String, Int> =
    words[if (reminded) "remind.set" else "remind.me"].orEmpty() to
        if (reminded) R.drawable.icon_check else R.drawable.icon_bell

/** The cast and makers lines under the story: the gap above them, their type and line height. */
internal const val CREDITS_GAP = 10
internal const val CREDITS_TYPE = 22
internal const val CREDITS_LINE = 30
