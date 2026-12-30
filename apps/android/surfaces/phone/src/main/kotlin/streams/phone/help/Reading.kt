package streams.phone.help

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import contract.v1.HelpArticle
import contract.v1.HelpBlock
import contract.v1.HelpBlockKind
import contract.v1.HelpLine
import contract.v1.HelpLink
import contract.v1.HelpPolicy
import contract.v1.HelpSection
import streams.phone.LineMark
import streams.phone.OpenLine
import streams.phone.PlainProblem
import streams.phone.Say
import streams.phone.StepPage
import streams.phone.word
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Corner
import streams.shared.R
import streams.shared.Raised
import streams.shared.number
import streams.shared.read
import streams.shared.saysItsWords

/** Something of the service's to read through: an answer with the ones like it, or a policy. */
@Composable
internal fun Reading(shell: Shell, seen: Seen, title: String, address: String, back: () -> Unit, open: (HelpLink) -> Unit) {
    var sections by remember(address) { mutableStateOf<List<HelpSection>?>(null) }
    var related by remember(address) { mutableStateOf<List<HelpLink>>(emptyList()) }
    var refused by remember(address) { mutableStateOf(false) }
    var tries by remember(address) { mutableIntStateOf(0) }
    LaunchedEffect(address, seen.language, tries) {
        refused = false
        val path = "$address?${seen.inLanguage()}".trimEnd('?')
        if ("/articles/" in address) {
            val found = shell.read(path, HelpArticle::parseFrom)
            sections = found?.sectionsList
            related = found?.relatedList.orEmpty()
        } else {
            sections = shell.read(path, HelpPolicy::parseFrom)?.sectionsList
        }
        refused = sections == null
    }

    StepPage(title, seen.word("common.back"), back) {
        if (refused) {
            PlainProblem(seen.word("error.no_server"), Modifier.padding(vertical = 60.dp), action = seen.word("say.try_again")) { tries++ }
            return@StepPage
        }
        Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
            val parts = sections
            if (parts == null) {
                val waits = seen.word("say.loading")
                Box(Modifier.fillMaxWidth().heightIn(min = 160.dp).semantics { contentDescription = waits }, contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(Modifier.size(24.dp), color = Color.White, strokeWidth = 2.dp)
                }
            }
            parts.orEmpty().forEach { Part(it) }
            if (related.isNotEmpty()) {
                Column(Modifier.padding(top = 12.dp, bottom = 7.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    related.forEach { link -> OpenLine(LineMark.PAGE, link.title, link.summary, card = true) { open(link) } }
                }
            }
        }
    }
}

/** One part of it, under its own name. A folded part stands closed until its name is pressed. */
@Composable
private fun Part(section: HelpSection) {
    var open by remember(section) { mutableStateOf(!section.folded) }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (section.title.isNotBlank()) {
            if (section.folded) {
                val turned by animateFloatAsState(if (open) 180f else 0f, tween(200))
                Row(
                    Modifier.fillMaxWidth().clickable { open = !open }.saysItsWords().semantics { selected = open }.heightIn(min = 44.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Say(section.title, 18, Modifier.weight(1f), weight = FontWeight.Bold)
                    Icon(painterResource(R.drawable.icon_caret_down), null, Modifier.size(14.dp).rotate(turned), tint = Color.White)
                }
            } else {
                Say(section.title, 18, Modifier.semantics { heading() }, weight = FontWeight.Bold)
            }
        }
        if (open) section.blocksList.forEach { Block(it) }
    }
}

/** One block of it: a paragraph, a heading, steps, a list or a note. */
@Composable
private fun Block(block: HelpBlock) {
    when (block.kind) {
        HelpBlockKind.HELP_BLOCK_KIND_HEADING -> block.linesList.forEach { Words(it, 16, bold = true) }
        HelpBlockKind.HELP_BLOCK_KIND_STEPS, HelpBlockKind.HELP_BLOCK_KIND_LIST -> {
            val steps = block.kind == HelpBlockKind.HELP_BLOCK_KIND_STEPS
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                block.linesList.forEachIndexed { at, line ->
                    Row(Modifier.semantics(mergeDescendants = true) {}, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Say(if (steps) number(at + 1) else "•", 16, Modifier.widthIn(min = 18.dp).alignByBaseline(), weight = FontWeight.Bold)
                        Words(line, 16, Modifier.weight(1f).alignByBaseline())
                    }
                }
            }
        }
        HelpBlockKind.HELP_BLOCK_KIND_NOTE -> Column(
            Modifier.fillMaxWidth().background(Raised, RoundedCornerShape(Corner.CARD.dp)).padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) { block.linesList.forEach { Words(it, 15) } }
        // What a tool does stands in the app's own pages. One this app has not got is left out, as
        // the contract asks.
        HelpBlockKind.HELP_BLOCK_KIND_TOOL -> Unit
        else -> block.linesList.forEach { Words(it, 16) }
    }
}

@Composable
private fun Words(line: HelpLine, size: Int, modifier: Modifier = Modifier, bold: Boolean = false) {
    Say(
        linked(line),
        size,
        modifier.then(if (bold) Modifier.semantics { heading() } else Modifier),
        Color.White.copy(alpha = if (bold) 1f else 0.88f),
        if (bold) FontWeight.Bold else FontWeight.Normal,
        gap = 5,
    )
}

/** Only an address on the web, or of a mailbox, is a way out of the app. One inside the help is words. */
internal fun linked(line: HelpLine): AnnotatedString = buildAnnotatedString {
    line.runsList.forEach { run ->
        val words = { withStyle(SpanStyle(fontWeight = if (run.bold) FontWeight.Bold else null)) { append(run.text) } }
        if (run.link.startsWith("https://") || run.link.startsWith("mailto:")) {
            withLink(LinkAnnotation.Url(run.link, TextLinkStyles(SpanStyle(color = Color.White, textDecoration = TextDecoration.Underline)))) { words() }
        } else {
            words()
        }
    }
}
