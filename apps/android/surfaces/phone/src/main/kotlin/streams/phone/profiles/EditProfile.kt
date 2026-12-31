package streams.phone.profiles

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import contract.Address
import contract.v1.AvatarSets
import contract.v1.Confirm
import contract.v1.Hello
import contract.v1.Language
import contract.v1.LanguageList
import contract.v1.PinSet
import contract.v1.Profile
import contract.v1.ProfileLimits
import contract.v1.ProfileList
import contract.v1.ProfileSettings
import contract.v1.ProfileUpdate
import contract.v1.SettingKey
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import streams.phone.PageBar
import streams.phone.SecondInk
import streams.ports.ActionCommand
import streams.ports.CommandClearHistory
import streams.ports.CommandSetting
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.readOrNull
import streams.shared.Accent
import streams.shared.Art
import streams.shared.BrandFont
import streams.shared.Corner
import streams.shared.Face
import streams.shared.Join
import streams.shared.Muted
import streams.shared.PhoneBack as Back
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.decoration
import streams.shared.fill
import streams.shared.read
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.saysSwitch
import streams.shared.sendStatus
import streams.shared.write

private const val DEFAULT_NAME_MAX = 32
private const val DEFAULT_PIN_DIGITS = 4

/** The avatar tiles of the picture chooser, which is the size their picture is asked for. */
private val AvatarBox = 72.dp

private enum class LockStep { PASSWORD, FIRST, SECOND }

private class NameSave(val value: String)

private val SubtitlePreviewBackdrop = Brush.verticalGradient(
    0f to Color(0xFF1F3859),
    0.52f to Color(0xFF17273F),
    1f to Color(0xFF0D1422),
)

private val CardBorder = Color.White.copy(alpha = 0.08f)

/** Edit Profile page on mobile phones (capture `161811` rounded row cards, holding this person's
 * avatar, name, Kids restriction, Profile Lock, Display Language, and for the active profile:
 * Audio & Subtitles, Subtitle appearance, Autoplay toggles, Viewing History, and Clear history). */
@Composable
fun EditProfile(
    shell: Shell,
    seen: Seen,
    start: Profile,
    leave: () -> Unit,
) {
    var person by remember { mutableStateOf(start) }
    var name by remember { mutableStateOf(start.name) }
    var avatar by remember { mutableStateOf(start.takeIf { it.hasAvatar() }?.avatar) }
    var kids by remember { mutableStateOf(start.kids) }
    var language by remember { mutableStateOf(start.takeIf { it.hasLanguage() }?.language ?: seen.language) }
    var hasPin by remember { mutableStateOf(start.hasPin) }
    val isActive = person.id == seen.active

    // Active profile playback & subtitle preferences (capture 161811).
    var autoplayNext by remember { mutableStateOf(true) }
    var autoplayPreviews by remember { mutableStateOf(true) }
    var audioLang by remember { mutableStateOf<String?>(null) }
    var subLang by remember { mutableStateOf<String?>(null) }
    var subSize by remember { mutableStateOf("1") }
    var subColor by remember { mutableStateOf("#ffffff") }
    var subBg by remember { mutableStateOf("none") }
    var historyCleared by remember { mutableStateOf(false) }

    var showAvatarPicker by remember { mutableStateOf(false) }
    var showLanguagePicker by remember { mutableStateOf(false) }
    var showSpokenPicker by remember { mutableStateOf(false) }
    var showSubtitleLook by remember { mutableStateOf(false) }
    var showLockFlow by remember { mutableStateOf(false) }
    var showClearHistoryConfirm by remember { mutableStateOf(false) }
    var showDeleteConfirm by remember { mutableStateOf(false) }
    var nameError by remember { mutableStateOf<String?>(null) }
    /** What the profile may watch, as the server holds it, and the page it is chosen on. */
    var limits by remember { mutableStateOf<ProfileLimits?>(null) }
    var limitsRefused by remember { mutableStateOf(false) }
    /** How many changes have gone out, so that an older read cannot undo a newer one. */
    var limitsSent by remember { mutableStateOf(0) }
    var showAges by remember { mutableStateOf(false) }
    var goingRating by remember { mutableStateOf<String?>(null) }
    var ageWrong by remember { mutableStateOf<String?>(null) }
    /** The change waiting on the account's password. */
    var unconfirmed by remember { mutableStateOf<ProfileLimits?>(null) }
    var confirming by remember { mutableStateOf(false) }
    var passwordWrong by remember { mutableStateOf<String?>(null) }
    /** The name on its way to the server, the last one it refused, and whether the page closes once it is kept. */
    var naming by remember { mutableStateOf<NameSave?>(null) }
    var refusedName by remember { mutableStateOf<String?>(null) }
    var closing by remember { mutableStateOf(false) }
    var gone by remember { mutableStateOf(false) }
    val line = remember { Mutex() }
    val sends = remember { CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate) }

    val scope = rememberCoroutineScope()
    val words = seen.words
    val cardShape = RoundedCornerShape(Corner.CARD.dp)

    val hello by produceState<Hello?>(null) {
        value = shell.read("/v1/hello", Hello::parseFrom)
    }
    val nameMax = hello?.takeIf { it.hasLimits() }?.limits
        ?.takeIf { it.hasProfileNameMax() }?.profileNameMax ?: DEFAULT_NAME_MAX
    val pinDigits = hello?.takeIf { it.hasLimits() }?.limits
        ?.takeIf { it.hasPinDigits() }?.pinDigits ?: DEFAULT_PIN_DIGITS

    // Asked again when the profile turns into a child's or back: the server may move the level with it.
    LaunchedEffect(person.id, person.kids) {
        val mark = if (goingRating == null) limitsSent else -1
        val read = shell.read("/v1/profiles/${person.id}/limits", ProfileLimits::parseFrom)
        limitsRefused = read == null
        if (read != null && mark == limitsSent) limits = read
    }

    val sets by produceState<AvatarSets?>(null, person.id) {
        value = shell.read("/v1/profiles/${person.id}/avatars", AvatarSets::parseFrom)
    }

    val languages by produceState<List<Language>>(emptyList()) {
        value = shell.read("/v1/languages", LanguageList::parseFrom)?.languagesList
            .orEmpty()
    }

    // What the viewer has set here: an answer read before that is older than it.
    val edited = remember(person.id) { mutableSetOf<SettingKey>() }

    LaunchedEffect(person.id, isActive) {
        if (!isActive) return@LaunchedEffect
        shell.read("/v1/profiles/me/settings", ProfileSettings::parseFrom)?.let { loaded ->
            if (SettingKey.SETTING_KEY_AUTOPLAY_NEXT !in edited) autoplayNext = loaded.autoplayNext
            if (SettingKey.SETTING_KEY_AUTOPLAY_PREVIEWS !in edited) autoplayPreviews = loaded.autoplayPreviews
            if (SettingKey.SETTING_KEY_AUDIO_LANGUAGE !in edited) audioLang = loaded.takeIf { it.hasAudioLanguage() }?.audioLanguage
            if (SettingKey.SETTING_KEY_SUBTITLE_LANGUAGE !in edited) subLang = loaded.takeIf { it.hasSubtitleLanguage() }?.subtitleLanguage
            loaded.subtitleStyleMap.takeIf { it.isNotEmpty() && SettingKey.SETTING_KEY_SUBTITLE_STYLE !in edited }?.let { style ->
                subSize = style["size"] ?: "1"
                subColor = style["color"] ?: "#ffffff"
                subBg = style["background"] ?: "none"
            }
        }
    }

    fun sendSetting(key: SettingKey, value: String) {
        edited += key
        shell.act(ActionCommand(command = CommandSetting(key = key, value = value)))
    }

    fun sendSubtitleStyle(size: String, color: String, bg: String) {
        sendSetting(SettingKey.SETTING_KEY_SUBTITLE_STYLE, """{"size":"$size","color":"$color","background":"$bg"}""")
    }

    fun spokenSummary(): String {
        val named = listOfNotNull(
            audioLang?.takeIf { it.isNotBlank() }?.let { code -> languages.firstOrNull { it.code == code }?.name ?: code },
            subLang?.takeIf { it.isNotBlank() }?.let { code -> languages.firstOrNull { it.code == code }?.name ?: code },
        )
        return if (named.isEmpty()) words["settings.languages"].orEmpty() else named.joinToString(", ")
    }

    fun subtitleSizeLabel(): String = when (subSize) {
        "0" -> words["settings.size_small"].orEmpty()
        "2" -> words["settings.size_large"].orEmpty()
        else -> words["settings.size_medium"].orEmpty()
    }

    /**
     * Sends one change and keeps what the server made of it. One at a time, so two answers never
     * cross, and not stopped by the page closing: what was changed is on its way whatever comes next.
     */
    fun send(change: ProfileUpdate.Builder.() -> Unit, then: (Boolean) -> Unit) {
        val body = ProfileUpdate.newBuilder().apply(change).build().toByteArray()
        sends.launch {
            line.withLock {
                val kept = shell.write("PATCH", "/v1/profiles/${person.id}", body)?.let { readOrNull { Profile.parseFrom(it) } }
                if (kept != null) {
                    person = kept
                    shell.keep(kept)
                }
                then(kept != null)
            }
        }
    }

    /** The titles blocked one by one go back as they were: this page does not show them. */
    fun putLimits(next: ProfileLimits, confirmed: Boolean) {
        goingRating = next.ageRating
        limitsSent++
        ageWrong = null
        scope.launch {
            val reply = shell.sendStatus("PUT", "/v1/profiles/${person.id}/limits", next.toByteArray())
            when {
                reply.status in 200..299 -> limits = next
                reply.status == 403 && !confirmed -> {
                    passwordWrong = null
                    unconfirmed = next
                }
                else -> ageWrong = words["error.try_again"]
            }
            goingRating = null
        }
    }

    fun confirm(password: String) {
        val next = unconfirmed ?: return
        confirming = true
        passwordWrong = null
        scope.launch {
            val reply = shell.sendStatus("POST", "/v1/auth/confirm", Confirm.newBuilder().setPassword(password).build().toByteArray())
            confirming = false
            // Cancelled or gone back while the answer was on its way: nothing more is sent.
            if (unconfirmed !== next) return@launch
            if (reply.status in 200..299) {
                unconfirmed = null
                putLimits(next, confirmed = true)
            } else {
                passwordWrong = words[if (reply.status == 0) "error.no_server" else "error.sign_in"]
            }
        }
    }

    fun out() {
        if (gone) return
        gone = true
        leave()
    }

    fun saveName() {
        val typed = name.trim().take(nameMax)
        when (typed) {
            naming?.value ?: person.name -> return
            "" -> {
                refusedName = typed
                nameError = words["error.name"]
                closing = false
            }
            else -> {
                val request = NameSave(typed)
                naming = request
                send({ setName(typed) }) { kept ->
                    // A later name is already on its way, and its answer is the one that counts.
                    if (naming !== request) return@send
                    naming = null
                    if (kept) {
                        if (closing) out()
                    } else if (name.trim() == typed) {
                        refusedName = typed
                        nameError = words["error.try_again"]
                        closing = false
                    }
                }
            }
        }
    }

    /**
     * The way out saves a name still being typed, and stays to say so if it is refused. Going back
     * again leaves all the same, so nobody without a connection is held on the page.
     */
    fun close() {
        val typed = name.trim().take(nameMax)
        if (closing || (naming == null && typed == person.name) || typed == refusedName) {
            out()
        } else {
            closing = true
            saveName()
        }
    }

    BackHandler {
        when {
            showAvatarPicker -> showAvatarPicker = false
            showLanguagePicker -> showLanguagePicker = false
            showSpokenPicker -> showSpokenPicker = false
            showSubtitleLook -> showSubtitleLook = false
            showLockFlow -> showLockFlow = false
            showClearHistoryConfirm -> showClearHistoryConfirm = false
            showDeleteConfirm -> showDeleteConfirm = false
            unconfirmed != null -> unconfirmed = null
            showAges -> showAges = false
            else -> close()
        }
    }

    // The page can be taken away by something other than its own arrow: another page, a notice, a phone call.
    val left by rememberUpdatedState {
        val typed = name.trim().take(nameMax)
        if (typed.isNotEmpty() && typed != refusedName) saveName()
    }
    DisposableEffect(Unit) { onDispose { gone = true; left() } }
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) { left() }

    fun deleteProfile() {
        scope.launch {
            if (shell.write("DELETE", "/v1/profiles/${person.id}") != null) {
                val updated = shell.read("/v1/profiles", ProfileList::parseFrom)?.profilesList
                    ?: seen.profiles.filter { it.id != person.id }
                name = person.name
                shell.keepAll(updated)
                out()
            } else {
                nameError = words["error.try_again"]
            }
        }
    }

    if (showSubtitleLook) {
        SubtitleAppearancePage(
            words = words,
            subSize = subSize,
            subColor = subColor,
            subBg = subBg,
            onSize = {
                subSize = it
                sendSubtitleStyle(subSize, subColor, subBg)
            },
            onColor = {
                subColor = it
                sendSubtitleStyle(subSize, subColor, subBg)
            },
            onBg = {
                subBg = it
                sendSubtitleStyle(subSize, subColor, subBg)
            },
            onBack = { showSubtitleLook = false },
        )
        return
    }

    if (showAges) {
        Box {
            AgeRatingsPage(
                words = words,
                person = person,
                kids = kids,
                chosen = goingRating ?: limits?.ageRating,
                wrong = ageWrong,
                pick = { rating ->
                    limits?.takeIf { goingRating == null && it.ageRating != rating }
                        ?.let { putLimits(it.toBuilder().setAgeRating(rating).build(), confirmed = false) }
                },
                turnKids = { on ->
                    kids = on
                    ageWrong = null
                    send({ setKids(on) }) { kept -> if (!kept) { kids = !on; ageWrong = words["error.try_again"] } }
                },
                back = { showAges = false },
            )
            if (unconfirmed != null) {
                ConfirmPasswordSheet(words, passwordWrong, confirming, done = ::confirm) { unconfirmed = null }
            }
        }
        return
    }

    Box(Modifier.fillMaxSize().background(Back), contentAlignment = Alignment.TopCenter) {
        Column(
            Modifier
                .fillMaxSize()
                .widthIn(max = 640.dp)
                .statusBarsPadding()
                .navigationBarsPadding()
                .verticalScroll(rememberScrollState()),
        ) {
            PageBar(words["profile.edit"].orEmpty(), words["common.back"].orEmpty(), ::close)

            Spacer(Modifier.height(4.dp))

            // Large centered 108 dp avatar tile with white rounded-square pencil badge (capture 161811).
            Box(
                Modifier
                    .align(Alignment.CenterHorizontally)
                    .size(108.dp)
                    .clickable { showAvatarPicker = true }
                    // A face with a pencil over it and no words anywhere near it.
                    .says(words["say.avatar_pick"].orEmpty()),
            ) {
                val previewProfile = person.toBuilder().apply { avatar?.let(::setAvatar) }.setKids(kids).setName(name).build()
                Face(
                    person = previewProfile,
                    server = seen.server,
                    modifier = Modifier.fillMaxSize(),
                    shape = cardShape,
                    fontSize = 44.sp,
                )

                val badgeShape = RoundedCornerShape(6.dp)
                Box(
                    Modifier
                        .align(Alignment.BottomEnd)
                        .offset(x = 4.dp, y = 4.dp)
                        .size(26.dp)
                        .background(Color.White, badgeShape),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painterResource(R.drawable.icon_pencil),
                        null,
                        Modifier.size(16.dp),
                        tint = Back,
                    )
                }
            }

            // Reference 161811: the face ends at 210.3 and the field starts at 233.5.
            Spacer(Modifier.height(24.dp))

            // Centered 301 x 56 dp name field (capture 161811).
            Column(
                Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                ProfileNameField(
                    label = words["profile.name"].orEmpty(),
                    name = name,
                    most = nameMax,
                    wrong = nameError,
                    typed = {
                        name = it
                        nameError = null
                        refusedName = null
                        closing = false
                    },
                    left = ::saveName,
                )
            }

            Spacer(Modifier.height(20.dp))

            // Stacked Plate option cards (capture 161811: 16 dp edge, 8 dp gap, 64 dp minHeight).
            Column(
                Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                // With no level to show, the Kids switch keeps its old place here.
                if (limits == null && limitsRefused && !person.main) {
                    KidsCard(words, kids) { on ->
                        kids = on
                        nameError = null
                        send({ setKids(on) }) { kept -> if (!kept) { kids = !on; nameError = words["error.try_again"] } }
                    }
                }

                // What the profile may watch, with the Kids switch on its page, as on the iPhone.
                limits?.let { held ->
                    val age = AgeWords.of(held.ageRating, kids, words)
                    EditOptionCard(
                        icon = R.drawable.icon_report,
                        title = age.name,
                        subtitle = age.help,
                        onClick = {
                            ageWrong = null
                            showAges = true
                        },
                    )
                }

                // Profile Lock card
                EditOptionCard(
                    icon = if (hasPin) R.drawable.icon_locked else R.drawable.icon_lock_open,
                    iconTint = if (hasPin) Accent else Color.White,
                    title = words["profile.lock"].orEmpty(),
                    subtitle = if (hasPin) words["settings.on"].orEmpty() else words["profile.settings.lock"].orEmpty(),
                    onClick = { showLockFlow = true },
                )

                // Display Language card
                val currentLangName = languages.firstOrNull { it.code == language }?.name
                    ?: words["language.name"]?.takeIf { it.isNotBlank() && language == seen.language }
                    ?: language
                EditOptionCard(
                    icon = R.drawable.icon_language,
                    title = words["profile.language"].orEmpty(),
                    subtitle = currentLangName,
                    onClick = { showLanguagePicker = true },
                )

                // Active-profile personal settings (capture 161811): Audio & Subtitles, Subtitle
                // appearance, Autoplay next, Autoplay previews, Viewing History, Clear history.
                if (isActive) {
                    EditOptionCard(
                        icon = R.drawable.icon_subtitles,
                        title = words["player.audio_subtitles"].orEmpty(),
                        subtitle = spokenSummary(),
                        onClick = { showSpokenPicker = true },
                    )
                    EditOptionCard(
                        icon = R.drawable.icon_info,
                        title = words["settings.subtitles"].orEmpty(),
                        subtitle = subtitleSizeLabel(),
                        onClick = { showSubtitleLook = true },
                    )
                    EditSwitchCard(
                        icon = R.drawable.icon_next,
                        title = words["settings.autoplay_next"].orEmpty(),
                        checked = autoplayNext,
                        stateLabel = if (autoplayNext) words["settings.on"].orEmpty() else words["settings.off"].orEmpty(),
                        onToggle = {
                            autoplayNext = !autoplayNext
                            sendSetting(SettingKey.SETTING_KEY_AUTOPLAY_NEXT, autoplayNext.toString())
                        },
                    )
                    EditSwitchCard(
                        icon = R.drawable.icon_play,
                        title = words["settings.autoplay_previews"].orEmpty(),
                        checked = autoplayPreviews,
                        stateLabel = if (autoplayPreviews) words["settings.on"].orEmpty() else words["settings.off"].orEmpty(),
                        onToggle = {
                            autoplayPreviews = !autoplayPreviews
                            sendSetting(SettingKey.SETTING_KEY_AUTOPLAY_PREVIEWS, autoplayPreviews.toString())
                        },
                    )
                    EditOptionCard(
                        icon = R.drawable.icon_episodes,
                        title = words["settings.history"].orEmpty(),
                        subtitle = "",
                        onClick = {
                            saveName()
                            out()
                            shell.go(Address.ACTIVITY)
                        },
                    )
                    EditOptionCard(
                        icon = R.drawable.icon_restart,
                        title = if (historyCleared) words["settings.cleared"].orEmpty() else words["settings.clear_history"].orEmpty(),
                        subtitle = "",
                        onClick = { if (!historyCleared) showClearHistoryConfirm = true },
                    )
                }
            }

            // Delete Profile button at bottom with icon (android_edit_profile_bottom.png, non-main only)
            if (!person.main) {
                Spacer(Modifier.height(28.dp))
                Row(
                    Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 24.dp)
                        .clip(cardShape)
                        .clickable { showDeleteConfirm = true }
                        .saysItsWords()
                        .padding(vertical = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    // Crisp trash can glyph matching android_edit_profile.png
                    Canvas(Modifier.size(20.dp)) {
                        val s = 1.6.dp.toPx()
                        val w = size.width
                        val h = size.height
                        drawLine(Color.White, Offset(w * 0.16f, h * 0.24f), Offset(w * 0.84f, h * 0.24f), s, StrokeCap.Round)
                        drawRoundRect(
                            color = Color.White,
                            topLeft = Offset(w * 0.36f, h * 0.10f),
                            size = Size(w * 0.28f, h * 0.14f),
                            cornerRadius = CornerRadius(2.dp.toPx()),
                            style = Stroke(width = s),
                        )
                        drawRoundRect(
                            color = Color.White,
                            topLeft = Offset(w * 0.23f, h * 0.26f),
                            size = Size(w * 0.54f, h * 0.64f),
                            cornerRadius = CornerRadius(2.5.dp.toPx()),
                            style = Stroke(width = s),
                        )
                        drawLine(Color.White, Offset(w * 0.42f, h * 0.42f), Offset(w * 0.42f, h * 0.74f), s, StrokeCap.Round)
                        drawLine(Color.White, Offset(w * 0.58f, h * 0.42f), Offset(w * 0.58f, h * 0.74f), s, StrokeCap.Round)
                    }
                    Text(
                        words["profile.delete"].orEmpty(),
                        color = Color.White,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }

            Spacer(Modifier.height(32.dp))
        }

        // Avatar Picker Bottom Sheet
        if (showAvatarPicker) {
            AvatarPickerSheet(
                seen = seen,
                sets = sets,
                currentAvatar = avatar,
                onSelect = { selected ->
                    val worn = avatar
                    avatar = selected
                    showAvatarPicker = false
                    nameError = null
                    send({ setAvatar(selected) }) { kept -> if (!kept) { avatar = worn; nameError = words["error.try_again"] } }
                },
                onDismiss = { showAvatarPicker = false },
            )
        }

        // Language Picker Bottom Sheet
        if (showLanguagePicker) {
            LanguagePickerSheet(
                words = words,
                languages = languages,
                current = language,
                onSelect = { selected ->
                    val spoken = language
                    language = selected
                    showLanguagePicker = false
                    nameError = null
                    send({ setLanguage(selected) }) { kept ->
                        when {
                            !kept -> { language = spoken; nameError = words["error.try_again"] }
                            // The app speaks the language of whoever is watching, not of a profile only being edited.
                            isActive -> shell.speak(selected)
                        }
                    }
                },
                onDismiss = { showLanguagePicker = false },
            )
        }

        // Profile Lock Flow Sheet
        if (showLockFlow) {
            LockFlowSheet(
                shell = shell,
                seen = seen,
                person = person,
                hasPin = hasPin,
                pinDigits = pinDigits,
                onComplete = { newHasPin ->
                    hasPin = newHasPin
                    showLockFlow = false
                },
                onDismiss = { showLockFlow = false },
            )
        }

        // Spoken Audio & Subtitle Languages Bottom Sheet
        if (showSpokenPicker) {
            SpokenLanguagesSheet(
                words = words,
                languages = languages,
                audio = audioLang,
                subtitle = subLang,
                onPickAudio = { code ->
                    audioLang = code
                    sendSetting(SettingKey.SETTING_KEY_AUDIO_LANGUAGE, code)
                },
                onPickSubtitle = { code ->
                    subLang = code.takeIf { it.isNotBlank() }
                    sendSetting(SettingKey.SETTING_KEY_SUBTITLE_LANGUAGE, code)
                },
                onDismiss = { showSpokenPicker = false },
            )
        }

        // Clear Viewing History Confirmation Sheet
        if (showClearHistoryConfirm) {
            ClearHistoryConfirmSheet(
                words = words,
                onConfirm = {
                    showClearHistoryConfirm = false
                    shell.act(ActionCommand(command = CommandClearHistory))
                    historyCleared = true
                },
                onDismiss = { showClearHistoryConfirm = false },
            )
        }

        // Delete Confirmation Sheet
        if (showDeleteConfirm) {
            DeleteConfirmSheet(
                words = words,
                onConfirm = {
                    showDeleteConfirm = false
                    deleteProfile()
                },
                onDismiss = { showDeleteConfirm = false },
            )
        }
    }
}

/** Avatar picker bottom sheet showing picture rows. */
@Composable
private fun AvatarPickerSheet(
    seen: Seen,
    sets: AvatarSets?,
    currentAvatar: String?,
    onSelect: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val words = seen.words
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.6f))
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onDismiss,
            ),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            Modifier
                .widthIn(max = 560.dp)
                .fillMaxWidth()
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {},
                )
                .background(
                    Plate,
                    RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp),
                )
                .navigationBarsPadding()
                .padding(vertical = 24.dp),
        ) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 24.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    words["profile.icon"].orEmpty(),
                    color = Color.White,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                )
                Box(
                    Modifier
                        .size(48.dp)
                        .clickable(onClick = onDismiss)
                        .saysItsWords(),
                    contentAlignment = Alignment.CenterEnd,
                ) {
                    Text(
                        words["common.cancel"].orEmpty(),
                        color = Muted,
                        fontSize = 15.sp,
                    )
                }
            }

            Spacer(Modifier.height(12.dp))

            LazyColumn(
                Modifier.fillMaxWidth(),
                contentPadding = PaddingValues(bottom = 16.dp),
                verticalArrangement = Arrangement.spacedBy(20.dp),
            ) {
                // Currently worn picture row (History) if applicable
                val worn = currentAvatar?.takeIf { it.startsWith("/") }
                if (worn != null) {
                    item {
                        Column(Modifier.fillMaxWidth()) {
                            Text(
                                words["profile.icon.history"].orEmpty(),
                                color = Color.White,
                                fontSize = 15.sp,
                                fontWeight = FontWeight.SemiBold,
                                modifier = Modifier.padding(horizontal = 24.dp, vertical = 6.dp),
                            )
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 24.dp),
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                item {
                                    val shape = RoundedCornerShape(Corner.CARD.dp)
                                    Box(
                                        Modifier
                                            .size(72.dp)
                                            .clip(shape)
                                            .border(2.dp, Color.White, shape)
                                            .clickable { onSelect(worn) }
                                            // A picture of nothing nameable. What can honestly be
                                            // said is which set it is from and that it is the one
                                            // being worn; the set's name is drawn above the row,
                                            // out of a reader's reach.
                                            .says(
                                                words["say.avatar_in_set"].orEmpty()
                                                    .fill("set", words["profile.icon.history"].orEmpty())
                                                    .fill("n", 1),
                                                words["say.chosen"].orEmpty(),
                                            ),
                                    ) {
                                        Art(seen.server + worn, Modifier.fillMaxSize(), AvatarBox, AvatarBox)
                                    }
                                }
                            }
                        }
                    }
                }

                // Theme sets
                val allSets = sets?.setsList.orEmpty()
                items(allSets, key = { it.name }) { set ->
                    Column(Modifier.fillMaxWidth()) {
                        Text(
                            set.name,
                            color = Color.White,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.padding(horizontal = 24.dp, vertical = 6.dp),
                        )
                        LazyRow(
                            contentPadding = PaddingValues(horizontal = 24.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            itemsIndexed(set.picturesList, key = { _, picture -> picture.path }) { index, picture ->
                                val isSelected = picture.path == currentAvatar
                                val shape = RoundedCornerShape(Corner.CARD.dp)
                                Box(
                                    Modifier
                                        .size(72.dp)
                                        .clip(shape)
                                        .then(
                                            if (isSelected) Modifier.border(2.dp, Color.White, shape)
                                            else Modifier,
                                        )
                                        .clickable { onSelect(picture.path) }
                                        .says(
                                            words["say.avatar_in_set"].orEmpty()
                                                .fill("set", set.name)
                                                .fill("n", index + 1),
                                            if (isSelected) words["say.chosen"].orEmpty() else "",
                                        ),
                                ) {
                                    Art(seen.server + picture.path, Modifier.fillMaxSize(), AvatarBox, AvatarBox)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/** Language selection bottom sheet displaying native language names. */
@Composable
private fun LanguagePickerSheet(
    words: Map<String, String>,
    languages: List<Language>,
    current: String,
    onSelect: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.6f))
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onDismiss,
            ),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            Modifier
                .widthIn(max = 560.dp)
                .fillMaxWidth()
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {},
                )
                .background(
                    Plate,
                    RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp),
                )
                .navigationBarsPadding()
                .padding(vertical = 24.dp),
        ) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 24.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    words["profile.language"].orEmpty(),
                    color = Color.White,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                )
                Box(
                    Modifier
                        .size(48.dp)
                        .clickable(onClick = onDismiss)
                        .saysItsWords(),
                    contentAlignment = Alignment.CenterEnd,
                ) {
                    Text(
                        words["common.cancel"].orEmpty(),
                        color = Muted,
                        fontSize = 15.sp,
                    )
                }
            }

            Spacer(Modifier.height(8.dp))

            LazyColumn(
                Modifier.fillMaxWidth(),
                contentPadding = PaddingValues(vertical = 8.dp),
            ) {
                items(languages, key = { it.code }) { lang ->
                    val isChosen = lang.code == current
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clickable { onSelect(lang.code) }
                            // The language's own name is drawn here; the tick beside the one in use
                            // is a picture, so it is said as the row's state.
                            .saysItsWords(if (isChosen) words["say.chosen"].orEmpty() else "")
                            .padding(horizontal = 24.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            lang.name,
                            color = if (isChosen) Accent else Color.White,
                            fontSize = 16.sp,
                            fontWeight = if (isChosen) FontWeight.Bold else FontWeight.Normal,
                        )
                        if (isChosen) {
                            Icon(
                                painterResource(R.drawable.icon_check),
                                null,
                                Modifier.size(20.dp),
                                tint = Accent,
                            )
                        }
                    }
                }
            }
        }
    }
}

/** Profile PIN setup or removal flow bottom sheet. */
@Composable
private fun LockFlowSheet(
    shell: Shell,
    seen: Seen,
    person: Profile,
    hasPin: Boolean,
    pinDigits: Int,
    onComplete: (Boolean) -> Unit,
    onDismiss: () -> Unit,
) {
    val words = seen.words
    val scope = rememberCoroutineScope()
    var step by remember { mutableStateOf(LockStep.PASSWORD) }
    var password by remember { mutableStateOf("") }
    var firstPin by remember { mutableStateOf("") }
    var secondPin by remember { mutableStateOf("") }
    var errorMessage by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }

    val passwordFocus = remember { FocusRequester() }
    val pinFocus = remember { FocusRequester() }

    LaunchedEffect(step) {
        if (step == LockStep.PASSWORD) {
            passwordFocus.requestFocus()
        } else {
            pinFocus.requestFocus()
        }
    }

    fun submitPin(pinToSet: String?) {
        if (busy) return
        busy = true
        scope.launch {
            val body = PinSet.newBuilder().apply { pinToSet?.let(::setPin) }.build().toByteArray()
            val answer = shell.write("PUT", "/v1/profiles/${person.id}/pin", body)
            busy = false
            if (answer == null) {
                errorMessage = words["error.try_again"]
            } else {
                shell.read("/v1/profiles", ProfileList::parseFrom)?.let { shell.keepAll(it.profilesList) }
                onComplete(pinToSet != null)
            }
        }
    }

    fun verifyPassword() {
        if (password.isBlank() || busy) return
        busy = true
        errorMessage = null
        scope.launch {
            val body = Confirm.newBuilder().setPassword(password).build().toByteArray()
            val answer = shell.write("POST", "/v1/auth/confirm", body)
            busy = false
            password = ""
            if (answer == null) {
                errorMessage = words["error.sign_in"]
            } else if (hasPin) {
                submitPin(null)
            } else {
                step = LockStep.FIRST
                errorMessage = null
            }
        }
    }

    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.6f))
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onDismiss,
            )
            .says(words["say.close"].orEmpty()),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Box(
            Modifier
                .widthIn(max = 560.dp)
                .fillMaxWidth()
                .pointerInput(Unit) { detectTapGestures {} }
                .background(
                    Plate,
                    RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp),
                )
                .navigationBarsPadding()
                .padding(horizontal = 24.dp, vertical = 28.dp),
        ) {
            Column(
                Modifier.fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                val titleKey = when {
                    hasPin -> "profile.lock.remove"
                    else -> "profile.lock"
                }
                Text(
                    words[titleKey].orEmpty(),
                    color = Color.White,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                )

                Spacer(Modifier.height(8.dp))

                val helpKey = when (step) {
                    LockStep.PASSWORD -> "profile.lock.password.help"
                    LockStep.FIRST -> "profile.lock.pin.help"
                    LockStep.SECOND -> "profile.lock.confirm.help"
                }
                Text(
                    words[helpKey].orEmpty(),
                    color = Muted,
                    fontSize = 14.sp,
                    textAlign = TextAlign.Center,
                )

                Spacer(Modifier.height(24.dp))

                when (step) {
                    LockStep.PASSWORD -> {
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .background(Raised, RoundedCornerShape(Corner.FIELD.dp))
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                        ) {
                            BasicTextField(
                                value = password,
                                onValueChange = { password = it; errorMessage = null },
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .focusRequester(passwordFocus)
                                    .says(words["signin.password"].orEmpty()),
                                textStyle = TextStyle(
                                    color = Color.White,
                                    fontSize = 16.sp,
                                    fontFamily = BrandFont,
                                ),
                                singleLine = true,
                                visualTransformation = PasswordVisualTransformation(),
                                keyboardOptions = KeyboardOptions(
                                    keyboardType = KeyboardType.Password,
                                    imeAction = ImeAction.Done,
                                ),
                                keyboardActions = KeyboardActions(onDone = { verifyPassword() }),
                                cursorBrush = SolidColor(Color.White),
                            )
                        }

                        if (errorMessage != null) {
                            Spacer(Modifier.height(10.dp))
                            Text(
                                errorMessage.orEmpty(),
                                color = Join,
                                fontSize = 13.sp,
                                textAlign = TextAlign.Center,
                            )
                        }

                        Spacer(Modifier.height(24.dp))

                        Row(
                            Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(16.dp),
                        ) {
                            Box(
                                Modifier
                                    .weight(1f)
                                    .height(48.dp)
                                    .background(Raised, RoundedCornerShape(Corner.BUTTON.dp))
                                    .clickable(onClick = onDismiss)
                                    .saysItsWords(),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    words["common.cancel"].orEmpty(),
                                    color = Color.White,
                                    fontSize = 16.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                            }
                            Box(
                                Modifier
                                    .weight(1f)
                                    .height(48.dp)
                                    .background(Accent, RoundedCornerShape(Corner.BUTTON.dp))
                                    .clickable(enabled = password.isNotBlank() && !busy, onClick = ::verifyPassword)
                                    .saysItsWords(),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    words["common.next"].orEmpty(),
                                    color = Color.White,
                                    fontSize = 16.sp,
                                    fontWeight = FontWeight.Bold,
                                )
                            }
                        }
                    }

                    LockStep.FIRST, LockStep.SECOND -> {
                        val currentPin = if (step == LockStep.FIRST) firstPin else secondPin
                        val fieldShape = RoundedCornerShape(Corner.FIELD.dp)

                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            for (i in 0 until pinDigits) {
                                val entered = i < currentPin.length
                                val isCurrent = i == currentPin.length
                                Box(
                                    Modifier
                                        .size(width = 52.dp, height = 56.dp)
                                        .background(Raised, fieldShape)
                                        .then(
                                            if (isCurrent) Modifier.border(2.dp, Color.White, fieldShape)
                                            else Modifier,
                                        )
                                        // A dot a digit: the field below is what a reader uses.
                                        .decoration(),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    if (entered) {
                                        Text(
                                            "•",
                                            color = Color.White,
                                            fontSize = 28.sp,
                                            fontWeight = FontWeight.Bold,
                                        )
                                    }
                                }
                            }
                        }

                        // Invisible input capturing digits
                        BasicTextField(
                            value = currentPin,
                            onValueChange = { input ->
                                val digits = input.filter { it.isDigit() }.take(pinDigits)
                                errorMessage = null
                                if (step == LockStep.FIRST) {
                                    firstPin = digits
                                    if (digits.length == pinDigits) {
                                        step = LockStep.SECOND
                                        secondPin = ""
                                    }
                                } else {
                                    secondPin = digits
                                    if (digits.length == pinDigits) {
                                        if (digits == firstPin) {
                                            submitPin(digits)
                                        } else {
                                            errorMessage = words["profile.lock.mismatch"]
                                            firstPin = ""
                                            secondPin = ""
                                            step = LockStep.FIRST
                                        }
                                    }
                                }
                            },
                            modifier = Modifier
                                .focusRequester(pinFocus)
                                .size(1.dp)
                                .alpha(0f)
                                .says(words["say.pin"].orEmpty()),
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword),
                            cursorBrush = SolidColor(Color.Transparent),
                        )

                        if (errorMessage != null) {
                            Spacer(Modifier.height(14.dp))
                            Text(
                                errorMessage.orEmpty(),
                                color = Join,
                                fontSize = 13.sp,
                                textAlign = TextAlign.Center,
                            )
                        }

                        Spacer(Modifier.height(24.dp))

                        Box(
                            Modifier
                                .fillMaxWidth()
                                .height(48.dp)
                                .background(Raised, RoundedCornerShape(Corner.BUTTON.dp))
                                .clickable(onClick = onDismiss)
                                .saysItsWords(),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                words["common.cancel"].orEmpty(),
                                color = Color.White,
                                fontSize = 16.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                }
            }
        }
    }
}

/** Delete confirmation bottom sheet. */
@Composable
private fun DeleteConfirmSheet(
    words: Map<String, String>,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.6f))
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onDismiss,
            ),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            Modifier
                .widthIn(max = 560.dp)
                .fillMaxWidth()
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {},
                )
                .background(
                    Plate,
                    RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp),
                )
                .navigationBarsPadding()
                .padding(horizontal = 24.dp, vertical = 28.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                words["profile.delete.ask"].orEmpty(),
                color = Color.White,
                fontSize = 18.sp,
                fontWeight = FontWeight.Bold,
            )

            Spacer(Modifier.height(24.dp))

            Box(
                Modifier
                    .fillMaxWidth()
                    .height(48.dp)
                    .background(Join, RoundedCornerShape(Corner.BUTTON.dp))
                    .clickable(onClick = onConfirm)
                    .saysItsWords(),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    words["profile.delete"].orEmpty(),
                    color = Color.White,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Bold,
                )
            }

            Spacer(Modifier.height(12.dp))

            Box(
                Modifier
                    .fillMaxWidth()
                    .height(48.dp)
                    .background(Raised, RoundedCornerShape(Corner.BUTTON.dp))
                    .clickable(onClick = onDismiss)
                    .saysItsWords(),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    words["common.cancel"].orEmpty(),
                    color = Color.White,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                )
            }
        }
    }
}

/**
 * The name of a profile, 301 wide and 56 high (capture 161811). What is wrong with it is said under
 * it. [left] runs when the viewer is done with the field: Done on the keyboard, or a tap elsewhere.
 */
@Composable
internal fun ProfileNameField(
    label: String,
    name: String,
    most: Int,
    wrong: String?,
    typed: (String) -> Unit,
    left: () -> Unit = {},
) {
    var here by remember { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    val shape = RoundedCornerShape(Corner.FIELD.dp)
    Box(
        Modifier
            .widthIn(max = 301.dp)
            .fillMaxWidth()
            .defaultMinSize(minHeight = 56.dp)
            .background(Color.White.copy(alpha = 0.16f), shape)
            .then(if (here || wrong != null) Modifier.border(2.dp, if (wrong != null) Join else Color.White, shape) else Modifier)
            .padding(horizontal = 12.dp, vertical = 16.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        BasicTextField(
            value = name,
            onValueChange = { if (it.length <= most) typed(it) },
            modifier = Modifier
                .fillMaxWidth()
                .onFocusChanged { now ->
                    if (here && !now.isFocused) left()
                    here = now.isFocused
                }
                .says(label),
            textStyle = TextStyle(color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.Normal, fontFamily = BrandFont),
            singleLine = true,
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { focus.clearFocus() }),
            cursorBrush = SolidColor(Color.White),
        )
        if (name.isEmpty()) Text(label, color = Muted, fontSize = 17.sp)
    }
    if (wrong != null) {
        Text(
            wrong,
            color = Join,
            fontSize = 13.sp,
            modifier = Modifier.widthIn(max = 301.dp).fillMaxWidth().padding(top = 6.dp),
        )
    }
}

/** Whether a profile is a child's. */
@Composable
internal fun KidsCard(words: Map<String, String>, on: Boolean, turn: (Boolean) -> Unit) {
    val shape = RoundedCornerShape(Corner.CARD.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 64.dp)
            .clip(shape)
            .background(Plate)
            .border(1.dp, CardBorder, shape)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(painterResource(R.drawable.icon_face), null, Modifier.size(24.dp), tint = Color.White)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
            Text(words["profile.age.kids"].orEmpty(), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
            Text(words["profile.age.kids.help"].orEmpty(), color = SecondInk, fontSize = 13.sp)
        }
        Switch(
            checked = on,
            onCheckedChange = turn,
            modifier = Modifier.saysSwitch(words["profile.add.kids"].orEmpty()),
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
private fun EditOptionCard(
    icon: Int,
    title: String,
    subtitle: String,
    iconTint: Color = Color.White,
    onClick: () -> Unit,
) {
    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 64.dp)
            .clip(cardShape)
            .background(Plate)
            .border(1.dp, CardBorder, cardShape)
            .clickable(onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(painterResource(icon), null, Modifier.size(24.dp), tint = iconTint)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
            Text(title, color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
            if (subtitle.isNotBlank()) {
                Text(subtitle, color = SecondInk, fontSize = 13.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
        }
        Icon(painterResource(R.drawable.icon_onward), null, Modifier.size(24.dp), tint = Color.White)
    }
}

@Composable
private fun EditSwitchCard(
    icon: Int,
    title: String,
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
            .border(1.dp, CardBorder, cardShape)
            .clickable(onClick = onToggle)
            .saysItsWords(stateLabel)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(painterResource(icon), null, Modifier.size(24.dp), tint = Color.White)
        Text(title, Modifier.weight(1f), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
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
private fun SpokenLanguagesSheet(
    words: Map<String, String>,
    languages: List<Language>,
    audio: String?,
    subtitle: String?,
    onPickAudio: (String) -> Unit,
    onPickSubtitle: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var reading by remember { mutableStateOf(false) }
    val current = if (reading) subtitle.orEmpty() else audio.orEmpty()
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.6f))
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onDismiss,
            ),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            Modifier
                .widthIn(max = 560.dp)
                .fillMaxWidth()
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {},
                )
                .background(Plate, RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp))
                .navigationBarsPadding()
                .padding(vertical = 20.dp),
        ) {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(words["player.audio_subtitles"].orEmpty(), color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                Box(
                    Modifier.size(48.dp).clickable(onClick = onDismiss).saysItsWords(),
                    contentAlignment = Alignment.CenterEnd,
                ) {
                    Text(words["common.done"].orEmpty(), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                }
            }
            Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp)) {
                listOf(false to words["player.audio"].orEmpty(), true to words["player.subtitles"].orEmpty()).forEach { (isSub, label) ->
                    val on = reading == isSub
                    Column(
                        Modifier
                            .weight(1f)
                            .clickable { reading = isSub }
                            .saysItsWords(if (on) words["say.chosen"].orEmpty() else "")
                            .padding(top = 8.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Text(label, color = if (on) Color.White else Muted, fontSize = 15.sp, fontWeight = if (on) FontWeight.Bold else FontWeight.Medium)
                        Spacer(Modifier.height(8.dp))
                        Box(Modifier.fillMaxWidth().height(if (on) 3.dp else 1.dp).background(if (on) Accent else CardBorder))
                    }
                }
            }
            LazyColumn(Modifier.fillMaxWidth().height(320.dp), contentPadding = PaddingValues(vertical = 8.dp)) {
                if (reading) {
                    item(key = "sub-off") {
                        val chosen = current.isEmpty()
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .clickable { onPickSubtitle("") }
                                .saysItsWords(if (chosen) words["say.chosen"].orEmpty() else "")
                                .padding(horizontal = 24.dp, vertical = 14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(words["player.subtitles_off"].orEmpty(), color = if (chosen) Accent else Color.White, fontSize = 16.sp, fontWeight = if (chosen) FontWeight.Bold else FontWeight.Normal)
                            if (chosen) Icon(painterResource(R.drawable.icon_check), null, Modifier.size(20.dp), tint = Accent)
                        }
                    }
                }
                items(languages, key = { it.code }) { lang ->
                    val chosen = lang.code == current
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clickable { if (reading) onPickSubtitle(lang.code) else onPickAudio(lang.code) }
                            .saysItsWords(if (chosen) words["say.chosen"].orEmpty() else "")
                            .padding(horizontal = 24.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(lang.name, color = if (chosen) Accent else Color.White, fontSize = 16.sp, fontWeight = if (chosen) FontWeight.Bold else FontWeight.Normal)
                        if (chosen) Icon(painterResource(R.drawable.icon_check), null, Modifier.size(20.dp), tint = Accent)
                    }
                }
            }
        }
    }
}

@Composable
private fun SubtitleAppearancePage(
    words: Map<String, String>,
    subSize: String,
    subColor: String,
    subBg: String,
    onSize: (String) -> Unit,
    onColor: (String) -> Unit,
    onBg: (String) -> Unit,
    onBack: () -> Unit,
) {
    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    val chipShape = RoundedCornerShape(Corner.CHIP.dp)
    val previewSp = when (subSize) {
        "0" -> 13.sp
        "2" -> 19.sp
        else -> 16.sp
    }
    val isYellow = subColor.equals("#ffff00", ignoreCase = true)
    val isBlackBg = subBg == "black" || subBg == "#000000"
    val previewInk = if (isYellow) Color(0xFFFFFF00) else Color.White
    val previewBg = if (isBlackBg) Color.Black else Color.Transparent

    Box(Modifier.fillMaxSize().background(Back), contentAlignment = Alignment.TopCenter) {
        Column(
            Modifier
                .fillMaxSize()
                .widthIn(max = 640.dp)
                .statusBarsPadding()
                .navigationBarsPadding(),
        ) {
            PageBar(words["settings.subtitles"].orEmpty(), words["common.back"].orEmpty(), onBack)
            Column(
                Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Box(
                    Modifier
                        .fillMaxWidth()
                        .height(160.dp)
                        .clip(cardShape)
                        .background(SubtitlePreviewBackdrop)
                        .border(1.dp, CardBorder, cardShape)
                        .padding(horizontal = 16.dp, vertical = 14.dp),
                    contentAlignment = Alignment.BottomCenter,
                ) {
                    Text(
                        words["settings.subtitle_preview"].orEmpty(),
                        Modifier
                            .background(previewBg, RoundedCornerShape((Corner.CHIP / 3).dp))
                            .padding(horizontal = 10.dp, vertical = 4.dp),
                        color = previewInk,
                        fontSize = previewSp,
                        fontWeight = FontWeight.SemiBold,
                        textAlign = TextAlign.Center,
                    )
                }

                // Text size card (A / A / A)
                Row(
                    Modifier
                        .fillMaxWidth()
                        .defaultMinSize(minHeight = 64.dp)
                        .clip(cardShape)
                        .background(Plate)
                        .border(1.dp, CardBorder, cardShape)
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(words["settings.subtitle_size"].orEmpty(), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        listOf(
                            Triple("0", 12.sp, words["settings.size_small"].orEmpty()),
                            Triple("1", 16.sp, words["settings.size_medium"].orEmpty()),
                            Triple("2", 20.sp, words["settings.size_large"].orEmpty()),
                        ).forEach { (code, sampleSp, label) ->
                            val selected = subSize == code
                            Box(
                                Modifier
                                    .defaultMinSize(minWidth = 48.dp, minHeight = 44.dp)
                                    .clip(chipShape)
                                    .background(if (selected) Color.White else Color.White.copy(alpha = 0.08f))
                                    .clickable { onSize(code) }
                                    .says(label, if (selected) words["say.chosen"].orEmpty() else "")
                                    .padding(horizontal = 12.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text("A", color = if (selected) Back else Color.White, fontSize = sampleSp, fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                }

                // Text colour card
                Row(
                    Modifier
                        .fillMaxWidth()
                        .defaultMinSize(minHeight = 64.dp)
                        .clip(cardShape)
                        .background(Plate)
                        .border(1.dp, CardBorder, cardShape)
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(words["settings.subtitle_color"].orEmpty(), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        listOf("#ffffff" to words["settings.color_white"].orEmpty(), "#ffff00" to words["settings.color_yellow"].orEmpty()).forEach { (hex, label) ->
                            val selected = subColor.equals(hex, ignoreCase = true)
                            Box(
                                Modifier
                                    .defaultMinSize(minWidth = 48.dp, minHeight = 44.dp)
                                    .clip(chipShape)
                                    .background(if (selected) Color.White else Color.White.copy(alpha = 0.08f))
                                    .clickable { onColor(hex) }
                                    .saysItsWords(if (selected) words["say.chosen"].orEmpty() else "")
                                    .padding(horizontal = 12.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(label, color = if (selected) Back else Color.White, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                            }
                        }
                    }
                }

                // Background card
                Row(
                    Modifier
                        .fillMaxWidth()
                        .defaultMinSize(minHeight = 64.dp)
                        .clip(cardShape)
                        .background(Plate)
                        .border(1.dp, CardBorder, cardShape)
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(words["settings.subtitle_background"].orEmpty(), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        listOf("none" to words["settings.bg_none"].orEmpty(), "black" to words["settings.bg_black"].orEmpty()).forEach { (bg, label) ->
                            val selected = if (bg == "black") isBlackBg else !isBlackBg
                            Box(
                                Modifier
                                    .defaultMinSize(minWidth = 48.dp, minHeight = 44.dp)
                                    .clip(chipShape)
                                    .background(if (selected) Color.White else Color.White.copy(alpha = 0.08f))
                                    .clickable { onBg(bg) }
                                    .saysItsWords(if (selected) words["say.chosen"].orEmpty() else "")
                                    .padding(horizontal = 12.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(label, color = if (selected) Back else Color.White, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ClearHistoryConfirmSheet(
    words: Map<String, String>,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
) {
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.6f))
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onDismiss,
            ),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            Modifier
                .widthIn(max = 560.dp)
                .fillMaxWidth()
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {},
                )
                .background(Plate, RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp))
                .navigationBarsPadding()
                .padding(horizontal = 24.dp, vertical = 28.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                words["settings.clear_history.ask"].orEmpty(),
                color = Color.White,
                fontSize = 18.sp,
                fontWeight = FontWeight.Bold,
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(24.dp))
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(48.dp)
                    .background(Accent, RoundedCornerShape(Corner.BUTTON.dp))
                    .clickable(onClick = onConfirm)
                    .saysItsWords(),
                contentAlignment = Alignment.Center,
            ) {
                Text(words["settings.clear_history"].orEmpty(), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
            }
            Spacer(Modifier.height(12.dp))
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(48.dp)
                    .background(Raised, RoundedCornerShape(Corner.BUTTON.dp))
                    .clickable(onClick = onDismiss)
                    .saysItsWords(),
                contentAlignment = Alignment.Center,
            ) {
                Text(words["common.cancel"].orEmpty(), color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
            }
        }
    }
}
