package streams.phone.settings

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
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.Address
import contract.v1.Account
import contract.v1.Confirm
import contract.v1.DeviceClass
import contract.v1.DeviceList
import contract.v1.DeviceSession
import kotlinx.coroutines.launch
import streams.phone.downloads.StorageBar
import streams.ports.ActionDownloadsWifiOnly
import streams.ports.ActionSignOut
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.readOrNull
import streams.shared.Accent
import streams.shared.PhoneBack as Back
import streams.shared.Corner
import streams.shared.Join
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.askStatus
import streams.shared.fill
import streams.shared.number
import streams.shared.read
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.sendStatus

enum class SettingsPage { APP_SETTINGS, DEVICES, ACCOUNT, NETWORK }

private enum class ConfirmKind {
    SIGN_OUT,
    SIGN_OUT_EVERYWHERE,
    SIGN_OUT_OTHERS,
    REMOVE_DEVICE,
    DELETE_ACCOUNT,
}

private sealed interface PendingStepUp {
    data object LoadDevices : PendingStepUp
    data object RemoveOtherDevices : PendingStepUp
    data class RemoveDevice(val id: String) : PendingStepUp
    data object DeleteAccount : PendingStepUp
}

private val Hairline = Color.White.copy(alpha = 0.08f)

/**
 * App Settings (`Address.SETTINGS`) and its Device / Account / Network sub-pages, unified with
 * iPhone and Harmony on the real app split (capture `161809` / `161811` rounded row cards):
 * App Settings holds the phone's settings (Downloads, Devices, Network, About); per-profile
 * playback, languages, subtitle appearance, and viewing history live in `EditProfile`.
 */
@Composable
fun SettingsScreen(
    shell: Shell,
    seen: Seen,
    initialPage: SettingsPage = SettingsPage.APP_SETTINGS,
    onClose: (() -> Unit)? = null,
) {
    val words = seen.words
    fun word(key: String) = words[key]?.takeIf { it.isNotBlank() }
        ?: seen.offlineWords[key].orEmpty()

    val signedIn = seen.profiles.isNotEmpty()
    val person = seen.profiles.firstOrNull { it.id == seen.active } ?: seen.profiles.firstOrNull()
    val canManage = signedIn && person?.kids != true
    val scope = rememberCoroutineScope()

    var stack by remember(initialPage) { mutableStateOf(listOf(initialPage)) }
    val page = stack.last()
    fun push(next: SettingsPage) { stack = stack + next }
    fun pop() {
        if (stack.size > 1) {
            stack = stack.dropLast(1)
        } else if (onClose != null) {
            onClose()
        } else {
            shell.back()
        }
    }

    var devices by remember { mutableStateOf<List<DeviceSession>>(emptyList()) }
    var devicesLoaded by remember { mutableStateOf(false) }
    var account by remember { mutableStateOf<Account?>(null) }
    var confirm by remember { mutableStateOf<ConfirmKind?>(null) }
    var removeDevice by remember { mutableStateOf<DeviceSession?>(null) }
    var stepUpPending by remember { mutableStateOf<PendingStepUp?>(null) }
    var stepUpPassword by remember { mutableStateOf("") }
    var stepUpBusy by remember { mutableStateOf(false) }
    var stepUpError by remember { mutableStateOf<String?>(null) }
    // What was asked for and did not happen, said at the top of the page until the next ask.
    var refused by remember { mutableStateOf<String?>(null) }
    var networkBusy by remember { mutableStateOf(false) }
    var networkMessage by remember { mutableStateOf<String?>(null) }
    var networkOk by remember { mutableStateOf<Boolean?>(null) }

    fun requestStepUp(pending: PendingStepUp) {
        stepUpPending = pending
        stepUpPassword = ""
        stepUpError = null
    }

    suspend fun loadDevices() {
        refused = null
        val reply = shell.askStatus("/v1/devices")
        when {
            reply.status in 200..299 -> {
                readOrNull { DeviceList.parseFrom(reply.body) }?.let { list ->
                    devices = list.devicesList.sortedByDescending { it.current }
                    devicesLoaded = true
                }
            }
            reply.status == 403 -> requestStepUp(PendingStepUp.LoadDevices)
            else -> refused = word("error.no_server")
        }
    }

    suspend fun removeDeviceById(id: String) {
        refused = null
        val reply = shell.sendStatus("DELETE", "/v1/devices?id=$id")
        when {
            reply.status in 200..299 -> loadDevices()
            reply.status == 403 -> requestStepUp(PendingStepUp.RemoveDevice(id))
            else -> refused = word("error.no_server")
        }
    }

    suspend fun removeOtherDevices() {
        refused = null
        val reply = shell.sendStatus("DELETE", "/v1/devices")
        when {
            reply.status in 200..299 -> loadDevices()
            reply.status == 403 -> requestStepUp(PendingStepUp.RemoveOtherDevices)
            else -> refused = word("error.no_server")
        }
    }

    suspend fun deleteAccount() {
        refused = null
        val reply = shell.sendStatus("DELETE", "/v1/account")
        when {
            reply.status in 200..299 -> shell.act(ActionSignOut(everywhere = true))
            reply.status == 403 -> requestStepUp(PendingStepUp.DeleteAccount)
            else -> refused = word("error.no_server")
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
                stepUpError = word(if (reply.status == 0) "error.no_server" else "error.sign_in")
            }
        }
    }

    fun runNetworkCheck() {
        if (networkBusy) return
        networkBusy = true
        val start = SystemClock.elapsedRealtime()
        scope.launch {
            val ok = shell.read("/v1/ready") != null
            val ms = (SystemClock.elapsedRealtime() - start).coerceAtLeast(1L)
            networkOk = ok
            networkMessage = if (ok) {
                word("help.check.ok").fill("brand", seen.brand).fill("ms", number(ms))
            } else {
                word("help.check.fail").fill("brand", seen.brand)
            }
            networkBusy = false
        }
    }

    LaunchedEffect(seen.active, signedIn) {
        if (canManage) {
            shell.read("/v1/account", Account::parseFrom)?.let { account = it }
        }
    }

    LaunchedEffect(page, canManage) {
        if (page == SettingsPage.DEVICES && canManage) {
            loadDevices()
        }
    }

    BackHandler {
        when {
            stepUpPending != null -> {
                stepUpPending = null
                stepUpPassword = ""
                stepUpError = null
            }
            confirm != null -> {
                confirm = null
                removeDevice = null
            }
            else -> pop()
        }
    }

    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    val buttonShape = RoundedCornerShape(Corner.BUTTON.dp)
    val heading = when (page) {
        SettingsPage.APP_SETTINGS -> word("settings.title")
        SettingsPage.DEVICES -> word("settings.devices")
        SettingsPage.ACCOUNT -> word("settings.account")
        SettingsPage.NETWORK -> word("help.check")
    }

    fun deviceSummary(): String {
        val mfr = Build.MANUFACTURER.orEmpty().trim()
        val mdl = Build.MODEL.orEmpty().trim()
        val model = when {
            mfr.isEmpty() -> mdl
            mdl.startsWith(mfr, ignoreCase = true) -> mdl
            else -> "$mfr $mdl"
        }
        return buildList {
            add("${word("help.app_version")}: 0.1.0")
            add("${word("help.software")}: Android ${Build.VERSION.RELEASE ?: ""}".trim())
            if (model.isNotBlank()) add("${word("help.model")}: $model")
        }.joinToString("\n")
    }

    Box(Modifier.fillMaxSize().background(Back)) {
        Column(
            Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding(),
        ) {
            // Top bar (matching iPhone PlainBar: 56 dp, back arrow + 20 sp bold title).
            Row(
                Modifier
                    .fillMaxWidth()
                    .height(56.dp)
                    .padding(horizontal = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier
                        .size(48.dp)
                        .clip(buttonShape)
                        .clickable { pop() }
                        .says(word("common.back")),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painterResource(R.drawable.icon_back),
                        null,
                        Modifier.size(24.dp),
                        tint = Color.White,
                    )
                }
                Text(
                    heading,
                    Modifier.weight(1f).padding(start = 4.dp, end = 16.dp),
                    color = Color.White,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            // Inline step-up password confirmation card when /v1/devices or /v1/account returns 403.
            if (stepUpPending != null) {
                Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
                    Column(
                        Modifier
                            .widthIn(max = 640.dp)
                            .fillMaxWidth()
                            .imePadding()
                            .padding(horizontal = 16.dp, vertical = 8.dp)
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
            }

            Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
                Column(
                    Modifier
                        .widthIn(max = 640.dp)
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = 16.dp)
                        .padding(top = 4.dp, bottom = 24.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    refused?.takeIf { it.isNotBlank() }?.let { message ->
                        Text(message, color = Join, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                    }
                    when (page) {
                        SettingsPage.APP_SETTINGS -> {
                            // Downloads section (only when this device has a Downloads port).
                            if (shell.downloads != null) {
                                val wifiOnly = seen.downloads?.wifiOnly ?: true
                                SectionHeading(word("downloads.title"))
                                SwitchCardRow(
                                    icon = R.drawable.icon_download,
                                    title = word("downloads.wifi_only"),
                                    subtitle = word("downloads.wifi_only.help"),
                                    checked = wifiOnly,
                                    stateLabel = if (wifiOnly) word("settings.on") else word("settings.off"),
                                    onToggle = { shell.act(ActionDownloadsWifiOnly(on = !wifiOnly)) },
                                )
                                Box(
                                    Modifier
                                        .fillMaxWidth()
                                        .clip(cardShape)
                                        .background(Plate)
                                        .border(1.dp, Hairline, cardShape)
                                        .padding(14.dp),
                                ) {
                                    StorageBar(shell, seen, seen.offlineWords + seen.words.filterValues { it.isNotBlank() })
                                }
                            }

                            // Devices section (signed-in non-Kids).
                            if (canManage) {
                                SectionHeading(word("settings.devices"))
                                OpenCardRow(
                                    icon = R.drawable.icon_person,
                                    title = word("settings.devices"),
                                    onClick = { push(SettingsPage.DEVICES) },
                                )
                                OpenCardRow(
                                    icon = R.drawable.icon_cast,
                                    title = word("settings.pair_tv"),
                                    onClick = { shell.go(Address.ACTIVATE) },
                                )
                            }

                            // Network section.
                            SectionHeading(word("help.network"))
                            OpenCardRow(
                                icon = R.drawable.icon_info,
                                title = word("help.check"),
                                onClick = { push(SettingsPage.NETWORK) },
                            )
                            OpenCardRow(
                                icon = R.drawable.icon_question,
                                title = word("help.title"),
                                onClick = { shell.go(Address.HELP) },
                            )

                            // About section.
                            SectionHeading(word("settings.about"))
                            InfoCardRow(
                                icon = R.drawable.icon_info,
                                title = word("help.device"),
                                subtitle = deviceSummary(),
                            )
                            if (canManage) {
                                val emailSubtitle = account?.email?.takeIf { it.isNotBlank() }
                                    ?.let { "${word("settings.account_email")}: $it" }.orEmpty()
                                OpenCardRow(
                                    icon = R.drawable.icon_person,
                                    title = word("settings.account"),
                                    subtitle = emailSubtitle,
                                    onClick = { push(SettingsPage.ACCOUNT) },
                                )
                            } else if (!signedIn) {
                                Spacer(Modifier.height(12.dp))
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
                                    Text(word("door.sign_in"), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                                }
                            }
                        }

                        SettingsPage.DEVICES -> {
                            if (!devicesLoaded && stepUpPending == null) {
                                Text(
                                    word("say.loading"),
                                    Modifier.padding(vertical = 24.dp),
                                    color = Muted,
                                    fontSize = 14.sp,
                                )
                            }
                            devices.forEach { dev ->
                                val icon = if (dev.class_ == DeviceClass.DEVICE_CLASS_TV || dev.class_ == DeviceClass.DEVICE_CLASS_BOX) {
                                    R.drawable.icon_cast
                                } else {
                                    R.drawable.icon_person
                                }
                                if (dev.current) {
                                    InfoCardRow(
                                        icon = icon,
                                        title = dev.name.ifBlank { dev.id },
                                        subtitle = word("settings.device_this"),
                                    )
                                } else {
                                    OpenCardRow(
                                        icon = icon,
                                        title = dev.name.ifBlank { dev.id },
                                        subtitle = word("settings.device_remove"),
                                        warn = true,
                                        onClick = {
                                            removeDevice = dev
                                            confirm = ConfirmKind.REMOVE_DEVICE
                                        },
                                    )
                                }
                            }
                            if (devices.any { !it.current }) {
                                Spacer(Modifier.height(16.dp))
                                EdgedFooterButton(
                                    label = word("settings.devices_sign_out_others"),
                                    danger = false,
                                    onClick = { confirm = ConfirmKind.SIGN_OUT_OTHERS },
                                )
                            }
                        }

                        SettingsPage.ACCOUNT -> {
                            val fullName = listOfNotNull(
                                account?.takeIf { it.hasFirstName() }?.firstName,
                                account?.takeIf { it.hasLastName() }?.lastName,
                            ).joinToString(" ").trim()
                            val email = account?.email?.takeIf { it.isNotBlank() }.orEmpty()
                            InfoCardRow(
                                icon = R.drawable.icon_person,
                                title = fullName.ifBlank { email.ifBlank { word("settings.account") } },
                                subtitle = if (fullName.isNotBlank()) email else seen.server,
                            )

                            if (canManage) {
                                SectionHeading(word("settings.devices"))
                                OpenCardRow(
                                    icon = R.drawable.icon_person,
                                    title = word("settings.devices"),
                                    onClick = { push(SettingsPage.DEVICES) },
                                )
                                OpenCardRow(
                                    icon = R.drawable.icon_cast,
                                    title = word("settings.pair_tv"),
                                    onClick = { shell.go(Address.ACTIVATE) },
                                )
                            }

                            Spacer(Modifier.height(24.dp))
                            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                                if (signedIn) {
                                    EdgedFooterButton(
                                        label = word("menu.sign_out"),
                                        danger = false,
                                        onClick = { confirm = ConfirmKind.SIGN_OUT },
                                    )
                                }
                                if (canManage) {
                                    EdgedFooterButton(
                                        label = word("settings.sign_out_everywhere"),
                                        danger = false,
                                        onClick = { confirm = ConfirmKind.SIGN_OUT_EVERYWHERE },
                                    )
                                    EdgedFooterButton(
                                        label = word("settings.delete_account"),
                                        danger = true,
                                        onClick = { confirm = ConfirmKind.DELETE_ACCOUNT },
                                    )
                                }
                            }
                        }

                        SettingsPage.NETWORK -> {
                            Spacer(Modifier.height(28.dp))
                            Column(
                                Modifier.fillMaxWidth().padding(horizontal = 12.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(14.dp),
                            ) {
                                Icon(
                                    painterResource(R.drawable.icon_info),
                                    null,
                                    Modifier.size(64.dp),
                                    tint = when (networkOk) {
                                        true -> Accent
                                        false -> Join
                                        null -> Color.White.copy(alpha = 0.35f)
                                    },
                                )
                                Text(
                                    word("help.network"),
                                    color = Color.White,
                                    fontSize = 20.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                Text(
                                    networkMessage ?: word("help.check.hint"),
                                    color = Muted,
                                    fontSize = 16.sp,
                                    textAlign = TextAlign.Center,
                                )
                                Spacer(Modifier.height(8.dp))
                                Box(
                                    Modifier
                                        .defaultMinSize(minHeight = 48.dp)
                                        .clip(buttonShape)
                                        .background(Color.White)
                                        .clickable(enabled = !networkBusy) { runNetworkCheck() }
                                        .saysItsWords()
                                        .padding(horizontal = 28.dp, vertical = 12.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        when {
                                            networkBusy -> word("say.loading")
                                            networkMessage == null -> word("help.check")
                                            else -> word("say.try_again")
                                        },
                                        color = Color.Black,
                                        fontSize = 16.sp,
                                        fontWeight = FontWeight.Bold,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        // Confirmation dialog.
        val activeConfirm = confirm
        if (activeConfirm != null) {
            val question = when (activeConfirm) {
                ConfirmKind.SIGN_OUT -> word("menu.sign_out.ask_here").ifBlank { word("menu.sign_out.ask") }
                ConfirmKind.SIGN_OUT_EVERYWHERE -> word("settings.sign_out_everywhere.ask_here")
                ConfirmKind.SIGN_OUT_OTHERS -> word("settings.devices_sign_out_others.ask")
                ConfirmKind.REMOVE_DEVICE -> word("settings.device_remove.ask")
                ConfirmKind.DELETE_ACCOUNT -> word("settings.delete_account.ask")
            }
            val confirmLabel = when (activeConfirm) {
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
                                .background(Join)
                                .clickable {
                                    when (activeConfirm) {
                                        ConfirmKind.SIGN_OUT -> shell.act(ActionSignOut(everywhere = false))
                                        ConfirmKind.SIGN_OUT_EVERYWHERE -> shell.act(ActionSignOut(everywhere = true))
                                        ConfirmKind.SIGN_OUT_OTHERS -> scope.launch { removeOtherDevices() }
                                        ConfirmKind.REMOVE_DEVICE -> removeDevice?.let { target ->
                                            scope.launch { removeDeviceById(target.id) }
                                        }
                                        ConfirmKind.DELETE_ACCOUNT -> scope.launch { deleteAccount() }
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
private fun SectionHeading(title: String) {
    Text(
        title,
        Modifier.padding(top = 20.dp, bottom = 4.dp),
        color = Color.White,
        fontSize = 16.sp,
        fontWeight = FontWeight.Bold,
    )
}

@Composable
private fun InfoCardRow(icon: Int, title: String, subtitle: String) {
    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 64.dp)
            .clip(cardShape)
            .background(Plate)
            .border(1.dp, Hairline, cardShape)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(painterResource(icon), null, Modifier.size(24.dp), tint = Color.White)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
            Text(title, color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
            if (subtitle.isNotBlank()) {
                Text(subtitle, color = Muted, fontSize = 13.sp, lineHeight = 18.sp)
            }
        }
    }
}

@Composable
private fun OpenCardRow(
    icon: Int,
    title: String,
    subtitle: String = "",
    warn: Boolean = false,
    onClick: () -> Unit,
) {
    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 64.dp)
            .clip(cardShape)
            .background(Plate)
            .border(1.dp, Hairline, cardShape)
            .clickable(onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(painterResource(icon), null, Modifier.size(24.dp), tint = if (warn) Join else Color.White)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
            Text(
                title,
                color = if (warn) Join else Color.White,
                fontSize = 16.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
            if (subtitle.isNotBlank()) {
                Text(
                    subtitle,
                    color = if (warn) Join.copy(alpha = 0.85f) else Muted,
                    fontSize = 13.sp,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        Icon(painterResource(R.drawable.icon_onward), null, Modifier.size(20.dp), tint = Muted)
    }
}

@Composable
private fun SwitchCardRow(
    icon: Int,
    title: String,
    subtitle: String = "",
    checked: Boolean,
    stateLabel: String,
    onToggle: () -> Unit,
) {
    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 64.dp)
            .clip(cardShape)
            .background(Plate)
            .border(1.dp, Hairline, cardShape)
            .clickable(onClick = onToggle)
            .saysItsWords(stateLabel)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(painterResource(icon), null, Modifier.size(24.dp), tint = Color.White)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
            Text(title, color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
            if (subtitle.isNotBlank()) {
                Text(subtitle, color = Muted, fontSize = 13.sp)
            }
        }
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
private fun EdgedFooterButton(label: String, danger: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(Corner.BUTTON.dp)
    Box(
        Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 48.dp)
            .clip(shape)
            .border(1.dp, if (danger) Join else Color.White.copy(alpha = 0.4f), shape)
            .clickable(onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            color = if (danger) Join else Color.White,
            fontSize = 16.sp,
            fontWeight = FontWeight.Bold,
            textAlign = TextAlign.Center,
        )
    }
}
