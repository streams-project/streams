package streams.phone

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import streams.shared.Corner
import streams.shared.SheetPlate
import streams.shared.says
import streams.shared.saysItsWords

/** One thing to do on a [MenuSheet]. The sheet closes first, then [go] runs. */
internal data class MenuRow(val icon: Int, val word: String, val go: () -> Unit)

/**
 * What can be done with one thing, from the foot of the page: its name, a cross, and a row for each.
 * Measured on the reference phone (`user_phone_screens` 023): name and cross centred 33 down, the
 * cross 32 wide, rows 56 apart with a 24 icon at 12 and words at 63.
 */
@Composable
internal fun MenuSheet(name: String, closeWord: String, rows: List<MenuRow>, close: () -> Unit) {
    Dialog(onDismissRequest = close, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Box(
            Modifier.fillMaxSize().clickable(remember { MutableInteractionSource() }, indication = null, onClick = close),
            contentAlignment = Alignment.BottomCenter,
        ) {
            Column(
                Modifier
                    .widthIn(max = 560.dp)
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp))
                    .background(SheetPlate)
                    .clickable(remember { MutableInteractionSource() }, indication = null) {}
                    .verticalScroll(rememberScrollState())
                    .navigationBarsPadding()
                    .padding(bottom = 12.dp),
            ) {
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 66.dp).padding(start = 12.dp, end = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        name,
                        Modifier.weight(1f).semantics { heading() },
                        color = Color.White,
                        fontSize = 22.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Box(Modifier.size(48.dp).clickable(onClick = close).says(closeWord), contentAlignment = Alignment.Center) {
                        Box(
                            Modifier.size(32.dp).clip(RoundedCornerShape(Corner.BUTTON.dp)).background(Color.White.copy(alpha = 0.2f)),
                            contentAlignment = Alignment.Center,
                        ) {
                            Canvas(Modifier.size(16.dp)) {
                                val stroke = 2.dp.toPx()
                                drawLine(Color.White, Offset.Zero, Offset(size.width, size.height), stroke, StrokeCap.Round)
                                drawLine(Color.White, Offset(0f, size.height), Offset(size.width, 0f), stroke, StrokeCap.Round)
                            }
                        }
                    }
                }
                rows.forEach { row ->
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .heightIn(min = 56.dp)
                            .clickable { close(); row.go() }
                            .saysItsWords()
                            .padding(start = 12.dp, end = 16.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(27.dp),
                    ) {
                        Icon(painterResource(row.icon), null, Modifier.size(24.dp), tint = Color.White)
                        Text(row.word, color = Color.White, fontSize = 18.sp)
                    }
                }
            }
        }
    }
}
