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
import contract.Address
import contract.v1.Account
import contract.v1.Hello
import contract.v1.HelpArticle
import contract.v1.HelpBlock
import contract.v1.HelpBlockKind
import contract.v1.HelpHome
import contract.v1.HelpLine
import contract.v1.HelpPolicy
import contract.v1.HelpSection
import kotlinx.coroutines.launch
import streams.phone.WidthClass
import streams.phone.pageEdge
import streams.phone.widthClass
import streams.ports.ActionSignOut
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Accent
import streams.shared.PhoneBack as Back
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
            value = shell.read("/v1/account", Account::parseFrom)
        }
    }
    val hello by produceState<Hello?>(null) {
        value = shell.read("/v1/hello", Hello::parseFrom)
    }
    val helpHome by produceState<HelpHome?>(null, seen.language) {
        val query = seen.language.takeIf { it.isNotBlank() }?.let { "?lang=$it" }.orEmpty()
        value = shell.read("/v1/help$query", HelpHome::parseFrom)
    }
    val readerSections by produceState<List<HelpSection>?>(null, reader, seen.language) {
        val target = reader ?: return@produceState
        val query = seen.language.takeIf { it.isNotBlank() }?.let { "?lang=$it" }.orEmpty()
        value = when (target) {
            is HelpReader.Article -> shell.read("/v1/help/articles/${target.slug}$query", HelpArticle::parseFrom)?.sectionsList
            is HelpReader.Policy -> shell.read("/v1/help/policies/${target.id}$query", HelpPolicy::parseFrom)?.sectionsList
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
    val rtl = layoutDirection == LayoutDirection.Rtl
    val hairline = Color.White.copy(alpha = 0.08f)

    val actionsColumn: @Composable () -> Unit = {
        Column(verticalArrangement = Arrangement.spacedBy(22.dp)) {
            // Network diagnostics
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(word("help.network"), color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold)
                Column(
                    Modifier
                        .fillMaxWidth()
                        .clip(cardShape)
                        .background(Plate)
                        .border(1.dp, hairline, cardShape)
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(word("help.check.hint"), color = Muted, fontSize = 14.sp, lineHeight = 20.sp)
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(Corner.BUTTON.dp))
                            .background(Accent)
                            .clickable { runNetworkCheck() }
                            .saysItsWords()
                            .padding(vertical = 13.dp),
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
            }

            // Help Centre articles & policies
            val home = helpHome
            val allArticles = home?.topicsList.orEmpty().flatMap { topic ->
                topic.groupsList.flatMap { it.articlesList }
            }
            val policies = home?.policiesList.orEmpty()
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(word("help.centre"), color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold)
                Column(
                    Modifier
                        .fillMaxWidth()
                        .clip(cardShape)
                        .background(Plate)
                        .border(1.dp, hairline, cardShape),
                ) {
                    if (allArticles.isEmpty() && policies.isEmpty()) {
                        Text(
                            word("help.off"),
                            Modifier.padding(16.dp),
                            color = Muted,
                            fontSize = 14.sp,
                        )
                    } else {
                        allArticles.forEachIndexed { idx, article ->
                            if (idx > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(hairline))
                            HelpActionRow(article.title, rtl = rtl) {
                                reader = HelpReader.Article(article.slug, article.title)
                            }
                        }
                        if (policies.isNotEmpty()) {
                            if (allArticles.isNotEmpty()) Box(Modifier.fillMaxWidth().height(1.dp).background(hairline))
                            Text(
                                word("help.policies"),
                                Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                                color = Muted,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Bold,
                            )
                            policies.forEachIndexed { idx, policy ->
                                if (idx > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(hairline))
                                HelpActionRow(policy.title, rtl = rtl) {
                                    reader = HelpReader.Policy(policy.id, policy.title)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    val infoColumn: @Composable () -> Unit = {
        Column(verticalArrangement = Arrangement.spacedBy(22.dp)) {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(word("help.device"), color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold)
                Column(
                    Modifier
                        .fillMaxWidth()
                        .clip(cardShape)
                        .background(Plate)
                        .border(1.dp, hairline, cardShape),
                ) {
                    val mfr = Build.MANUFACTURER.orEmpty().trim()
                    val mdl = Build.MODEL.orEmpty().trim()
                    val modelLabel = when {
                        mfr.isEmpty() -> mdl
                        mdl.startsWith(mfr, ignoreCase = true) -> mdl
                        else -> "$mfr $mdl"
                    }
                    val infoRows = buildList<Pair<String, String>> {
                        add(word("help.model") to modelLabel)
                        add(word("help.software") to "Android ${Build.VERSION.RELEASE ?: ""}".trim())
                        add(word("help.app_version") to "0.1.0")
                        if (seen.server.isNotBlank()) add(word("help.server") to seen.server)
                        if (seen.language.isNotBlank()) add(word("help.language") to seen.language)
                        if (signedIn && person != null) add(word("help.profile_name") to person.name)
                        if (signedIn && person?.kids != true) {
                            account?.email?.takeIf { it.isNotBlank() }?.let { email ->
                                add(word("help.account_email") to email)
                            }
                        }
                        val support = hello?.takeIf { it.hasBrand() }?.brand?.takeIf { it.hasSupportEmail() }?.supportEmail.orEmpty()
                        add(word("help.contact") to support.ifBlank { word("help.contact.none") })
                    }
                    infoRows.forEachIndexed { idx, (label, value) ->
                        if (idx > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(hairline))
                        HelpInfoRow(label, value)
                    }
                }
            }

            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(cardShape)
                    .background(Plate)
                    .border(1.dp, hairline, cardShape),
            ) {
                var needsDivider = false
                if (canOpenSettings) {
                    HelpActionRow(word("help.settings"), rtl = rtl) { shell.go(Address.SETTINGS) }
                    needsDivider = true
                }
                if (needsDivider) Box(Modifier.fillMaxWidth().height(1.dp).background(hairline))
                HelpActionRow(word("help.reload"), rtl = rtl) { shell.go(Address.START) }
                if (signedIn) {
                    Box(Modifier.fillMaxWidth().height(1.dp).background(hairline))
                    HelpActionRow(word("menu.sign_out"), warn = true, rtl = rtl) { askSignOut = true }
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
                        // icon_back.xml sets android:autoMirrored="true", so Compose mirrors it in RTL.
                        Modifier.size(24.dp),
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
                                section.takeIf { it.hasTitle() }?.title?.let { sectionTitle ->
                                    Text(sectionTitle, color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                                }
                                section.blocksList.forEach { block ->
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
    line.runsList.forEach { run ->
        if (run.bold) {
            withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(run.text) }
        } else {
            append(run.text)
        }
    }
}

@Composable
private fun HelpBlockView(block: HelpBlock) {
    val lines = block.linesList
    when (block.kind) {
        HelpBlockKind.HELP_BLOCK_KIND_HEADING -> lines.firstOrNull()?.let {
            Text(markedLine(it), color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Bold)
        }
        HelpBlockKind.HELP_BLOCK_KIND_STEPS -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            lines.forEachIndexed { idx, line ->
                Row {
                    Text("${idx + 1}.", Modifier.width(26.dp), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    Text(markedLine(line), color = Color.White.copy(alpha = 0.9f), fontSize = 15.sp, lineHeight = 22.sp)
                }
            }
        }
        HelpBlockKind.HELP_BLOCK_KIND_LIST -> Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            lines.forEach { line ->
                Row {
                    Text("•", Modifier.width(20.dp), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    Text(markedLine(line), color = Color.White.copy(alpha = 0.9f), fontSize = 15.sp, lineHeight = 22.sp)
                }
            }
        }
        HelpBlockKind.HELP_BLOCK_KIND_NOTE -> lines.firstOrNull()?.let {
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
        HelpBlockKind.HELP_BLOCK_KIND_PARAGRAPH -> lines.firstOrNull()?.let {
            Text(markedLine(it), color = Color.White.copy(alpha = 0.9f), fontSize = 15.sp, lineHeight = 22.sp)
        }
        else -> Unit
    }
}

@Composable
private fun HelpInfoRow(label: String, value: String) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 13.dp),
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
private fun HelpActionRow(label: String, warn: Boolean = false, rtl: Boolean = false, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 16.dp, vertical = 15.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            label,
            Modifier.weight(1f),
            color = if (warn) Join else Color.White,
            fontSize = 15.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.width(12.dp))
        Icon(
            painterResource(R.drawable.icon_caret_down),
            null,
            Modifier.size(18.dp).graphicsLayer { rotationZ = if (rtl) 90f else -90f },
            tint = if (warn) Join.copy(alpha = 0.8f) else Muted,
        )
    }
}
