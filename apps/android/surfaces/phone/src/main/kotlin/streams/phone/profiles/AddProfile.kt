package streams.phone.profiles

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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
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
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.v1.AvatarSets
import contract.v1.Hello
import contract.v1.Profile
import contract.v1.ProfileCreate
import contract.v1.ProfileList
import kotlinx.coroutines.launch
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.readOrNull
import streams.shared.Accent
import streams.shared.Art
import streams.shared.PhoneBack as Back
import streams.shared.BrandFont
import streams.shared.Corner
import streams.shared.decoration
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

/** Add Profile page on mobile phones. */
@Composable
fun AddProfile(
    shell: Shell,
    seen: Seen,
    leave: () -> Unit,
) {
    var name by remember { mutableStateOf("") }
    var kids by remember { mutableStateOf(false) }
    var nameError by remember { mutableStateOf<String?>(null) }
    var saving by remember { mutableStateOf(false) }

    val scope = rememberCoroutineScope()
    val words = seen.words
    val layoutDirection = LocalLayoutDirection.current
    val cardShape = RoundedCornerShape(Corner.CARD.dp)

    val hello by produceState<Hello?>(null) {
        value = shell.read("/v1/hello", Hello::parseFrom)
    }
    val nameMax = hello?.takeIf { it.hasLimits() }?.limits
        ?.takeIf { it.hasProfileNameMax() }?.profileNameMax ?: DEFAULT_NAME_MAX

    val defaultAvatar by produceState<String?>(null) {
        val firstId = seen.profiles.firstOrNull()?.id
        if (firstId != null) {
            val sets = shell.read("/v1/profiles/$firstId/avatars", AvatarSets::parseFrom)
            value = sets?.setsList?.firstOrNull()?.picturesList?.firstOrNull()?.path
        }
    }

    BackHandler { leave() }

    fun save() {
        val trimmed = name.trim().take(nameMax)
        if (trimmed.isEmpty()) {
            nameError = words["error.name"]
            return
        }
        if (saving) return
        saving = true
        scope.launch {
            val body = ProfileCreate.newBuilder().setKids(kids).setName(trimmed).build().toByteArray()
            val answer = shell.write("POST", "/v1/profiles", body)
            val created = answer?.let { readOrNull { Profile.parseFrom(it) } }
            if (created != null) {
                val updated = shell.read("/v1/profiles", ProfileList::parseFrom)?.profilesList
                    ?: (seen.profiles + created)
                shell.keepAll(updated)
                leave()
            } else {
                saving = false
                nameError = words["error.try_again"]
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
            // Header: Cancel, Title, Save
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
                    words["profile.add"].orEmpty(),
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

            Spacer(Modifier.height(24.dp))

            // Centered avatar preview
            Box(
                Modifier
                    .align(Alignment.CenterHorizontally)
                    .size(100.dp)
                    .clip(RoundedCornerShape(Corner.CARD.dp))
                    .background(if (kids) Join else Accent)
                    // What the new profile will look like. Nothing to do and nothing to hear: the
                    // letter inside it is the name, which is drawn as words in the field below.
                    .decoration(),
                contentAlignment = Alignment.Center,
            ) {
                if (defaultAvatar != null) {
                    Art(seen.server + defaultAvatar, Modifier.fillMaxSize())
                } else {
                    Text(
                        if (name.isBlank()) "+" else name.take(1).uppercase(),
                        color = Color.White,
                        fontSize = 44.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                }
            }

            Spacer(Modifier.height(32.dp))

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
                        // The field's label is drawn above it as its own line of text, which a
                        // reader reaching the field never sees, so the field is given it.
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

            Spacer(Modifier.height(24.dp))

            // Kids toggle switch card (matching android_edit_profile.png)
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 24.dp)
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
                        words["profile.add.kids"].orEmpty(),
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
    }
}
