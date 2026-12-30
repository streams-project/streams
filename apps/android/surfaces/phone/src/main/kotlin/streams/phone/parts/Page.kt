package streams.phone

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.v1.ErrorBody
import kotlin.math.roundToInt
import streams.ports.Seen
import streams.ports.readOrNull
import streams.shared.Corner
import streams.shared.Join
import streams.shared.Muted
import streams.shared.PhoneBack as Back
import streams.shared.R
import streams.shared.decoration
import streams.shared.says
import streams.shared.saysItsWords

/** Words that are not the first thing to read, on a dark ground. */
internal val QuietInk = Color.White.copy(alpha = 0.75f)

/** Words whose last two stay on one line, so that no line of a sentence is a single word. */
internal fun together(words: String): String =
    words.lastIndexOf(' ').let { if (words.count(Char::isWhitespace) < 3) words else words.replaceRange(it, it + 1, "\u00A0") }

/** A control that cannot be used yet is drawn at this much of its strength. */
internal const val OFF = 0.4f

/** The interface's word for a key, or the app's own when no server has given it any. */
internal fun Seen.word(key: String): String = words[key]?.takeIf { it.isNotBlank() } ?: offlineWords[key].orEmpty()

/** Why a change was refused, in the viewer's words. */
internal fun Seen.refusal(reply: ByteArray): String {
    val label = readOrNull { ErrorBody.parseFrom(reply) }?.label.orEmpty()
    return label.takeIf { it.isNotBlank() }?.let { word(it).ifBlank { word("error.$it") } }?.takeIf { it.isNotBlank() }
        ?: word("error.try_again")
}

/**
 * Words of ours, on lines as high as the reference's. A line of the brand's letters is their rise
 * (0.969 of the size) and their fall (0.241), each to the nearest whole; [gap] stands between one
 * line and the next, and nothing above the first or below the last. Words in another script than the
 * page's keep their own order, and still start where the page's lines start.
 */
@Composable
internal fun Say(
    words: AnnotatedString,
    size: Int,
    modifier: Modifier = Modifier,
    ink: Color = Color.White,
    weight: FontWeight = FontWeight.Normal,
    gap: Int = 0,
    align: TextAlign? = null,
    most: Int = Int.MAX_VALUE,
) {
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val high = (size * 0.969f).roundToInt() + (size * 0.241f).roundToInt()
    val shown = Modifier.layout { measurable, room ->
        // The gap is shared above and below every line; the outer halves are given back.
        val spare = gap.sp.roundToPx()
        val text = measurable.measure(room)
        layout(text.width, text.height - spare) { text.place(0, -spare / 2) }
    }
    Text(
        words,
        modifier.then(shown),
        color = ink,
        fontSize = size.sp,
        fontWeight = weight,
        textAlign = align ?: if (rtl) TextAlign.Right else TextAlign.Left,
        maxLines = most,
        overflow = TextOverflow.Ellipsis,
        style = LocalTextStyle.current.copy(
            lineHeight = (high + gap).sp,
            lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
            lineBreak = LineBreak.Paragraph,
            textDirection = TextDirection.Content,
        ),
    )
}

@Composable
internal fun Say(
    words: String,
    size: Int,
    modifier: Modifier = Modifier,
    ink: Color = Color.White,
    weight: FontWeight = FontWeight.Normal,
    gap: Int = 0,
    align: TextAlign? = null,
    most: Int = Int.MAX_VALUE,
) = Say(AnnotatedString(words), size, modifier, ink, weight, gap, align, most)

/** The arrow back, 24 in a box of 48. `icon_back` turns with a right to left language by itself. */
@Composable
internal fun BackBox(says: String, back: () -> Unit) {
    Box(
        Modifier.size(48.dp).clip(RoundedCornerShape(Corner.BUTTON.dp)).clickable(onClick = back).says(says),
        contentAlignment = Alignment.Center,
    ) {
        Icon(painterResource(R.drawable.icon_back), null, Modifier.size(24.dp), tint = Color.White)
    }
}

/** A page of lines or of typing: its bar, and what it holds, in a column no wider than reads well. */
@Composable
internal fun StepPage(title: String, backSays: String, back: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxSize().background(Back).statusBarsPadding().navigationBarsPadding().imePadding()) {
        PageBar(title, backSays, back)
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(bottom = 24.dp), content = content)
        }
    }
}

/**
 * Pages standing one over another. One comes in from the end of the line and goes out the same way,
 * and those under the top one keep their place and are not read out. A viewer who has turned the
 * system's movement off sees them change where they stand.
 */
@Composable
internal fun <T : Any> Stacked(pages: List<T>, page: @Composable (T) -> Unit) {
    var drawn by remember { mutableStateOf(pages) }
    if (pages.size >= drawn.size && pages != drawn) drawn = pages
    val ltr = LocalLayoutDirection.current == LayoutDirection.Ltr
    drawn.forEachIndexed { at, one ->
        key(at, one) {
            val away = remember { Animatable(1f) }
            val leaving = at >= pages.size
            LaunchedEffect(leaving) {
                away.animateTo(if (leaving) 1f else 0f, tween(if (leaving) 220 else 250, easing = LinearOutSlowInEasing))
                if (leaving) drawn = pages
            }
            Box(
                Modifier.fillMaxSize()
                    .graphicsLayer { translationX = size.width * away.value * if (ltr) 1f else -1f }
                    // What lies under this page is not reached through it.
                    .pointerInput(Unit) {}
                    .then(if (at == pages.lastIndex) Modifier else Modifier.clearAndSetSemantics {}),
            ) { page(one) }
        }
    }
}

/** A white button with dark words, as wide as they are. */
@Composable
internal fun LightButton(word: String, modifier: Modifier = Modifier, enabled: Boolean = true, go: () -> Unit) {
    Box(
        modifier.alpha(if (enabled) 1f else OFF).clip(RoundedCornerShape(Corner.BUTTON.dp)).background(Color.White)
            .clickable(enabled = enabled, onClick = go).saysItsWords().heightIn(min = 44.dp).padding(horizontal = 24.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(word, Modifier.alpha(if (enabled) 1f else OFF), color = Back, fontSize = 16.sp, fontWeight = FontWeight.Bold, maxLines = 1)
    }
}

/** The one button that finishes a page of typing, as wide as the page, with its work shown in it. */
@Composable
internal fun FinishButton(word: String, enabled: Boolean, working: Boolean, modifier: Modifier = Modifier, go: () -> Unit) {
    Box(
        modifier.fillMaxWidth().alpha(if (enabled) 1f else OFF).clip(RoundedCornerShape(Corner.BUTTON.dp)).background(Color.White)
            .clickable(enabled = enabled && !working, onClick = go).saysItsWords().heightIn(min = 48.dp).padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(word, Modifier.alpha(if (working) 0f else if (enabled) 1f else OFF), color = Back, fontSize = 16.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
        if (working) CircularProgressIndicator(Modifier.size(20.dp), color = Back, strokeWidth = 2.dp)
    }
}

/** A button as wide as the page on a plate of its own, for a way on that is not the first one. */
@Composable
internal fun WideButton(word: String, enabled: Boolean = true, high: Dp = 48.dp, size: Int = 16, fill: Color = Color.White.copy(alpha = 0.14f), go: () -> Unit) {
    Box(
        Modifier.fillMaxWidth().alpha(if (enabled) 1f else OFF).clip(RoundedCornerShape(Corner.BUTTON.dp)).background(fill)
            .clickable(enabled = enabled, onClick = go).saysItsWords().heightIn(min = high).padding(horizontal = 16.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(word, color = Color.White, fontSize = size.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
    }
}

/** A button with an edge and no fill, for the way out of a page. */
@Composable
internal fun EdgedButton(word: String, enabled: Boolean = true, go: () -> Unit) {
    val shape = RoundedCornerShape(Corner.BUTTON.dp)
    Box(
        Modifier.fillMaxWidth().alpha(if (enabled) 1f else OFF).clip(shape).border(1.dp, Color.White.copy(alpha = 0.4f), shape)
            .clickable(enabled = enabled, onClick = go).saysItsWords().heightIn(min = 48.dp).padding(horizontal = 16.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(word, color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
    }
}

/** Words that are pressed, with nothing round them, 44 high. */
@Composable
internal fun WordButton(word: String, enabled: Boolean = true, side: Dp = 0.dp, go: () -> Unit) {
    Box(
        Modifier.alpha(if (enabled) 1f else OFF).clip(RoundedCornerShape(Corner.CARD.dp))
            .clickable(enabled = enabled, onClick = go).saysItsWords().heightIn(min = 44.dp).padding(horizontal = side),
        contentAlignment = Alignment.Center,
    ) {
        Text(word, color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
    }
}

/** A cross in a grey disc of [size], reached in a box of 44. */
@Composable
internal fun RoundClose(says: String, size: Dp, go: () -> Unit) {
    Box(Modifier.size(44.dp).clip(CircleShape).clickable(onClick = go).says(says), contentAlignment = Alignment.Center) {
        Canvas(Modifier.size(size).background(Color.White.copy(alpha = 0.14f), CircleShape)) {
            val arm = this.size.width * 0.17f
            val line = 1.8.dp.toPx()
            drawLine(Color.White, center + Offset(-arm, -arm), center + Offset(arm, arm), line, StrokeCap.Round)
            drawLine(Color.White, center + Offset(-arm, arm), center + Offset(arm, -arm), line, StrokeCap.Round)
        }
    }
}

/** A page with nothing on it but why, and a way on: refused, no connection, nothing here yet. */
@Composable
internal fun PlainProblem(title: String, modifier: Modifier = Modifier, help: String = "", action: String = "", art: (@Composable () -> Unit)? = null, go: () -> Unit = {}) {
    Box(modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        Column(
            Modifier.widthIn(max = 480.dp).padding(horizontal = 32.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (art != null) Box(Modifier.padding(bottom = 6.dp).decoration()) { art() }
            Say(together(title), 22, Modifier.semantics { heading() }, weight = FontWeight.Bold, align = TextAlign.Center)
            if (help.isNotBlank()) Say(together(help), 16, ink = Muted, align = TextAlign.Center)
            if (action.isNotBlank()) LightButton(action, Modifier.padding(top = 8.dp), go = go)
        }
    }
}

/** Why something typed was not taken. */
@Composable
internal fun Wrong(word: String?) {
    if (!word.isNullOrBlank()) Say(word, 14, Modifier.fillMaxWidth(), Join, FontWeight.Medium)
}
