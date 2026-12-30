package streams.phone

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import streams.shared.Corner
import streams.shared.Join
import streams.shared.says

/**
 * A line to type in, its name in it until something is typed and small above it after. [wrong] is
 * why what was typed was not taken: the edge turns to the warning colour and a reader is told.
 */
@Composable
internal fun Typed(
    name: String,
    text: String,
    change: (String) -> Unit,
    kind: ContentType? = null,
    keys: KeyboardType = KeyboardType.Text,
    capitals: KeyboardCapitalization = KeyboardCapitalization.None,
    hidden: Boolean = false,
    wrong: String? = null,
    last: Boolean = false,
    submit: () -> Unit = {},
    end: (@Composable () -> Unit)? = null,
) {
    val touch = remember { MutableInteractionSource() }
    val here by touch.collectIsFocusedAsState()
    val raised = here || text.isNotEmpty()
    val lift by animateFloatAsState(if (raised) 1f else 0f, tween(150))
    // Words twice as large need a taller box to stand one over the other in.
    val grown = (LocalDensity.current.fontScale - 1f).coerceAtLeast(0f)
    val spread = 1f + grown
    val high = 56.dp + (20 * grown * if (raised) 1.7f else 1f).dp
    val shape = RoundedCornerShape(Corner.FIELD.dp)
    val edge = if (wrong != null) Join else if (here) Color.White else Color.White.copy(alpha = 0.35f)
    BasicTextField(
        value = text,
        onValueChange = change,
        // Letters taller than the brand's, as Arabic ones are, do not push the box out.
        modifier = Modifier.fillMaxWidth().height(high).semantics {
            if (kind != null) contentType = kind
            if (!wrong.isNullOrBlank()) error(wrong)
        },
        singleLine = true,
        textStyle = LocalTextStyle.current.copy(color = Color.White, fontSize = 16.sp),
        cursorBrush = SolidColor(Color.White),
        interactionSource = touch,
        visualTransformation = if (hidden) PasswordVisualTransformation() else VisualTransformation.None,
        keyboardOptions = KeyboardOptions(
            capitalization = capitals,
            autoCorrectEnabled = false,
            keyboardType = keys,
            imeAction = if (last) ImeAction.Done else ImeAction.Next,
        ),
        keyboardActions = KeyboardActions(onDone = { submit() }),
        decorationBox = { field ->
            Row(
                Modifier.fillMaxWidth().height(high).background(Color.White.copy(alpha = 0.08f), shape)
                    .border(if (here || wrong != null) 2.dp else 1.dp, edge, shape),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier.weight(1f).fillMaxHeight().padding(start = 16.dp, end = if (end == null) 16.dp else 0.dp),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    Text(
                        name,
                        Modifier.offset(y = -13.dp * spread * lift),
                        color = QuietInk,
                        fontSize = (16 - 4 * lift).sp,
                        fontWeight = FontWeight.Normal,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Box(Modifier.fillMaxWidth().offset(y = 7.dp * spread * lift)) { field() }
                }
                end?.invoke()
            }
        },
    )
}

/** A line for a password, with a way to see what was typed. */
@Composable
internal fun Secret(name: String, show: String, hide: String, text: String, change: (String) -> Unit, new: Boolean, wrong: String?, submit: () -> Unit) {
    var open by remember { mutableStateOf(false) }
    Typed(
        name, text, change,
        kind = if (new) ContentType.NewPassword else ContentType.Password,
        keys = KeyboardType.Password, hidden = !open, wrong = wrong, last = true, submit = submit,
    ) {
        Box(
            Modifier.size(52.dp).clip(RoundedCornerShape(Corner.BUTTON.dp)).clickable { open = !open }.says(if (open) hide else show),
            contentAlignment = Alignment.Center,
        ) { Eye(open) }
    }
}

/** An eye, crossed out while what is typed is hidden. */
@Composable
private fun Eye(open: Boolean) {
    Canvas(Modifier.size(24.dp)) {
        val s = size.width / 24f
        val line = Stroke(1.8f * s, cap = StrokeCap.Round, join = StrokeJoin.Round)
        val lid = Path().apply {
            moveTo(2 * s, 12 * s)
            quadraticTo(12 * s, 0.5f * s, 22 * s, 12 * s)
            quadraticTo(12 * s, 23.5f * s, 2 * s, 12 * s)
        }
        drawPath(lid, Color.White, style = line)
        drawCircle(Color.White, 3.2f * s, Offset(12 * s, 12 * s), style = line)
        if (!open) drawLine(Color.White, Offset(4 * s, 20.5f * s), Offset(20 * s, 3.5f * s), 1.8f * s, StrokeCap.Round)
    }
}
