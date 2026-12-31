package streams.phone

import streams.shared.read
import streams.ports.text
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import contract.Address
import contract.v1.Episode
import contract.v1.Season
import contract.v1.TitleDetail
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Accent
import streams.shared.Art
import streams.shared.PhoneBack as Back
import streams.shared.Corner
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.decoration
import streams.shared.fill
import streams.shared.number
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.wide

private val SeasonBottomFade = Brush.verticalGradient(
    0f to Color.Transparent,
    0.55f to Back.copy(alpha = 0.82f),
    1f to Back,
)

/**
 * A series' episodes tab: a season chip that opens a full-screen selector (matching Netflix
 * Android's centred season list with bottom fade and 64 dp white close button), and rows of
 * episodes with 130 x 80 dp thumbnails, play rings, localized durations, and synopses.
 */
@Composable
fun Episodes(shell: Shell, seen: Seen, data: TitleDetail, savable: Boolean = false) {
    val words = seen.words
    val seasons = data.seasonsList.orEmpty()
    val resumeSeason = data.takeIf { it.hasResume() }?.resume?.takeIf { it.hasEpisode() }?.episode?.season
    var chosenSeasonIndex by remember(data.title) {
        val idx = seasons.indexOfFirst { it.number == resumeSeason }
        mutableIntStateOf(if (idx >= 0) idx else 0)
    }
    var showSeasonPicker by remember { mutableStateOf(false) }

    val currentSeason = seasons.getOrNull(chosenSeasonIndex)
    val seasonNumber = currentSeason?.number ?: 1

    val episodes by produceState(emptyList<Episode>(), data.title, seasonNumber) {
        val path = data.title.text.replace(':', '/')
        value = shell.read("/v1/titles/$path/seasons/$seasonNumber", Season::parseFrom)
            ?.episodesList
            .orEmpty()
    }

    val horizontalEdge = if (widthClass() == WidthClass.COMPACT) 10.dp else pageEdge().dp
    val chipShape = RoundedCornerShape(Corner.CHIP.dp)

    Column(modifier = Modifier.fillMaxWidth().padding(horizontal = horizontalEdge)) {
        if (seasons.size > 1) {
            Row(
                modifier = Modifier
                    .padding(vertical = 12.dp)
                    .height(36.dp)
                    .clip(chipShape)
                    .background(Raised)
                    .clickable { showSeasonPicker = true }
                    .says(words["say.season_pick"].orEmpty(), words["title.season.number"].orEmpty().fill("n", seasonNumber))
                    .padding(horizontal = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = words["title.season.number"].orEmpty().fill("n", seasonNumber),
                    color = Color.White,
                    fontSize = PhoneTokens.SEASON_CHIP_TEXT_SIZE,
                    fontWeight = FontWeight.Bold,
                )
                Icon(
                    painter = painterResource(R.drawable.icon_caret_down),
                    contentDescription = null,
                    modifier = Modifier.size(16.dp),
                    tint = Color.White,
                )
            }
        } else if (seasons.size == 1) {
            Text(
                text = words["title.season.number"].orEmpty().fill("n", seasonNumber),
                color = Color.White,
                fontSize = PhoneTokens.SEASON_CHIP_TEXT_SIZE,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.padding(vertical = 12.dp),
            )
        }

        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            episodes.forEach { episode ->
                EpisodeRow(
                    episode = episode,
                    seasonNumber = seasonNumber,
                    dataPath = data.title.text.replace(':', '/'),
                    words = words,
                    shell = shell,
                    save = if (savable) ({ SaveArrow(shell, seen, data, seasonNumber, episode) }) else null,
                )
            }
        }
    }

    if (showSeasonPicker) {
        val closeShape = RoundedCornerShape(Corner.BUTTON.dp)
        Dialog(
            onDismissRequest = { showSeasonPicker = false },
            properties = DialogProperties(usePlatformDefaultWidth = false),
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Back.copy(alpha = 0.94f))
                    .statusBarsPadding(),
            ) {
                Column(
                    modifier = Modifier
                        .align(Alignment.Center)
                        .verticalScroll(rememberScrollState())
                        .padding(top = 90.dp, bottom = 110.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    seasons.forEachIndexed { index, s ->
                        val isChosen = index == chosenSeasonIndex
                        Box(
                            modifier = Modifier
                                .width(248.dp)
                                .height(52.dp)
                                .clip(RoundedCornerShape(Corner.CARD.dp))
                                .clickable {
                                    chosenSeasonIndex = index
                                    showSeasonPicker = false
                                }
                                .saysItsWords(),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = words["title.season.number"].orEmpty().fill("n", s.number),
                                color = if (isChosen) Color.White else Muted,
                                fontSize = if (isChosen) 22.sp else 18.sp,
                                fontWeight = if (isChosen) FontWeight.Bold else FontWeight.Normal,
                            )
                        }
                    }
                }

                // Bottom fade (measured 170 dp on Netflix Android) behind the 64 dp white close button.
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .fillMaxWidth()
                        .height(170.dp)
                        .background(SeasonBottomFade)
                        .navigationBarsPadding()
                        .padding(bottom = 20.dp),
                    contentAlignment = Alignment.BottomCenter,
                ) {
                    Box(
                        modifier = Modifier
                            .size(64.dp)
                            .clip(closeShape)
                            .background(Color.White)
                            .clickable { showSeasonPicker = false }
                            .says(words["say.close"].orEmpty()),
                        contentAlignment = Alignment.Center,
                    ) {
                        Canvas(modifier = Modifier.size(20.dp)) {
                            val stroke = 2.5.dp.toPx()
                            drawLine(Color.Black, Offset(0f, 0f), Offset(size.width, size.height), strokeWidth = stroke, cap = StrokeCap.Round)
                            drawLine(Color.Black, Offset(0f, size.height), Offset(size.width, 0f), strokeWidth = stroke, cap = StrokeCap.Round)
                        }
                    }
                }
            }
        }
    }
}

/** How long an episode runs, as its row and its card over the player say it. */
internal fun episodeLength(words: Map<String, String>, minutes: Int): String =
    words["title.length.minutes"]?.takeIf { it.isNotBlank() }?.fill("m", minutes) ?: "${number(minutes)}m"

/**
 * An episode row: 130 x 80 dp still thumbnail with play ring overlay and progress bar in accent,
 * episode number and name bold, localized runtime, and synopsis below.
 */
@Composable
private fun EpisodeRow(
    episode: Episode,
    seasonNumber: Int,
    dataPath: String,
    words: Map<String, String>,
    shell: Shell,
    save: (@Composable () -> Unit)? = null,
) {
    val ringShape = RoundedCornerShape(Corner.BUTTON.dp)
    val thumbShape = RoundedCornerShape(Corner.CARD.dp)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(thumbShape)
            .clickable {
                shell.go("${Address.WATCH}$dataPath/$seasonNumber/${episode.number}")
            }
            .saysItsWords(),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(130.dp, 80.dp)
                    .clip(thumbShape)
                    .background(Plate),
            ) {
                // Reference episode thumbnail: 130.0 x 80.0 dp.
                Art(wide(episode.imagesList, with(androidx.compose.ui.platform.LocalDensity.current) { 130.dp.roundToPx() }), Modifier.fillMaxSize(), 130.dp, 80.dp, fallbackTitle = episode.name, fallbackTextSize = 11.sp)
                Box(
                    modifier = Modifier
                        .align(Alignment.Center)
                        .size(36.dp)
                        .background(Color.Black.copy(alpha = 0.5f), ringShape)
                        .border(1.5.dp, Color.White.copy(alpha = 0.85f), ringShape)
                        .decoration(),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painter = painterResource(R.drawable.icon_play),
                        contentDescription = null,
                        modifier = Modifier.size(16.dp),
                        tint = Color.White,
                    )
                }
                val percent = episode.percent
                if (percent > 0) {
                    val fraction = (percent / 100f).coerceIn(0f, 1f)
                    Box(
                        modifier = Modifier
                            .align(Alignment.BottomStart)
                            .fillMaxWidth()
                            .height(3.dp)
                            .background(Color.Black.copy(alpha = 0.6f)),
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxHeight()
                                .fillMaxWidth(fraction)
                                .background(Accent),
                        )
                    }
                }
            }

            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "${number(episode.number)}. ${episode.name}",
                    color = Color.White,
                    fontSize = PhoneTokens.EPISODE_TITLE_SIZE,
                    fontWeight = FontWeight.Bold,
                    lineHeight = 20.sp,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                episode.runtimeMin.takeIf { it > 0 }?.let { rm ->
                    Text(
                        text = episodeLength(words, rm),
                        color = Muted,
                        fontSize = PhoneTokens.EPISODE_LENGTH_SIZE,
                        modifier = Modifier.padding(top = 2.dp),
                    )
                }
            }
            save?.invoke()
        }

        val overview = episode.overview.orEmpty()
        if (overview.isNotEmpty()) {
            Text(
                text = overview,
                color = Muted,
                fontSize = PhoneTokens.EPISODE_OVERVIEW_SIZE,
                lineHeight = PhoneTokens.EPISODE_OVERVIEW_LINE,
                maxLines = 4,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(top = PhoneTokens.EPISODE_OVERVIEW_TOP),
            )
        }
    }
}
