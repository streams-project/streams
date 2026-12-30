package streams.phone.profiles

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.v1.AvatarSets
import contract.v1.Hello
import contract.v1.Profile
import contract.v1.ProfileCreate
import contract.v1.ProfileList
import kotlinx.coroutines.launch
import streams.phone.PageBar
import streams.phone.SecondInk
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.readOrNull
import streams.shared.Accent
import streams.shared.Art
import streams.shared.Corner
import streams.shared.Join
import streams.shared.Muted
import streams.shared.PhoneBack as Back
import streams.shared.Raised
import streams.shared.decoration
import streams.shared.fill
import streams.shared.read
import streams.shared.saysItsWords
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
            PageBar(words["profile.add"].orEmpty(), words["common.back"].orEmpty(), leave)

            Column(
                Modifier.fillMaxWidth().padding(16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(20.dp),
            ) {
                Text(
                    words["profile.add.help"].orEmpty().fill("brand", seen.brand),
                    color = SecondInk,
                    fontSize = 15.sp,
                    textAlign = TextAlign.Center,
                )
                // What the new profile will look like. Nothing to do and nothing to hear: the letter
                // inside it is the name, which is drawn as words in the field below.
                Box(
                    Modifier
                        .size(108.dp)
                        .clip(RoundedCornerShape(Corner.CARD.dp))
                        .background(if (kids) Join else Accent)
                        .decoration(),
                    contentAlignment = Alignment.Center,
                ) {
                    if (defaultAvatar != null) {
                        Art(seen.server + defaultAvatar, Modifier.fillMaxSize())
                    } else {
                        Text(
                            name.trim().take(1).uppercase(),
                            color = Color.White,
                            fontSize = 44.sp,
                            fontWeight = FontWeight.ExtraBold,
                        )
                    }
                }
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    ProfileNameField(
                        label = words["profile.name"].orEmpty(),
                        name = name,
                        most = nameMax,
                        wrong = nameError,
                        typed = {
                            name = it
                            nameError = null
                        },
                    )
                }
                KidsCard(words, kids) { kids = it }
                // Nothing is made until it is asked for, so this page alone keeps a button to save.
                Box(
                    Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .clip(RoundedCornerShape(Corner.BUTTON.dp))
                        .background(if (saving) Raised else Color.White)
                        .clickable(enabled = !saving, onClick = ::save)
                        .saysItsWords(),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        words["common.save"].orEmpty(),
                        color = if (saving) Muted else Back,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }
        }
    }
}
