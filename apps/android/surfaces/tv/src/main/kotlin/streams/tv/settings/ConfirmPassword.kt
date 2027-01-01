package streams.tv

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DontMemoize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import contract.v1.Confirm
import contract.v1.ErrorBody
import contract.v1.ErrorCode
import contract.v1.Profile
import kotlinx.coroutines.launch
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.readOrNull
import streams.shared.Back
import streams.shared.HttpReply
import streams.shared.ref
import streams.shared.sendStatus

/** Whether an answer was only that the password has to be given first. */
fun wantsPassword(reply: HttpReply): Boolean = reply.status == 403 &&
    readOrNull { ErrorBody.parseFrom(reply.body) }?.code == ErrorCode.ERROR_CODE_STEP_UP_REQUIRED

/**
 * The account's password, asked before another device is signed out: a television paired by a code
 * has not yet shown who is holding it. Drawn as the password step of a profile's lock is.
 * [done] is told true once the server took the password, false when the viewer left.
 */
@Composable
fun ConfirmPassword(shell: Shell, seen: Seen, done: (Boolean) -> Unit) {
    val words = seen.words
    val scope = rememberCoroutineScope()
    val keys = remember { KeyboardState("") }
    /** Why the password was not taken, as a key of `strings/`. */
    var refused by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }

    fun confirm(password: String) {
        if (busy) return
        busy = true
        scope.launch {
            val body = Confirm.newBuilder().setPassword(password).build().toByteArray()
            val status = shell.sendStatus("POST", "/v1/auth/confirm", body).status
            busy = false
            if (status in 200..299) done(true) else refused = pinRefusal(status, "error.sign_in")
        }
    }

    val cancel = words["common.cancel"].orEmpty()
    val next = words["common.next"].orEmpty()
    val help = words["settings.confirm_identity"].orEmpty()
    val person = seen.profiles.firstOrNull { it.id == seen.active } ?: Profile.getDefaultInstance()
    val here = sayBoth(refused?.let { words[it] } ?: words["settings.devices"], help)
    BackHandler { done(false) }
    Box(
        Modifier.fillMaxSize().background(Back).remote(here, @DontMemoize { word ->
            keys.press(word, cancel, next) { chosen ->
                // The password is done with once it is sent, whatever the answer is.
                keys.text = ""
                when {
                    chosen == null -> done(false)
                    chosen.isEmpty() -> refused = "error.sign_in"
                    else -> confirm(chosen)
                }
            }
        }),
    ) {
        PageHead(words["settings.devices"].orEmpty(), help)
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
