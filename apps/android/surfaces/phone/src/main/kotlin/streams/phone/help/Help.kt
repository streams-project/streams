package streams.phone.help

import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.v1.Hello
import contract.v1.HelpHome
import contract.v1.HelpLink
import contract.v1.HelpResults
import kotlinx.coroutines.delay
import streams.phone.GroupName
import streams.phone.LineMark
import streams.phone.OpenLine
import streams.phone.QuietInk
import streams.phone.RoundClose
import streams.phone.Say
import streams.phone.Stacked
import streams.phone.StepPage
import streams.phone.together
import streams.phone.word
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Corner
import streams.shared.PhoneBack as Back
import streams.shared.R
import streams.shared.Raised
import streams.shared.decoration
import streams.shared.fill
import streams.shared.read

/** A page opened from the help, or from another page of it. */
private sealed interface Open {
    val title: String

    data class Article(val slug: String, override val title: String) : Open
    data class Policy(val id: String, override val title: String) : Open
    data object Network : Open { override val title = "" }
}

/** The part of an address that asks for the interface's own language. */
internal fun Seen.inLanguage(): String = if (language.isBlank()) "" else "lang=${Uri.encode(language)}"

/**
 * Help (`Address.HELP`), open to every profile and to a visitor: a search over the answers, every
 * topic with its own, the policies, a look at the network, and the way to a person. What it opens
 * stands over it, one page on another, and Back goes down them one at a time.
 */
@Composable
fun HelpScreen(shell: Shell, seen: Seen) {
    var home by remember { mutableStateOf<HelpHome?>(null) }
    var refused by remember { mutableStateOf(false) }
    val mail by produceState("") { value = shell.read("/v1/hello", Hello::parseFrom)?.brand?.supportEmail.orEmpty() }
    var asked by remember { mutableStateOf("") }
    var found by remember { mutableStateOf<List<HelpLink>?>(null) }
    var reading by remember { mutableStateOf<List<Open>>(emptyList()) }

    LaunchedEffect(seen.language) {
        home = shell.read("/v1/help?${seen.inLanguage()}".trimEnd('?'), HelpHome::parseFrom)
        refused = home == null
    }
    LaunchedEffect(asked) {
        val typed = asked.trim()
        if (typed.isEmpty()) {
            found = null
            return@LaunchedEffect
        }
        // Not on every letter: the last one typed is the one meant.
        delay(250)
        val address = "/v1/help/search?q=${Uri.encode(typed)}&${seen.inLanguage()}".trimEnd('&')
        found = shell.read(address, HelpResults::parseFrom)?.articlesList.orEmpty()
    }

    fun push(open: Open) { reading = reading + open }
    fun pop() { reading = reading.dropLast(1) }
    BackHandler { if (reading.isEmpty()) shell.back() else pop() }

    Box(Modifier.fillMaxSize().background(Back)) {
        Box(if (reading.isEmpty()) Modifier else Modifier.clearAndSetSemantics {}) {
            StepPage(seen.word("help.title"), seen.word("common.back"), { shell.back() }) {
                Say(together(seen.word("help.intro")), 15, Modifier.padding(start = 16.dp, end = 16.dp, top = 10.dp, bottom = 11.dp), QuietInk)
                if (home != null) SearchBox(seen, asked) { asked = it }
                Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
                    val results = found
                    if (results != null && asked.isNotBlank()) {
                        results.forEach { Answer(it, ::push) }
                        if (results.isEmpty()) Quiet(seen.word("error.not_found"))
                    } else {
                        if (refused) Quiet(seen.word("help.off"))
                        home?.topicsList.orEmpty().forEach { topic ->
                            GroupName(topic.title)
                            topic.groupsList.forEach { group -> group.articlesList.forEach { Answer(it, ::push) } }
                        }
                        val policies = home?.policiesList.orEmpty()
                        if (policies.isNotEmpty()) GroupName(seen.word("help.policies"))
                        policies.forEach { policy -> OpenLine(LineMark.PAGE, policy.title) { push(Open.Policy(policy.id, policy.title)) } }
                        GroupName(seen.word("help.network"))
                        OpenLine(LineMark.ANTENNA, seen.word("help.check")) { push(Open.Network) }
                        GroupName(seen.word("help.contact"))
                        if (mail.isBlank()) {
                            Say(seen.word("help.contact.none"), 15, Modifier.padding(horizontal = 16.dp), QuietInk)
                        } else {
                            val out = LocalUriHandler.current
                            OpenLine(LineMark.QUESTION, mail, seen.word("help.contact.hint").fill("brand", seen.brand)) {
                                // A phone with nothing to write mail with has nowhere to go.
                                runCatching { out.openUri("mailto:$mail") }
                            }
                        }
                    }
                }
            }
        }
        Stacked(reading) { open ->
            when (open) {
                is Open.Article -> Reading(shell, seen, open.title, "/v1/help/articles/${Uri.encode(open.slug)}", ::pop) { push(Open.Article(it.slug, it.title)) }
                is Open.Policy -> Reading(shell, seen, open.title, "/v1/help/policies/${Uri.encode(open.id)}", ::pop) {}
                Open.Network -> CheckNetwork(shell, seen, ::pop)
            }
        }
    }
}

@Composable
private fun Answer(link: HelpLink, push: (Open) -> Unit) {
    OpenLine(LineMark.PAGE, link.title, link.summary) { push(Open.Article(link.slug, link.title)) }
}

@Composable
private fun Quiet(words: String) {
    Say(words, 16, Modifier.padding(16.dp), QuietInk)
}

@Composable
private fun SearchBox(seen: Seen, asked: String, ask: (String) -> Unit) {
    val name = seen.word("nav.search")
    BasicTextField(
        value = asked,
        onValueChange = ask,
        modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 13.dp).fillMaxWidth().semantics { contentDescription = name },
        singleLine = true,
        textStyle = LocalTextStyle.current.copy(color = Color.White, fontSize = 16.sp),
        cursorBrush = SolidColor(Color.White),
        keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Search),
        decorationBox = { field ->
            Row(
                Modifier.background(Raised, RoundedCornerShape(Corner.FIELD.dp)).heightIn(min = 48.dp).padding(horizontal = 14.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(painterResource(R.drawable.icon_search), null, Modifier.size(20.dp), tint = QuietInk)
                Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                    if (asked.isEmpty()) Text(name, Modifier.decoration(), color = QuietInk, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    field()
                }
                if (asked.isNotEmpty()) RoundClose(seen.word("say.close"), 22.dp) { ask("") }
            }
        },
    )
}
