package streams.phone

import android.content.Intent
import streams.ports.text
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import coil3.compose.AsyncImage
import streams.ports.ActionCommand
import contract.Address
import streams.ports.CommandList
import streams.ports.CommandRate
import streams.ports.CommandRemind
import contract.v1.ImageRole
import contract.v1.Rating
import contract.v1.Season
import contract.v1.TitleDetail
import streams.phone.reminder.ReminderScheduler
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.readOrNull
import streams.shared.Accent
import streams.shared.Art
import streams.shared.AgeInk
import streams.shared.AgeTicket
import streams.shared.Back
import streams.shared.Corner
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.counted
import streams.shared.fill
import streams.shared.number
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.wide

private enum class TitleTab {
    EPISODES,
    MORE_LIKE_THIS,
}

private val TitleFootFade = Brush.verticalGradient(
    0f to Color.Transparent,
    0.35f to Back.copy(alpha = 0.35f),
    0.75f to Back.copy(alpha = 0.88f),
    1f to Back,
)

private fun formatMinutes(minutes: Int, words: Map<String, String>): String = when {
    minutes >= 60 -> words["title.length.hours"].orEmpty().fill("h", minutes / 60).fill("m", minutes % 60)
    else -> words["title.length.minutes"].orEmpty().fill("m", minutes)
}

private fun playTitle(shell: Shell, data: TitleDetail) {
    val isSeries = data.title.text.startsWith("tv:")
    val path = data.title.text.replace(':', '/')
    if (!isSeries) {
        shell.go(Address.WATCH + path)
        return
    }
    val next = data.takeIf { it.hasResume() }?.resume?.takeIf { it.hasEpisode() }?.episode
    if (next != null) {
        shell.go("${Address.WATCH}$path/${next.season}/${next.episode}")
        return
    }
    val number = data.seasonsList?.firstOrNull()?.number ?: 1
    shell.ask("/v1/titles/$path/seasons/$number") { status, text ->
        val first = if (status in 200..299) {
            readOrNull { Season.parseFrom(text) }?.episodesList?.firstOrNull()?.number ?: 1
        } else {
            1
        }
        shell.go("${Address.WATCH}$path/$number/$first")
    }
}

/**
 * The title page on phones and tablets (`REF/04`, `phone/00` section 7):
 * - 52 dp back bar, 16:9 artwork (two-pane hero on expanded tablets), title or logo, facts line
 *   (year, age ticket, seasons or runtime — no fabricated spec badges), primary Play/Resume or
 *   Remind Me button, resume progress strip when partially watched, expandable synopsis and genres,
 *   My List / Rate / Share action row, divider with flush-top tabs, Episodes / More Like This, and
 *   floating BottomBar (or start NavigationRailBar on wide landscape).
 * - Renders static placeholder skeleton blocks while detail is loading instead of a blank screen.
 */
@Composable
fun Title(shell: Shell, seen: Seen, tv: Boolean = false, openDownloads: (() -> Unit)? = null) {
    val route = seen.route?.takeIf { it.hasTitle() } ?: return
    val data = seen.detail?.takeIf { it.hasTitle() && it.title == route.title }
    val words = seen.words
    val isSeries = route.title.text.startsWith("tv:")

    val context = LocalContext.current
    val density = LocalDensity.current
    var selectedTab by remember(route.title) {
        mutableStateOf(if (isSeries) TitleTab.EPISODES else TitleTab.MORE_LIKE_THIS)
    }
    var saved by remember(data?.title, data?.inList) { mutableStateOf(data?.inList == true) }
    var reminded by remember(data?.title, data?.reminderSet) { mutableStateOf(data?.reminderSet == true) }
    val currentRating = data?.takeIf { it.hasRating() }?.rating
    var rating by remember(data?.title, currentRating) { mutableStateOf(currentRating) }
    var rateMenuOpen by remember { mutableStateOf(false) }
    var synopsisExpanded by remember { mutableStateOf(false) }
    var castExpanded by remember { mutableStateOf(false) }
    var footHigh by remember { mutableStateOf(0.dp) }

    val expanded = widthClass() == WidthClass.EXPANDED
    val edge = pageEdge().dp
    val layoutDirection = LocalLayoutDirection.current
    val rail = useNavigationRail()
    val barItems = phoneBottomBar(shell, seen, activeScreen = "home", openDownloads = openDownloads)

    val pageContent: @Composable (Modifier) -> Unit = { areaModifier ->
        Column(
            modifier = areaModifier
                .statusBarsPadding()
                .then(if (rail) Modifier.navigationBarsPadding() else Modifier),
        ) {
            // Pinned 52 dp top bar with RTL-aware back arrow
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp)
                    .background(Back)
                    .padding(horizontal = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(48.dp)
                        .clickable(onClick = { shell.back() })
                        .says(words["common.back"].orEmpty()),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painter = painterResource(R.drawable.icon_back),
                        contentDescription = null,
                        // icon_back.xml sets android:autoMirrored="true", so Compose mirrors it in RTL.
                        modifier = Modifier
                            .size(24.dp),
                        tint = Color.White,
                    )
                }
            }

            if (data == null) {
                TitleLoadingSkeleton(
                    expanded = expanded,
                    edge = edge,
                    bottomPad = if (rail) 32.dp else footHigh + 24.dp,
                )
            } else {
                // Scrollable content (centered max width on tablets)
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f)
                        .verticalScroll(rememberScrollState()),
                    contentAlignment = Alignment.TopCenter,
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .widthIn(max = if (expanded) 1120.dp else 720.dp),
                    ) {
                        val backdrop: @Composable () -> Unit = {
                            val artShape = RoundedCornerShape(if (expanded) Corner.CARD.dp else 0.dp)
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .aspectRatio(16f / 9f)
                                    .clip(artShape)
                                    .then(
                                        if (expanded) Modifier.border(1.dp, Color.White.copy(alpha = 0.12f), artShape)
                                        else Modifier,
                                    )
                                    .background(Plate),
                            ) {
                                Art(wide(data.imagesList), Modifier.fillMaxSize(), fallbackTitle = data.name, fallbackTextSize = 20.sp)
                            }
                        }

                        val detailsBody: @Composable () -> Unit = {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = if (expanded) 0.dp else edge, vertical = 10.dp),
                            ) {
                                // Title / logo
                                val logoUrl = data.imagesList?.firstOrNull { it.role == ImageRole.IMAGE_ROLE_LOGO }?.url
                                var logoFailed by remember(logoUrl) { mutableStateOf(false) }
                                if (logoUrl != null && !logoFailed) {
                                    AsyncImage(
                                        model = logoUrl,
                                        contentDescription = null,
                                        modifier = Modifier
                                            .fillMaxWidth(0.7f)
                                            .heightIn(max = 80.dp),
                                        alignment = Alignment.CenterStart,
                                        contentScale = ContentScale.Fit,
                                        onError = { logoFailed = true },
                                    )
                                } else {
                                    Text(
                                        text = data.name,
                                        fontSize = 26.sp,
                                        fontWeight = FontWeight.Bold,
                                        color = Color.White,
                                        lineHeight = 30.sp,
                                        maxLines = 2,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }

                                // Meta line: year, age ticket, seasons or runtime (strictly from server facts).
                                Row(
                                    modifier = Modifier
                                        .padding(top = 8.dp)
                                        .fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    data.takeIf { it.hasYear() }?.year?.let { y ->
                                        Text(
                                            text = number(y),
                                            color = Muted,
                                            fontSize = 14.sp,
                                        )
                                    }

                                    data.takeIf { it.hasAge() }?.age?.let { AgeTicket(it.label, AgeInk.of(it), 12.sp) }

                                    val seasonsCount = data.seasonsList?.size ?: 0
                                    val minutes = data.takeIf { it.hasRuntimeMin() }?.runtimeMin
                                    val lengthStr = when {
                                        seasonsCount > 0 -> words.counted("title.season", seasonsCount)
                                        minutes != null -> formatMinutes(minutes, words)
                                        else -> null
                                    }
                                    lengthStr?.let { len ->
                                        Text(
                                            text = len,
                                            color = Muted,
                                            fontSize = 14.sp,
                                        )
                                    }
                                }

                                val availableFrom = data.takeIf { it.hasAvailableFrom() }?.availableFrom
                                val resume = data.takeIf { it.hasResume() }?.resume
                                val hasResume = resume != null && resume.positionS > 0

                                if (availableFrom != null) {
                                    val availableDate = availableFrom.text
                                    val comingLabel = words["gate.coming"]?.replace("{date}", availableDate)
                                        ?: "Coming on $availableDate"
                                    Text(
                                        text = comingLabel,
                                        color = Color.White,
                                        fontSize = 15.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        modifier = Modifier.padding(top = 10.dp),
                                    )
                                    Button(
                                        onClick = {
                                            val next = !reminded
                                            reminded = next
                                            shell.act(ActionCommand(CommandRemind(on = next, title = data.title)))
                                            if (next) {
                                                ReminderScheduler.schedule(context, data.title, data.name, availableDate)
                                            } else {
                                                ReminderScheduler.cancel(context, data.title)
                                            }
                                        },
                                        modifier = Modifier
                                            .padding(top = 8.dp)
                                            .fillMaxWidth()
                                            .height(48.dp),
                                        shape = RoundedCornerShape(Corner.BUTTON.dp),
                                        colors = ButtonDefaults.buttonColors(
                                            containerColor = if (reminded) Raised else Accent,
                                            contentColor = Color.White,
                                        ),
                                        contentPadding = PaddingValues(horizontal = 16.dp),
                                    ) {
                                        Icon(
                                            painter = painterResource(if (reminded) R.drawable.icon_check else R.drawable.icon_bell),
                                            contentDescription = null,
                                            modifier = Modifier.size(22.dp),
                                            tint = Color.White,
                                        )
                                        Spacer(modifier = Modifier.width(8.dp))
                                        Text(
                                            text = words[if (reminded) "remind.set" else "remind.me"]
                                                ?: (if (reminded) "Reminder Set" else "Remind Me"),
                                            fontSize = 16.sp,
                                            fontWeight = FontWeight.Bold,
                                            color = Color.White,
                                        )
                                    }
                                } else {
                                    val primaryLabel = if (hasResume) {
                                        words["title.resume"]?.takeIf { it.isNotBlank() }
                                            ?: words["common.play"].orEmpty()
                                    } else {
                                        words["common.play"].orEmpty()
                                    }
                                    // Primary Play / Resume button: white fill, black text, 48 dp tall, brand Corner.BUTTON
                                    Button(
                                        onClick = { playTitle(shell, data) },
                                        modifier = Modifier
                                            .padding(top = 10.dp)
                                            .fillMaxWidth()
                                            .height(48.dp),
                                        shape = RoundedCornerShape(Corner.BUTTON.dp),
                                        colors = ButtonDefaults.buttonColors(
                                            containerColor = Color.White,
                                            contentColor = Color.Black,
                                        ),
                                        contentPadding = PaddingValues(horizontal = 16.dp),
                                    ) {
                                        Icon(
                                            painter = painterResource(R.drawable.icon_play),
                                            contentDescription = null,
                                            modifier = Modifier.size(22.dp),
                                            tint = Color.Black,
                                        )
                                        Spacer(modifier = Modifier.width(8.dp))
                                        Text(
                                            text = primaryLabel,
                                            fontSize = 16.sp,
                                            fontWeight = FontWeight.Bold,
                                            color = Color.Black,
                                        )
                                    }

                                    // Resume indicator below CTA (matching Netflix Android 04-title-page.png).
                                    if (resume != null && resume.positionS > 0) {
                                        val ep = resume.takeIf { it.hasEpisode() }?.episode
                                        val runtimeMin = data.takeIf { it.hasRuntimeMin() && it.runtimeMin > 0 }?.runtimeMin
                                        Column(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .padding(top = 12.dp),
                                            verticalArrangement = Arrangement.spacedBy(6.dp),
                                        ) {
                                            if (ep != null) {
                                                val watchedMin = (resume.positionS / 60).coerceAtLeast(1)
                                                Row(
                                                    Modifier.fillMaxWidth(),
                                                    horizontalArrangement = Arrangement.SpaceBetween,
                                                    verticalAlignment = Alignment.CenterVertically,
                                                ) {
                                                    Text(
                                                        text = "S${number(ep.season)}:E${number(ep.episode)}",
                                                        color = Color.White,
                                                        fontSize = 14.sp,
                                                        fontWeight = FontWeight.Bold,
                                                    )
                                                    Text(
                                                        text = formatMinutes(watchedMin, words),
                                                        color = Muted,
                                                        fontSize = 13.sp,
                                                    )
                                                }
                                            } else if (runtimeMin != null) {
                                                val totalS = runtimeMin * 60
                                                val fraction = (resume.positionS.toFloat() / totalS.toFloat()).coerceIn(0.02f, 1f)
                                                val remMin = ((totalS - resume.positionS).coerceAtLeast(60) + 30) / 60
                                                Row(
                                                    Modifier.fillMaxWidth(),
                                                    verticalAlignment = Alignment.CenterVertically,
                                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                                ) {
                                                    Box(
                                                        Modifier
                                                            .weight(1f)
                                                            .height(4.dp)
                                                            .clip(RoundedCornerShape(Corner.BUTTON.dp))
                                                            .background(Color.White.copy(alpha = 0.24f)),
                                                    ) {
                                                        Box(
                                                            Modifier
                                                                .fillMaxHeight()
                                                                .fillMaxWidth(fraction)
                                                                .background(Accent),
                                                        )
                                                    }
                                                    Text(
                                                        text = formatMinutes(remMin, words),
                                                        color = Muted,
                                                        fontSize = 12.sp,
                                                    )
                                                }
                                            }
                                        }
                                    }
                                }

                                // Synopsis: 16 sp, expandable (3 lines with "… more")
                                val overview = data.overview.orEmpty()
                                if (overview.isNotEmpty()) {
                                    Column(
                                        modifier = Modifier
                                            .padding(top = 12.dp)
                                            .fillMaxWidth()
                                            .clickable { synopsisExpanded = !synopsisExpanded }
                                            .says(
                                                overview,
                                                words[if (synopsisExpanded) "say.show_less" else "say.show_more"].orEmpty(),
                                            ),
                                    ) {
                                        Text(
                                            text = overview,
                                            color = Color.White,
                                            fontSize = 16.sp,
                                            lineHeight = 21.sp,
                                            maxLines = if (synopsisExpanded) Int.MAX_VALUE else 3,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        if (!synopsisExpanded && overview.length > 120) {
                                            Text(
                                                text = words["common.more"].orEmpty(),
                                                color = Color(0xFFE7E7E7),
                                                fontSize = 14.sp,
                                                fontWeight = FontWeight.Bold,
                                                modifier = Modifier.padding(top = 2.dp),
                                            )
                                        }
                                    }
                                }

                                // Genres line: muted color with "… more" expandable
                                val genres = data.genresList.orEmpty()
                                if (genres.isNotEmpty()) {
                                    val displayGenres = if (castExpanded) genres else genres.take(3)
                                    Row(
                                        modifier = Modifier
                                            .padding(top = 8.dp)
                                            .fillMaxWidth()
                                            .then(
                                                if (genres.size > 3) {
                                                    Modifier
                                                        .clickable { castExpanded = !castExpanded }
                                                        .says(
                                                            genres.joinToString(", "),
                                                            words[if (castExpanded) "say.show_less" else "say.show_more"].orEmpty(),
                                                        )
                                                } else {
                                                    Modifier
                                                },
                                            ),
                                    ) {
                                        Text(
                                            text = displayGenres.joinToString(", "),
                                            color = Muted,
                                            fontSize = 13.sp,
                                            lineHeight = 18.sp,
                                        )
                                        if (!castExpanded && genres.size > 3) {
                                            Text(
                                                text = words["common.more"].orEmpty(),
                                                color = Color(0xFFE7E7E7),
                                                fontSize = 13.sp,
                                                fontWeight = FontWeight.Medium,
                                                modifier = Modifier.padding(start = 4.dp),
                                            )
                                        }
                                    }
                                }

                                // Action buttons: My List, Rate, Share (96 dp wide cells, 8 dp apart)
                                Row(
                                    modifier = Modifier
                                        .padding(top = 16.dp, start = 4.dp)
                                        .fillMaxWidth(),
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    // My List
                                    Column(
                                        modifier = Modifier
                                            .width(96.dp)
                                            .clip(RoundedCornerShape(Corner.CARD.dp))
                                            .clickable {
                                                saved = !saved
                                                shell.act(ActionCommand(CommandList(inList = saved, title = data.title)))
                                            }
                                            .saysItsWords()
                                            .padding(vertical = 4.dp),
                                        horizontalAlignment = Alignment.CenterHorizontally,
                                    ) {
                                        Icon(
                                            painter = painterResource(if (saved) R.drawable.icon_check else R.drawable.icon_plus),
                                            contentDescription = null,
                                            modifier = Modifier.size(24.dp),
                                            tint = Color.White,
                                        )
                                        Spacer(modifier = Modifier.height(6.dp))
                                        Text(
                                            text = words[if (saved) "list.added" else "list.add"] ?: "My List",
                                            color = Muted,
                                            fontSize = 12.sp,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }

                                    // Rate
                                    Box {
                                        Column(
                                            modifier = Modifier
                                                .width(96.dp)
                                                .clip(RoundedCornerShape(Corner.CARD.dp))
                                                .clickable { rateMenuOpen = !rateMenuOpen }
                                                .saysItsWords()
                                                .padding(vertical = 4.dp),
                                            horizontalAlignment = Alignment.CenterHorizontally,
                                        ) {
                                            val rateIcon = when (rating) {
                                                Rating.RATING_DOWN -> R.drawable.icon_thumb_down_filled
                                                Rating.RATING_UP -> R.drawable.icon_thumb_up_filled
                                                Rating.RATING_LOVE -> R.drawable.icon_love_filled
                                                else -> R.drawable.icon_thumb_up
                                            }
                                            Icon(
                                                painter = painterResource(rateIcon),
                                                contentDescription = null,
                                                modifier = Modifier.size(24.dp),
                                                tint = Color.White,
                                            )
                                            Spacer(modifier = Modifier.height(6.dp))
                                            Text(
                                                text = words["title.rate"].orEmpty(),
                                                color = Muted,
                                                fontSize = 12.sp,
                                                maxLines = 1,
                                            )
                                        }

                                        if (rateMenuOpen) {
                                            val popupYOffset = with(density) { (-64).dp.roundToPx() }
                                            val pillShape = RoundedCornerShape(Corner.BUTTON.dp)
                                            Popup(
                                                alignment = Alignment.TopCenter,
                                                offset = IntOffset(0, popupYOffset),
                                                onDismissRequest = { rateMenuOpen = false },
                                            ) {
                                                Row(
                                                    modifier = Modifier
                                                        .clip(pillShape)
                                                        .background(Plate)
                                                        .border(1.dp, Color.White.copy(alpha = 0.16f), pillShape)
                                                        .padding(horizontal = 8.dp, vertical = 4.dp),
                                                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                                                    verticalAlignment = Alignment.CenterVertically,
                                                ) {
                                                    IconButton(onClick = {
                                                        val next = if (rating == Rating.RATING_DOWN) null else Rating.RATING_DOWN
                                                        rating = next
                                                        shell.act(ActionCommand(CommandRate(rating = next, title = data.title)))
                                                        rateMenuOpen = false
                                                    }) {
                                                        Icon(
                                                            painterResource(if (rating == Rating.RATING_DOWN) R.drawable.icon_thumb_down_filled else R.drawable.icon_thumb_down),
                                                            words["player.down"].orEmpty().ifEmpty { null },
                                                            tint = Color.White,
                                                        )
                                                    }
                                                    IconButton(onClick = {
                                                        val next = if (rating == Rating.RATING_UP) null else Rating.RATING_UP
                                                        rating = next
                                                        shell.act(ActionCommand(CommandRate(rating = next, title = data.title)))
                                                        rateMenuOpen = false
                                                    }) {
                                                        Icon(
                                                            painterResource(if (rating == Rating.RATING_UP) R.drawable.icon_thumb_up_filled else R.drawable.icon_thumb_up),
                                                            words["player.up"].orEmpty().ifEmpty { null },
                                                            tint = Color.White,
                                                        )
                                                    }
                                                    IconButton(onClick = {
                                                        val next = if (rating == Rating.RATING_LOVE) null else Rating.RATING_LOVE
                                                        rating = next
                                                        shell.act(ActionCommand(CommandRate(rating = next, title = data.title)))
                                                        rateMenuOpen = false
                                                    }) {
                                                        Icon(
                                                            painterResource(if (rating == Rating.RATING_LOVE) R.drawable.icon_love_filled else R.drawable.icon_love),
                                                            words["player.love"].orEmpty().ifEmpty { null },
                                                            tint = Color.White,
                                                        )
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // Share via Android system share sheet
                                    Column(
                                        modifier = Modifier
                                            .width(96.dp)
                                            .clip(RoundedCornerShape(Corner.CARD.dp))
                                            .clickable {
                                                val send = Intent(Intent.ACTION_SEND).apply {
                                                    type = "text/plain"
                                                    putExtra(Intent.EXTRA_SUBJECT, data.name)
                                                    putExtra(Intent.EXTRA_TEXT, data.name)
                                                }
                                                runCatching { context.startActivity(Intent.createChooser(send, data.name)) }
                                            }
                                            .saysItsWords()
                                            .padding(vertical = 4.dp),
                                        horizontalAlignment = Alignment.CenterHorizontally,
                                    ) {
                                        Icon(
                                            painter = painterResource(R.drawable.icon_share),
                                            contentDescription = null,
                                            modifier = Modifier.size(24.dp),
                                            tint = Color.White,
                                        )
                                        Spacer(modifier = Modifier.height(6.dp))
                                        Text(
                                            text = words["title.share"].orEmpty(),
                                            color = Muted,
                                            fontSize = 12.sp,
                                            maxLines = 1,
                                        )
                                    }
                                }
                            }
                        }

                        if (expanded) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = edge, vertical = 12.dp),
                                horizontalArrangement = Arrangement.spacedBy(28.dp),
                                verticalAlignment = Alignment.Top,
                            ) {
                                Box(Modifier.weight(0.48f)) { backdrop() }
                                Box(Modifier.weight(0.52f)) { detailsBody() }
                            }
                        } else {
                            backdrop()
                            detailsBody()
                        }

                        // Divider
                        Box(
                            modifier = Modifier
                                .padding(top = 16.dp)
                                .fillMaxWidth()
                                .height(1.dp)
                                .background(Color.White.copy(alpha = 0.15f)),
                        )

                        // Tabs: "Episodes & More" (for series) and "More Like This" (48 dp boxes, 4 dp accent bar on top)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(48.dp)
                                .padding(horizontal = edge),
                            horizontalArrangement = Arrangement.Start,
                        ) {
                            if (isSeries) {
                                val epChosen = selectedTab == TitleTab.EPISODES
                                Box(
                                    modifier = Modifier
                                        .height(48.dp)
                                        .width(IntrinsicSize.Max)
                                        .clickable { selectedTab = TitleTab.EPISODES }
                                        .saysItsWords()
                                        .padding(horizontal = 12.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    if (epChosen) {
                                        Box(
                                            modifier = Modifier
                                                .align(Alignment.TopCenter)
                                                .fillMaxWidth()
                                                .height(4.dp)
                                                .background(Accent),
                                        )
                                    }
                                    Text(
                                        text = words["title.episodes_more"].orEmpty(),
                                        color = if (epChosen) Color.White else Muted,
                                        fontSize = 15.sp,
                                        fontWeight = FontWeight.Bold,
                                    )
                                }
                            }

                            val moreChosen = selectedTab == TitleTab.MORE_LIKE_THIS
                            Box(
                                modifier = Modifier
                                    .height(48.dp)
                                    .width(IntrinsicSize.Max)
                                    .clickable { selectedTab = TitleTab.MORE_LIKE_THIS }
                                    .saysItsWords()
                                    .padding(horizontal = 12.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                if (moreChosen) {
                                    Box(
                                        modifier = Modifier
                                            .align(Alignment.TopCenter)
                                            .fillMaxWidth()
                                            .height(4.dp)
                                            .background(Accent),
                                    )
                                }
                                Text(
                                    text = words["title.more_like"] ?: "More Like This",
                                    color = if (moreChosen) Color.White else Muted,
                                    fontSize = 15.sp,
                                    fontWeight = FontWeight.Bold,
                                )
                            }
                        }

                        // Tab Content
                        if (isSeries && selectedTab == TitleTab.EPISODES) {
                            Episodes(shell = shell, seen = seen, data = data)
                        } else {
                            MoreLike(shell = shell, seen = seen, data = data)
                        }

                        Spacer(modifier = Modifier.height(if (rail) 32.dp else footHigh + 24.dp))
                    }
                }
            }
        }
    }

    Box(Modifier.fillMaxSize().background(Back)) {
        if (rail) {
            Row(Modifier.fillMaxSize()) {
                NavigationRailBar(barItems)
                pageContent(Modifier.weight(1f).fillMaxHeight())
            }
        } else {
            pageContent(Modifier.fillMaxSize())
            Box(
                Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .onSizeChanged { footHigh = with(density) { it.height.toDp() } }
                    .background(TitleFootFade)
                    .navigationBarsPadding()
                    .padding(top = 16.dp, bottom = 9.dp)
                    .semantics { isTraversalGroup = true; traversalIndex = 1f },
                contentAlignment = Alignment.Center,
            ) {
                BottomBar(barItems)
            }
        }
    }
}

/** Static flat placeholders matching Netflix Android's no-shimmer waiting aesthetic while TitleDetail loads. */
@Composable
private fun TitleLoadingSkeleton(
    expanded: Boolean,
    edge: androidx.compose.ui.unit.Dp,
    bottomPad: androidx.compose.ui.unit.Dp,
) {
    val barShape = RoundedCornerShape(Corner.CARD.dp)
    val buttonShape = RoundedCornerShape(Corner.BUTTON.dp)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState()),
        contentAlignment = Alignment.TopCenter,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .widthIn(max = if (expanded) 1120.dp else 720.dp)
                .padding(bottom = bottomPad),
        ) {
            Box(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = if (expanded) edge else 0.dp)
                    .aspectRatio(16f / 9f)
                    .clip(RoundedCornerShape(if (expanded) Corner.CARD.dp else 0.dp))
                    .background(Raised),
            )
            Column(
                Modifier
                    .fillMaxWidth()
                    .padding(horizontal = edge, vertical = 14.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(Modifier.fillMaxWidth(0.55f).height(28.dp).clip(barShape).background(Raised))
                Box(Modifier.fillMaxWidth(0.38f).height(18.dp).clip(barShape).background(Raised))
                Box(Modifier.fillMaxWidth().height(48.dp).clip(buttonShape).background(Raised))
                Box(Modifier.fillMaxWidth().height(16.dp).clip(barShape).background(Raised))
                Box(Modifier.fillMaxWidth(0.88f).height(16.dp).clip(barShape).background(Raised))
                Box(Modifier.fillMaxWidth(0.65f).height(16.dp).clip(barShape).background(Raised))
            }
        }
    }
}
