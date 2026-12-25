package streams.phone.mine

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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.Account
import contract.ActionCommand
import contract.ActionSignOut
import contract.Address
import contract.CommandClearHistory
import contract.CommandSetting
import contract.ProfileSettings
import contract.SettingKey
import contract.contractJson
import streams.phone.BottomBar
import streams.phone.WidthClass
import streams.phone.pageEdge
import streams.phone.phoneBottomBar
import streams.phone.widthClass
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Accent
import streams.shared.Back
import streams.shared.Corner
import streams.shared.Face
import streams.shared.Join
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.read
import streams.shared.says
import streams.shared.saysItsWords

private enum class ConfirmKind { CLEAR_HISTORY, SIGN_OUT, SIGN_OUT_EVERYWHERE }

/**
 * Personal hub on phones and tablets: active profile switcher, offline Downloads shortcut,
 * playback/subtitle settings with live preview, viewing history control, and account/sign-out.
 */
@Composable
fun MineScreen(
    shell: Shell,
    seen: Seen,
    openDownloads: (() -> Unit)? = null,
) {
    val words = seen.words
    fun word(key: String) = words[key]?.takeIf { it.isNotBlank() }
        ?: seen.offlineWords[key].orEmpty()

    val signedIn = seen.profiles.isNotEmpty()
    val person = seen.profiles.firstOrNull { it.id == seen.active } ?: seen.profiles.firstOrNull()
    val canEditSettings = signedIn && person?.kids != true
    val edge = pageEdge().dp
    val expanded = widthClass() == WidthClass.EXPANDED
    val layoutDirection = LocalLayoutDirection.current

    var autoplayNext by remember { mutableStateOf(true) }
    var autoplayPreviews by remember { mutableStateOf(true) }
    var subSize by remember { mutableStateOf("1") }
    var subColor by remember { mutableStateOf("#ffffff") }
    var subBg by remember { mutableStateOf("none") }
    var historyCleared by remember { mutableStateOf(false) }
    var account by remember { mutableStateOf<Account?>(null) }
    var confirm by remember { mutableStateOf<ConfirmKind?>(null) }

    LaunchedEffect(seen.active, signedIn) {
        historyCleared = false
        if (!signedIn) return@LaunchedEffect
        shell.read("/v1/profiles/me/settings")?.let { text ->
            runCatching { contractJson.decodeFromString(ProfileSettings.serializer(), text) }.getOrNull()?.let { loaded ->
                autoplayNext = loaded.autoplayNext
                autoplayPreviews = loaded.autoplayPreviews
                loaded.subtitleStyle?.let { style ->
                    subSize = style["size"] ?: "1"
                    subColor = style["color"] ?: "#ffffff"
                    subBg = style["background"] ?: "none"
                }
            }
        }
        shell.read("/v1/account")?.let { text ->
            account = runCatching { contractJson.decodeFromString(Account.serializer(), text) }.getOrNull()
        }
    }

    fun sendSetting(key: SettingKey, value: String) {
        shell.act(ActionCommand(command = CommandSetting(key = key, value = value)))
    }

    fun sendSubtitleStyle(size: String, color: String, bg: String) {
        sendSetting(SettingKey.SUBTITLE_STYLE, """{"size":"$size","color":"$color","background":"$bg"}""")
    }

    BackHandler {
        if (confirm != null) confirm = null else shell.back()
    }

    val title = seen.nav.firstOrNull { it.screen.value == "mine" }?.label?.takeIf { it.isNotBlank() }
        ?: word("nav.mine").ifBlank { word("settings.title") }

    val profileAndAccountColumn: @Composable () -> Unit = {
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            // Profile & Downloads card
            val cardShape = RoundedCornerShape(Corner.CARD.dp)
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(cardShape)
                    .background(Plate)
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                if (person != null) {
                    Row(
                        Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        Face(
                            person = person,
                            server = seen.server,
                            modifier = Modifier.size(56.dp),
                            shape = RoundedCornerShape(Corner.CARD.dp),
                            fontSize = 24.sp,
                        )
                        Column(Modifier.weight(1f)) {
                            Text(
                                person.name,
                                color = Color.White,
                                fontSize = 18.sp,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            if (person.kids) {
                                Text(word("profile.badge.kids"), color = Muted, fontSize = 13.sp)
                            }
                        }
                    }
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(Corner.BUTTON.dp))
                            .background(Raised)
                            .clickable { shell.go(Address.PROFILES) }
                            .saysItsWords()
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Icon(painterResource(R.drawable.icon_person), null, Modifier.size(20.dp), tint = Color.White)
                        Text(word("menu.switch"), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
                if (openDownloads != null) {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(Corner.BUTTON.dp))
                            .background(Raised)
                            .clickable(onClick = openDownloads)
                            .saysItsWords()
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Icon(painterResource(R.drawable.icon_download), null, Modifier.size(20.dp), tint = Color.White)
                        Text(word("downloads.title"), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
            }

            // Account & Sign Out card
            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(cardShape)
                    .background(Plate)
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(word("settings.account"), color = Muted, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                if (signedIn) {
                    account?.email?.takeIf { it.isNotBlank() }?.let { email ->
                        MineInfoRow(word("settings.account_email"), email)
                    }
                    val fullName = listOfNotNull(account?.firstName, account?.lastName).joinToString(" ").trim()
                    if (fullName.isNotEmpty()) {
                        MineInfoRow(word("settings.account_name"), fullName)
                    }
                }
                if (seen.server.isNotBlank()) {
                    MineInfoRow(word("help.server"), seen.server)
                }
                Spacer(Modifier.height(4.dp))
                if (signedIn) {
                    MineActionRow(
                        label = word("menu.sign_out"),
                        value = "",
                        warn = true,
                        onClick = { confirm = ConfirmKind.SIGN_OUT },
                    )
                    MineActionRow(
                        label = word("settings.sign_out_everywhere"),
                        value = "",
                        warn = true,
                        onClick = { confirm = ConfirmKind.SIGN_OUT_EVERYWHERE },
                    )
                } else {
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(Corner.BUTTON.dp))
                            .background(Accent)
                            .clickable { shell.go(Address.SIGN_IN) }
                            .saysItsWords()
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(word("door.sign_in"), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }
    }

    val settingsColumn: @Composable () -> Unit = {
        if (canEditSettings) {
            val cardShape = RoundedCornerShape(Corner.CARD.dp)
            val onWord = word("settings.on")
            val offWord = word("settings.off")
            val sizeWord = when (subSize) {
                "0" -> word("settings.size_small")
                "2" -> word("settings.size_large")
                else -> word("settings.size_medium")
            }
            val colorWord = if (subColor.lowercase() == "#ffff00") word("settings.color_yellow") else word("settings.color_white")
            val bgWord = if (subBg == "black") word("settings.bg_black") else word("settings.bg_none")

            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Column(
                    Modifier
                        .fillMaxWidth()
                        .clip(cardShape)
                        .background(Plate)
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(word("settings.playback"), color = Muted, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                    MineActionRow(
                        label = word("settings.autoplay_next"),
                        value = if (autoplayNext) onWord else offWord,
                        onClick = {
                            autoplayNext = !autoplayNext
                            sendSetting(SettingKey.AUTOPLAY_NEXT, autoplayNext.toString())
                        },
                    )
                    MineActionRow(
                        label = word("settings.autoplay_previews"),
                        value = if (autoplayPreviews) onWord else offWord,
                        onClick = {
                            autoplayPreviews = !autoplayPreviews
                            sendSetting(SettingKey.AUTOPLAY_PREVIEWS, autoplayPreviews.toString())
                        },
                    )
                }

                Column(
                    Modifier
                        .fillMaxWidth()
                        .clip(cardShape)
                        .background(Plate)
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(word("settings.subtitles"), color = Muted, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                    MineActionRow(
                        label = word("settings.subtitle_size"),
                        value = sizeWord,
                        onClick = {
                            subSize = when (subSize) {
                                "0" -> "1"
                                "1" -> "2"
                                else -> "0"
                            }
                            sendSubtitleStyle(subSize, subColor, subBg)
                        },
                    )
                    MineActionRow(
                        label = word("settings.subtitle_color"),
                        value = colorWord,
                        onClick = {
                            subColor = if (subColor.lowercase() == "#ffff00") "#ffffff" else "#ffff00"
                            sendSubtitleStyle(subSize, subColor, subBg)
                        },
                    )
                    MineActionRow(
                        label = word("settings.subtitle_background"),
                        value = bgWord,
                        onClick = {
                            subBg = if (subBg == "black") "none" else "black"
                            sendSubtitleStyle(subSize, subColor, subBg)
                        },
                    )
                    val previewSize = when (subSize) {
                        "0" -> 13.sp
                        "2" -> 21.sp
                        else -> 17.sp
                    }
                    val previewInk = if (subColor.lowercase() == "#ffff00") Color(0xFFFFFF00) else Color.White
                    val previewBg = if (subBg == "black") Color.Black.copy(alpha = 0.9f) else Color.Transparent
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .height(64.dp)
                            .clip(RoundedCornerShape(Corner.FIELD.dp))
                            .background(Raised),
                        contentAlignment = Alignment.Center,
                    ) {
                        Box(
                            Modifier
                                .clip(RoundedCornerShape(Corner.CHIP.dp))
                                .background(previewBg)
                                .padding(horizontal = 12.dp, vertical = 4.dp),
                        ) {
                            Text(
                                word("settings.subtitle_preview"),
                                color = previewInk,
                                fontSize = previewSize,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }

                Column(
                    Modifier
                        .fillMaxWidth()
                        .clip(cardShape)
                        .background(Plate)
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(word("settings.history"), color = Muted, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                    MineActionRow(
                        label = word("settings.clear_history"),
                        value = if (historyCleared) word("settings.cleared") else "",
                        onClick = { confirm = ConfirmKind.CLEAR_HISTORY },
                    )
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
                    .height(52.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier
                        .padding(start = 4.dp)
                        .size(48.dp)
                        .clickable { shell.back() }
                        .says(word("common.back")),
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
                Text(
                    title,
                    color = Color.White,
                    fontSize = 22.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            Box(
                Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .verticalScroll(rememberScrollState()),
                contentAlignment = Alignment.TopCenter,
            ) {
                if (expanded) {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .widthIn(max = 1120.dp)
                            .padding(start = edge, end = edge, top = 12.dp, bottom = 24.dp),
                        horizontalArrangement = Arrangement.spacedBy(24.dp),
                        verticalAlignment = Alignment.Top,
                    ) {
                        Box(Modifier.weight(0.45f)) { profileAndAccountColumn() }
                        if (canEditSettings) {
                            Box(Modifier.weight(0.55f)) { settingsColumn() }
                        }
                    }
                } else {
                    Column(
                        Modifier
                            .fillMaxWidth()
                            .widthIn(max = 680.dp)
                            .padding(start = edge, end = edge, top = 12.dp, bottom = 24.dp),
                        verticalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        profileAndAccountColumn()
                        settingsColumn()
                    }
                }
            }

            Box(
                Modifier
                    .fillMaxWidth()
                    .padding(top = 6.dp, bottom = 9.dp),
                contentAlignment = Alignment.Center,
            ) {
                BottomBar(
                    phoneBottomBar(shell, seen, activeScreen = "mine", openDownloads = openDownloads),
                )
            }
        }

        confirm?.let { pending ->
            val (prompt, yesLabel) = when (pending) {
                ConfirmKind.CLEAR_HISTORY -> word("settings.clear_history.ask") to word("settings.clear_history")
                ConfirmKind.SIGN_OUT -> word("menu.sign_out.ask") to word("menu.sign_out")
                ConfirmKind.SIGN_OUT_EVERYWHERE -> word("settings.sign_out_everywhere.ask") to word("settings.sign_out_everywhere")
            }
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.72f))
                    .padding(horizontal = edge),
                contentAlignment = Alignment.Center,
            ) {
                val shape = RoundedCornerShape(Corner.PANEL.dp)
                Column(
                    Modifier
                        .fillMaxWidth()
                        .widthIn(max = 420.dp)
                        .clip(shape)
                        .background(Plate)
                        .border(1.dp, Color.White.copy(alpha = 0.14f), shape)
                        .padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(16.dp),
                ) {
                    Text(prompt, color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.End),
                    ) {
                        Box(
                            Modifier
                                .clip(RoundedCornerShape(Corner.BUTTON.dp))
                                .background(Raised)
                                .clickable { confirm = null }
                                .saysItsWords()
                                .padding(horizontal = 16.dp, vertical = 10.dp),
                        ) {
                            Text(word("common.cancel"), color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                        }
                        Box(
                            Modifier
                                .clip(RoundedCornerShape(Corner.BUTTON.dp))
                                .background(Accent)
                                .clickable {
                                    confirm = null
                                    when (pending) {
                                        ConfirmKind.CLEAR_HISTORY -> {
                                            historyCleared = true
                                            shell.act(ActionCommand(command = CommandClearHistory))
                                        }
                                        ConfirmKind.SIGN_OUT -> shell.act(ActionSignOut(everywhere = false))
                                        ConfirmKind.SIGN_OUT_EVERYWHERE -> shell.act(ActionSignOut(everywhere = true))
                                    }
                                }
                                .saysItsWords()
                                .padding(horizontal = 16.dp, vertical = 10.dp),
                        ) {
                            Text(yesLabel, color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun MineInfoRow(label: String, value: String) {
    Row(
        Modifier.fillMaxWidth().padding(vertical = 4.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = Muted, fontSize = 14.sp)
        Spacer(Modifier.width(12.dp))
        Text(value, color = Color.White, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun MineActionRow(
    label: String,
    value: String,
    warn: Boolean = false,
    onClick: () -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Corner.BUTTON.dp))
            .background(Raised)
            .clickable(onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 14.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            label,
            Modifier.weight(1f),
            color = if (warn) Join else Color.White,
            fontSize = 15.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (value.isNotEmpty()) {
            Spacer(Modifier.width(12.dp))
            Text(value, color = Muted, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1)
        }
    }
}
