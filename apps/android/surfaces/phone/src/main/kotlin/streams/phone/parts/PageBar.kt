package streams.phone

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import streams.shared.Corner
import streams.shared.R
import streams.shared.says

/**
 * The bar of every page reached from another: an arrow back and the page's name, 68 from the edge
 * whatever stands after it (reference: 51.9 high, the arrow's box 48 wide from 4, the name from
 * 67.9, the same on its New page, its app settings and its Edit Profile). [end] is for a page that
 * has something to do in its bar.
 */
@Composable
fun PageBar(name: String, backSays: String, back: () -> Unit, modifier: Modifier = Modifier, end: @Composable RowScope.() -> Unit = {}) {
    Row(
        modifier.fillMaxWidth().height(TOP_BAR.dp).semantics { isTraversalGroup = true; traversalIndex = -1f },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier.padding(start = 4.dp).size(48.dp).clip(RoundedCornerShape(Corner.BUTTON.dp)).clickable(onClick = back).says(backSays),
            contentAlignment = Alignment.Center,
        ) {
            // icon_back.xml sets android:autoMirrored="true", so Compose mirrors it in RTL.
            Icon(painterResource(R.drawable.icon_back), null, Modifier.size(24.dp), tint = Color.White)
        }
        Text(
            name,
            Modifier.weight(1f).padding(start = 16.dp, end = 8.dp).semantics { heading() },
            color = Color.White,
            // The bar does not grow, so its words follow the viewer's text size only so far.
            fontSize = (24 * minOf(1f, 1.15f / LocalDensity.current.fontScale)).sp,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        end()
    }
}
