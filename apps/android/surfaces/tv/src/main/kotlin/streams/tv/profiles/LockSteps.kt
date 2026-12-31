package streams.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DontMemoize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import contract.v1.Confirm
import contract.v1.PinSet
import contract.v1.Profile
import contract.v1.ProfileList
import kotlinx.coroutines.launch
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Back
import streams.shared.Muted
import streams.shared.number
import streams.shared.ref
import streams.shared.refType
import streams.shared.sendStatus

private enum class LockStep { PASSWORD, FIRST, SECOND }

/** Step-up password check, followed by choosing and confirming a PIN (or clearing an existing one). */
@Composable
fun EditLock(
    shell: Shell,
    seen: Seen,
    person: Profile,
    pinDigits: Int,
    finish: (Profile?) -> Unit,
) {
    val words = seen.words
    val scope = rememberCoroutineScope()
    val keys = remember { KeyboardState("") }
    var step by remember { mutableStateOf(LockStep.PASSWORD) }
    /** Why the last thing asked for did not happen, as a key of `strings/`. */
    var refused by remember { mutableStateOf<String?>(null) }
    var mismatch by remember { mutableStateOf(false) }
    var firstPin by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }

    fun savePin(pin: String?) {
        if (busy) return
        busy = true
        scope.launch {
            val body = PinSet.newBuilder().apply { pin?.let(::setPin) }.build().toByteArray()
            val status = shell.sendStatus("PUT", "/v1/profiles/${person.id}/pin", body).status
            if (status !in 200..299) {
                refused = pinRefusal(status, "error.try_again")
                busy = false
            } else {
                val hasPin = pin != null
                val updated = shell.read("/v1/profiles", ProfileList::parseFrom)?.profilesList
                    ?: seen.profiles.map { if (it.id == person.id) it.toBuilder().setHasPin(hasPin).build() else it }
                shell.keepAll(updated)
                finish(updated.firstOrNull { it.id == person.id } ?: person.toBuilder().setHasPin(hasPin).build())
            }
        }
    }

    fun confirmPassword(password: String) {
        if (busy) return
        busy = true
        scope.launch {
            val body = Confirm.newBuilder().setPassword(password).build().toByteArray()
            val status = shell.sendStatus("POST", "/v1/auth/confirm", body).status
            // The password is done with, whatever the answer was.
            keys.text = ""
            if (status !in 200..299) {
                refused = pinRefusal(status, "error.sign_in")
                busy = false
            } else if (person.hasPin) {
                busy = false
                savePin(null)
            } else {
                refused = null
                busy = false
                step = LockStep.FIRST
            }
        }
    }

    when (step) {
        LockStep.PASSWORD -> {
            val cancel = words["common.cancel"].orEmpty()
            val next = words["common.next"].orEmpty()
            val titleKey = if (person.hasPin) "profile.lock.remove" else "profile.lock"
            val here = sayBoth(refused?.let { words[it] } ?: words[titleKey], words["profile.lock.password.help"])
            Box(
                Modifier.fillMaxSize().background(Back).remote(here, @DontMemoize { word ->
                    keys.press(word, cancel, next) { chosen ->
                        when {
                            chosen == null -> {
                                keys.text = ""
                                finish(null)
                            }
                            chosen.isEmpty() -> refused = "error.sign_in"
                            else -> {
                                keys.text = ""
                                confirmPassword(chosen)
                            }
                        }
                    }
                }),
            ) {
                PageHead(words[titleKey].orEmpty(), words["profile.lock.password.help"].orEmpty())
                Keyboard(keys, cancel, next, Modifier.offset(SUB_EDGE.ref, 302.ref))
                ProfileCard(
                    person,
                    seen.server,
                    {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            CardName("•".repeat(keys.text.length))
                            Box(Modifier.padding(start = 3.ref).width(3.ref).height(44.ref).background(Color.White))
                        }
                    },
                    refused?.let { words[it] },
                )
            }
        }
        LockStep.FIRST, LockStep.SECOND -> {
            val count = pinDigits.coerceAtLeast(1)
            val digits = remember(step, count) { mutableStateListOf(*Array(count) { 0 }) }
            var at by remember(step) { mutableIntStateOf(0) }
            val helpKey = if (step == LockStep.FIRST) "profile.lock.pin.help" else "profile.lock.confirm.help"
            val said = if (mismatch) "profile.lock.mismatch" else refused
            val here = sayBoth(words[said ?: helpKey], number(digits[at]))
            Box(
                Modifier.fillMaxSize().background(Back).remote(here, @DontMemoize { word ->
                    when (word) {
                        Word.LEFT -> if (at > 0) at -= 1
                        Word.RIGHT -> if (at < count - 1) at += 1
                        Word.UP -> {
                            digits[at] = (digits[at] + 1) % 10
                            mismatch = false
                            refused = null
                        }
                        Word.DOWN -> {
                            digits[at] = (digits[at] + 9) % 10
                            mismatch = false
                            refused = null
                        }
                        Word.OK -> {
                            val entered = digits.joinToString("")
                            if (step == LockStep.FIRST) {
                                firstPin = entered
                                mismatch = false
                                refused = null
                                step = LockStep.SECOND
                            } else if (entered != firstPin) {
                                firstPin = ""
                                mismatch = true
                                step = LockStep.FIRST
                            } else {
                                savePin(entered)
                            }
                        }
                        Word.BACK -> finish(null)
                    }
                    true
                }),
            ) {
                PageHead(words["profile.lock"].orEmpty(), words[helpKey].orEmpty())
                Column(
                    Modifier.fillMaxSize().padding(top = 240.ref),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Face(person, FACE_LARGE, seen.server, Modifier.size(FACE_LARGE.ref))
                    Spacer(Modifier.height(24.ref))
                    Text(person.name, fontSize = 56.refType, fontWeight = FontWeight.ExtraBold)
                    Spacer(Modifier.height(40.ref))
                    PinBoxes(digits, at)
                    said?.let {
                        Spacer(Modifier.height(28.ref))
                        Text(words[it].orEmpty(), color = Muted, fontSize = 30.refType)
                    }
                }
            }
        }
    }
}
