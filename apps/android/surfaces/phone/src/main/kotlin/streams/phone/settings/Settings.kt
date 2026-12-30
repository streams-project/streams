package streams.phone.settings

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.Address
import contract.v1.Account
import contract.v1.Confirm
import contract.v1.DeviceList
import contract.v1.DeviceSession
import contract.v1.Language
import contract.v1.LanguageList
import contract.v1.Profile
import contract.v1.ProfileSettings
import contract.v1.SettingKey
import kotlinx.coroutines.launch
import streams.phone.WidthClass
import streams.phone.pageEdge
import streams.phone.profiles.EditProfile
import streams.phone.widthClass
import streams.ports.ActionCommand
import streams.ports.ActionSignOut
import streams.ports.CommandClearHistory
import streams.ports.CommandSetting
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.readOrNull
import streams.shared.Accent
import streams.shared.PhoneBack as Back
import streams.shared.Corner
import streams.shared.Face
import streams.shared.Join
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.askStatus
import streams.shared.read
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.sendStatus

private enum class ConfirmKind {
    CLEAR_HISTORY,
    SIGN_OUT,
    SIGN_OUT_EVERYWHERE,
    SIGN_OUT_OTHERS,
    REMOVE_DEVICE,
    DELETE_ACCOUNT,
}
private enum class LanguageTarget { AUDIO, SUBTITLE }

private sealed interface PendingStepUp {
    data object LoadDevices : PendingStepUp
    data object RemoveOtherDevices : PendingStepUp
    data class RemoveDevice(val id: String) : PendingStepUp
    data object DeleteAccount : PendingStepUp
}

private val SubtitlePreviewBackdrop = Brush.verticalGradient(
    0f to Color(0xFF1F3859),
    0.52f to Color(0xFF17273F),
    1f to Color(0xFF0D1422),
)

private val Hairline = Color.White.copy(alpha = 0.08f)

/**
 * Separate App Settings & Account screen (`Address.SETTINGS`), styled to match Netflix Android's
 * App Settings & Subtitle Appearance (`android_app_settings.png`, `android_subtitle_appearance.png`):
 * bold white section headings outside flat `Plate` cards, hairline dividers, real Switches,
 * trailing RTL chevrons, 16:9 dark Subtitle preview with `A / A / A` segmented size selector and
 * color chips, viewing history, signed-in devices, and outlined destructive account deletion.
 */
@Composable
fun SettingsScreen(
    shell: Shell,
    seen: Seen,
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
    val rtl = layoutDirection == LayoutDirection.Rtl
    val scope = rememberCoroutineScope()

    var autoplayNext by remember { mutableStateOf(true) }
    var autoplayPreviews by remember { mutableStateOf(true) }
    var audioLang by remember { mutableStateOf<String?>(null) }
    var subLang by remember { mutableStateOf<String?>(null) }
    var subSize by remember { mutableStateOf("1") }
    var subColor by remember { mutableStateOf("#ffffff") }
    var subBg by remember { mutableStateOf("none") }
    var historyCleared by remember { mutableStateOf(false) }
    var languages by remember { mutableStateOf<List<Language>>(emptyList()) }
    var devices by remember { mutableStateOf<List<DeviceSession>>(emptyList()) }
    var account by remember { mutableStateOf<Account?>(null) }
    var confirm by remember { mutableStateOf<ConfirmKind?>(null) }
    var removeDevice by remember { mutableStateOf<DeviceSession?>(null) }
    var langPicker by remember { mutableStateOf<LanguageTarget?>(null) }
    var stepUpPending by remember { mutableStateOf<PendingStepUp?>(null) }
    var stepUpPassword by remember { mutableStateOf("") }
    var stepUpBusy by remember { mutableStateOf(false) }
    var stepUpError by remember { mutableStateOf<String?>(null) }
    var editingProfile by remember { mutableStateOf<Profile?>(null) }

    fun requestStepUp(pending: PendingStepUp) {
        stepUpPending = pending
        stepUpPassword = ""
        stepUpError = null
    }

    suspend fun loadDevices() {
        val reply = shell.askStatus("/v1/devices")
        when {
            reply.status in 200..299 -> {
                readOrNull { DeviceList.parseFrom(reply.body) }?.let { list ->
                    devices = list.devicesList
                }
            }
            reply.status == 403 -> requestStepUp(PendingStepUp.LoadDevices)
        }
    }

    suspend fun removeDeviceById(id: String) {
        val reply = shell.sendStatus("DELETE", "/v1/devices?id=$id")
        when {
            reply.status in 200..299 -> loadDevices()
            reply.status == 403 -> requestStepUp(PendingStepUp.RemoveDevice(id))
        }
    }

    suspend fun removeOtherDevices() {
        val reply = shell.sendStatus("DELETE", "/v1/devices")
        when {
            reply.status in 200..299 -> loadDevices()
            reply.status == 403 -> requestStepUp(PendingStepUp.RemoveOtherDevices)
        }
    }

    suspend fun deleteAccount() {
        val reply = shell.sendStatus("DELETE", "/v1/account")
        when {
            reply.status in 200..299 -> shell.act(ActionSignOut(everywhere = true))
            reply.status == 403 -> requestStepUp(PendingStepUp.DeleteAccount)
        }
    }

    fun submitStepUp() {
        val pending = stepUpPending ?: return
        if (stepUpPassword.isBlank() || stepUpBusy) return
        stepUpBusy = true
        stepUpError = null
        scope.launch {
            val body = Confirm.newBuilder().setPassword(stepUpPassword).build().toByteArray()
            val reply = shell.sendStatus("POST", "/v1/auth/confirm", body)
            stepUpBusy = false
            stepUpPassword = ""
            if (reply.status in 200..299) {
                stepUpPending = null
                stepUpError = null
                when (pending) {
                    PendingStepUp.LoadDevices -> loadDevices()
                    PendingStepUp.RemoveOtherDevices -> removeOtherDevices()
                    is PendingStepUp.RemoveDevice -> removeDeviceById(pending.id)
                    PendingStepUp.DeleteAccount -> deleteAccount()
                }
            } else {
                stepUpError = word("error.sign_in")
            }
        }
    }

    LaunchedEffect(seen.active, signedIn) {
        historyCleared = false
        shell.read("/v1/languages", LanguageList::parseFrom)?.let { list ->
            languages = list.languagesList
        }
        if (!signedIn) return@LaunchedEffect
        shell.read("/v1/profiles/me/settings", ProfileSettings::parseFrom)?.let { loaded ->
            autoplayNext = loaded.autoplayNext
            autoplayPreviews = loaded.autoplayPreviews
            audioLang = loaded.takeIf { it.hasAudioLanguage() }?.audioLanguage
            subLang = loaded.takeIf { it.hasSubtitleLanguage() }?.subtitleLanguage
            loaded.subtitleStyleMap.takeIf { it.isNotEmpty() }?.let { style ->
                subSize = style["size"] ?: "1"
                subColor = style["color"] ?: "#ffffff"
                subBg = style["background"] ?: "none"
            }
        }
        if (canEditSettings) {
            loadDevices()
        }
        shell.read("/v1/account", Account::parseFrom)?.let { loaded ->
            account = loaded
        }
    }

    fun sendSetting(key: SettingKey, value: String) {
        shell.act(ActionCommand(command = CommandSetting(key = key, value = value)))
    }

    fun sendSubtitleStyle(size: String, color: String, bg: String) {
        sendSetting(SettingKey.SETTING_KEY_SUBTITLE_STYLE, """{"size":"$size","color":"$color","background":"$bg"}""")
    }

    fun languageLabel(code: String?, isSubtitle: Boolean): String {
        if (code.isNullOrBlank()) {
            return if (isSubtitle) word("player.subtitles_off") else word("language.name").ifBlank { seen.language.ifBlank { "en" } }
        }
        return languages.firstOrNull { it.code == code }?.name ?: code
    }

    BackHandler {
        when {
            editingProfile != null -> editingProfile = null
            stepUpPending != null -> {
                stepUpPending = null
                stepUpPassword = ""
                stepUpError = null
            }
            confirm != null -> {
                confirm = null
                removeDevice = null
            }
            langPicker != null -> langPicker = null
            else -> shell.back()
        }
    }

    val editTarget = editingProfile
    if (editTarget != null) {
        EditProfile(
            shell = shell,
            seen = seen,
            start = editTarget,
            leave = { editingProfile = null },
        )
        return
    }

    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    val buttonShape = RoundedCornerShape(Corner.BUTTON.dp)

    val playbackAndSubtitlesColumn: @Composable () -> Unit = {
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            if (canEditSettings) {
                // Active profile scope card (08-account-settings-hierarchy-android.md).
                if (person != null) {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clip(cardShape)
                            .background(Plate)
                            .border(1.dp, Hairline, cardShape)
                            .padding(14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        Face(
                            person = person,
                            server = seen.server,
                            modifier = Modifier.size(48.dp),
                            shape = cardShape,
                            fontSize = 20.sp,
                        )
                        Column(Modifier.weight(1f)) {
                            Text(
                                person.name,
                                color = Color.White,
                                fontSize = 16.sp,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Text(
                                word("profile.edit"),
                                color = Muted,
                                fontSize = 13.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Box(
                            Modifier
                                .size(48.dp)
                                .clip(buttonShape)
                                .background(Raised)
                                .clickable { editingProfile = person }
                                .says(word("profile.edit")),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(painterResource(R.drawable.icon_pencil), null, Modifier.size(18.dp), tint = Color.White)
                        }
                    }
                }

                // Playback section (bold white heading outside card + real Switch controls)
                SettingsSection(word("settings.playback")) {
                    SettingsToggleRow(
                        label = word("settings.autoplay_next"),
                        checked = autoplayNext,
                        stateLabel = if (autoplayNext) word("settings.on") else word("settings.off"),
                        onToggle = {
                            autoplayNext = !autoplayNext
                            sendSetting(SettingKey.SETTING_KEY_AUTOPLAY_NEXT, autoplayNext.toString())
                        },
                    )
                    SettingsDivider()
                    SettingsToggleRow(
                        label = word("settings.autoplay_previews"),
                        checked = autoplayPreviews,
                        stateLabel = if (autoplayPreviews) word("settings.on") else word("settings.off"),
                        onToggle = {
                            autoplayPreviews = !autoplayPreviews
                            sendSetting(SettingKey.SETTING_KEY_AUTOPLAY_PREVIEWS, autoplayPreviews.toString())
                        },
                    )
                }

                // Languages section
                if (languages.isNotEmpty()) {
                    SettingsSection(word("settings.languages")) {
                        SettingsNavRow(
                            label = word("settings.audio_language"),
                            subtitle = languageLabel(audioLang, isSubtitle = false),
                            rtl = rtl,
                            onClick = { langPicker = LanguageTarget.AUDIO },
                        )
                        SettingsDivider()
                        SettingsNavRow(
                            label = word("settings.subtitle_language"),
                            subtitle = languageLabel(subLang, isSubtitle = true),
                            rtl = rtl,
                            onClick = { langPicker = LanguageTarget.SUBTITLE },
                        )
                    }
                }

                // Subtitles appearance section (matching android_subtitle_appearance.png)
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        word("settings.subtitles"),
                        color = Color.White,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    val previewSp = when (subSize) {
                        "0" -> 13.sp
                        "2" -> 19.sp
                        else -> 16.sp
                    }
                    val previewInk = if (subColor == "#ffff00") Color(0xFFFFFF00) else Color.White
                    val previewBg = if (subBg == "black" || subBg == "#000000") Color.Black else Color.Transparent
                    // Dark atmospheric preview box (compact on tablet so preview sits above the fold)
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .height(if (expanded) 104.dp else 136.dp)
                            .clip(cardShape)
                            .background(SubtitlePreviewBackdrop)
                            .border(1.dp, Hairline, cardShape)
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        contentAlignment = Alignment.BottomCenter,
                    ) {
                        Text(
                            word("settings.subtitle_preview"),
                            Modifier
                                .background(previewBg, RoundedCornerShape((Corner.CHIP / 3).dp))
                                .padding(horizontal = 10.dp, vertical = 4.dp),
                            color = previewInk,
                            fontSize = previewSp,
                            fontWeight = FontWeight.SemiBold,
                            textAlign = TextAlign.Center,
                        )
                    }
                    Column(
                        Modifier
                            .fillMaxWidth()
                            .clip(cardShape)
                            .background(Plate)
                            .border(1.dp, Hairline, cardShape),
                    ) {
                        // Text size segmented A / A / A selector
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                word("settings.subtitle_size"),
                                color = Color.White,
                                fontSize = 15.sp,
                                fontWeight = FontWeight.SemiBold,
                                modifier = Modifier.weight(1f),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            Row(
                                Modifier
                                    .clip(RoundedCornerShape(Corner.CHIP.dp))
                                    .background(Back)
                                    .border(1.dp, Hairline, RoundedCornerShape(Corner.CHIP.dp)),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                SubtitleSizeChip(
                                    sampleSize = 12.sp,
                                    label = word("settings.size_small"),
                                    selected = subSize == "0",
                                    chosenState = word("say.chosen"),
                                    onClick = {
                                        subSize = "0"
                                        sendSubtitleStyle(subSize, subColor, subBg)
                                    },
                                )
                                SubtitleSizeChip(
                                    sampleSize = 16.sp,
                                    label = word("settings.size_medium"),
                                    selected = subSize == "1",
                                    chosenState = word("say.chosen"),
                                    onClick = {
                                        subSize = "1"
                                        sendSubtitleStyle(subSize, subColor, subBg)
                                    },
                                )
                                SubtitleSizeChip(
                                    sampleSize = 20.sp,
                                    label = word("settings.size_large"),
                                    selected = subSize == "2",
                                    chosenState = word("say.chosen"),
                                    onClick = {
                                        subSize = "2"
                                        sendSubtitleStyle(subSize, subColor, subBg)
                                    },
                                )
                            }
                        }
                        SettingsDivider()
                        // Text color row with visual color swatch chip (clicking toggles White <-> Yellow)
                        val isYellow = subColor == "#ffff00"
                        SettingsChipRow(
                            label = word("settings.subtitle_color"),
                            chipText = if (isYellow) word("settings.color_yellow") else word("settings.color_white"),
                            chipFill = if (isYellow) Color(0xFFFFFF00) else Color.White,
                            chipInk = Color.Black,
                            onClick = {
                                subColor = if (isYellow) "#ffffff" else "#ffff00"
                                sendSubtitleStyle(subSize, subColor, subBg)
                            },
                        )
                        SettingsDivider()
                        // Background row with visual swatch chip
                        val isBlackBg = subBg == "black" || subBg == "#000000"
                        SettingsChipRow(
                            label = word("settings.subtitle_background"),
                            chipText = if (isBlackBg) word("settings.bg_black") else word("settings.bg_none"),
                            chipFill = if (isBlackBg) Color.Black else Raised,
                            chipInk = Color.White,
                            onClick = {
                                subBg = if (isBlackBg) "none" else "black"
                                sendSubtitleStyle(subSize, subColor, subBg)
                            },
                        )
                    }
                }

                // Viewing History section
                SettingsSection(word("settings.history")) {
                    SettingsNavRow(
                        label = word("settings.clear_history"),
                        subtitle = if (historyCleared) word("settings.cleared") else "",
                        rtl = rtl,
                        onClick = { confirm = ConfirmKind.CLEAR_HISTORY },
                    )
                }
            }
        }
    }

    val accountAndDevicesColumn: @Composable () -> Unit = {
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            if (canEditSettings && devices.isNotEmpty()) {
                SettingsSection(word("settings.devices")) {
                    devices.forEachIndexed { idx, dev ->
                        if (idx > 0) SettingsDivider()
                        val tag = if (dev.current) word("settings.device_this") else word("settings.device_remove")
                        SettingsNavRow(
                            label = dev.name.ifBlank { dev.id },
                            subtitle = tag,
                            warn = !dev.current,
                            showChevron = !dev.current,
                            rtl = rtl,
                            onClick = {
                                if (!dev.current) {
                                    removeDevice = dev
                                    confirm = ConfirmKind.REMOVE_DEVICE
                                }
                            },
                        )
                    }
                    if (devices.any { !it.current }) {
                        SettingsDivider()
                        SettingsNavRow(
                            label = word("settings.devices_sign_out_others"),
                            subtitle = "",
                            warn = true,
                            rtl = rtl,
                            onClick = { confirm = ConfirmKind.SIGN_OUT_OTHERS },
                        )
                    }
                }
            }

            // Account & Sign Out
            SettingsSection(word("settings.account")) {
                var hasInfoAbove = false
                if (signedIn && canEditSettings) {
                    account?.email?.takeIf { it.isNotBlank() }?.let { email ->
                        SettingsInfoRow(word("settings.account_email"), email)
                        hasInfoAbove = true
                    }
                    val fullName = listOfNotNull(
                        account?.takeIf { it.hasFirstName() }?.firstName,
                        account?.takeIf { it.hasLastName() }?.lastName,
                    ).joinToString(" ").trim()
                    if (fullName.isNotEmpty()) {
                        if (hasInfoAbove) SettingsDivider()
                        SettingsInfoRow(word("settings.account_name"), fullName)
                        hasInfoAbove = true
                    }
                }
                if (seen.server.isNotBlank()) {
                    if (hasInfoAbove) SettingsDivider()
                    SettingsInfoRow(word("help.server"), seen.server)
                    hasInfoAbove = true
                }
                if (canEditSettings) {
                    if (hasInfoAbove) SettingsDivider()
                    SettingsNavRow(
                        label = word("settings.pair_tv"),
                        subtitle = "",
                        rtl = rtl,
                        onClick = { shell.go(Address.ACTIVATE) },
                    )
                    hasInfoAbove = true
                }
                if (hasInfoAbove) SettingsDivider()
                SettingsNavRow(
                    label = word("menu.help"),
                    subtitle = "",
                    rtl = rtl,
                    onClick = { shell.go(Address.HELP) },
                )
                if (signedIn) {
                    SettingsDivider()
                    SettingsNavRow(
                        label = word("menu.sign_out"),
                        subtitle = "",
                        rtl = rtl,
                        onClick = { confirm = ConfirmKind.SIGN_OUT },
                    )
                    if (canEditSettings) {
                        SettingsDivider()
                        SettingsNavRow(
                            label = word("settings.sign_out_everywhere"),
                            subtitle = "",
                            warn = true,
                            rtl = rtl,
                            onClick = { confirm = ConfirmKind.SIGN_OUT_EVERYWHERE },
                        )
                    }
                } else {
                    SettingsDivider()
                    Box(Modifier.padding(16.dp)) {
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .clip(buttonShape)
                                .background(Accent)
                                .clickable { shell.go(Address.SIGN_IN) }
                                .saysItsWords()
                                .padding(vertical = 13.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(word("door.sign_in"), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }

            // Outlined destructive bottom button for Delete Account (per REF/08).
            if (signedIn && canEditSettings) {
                Box(
                    Modifier
                        .fillMaxWidth()
                        .clip(cardShape)
                        .border(1.dp, Join.copy(alpha = 0.72f), cardShape)
                        .clickable { confirm = ConfirmKind.DELETE_ACCOUNT }
                        .saysItsWords()
                        .padding(vertical = 15.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        word("settings.delete_account"),
                        color = Join,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Bold,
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
                    .padding(horizontal = 4.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier
                        .size(48.dp)
                        .clip(buttonShape)
                        .clickable { shell.back() }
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
                Text(
                    word("settings.title"),
                    Modifier.weight(1f).padding(end = 16.dp),
                    color = Color.White,
                    fontSize = 22.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            if (stepUpPending != null) {
                Column(
                    Modifier
                        .fillMaxWidth()
                        .imePadding()
                        .padding(horizontal = edge, vertical = 8.dp)
                        .clip(cardShape)
                        .background(Plate)
                        .border(1.dp, Accent.copy(alpha = 0.6f), cardShape)
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(
                        word("settings.confirm_identity"),
                        color = Color.White,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    OutlinedTextField(
                        value = stepUpPassword,
                        onValueChange = {
                            stepUpPassword = it
                            stepUpError = null
                        },
                        modifier = Modifier.fillMaxWidth(),
                        label = { Text(word("signin.password")) },
                        singleLine = true,
                        enabled = !stepUpBusy,
                        shape = RoundedCornerShape(Corner.FIELD.dp),
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedContainerColor = Raised,
                            unfocusedContainerColor = Raised,
                            focusedTextColor = Color.White,
                            unfocusedTextColor = Color.White,
                            focusedBorderColor = Accent,
                            unfocusedBorderColor = Color.White.copy(alpha = 0.22f),
                            focusedLabelColor = Color.White,
                            unfocusedLabelColor = Muted,
                            cursorColor = Color.White,
                        ),
                        visualTransformation = PasswordVisualTransformation(),
                        keyboardOptions = KeyboardOptions(
                            keyboardType = KeyboardType.Password,
                            imeAction = ImeAction.Done,
                        ),
                        keyboardActions = KeyboardActions(onDone = { submitStepUp() }),
                    )
                    stepUpError?.takeIf { it.isNotBlank() }?.let { message ->
                        Text(message, color = Join, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                    }
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Box(
                            Modifier
                                .weight(1f)
                                .clip(buttonShape)
                                .background(Raised)
                                .clickable(enabled = !stepUpBusy) {
                                    stepUpPending = null
                                    stepUpPassword = ""
                                    stepUpError = null
                                }
                                .saysItsWords()
                                .padding(vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(word("common.cancel"), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                        }
                        Box(
                            Modifier
                                .weight(1f)
                                .clip(buttonShape)
                                .background(Accent)
                                .clickable(enabled = !stepUpBusy && stepUpPassword.isNotBlank()) {
                                    submitStepUp()
                                }
                                .saysItsWords()
                                .padding(vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(word("common.done"), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }

            Column(
                Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = edge)
                    .padding(top = 8.dp, bottom = 28.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                if (expanded && canEditSettings) {
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(24.dp),
                        verticalAlignment = Alignment.Top,
                    ) {
                        Box(Modifier.weight(1f)) { playbackAndSubtitlesColumn() }
                        Box(Modifier.weight(1f)) { accountAndDevicesColumn() }
                    }
                } else {
                    if (canEditSettings) playbackAndSubtitlesColumn()
                    accountAndDevicesColumn()
                }
            }
        }

        // Language picker modal
        val activePicker = langPicker
        if (activePicker != null) {
            val isSub = activePicker == LanguageTarget.SUBTITLE
            val current = if (isSub) subLang else audioLang
            val heading = word(if (isSub) "settings.subtitle_language" else "settings.audio_language")
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.78f))
                    .padding(24.dp),
                contentAlignment = Alignment.Center,
            ) {
                Column(
                    Modifier
                        .fillMaxWidth()
                        .widthIn(max = 440.dp)
                        .clip(cardShape)
                        .background(Plate)
                        .border(1.dp, Color.White.copy(alpha = 0.14f), cardShape)
                        .padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(heading, color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                    LazyColumn(
                        Modifier.fillMaxWidth().height(320.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        if (isSub) {
                            item(key = "off") {
                                LanguageRow(
                                    label = word("player.subtitles_off"),
                                    selected = current.isNullOrBlank(),
                                    onClick = {
                                        subLang = null
                                        sendSetting(SettingKey.SETTING_KEY_SUBTITLE_LANGUAGE, "")
                                        langPicker = null
                                    },
                                )
                            }
                        }
                        items(languages, key = { it.code }) { lang ->
                            LanguageRow(
                                label = lang.name,
                                selected = current == lang.code,
                                onClick = {
                                    if (isSub) {
                                        subLang = lang.code
                                        sendSetting(SettingKey.SETTING_KEY_SUBTITLE_LANGUAGE, lang.code)
                                    } else {
                                        audioLang = lang.code
                                        sendSetting(SettingKey.SETTING_KEY_AUDIO_LANGUAGE, lang.code)
                                    }
                                    langPicker = null
                                },
                            )
                        }
                    }
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .clip(buttonShape)
                            .background(Raised)
                            .clickable { langPicker = null }
                            .saysItsWords()
                            .padding(vertical = 12.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(word("common.cancel"), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
            }
        }

        // Confirmation dialog
        val activeConfirm = confirm
        if (activeConfirm != null) {
            val question = when (activeConfirm) {
                ConfirmKind.CLEAR_HISTORY -> word("settings.clear_history.ask")
                ConfirmKind.SIGN_OUT -> word("menu.sign_out.ask")
                ConfirmKind.SIGN_OUT_EVERYWHERE -> word("settings.sign_out_everywhere.ask_here")
                ConfirmKind.SIGN_OUT_OTHERS -> word("settings.devices_sign_out_others.ask")
                ConfirmKind.REMOVE_DEVICE -> word("settings.device_remove.ask")
                ConfirmKind.DELETE_ACCOUNT -> word("settings.delete_account.ask")
            }
            val confirmLabel = when (activeConfirm) {
                ConfirmKind.CLEAR_HISTORY -> word("settings.clear_history")
                ConfirmKind.SIGN_OUT -> word("menu.sign_out")
                ConfirmKind.SIGN_OUT_EVERYWHERE -> word("settings.sign_out_everywhere")
                ConfirmKind.SIGN_OUT_OTHERS -> word("settings.devices_sign_out_others")
                ConfirmKind.REMOVE_DEVICE -> word("settings.device_remove")
                ConfirmKind.DELETE_ACCOUNT -> word("settings.delete_account")
            }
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
                    Text(question, color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Box(
                            Modifier
                                .weight(1f)
                                .clip(buttonShape)
                                .background(Raised)
                                .clickable {
                                    confirm = null
                                    removeDevice = null
                                }
                                .saysItsWords()
                                .padding(vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(word("common.cancel"), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                        }
                        Box(
                            Modifier
                                .weight(1f)
                                .clip(buttonShape)
                                .background(if (activeConfirm == ConfirmKind.CLEAR_HISTORY) Accent else Join)
                                .clickable {
                                    when (activeConfirm) {
                                        ConfirmKind.CLEAR_HISTORY -> {
                                            shell.act(ActionCommand(command = CommandClearHistory))
                                            historyCleared = true
                                        }
                                        ConfirmKind.SIGN_OUT -> shell.act(ActionSignOut(everywhere = false))
                                        ConfirmKind.SIGN_OUT_EVERYWHERE -> shell.act(ActionSignOut(everywhere = true))
                                        ConfirmKind.SIGN_OUT_OTHERS -> scope.launch {
                                            removeOtherDevices()
                                        }
                                        ConfirmKind.REMOVE_DEVICE -> removeDevice?.let { target ->
                                            scope.launch {
                                                removeDeviceById(target.id)
                                            }
                                        }
                                        ConfirmKind.DELETE_ACCOUNT -> scope.launch {
                                            deleteAccount()
                                        }
                                    }
                                    confirm = null
                                    removeDevice = null
                                }
                                .saysItsWords()
                                .padding(vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                confirmLabel,
                                color = Color.White,
                                fontSize = 15.sp,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingsSection(
    title: String,
    content: @Composable () -> Unit,
) {
    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            title,
            color = Color.White,
            fontSize = 17.sp,
            fontWeight = FontWeight.Bold,
        )
        Column(
            Modifier
                .fillMaxWidth()
                .clip(cardShape)
                .background(Plate)
                .border(1.dp, Hairline, cardShape),
        ) {
            content()
        }
    }
}

@Composable
private fun SettingsDivider() {
    Box(Modifier.fillMaxWidth().height(1.dp).background(Hairline))
}

@Composable
private fun SettingsToggleRow(
    label: String,
    checked: Boolean,
    stateLabel: String,
    onToggle: () -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(onClick = onToggle)
            .saysItsWords(stateLabel)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            label,
            Modifier.weight(1f).padding(end = 12.dp),
            color = Color.White,
            fontSize = 15.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        Switch(
            checked = checked,
            onCheckedChange = null,
            colors = SwitchDefaults.colors(
                checkedThumbColor = Color.White,
                checkedTrackColor = Accent,
                uncheckedThumbColor = Color.White,
                uncheckedTrackColor = Raised,
                uncheckedBorderColor = Color.White.copy(alpha = 0.28f),
            ),
        )
    }
}

@Composable
private fun SettingsNavRow(
    label: String,
    subtitle: String,
    warn: Boolean = false,
    showChevron: Boolean = true,
    rtl: Boolean = false,
    onClick: () -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 16.dp, vertical = 13.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                label,
                color = if (warn) Join else Color.White,
                fontSize = 15.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (subtitle.isNotEmpty()) {
                Spacer(Modifier.height(2.dp))
                Text(
                    subtitle,
                    color = if (warn) Join.copy(alpha = 0.85f) else Muted,
                    fontSize = 13.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        if (showChevron) {
            Spacer(Modifier.width(12.dp))
            Icon(
                painterResource(R.drawable.icon_caret_down),
                null,
                Modifier.size(18.dp).graphicsLayer { rotationZ = if (rtl) 90f else -90f },
                tint = Muted,
            )
        }
    }
}

@Composable
private fun SubtitleSizeChip(
    sampleSize: TextUnit,
    label: String,
    selected: Boolean,
    chosenState: String,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(Corner.CHIP.dp)
    Box(
        Modifier
            .defaultMinSize(minWidth = 48.dp, minHeight = 40.dp)
            .clip(shape)
            .background(if (selected) Raised else Color.Transparent)
            .border(1.dp, if (selected) Color.White.copy(alpha = 0.55f) else Color.Transparent, shape)
            .clickable(onClick = onClick)
            .says(label, if (selected) chosenState else "")
            .padding(horizontal = 12.dp, vertical = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            "A",
            color = if (selected) Color.White else Muted,
            fontSize = sampleSize,
            fontWeight = FontWeight.Bold,
        )
    }
}

@Composable
private fun SettingsChipRow(
    label: String,
    chipText: String,
    chipFill: Color,
    chipInk: Color,
    onClick: () -> Unit,
) {
    val chipShape = RoundedCornerShape(Corner.CHIP.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            label,
            Modifier.weight(1f).padding(end = 12.dp),
            color = Color.White,
            fontSize = 15.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Box(
            Modifier
                .defaultMinSize(minWidth = 84.dp, minHeight = 36.dp)
                .clip(chipShape)
                .background(chipFill)
                .border(1.dp, Color.White.copy(alpha = 0.22f), chipShape)
                .padding(horizontal = 14.dp, vertical = 6.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                chipText,
                color = chipInk,
                fontSize = 14.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun LanguageRow(label: String, selected: Boolean, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Corner.CARD.dp))
            .background(if (selected) Accent else Raised)
            .clickable(onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            label,
            color = Color.White,
            fontSize = 15.sp,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (selected) {
            Icon(painterResource(R.drawable.icon_check), null, Modifier.size(18.dp), tint = Color.White)
        }
    }
}

@Composable
private fun SettingsInfoRow(label: String, value: String) {
    Row(
        Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 13.dp),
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
