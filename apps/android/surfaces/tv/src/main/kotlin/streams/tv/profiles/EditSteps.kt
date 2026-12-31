package streams.tv

import streams.shared.fill
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DontMemoize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import contract.v1.Language
import contract.v1.Profile
import streams.shared.AgeInk
import streams.shared.AgeTicket
import streams.shared.Back
import streams.shared.R
import streams.shared.ref
import streams.shared.refType
import streams.tv.parts.AgeLabel

private fun Map<String, String>.say(key: String) = this[key].orEmpty()

/** A small pill low on the left of a page, for Done or Cancel. */
@Composable
private fun LowPill(word: String, on: Boolean, top: Int) {
    Box(
        Modifier
            .offset(SUB_EDGE.ref, top.ref)
            .size(224.ref, 61.ref)
            .background(if (on) Color.White else Color.White.copy(alpha = 0.16f), CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        Text(word, color = if (on) Back else Color.White, fontSize = 30.refType, fontWeight = FontWeight.Bold)
    }
}

@Composable
private fun LimitWord(word: String) {
    if (word.isNotBlank()) Text(word.trim(), fontSize = 24.refType, fontWeight = FontWeight.Bold)
}

/** What this profile may watch. The server holds the rule, and this only says it. */
@Composable
private fun AgeNote(words: Map<String, String>, person: Profile, limit: String, top: Int = 690) {
    val key = if (person.kids) "kids" else limit
    val chip = words["profile.age.$key"] ?: words.say("profile.age.limit").fill("age", ageWords(limit, words))
    val line = words["profile.age.$key.help"] ?: words.say("profile.age.limit.help")
    // A limit that is one certificate is drawn as its ticket, inside the words that hold it. Kids and
    // "all ratings" have words of their own and are no certificate, so they stay a chip.
    val around = words["profile.age.limit"]?.split("{age}")
    if (words["profile.age.$key"] == null && limit.isNotEmpty() && around?.size == 2) {
        Row(
            Modifier.offset(157.ref, top.ref).semantics(mergeDescendants = true) { contentDescription = chip },
            horizontalArrangement = Arrangement.spacedBy(12.ref),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            LimitWord(around[0])
            AgeTicket(ageWords(limit, words), AgeInk.ofLabel(limit), AgeLabel.TYPE.refType, unit = 1.ref)
            LimitWord(around[1])
        }
    } else Box(Modifier.offset(157.ref, top.ref)) {
        Text(
            chip,
            Modifier.background(Color.White.copy(alpha = 0.2f), shapeOf(Round.chip)).padding(horizontal = 10.ref),
            fontSize = 24.refType,
            fontWeight = FontWeight.Bold,
        )
    }
    Text(line, Modifier.offset(157.ref, (top + 48).ref).width(900.ref), fontSize = 30.refType)
}

/** The first page: what can be changed. */
@Composable
fun EditMenu(
    words: Map<String, String>,
    person: Profile,
    limit: String,
    language: String?,
    pictures: Boolean,
    server: String,
    at: Int,
    refused: String?,
    forget: () -> Unit,
    move: (Int) -> Unit,
    open: (EditStep) -> Unit,
    leave: () -> Unit,
) {
    var asking by remember { mutableStateOf(false) }
    var askAt by remember { mutableIntStateOf(1) }
    val lines = buildList {
        add(EditStep.NAME to MenuLine(words.say("profile.name"), R.drawable.icon_person))
        if (pictures) add(EditStep.ICON to MenuLine(words.say("profile.icon"), R.drawable.icon_face))
        add(EditStep.LANGUAGE to MenuLine(words.say("profile.language"), R.drawable.icon_language))
        val lockWord = words.say(if (person.hasPin) "profile.lock.remove" else "profile.lock")
        val lockIcon = if (person.hasPin) R.drawable.icon_lock_open else R.drawable.icon_locked
        add(EditStep.LOCK to MenuLine(lockWord, lockIcon))
        if (!person.main) add(EditStep.DELETE to MenuLine(words.say("profile.delete")))
    }
    val askLines = listOf(
        MenuLine(words.say("profile.delete")),
        MenuLine(words.say("common.cancel")),
    )
    val here = if (asking) {
        askLines.getOrNull(askAt)?.word.orEmpty()
    } else {
        lines.getOrNull(at)?.second?.word ?: words.say("common.done")
    }
    Box(
        Modifier.fillMaxSize().background(Back).remote(sayBoth(refused, here), @DontMemoize { word ->
            if (asking) {
                when (word) {
                    Word.UP -> if (askAt > 0) askAt -= 1
                    Word.DOWN -> if (askAt < askLines.lastIndex) askAt += 1
                    Word.OK -> if (askAt == 0) open(EditStep.DELETE) else {
                        asking = false
                        forget()
                    }
                    Word.BACK, Word.LEFT -> {
                        asking = false
                        forget()
                    }
                    else -> return@remote false
                }
                return@remote true
            }
            when (word) {
                Word.UP -> if (at > 0) move(at - 1)
                Word.DOWN -> if (at < lines.size) move(at + 1)
                Word.OK -> {
                    val chosen = lines.getOrNull(at)?.first
                    when (chosen) {
                        null -> leave()
                        EditStep.DELETE -> {
                            asking = true
                            askAt = 1
                        }
                        else -> open(chosen)
                    }
                }
                // The menu is the left edge of the page: Left goes back, as Back does.
                Word.BACK, Word.LEFT -> leave()
                else -> return@remote false
            }
            true
        }),
    ) {
        PageHead(
            words.say("profile.edit"),
            refused ?: words.say(if (asking) "profile.delete.ask" else "profile.edit.help"),
        )
        if (asking) {
            Menu(askLines, askAt, Modifier.offset((SUB_EDGE - MENU_WORDS).ref, 397.ref))
        } else {
            Menu(lines.map { it.second }, at, Modifier.offset(SUB_EDGE.ref, 397.ref))
            AgeNote(words, person, limit, if (lines.size > 4) 750 else 690)
            LowPill(words.say("common.done"), at == lines.size, 897)
        }
        ProfileCard(person, server, { CardName(person.name) }, language)
    }
}

/** The keyboard, with the name growing under the picture. */
@Composable
fun EditName(words: Map<String, String>, person: Profile, server: String, refused: String?, finish: (String?) -> Unit) {
    val keys = remember { KeyboardState(person.name) }
    val cancel = words.say("common.cancel")
    val done = words.say("common.done")
    val here = sayBoth(refused ?: words.say("profile.edit"), keys.text.ifBlank { words.say("profile.name.help") })
    Box(Modifier.fillMaxSize().background(Back).remote(here) { word -> keys.press(word, cancel, done, finish) }) {
        PageHead(words.say("profile.edit"), words.say("profile.name.help"))
        Keyboard(keys, cancel, done, Modifier.offset(SUB_EDGE.ref, 302.ref))
        ProfileCard(
            person,
            server,
            {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    CardName(keys.text)
                    Box(Modifier.padding(start = 3.ref).width(3.ref).height(44.ref).background(Color.White))
                }
            },
            refused,
        )
    }
}

/** Rows of pictures by theme. */
@Composable
fun EditIcon(
    words: Map<String, String>,
    person: Profile,
    rows: List<PictureRow>,
    server: String,
    refused: String?,
    finish: (String?) -> Unit,
) {
    val focus = remember { PictureFocus() }
    val here = sayBoth(refused ?: words.say("profile.edit"), rows.getOrNull(focus.row)?.label)
    Box(
        Modifier.fillMaxSize().background(Back).remote(here) { word ->
            when (word) {
                Word.OK -> finish(focus.chosen(rows))
                Word.BACK -> finish(null)
                else -> focus.press(word, rows)
            }
            true
        },
    ) {
        PictureRows(rows, focus, server)
        PageHead(words.say("profile.edit"), refused ?: words.say("profile.icon.help"))
        ProfileCorner(person, server)
    }
}

/** Every language this server has words for. The heading is the line that opened the page. */
@Composable
fun EditLanguage(
    words: Map<String, String>,
    list: List<Language>,
    current: String?,
    refused: String? = null,
    heading: String = words.say("profile.language"),
    finish: (String?) -> Unit,
) {
    val ticked = list.indexOfFirst { it.code == current }.coerceAtLeast(0)
    var at by remember { mutableStateOf(ticked) }
    val cancelAt = list.size
    val here = list.getOrNull(at)?.name ?: words.say("common.cancel")
    Box(
        Modifier.fillMaxSize().background(Back).remote(sayBoth(refused, here)) { word ->
            when (word) {
                Word.UP -> when {
                    at == cancelAt -> at = minOf(GRID_LINES, list.size) - 1
                    at % GRID_LINES > 0 -> at -= 1
                }
                Word.DOWN -> when {
                    at == cancelAt -> Unit
                    at % GRID_LINES == GRID_LINES - 1 || at == list.lastIndex -> at = cancelAt
                    else -> at += 1
                }
                // Left from the first column, or from Cancel, leaves the languages unchanged.
                Word.LEFT -> if (at != cancelAt && at >= GRID_LINES) at -= GRID_LINES else finish(null)
                Word.RIGHT -> if (at != cancelAt && at + GRID_LINES <= list.lastIndex) at += GRID_LINES
                Word.OK -> finish(list.getOrNull(at)?.code)
                Word.BACK -> finish(null)
            }
            true
        },
    ) {
        PageHead(heading, refused ?: words.say("profile.language.help"))
        TickGrid(list.map { it.name }, ticked, at)
        LowPill(words.say("common.cancel"), at == cancelAt, 900)
    }
}
