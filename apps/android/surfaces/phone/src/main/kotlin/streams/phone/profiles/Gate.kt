package streams.phone.profiles

import android.graphics.Bitmap
import androidx.activity.compose.BackHandler
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.SingletonImageLoader
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.toBitmap
import contract.v1.Hello
import contract.v1.Profile
import contract.v1.ProfileGate
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import streams.ports.ActionEnterProfile
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.PhoneBack as Back
import streams.shared.read

private const val DEFAULT_PROFILES_MAX = 5
private const val CAROUSEL_INTERVAL_MS = 3850L
private const val KEN_BURNS_ZOOM_TARGET = 1.08f

/**
 * The profile chooser screen with background art carousel, Ken Burns zoom, title logo, localized
 * gate lines, arc sheet with dynamic tint model, manage mode, and PIN flow.
 */
@Composable
fun Gate(shell: Shell, seen: Seen) {
    var manageMode by remember { mutableStateOf(false) }
    var editingProfile by remember { mutableStateOf<Profile?>(null) }
    var addingProfile by remember { mutableStateOf(false) }
    var pinProfile by remember { mutableStateOf<Profile?>(null) }
    var pickingProfile by remember { mutableStateOf<Profile?>(null) }

    val hello by produceState<Hello?>(null) {
        value = shell.read("/v1/hello", Hello::parseFrom)
    }
    val gate by produceState<ProfileGate?>(null) {
        value = shell.read("/v1/profiles/gate", ProfileGate::parseFrom)
    }

    val profilesMax = hello?.takeIf { it.hasLimits() }?.limits
        ?.takeIf { it.hasProfilesMax() }?.profilesMax ?: DEFAULT_PROFILES_MAX
    val words = seen.words

    // Carousel state
    var currentIndex by remember { mutableIntStateOf(0) }
    val zoomAnim = remember { Animatable(1.0f) }
    var tintState by remember { mutableStateOf(GateTint.Neutral) }
    val context = LocalContext.current

    val titlesCount = gate?.titlesList?.size ?: 0
    val activeTitle = if (titlesCount > 0) gate?.titlesList?.getOrNull(currentIndex % titlesCount) else null
    val gateWidthPx = with(LocalDensity.current) { androidx.compose.ui.platform.LocalConfiguration.current.screenWidthDp.dp.roundToPx() }
    val artUrl = remember(activeTitle, gateWidthPx) { gateArtUrl(activeTitle?.tile, gateWidthPx) }

    // Ken Burns zoom and Carousel timer
    LaunchedEffect(titlesCount) {
        if (titlesCount <= 0) return@LaunchedEffect
        while (isActive) {
            zoomAnim.snapTo(1.0f)
            zoomAnim.animateTo(
                targetValue = KEN_BURNS_ZOOM_TARGET,
                animationSpec = tween(durationMillis = CAROUSEL_INTERVAL_MS.toInt(), easing = LinearEasing),
            )
            if (titlesCount > 1) {
                currentIndex = (currentIndex + 1) % minOf(titlesCount, 3)
            }
        }
    }

    // Extract dynamic tint from active title art
    LaunchedEffect(artUrl) {
        if (artUrl.isNullOrEmpty()) {
            tintState = GateTint.Neutral
            return@LaunchedEffect
        }
        // Decode a small software bitmap off-main-thread for Palette sampling (Config.HARDWARE throws in getPixels()).
        val result = SingletonImageLoader.get(context).execute(
            ImageRequest.Builder(context)
                .data(artUrl)
                .size(240)
                .allowHardware(false)
                .build(),
        )
        if (result is SuccessResult) {
            val bitmap = result.image.toBitmap()
            tintState = withContext(Dispatchers.Default) { GateTint.fromBitmap(bitmap) }
        }
    }

    BackHandler(enabled = pinProfile != null || editingProfile != null || addingProfile || manageMode) {
        when {
            pinProfile != null -> pinProfile = null
            editingProfile != null -> editingProfile = null
            addingProfile -> addingProfile = false
            manageMode -> manageMode = false
        }
    }

    when {
        editingProfile != null -> {
            EditProfile(
                shell = shell,
                seen = seen,
                start = editingProfile!!,
                leave = { editingProfile = null },
            )
        }
        addingProfile -> {
            AddProfile(
                shell = shell,
                seen = seen,
                leave = { addingProfile = false },
            )
        }
        else -> {
            val configuration = LocalConfiguration.current
            val screenHeight = configuration.screenHeightDp.dp
            val screenWidth = configuration.screenWidthDp.dp
            val density = LocalDensity.current

            val headerKey = if (manageMode) "profiles.manage" else "profiles.choose.phone"
            val fallbackKey = if (manageMode) "profiles.manage" else "profiles.choose"
            val labelText = words[headerKey] ?: words[fallbackKey].orEmpty()

            val enterProfile: (Profile) -> Unit = { person ->
                pickingProfile = person
                shell.speak(person.takeIf { it.hasLanguage() }?.language)
                shell.act(ActionEnterProfile(profile = person.id))
            }

            val landscapeSplit = screenWidth >= 600.dp && screenWidth > screenHeight
            val compactTallPortrait = screenWidth < 600.dp && screenHeight >= 680.dp

            Box(Modifier.fillMaxSize().background(Back)) {
                when {
                    landscapeSplit -> {
                        val sheetHeightPx = with(density) { screenHeight.toPx() }
                        Row(Modifier.fillMaxSize()) {
                            Box(Modifier.weight(0.42f).fillMaxHeight()) {
                                GateArtArea(
                                    artUrl = artUrl,
                                    tint = tintState,
                                    zoomScale = zoomAnim.value,
                                    height = screenHeight,
                                )
                                Crossfade(
                                    targetState = activeTitle,
                                    animationSpec = tween(durationMillis = 350),
                                    label = "gateTitleCrossfade",
                                    modifier = Modifier
                                        .align(Alignment.BottomCenter)
                                        .fillMaxWidth()
                                        .navigationBarsPadding()
                                        .padding(bottom = 28.dp),
                                ) { title ->
                                    GateTitleBlock(title = title, seen = seen)
                                }
                            }
                            Box(
                                Modifier
                                    .weight(0.58f)
                                    .fillMaxHeight()
                                    .background(tintState.sheetBrush(sheetHeightPx)),
                            ) {
                                Box(Modifier.fillMaxSize().background(Color.White.copy(alpha = 0.08f)))
                                Column(
                                    Modifier
                                        .fillMaxSize()
                                        .statusBarsPadding()
                                        .navigationBarsPadding()
                                        .verticalScroll(rememberScrollState())
                                        .padding(horizontal = 24.dp, vertical = 20.dp),
                                    verticalArrangement = Arrangement.spacedBy(20.dp, Alignment.CenterVertically),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                ) {
                                    Text(
                                        text = labelText,
                                        color = Color.White.copy(alpha = 0.78f),
                                        fontSize = 15.sp,
                                        fontWeight = FontWeight.Medium,
                                        textAlign = TextAlign.Center,
                                        modifier = Modifier.fillMaxWidth(),
                                    )
                                    GateGrid(
                                        seen = seen,
                                        profiles = seen.profiles,
                                        manageMode = manageMode,
                                        profilesMax = profilesMax,
                                        onEnterManage = { manageMode = true },
                                        onExitManage = { manageMode = false },
                                        onEditProfile = { person -> editingProfile = person },
                                        onAddProfile = { addingProfile = true },
                                        onPickPin = { person -> pinProfile = person },
                                        onEnterProfile = enterProfile,
                                        editTileColor = tintState.editTileColor,
                                    )
                                }
                            }
                        }
                    }

                    !compactTallPortrait -> {
                        val isPortraitTablet = screenWidth >= 600.dp
                        val artHeight = if (isPortraitTablet) {
                            (screenHeight * 0.48f).coerceIn(280.dp, 600.dp)
                        } else {
                            (screenHeight * 0.36f).coerceIn(160.dp, 360.dp)
                        }
                        val sheetHeightPx = with(density) { (screenHeight - artHeight).coerceAtLeast(240.dp).toPx() }
                        val scaledRadius = if (isPortraitTablet) {
                            (1465f * (screenWidth.value / 411f) * (screenWidth.value / 411f)).dp
                        } else {
                            1465.dp
                        }
                        Box(Modifier.fillMaxSize()) {
                            // Extend art slightly behind the curved sheet top to avoid any horizontal seam.
                            Box(Modifier.fillMaxWidth().height(artHeight + 20.dp)) {
                                GateArtArea(
                                    artUrl = artUrl,
                                    tint = tintState,
                                    zoomScale = zoomAnim.value,
                                    height = artHeight + 20.dp,
                                )
                                Crossfade(
                                    targetState = activeTitle,
                                    animationSpec = tween(durationMillis = 350),
                                    label = "gateTitleCrossfade",
                                    modifier = Modifier
                                        .align(Alignment.BottomCenter)
                                        .fillMaxWidth()
                                        .padding(bottom = if (isPortraitTablet) 36.dp else 28.dp),
                                ) { title ->
                                    GateTitleBlock(title = title, seen = seen)
                                }
                            }
                            Box(
                                Modifier
                                    .fillMaxWidth()
                                    .height((screenHeight - artHeight).coerceAtLeast(240.dp))
                                    .offset(y = artHeight)
                                    .clip(ArcSheetShape(sagDp = 15.2.dp, radiusDp = scaledRadius))
                                    .background(tintState.sheetBrush(sheetHeightPx)),
                            ) {
                                Box(Modifier.fillMaxSize().background(Color.White.copy(alpha = 0.10f)))
                                Column(
                                    Modifier
                                        .fillMaxSize()
                                        .navigationBarsPadding()
                                        .verticalScroll(rememberScrollState())
                                        .padding(horizontal = 24.dp, vertical = if (isPortraitTablet) 40.dp else 28.dp),
                                    verticalArrangement = Arrangement.spacedBy(
                                        if (isPortraitTablet) 28.dp else 20.dp,
                                        if (isPortraitTablet) Alignment.CenterVertically else Alignment.Top,
                                    ),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                ) {
                                    Text(
                                        text = labelText,
                                        color = Color.White.copy(alpha = 0.78f),
                                        fontSize = 15.sp,
                                        fontWeight = FontWeight.Medium,
                                        textAlign = TextAlign.Center,
                                        modifier = Modifier.fillMaxWidth(),
                                    )
                                    GateGrid(
                                        seen = seen,
                                        profiles = seen.profiles,
                                        manageMode = manageMode,
                                        profilesMax = profilesMax,
                                        onEnterManage = { manageMode = true },
                                        onExitManage = { manageMode = false },
                                        onEditProfile = { person -> editingProfile = person },
                                        onAddProfile = { addingProfile = true },
                                        onPickPin = { person -> pinProfile = person },
                                        onEnterProfile = enterProfile,
                                        editTileColor = tintState.editTileColor,
                                    )
                                }
                            }
                        }
                    }

                    else -> {
                        // The first row stands where the reference has it (669.7 of 936.6), and higher on a
                        // shorter phone, so two rows and their names stay over the system's own bar.
                        val foot = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
                        val defaultRow1Top = 669.7.dp
                        val maxRow1Top = maxOf(340.dp, screenHeight - foot - 241.4.dp)
                        val row1Top = minOf(defaultRow1Top, maxRow1Top)
                        val sheetApex = row1Top + 15.9.dp
                        val blockBottom = row1Top - 65.2.dp
                        val artHeight = row1Top

                        // The strip between the art's foot and the arc is the band's colour, not the page's.
                        Box(Modifier.fillMaxSize().background(tintState.bandColor))

                        // 1. Background Art Area with Ken Burns Zoom & Fade
                        GateArtArea(
                            artUrl = artUrl,
                            tint = tintState,
                            zoomScale = zoomAnim.value,
                            height = artHeight,
                        )

                        // 2. Title Block: Logo & Gate Line
                        Crossfade(
                            targetState = activeTitle,
                            animationSpec = tween(durationMillis = 350),
                            label = "gateTitleCrossfade",
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(blockBottom),
                        ) { title ->
                            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
                                GateTitleBlock(title = title, seen = seen)
                            }
                        }

                        // 3. Arc Sheet Background
                        val sheetHeightPx = with(density) { (screenHeight - sheetApex).toPx() }
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .height(screenHeight - sheetApex)
                                .offset(y = sheetApex)
                                .clip(ArcSheetShape(sagDp = 15.2.dp, radiusDp = 1465.dp))
                                .background(tintState.sheetBrush(sheetHeightPx)),
                        ) {
                            // 10% white overlay matching spec
                            Box(Modifier.fillMaxSize().background(Color.White.copy(alpha = 0.10f)))
                        }

                        // 4. Who's watching / Manage label
                        Text(
                            text = labelText,
                            color = Color.White.copy(alpha = 0.70f),
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Normal,
                            textAlign = TextAlign.Center,
                            modifier = Modifier
                                .fillMaxWidth()
                                .offset(y = row1Top - 29.2.dp)
                                .padding(horizontal = 24.dp),
                        )

                        // 5. Profile Grid
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .offset(y = row1Top),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            GateGrid(
                                seen = seen,
                                profiles = seen.profiles,
                                manageMode = manageMode,
                                profilesMax = profilesMax,
                                onEnterManage = { manageMode = true },
                                onExitManage = { manageMode = false },
                                onEditProfile = { person -> editingProfile = person },
                                onAddProfile = { addingProfile = true },
                                onPickPin = { person -> pinProfile = person },
                                onEnterProfile = enterProfile,
                                editTileColor = tintState.editTileColor,
                            )
                        }
                    }
                }

                // 6. Pick animation overlay
                if (pickingProfile != null) {
                    PickZoom(
                        profile = pickingProfile!!,
                        server = seen.server,
                        onDone = {
                            pickingProfile = null
                        },
                    )
                }

                // 7. PIN Sheet
                if (pinProfile != null) {
                    PinSheet(
                        shell = shell,
                        seen = seen,
                        person = pinProfile!!,
                        onDismiss = { pinProfile = null },
                    )
                }
            }
        }
    }
}
