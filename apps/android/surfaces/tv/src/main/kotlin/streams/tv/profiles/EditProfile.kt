package streams.tv

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import contract.v1.AvatarSets
import contract.v1.Language
import contract.v1.LanguageList
import contract.v1.Profile
import contract.v1.ProfileLimits
import contract.v1.ProfileList
import contract.v1.ProfileUpdate
import kotlinx.coroutines.launch
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.readOrNull

/** The pages of Edit Profile. */
enum class EditStep { MENU, NAME, ICON, LANGUAGE, LOCK, DELETE }

private fun rowsOf(sets: AvatarSets?, history: String, person: Profile): List<PictureRow> {
    val rows = sets?.setsList.orEmpty().map { set -> PictureRow(set.name, set.picturesList.map { it.path }) }
    val worn = person.avatar?.takeIf { it.startsWith("/") } ?: return rows
    return rows.take(1) + PictureRow(history, listOf(worn)) + rows.drop(1)
}

/** Edit Profile. It opens from the picker and from Settings, and takes the same profile either way. */
@Composable
fun EditProfile(shell: Shell, seen: Seen, start: Profile, pinDigits: Int = 4, leave: () -> Unit) {
    var person by remember { mutableStateOf(start) }
    var step by remember { mutableStateOf(EditStep.MENU) }
    // What was asked for and did not happen, said on the page it was asked from until it is left.
    var refused by remember { mutableStateOf<String?>(null) }
    var menuAt by remember { mutableIntStateOf(0) }
    val scope = rememberCoroutineScope()
    val words = seen.words
    val sets by produceState<AvatarSets?>(null, person.id) {
        value = shell.read("/v1/profiles/${person.id}/avatars", AvatarSets::parseFrom)
    }
    val languages by produceState<List<Language>>(emptyList()) {
        value = shell.read("/v1/languages", LanguageList::parseFrom)?.languagesList
            .orEmpty()
    }
    val limit by produceState("", person.id) {
        value = shell.read("/v1/profiles/${person.id}/limits", ProfileLimits::parseFrom)?.ageRating
            .orEmpty()
    }
    val language = person.language.takeIf { person.hasLanguage() }
    LaunchedEffect(language) { shell.speak(language) }

    fun open(next: EditStep) {
        refused = null
        step = next
    }

    fun save(change: ProfileUpdate) {
        refused = null
        scope.launch {
            val updated = shell.write("PATCH", "/v1/profiles/${person.id}", change.toByteArray())
                ?.let { readOrNull { Profile.parseFrom(it) } }
                ?.takeIf { it.hasId() }
            if (updated == null) {
                refused = words["error.try_again"]
            } else {
                person = updated
                shell.keep(person)
                step = EditStep.MENU
            }
        }
    }

    fun remove() {
        refused = null
        scope.launch {
            if (shell.write("DELETE", "/v1/profiles/${person.id}", byteArrayOf()) != null) {
                val updated = shell.read("/v1/profiles", ProfileList::parseFrom)?.profilesList
                    ?: seen.profiles.filter { it.id != person.id }
                shell.keepAll(updated)
                leave()
            } else {
                refused = words["error.try_again"]
            }
        }
    }

    val server = seen.server
    when (step) {
        EditStep.MENU, EditStep.DELETE -> EditMenu(
            words,
            person,
            limit,
            languages.firstOrNull { it.code == (language ?: seen.language) }?.name,
            sets?.setsList.orEmpty().isNotEmpty(),
            server,
            menuAt,
            refused,
            { refused = null },
            { menuAt = it },
            { chosen -> if (chosen == EditStep.DELETE) remove() else open(chosen) },
            leave,
        )
        EditStep.NAME -> EditName(words, person, server, refused) { name ->
            when {
                name == null -> open(EditStep.MENU)
                name.isBlank() -> refused = words["error.name"]
                else -> save(ProfileUpdate.newBuilder().setName(name).build())
            }
        }
        EditStep.ICON -> EditIcon(words, person, rowsOf(sets, words["profile.icon.history"].orEmpty(), person), server, refused) {
            if (it == null) open(EditStep.MENU) else save(ProfileUpdate.newBuilder().setAvatar(it).build())
        }
        EditStep.LANGUAGE -> EditLanguage(words, languages, language ?: seen.language, refused) { code ->
            if (code == null) open(EditStep.MENU) else save(ProfileUpdate.newBuilder().setLanguage(code).build())
        }
        EditStep.LOCK -> EditLock(shell, seen, person, pinDigits) { updated ->
            if (updated != null) person = updated
            step = EditStep.MENU
        }
    }
}
