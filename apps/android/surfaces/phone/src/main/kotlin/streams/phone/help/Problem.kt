package streams.phone.help

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import streams.shared.PhoneBack as Back
import streams.shared.Corner
import streams.shared.Muted
import streams.shared.saysItsWords

/** Full-screen problem surface for `Target.NOT_FOUND` and `Target.UPGRADE` on phones and tablets. */
@Composable
fun ProblemScreen(
    heading: String,
    body: String,
    action: String?,
    onAction: (() -> Unit)?,
) {
    Box(
        Modifier
            .fillMaxSize()
            .background(Back)
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(32.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            Modifier.widthIn(max = 440.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            if (heading.isNotBlank()) {
                Text(
                    heading,
                    color = Color.White,
                    fontSize = 24.sp,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                )
            }
            if (body.isNotBlank()) {
                Spacer(Modifier.height(12.dp))
                Text(
                    body,
                    color = Muted,
                    fontSize = 15.sp,
                    lineHeight = 22.sp,
                    textAlign = TextAlign.Center,
                )
            }
            if (!action.isNullOrBlank() && onAction != null) {
                Spacer(Modifier.height(28.dp))
                Box(
                    Modifier
                        .widthIn(min = 180.dp)
                        .clip(RoundedCornerShape(Corner.BUTTON.dp))
                        .background(Color.White)
                        .clickable(onClick = onAction)
                        .saysItsWords()
                        .padding(horizontal = 28.dp, vertical = 13.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(action, color = Color.Black, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}
