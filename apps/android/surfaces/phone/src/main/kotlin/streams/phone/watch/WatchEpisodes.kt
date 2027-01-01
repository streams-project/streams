package streams.phone

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.DialogProperties
import contract.Address
import contract.v1.EpisodeRef
import contract.v1.Season
import contract.v1.TitleDetail
import streams.phone.downloads.canSave
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.text
import streams.shared.Art
import streams.shared.Corner
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.fill
import streams.shared.number
import streams.shared.read
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.wide

@Composable
internal fun WatchEpisodes(shell: Shell, seen: Seen, detail: TitleDetail, playing: EpisodeRef, close: (resume: Boolean) -> Unit) {
    val words = seen.words
    val titlePath = detail.title.text.replace(':', '/')
    var season by remember { mutableIntStateOf(playing.season) }
    var attempt by remember { mutableIntStateOf(0) }
    var loaded by remember(season, attempt) { mutableStateOf<Season?>(null) }
    var refused by remember(season, attempt) { mutableStateOf(false) }
    val row = rememberLazyListState()
    val savable = canSave(shell, seen, detail.title)
    LaunchedEffect(titlePath, season, attempt) {
        loaded = shell.read("/v1/titles/$titlePath/seasons/$season", Season::parseFrom)
        refused = loaded == null
    }
    val episodes = loaded?.episodesList.orEmpty()
    LaunchedEffect(loaded) {
        if (episodes.isNotEmpty()) {
            val index = if (season == playing.season) episodes.indexOfFirst { it.number == playing.episode } else 0
            row.scrollToItem(index.coerceAtLeast(0))
        }
    }

    PageDialog(onDismissRequest = { close(true) }, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Column(
            Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.91f)).safeDrawingPadding(),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    Modifier.size(48.dp).clickable { close(true) }.says(words["say.close"].orEmpty()),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(painterResource(R.drawable.icon_back), null, tint = Color.White)
                }
                Text(
                    detail.name,
                    Modifier.weight(1f).padding(start = 8.dp).semantics { heading() },
                    color = Color.White,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (detail.seasonsCount > 1) {
                Row(
                    Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 24.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    detail.seasonsList.forEach { choice ->
                        val on = season == choice.number
                        val pill = RoundedCornerShape(Corner.BUTTON.dp)
                        Box(
                            Modifier.heightIn(min = 48.dp).clip(pill)
                                .background(if (on) Color.White else Plate)
                                .clickable { season = choice.number }.saysItsWords()
                                .semantics { selected = on }.padding(horizontal = 14.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(words["title.season.number"].orEmpty().fill("n", number(choice.number)), color = if (on) Color.Black else Color.White)
                        }
                    }
                }
            }
            when {
                refused -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text(
                        words["say.try_again"].orEmpty(),
                        Modifier.clickable { attempt += 1 }.saysItsWords().padding(16.dp),
                        color = Color.White,
                    )
                }
                loaded == null -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator(Modifier.size(32.dp).says(words["say.loading"].orEmpty()), color = Color.White)
                }
                else -> LazyRow(
                    Modifier.fillMaxWidth(),
                    state = row,
                    contentPadding = PaddingValues(horizontal = 24.dp),
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    items(episodes, key = { it.number }) { episode ->
                        val here = season == playing.season && episode.number == playing.episode
                        val shape = RoundedCornerShape(Corner.CARD.dp)
                        Column(
                            Modifier.width(208.dp).clickable {
                                close(here)
                                if (!here) shell.swap("${Address.WATCH}$titlePath/$season/${episode.number}")
                            }.saysItsWords().semantics { selected = here },
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Box(
                                Modifier.size(208.dp, 117.dp).clip(shape).background(Plate)
                                    .then(if (here) Modifier.border(2.dp, Color.White, shape) else Modifier),
                                contentAlignment = Alignment.Center,
                            ) {
                                Art(wide(episode.imagesList, with(androidx.compose.ui.platform.LocalDensity.current) { 208.dp.roundToPx() }), Modifier.fillMaxSize(), 208.dp, 117.dp)
                                if (!here) Icon(painterResource(R.drawable.icon_play), null, Modifier.size(28.dp), tint = Color.White)
                            }
                            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                                Text("${number(episode.number)}. ${episode.name}", Modifier.weight(1f), color = Color.White,
                                    fontWeight = FontWeight.Bold, fontSize = 15.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                                if (savable) SaveArrow(shell, seen, detail, season, episode)
                            }
                            if (episode.runtimeMin > 0) {
                                Text(episodeLength(words, episode.runtimeMin), color = Muted, fontSize = 13.sp)
                            }
                            if (episode.overview.isNotBlank()) {
                                // An English story on an Arabic page keeps its own direction so punctuation stays at the end.
                                Text(
                                    episode.overview,
                                    Modifier.fillMaxWidth(),
                                    color = Muted,
                                    fontSize = 13.sp,
                                    textAlign = if (seen.rtl) TextAlign.Right else TextAlign.Left,
                                    maxLines = 3,
                                    overflow = TextOverflow.Ellipsis,
                                    style = LocalTextStyle.current.copy(textDirection = TextDirection.Content),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
