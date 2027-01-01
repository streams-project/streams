package streams.phone.profiles

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.v1.Profile
import streams.phone.PageBar
import streams.phone.SecondInk
import streams.shared.Accent
import streams.shared.BrandFont
import streams.shared.Corner
import streams.shared.Join
import streams.shared.PhoneBack as Back
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.fill
import streams.shared.number
import streams.shared.says
import streams.shared.saysItsWords

/** The levels the server knows, lowest first. A Kids profile is offered the first two. */
private val AGE_RATINGS = listOf("U", "PG", "12", "15", "18")

/** What one level is called and what it means. */
internal class AgeWords(val name: String, val help: String) {
    companion object {
        fun of(rating: String, kids: Boolean, words: Map<String, String>): AgeWords = when {
            kids -> AgeWords(words["profile.age.kids"].orEmpty(), words["profile.age.kids.help"].orEmpty())
            rating == AGE_RATINGS.last() -> AgeWords(words["profile.age.18"].orEmpty(), words["profile.age.18.help"].orEmpty())
            else -> AgeWords(words["profile.age.limit"].orEmpty().fill("age", number(rating)), words["profile.age.limit.help"].orEmpty())
        }
    }
}

/** What a profile may watch: the levels, and for anyone but the main profile, whether it is for a child. */
@Composable
internal fun AgeRatingsPage(
    words: Map<String, String>,
    person: Profile,
    kids: Boolean,
    chosen: String?,
    wrong: String?,
    pick: (String) -> Unit,
    turnKids: (Boolean) -> Unit,
    back: () -> Unit,
) {
    val shape = RoundedCornerShape(Corner.CARD.dp)
    Box(Modifier.fillMaxSize().background(Back), contentAlignment = Alignment.TopCenter) {
        Column(Modifier.fillMaxSize().widthIn(max = 640.dp).statusBarsPadding().navigationBarsPadding()) {
            PageBar(person.name, words["common.back"].orEmpty(), back)
            Column(
                Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(AgeWords.of(chosen.orEmpty(), kids, words).help, color = SecondInk, fontSize = 15.sp)
                wrong?.let { Text(it, color = Join, fontSize = 14.sp) }
                (if (kids) AGE_RATINGS.take(2) else AGE_RATINGS).forEach { rating ->
                    val on = rating == chosen
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .defaultMinSize(minHeight = 56.dp)
                            .clip(shape)
                            .background(Plate)
                            .clickable(enabled = chosen != null) { pick(rating) }
                            .saysItsWords()
                            .semantics { selected = on }
                            .padding(horizontal = 14.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(AgeWords.of(rating, false, words).name, Modifier.weight(1f), color = Color.White, fontSize = 16.sp,
                            fontWeight = if (on) FontWeight.Bold else FontWeight.Normal)
                        if (on) Icon(painterResource(R.drawable.icon_check), null, Modifier.size(20.dp), tint = Color.White)
                    }
                }
                // The main profile is a grown-up's, and stays one.
                if (!person.main) {
                    Spacer(Modifier.height(16.dp))
                    KidsCard(words, kids, turnKids)
                }
            }
        }
    }
}

/** Asks for the account's password before a change the server will not make without it. */
@Composable
internal fun ConfirmPasswordSheet(
    words: Map<String, String>,
    wrong: String?,
    busy: Boolean,
    done: (String) -> Unit,
    dismiss: () -> Unit,
) {
    var password by remember { mutableStateOf("") }
    fun send() { if (password.isNotBlank() && !busy) done(password) }
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.6f))
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = dismiss),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            Modifier
                .widthIn(max = 560.dp)
                .fillMaxWidth()
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = {})
                .background(Plate, RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp))
                .navigationBarsPadding()
                .imePadding()
                .padding(horizontal = 24.dp, vertical = 28.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text(words["signin.password"].orEmpty(), color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.Bold)
            Box(Modifier.fillMaxWidth().background(Raised, RoundedCornerShape(Corner.FIELD.dp)).padding(horizontal = 16.dp, vertical = 14.dp)) {
                BasicTextField(
                    value = password,
                    onValueChange = { password = it },
                    modifier = Modifier.fillMaxWidth().says(words["signin.password"].orEmpty()),
                    textStyle = TextStyle(color = Color.White, fontSize = 16.sp, fontFamily = BrandFont),
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { send() }),
                    cursorBrush = SolidColor(Color.White),
                )
            }
            wrong?.let { Text(it, color = Join, fontSize = 14.sp) }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                SheetButton(words["common.cancel"].orEmpty(), Raised, Modifier.weight(1f), dismiss)
                SheetButton(words["common.next"].orEmpty(), Accent, Modifier.weight(1f)) { send() }
            }
        }
    }
}

@Composable
private fun SheetButton(word: String, ground: Color, modifier: Modifier, tap: () -> Unit) {
    Box(
        modifier.height(48.dp).background(ground, RoundedCornerShape(Corner.BUTTON.dp)).clickable(onClick = tap).saysItsWords(),
        contentAlignment = Alignment.Center,
    ) {
        Text(word, color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
    }
}
