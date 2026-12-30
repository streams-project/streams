package streams.phone.profiles

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import streams.ports.ActionEnterProfile
import contract.v1.Hello
import contract.v1.Profile
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Corner
import streams.shared.Face
import streams.shared.decoration
import streams.shared.says
import streams.shared.Join
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.Raised
import streams.shared.read

private const val DEFAULT_PIN_DIGITS = 4

/** Bottom sheet for entering a profile's PIN. */
@Composable
fun PinSheet(
    shell: Shell,
    seen: Seen,
    person: Profile,
    onDismiss: () -> Unit,
) {
    val hello by produceState<Hello?>(null) {
        value = shell.read("/v1/hello", Hello::parseFrom)
    }
    val count = hello?.takeIf { it.hasLimits() }?.limits
        ?.takeIf { it.hasPinDigits() }?.pinDigits ?: DEFAULT_PIN_DIGITS
    var pin by remember { mutableStateOf("") }
    // How many notices had been said when this sheet submitted a PIN, until it is answered. The
    // notice slot is app wide, so a notice is this sheet's answer only once the count has moved
    // past this.
    var noticesAtSubmit by remember { mutableStateOf<Int?>(null) }
    var refused by remember { mutableStateOf<String?>(null) }
    val focusRequester = remember { FocusRequester() }
    val words = seen.words

    LaunchedEffect(Unit) {
        focusRequester.requestFocus()
    }

    LaunchedEffect(pin) {
        if (pin.length == count) {
            refused = null
            noticesAtSubmit = seen.notices
            shell.act(ActionEnterProfile(profile = person.id, pin = pin))
        }
    }

    // The sheet stays until the server has answered: a refusal is said here, and the right PIN
    // makes this the profile in use.
    LaunchedEffect(seen.notices, seen.active) {
        val before = noticesAtSubmit ?: return@LaunchedEffect
        if (seen.notices > before) {
            noticesAtSubmit = null
            pin = ""
            refused = seen.notice?.takeIf { it.isNotEmpty() } ?: words["error.pin_wrong"].orEmpty()
        } else if (seen.active == person.id) {
            onDismiss()
        }
    }

    // The app speaks the profile's language once it is in, and not for a PIN that was refused. The
    // page under the sheet may leave with the same answer, so this is asked on the way out.
    DisposableEffect(Unit) {
        onDispose {
            if (noticesAtSubmit != null && shell.seen.value.active == person.id) {
                shell.speak(person.takeIf { it.hasLanguage() }?.language)
            }
        }
    }

    // Dismiss overlay on backdrop tap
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
        Box(
            Modifier
                .widthIn(max = 480.dp)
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
                .border(
                    1.dp,
                    Color.White.copy(alpha = 0.12f),
                    RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp),
                )
                .navigationBarsPadding()
                .padding(horizontal = 24.dp, vertical = 20.dp),
        ) {
            Column(
                Modifier.fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Box(
                    Modifier
                        .width(36.dp)
                        .height(4.dp)
                        .background(Color.White.copy(alpha = 0.25f), CircleShape),
                )
                Spacer(Modifier.height(20.dp))
                Face(
                    person = person,
                    server = seen.server,
                    modifier = Modifier.size(64.dp),
                    shape = RoundedCornerShape(10.8.dp),
                    fontSize = 28.sp,
                )
                Spacer(Modifier.height(12.dp))
                Text(
                    person.name,
                    color = Color.White,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    words["profile.pin.enter"].orEmpty(),
                    color = Muted,
                    fontSize = 14.sp,
                    textAlign = TextAlign.Center,
                )
                Spacer(Modifier.height(24.dp))

                // Digit display boxes
                val fieldShape = RoundedCornerShape(Corner.FIELD.dp)
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    for (i in 0 until count) {
                        val entered = i < pin.length
                        val isCurrent = i == pin.length
                        // One box a digit, with a dot once it is typed. A reader hearing "bullet"
                        // four times learns nothing, and the field below says how far the PIN is.
                        Box(
                            Modifier
                                .size(width = 52.dp, height = 56.dp)
                                .background(Raised, fieldShape)
                                .then(
                                    if (isCurrent) Modifier.border(2.dp, Color.White, fieldShape)
                                    else Modifier,
                                )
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

                // Hidden text field capturing input
                BasicTextField(
                    value = pin,
                    onValueChange = { input ->
                        if (noticesAtSubmit == null) pin = input.filter { it.isDigit() }.take(count)
                    },
                    // This is the PIN control: 1 dp wide and invisible, with the boxes above
                    // standing in for it. Nothing about it can be seen, so without words here a
                    // reader has no way into the sheet at all.
                    modifier = Modifier
                        .focusRequester(focusRequester)
                        .size(1.dp)
                        .alpha(0f)
                        .says(words["say.pin"].orEmpty()),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword),
                    cursorBrush = SolidColor(Color.Transparent),
                )

                refused?.let { why ->
                    Spacer(Modifier.height(16.dp))
                    Text(
                        why,
                        Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                        color = Join,
                        fontSize = 14.sp,
                        textAlign = TextAlign.Center,
                    )
                }
            }
        }
    }
}
