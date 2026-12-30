package streams.phone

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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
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
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.Address
import contract.v1.DeviceDecision
import contract.v1.DeviceSignInState
import contract.v1.ErrorBody
import contract.v1.RecoveryFinish
import contract.v1.RecoveryStart
import contract.v1.SignUp
import kotlinx.coroutines.launch
import streams.ports.ActionDeviceSignIn
import streams.ports.ActionSendCode
import streams.ports.ActionSignIn
import streams.ports.ActionSignInCode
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
import streams.shared.says
import streams.shared.saysItsWords

private enum class SignInMode { PASSWORD, CODE, SIGN_UP, RECOVER }

private val DoorBackdrop = Brush.verticalGradient(
    0f to Color(0xFF162242),
    0.55f to Back,
    1f to Back,
)

/**
 * Signed-out entry landing (`Target.TARGET_START`). Only shown when the server requires accounts;
 * never displays a guest Home shortcut.
 */
@Composable
fun Door(shell: Shell, seen: Seen) {
    val words = seen.words
    val first = remember { FocusRequester() }
    val buttonShape = RoundedCornerShape(Corner.BUTTON.dp)

    Box(
        Modifier
            .fillMaxSize()
            .background(DoorBackdrop)
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(horizontal = 28.dp, vertical = 32.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .widthIn(max = 420.dp),
            verticalArrangement = Arrangement.Center,
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Mark(64.dp)
            Spacer(Modifier.height(16.dp))
            Text(
                seen.brand,
                color = Color.White,
                fontSize = 56.sp,
                fontWeight = FontWeight.Black,
                textAlign = TextAlign.Center,
            )
            words["door.lead"]?.takeIf { it.isNotBlank() }?.let { lead ->
                Spacer(Modifier.height(12.dp))
                Text(
                    lead,
                    color = Color.White.copy(alpha = 0.78f),
                    fontSize = 15.sp,
                    lineHeight = 22.sp,
                    textAlign = TextAlign.Center,
                )
            }
            Spacer(Modifier.height(32.dp))
            DoorPrimaryButton(
                label = words["door.sign_in"].orEmpty(),
                enabled = true,
                busy = false,
                shape = buttonShape,
                modifier = Modifier.fillMaxWidth().focusRequester(first),
                onClick = { shell.go(Address.SIGN_IN) },
            )
            Spacer(Modifier.height(12.dp))
            DoorSecondaryButton(
                label = words["door.help"].orEmpty(),
                enabled = true,
                shape = buttonShape,
                modifier = Modifier.fillMaxWidth(),
                onClick = { shell.go(Address.HELP) },
            )
        }
    }
    LaunchedEffect(Unit) { first.requestFocus() }
}

/**
 * Full phone/tablet authentication flow (`Target.TARGET_SIGN_IN`): password sign-in, email-code
 * sign-in, account creation (`POST /v1/auth/signup`), and password recovery
 * (`POST /v1/auth/recovery/start` + `POST /v1/auth/recovery/finish`).
 */
@Composable
fun SignIn(shell: Shell, seen: Seen) {
    val words = seen.words
    fun word(key: String) = words[key]?.takeIf { it.isNotBlank() } ?: seen.offlineWords[key].orEmpty()

    var mode by remember { mutableStateOf(SignInMode.PASSWORD) }
    var email by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var firstName by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    var newPassword by remember { mutableStateOf("") }
    var showPassword by remember { mutableStateOf(false) }
    var codeSent by remember { mutableStateOf(false) }
    var recoverySent by remember { mutableStateOf(false) }
    var sending by remember { mutableStateOf(false) }
    var statusMessage by remember { mutableStateOf<String?>(null) }
    var errorMessage by remember { mutableStateOf<String?>(null) }

    val scope = rememberCoroutineScope()
    val layoutDirection = LocalLayoutDirection.current
    val buttonShape = RoundedCornerShape(Corner.BUTTON.dp)

    fun switchMode(next: SignInMode) {
        mode = next
        code = ""
        newPassword = ""
        errorMessage = null
        statusMessage = null
        codeSent = false
        recoverySent = false
        sending = false
    }

    fun errorFromReply(reply: ByteArray, fallbackKey: String): String {
        val parsed = readOrNull { ErrorBody.parseFrom(reply) }
        val label = parsed?.takeIf { it.hasLabel() }?.label?.takeIf { it.isNotBlank() }
        return label?.let { word(it).ifBlank { it } } ?: word(fallbackKey)
    }

    val trimmedEmail = email.trim()
    val trimmedCode = code.trim()
    val trimmedFirstName = firstName.trim()

    fun submitSignUp() {
        if (sending || trimmedEmail.isEmpty() || trimmedFirstName.isEmpty() || password.isEmpty()) return
        sending = true
        errorMessage = null
        statusMessage = null
        val body = SignUp.newBuilder()
            .setEmail(trimmedEmail)
            .setPassword(password)
            .setFirstName(trimmedFirstName)
            .setLastName("")
            .build()
            .toByteArray()
        shell.send("POST", "/v1/auth/signup", body) { status, reply ->
            scope.launch {
                sending = false
                if (status in 200..299) {
                    mode = SignInMode.PASSWORD
                    statusMessage = word("signin.join_done")
                } else {
                    errorMessage = errorFromReply(reply, "error.sign_up")
                }
            }
        }
    }

    fun submitRecoveryStart() {
        if (sending || trimmedEmail.isEmpty()) return
        sending = true
        errorMessage = null
        statusMessage = null
        val body = RecoveryStart.newBuilder().setEmail(trimmedEmail).build().toByteArray()
        shell.send("POST", "/v1/auth/recovery/start", body) { status, reply ->
            scope.launch {
                sending = false
                if (status in 200..299) {
                    recoverySent = true
                } else {
                    errorMessage = errorFromReply(reply, "error.email")
                }
            }
        }
    }

    fun submitRecoveryFinish() {
        if (sending || trimmedEmail.isEmpty() || trimmedCode.isEmpty() || newPassword.isEmpty()) return
        sending = true
        errorMessage = null
        statusMessage = null
        val body = RecoveryFinish.newBuilder()
            .setEmail(trimmedEmail)
            .setCode(trimmedCode)
            .setNewPassword(newPassword)
            .build()
            .toByteArray()
        shell.send("POST", "/v1/auth/recovery/finish", body) { status, reply ->
            scope.launch {
                sending = false
                if (status in 200..299) {
                    password = newPassword
                    newPassword = ""
                    code = ""
                    recoverySent = false
                    mode = SignInMode.PASSWORD
                    statusMessage = word("common.done")
                } else {
                    errorMessage = errorFromReply(reply, "error.code")
                }
            }
        }
    }

    fun handleBack() {
        if (mode == SignInMode.PASSWORD) {
            shell.back()
        } else {
            switchMode(SignInMode.PASSWORD)
        }
    }

    BackHandler { handleBack() }

    val heading = when (mode) {
        SignInMode.PASSWORD, SignInMode.CODE -> word("door.sign_in")
        SignInMode.SIGN_UP -> word("door.join")
        SignInMode.RECOVER -> word("signin.reset_password")
    }

    Column(
        Modifier
            .fillMaxSize()
            .background(Back)
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(Modifier.fillMaxWidth().widthIn(max = 480.dp)) {
            val fieldShape = RoundedCornerShape(Corner.FIELD.dp)
            val fieldColors = doorFieldColors()
            Row(
                Modifier.fillMaxWidth().height(48.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                DoorBackButton(
                    label = word("common.back"),
                    layoutDirection = layoutDirection,
                    onClick = ::handleBack,
                )
                Mark(28.dp)
            }

            Spacer(Modifier.height(4.dp))
            Text(
                heading,
                color = Color.White,
                fontSize = 32.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(16.dp))

            OutlinedTextField(
                value = email,
                onValueChange = {
                    email = it
                    errorMessage = null
                },
                modifier = Modifier.fillMaxWidth(),
                label = { Text(word("signin.email")) },
                singleLine = true,
                enabled = !sending,
                shape = fieldShape,
                colors = fieldColors,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email, imeAction = ImeAction.Next),
            )
            Spacer(Modifier.height(12.dp))

            when (mode) {
                SignInMode.PASSWORD -> {
                    OutlinedTextField(
                        value = password,
                        onValueChange = {
                            password = it
                            errorMessage = null
                        },
                        modifier = Modifier.fillMaxWidth(),
                        label = { Text(word("signin.password")) },
                        singleLine = true,
                        shape = fieldShape,
                        colors = fieldColors,
                        visualTransformation = if (showPassword) VisualTransformation.None else PasswordVisualTransformation(),
                        trailingIcon = {
                            DoorLinkButton(
                                label = word(if (showPassword) "signin.password.hide" else "signin.password.show"),
                                tint = Muted,
                                compact = true,
                                onClick = { showPassword = !showPassword },
                            )
                        },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
                        keyboardActions = KeyboardActions(
                            onDone = {
                                if (trimmedEmail.isNotEmpty() && password.isNotEmpty()) {
                                    shell.act(ActionSignIn(email = trimmedEmail, password = password))
                                }
                            },
                        ),
                    )
                    Spacer(Modifier.height(16.dp))
                    DoorPrimaryButton(
                        label = word("door.sign_in"),
                        enabled = trimmedEmail.isNotEmpty() && password.isNotEmpty(),
                        busy = false,
                        shape = buttonShape,
                        modifier = Modifier.fillMaxWidth(),
                        onClick = { shell.act(ActionSignIn(email = trimmedEmail, password = password)) },
                    )
                }

                SignInMode.CODE -> {
                    if (codeSent) {
                        OutlinedTextField(
                            value = code,
                            onValueChange = {
                                code = it
                                errorMessage = null
                            },
                            modifier = Modifier.fillMaxWidth(),
                            label = { Text(word("signin.code")) },
                            singleLine = true,
                            shape = fieldShape,
                            colors = fieldColors,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Text, imeAction = ImeAction.Done),
                            keyboardActions = KeyboardActions(
                                onDone = {
                                    if (trimmedEmail.isNotEmpty() && trimmedCode.isNotEmpty()) {
                                        shell.act(ActionSignInCode(email = trimmedEmail, code = trimmedCode))
                                    }
                                },
                            ),
                        )
                        Spacer(Modifier.height(12.dp))
                    }
                    Spacer(Modifier.height(4.dp))
                    DoorPrimaryButton(
                        label = word(if (codeSent) "door.sign_in" else "signin.code.send"),
                        enabled = trimmedEmail.isNotEmpty() && (!codeSent || trimmedCode.isNotEmpty()),
                        busy = false,
                        shape = buttonShape,
                        modifier = Modifier.fillMaxWidth(),
                        onClick = {
                            if (codeSent) {
                                shell.act(ActionSignInCode(email = trimmedEmail, code = trimmedCode))
                            } else {
                                shell.act(ActionSendCode(email = trimmedEmail))
                                codeSent = true
                            }
                        },
                    )
                }

                SignInMode.SIGN_UP -> {
                    OutlinedTextField(
                        value = firstName,
                        onValueChange = {
                            firstName = it
                            errorMessage = null
                        },
                        modifier = Modifier.fillMaxWidth(),
                        label = { Text(word("profile.name")) },
                        singleLine = true,
                        enabled = !sending,
                        shape = fieldShape,
                        colors = fieldColors,
                        keyboardOptions = KeyboardOptions(
                            capitalization = KeyboardCapitalization.Words,
                            imeAction = ImeAction.Next,
                        ),
                    )
                    Spacer(Modifier.height(12.dp))
                    OutlinedTextField(
                        value = password,
                        onValueChange = {
                            password = it
                            errorMessage = null
                        },
                        modifier = Modifier.fillMaxWidth(),
                        label = { Text(word("signin.password")) },
                        singleLine = true,
                        enabled = !sending,
                        shape = fieldShape,
                        colors = fieldColors,
                        visualTransformation = if (showPassword) VisualTransformation.None else PasswordVisualTransformation(),
                        trailingIcon = {
                            DoorLinkButton(
                                label = word(if (showPassword) "signin.password.hide" else "signin.password.show"),
                                tint = Muted,
                                compact = true,
                                onClick = { showPassword = !showPassword },
                            )
                        },
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
                        keyboardActions = KeyboardActions(onDone = { submitSignUp() }),
                    )
                    Spacer(Modifier.height(16.dp))
                    DoorPrimaryButton(
                        label = word("door.join"),
                        enabled = !sending && trimmedEmail.isNotEmpty() && trimmedFirstName.isNotEmpty() && password.isNotEmpty(),
                        busy = sending,
                        shape = buttonShape,
                        modifier = Modifier.fillMaxWidth(),
                        onClick = ::submitSignUp,
                    )
                }

                SignInMode.RECOVER -> {
                    if (recoverySent) {
                        OutlinedTextField(
                            value = code,
                            onValueChange = {
                                code = it
                                errorMessage = null
                            },
                            modifier = Modifier.fillMaxWidth(),
                            label = { Text(word("signin.code")) },
                            singleLine = true,
                            enabled = !sending,
                            shape = fieldShape,
                            colors = fieldColors,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Text, imeAction = ImeAction.Next),
                        )
                        Spacer(Modifier.height(12.dp))
                        OutlinedTextField(
                            value = newPassword,
                            onValueChange = {
                                newPassword = it
                                errorMessage = null
                            },
                            modifier = Modifier.fillMaxWidth(),
                            label = { Text(word("signin.new_password")) },
                            singleLine = true,
                            enabled = !sending,
                            shape = fieldShape,
                            colors = fieldColors,
                            visualTransformation = if (showPassword) VisualTransformation.None else PasswordVisualTransformation(),
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
                            keyboardActions = KeyboardActions(onDone = { submitRecoveryFinish() }),
                        )
                        Spacer(Modifier.height(12.dp))
                    }
                    Spacer(Modifier.height(4.dp))
                    DoorPrimaryButton(
                        label = word(if (recoverySent) "signin.reset_password" else "common.next"),
                        enabled = !sending && trimmedEmail.isNotEmpty() && (!recoverySent || (trimmedCode.isNotEmpty() && newPassword.isNotEmpty())),
                        busy = sending,
                        shape = buttonShape,
                        modifier = Modifier.fillMaxWidth(),
                        onClick = { if (recoverySent) submitRecoveryFinish() else submitRecoveryStart() },
                    )
                }
            }

            statusMessage?.takeIf { it.isNotBlank() }?.let { message ->
                Spacer(Modifier.height(16.dp))
                Text(message, color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            }
            val shownError = errorMessage?.takeIf { it.isNotBlank() }
                ?: seen.notice?.takeIf { it.isNotBlank() }
            if (shownError != null) {
                Spacer(Modifier.height(16.dp))
                Text(shownError, color = Join, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            }

            if (mode != SignInMode.CODE) {
                Spacer(Modifier.height(20.dp))
                Row(
                    Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Box(Modifier.weight(1f).height(1.dp).background(Color.White.copy(alpha = 0.14f)))
                    Text(
                        word("signin.or"),
                        color = Muted,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Box(Modifier.weight(1f).height(1.dp).background(Color.White.copy(alpha = 0.14f)))
                }
                Spacer(Modifier.height(16.dp))
                DoorSecondaryButton(
                    label = word("signin.code.send"),
                    enabled = true,
                    shape = buttonShape,
                    modifier = Modifier.fillMaxWidth(),
                    onClick = { switchMode(SignInMode.CODE) },
                )
            }

            Spacer(Modifier.height(16.dp))
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                if (mode != SignInMode.RECOVER) {
                    DoorLinkButton(
                        label = word("signin.forgot"),
                        tint = Muted,
                        onClick = { switchMode(SignInMode.RECOVER) },
                    )
                }
                if (mode != SignInMode.SIGN_UP) {
                    DoorLinkButton(
                        label = word("door.join"),
                        tint = Color.White,
                        onClick = { switchMode(SignInMode.SIGN_UP) },
                    )
                } else {
                    DoorLinkButton(
                        label = word("door.sign_in"),
                        tint = Color.White,
                        onClick = { switchMode(SignInMode.PASSWORD) },
                    )
                }
                DoorLinkButton(
                    label = word("door.help"),
                    tint = Muted,
                    onClick = { shell.go(Address.HELP) },
                )
            }
            Spacer(Modifier.height(16.dp))
        }
    }
}

/**
 * Approve or deny a television's device sign-in code (`Target.TARGET_ACTIVATE`, reachable from
 * Settings -> "Sign in on TV" and `/activate` links).
 */
@Composable
fun ActivateScreen(shell: Shell, seen: Seen) {
    val words = seen.words
    fun word(key: String) = words[key]?.takeIf { it.isNotBlank() } ?: seen.offlineWords[key].orEmpty()

    val initialCode = seen.route?.takeIf { it.hasCode() }?.code.orEmpty().uppercase()
    var code by remember(initialCode) { mutableStateOf(initialCode) }
    var sending by remember { mutableStateOf(false) }
    var done by remember { mutableStateOf(false) }
    var errorMessage by remember { mutableStateOf<String?>(null) }

    val scope = rememberCoroutineScope()
    val layoutDirection = LocalLayoutDirection.current
    val buttonShape = RoundedCornerShape(Corner.BUTTON.dp)
    val cardShape = RoundedCornerShape(Corner.CARD.dp)

    fun decide(path: String) {
        val trimmed = code.trim().uppercase()
        if (sending || trimmed.isEmpty()) return
        sending = true
        errorMessage = null
        val body = DeviceDecision.newBuilder().setUserCode(trimmed).build().toByteArray()
        shell.send("POST", path, body) { status, reply ->
            scope.launch {
                sending = false
                if (status in 200..299) {
                    done = true
                } else {
                    val parsed = readOrNull { ErrorBody.parseFrom(reply) }
                    val label = parsed?.takeIf { it.hasLabel() }?.label?.takeIf { it.isNotBlank() }
                    errorMessage = label?.let { word(it).ifBlank { it } } ?: word("error.code")
                }
            }
        }
    }

    BackHandler { shell.back() }

    Column(
        Modifier
            .fillMaxSize()
            .background(Back)
            .statusBarsPadding()
            .navigationBarsPadding()
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(Modifier.fillMaxWidth().widthIn(max = 480.dp)) {
            Row(
                Modifier.fillMaxWidth().height(48.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                DoorBackButton(
                    label = word("common.back"),
                    layoutDirection = layoutDirection,
                    onClick = { shell.back() },
                )
            }

            Spacer(Modifier.height(8.dp))
            Text(
                word("settings.pair_tv"),
                color = Color.White,
                fontSize = 26.sp,
                fontWeight = FontWeight.Bold,
            )
            Spacer(Modifier.height(16.dp))

            Column(
                Modifier
                    .fillMaxWidth()
                    .clip(cardShape)
                    .background(Plate)
                    .border(1.dp, Color.White.copy(alpha = 0.08f), cardShape)
                    .padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                if (done) {
                    Text(
                        word("common.done"),
                        color = Color.White,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    DoorPrimaryButton(
                        label = word("common.back"),
                        enabled = true,
                        busy = false,
                        shape = buttonShape,
                        modifier = Modifier.fillMaxWidth(),
                        onClick = { shell.back() },
                    )
                } else {
                    Text(
                        word("signin.step2"),
                        color = Muted,
                        fontSize = 14.sp,
                    )
                    OutlinedTextField(
                        value = code,
                        onValueChange = {
                            code = it.uppercase()
                            errorMessage = null
                        },
                        modifier = Modifier.fillMaxWidth(),
                        label = { Text(word("signin.code")) },
                        singleLine = true,
                        enabled = !sending,
                        shape = RoundedCornerShape(Corner.FIELD.dp),
                        colors = doorFieldColors(),
                        keyboardOptions = KeyboardOptions(
                            capitalization = KeyboardCapitalization.Characters,
                            imeAction = ImeAction.Done,
                        ),
                        keyboardActions = KeyboardActions(onDone = { decide("/v1/auth/device/approve") }),
                    )
                    errorMessage?.takeIf { it.isNotBlank() }?.let { message ->
                        Text(message, color = Join, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                    }
                    DoorPrimaryButton(
                        label = word("common.done"),
                        enabled = !sending && code.trim().isNotEmpty(),
                        busy = sending,
                        shape = buttonShape,
                        modifier = Modifier.fillMaxWidth(),
                        onClick = { decide("/v1/auth/device/approve") },
                    )
                    DoorSecondaryButton(
                        label = word("common.cancel"),
                        enabled = !sending && code.trim().isNotEmpty(),
                        shape = buttonShape,
                        modifier = Modifier.fillMaxWidth(),
                        onClick = { decide("/v1/auth/device/deny") },
                    )
                }
            }
        }
    }
}

/** A remote has no keyboard to speak of, so a television signs in with a code a phone approves. */
@Composable
fun Code(shell: Shell, seen: Seen) {
    LaunchedEffect(Unit) { shell.act(ActionDeviceSignIn(deviceName = "Android TV")) }
    val words = seen.words
    Column(Modifier.fillMaxSize().padding(64.dp), verticalArrangement = Arrangement.Center) {
        Text(words["signin.phone"].orEmpty(), fontSize = 40.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(24.dp))
        val device = seen.device
        when {
            device?.state == DeviceSignInState.DEVICE_SIGN_IN_STATE_OFF -> {
                Text(words["signin.off"].orEmpty(), color = Muted, fontSize = 24.sp)
            }
            device == null || !device.hasUserCode() -> {
                Text(words["signin.getting"].orEmpty(), color = Muted, fontSize = 24.sp)
            }
            else -> {
                Text(
                    words["signin.step1"].orEmpty(),
                    color = Muted,
                    fontSize = 24.sp,
                )
                Spacer(Modifier.height(12.dp))
                Text(words["signin.step2"].orEmpty(), color = Muted, fontSize = 24.sp)
                Text(device.userCode.orEmpty(), fontSize = 72.sp, fontWeight = FontWeight.Black)
            }
        }
    }
}

@Composable
private fun DoorBackButton(
    label: String,
    layoutDirection: LayoutDirection,
    onClick: () -> Unit,
) {
    Box(
        Modifier
            .size(48.dp)
            .clip(RoundedCornerShape(Corner.BUTTON.dp))
            .clickable(onClick = onClick)
            .says(label),
        contentAlignment = Alignment.CenterStart,
    ) {
        Icon(
            painterResource(R.drawable.icon_back),
            null,
            // icon_back.xml sets android:autoMirrored="true", so Compose mirrors it in RTL.
            Modifier
                .size(24.dp),
            tint = Color.White,
        )
    }
}

@Composable
private fun DoorPrimaryButton(
    label: String,
    enabled: Boolean,
    busy: Boolean,
    shape: RoundedCornerShape,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Box(
        modifier
            .defaultMinSize(minHeight = 48.dp)
            .clip(shape)
            .background(if (enabled) Accent else Accent.copy(alpha = 0.42f))
            .clickable(enabled = enabled && !busy, onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 20.dp, vertical = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        if (busy) {
            CircularProgressIndicator(Modifier.size(20.dp), color = Color.White, strokeWidth = 2.dp)
        } else {
            Text(
                label,
                color = if (enabled) Color.White else Color.White.copy(alpha = 0.65f),
                fontSize = 16.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun DoorSecondaryButton(
    label: String,
    enabled: Boolean,
    shape: RoundedCornerShape,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Box(
        modifier
            .defaultMinSize(minHeight = 48.dp)
            .clip(shape)
            .background(if (enabled) Raised else Raised.copy(alpha = 0.5f))
            .clickable(enabled = enabled, onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 20.dp, vertical = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            color = if (enabled) Color.White else Muted,
            fontSize = 15.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun doorFieldColors() = OutlinedTextFieldDefaults.colors(
    focusedContainerColor = Raised,
    unfocusedContainerColor = Raised,
    disabledContainerColor = Raised.copy(alpha = 0.6f),
    focusedTextColor = Color.White,
    unfocusedTextColor = Color.White,
    disabledTextColor = Muted,
    focusedBorderColor = Color.White.copy(alpha = 0.72f),
    unfocusedBorderColor = Color.White.copy(alpha = 0.16f),
    focusedLabelColor = Color.White,
    unfocusedLabelColor = Muted,
    cursorColor = Color.White,
)

@Composable
private fun DoorLinkButton(
    label: String,
    tint: Color,
    compact: Boolean = false,
    onClick: () -> Unit,
) {
    Box(
        Modifier
            .defaultMinSize(minHeight = if (compact) 40.dp else 44.dp)
            .clip(RoundedCornerShape(Corner.BUTTON.dp))
            .clickable(onClick = onClick)
            .saysItsWords()
            .padding(horizontal = if (compact) 10.dp else 4.dp, vertical = if (compact) 6.dp else 10.dp),
        contentAlignment = if (compact) Alignment.Center else Alignment.CenterStart,
    ) {
        Text(
            label,
            color = tint,
            fontSize = if (compact) 12.sp else 14.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
