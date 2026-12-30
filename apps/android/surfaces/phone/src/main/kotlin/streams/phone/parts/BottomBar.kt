package streams.phone

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.v1.Profile
import streams.shared.Accent
import streams.shared.Art
import streams.shared.BarChosen
import streams.shared.BarPlate
import streams.shared.Corner
import streams.shared.Face
import streams.shared.Join
import streams.shared.Plate
import streams.shared.saysItsWords

/**
 * One place on the bar: its icon, its word, whether it is the page in view, and where it goes.
 * The bar shows the profile's face in place of an icon, as the reference shows the viewer's.
 */
data class BarItem(val icon: Int, val word: String, val here: Boolean, val face: Profile? = null, val server: String = "", val go: () -> Unit)

/** The bar's plate, the chosen item's plate and the idle words, as the reference's. */
private val BarFill = BarPlate
private val ChosenFill = BarChosen
private val IdleInk = Color(0xFFC0C0C0)

/** The bar's 1 dp edge, brighter along the top where the page's light would catch it. */
private val BarRim = Brush.verticalGradient(listOf(Color.White.copy(alpha = 0.22f), Color.White.copy(alpha = 0.10f)))

/**
 * True when wide landscape geometry should place primary navigation in a start-edge rail instead
 * of a bottom bar, reclaiming vertical height on phone landscape and eliminating bottom clutter
 * on landscape tablets.
 */
@Composable
fun useNavigationRail(): Boolean {
    val cfg = LocalConfiguration.current
    return cfg.screenWidthDp >= 600 && cfg.screenWidthDp > cfg.screenHeightDp
}

/**
 * The bar at the foot of every main page on portrait phones, foldables, and portrait tablets.
 * It sits in the reading direction, so it turns with a right to left language. All shapes and
 * corners come from brand.json (`Corner.BUTTON`), never hardcoded CircleShape.
 *
 * Up to four places are 78 dp apart, the reference's pitch (166 px of 900 on a 421.5 dp phone,
 * 2026-12-27). A phone narrower than 400 dp, or one whose words are set larger, keeps the closer 66
 * so the longest word has the room: at 360 dp the wider pitch cuts the French words.
 */
@Composable
fun BottomBar(items: List<BarItem>, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(Corner.BUTTON.dp)
    val roomy = LocalConfiguration.current.screenWidthDp >= 400 && LocalDensity.current.fontScale <= 1.15f
    val minItemWidth = if (items.size > 4) 58.dp else if (roomy) PhoneTokens.BAR_ITEM_WIDTH else PhoneTokens.BAR_ITEM_WIDTH_NARROW

    Row(
        modifier
            .height(PhoneTokens.BAR_HEIGHT)
            // The page runs on behind the bar, so a tap between two places stops here instead of
            // opening the tile under it.
            .pointerInput(Unit) {}
            .background(BarFill.copy(alpha = 0.94f), shape)
            .border(1.dp, BarRim, shape)
            .padding(horizontal = PhoneTokens.BAR_PAD_X),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(PhoneTokens.BAR_ITEM_GAP, Alignment.CenterHorizontally),
    ) {
        items.forEach { item ->
            NavBarItem(
                item = item,
                itemShape = shape,
                horizontalPad = 4.dp,
                verticalPad = 0.dp,
                modifier = Modifier
                    .defaultMinSize(minWidth = minItemWidth)
                    .height(PhoneTokens.BAR_ITEM_HEIGHT),
            )
        }
    }
}

/**
 * Start-edge adaptive navigation rail for landscape phones and landscape tablets. Shares the same
 * destinations and semantics as [BottomBar] while keeping content rows completely unobstructed.
 */
@Composable
fun NavigationRailBar(items: List<BarItem>, modifier: Modifier = Modifier) {
    val itemShape = RoundedCornerShape(Corner.BUTTON.dp)
    Row(modifier.fillMaxHeight().background(Plate)) {
        Column(
            Modifier
                .width(96.dp)
                .fillMaxHeight()
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 6.dp, vertical = 12.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterVertically),
        ) {
            items.forEach { item ->
                NavBarItem(
                    item = item,
                    itemShape = itemShape,
                    horizontalPad = 4.dp,
                    verticalPad = 6.dp,
                    modifier = Modifier
                        .fillMaxWidth()
                        .defaultMinSize(minHeight = 56.dp),
                )
            }
        }
        Box(
            Modifier
                .fillMaxHeight()
                .width(1.dp)
                .background(Color.White.copy(alpha = 0.08f)),
        )
    }
}

@Composable
private fun NavBarItem(
    item: BarItem,
    itemShape: RoundedCornerShape,
    horizontalPad: androidx.compose.ui.unit.Dp,
    verticalPad: androidx.compose.ui.unit.Dp,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier
            .clip(itemShape)
            .background(if (item.here) ChosenFill else Color.Transparent)
            .clickable(onClick = item.go)
            // Each place on the bar draws its own word under its icon. The face shown in
            // place of an icon is decoration (`Face` marks it), so what is gathered here is
            // the word and nothing else.
            .saysItsWords()
            .padding(horizontal = horizontalPad, vertical = verticalPad),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            if (item.face != null) {
                BarFace(item.face, item.server, item.here)
            } else {
                Icon(painterResource(item.icon), null, Modifier.size(24.dp), tint = if (item.here) Color.White else IdleInk)
            }
            Spacer(Modifier.height(2.dp))
            Text(
                item.word,
                color = if (item.here) Color.White else IdleInk,
                fontSize = PhoneTokens.BAR_LABEL_SIZE,
                fontWeight = if (item.here) FontWeight.SemiBold else FontWeight.Normal,
                maxLines = 1,
                softWrap = false,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/** The brand's card corner on a face this small: the same share of it as of a 56 dp face. */
private val FaceCorner = Corner.CARD.dp * (24f / 56f)

/** The profile's face at the bar's icon size: its picture, or its first letter on its colour, and a
 * white line round it when its page is the one in view. */
@Composable
private fun BarFace(person: Profile, server: String, here: Boolean) {
    Face(
        person = person,
        server = server,
        modifier = Modifier.size(24.dp).then(if (here) Modifier.border(1.5.dp, Color.White, RoundedCornerShape(FaceCorner)) else Modifier),
        shape = RoundedCornerShape(FaceCorner),
        fontSize = 13.sp,
    )
}
