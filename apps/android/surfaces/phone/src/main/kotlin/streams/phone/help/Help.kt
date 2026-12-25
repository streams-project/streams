package streams.phone.help

import android.os.Build
import android.os.SystemClock
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.Account
import contract.ActionSignOut
import contract.Address
import contract.Hello
import contract.HelpArticle
import contract.HelpBlock
import contract.HelpBlockKind
import contract.HelpHome
import contract.HelpLine
import contract.HelpPolicy
import contract.HelpSection
import contract.contractJson
import kotlinx.coroutines.launch
import streams.phone.WidthClass
import streams.phone.pageEdge
import streams.phone.widthClass
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Accent
import streams.shared.Back
import streams.shared.Corner
import streams.shared.Join
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.fill
import streams.shared.read
import streams.shared.says
import streams.shared.saysItsWords

private sealed interface HelpReader {
    data class Article(val slug: String, val title: String) : HelpReader
    data class Policy(val id: String, val title: String) : HelpReader
}

/**
 * Separate Get Help screen (`Address.HELP`) for phones and tablets: live `/v1/ready` network
 * diagnostics, Help Centre articles and server policies when published, device/app/account info,
 * and reload/sign-out recovery actions. Available to all profiles including Kids and visitors.
 */
@Composable
fun HelpScreen(shell: Shell, seen: Seen) {
    val words = seen.words
    fun word(key: String) = words[key]?.takeIf { it.isNotBlank() }
        ?: seen.offlineWords[key].orEmpty()

    val signedIn = seen.profiles.isNotEmpty()
    val person = seen.profiles.firstOrNull { it.id == seen.active } ?: seen.profiles.firstOrNull()
    val canOpenSettings = signedIn && person?.kids != true
    val edge = pageEdge().dp
    val expanded = widthClass() == WidthClass.EXPANDED
    val layoutDirection = LocalLayoutDirection.current
    val scope = rememberCoroutineScope()

    var checkResult by remember { mutableStateOf<String?>(null) }
    var checkBusy by remember { mutableStateOf(false) }
    var reader by remember { mutableStateOf<HelpReader?>(null) }
    var askSignOut by remember { mutableStateOf(false) }

    val account by produceState<Account?>(null, signedIn) {
        if (signedIn) {
            value = shell.read("/v1/account")?.let {
                runCatching { contractJson.decodeFromString(Account.serializer(), it) }.getOrNull()
            }
        }
    }
    val hello by produceState<Hello?>(null) {
        value = shell.read("/v1/hello")?.let {
            runCatching { contractJson.decodeFromString(Hello.serializer(), it) }.getOrNull()
        }
    }
    val helpHome by produceState<HelpHome?>(null, seen.language) {
        val query = seen.language.takeIf { it.isNotBlank() }?.let { "?lang=$it" }.orEmpty()
        value = shell.read("/v1/help$query")?.let {
            runCatching { contractJson.decodeFromString(HelpHome.serializer(), it) }.getOrNull()
        }
    }
    val readerSections by produceState<List<HelpSection>?>(null, reader, seen.language) {
        val target = reader ?: return@produceState
        val query = seen.language.takeIf { it.isNotBlank() }?.let { "?lang=$it" }.orEmpty()
        value = when (target) {
            is HelpReader.Article -> shell.read("/v1/help/articles/${target.slug}$query")?.let {
                runCatching { contractJson.decodeFromString(HelpArticle.serializer(), it).sections }.getOrNull()
            }
            is HelpReader.Policy -> shell.read("/v1/help/policies/${target.id}$query")?.let {
                runCatching { contractJson.decodeFromString(HelpPolicy.serializer(), it).sections }.getOrNull()
            }
        }
    }

    fun runNetworkCheck() {
        if (checkBusy) return
        checkBusy = true
        val start = SystemClock.elapsedRealtime()
        scope.launch {
            val ok = shell.read("/v1/ready") != null
            val took = SystemClock.elapsedRealtime() - start
            checkResult = if (ok) {
                word("help.check.ok").fill("ms", took)
            } else {
                word("help.check.fail")
            }
            checkBusy = false
        }
    }

    BackHandler {
        when {
            askSignOut -> askSignOut = false
            reader != null -> reader = null
            else -> shell.back()
        }
    }

    val cardShape = RoundedCornerShape(Corner.CARD.dp)

    val actionsColumn: @Composable () -> Unit = {
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            // Network diagnostics
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(cardShape)
                    .background(Plate)
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(word("help.network"), color = Muted, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                Text(word("help.check.hint"), color = Muted, fontSize = 14.sp)
                Box(
                    Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(Corner.BUTTON.dp))
                        .background(Accent)
                        .clickable { runNetworkCheck() }
                        .saysItsWords()
                        .padding(vertical = 12.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        if (checkBusy) word("say.loading") else word("help.check"),
                        color = Color.White,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
                checkResult?.takeIf { it.isNotBlank() }?.let { result ->
                    Text(result, color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                }
            }

            // Help Centre articles & policies
            val home = helpHome
            val allArticles = home?.topics.orEmpty().flatMap { topic ->
                topic.groups.flatMap { it.articles }
            }
            val policies = home?.policies.orEmpty()
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(cardShape)
                    .background(Plate)
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(word("help.centre"), color = Muted, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                if (allArticles.isEmpty() && policies.isEmpty()) {
                    Text(word("help.off"), color = Muted, fontSize = 14.sp)
                } else {
                    allArticles.forEach { article ->
                        HelpActionRow(article.title) { reader = HelpReader.Article(article.slug, article.title) }
                    }
                    if (policies.isNotEmpty()) {
                        Spacer(Modifier.height(4.dp))
                        Text(word("help.policies"), color = Muted, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                        policies.forEach { policy ->
                            HelpActionRow(policy.title) { reader = HelpReader.Policy(policy.id, policy.title) }
                        }
                    }
                }
            }
        }
    }

    val infoColumn: @Composable () -> Unit = {
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(cardShape)
                    .background(Plate)
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(word("help.device"), color = Muted, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                val mfr = Build.MANUFACTURER.orEmpty().trim()
                val mdl = Build.MODEL.orEmpty().trim()
                val modelLabel = when {
                    mfr.isEmpty() -> mdl
                    mdl.startsWith(mfr, ignoreCase = true) -> mdl
                    else -> "$mfr $mdl"
                }
                HelpInfoRow(word("help.model"), modelLabel)
                HelpInfoRow(word("help.software"), "Android ${Build.VERSION.RELEASE ?: ""}".trim())
                HelpInfoRow(word("help.app_version"), "0.1.0")
                if (seen.server.isNotBlank()) {
                    HelpInfoRow(word("help.server"), seen.server)
                }
                if (seen.language.isNotBlank()) {
                    HelpInfoRow(word("help.language"), seen.language)
                }
                if (signedIn && person != null) {
                    HelpInfoRow(word("help.profile_name"), person.name)
                }
                if (signedIn && person?.kids != true) {
                    account?.email?.takeIf { it.isNotBlank() }?.let { email ->
                        HelpInfoRow(word("help.account_email"), email)
                    }
                }
                val support = hello?.brand?.supportEmail.orEmpty()
                HelpInfoRow(
                    word("help.contact"),
                    support.ifBlank { word("help.contact.none") },
                )
            }

            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(cardShape)
                    .background(Plate)
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                if (canOpenSettings) {
                    HelpActionRow(word("help.settings")) { shell.go(Address.SETTINGS) }
                }
                HelpActionRow(word("help.reload")) { shell.go(Address.START) }
                if (signedIn) {
                    HelpActionRow(word("menu.sign_out"), warn = true) { askSignOut = true }
                }
            }
        }
    }

    Box(Modifier.fillMaxSize().background(Back)) {
        Column(
            Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding(),
        ) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 4.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier
                        .size(48.dp)
                        .clip(RoundedCornerShape(Corner.BUTTON.dp))
                        .clickable {
                            if (reader != null) reader = null else shell.back()
                        }
                        .says(word("common.back")),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painterResource(R.drawable.icon_back),
                        null,
                        Modifier
                            .size(24.dp)
                            .graphicsLayer { if (layoutDirection == LayoutDirection.Rtl) scaleX = -1f },
                        tint = Color.White,
                    )
                }
                val heading = when (val active = reader) {
                    is HelpReader.Article -> active.title
                    is HelpReader.Policy -> active.title
                    null -> word("help.title")
                }
                Text(
                    heading,
                    Modifier.weight(1f).padding(end = 16.dp),
                    color = Color.White,
                    fontSize = 22.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            if (reader != null) {
                Column(
                    Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = edge, vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(16.dp),
                ) {
                    val sections = readerSections
                    if (sections == null) {
                        Text(word("say.loading"), color = Muted, fontSize = 15.sp)
                    } else {
                        Column(
                            Modifier.widthIn(max = 760.dp),
                            verticalArrangement = Arrangement.spacedBy(16.dp),
                        ) {
                            sections.forEach { section ->
                                section.title?.let { sectionTitle ->
                                    Text(sectionTitle, color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                                }
                                section.blocks.forEach { block ->
                                    HelpBlockView(block)
                                }
                            }
                        }
                    }
                }
            } else {
                Column(
                    Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = edge)
                        .padding(top = 8.dp, bottom = 24.dp),
                    verticalArrangement = Arrangement.spacedBy(16.dp),
                ) {
                    if (expanded) {
                        Row(
                            Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(24.dp),
                            verticalAlignment = Alignment.Top,
                        ) {
                            Box(Modifier.weight(1f)) { actionsColumn() }
                            Box(Modifier.weight(1f)) { infoColumn() }
                        }
                    } else {
                        actionsColumn()
                        infoColumn()
                    }
                }
            }
        }

        if (askSignOut) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.75f))
                    .padding(24.dp),
                contentAlignment = Alignment.Center,
            ) {
                Column(
                    Modifier
                        .fillMaxWidth()
                        .widthIn(max = 420.dp)
                        .clip(cardShape)
                        .background(Plate)
                        .border(1.dp, Color.White.copy(alpha = 0.14f), cardShape)
                        .padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(16.dp),
                ) {
                    Text(word("menu.sign_out.ask"), color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Box(
                            Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(Corner.BUTTON.dp))
                                .background(Raised)
                                .clickable { askSignOut = false }
                                .saysItsWords()
                                .padding(vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(word("common.cancel"), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                        }
                        Box(
                            Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(Corner.BUTTON.dp))
                                .background(Join)
                                .clickable {
                                    askSignOut = false
                                    shell.act(ActionSignOut(everywhere = false))
                                }
                                .saysItsWords()
                                .padding(vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(word("menu.sign_out"), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }
        }
    }
}

private fun markedLine(line: HelpLine): AnnotatedString = buildAnnotatedString {
    line.runs.forEach { run ->
        if (run.bold == true) {
            withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(run.text) }
        } else {
            append(run.text)
        }
    }
}

@Composable
private fun HelpBlockView(block: HelpBlock) {
    val lines = block.lines.orEmpty()
    when (block.kind) {
        HelpBlockKind.HEADING -> lines.firstOrNull()?.let {
            Text(markedLine(it), color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold)
        }
        HelpBlockKind.STEPS -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            lines.forEachIndexed { idx, line ->
                Row {
                    Text("${idx + 1}.", Modifier.width(26.dp), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    Text(markedLine(line), color = Color.White.copy(alpha = 0.9f), fontSize = 15.sp, lineHeight = 22.sp)
                }
            }
        }
        HelpBlockKind.LIST -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            lines.forEach { line ->
                Row {
                    Text("•", Modifier.width(20.dp), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    Text(markedLine(line), color = Color.White.copy(alpha = 0.9f), fontSize = 15.sp, lineHeight = 22.sp)
                }
            }
        }
        HelpBlockKind.NOTE -> lines.firstOrNull()?.let {
            Box(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(Corner.CARD.dp))
                    .background(Plate)
                    .padding(14.dp),
            ) {
                Text(markedLine(it), color = Color.White.copy(alpha = 0.9f), fontSize = 14.sp, lineHeight = 20.sp)
            }
        }
        HelpBlockKind.PARAGRAPH -> lines.firstOrNull()?.let {
            Text(markedLine(it), color = Color.White.copy(alpha = 0.9f), fontSize = 15.sp, lineHeight = 22.sp)
        }
        else -> Unit
    }
}

@Composable
private fun HelpInfoRow(label: String, value: String) {
    Row(
        Modifier.fillMaxWidth().padding(vertical = 4.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = Muted, fontSize = 14.sp)
        Text(
            value,
            Modifier.padding(start = 16.dp),
            color = Color.White,
            fontSize = 14.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun HelpActionRow(label: String, warn: Boolean = false, onClick: () -> Unit) {
    Box(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Corner.BUTTON.dp))
            .background(Raised)
            .clickable(onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 14.dp, vertical = 13.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        Text(
            label,
            color = if (warn) Join else Color.White,
            fontSize = 15.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
