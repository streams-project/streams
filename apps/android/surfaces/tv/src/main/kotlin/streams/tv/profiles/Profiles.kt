package streams.tv

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DontMemoize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import coil3.compose.AsyncImage
import streams.ports.ActionEnterProfile
import contract.v1.Hello
import contract.v1.Profile
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Back
import streams.shared.ref
import streams.shared.refType

private const val DEFAULT_PROFILES_MAX = 5
private const val DEFAULT_NAME_MAX = 32
private const val DEFAULT_PIN_DIGITS = 4

/** Who is watching: a column of profiles on the left, and a title chosen for the one in focus. */
@Composable
fun Profiles(shell: Shell, seen: Seen, fromInside: Boolean = false) {
    val list = seen.profiles
    val hello by produceState<Hello?>(null) {
        value = shell.read("/v1/hello", Hello::parseFrom)
    }
    val limits = hello?.takeIf { it.hasLimits() }?.limits
    val profilesMax = limits?.takeIf { it.hasProfilesMax() }?.profilesMax ?: DEFAULT_PROFILES_MAX
    val nameMax = limits?.takeIf { it.hasProfileNameMax() }?.profileNameMax ?: DEFAULT_NAME_MAX
    val pinDigits = limits?.takeIf { it.hasPinDigits() }?.pinDigits ?: DEFAULT_PIN_DIGITS
    val canAdd = list.size < profilesMax

    var at by remember { mutableIntStateOf(0) }
    var pencil by remember { mutableStateOf(false) }
    var locked by remember { mutableStateOf<Profile?>(null) }
    var editing by remember { mutableStateOf<Profile?>(null) }
    var adding by remember { mutableStateOf(false) }
    var focusProfileId by remember { mutableStateOf<String?>(null) }

    focusProfileId?.let { wantedId ->
        val found = list.indexOfFirst { it.id == wantedId }
        if (found >= 0) {
            at = found
            focusProfileId = null
        }
    }

    val maxIndex = if (canAdd) list.size else list.lastIndex
    if (maxIndex >= 0 && at > maxIndex) {
        at = maxIndex
    }

    if (adding) {
        AddProfile(shell, seen, nameMax) { createdId ->
            adding = false
            pencil = false
            if (createdId != null) {
                val idx = seen.profiles.indexOfFirst { it.id == createdId }
                if (idx >= 0) at = idx else focusProfileId = createdId
            }
        }
        return
    }
    editing?.let { person ->
        EditProfile(shell, seen, person, pinDigits) {
            editing = null
            pencil = false
        }
        return
    }
    locked?.let { person ->
        PinPanel(
            shell,
            seen,
            person,
            pinDigits,
            unlocked = { pin ->
                val toEdit = pencil
                locked = null
                if (toEdit) {
                    editing = person
                } else {
                    shell.speak(person.language)
                    shell.act(ActionEnterProfile(profile = person.id, pin = pin))
                }
            },
            leave = { locked = null },
        )
        return
    }
    val featurePerson = list.getOrNull(at) ?: list.lastOrNull() ?: return
    val person = list.getOrNull(at)

    fun press(word: Word): Boolean {
        when (word) {
            Word.UP -> if (at > 0) {
                at -= 1
                pencil = false
            } else {
                return false
            }
            Word.DOWN -> if (at < maxIndex) {
                at += 1
                pencil = false
            } else {
                return false
            }
            Word.LEFT -> if (person == null) return false else pencil = true
            Word.RIGHT -> pencil = false
            Word.OK -> when {
                person == null -> adding = true
                person.hasPin -> locked = person
                pencil -> editing = person
                else -> {
                    shell.speak(person.language)
                    shell.act(ActionEnterProfile(profile = person.id))
                }
            }
            // Opened with Switch Profiles, Back returns to the page. At the start of the app it stops
            // here and the app stays open: "Back never exits the app. Exit is a menu item"
            // (netflix-reference/tv/00-netflix-on-the-tv-measured.md, section 10 item 8, with note 184's
            // Exit Netflix line). Netflix's own gate was never Back-tested - its probes were DOWN, UP,
            // RIGHT x12 and CENTER (raw/key-probes.csv) - so nothing is claimed about the gate itself.
            // This gate carries no way out of its own: the way out is the television's own Home.
            // OWNER: 00-gaps.md keeps this one ("Back on the TV's Home - exits today, Netflix never
            // exits. Unblocks: an owner decision and an Exit line in the profile menu") as his, and
            // note 187's row "Profile chooser: at the start it leaves" now contradicts this code and
            // wants a dated correction. Left as it stands for him.
            Word.BACK -> if (fromInside) shell.back()
        }
        return true
    }

    val here = when {
        person == null -> seen.words["profile.add"].orEmpty()
        pencil -> sayBoth(person.name, seen.words["profile.edit"])
        else -> person.name
    }
    val rowStep = with(LocalDensity.current) { 156.ref.toPx() }
    val scrollRows by animateFloatAsState(maxOf(0, at - 3).toFloat(), tween(200, easing = Glide), label = "profiles")

    Box(Modifier.fillMaxSize().background(Back).remote(here, @DontMemoize { press(it) })) {
        ProfileFeature(shell, featurePerson.id)
        Column(Modifier.offset(190.ref, 44.ref).width(200.ref), horizontalAlignment = Alignment.CenterHorizontally) {
            AsyncImage("${seen.server}/mark.svg", null, Modifier.size(68.ref))
            Text(
                seen.words["profiles.choose"].orEmpty(),
                Modifier.padding(top = 8.ref),
                fontSize = 24.refType,
                fontWeight = FontWeight.Medium,
                softWrap = false,
            )
        }
        Box(Modifier.offset(0.ref, 168.ref).width(720.ref).height((1080 - 168).ref).clipToBounds()) {
            Column(
                Modifier
                    .width(720.ref)
                    .wrapContentHeight(Alignment.Top, unbounded = true)
                    .graphicsLayer { translationY = -scrollRows * rowStep },
                verticalArrangement = Arrangement.spacedBy(26.ref),
            ) {
                list.forEachIndexed { index, profile ->
                    ProfileRow(profile, index == at, pencil && index == at, seen.server, seen.words)
                }
                if (canAdd) {
                    AddProfileRow(seen.words["profile.add"].orEmpty(), at == list.size)
                }
            }
        }
    }
}
