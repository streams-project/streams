package streams.phone

import streams.ports.text
import android.graphics.Matrix
import android.graphics.Paint as NativePaint
import android.graphics.Path as NativePath
import android.graphics.RectF
import android.graphics.Typeface
import androidx.compose.foundation.Canvas
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.asComposePath
import androidx.compose.ui.platform.LocalFontFamilyResolver
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import contract.v1.BadgeKind
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.Tile
import streams.shared.Accent
import streams.shared.Art
import streams.shared.BrandFont
import streams.shared.PhoneBack as Back
import streams.shared.Corner
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.decoration
import streams.shared.fill
import streams.shared.number
import streams.shared.Says
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.tall
import streams.shared.warm

/** The rows a page shows, in the server's order. */
val RowKinds = setOf(SectionKind.SECTION_KIND_ROW, SectionKind.SECTION_KIND_RANKED, SectionKind.SECTION_KIND_CONTINUE, SectionKind.SECTION_KIND_GRID)

/**
 * Tiles on the reference: 119 x 166.6 dp (5 : 7), every row the same. Measured on 2026-11-11 with
 * `uiautomator`, where row 1 reads 305 x 427 px like every row after it: "the first row is not
 * taller". This replaces the 184.6 x 369.2 dp panel the first row used to draw, which came from the
 * 2026-10-04 reading in `netflix-reference/00-design-tokens.md:86`.
 */
internal val TileWide = PhoneTokens.TILE_WIDTH
internal val TileHigh = PhoneTokens.TILE_HEIGHT

/** Between tiles, and the row's start from the screen's edge (reference: 5.9 and 12.1 dp). */
internal val TileGap = PhoneTokens.TILE_GAP
internal val RowStart = PhoneTokens.ROW_EDGE

/** The picture of a Continue Watching tile, matching the reference's standard tile height. */
private val ContinueHigh = PhoneTokens.TILE_HEIGHT

/** Pictures read ahead of the last tile on screen, as the television surface reads its next posters. */
private const val WARM_AHEAD = 6

/**
 * One row: its name over a sideways list of tiles (reference: the name 34.3 dp high, bold, 18 sp; 4 dp
 * to the tiles; 12 dp to the next row).
 * Top 10 row shows large outlined rank numerals beside each tile. Continue Watching shows progress
 * and action buttons. Row title tap opens the row as a full page grid when it has more tiles.
 *
 * The row is as deep as the page has read it, and reads further as the viewer flings: the reference's
 * standard row runs to 70 titles and this project's server holds 120, against the 15 one answer
 * carries.
 */
@Composable
fun SectionRow(
    section: Section,
    words: Map<String, String>,
    depth: Depth,
    open: (Tile) -> Unit,
    openInfo: ((Tile) -> Unit)? = null,
    onRemove: ((Tile) -> Unit)? = null,
    openGrid: ((Section) -> Unit)? = null,
    onShare: ((Tile) -> Unit)? = null,
) {
    val rawTiles = depth.tiles(section)
    var hiddenTitles by remember { mutableStateOf(setOf<String>()) }
    val tiles = rawTiles.filter { it.title.text !in hiddenTitles }
    if (tiles.isEmpty()) return

    val hasMore = openGrid != null || section.hasCursor() || rawTiles.size > 10
    var gridOpen by remember { mutableStateOf(false) }

    fun onTitleTap() {
        if (hasMore) {
            if (openGrid != null) openGrid(section) else gridOpen = true
        }
    }

    // How far the viewer has flung this row. It decides two things: when the next part of the row is
    // read, and which pictures are fetched before anything draws them.
    val row = rememberLazyListState()
    val context = LocalContext.current
    val tileBox = with(LocalDensity.current) { TileWide.roundToPx() to TileHigh.roundToPx() }
    val reached by remember(row) {
        derivedStateOf { row.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0 }
    }
    LaunchedEffect(section.id, tiles.size, reached) {
        depth.reach(section, tiles.size, reached)
        for (place in reached + 1..reached + WARM_AHEAD) {
            warm(context, tall(tiles.getOrNull(place)?.imagesList, tileBox.first), tileBox.first, tileBox.second)
        }
    }

    val startEdge = pageEdge().dp
    Column(Modifier.fillMaxWidth().padding(bottom = 12.dp)) {
        // The name opens the row as a page when there is more of it than the row shows. The chevron
        // that says so is drawn, so it is said too: on its own the merged words would be the row's
        // name and a "\u203a", which tells a reader nothing about where the control goes.
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = PhoneTokens.ROW_TITLE_HEIGHT)
                .padding(horizontal = startEdge)
                .then(
                    if (hasMore) {
                        Modifier
                            .clickable(onClick = ::onTitleTap)
                            .says(words["say.see_all"].orEmpty().fill("row", section.title.orEmpty()))
                    } else {
                        Modifier
                    },
                ),
            contentAlignment = Alignment.CenterStart,
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = section.title.orEmpty(),
                    color = Color.White,
                    fontSize = PhoneTokens.ROW_TITLE_SIZE,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = if (openGrid != null) Modifier.weight(1f) else Modifier.weight(1f, fill = false),
                )
                if (openGrid != null) {
                    Spacer(Modifier.width(8.dp))
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(PhoneTokens.ROW_SEE_ALL_GAP),
                    ) {
                        Text(
                            text = words["row.see_all"].orEmpty(),
                            color = Color.White,
                            fontSize = PhoneTokens.ROW_SEE_ALL_SIZE,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                        )
                        Icon(
                            painter = painterResource(R.drawable.icon_onward),
                            contentDescription = null,
                            modifier = Modifier.size(PhoneTokens.ROW_SEE_ALL_ICON),
                            tint = Color.White,
                        )
                    }
                } else if (hasMore) {
                    Spacer(Modifier.width(PhoneTokens.ROW_SEE_ALL_GAP))
                    Icon(
                        painter = painterResource(R.drawable.icon_onward),
                        contentDescription = null,
                        modifier = Modifier.size(PhoneTokens.ROW_SEE_ALL_ICON),
                        tint = Color.White.copy(alpha = 0.7f),
                    )
                }
            }
        }
        Spacer(Modifier.height(PhoneTokens.ROW_TITLE_GAP))
        LazyRow(
            state = row,
            contentPadding = PaddingValues(horizontal = startEdge),
            horizontalArrangement = Arrangement.spacedBy(TileGap),
        ) {
            itemsIndexed(
                tiles,
                key = { _, tile -> tile.title.text },
            ) { index, tile ->
                when (section.kind) {
                    SectionKind.SECTION_KIND_RANKED -> {
                        val rank = tile.badgesList.orEmpty().firstOrNull { it.hasRank() }?.rank ?: (index + 1)
                        RankedTileCard(
                            rank = rank,
                            tile = tile,
                            words = words,
                            open = { open(tile) },
                        )
                    }
                    SectionKind.SECTION_KIND_CONTINUE -> {
                        ContinueCard(
                            tile = tile,
                            words = words,
                            open = { open(tile) },
                            openInfo = { openInfo?.invoke(tile) ?: open(tile) },
                            onRemove = {
                                hiddenTitles = hiddenTitles + tile.title.text
                                onRemove?.invoke(tile)
                            },
                        )
                    }
                    else -> {
                        val rank = tile.badgesList.orEmpty().firstOrNull { it.hasRank() }?.rank
                        if (onShare != null) {
                            LikedTileCard(
                                tile = tile,
                                rank = rank,
                                words = words,
                                open = { open(tile) },
                                share = { onShare(tile) },
                            )
                        } else {
                            TileCard(
                                tile = tile,
                                rank = rank,
                                percent = null,
                                words = words,
                                open = { open(tile) },
                            )
                        }
                    }
                }
            }
        }
    }

    if (gridOpen) {
        FullPageGrid(
            title = section.title.orEmpty(),
            tiles = tiles,
            words = words,
            reach = { held, place -> depth.reach(section, held, place) },
            onClose = { gridOpen = false },
            open = open,
        )
    }
}

/**
 * Top 10 row item: a large outlined place beside the tile, its foot on the tile's and its end behind
 * the tile's edge (reference: 178.3 wide, the place's box 59.3). The place is the same drawing in
 * every language, 1 to 10; what the tile says of it is in the language's own digits.
 */
@Composable
internal fun RankedTileCard(
    rank: Int,
    tile: Tile,
    words: Map<String, String>,
    open: () -> Unit,
) {
    val beside = TileWide * 0.498f

    Box(
        modifier = Modifier.size(TileWide + beside, TileHigh),
        contentAlignment = Alignment.BottomStart,
    ) {
        // Decoration: the place is part of what the tile itself says.
        RankNumeral(rank, Modifier.size(beside + TileWide * 0.16f, TileHigh * 0.62f).decoration())

        // Poster Tile at end, on top of numeral. It carries the place, since the numeral does not.
        Box(modifier = Modifier.align(Alignment.BottomEnd)) {
            TileCard(
                tile = tile,
                rank = null,
                percent = null,
                words = words,
                open = open,
                says = words["say.ranked"].orEmpty().fill("rank", number(rank)).fill("title", tile.name),
            )
        }
    }
}

/**
 * The place as an outline, dark inside, in the brand's own face, drawn as wide as it needs and no
 * wider than its box: two digits are drawn closer. It ends at the side its tile stands on.
 */
@Composable
internal fun RankNumeral(rank: Int, modifier: Modifier) {
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val face by LocalFontFamilyResolver.current.resolve(BrandFont, FontWeight.ExtraBold)
    Canvas(modifier) {
        val figure = NativePath()
        val pen = NativePaint().apply { typeface = face as? Typeface; textSize = 200f }
        val text = rank.toString()
        pen.getTextPath(text, 0, text.length, 0f, 0f, figure)
        // The face builds a 4 out of parts that lie over one another; only its edge is drawn.
        figure.op(figure, NativePath.Op.UNION)
        val own = RectF().also { figure.computeBounds(it, true) }
        if (own.isEmpty) return@Canvas
        val line = 2.dp.toPx()
        val up = (size.height - line * 2) / own.height()
        val along = minOf(up, (size.width - line * 2) / own.width())
        val place = Matrix().apply {
            setTranslate(-own.left, -own.top)
            postScale(along, up)
            postTranslate(if (rtl) line else size.width - line - own.width() * along, line)
        }
        figure.transform(place)
        drawPath(figure.asComposePath(), Back)
        drawPath(figure.asComposePath(), Color.White.copy(alpha = 0.55f), style = Stroke(line, join = StrokeJoin.Round))
    }
}

/**
 * Continue Watching tile: poster with centered 40 dp play disc, then progress bar on a grey track,
 * then (i), thin vertical divider, and vertical three dots on `Plate` (matching capture 161029).
 */
@Composable
private fun ContinueCard(
    tile: Tile,
    words: Map<String, String>,
    open: () -> Unit,
    openInfo: () -> Unit,
    onRemove: () -> Unit,
) {
    var menuOpen by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(Corner.CARD.dp)
    val circleShape = RoundedCornerShape(Corner.BUTTON.dp)
    Column(
        modifier = Modifier
            .width(TileWide)
            .clip(shape)
            .background(Plate),
    ) {
        // Art with centered play circle. The bar below says how far in the viewer is, so this
        // control announces watched progress to screen readers.
        val watched = tile.takeIf { it.hasPercent() }?.percent?.coerceIn(0, 100)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(ContinueHigh)
                .clickable(onClick = open)
                .says(
                    if (watched == null) {
                        tile.name
                    } else {
                        words["say.watched"].orEmpty().fill("title", tile.name).fill("percent", number(watched))
                    },
                ),
        ) {
            Art(tall(tile.imagesList, with(LocalDensity.current) { TileWide.roundToPx() }), Modifier.fillMaxSize(), TileWide, ContinueHigh, fallbackTitle = tile.name)
            Box(
                modifier = Modifier
                    .align(Alignment.Center)
                    .size(PhoneTokens.CONTINUE_PLAY_DISC)
                    .background(Color.Black.copy(alpha = 0.55f), circleShape)
                    .border(1.5.dp, Color.White.copy(alpha = 0.9f), circleShape)
                    .decoration(),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    painter = painterResource(R.drawable.icon_play),
                    contentDescription = null,
                    modifier = Modifier.size(PhoneTokens.CONTINUE_PLAY_ICON),
                    tint = Color.White,
                )
            }
        }
        // Progress line on grey track under the poster (5 dp top/side pad, 3 dp height).
        val percent = tile.percent.coerceIn(0, 100)
        Box(
            Modifier
                .fillMaxWidth()
                .padding(
                    top = PhoneTokens.CONTINUE_PROGRESS_PAD_TOP,
                    start = PhoneTokens.CONTINUE_PROGRESS_PAD_X,
                    end = PhoneTokens.CONTINUE_PROGRESS_PAD_X,
                )
                .height(PhoneTokens.CONTINUE_PROGRESS_HEIGHT)
                .clip(circleShape)
                .background(Color.White.copy(alpha = 0.35f)),
        ) {
            Box(
                Modifier
                    .fillMaxWidth(percent / 100f)
                    .fillMaxHeight()
                    .background(Accent),
            )
        }
        // Control strip under the progress line: (i) | thin divider | vertical three dots.
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(PhoneTokens.CONTINUE_FOOT_HEIGHT)
                .background(Plate),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight()
                    .clickable(onClick = openInfo)
                    .says(words["common.more_info"].orEmpty()),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    painter = painterResource(R.drawable.icon_info),
                    contentDescription = null,
                    modifier = Modifier.size(PhoneTokens.CONTINUE_ICON_INFO),
                    tint = Color.White,
                )
            }
            Box(
                modifier = Modifier
                    .size(PhoneTokens.CONTINUE_DIVIDER_WIDTH, PhoneTokens.CONTINUE_DIVIDER_HEIGHT)
                    .background(Color.White.copy(alpha = 0.20f)),
            )
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight()
                    .clickable { menuOpen = true }
                    .says(words["say.more_options"].orEmpty()),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    painter = painterResource(R.drawable.icon_more),
                    contentDescription = null,
                    modifier = Modifier.size(PhoneTokens.CONTINUE_ICON_MORE),
                    tint = Color.White,
                )
                DropdownMenu(
                    expanded = menuOpen,
                    onDismissRequest = { menuOpen = false },
                ) {
                    DropdownMenuItem(
                        text = {
                            Text(
                                words["row.continue.remove"] ?: "Remove from row",
                                fontSize = 14.sp,
                                color = Color.White,
                            )
                        },
                        onClick = {
                            menuOpen = false
                            onRemove()
                        },
                    )
                }
            }
        }
    }
}

/** Liked tile with Share foot (capture 161208). */
@Composable
private fun LikedTileCard(
    tile: Tile,
    rank: Int?,
    words: Map<String, String>,
    open: () -> Unit,
    share: () -> Unit,
) {
    val shape = RoundedCornerShape(Corner.CARD.dp)
    val shareWord = words["title.share"].orEmpty()
    Column(
        modifier = Modifier
            .width(TileWide)
            .clip(shape)
            .background(Plate),
    ) {
        TileCard(
            tile = tile,
            rank = rank,
            percent = null,
            words = words,
            open = open,
            square = true,
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(PhoneTokens.LIKED_SHARE_HEIGHT)
                .clickable(onClick = share)
                .says(Says.sayBoth(shareWord, tile.name)),
            horizontalArrangement = Arrangement.spacedBy(PhoneTokens.LIKED_SHARE_GAP, Alignment.CenterHorizontally),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painter = painterResource(R.drawable.icon_share),
                contentDescription = null,
                modifier = Modifier.size(PhoneTokens.LIKED_SHARE_ICON),
                tint = Color.White,
            )
            Text(
                text = shareWord,
                color = Color.White,
                fontSize = PhoneTokens.LIKED_SHARE_TEXT_SIZE,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/**
 * One tile: the title's picture at 119 x 166.6 dp, rounded by the brand (reference about 6 dp).
 *
 * There was a second shape here, a 184.6 x 369.2 dp panel for the first row carrying a "TOP 10"
 * corner badge and a caption chip reading "New Episode" or "Watch Now". The 2026-11-11 reading of
 * the reference has no tall first row and no text on a tile at all, so both are gone.
 */
@Composable
internal fun TileCard(
    tile: Tile,
    rank: Int?,
    percent: Int?,
    words: Map<String, String>,
    open: () -> Unit,
    says: String = tile.name,
    square: Boolean = false,
) {
    val shape = RoundedCornerShape(if (square) 0.dp else Corner.CARD.dp)
    // A tile draws a picture and sometimes a badge over it, and no words of its own. The title's
    // name is the tile: it is the one thing a reader has to hear, and it comes from the answer, so
    // it needs no key. The badges are drawn inside this merged node and are read after it.
    Box(
        Modifier.size(TileWide, TileHigh).clip(shape).background(Raised)
            .clickable(onClick = open).says(says),
    ) {
        Art(tall(tile.imagesList, with(LocalDensity.current) { TileWide.roundToPx() }), Modifier.fillMaxSize(), TileWide, TileHigh, fallbackTitle = tile.name)

        if (rank != null) {
            val dir = if (LocalLayoutDirection.current == LayoutDirection.Rtl) TextDirection.Rtl else TextDirection.Ltr
            Text(
                words["badge.ranked"].orEmpty().fill("rank", rank),
                Modifier
                    .padding(6.dp)
                    .background(Accent, RoundedCornerShape((Corner.CHIP / 2).dp))
                    .padding(horizontal = 6.dp, vertical = 2.dp),
                color = Color.White,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                style = LocalTextStyle.current.copy(textDirection = dir),
            )
        }
        if (tile.badgesList.orEmpty().any { it.kind == BadgeKind.BADGE_KIND_NEW }) {
            val newWord = words["badge.new"].orEmpty()
            if (newWord.isNotEmpty()) {
                Box(
                    Modifier
                        .align(Alignment.BottomCenter)
                        .height(18.dp)
                        .background(Accent, RoundedCornerShape(topStart = 4.dp, topEnd = 4.dp))
                        .padding(horizontal = 8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        newWord,
                        color = Color.White,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                    )
                }
            }
        }
        if (percent != null) {
            Box(
                Modifier
                    .align(Alignment.BottomStart)
                    .fillMaxWidth()
                    .height(3.dp)
                    .background(Color.White.copy(alpha = 0.3f)),
            ) {
                Box(Modifier.fillMaxWidth(percent.coerceIn(0, 100) / 100f).height(3.dp).background(Accent))
            }
        }
    }
}

/**
 * Full-page grid opened when row title is tapped. It reads the rest of the row as the viewer
 * scrolls, through the same cursor the row itself uses, so the grid reaches the whole row and not
 * only the part the page arrived with.
 */
@Composable
private fun FullPageGrid(
    title: String,
    tiles: List<Tile>,
    words: Map<String, String>,
    reach: (held: Int, place: Int) -> Unit,
    onClose: () -> Unit,
    open: (Tile) -> Unit,
) {
    Dialog(
        onDismissRequest = onClose,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        BackHandler(onBack = onClose)
        val layoutDir = LocalLayoutDirection.current
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(Back)
                .statusBarsPadding(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp)
                    .padding(horizontal = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(
                    modifier = Modifier
                        .size(48.dp, 48.dp)
                        .clickable(onClick = onClose)
                        .saysItsWords(),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painter = painterResource(R.drawable.icon_back),
                        contentDescription = words["common.back"],
                        // icon_back.xml sets android:autoMirrored="true", so Compose mirrors it in RTL.
                        // Keeping line numbers stable for Sizes.ets citations.
                        modifier = Modifier.size(24.dp),
                        tint = Color.White,
                    )
                }
                Spacer(Modifier.width(8.dp))
                Text(
                    text = title,
                    color = Color.White,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
            }
            val grid = rememberLazyGridState()
            val reached by remember(grid) {
                derivedStateOf { grid.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0 }
            }
            LaunchedEffect(tiles.size, reached) { reach(tiles.size, reached) }
            LazyVerticalGrid(
                columns = GridCells.Fixed(searchColumns()),
                state = grid,
                contentPadding = PaddingValues(horizontal = pageEdge().dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(TileGap),
                verticalArrangement = Arrangement.spacedBy(TileGap),
                modifier = Modifier.fillMaxSize(),
            ) {
                items(tiles, key = { it.title.text }) { tile ->
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(TileHigh)
                            .clip(RoundedCornerShape(Corner.CARD.dp))
                            .background(Raised)
                            .clickable {
                                onClose()
                                open(tile)
                            }
                            .says(tile.name),
                    ) {
                        Art(tall(tile.imagesList, with(LocalDensity.current) { TileWide.roundToPx() }), Modifier.fillMaxSize(), TileWide, TileHigh, fallbackTitle = tile.name)
                    }
                }
            }
        }
    }
}
