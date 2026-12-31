package streams.tv

import streams.shared.fill
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.LayoutDirection
import contract.v1.Badge
import contract.v1.BadgeKind
import contract.v1.Tile
import streams.shared.ref
import streams.shared.refType

internal var keptWords: Map<String, String> = emptyMap()

internal fun badgeLabel(badge: Badge, words: Map<String, String>): String = when (badge.kind) {
    BadgeKind.BADGE_KIND_NEW -> words["badge.new"].orEmpty()
    BadgeKind.BADGE_KIND_RANKED -> {
        if (!badge.hasRank()) return ""
        val rank = badge.rank
        words["badge.ranked"].orEmpty().fill("rank", rank)
    }
    else -> ""
}

/** Draws `Tile.badgesList` (`BadgeKind.BADGE_KIND_NEW`, `BadgeKind.BADGE_KIND_RANKED`) as small pills inside the tile at bottom left. */
@Composable
fun TileBadges(tile: Tile, modifier: Modifier = Modifier, words: Map<String, String> = keptWords) {
    val badges = tile.badgesList
    if (badges.isEmpty()) return
    val shape = shapeOf(Round.chip)
    Row(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(8.ref),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val dir = if (LocalLayoutDirection.current == LayoutDirection.Rtl) TextDirection.Rtl else TextDirection.Ltr
        for (badge in badges) {
            val text = badgeLabel(badge, words)
            Box(
                Modifier
                    .background(Color.Black.copy(alpha = 0.72f), shape)
                    .padding(horizontal = 12.ref, vertical = 4.ref),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text,
                    color = Color.White,
                    fontSize = 22.refType,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    style = LocalTextStyle.current.copy(textDirection = dir),
                )
            }
        }
    }
}
