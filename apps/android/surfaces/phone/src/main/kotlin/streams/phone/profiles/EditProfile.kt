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
import androidx.compose.foundation.shape.CircleShape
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.v1.AvatarSets
import contract.v1.Confirm
import contract.v1.Hello
import contract.v1.Language
import contract.v1.LanguageList
import contract.v1.PinSet
import contract.v1.Profile
import contract.v1.ProfileList
import contract.v1.ProfileUpdate
import kotlinx.coroutines.launch
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.readOrNull
import streams.shared.Accent
import streams.shared.Art
import streams.shared.PhoneBack as Back
import streams.shared.BrandFont
import streams.shared.Corner
import streams.shared.Face
import streams.shared.decoration
import streams.shared.fill
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.saysSwitch
import streams.shared.Join
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.read
import streams.shared.write

private const val DEFAULT_NAME_MAX = 32
private const val DEFAULT_PIN_DIGITS = 4

/** The avatar tiles of the picture chooser, which is the size their picture is asked for. */
private val AvatarBox = 72.dp

private enum class LockStep { PASSWORD, FIRST, SECOND }

/** Edit Profile page on mobile phones. */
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

    var showAvatarPicker by remember { mutableStateOf(false) }
    var showLanguagePicker by remember { mutableStateOf(false) }
    var showLockFlow by remember { mutableStateOf(false) }
    var showDeleteConfirm by remember { mutableStateOf(false) }
    var nameError by remember { mutableStateOf<String?>(null) }
    var saving by remember { mutableStateOf(false) }

    val scope = rememberCoroutineScope()
    val words = seen.words
    val layoutDirection = LocalLayoutDirection.current
    val rtl = layoutDirection == LayoutDirection.Rtl
    val cardShape = RoundedCornerShape(Corner.CARD.dp)

    val hello by produceState<Hello?>(null) {
        value = shell.read("/v1/hello", Hello::parseFrom)
    }
    val nameMax = hello?.takeIf { it.hasLimits() }?.limits
        ?.takeIf { it.hasProfileNameMax() }?.profileNameMax ?: DEFAULT_NAME_MAX
    val pinDigits = hello?.takeIf { it.hasLimits() }?.limits
        ?.takeIf { it.hasPinDigits() }?.pinDigits ?: DEFAULT_PIN_DIGITS

    val sets by produceState<AvatarSets?>(null, person.id) {
        value = shell.read("/v1/profiles/${person.id}/avatars", AvatarSets::parseFrom)
    }

    val languages by produceState<List<Language>>(emptyList()) {
        value = shell.read("/v1/languages", LanguageList::parseFrom)?.languagesList
            .orEmpty()
    }

    BackHandler {
        when {
            showAvatarPicker -> showAvatarPicker = false
            showLanguagePicker -> showLanguagePicker = false
            showLockFlow -> showLockFlow = false
            showDeleteConfirm -> showDeleteConfirm = false
            else -> leave()
        }
    }

    fun save() {
        val trimmed = name.trim().take(nameMax)
        if (trimmed.isEmpty()) {
            nameError = words["error.name"]
            return
        }
        if (saving) return
        saving = true
        scope.launch {
            val change = ProfileUpdate.newBuilder()
                .setName(trimmed)
                .apply { avatar?.let(::setAvatar) }
                .setKids(kids)
                .setLanguage(language)
                .build()
            val body = change.toByteArray()
            val answer = shell.write("PATCH", "/v1/profiles/${person.id}", body)
            val updated = answer?.let { readOrNull { Profile.parseFrom(it) } }
            if (updated != null) {
                shell.keep(updated)
                shell.read("/v1/profiles", ProfileList::parseFrom)?.let { shell.keepAll(it.profilesList) }
                leave()
            } else {
                saving = false
                nameError = words["error.try_again"]
            }
        }
    }

    fun deleteProfile() {
        scope.launch {
            if (shell.write("DELETE", "/v1/profiles/${person.id}") != null) {
                val updated = shell.read("/v1/profiles", ProfileList::parseFrom)?.profilesList
                    ?: seen.profiles.filter { it.id != person.id }
                shell.keepAll(updated)
                leave()
            }
        }
    }

    Box(Modifier.fillMaxSize().background(Back), contentAlignment = Alignment.TopCenter) {
        Column(
            Modifier
                .fillMaxSize()
                .widthIn(max = 560.dp)
                .statusBarsPadding()
                .navigationBarsPadding()
                .verticalScroll(rememberScrollState()),
        ) {
            // Header: Cancel / Back, Title, Save
            Row(
                Modifier
                    .fillMaxWidth()
                    .height(56.dp)
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Box(
                    Modifier
                        .size(48.dp)
                        .clickable(onClick = leave)
                        .says(words["common.cancel"].orEmpty()),
                    contentAlignment = Alignment.CenterStart,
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
                    words["profiles.edit"] ?: words["profile.edit"].orEmpty(),
                    color = Color.White,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                )

                Box(
                    Modifier
                        .size(width = 64.dp, height = 48.dp)
                        .clickable(enabled = !saving, onClick = ::save)
                        .saysItsWords(),
                    contentAlignment = Alignment.CenterEnd,
                ) {
                    Text(
                        words["common.done"].orEmpty(),
                        color = if (saving) Muted else Color.White,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }

            Spacer(Modifier.height(16.dp))

            // Large centered avatar tile with white rounded-square pencil badge (android_edit_profile.png)
            Box(
                Modifier
                    .align(Alignment.CenterHorizontally)
                    .size(100.dp)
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

                // White rounded-square pencil badge overlay matching Netflix Android Edit Profile
                val badgeShape = RoundedCornerShape(6.dp)
                Box(
                    Modifier
                        .align(Alignment.BottomEnd)
                        .offset(x = 4.dp, y = 4.dp)
                        .size(30.dp)
                        .background(Color.White, badgeShape)
                        .border(2.dp, Back, badgeShape),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painterResource(R.drawable.icon_pencil),
                        null,
                        Modifier.size(16.dp),
                        tint = Color.Black,
                    )
                }
            }

            Spacer(Modifier.height(24.dp))

            // Name field
            Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp)) {
                Text(
                    words["profile.name"].orEmpty(),
                    color = Muted,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Medium,
                    modifier = Modifier.padding(bottom = 6.dp),
                )
                Box(
                    Modifier
                        .fillMaxWidth()
                        .background(Raised, RoundedCornerShape(Corner.FIELD.dp))
                        .border(1.dp, Color.White.copy(alpha = 0.10f), RoundedCornerShape(Corner.FIELD.dp))
                        .padding(horizontal = 16.dp, vertical = 14.dp),
                ) {
                    BasicTextField(
                        value = name,
                        onValueChange = {
                            if (it.length <= nameMax) {
                                name = it
                                nameError = null
                            }
                        },
                        // The field's own label is drawn above it as a separate line of text, which
                        // a reader reaching the field never sees, so the field is given it.
                        modifier = Modifier.fillMaxWidth().says(words["profile.name"].orEmpty()),
                        textStyle = TextStyle(
                            color = Color.White,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Normal,
                            fontFamily = BrandFont,
                        ),
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(
                            capitalization = KeyboardCapitalization.Words,
                            imeAction = ImeAction.Done,
                        ),
                        cursorBrush = SolidColor(Color.White),
                    )
                    if (name.isEmpty()) {
                        Text(
                            words["profile.name"].orEmpty(),
                            color = Muted,
                            fontSize = 16.sp,
                        )
                    }
                }
                if (nameError != null) {
                    Text(
                        nameError.orEmpty(),
                        color = Join,
                        fontSize = 12.sp,
                        modifier = Modifier.padding(top = 6.dp, start = 4.dp),
                    )
                }
            }

            Spacer(Modifier.height(20.dp))

            // Stacked Plate option cards matching android_edit_profile.png
            Column(
                Modifier.fillMaxWidth().padding(horizontal = 24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                // Kids toggle switch card (hidden for main profile per Note 77: main profile cannot be Kids).
                if (!person.main) {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clip(cardShape)
                            .background(Plate)
                            .border(1.dp, Color.White.copy(alpha = 0.08f), cardShape)
                            .padding(horizontal = 16.dp, vertical = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        Icon(
                            painterResource(R.drawable.icon_person),
                            null,
                            Modifier.size(22.dp),
                            tint = Color.White,
                        )
                        Column(Modifier.weight(1f)) {
                            Text(
                                words["profile.age.kids"].orEmpty(),
                                color = Color.White,
                                fontSize = 16.sp,
                                fontWeight = FontWeight.Bold,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                words["profile.age.kids.help"].orEmpty(),
                                color = Muted,
                                fontSize = 13.sp,
                            )
                        }
                        Switch(
                            checked = kids,
                            onCheckedChange = { kids = it },
                            modifier = Modifier.saysSwitch(words["profile.add.kids"].orEmpty()),
                            colors = SwitchDefaults.colors(
                                checkedThumbColor = Color.White,
                                checkedTrackColor = Accent,
                                uncheckedThumbColor = Muted,
                                uncheckedTrackColor = Raised,
                            ),
                        )
                    }
                }

                // Profile Lock card
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clip(cardShape)
                        .background(Plate)
                        .border(1.dp, Color.White.copy(alpha = 0.08f), cardShape)
                        .clickable { showLockFlow = true }
                        .saysItsWords()
                        .padding(horizontal = 16.dp, vertical = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Icon(
                        painterResource(if (hasPin) R.drawable.icon_locked else R.drawable.icon_lock_open),
                        null,
                        Modifier.size(22.dp),
                        tint = if (hasPin) Accent else Color.White,
                    )
                    Column(Modifier.weight(1f)) {
                        Text(
                            words["profile.lock"].orEmpty(),
                            color = Color.White,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Bold,
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            if (hasPin) words["profile.lock.remove"].orEmpty() else words["profile.settings.lock"].orEmpty(),
                            color = Muted,
                            fontSize = 13.sp,
                        )
                    }
                    Icon(
                        painterResource(R.drawable.icon_caret_down),
                        null,
                        Modifier.size(18.dp).graphicsLayer { rotationZ = if (rtl) 90f else -90f },
                        tint = Muted,
                    )
                }

                // Display Language card
                val currentLangName = languages.firstOrNull { it.code == language }?.name
                    ?: words["language.name"]?.takeIf { it.isNotBlank() && language == seen.language }
                    ?: language
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clip(cardShape)
                        .background(Plate)
                        .border(1.dp, Color.White.copy(alpha = 0.08f), cardShape)
                        .clickable { showLanguagePicker = true }
                        .saysItsWords()
                        .padding(horizontal = 16.dp, vertical = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Icon(
                        painterResource(R.drawable.icon_language),
                        null,
                        Modifier.size(22.dp),
                        tint = Color.White,
                    )
                    Column(Modifier.weight(1f)) {
                        Text(
                            words["profile.language"].orEmpty(),
                            color = Color.White,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Bold,
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            currentLangName,
                            color = Muted,
                            fontSize = 13.sp,
                        )
                    }
                    Icon(
                        painterResource(R.drawable.icon_caret_down),
                        null,
                        Modifier.size(18.dp).graphicsLayer { rotationZ = if (rtl) 90f else -90f },
                        tint = Muted,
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
                    avatar = selected
                    showAvatarPicker = false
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
                    language = selected
                    shell.speak(selected)
                    showLanguagePicker = false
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
