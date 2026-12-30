package streams.phone

import android.content.Context
import android.graphics.Bitmap
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import coil3.request.ImageRequest
import coil3.request.allowHardware
import coil3.size.Precision
import coil3.toBitmap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import contract.v1.Image
import contract.v1.ImageRole
import contract.v1.Tile
import streams.shared.Accent
import streams.shared.Art
import streams.shared.Corner
import streams.shared.R
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.isSeries
import streams.shared.tall

/** The card's shape on the reference: 0.712 wide for every 1 high, 19.9 dp in from each side. */
private const val CARD_RATIO = PhoneTokens.BILLBOARD_RATIO
val CARD_SIDE: Int = PhoneTokens.BILLBOARD_SIDE.value.toInt()

/**
 * How much of the screen's height the card takes. On the reference phone the card is
 * 381.7 x 536.2 dp on a 936.6 dp screen, which is 536.2 / 936.6 = 0.572, and that is what leaves
 * the billboard and exactly one row on the first screen
 * (`netflix-reference/phone/00-netflix-phone-measurements.md:111`).
 *
 * A phone reaches this share by filling its width; a wide screen does not. Measured on a
 * 1280 x 800 dp tablet on 2026-11-11, filling the width makes the card 1240 x 1742 dp -- 218
 * percent of the screen, with the first row's name two and a fifth screens down
 * (`netflix-reference/tablet/00-tablet-surface-measurements.md`, section 3). So on compact portrait
 * phones the card keeps this exact ratio and share, while wide/landscape screens switch to a
 * widescreen cinematic banner (when 16:9 backdrop/still art is available) or a proportioned split
 * hero card that preserves native portrait artwork at [CARD_RATIO] without stretching.
 *
 * The share is the phone's. No Netflix tablet has been measured by this project, and this is the
 * one number here that is carried across rather than read off the reference.
 */
private const val CARD_SHARE = PhoneTokens.BILLBOARD_SHARE

/** The tag line's grey, as the reference's. */
private val TagInk = Color(0xFFD4D4D1)

/** The My List button's fill over the tinted page, as the reference's. */
private val SecondFill = Color(0xFF3A3F47).copy(alpha = 0.9f)

/**
 * The dark at the foot of the tall card, which the name, the tags and the buttons stand on. Eased in
 * over several stops so no edge shows where it starts, and already past half where a one line name
 * begins (0.71 of the height), so white words read over a bright sky without a box behind them.
 */
private val Fade = Brush.verticalGradient(
    0.36f to Color.Transparent,
    0.48f to Color.Black.copy(alpha = 0.09f),
    0.58f to Color.Black.copy(alpha = 0.28f),
    0.69f to Color.Black.copy(alpha = 0.56f),
    0.80f to Color.Black.copy(alpha = 0.77f),
    0.90f to Color.Black.copy(alpha = 0.88f),
    1f to Color.Black.copy(alpha = 0.92f),
)
private val WideBottomFade = Brush.verticalGradient(0.25f to Color.Transparent, 1f to Color.Black.copy(alpha = 0.86f))
private val SplitSurface = Brush.verticalGradient(0f to Color(0xFF1D2436), 1f to Color(0xFF11141E))

private fun landscapeArt(images: List<Image>?, widthPx: Int = 0): String? =
    streams.shared.findArt(images, ImageRole.IMAGE_ROLE_BACKDROP, widthPx)
        ?: streams.shared.findArt(images, ImageRole.IMAGE_ROLE_STILL, widthPx)

private fun portraitArt(images: List<Image>?, widthPx: Int = 0): String? =
    streams.shared.findArt(images, ImageRole.IMAGE_ROLE_POSTER, widthPx)

/**
 * The billboard:
 * - On compact portrait phones, a tall card of the title's portrait art at [CARD_RATIO] with
 *   centered logo, tags, and two 48 dp buttons.
 * - On medium/expanded tablets, foldables, and landscape viewports, a proportional widescreen
 *   cinematic hero using 16:9 backdrop/still artwork when available, or a split hero card that
 *   frames portrait-only artwork at its native [CARD_RATIO] without arbitrary stretching or empty
 *   side gutters.
 * `tint` receives the artwork's main colour for the page backdrop behind the header.
 */
@Composable
fun Billboard(
    tile: Tile,
    words: Map<String, String>,
    saved: Boolean,
    play: () -> Unit,
    list: () -> Unit,
    open: () -> Unit,
    tint: (Color) -> Unit,
    overview: String? = null,
) {
    val context = LocalContext.current
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()
    val cfg = LocalConfiguration.current
    val layoutDirection = LocalLayoutDirection.current
    val shape = RoundedCornerShape(Corner.PANEL.dp)
    val useWideHero = widthClass() != WidthClass.COMPACT || cfg.screenWidthDp > cfg.screenHeightDp
    val horizontalPad = if (useWideHero) pageEdge().dp else CARD_SIDE.dp

    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = horizontalPad)) {
        val filled = maxWidth
        val compactHigh = minOf(filled / CARD_RATIO, cfg.screenHeightDp.coerceAtLeast(360).dp * CARD_SHARE)
        val compactWide = minOf(filled, compactHigh * CARD_RATIO)
        val wideCardWide = minOf(filled, 1160.dp)
        val wideTargetHigh = minOf(wideCardWide * 9f / 16f, (cfg.screenHeightDp * 0.50f).dp)
            .coerceIn(200.dp, 440.dp)
        val posterHigh = (cfg.screenHeightDp * 0.40f).dp.coerceIn(176.dp, 320.dp)
        val wideUrl = landscapeArt(tile.imagesList, with(density) { wideCardWide.roundToPx() })
        val posterUrl = portraitArt(tile.imagesList, with(density) { (posterHigh * CARD_RATIO).roundToPx() })
        val compactPicture = tall(tile.imagesList, with(density) { compactWide.roundToPx() })
        val activeArtUrl = when {
            !useWideHero -> compactPicture
            wideUrl != null -> wideUrl
            else -> posterUrl
        }
        val latestArtUrl by rememberUpdatedState(activeArtUrl)
        val latestTint by rememberUpdatedState(tint)
        val logo = tile.imagesList.firstOrNull { it.role == ImageRole.IMAGE_ROLE_LOGO }?.url?.takeIf { it.isNotBlank() }
        var logoFailed by remember(logo) { mutableStateOf(false) }

        val cardModifier = when {
            !useWideHero -> {
                // The whole screen, as the share was measured: the bar floats over the page and
                // takes no height from it.
                Modifier.align(Alignment.TopCenter).width(compactWide).height(compactHigh)
            }
            wideUrl != null -> {
                Modifier.align(Alignment.TopCenter).width(wideCardWide).height(wideTargetHigh)
            }
            else -> {
                Modifier.align(Alignment.TopCenter).width(wideCardWide)
            }
        }

        Box(
            cardModifier
                .clip(shape)
                .border(1.dp, Color.White.copy(alpha = 0.24f), shape)
                .background(if (useWideHero && wideUrl == null) SplitSurface else Brush.verticalGradient(listOf(Color(0xFF1A2236), Color(0xFF11131B))))
                .clickable(onClick = open)
                // The card is one control that opens the title. Its picture, its logo and its tag
                // line carry the same name between them, so the name is said once, here, and the
                // two buttons inside it are reached separately with their own words.
                .says(tile.name),
        ) {
            when {
                !useWideHero -> {
                    val picture = compactPicture
                    var artLoaded by remember(picture) { mutableStateOf(false) }
                    if (picture != null) {
                        val widePx = with(density) { compactWide.roundToPx() }
                        val highPx = with(density) { compactHigh.roundToPx() }
                        val request = remember(context, picture, widePx, highPx) {
                            billboardArtRequest(context, picture, widePx, highPx)
                        }
                        AsyncImage(
                            request,
                            null,
                            Modifier.fillMaxSize(),
                            contentScale = ContentScale.Crop,
                            onSuccess = { state ->
                                artLoaded = true
                                val cached = cachedHeroColor(picture)
                                if (cached != null) {
                                    if (latestArtUrl == picture) latestTint(cached)
                                } else {
                                    val bitmap = state.result.image.toBitmap()
                                    scope.launch {
                                        applyHeroColorIfCurrent(
                                            url = picture,
                                            bitmap = bitmap,
                                            currentUrl = { latestArtUrl },
                                            tint = { latestTint(it) },
                                        )
                                    }
                                }
                            },
                            onError = { artLoaded = false },
                        )
                    }
                    if (!artLoaded) {
                        Box(
                            Modifier
                                .align(Alignment.TopStart)
                                .padding(20.dp)
                                .width(32.dp)
                                .height(4.dp)
                                .background(Accent.copy(alpha = 0.85f), RoundedCornerShape(Corner.BUTTON.dp)),
                        )
                    }
                    Box(Modifier.fillMaxSize().background(Fade))
                    Column(
                        Modifier.align(Alignment.BottomCenter).fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 14.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        if (logo != null && !logoFailed) {
                            AsyncImage(
                                logo,
                                null,
                                Modifier.sizeIn(maxWidth = filled * 0.7f, maxHeight = 108.dp),
                                contentScale = ContentScale.Fit,
                                onError = { logoFailed = true },
                            )
                        } else {
                            Text(
                                tile.name,
                                color = Color.White,
                                fontSize = 34.sp,
                                fontWeight = FontWeight.ExtraBold,
                                textAlign = TextAlign.Center,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Spacer(Modifier.height(PhoneTokens.BILLBOARD_LOGO_GAP))
                        Tags(tile, words, TextAlign.Center)
                        Spacer(Modifier.height(PhoneTokens.BILLBOARD_TAGS_GAP))
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(PhoneTokens.BILLBOARD_BUTTON_GAP)) {
                            Wide(words["common.play"].orEmpty(), R.drawable.icon_play, Color.White, Color.Black, play, Modifier.weight(1f))
                            Wide(
                                words["list.add"].orEmpty(),
                                if (saved) R.drawable.icon_check else R.drawable.icon_plus,
                                SecondFill,
                                Color.White,
                                list,
                                Modifier.weight(1f),
                            )
                        }
                    }
                }

                wideUrl != null -> {
                    val shortHeight = cfg.screenHeightDp < 500
                    val widePx = with(density) { wideCardWide.roundToPx() }
                    val highPx = with(density) { wideTargetHigh.roundToPx() }
                    val request = remember(context, wideUrl, widePx, highPx) {
                        billboardArtRequest(context, wideUrl, widePx, highPx)
                    }
                    AsyncImage(
                        request,
                        null,
                        Modifier.fillMaxSize(),
                        contentScale = ContentScale.Crop,
                        onSuccess = { state ->
                            val cached = cachedHeroColor(wideUrl)
                            if (cached != null) {
                                if (latestArtUrl == wideUrl) latestTint(cached)
                            } else {
                                val bitmap = state.result.image.toBitmap()
                                scope.launch {
                                    applyHeroColorIfCurrent(
                                        url = wideUrl,
                                        bitmap = bitmap,
                                        currentUrl = { latestArtUrl },
                                        tint = { latestTint(it) },
                                    )
                                }
                            }
                        },
                    )
                    val sideStops = if (layoutDirection == LayoutDirection.Rtl) {
                        arrayOf(0f to Color.Transparent, 0.45f to Color.Black.copy(alpha = 0.35f), 1f to Color.Black.copy(alpha = 0.82f))
                    } else {
                        arrayOf(0f to Color.Black.copy(alpha = 0.82f), 0.55f to Color.Black.copy(alpha = 0.35f), 1f to Color.Transparent)
                    }
                    Box(Modifier.fillMaxSize().background(Brush.horizontalGradient(*sideStops)))
                    Box(Modifier.fillMaxSize().background(WideBottomFade))
                    Column(
                        Modifier
                            .align(Alignment.BottomStart)
                            .widthIn(max = 520.dp)
                            .padding(
                                horizontal = if (shortHeight) 20.dp else 28.dp,
                                vertical = if (shortHeight) 16.dp else 22.dp,
                            ),
                        horizontalAlignment = Alignment.Start,
                    ) {
                        if (logo != null && !logoFailed) {
                            AsyncImage(
                                logo,
                                null,
                                Modifier.sizeIn(maxWidth = 320.dp, maxHeight = if (shortHeight) 56.dp else 92.dp),
                                alignment = Alignment.CenterStart,
                                contentScale = ContentScale.Fit,
                                onError = { logoFailed = true },
                            )
                        } else {
                            Text(
                                tile.name,
                                color = Color.White,
                                fontSize = if (shortHeight) 26.sp else 36.sp,
                                fontWeight = FontWeight.ExtraBold,
                                textAlign = TextAlign.Start,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Spacer(Modifier.height(if (shortHeight) 8.dp else 12.dp))
                        Tags(tile, words, TextAlign.Start)
                        if (!shortHeight && cfg.screenHeightDp >= 600 && !overview.isNullOrBlank()) {
                            Spacer(Modifier.height(10.dp))
                            Text(
                                text = overview,
                                color = Color.White.copy(alpha = 0.88f),
                                fontSize = 14.sp,
                                lineHeight = 20.sp,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        Spacer(Modifier.height(if (shortHeight) 12.dp else 16.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            Wide(
                                words["common.play"].orEmpty(),
                                R.drawable.icon_play,
                                Color.White,
                                Color.Black,
                                play,
                                Modifier.widthIn(min = 148.dp, max = 200.dp),
                            )
                            Wide(
                                words["list.add"].orEmpty(),
                                if (saved) R.drawable.icon_check else R.drawable.icon_plus,
                                SecondFill,
                                Color.White,
                                list,
                                Modifier.widthIn(min = 148.dp, max = 200.dp),
                            )
                        }
                    }
                }

                else -> {
                    // Portrait-only or absent artwork on a wide/landscape viewport: keep portrait art
                    // at its native CARD_RATIO beside a balanced editorial title/actions pane.
                    val shortHeight = cfg.screenHeightDp < 500
                    val posterHigh = (cfg.screenHeightDp * 0.40f).dp.coerceIn(176.dp, 320.dp)
                    val posterWide = posterHigh * CARD_RATIO
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .padding(
                                horizontal = if (shortHeight) 20.dp else 28.dp,
                                vertical = if (shortHeight) 16.dp else 22.dp,
                            ),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(24.dp),
                    ) {
                        Column(
                            Modifier.weight(1f),
                            horizontalAlignment = Alignment.Start,
                            verticalArrangement = Arrangement.Center,
                        ) {
                            Box(
                                Modifier
                                    .width(32.dp)
                                    .height(4.dp)
                                    .background(Accent.copy(alpha = 0.9f), RoundedCornerShape(Corner.BUTTON.dp)),
                            )
                            Spacer(Modifier.height(12.dp))
                            if (logo != null && !logoFailed) {
                                AsyncImage(
                                    logo,
                                    null,
                                    Modifier.sizeIn(maxWidth = 320.dp, maxHeight = if (shortHeight) 56.dp else 88.dp),
                                    alignment = Alignment.CenterStart,
                                    contentScale = ContentScale.Fit,
                                    onError = { logoFailed = true },
                                )
                            } else {
                                Text(
                                    tile.name,
                                    color = Color.White,
                                    fontSize = if (shortHeight) 26.sp else 36.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                    textAlign = TextAlign.Start,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Spacer(Modifier.height(if (shortHeight) 8.dp else 12.dp))
                            Tags(tile, words, TextAlign.Start)
                            if (!shortHeight && cfg.screenHeightDp >= 600 && !overview.isNullOrBlank()) {
                                Spacer(Modifier.height(10.dp))
                                Text(
                                    text = overview,
                                    color = Color.White.copy(alpha = 0.88f),
                                    fontSize = 14.sp,
                                    lineHeight = 20.sp,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Spacer(Modifier.height(if (shortHeight) 14.dp else 18.dp))
                            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                Wide(
                                    words["common.play"].orEmpty(),
                                    R.drawable.icon_play,
                                    Color.White,
                                    Color.Black,
                                    play,
                                    Modifier.widthIn(min = 136.dp, max = 200.dp),
                                )
                                Wide(
                                    words["list.add"].orEmpty(),
                                    if (saved) R.drawable.icon_check else R.drawable.icon_plus,
                                    SecondFill,
                                    Color.White,
                                    list,
                                    Modifier.widthIn(min = 136.dp, max = 200.dp),
                                )
                            }
                        }

                        val posterShape = RoundedCornerShape(Corner.CARD.dp)
                        Box(
                            Modifier
                                .size(posterWide, posterHigh)
                                .clip(posterShape)
                                .border(1.dp, Color.White.copy(alpha = 0.16f), posterShape)
                                .background(Color(0xFF141824)),
                        ) {
                            if (posterUrl != null) {
                                var posterFailed by remember(posterUrl) { mutableStateOf(false) }
                                if (!posterFailed) {
                                    val widePx = with(density) { posterWide.roundToPx() }
                                    val highPx = with(density) { posterHigh.roundToPx() }
                                    val request = remember(context, posterUrl, widePx, highPx) {
                                        billboardArtRequest(context, posterUrl, widePx, highPx)
                                    }
                                    AsyncImage(
                                        request,
                                        null,
                                        Modifier.fillMaxSize(),
                                        contentScale = ContentScale.Crop,
                                        onSuccess = { state ->
                                            val cached = cachedHeroColor(posterUrl)
                                            if (cached != null) {
                                                if (latestArtUrl == posterUrl) latestTint(cached)
                                            } else {
                                                val bitmap = state.result.image.toBitmap()
                                                scope.launch {
                                                    applyHeroColorIfCurrent(
                                                        url = posterUrl,
                                                        bitmap = bitmap,
                                                        currentUrl = { latestArtUrl },
                                                        tint = { latestTint(it) },
                                                    )
                                                }
                                            }
                                        },
                                        onError = { posterFailed = true },
                                    )
                                } else {
                                    Art(null, Modifier.fillMaxSize(), posterWide, posterHigh, fallbackTitle = tile.name, fallbackTextSize = 16.sp)
                                }
                            } else {
                                Art(null, Modifier.fillMaxSize(), posterWide, posterHigh, fallbackTitle = tile.name, fallbackTextSize = 16.sp)
                            }
                        }
                    }
                }
            }
        }
    }
}

/** The line of tags: the title's kind in bold, then its tags, each apart by a dot (no age ticket on Home). */
@Composable
private fun Tags(tile: Tile, words: Map<String, String>, textAlign: TextAlign = TextAlign.Center) {
    val kind = words[if (tile.isSeries()) "title.kind.series" else "title.kind.film"].orEmpty()
    Row(
        (if (textAlign == TextAlign.Center) Modifier.padding(horizontal = 8.dp) else Modifier).heightIn(min = 21.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            buildAnnotatedString {
                withStyle(SpanStyle(fontWeight = FontWeight.Bold, color = Color.White)) { append(kind) }
                tile.tagsList.orEmpty().take(4).forEach { append("  •  "); append(it) }
            },
            modifier = Modifier.weight(1f, fill = false),
            color = TagInk,
            fontSize = PhoneTokens.BILLBOARD_TAGS_SIZE,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = textAlign,
        )
    }
}

/** One of the billboard's two buttons: 48 dp high, cornered by brand.json `button_radius`. */
@Composable
private fun Wide(word: String, icon: Int, fill: Color, ink: Color, go: () -> Unit, modifier: Modifier) {
    Row(
        modifier
            .height(PhoneTokens.BILLBOARD_BUTTON_HEIGHT)
            .clip(RoundedCornerShape(Corner.BUTTON.dp))
            .background(fill)
            .clickable(onClick = go)
            // The word is drawn in the button, so the button gathers it rather than being given a
            // second copy from a key of its own.
            .saysItsWords()
            .padding(horizontal = 8.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(painterResource(icon), null, Modifier.size(PhoneTokens.BILLBOARD_BUTTON_ICON), tint = ink)
        Spacer(Modifier.width(PhoneTokens.BILLBOARD_BUTTON_ICON_GAP))
        Text(
            word,
            color = ink,
            fontSize = PhoneTokens.BILLBOARD_BUTTON_TEXT_SIZE,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

private const val HERO_TINT_CACHE_MAX = 32
private val heroTintLock = Any()
private val heroTintCache = object : LinkedHashMap<String, Color>(HERO_TINT_CACHE_MAX, 0.75f, true) {
    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Color>?): Boolean =
        size > HERO_TINT_CACHE_MAX
}

internal fun cachedHeroColor(url: String): Color? = synchronized(heroTintLock) { heroTintCache[url] }

internal fun clearHeroColorCache() {
    synchronized(heroTintLock) { heroTintCache.clear() }
}

/**
 * Requests billboard artwork decoded to the rendered box size with [Precision.INEXACT] instead of
 * decoding full-resolution source images into software bitmaps.
 */
internal fun billboardArtRequest(context: Context, url: String, widePx: Int, highPx: Int): ImageRequest =
    ImageRequest.Builder(context)
        .data(url)
        .size(widePx.coerceAtLeast(1), highPx.coerceAtLeast(1))
        .precision(Precision.INEXACT)
        .allowHardware(false)
        .build()

/** Extracts dominant hero colour off the UI thread and caches it per URL. */
internal suspend fun extractHeroColorOffMain(
    url: String,
    bitmap: Bitmap,
    onThread: ((String) -> Unit)? = null,
): Color {
    cachedHeroColor(url)?.let { return it }
    val color = withContext(Dispatchers.Default) {
        onThread?.invoke(Thread.currentThread().name)
        pickHeroColor(bitmap)
    }
    synchronized(heroTintLock) { heroTintCache[url] = color }
    return color
}

/**
 * Extracts hero tint off the UI thread and delivers it only if [currentUrl] still matches [url]
 * when extraction finishes, so a slow extraction for an earlier title never overwrites the current
 * title's tint.
 */
internal suspend fun applyHeroColorIfCurrent(
    url: String,
    bitmap: Bitmap,
    currentUrl: () -> String?,
    tint: (Color) -> Unit,
    extract: suspend (String, Bitmap) -> Color = { u, b -> extractHeroColorOffMain(u, b) },
): Boolean {
    val color = extract(url, bitmap)
    if (currentUrl() != url) return false
    tint(color)
    return true
}
