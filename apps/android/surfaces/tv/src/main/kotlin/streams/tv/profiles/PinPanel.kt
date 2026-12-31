package streams.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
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
import contract.v1.Profile
import contract.v1.ProfileEnter
import kotlinx.coroutines.launch
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Back
import streams.shared.Muted
import streams.shared.Raised
import streams.shared.number
import streams.shared.ref
import streams.shared.refType
import streams.shared.sendStatus

private const val DEFAULT_DIGITS = 4

/** A row of digit boxes for entering or choosing a PIN. */
@Composable
fun PinBoxes(digits: List<Int>, at: Int) {
    Row(horizontalArrangement = Arrangement.spacedBy(16.ref)) {
        digits.forEachIndexed { index, digit ->
            val on = index == at
            Box(
                Modifier.size(96.ref).background(if (on) Color.White else Raised, shapeOf(Round.field)),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    number(digit),
                    color = if (on) Back else Color.White,
                    fontSize = 48.refType,
                    fontWeight = FontWeight.Bold,
                )
            }
        }
    }
}

/** Why a PIN did not open the profile, as a key of `strings/`. Only a 403 says that it was [wrong]. */
fun pinRefusal(status: Int, wrong: String = "error.pin_wrong"): String = when (status) {
    0 -> "error.no_server"
    403 -> wrong
    429 -> "error.rate_limited"
    else -> "error.try_again"
}

/** The PIN goes to the server and is never kept. */
@Composable
fun PinPanel(
    shell: Shell,
    seen: Seen,
    person: Profile,
    digitsCount: Int = DEFAULT_DIGITS,
    unlocked: (String) -> Unit,
    leave: () -> Unit,
) {
    val count = digitsCount.coerceAtLeast(1)
    val digits = remember(count) { mutableStateListOf(*Array(count) { 0 }) }
    var at by remember { mutableIntStateOf(0) }
    var refused by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()

    fun check() {
        if (busy) return
        busy = true
        val pin = digits.joinToString("")
        scope.launch {
            val body = ProfileEnter.newBuilder().setPin(pin).build().toByteArray()
            val status = shell.sendStatus("POST", "/v1/profiles/${person.id}/enter", body).status
            busy = false
            if (status !in 200..299) {
                refused = seen.words[pinRefusal(status)]
            } else {
                unlocked(pin)
            }
        }
    }

    val prompt = seen.words["profile.pin.enter"].orEmpty()
    val here = sayBoth(refused ?: person.name, number(digits[at]))
    Column(
        Modifier.fillMaxSize().background(Back).padding(top = 180.ref).remote(here, @DontMemoize { word ->
            when (word) {
                // Left past the first digit goes back, as Back does.
                Word.LEFT -> if (at > 0) at -= 1 else leave()
                Word.RIGHT -> if (at < count - 1) at += 1
                Word.UP -> {
                    digits[at] = (digits[at] + 1) % 10
                    refused = null
                }
                Word.DOWN -> {
                    digits[at] = (digits[at] + 9) % 10
                    refused = null
                }
                Word.OK -> check()
                Word.BACK -> leave()
            }
            true
        }),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Face(person, FACE_LARGE, seen.server, Modifier.size(FACE_LARGE.ref))
        Spacer(Modifier.height(24.ref))
        Text(person.name, fontSize = 56.refType, fontWeight = FontWeight.ExtraBold)
        if (prompt.isNotEmpty()) {
            Spacer(Modifier.height(14.ref))
            Text(prompt, color = Muted, fontSize = 30.refType)
        }
        Spacer(Modifier.height(36.ref))
        PinBoxes(digits, at)
        refused?.let {
            Spacer(Modifier.height(28.ref))
            Text(it, color = Muted, fontSize = 30.refType)
        }
    }
}
