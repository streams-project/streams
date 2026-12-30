package streams.phone.mine

import android.content.Intent
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.Address
import contract.v1.Profile
import contract.v1.Section
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import streams.ports.ActionCommand
import streams.ports.ActionEnterProfile
import streams.ports.ActionSignOut
import streams.ports.CommandHide
import streams.ports.text
import streams.phone.BottomBar
import streams.phone.HeaderAction
import streams.phone.NavigationRailBar
import streams.phone.PhoneTokens
import streams.phone.RowKinds
import streams.phone.SectionRow
import streams.phone.TOP_BAR
import streams.phone.WaitingRows
import streams.phone.bellWords
import streams.phone.downloads.saved
import streams.phone.pageEdge
import streams.phone.pageStamp
import streams.phone.phoneBottomBar
import streams.phone.profiles.AddProfile
import streams.phone.profiles.EditProfile
import streams.phone.profiles.PinSheet
import streams.phone.settings.SettingsPage
import streams.phone.settings.SettingsScreen
import streams.phone.rememberDepth
import streams.phone.rememberPage
import streams.phone.useNavigationRail
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Accent
import streams.shared.PhoneBack as Back
import streams.shared.Corner
import streams.shared.Face
import streams.shared.Join
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.SheetPlate
import streams.shared.decoration
import streams.shared.fill
import streams.shared.number
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.titleAddress

private val MineFootFade = Brush.verticalGradient(
    0f to Color.Transparent,
    0.35f to Back.copy(alpha = 0.35f),
    0.75f to Back.copy(alpha = 0.88f),
    1f to Back,
)

private data class ShelfSpec(
    val id: String,
    val titleKey: String,
    val art: ShelfArt,
    val browseAction: Boolean = false,
)

private val EmptyShelves = listOf(
    ShelfSpec(id = "continue", titleKey = "row.continue_watching", art = ShelfArt.CLOCK),
    ShelfSpec(id = "my-list", titleKey = "row.my_list", art = ShelfArt.CHEST, browseAction = true),
    ShelfSpec(id = "liked", titleKey = "row.liked", art = ShelfArt.THUMBS_UP),
)

/**
 * Personal entertainment library (`nav.mine`, `Address.MINE`): renders the actual personal
 * sections returned by the server (`Continue Watching`, `My List`, `Series & Films You've Liked`,
 * plus compact horizontal brand-blue vector empty states when a shelf has no titles yet), a
 * Downloads shortcut card, Notifications access, floating `BottomBar` over `MineFootFade` (or
 * start-edge `NavigationRailBar` on landscape/tablet), and a Netflix-style Profile Sheet with
 * centered active avatar hero, inline profile-management toggle, and sleek card rows.
 */
@Composable
fun MineScreen(
    shell: Shell,
    seen: Seen,
    openDownloads: (() -> Unit)? = null,
) {
    val words = seen.words
    fun word(key: String) = words[key]?.takeIf { it.isNotBlank() }
        ?: seen.offlineWords[key].orEmpty()

    val signedIn = seen.profiles.isNotEmpty()
    val person = seen.profiles.firstOrNull { it.id == seen.active } ?: seen.profiles.firstOrNull()
    val isKids = person?.kids == true
    val edge = pageEdge().dp
    val context = LocalContext.current
    val density = LocalDensity.current

    var profileSheetOpen by remember { mutableStateOf(false) }
    var sheetManageMode by remember { mutableStateOf(false) }
    var editingProfile by remember { mutableStateOf<Profile?>(null) }
    var addingProfile by remember { mutableStateOf(false) }
    var accountOpen by remember { mutableStateOf(false) }
    var pinProfile by remember { mutableStateOf<Profile?>(null) }
    var askSignOut by remember { mutableStateOf(false) }
    val savedDownloadCount = seen.saved().size
    var footHigh by remember { mutableStateOf(0.dp) }

    val list = rememberLazyListState()
    val stamp = pageStamp("mine:${seen.active.orEmpty()}", seen.screen)
    val sections = rememberPage(shell, seen.screen, stamp, list)
    val depth = rememberDepth(shell, stamp)
    val hasMineScreen = seen.screen?.takeIf { it.hasName() }?.name?.text == "mine"
    val serverRows = remember(sections, hasMineScreen) {
        if (hasMineScreen) {
            sections.filter { it.kind in RowKinds && it.tilesList.isNotEmpty() }
        } else {
            emptyList()
        }
    }

    fun closeProfileSheet() {
        profileSheetOpen = false
        sheetManageMode = false
    }

    BackHandler(enabled = accountOpen || addingProfile || editingProfile != null || pinProfile != null || askSignOut || profileSheetOpen) {
        when {
            askSignOut -> askSignOut = false
            pinProfile != null -> pinProfile = null
            accountOpen -> accountOpen = false
            addingProfile -> addingProfile = false
            editingProfile != null -> editingProfile = null
            sheetManageMode -> sheetManageMode = false
            profileSheetOpen -> closeProfileSheet()
        }
    }

    // Inline Account screen opened from the Profile Sheet Account row (capture 161809).
    if (accountOpen) {
        SettingsScreen(
            shell = shell,
            seen = seen,
            initialPage = SettingsPage.ACCOUNT,
            onClose = { accountOpen = false },
        )
        return
    }

    if (addingProfile) {
        AddProfile(
            shell = shell,
            seen = seen,
            leave = { addingProfile = false },
        )
        return
    }

    // Inline Edit Profile opened from the Profile Sheet pencil button (non-Kids).
    val editTarget = editingProfile
    if (editTarget != null) {
        EditProfile(
            shell = shell,
            seen = seen,
            start = editTarget,
            leave = { editingProfile = null },
        )
        return
    }

    val pageLabel = seen.nav.firstOrNull { it.screen.text == "mine" }?.label?.takeIf { it.isNotBlank() }
        ?: word("nav.mine").ifBlank { seen.brand }
    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    val buttonShape = RoundedCornerShape(Corner.BUTTON.dp)
    val rail = useNavigationRail()
    val barItems = phoneBottomBar(shell, seen, activeScreen = "mine")

    val pageContent: @Composable (Modifier) -> Unit = { areaModifier ->
        Column(
            areaModifier
                .statusBarsPadding()
                .then(if (rail) Modifier.navigationBarsPadding() else Modifier),
        ) {
            // Top bar: profile face + name + caret (opens Profile Sheet), Downloads & Notifications on right.
            Row(
                Modifier
                    .fillMaxWidth()
                    .height(TOP_BAR.dp)
                    .padding(start = PhoneTokens.MINE_HEADER_EDGE, end = PhoneTokens.TOP_BAR_EDGE)
                    .semantics { isTraversalGroup = true; traversalIndex = -1f },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    Modifier
                        .weight(1f)
                        .clip(buttonShape)
                        .clickable { profileSheetOpen = true }
                        .says(person?.name ?: pageLabel)
                        .padding(vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(PhoneTokens.MINE_HEADER_GAP),
                ) {
                    if (person != null) {
                        Face(
                            person = person,
                            server = seen.server,
                            modifier = Modifier.size(PhoneTokens.MINE_AVATAR_SIZE),
                            shape = RoundedCornerShape(PhoneTokens.MINE_AVATAR_CORNER),
                            fontSize = 15.sp,
                        )
                    }
                    Row(
                        modifier = Modifier.weight(1f, fill = false),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(PhoneTokens.MINE_CARET_GAP),
                    ) {
                        Text(
                            person?.name ?: pageLabel,
                            color = Color.White,
                            fontSize = PhoneTokens.TOP_BAR_TITLE_SIZE,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        if (isKids) {
                            Text(
                                word("profile.badge.kids"),
                                Modifier
                                    .clip(RoundedCornerShape((Corner.CHIP / 3).dp))
                                    .background(Join)
                                    .padding(horizontal = 6.dp, vertical = 2.dp),
                                color = Color.White,
                                fontSize = 10.sp,
                                fontWeight = FontWeight.ExtraBold,
                            )
                        }
                        Icon(
                            painterResource(R.drawable.icon_caret_down),
                            null,
                            Modifier.size(PhoneTokens.MINE_CARET_SIZE),
                            tint = Color.White,
                        )
                    }
                }

                if (openDownloads != null) HeaderAction(R.drawable.icon_download, word("downloads.title"), savedDownloadCount, openDownloads)
                // Note 77: Kids profile top bar hides the notifications bell.
                if (!isKids) {
                    HeaderAction(R.drawable.icon_bell, bellWords(words, seen.unreadNotifications), seen.unreadNotifications) { shell.go(Address.NOTIFICATIONS) }
                }
            }

            // Personal content body: Downloads card + server shelves in exact server order.
            LazyColumn(
                state = list,
                modifier = Modifier.weight(1f).fillMaxWidth(),
                contentPadding = PaddingValues(top = 10.dp, bottom = if (rail) 28.dp else footHigh + 24.dp),
            ) {
                if (openDownloads != null) {
                    item(key = "downloads-card") {
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .padding(
                                    start = edge,
                                    end = edge,
                                    bottom = PhoneTokens.DOWNLOADS_CARD_GAP_BELOW,
                                ),
                        ) {
                            Column(
                                Modifier
                                    .widthIn(max = 760.dp)
                                    .fillMaxWidth()
                                    .clip(cardShape)
                                    .background(Plate)
                                    .border(1.dp, Color.White.copy(alpha = 0.14f), cardShape)
                                    .clickable(onClick = openDownloads)
                                    .saysItsWords()
                                    .padding(horizontal = 16.dp, vertical = 14.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Row(
                                    Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    Icon(
                                        painterResource(R.drawable.icon_download),
                                        null,
                                        Modifier.size(22.dp),
                                        tint = Color.White,
                                    )
                                    Text(
                                        word("downloads.title"),
                                        color = Color.White,
                                        fontSize = PhoneTokens.DOWNLOADS_CARD_TITLE_SIZE,
                                        fontWeight = FontWeight.Bold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        modifier = Modifier.weight(1f),
                                    )
                                    if (savedDownloadCount > 0) {
                                        Box(
                                            Modifier
                                                .clip(buttonShape)
                                                .background(Accent)
                                                .padding(horizontal = 8.dp, vertical = 2.dp),
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            Text(
                                                number(savedDownloadCount),
                                                color = Color.White,
                                                fontSize = 12.sp,
                                                fontWeight = FontWeight.Bold,
                                            )
                                        }
                                    }
                                    Icon(
                                        painterResource(R.drawable.icon_onward),
                                        null,
                                        Modifier.size(PhoneTokens.ROW_SEE_ALL_ICON),
                                        tint = Color.White,
                                    )
                                }
                                Text(
                                    word("downloads.help"),
                                    color = Muted,
                                    fontSize = PhoneTokens.DOWNLOADS_CARD_HELP_SIZE,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.padding(start = 34.dp),
                                )
                            }
                        }
                    }
                }

                if (!hasMineScreen) {
                    item(key = "mine-loading") {
                        WaitingRows(Modifier.padding(top = 4.dp))
                    }
                } else if (serverRows.isEmpty()) {
                    items(EmptyShelves, key = { it.id }) { spec ->
                        EmptyShelfCard(
                            heading = word(spec.titleKey),
                            emptyCopy = word("mine.empty"),
                            art = spec.art,
                            actionLabel = if (spec.browseAction) word("nav.home") else null,
                            onAction = if (spec.browseAction) ({ shell.go(Address.HOME) }) else null,
                            edge = edge,
                        )
                    }
                } else {
                    items(serverRows, key = { it.id }) { section ->
                        SectionRow(
                            section = section,
                            words = words,
                            depth = depth,
                            open = { shell.go(titleAddress(it.title)) },
                            openInfo = { shell.go(titleAddress(it.title)) },
                            onRemove = { shell.act(ActionCommand(CommandHide(it.title))) },
                            openGrid = if (section.id == "my-list") ({ shell.go(Address.MY_LIST) }) else null,
                            onShare = if (section.id == "liked") {
                                { tile ->
                                    val send = Intent(Intent.ACTION_SEND).apply {
                                        type = "text/plain"
                                        putExtra(Intent.EXTRA_SUBJECT, tile.name)
                                        putExtra(Intent.EXTRA_TEXT, seen.server + titleAddress(tile.title))
                                    }
                                    runCatching { context.startActivity(Intent.createChooser(send, tile.name)) }
                                }
                            } else {
                                null
                            },
                        )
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
                    .background(MineFootFade)
                    .navigationBarsPadding()
                    .padding(top = 16.dp, bottom = 9.dp)
                    .semantics { isTraversalGroup = true; traversalIndex = 1f },
                contentAlignment = Alignment.Center,
            ) {
                BottomBar(barItems)
            }
        }

        // Profile Sheet overlay (capture 161809): centered active avatar hero, other profiles, Manage Profiles, and 4 card rows.
        if (profileSheetOpen) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.72f))
                    .clickable { closeProfileSheet() }
                    .says(word("say.close")),
                contentAlignment = Alignment.BottomCenter,
            ) {
                val sheetShape = RoundedCornerShape(topStart = Corner.CARD.dp, topEnd = Corner.CARD.dp)
                Column(
                    Modifier
                        .widthIn(max = 560.dp)
                        .fillMaxWidth()
                        .clip(sheetShape)
                        .background(SheetPlate)
                        .clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                            onClick = {},
                        )
                        .navigationBarsPadding()
                        .verticalScroll(rememberScrollState())
                        .padding(top = 10.dp, bottom = 24.dp),
                ) {
                    // Drag handle pill (capture 161809).
                    Box(
                        Modifier
                            .align(Alignment.CenterHorizontally)
                            .width(32.dp)
                            .height(4.dp)
                            .background(Color.White.copy(alpha = 0.35f), CircleShape),
                    )

                    // Centered header title + circular close X at end.
                    Box(Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 10.dp)) {
                        Text(
                            word("profile.settings").ifBlank { pageLabel },
                            color = Color.White,
                            fontSize = 20.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.align(Alignment.Center).padding(horizontal = 52.dp),
                        )
                        Box(
                            Modifier
                                .align(Alignment.CenterEnd)
                                .size(48.dp)
                                .clip(buttonShape)
                                .clickable { closeProfileSheet() }
                                .says(word("say.close")),
                            contentAlignment = Alignment.Center,
                        ) {
                            Box(
                                Modifier
                                    .size(34.dp)
                                    .clip(buttonShape)
                                    .background(Color.White.copy(alpha = 0.12f)),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text("✕", color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                    }

                    // Active profile centered hero card (capture 161809: 100 dp face, white @ 0.05 plate).
                    if (person != null) {
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp)
                                .clip(RoundedCornerShape(Corner.PANEL.dp))
                                .background(Color.White.copy(alpha = 0.05f))
                                .padding(vertical = 16.dp),
                        ) {
                            Column(
                                Modifier.align(Alignment.Center),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Face(
                                    person = person,
                                    server = seen.server,
                                    modifier = Modifier.size(100.dp),
                                    shape = cardShape,
                                    fontSize = 40.sp,
                                )
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Text(
                                        person.name,
                                        color = Color.White,
                                        fontSize = 17.sp,
                                        fontWeight = FontWeight.Bold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    if (person.kids) {
                                        Text(
                                            word("profile.badge.kids"),
                                            Modifier
                                                .clip(RoundedCornerShape((Corner.CHIP / 3).dp))
                                                .background(Join)
                                                .padding(horizontal = 5.dp, vertical = 1.dp),
                                            color = Color.White,
                                            fontSize = 9.sp,
                                            fontWeight = FontWeight.ExtraBold,
                                        )
                                    }
                                }
                            }
                            if (!isKids) {
                                Box(
                                    Modifier
                                        .align(Alignment.CenterEnd)
                                        .padding(end = 12.dp, bottom = 24.dp)
                                        .size(56.dp)
                                        .clip(buttonShape)
                                        .clickable {
                                            closeProfileSheet()
                                            editingProfile = person
                                        }
                                        .says(word("profile.edit")),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        painterResource(R.drawable.icon_pencil),
                                        null,
                                        Modifier.size(24.dp),
                                        tint = Color.White,
                                    )
                                }
                            }
                        }
                    }

                    // Centered horizontal other-profiles strip (capture 161809: 64 dp faces).
                    val others = seen.profiles.filter { it.id != person?.id }
                    if (others.isNotEmpty() || (sheetManageMode && seen.profiles.size < 5)) {
                        Box(
                            Modifier.fillMaxWidth().padding(top = 24.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Row(
                                Modifier
                                    .horizontalScroll(rememberScrollState())
                                    .padding(horizontal = 24.dp),
                                horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally),
                                verticalAlignment = Alignment.Top,
                            ) {
                                others.forEach { other ->
                                    val otherSays = if (!sheetManageMode && other.hasPin) {
                                        word("say.profile_locked").fill("name", other.name)
                                    } else {
                                        other.name
                                    }
                                    Column(
                                        Modifier
                                            .width(72.dp)
                                            .clip(cardShape)
                                            .clickable {
                                                if (sheetManageMode) {
                                                    closeProfileSheet()
                                                    editingProfile = other
                                                } else {
                                                    closeProfileSheet()
                                                    if (other.hasPin) {
                                                        pinProfile = other
                                                    } else {
                                                        shell.act(ActionEnterProfile(profile = other.id))
                                                    }
                                                }
                                            }
                                            .says(otherSays),
                                        horizontalAlignment = Alignment.CenterHorizontally,
                                        verticalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        Box(Modifier.size(64.dp).clip(cardShape)) {
                                            Face(
                                                person = other,
                                                server = seen.server,
                                                modifier = Modifier.fillMaxSize(),
                                                shape = cardShape,
                                                fontSize = 24.sp,
                                            )
                                            if (!sheetManageMode && other.kids) {
                                                Box(
                                                    Modifier
                                                        .align(Alignment.BottomEnd)
                                                        .offset(x = (-3).dp, y = (-3).dp)
                                                        .background(Join, RoundedCornerShape((Corner.CHIP / 3).dp))
                                                        .padding(horizontal = 4.dp, vertical = 1.dp),
                                                ) {
                                                    Text(
                                                        word("profile.badge.kids"),
                                                        color = Color.White,
                                                        fontSize = 8.sp,
                                                        fontWeight = FontWeight.ExtraBold,
                                                    )
                                                }
                                            }
                                            if (sheetManageMode) {
                                                Box(
                                                    Modifier
                                                        .fillMaxSize()
                                                        .background(Color.Black.copy(alpha = 0.6f))
                                                        .decoration(),
                                                    contentAlignment = Alignment.Center,
                                                ) {
                                                    Icon(
                                                        painterResource(R.drawable.icon_pencil),
                                                        null,
                                                        Modifier.size(24.dp),
                                                        tint = Color.White,
                                                    )
                                                }
                                            }
                                        }
                                        Text(
                                            other.name,
                                            color = Color.White,
                                            fontSize = 15.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            textAlign = TextAlign.Center,
                                        )
                                        if (!sheetManageMode && other.hasPin) {
                                            Icon(
                                                painterResource(R.drawable.icon_locked),
                                                null,
                                                Modifier.size(12.dp).decoration(),
                                                tint = Muted,
                                            )
                                        }
                                    }
                                }
                                if (sheetManageMode && !isKids && seen.profiles.size < 5) {
                                    Column(
                                        Modifier
                                            .width(72.dp)
                                            .clip(cardShape)
                                            .clickable {
                                                closeProfileSheet()
                                                addingProfile = true
                                            }
                                            .saysItsWords(),
                                        horizontalAlignment = Alignment.CenterHorizontally,
                                        verticalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        Box(
                                            Modifier
                                                .size(64.dp)
                                                .clip(cardShape)
                                                .background(Color.White.copy(alpha = 0.08f)),
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            Icon(painterResource(R.drawable.icon_plus), null, Modifier.size(24.dp), tint = Color.White)
                                        }
                                        Text(
                                            word("profile.add"),
                                            color = Color.White,
                                            fontSize = 15.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis,
                                            textAlign = TextAlign.Center,
                                        )
                                    }
                                }
                            }
                        }
                    }

                    // Centered Manage Profiles / Done pill (capture 161809).
                    if (signedIn && !isKids) {
                        Box(Modifier.fillMaxWidth().padding(vertical = 28.dp), contentAlignment = Alignment.Center) {
                            Box(
                                Modifier
                                    .defaultMinSize(minHeight = 43.dp)
                                    .clip(buttonShape)
                                    .background(if (sheetManageMode) Color.White else Color.White.copy(alpha = 0.08f))
                                    .clickable { sheetManageMode = !sheetManageMode }
                                    .saysItsWords()
                                    .padding(horizontal = 17.dp, vertical = 10.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    if (sheetManageMode) word("common.done") else word("profiles.manage"),
                                    color = if (sheetManageMode) Color.Black else Color.White,
                                    fontSize = 16.sp,
                                    fontWeight = FontWeight.Bold,
                                )
                            }
                        }
                    } else if (signedIn) {
                        Box(Modifier.padding(horizontal = 16.dp, vertical = 16.dp)) {
                            SheetRow(
                                icon = R.drawable.icon_person,
                                label = word("menu.switch"),
                                onClick = {
                                    closeProfileSheet()
                                    shell.go(Address.PROFILES)
                                },
                            )
                        }
                    }

                    // Four action rows matching capture 161809: Settings, Account, Help, Sign Out.
                    Column(
                        Modifier.padding(horizontal = 16.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        if (signedIn && !isKids) {
                            SheetRow(
                                icon = R.drawable.icon_gear,
                                label = word("settings.title"),
                                onClick = {
                                    closeProfileSheet()
                                    shell.go(Address.SETTINGS)
                                },
                            )
                            SheetRow(
                                icon = R.drawable.icon_person,
                                label = word("settings.account"),
                                onClick = {
                                    closeProfileSheet()
                                    accountOpen = true
                                },
                            )
                        }

                        SheetRow(
                            icon = R.drawable.icon_question,
                            label = word("help.title"),
                            onClick = {
                                closeProfileSheet()
                                shell.go(Address.HELP)
                            },
                        )

                        if (signedIn) {
                            SheetRow(
                                icon = R.drawable.icon_leave,
                                label = word("menu.sign_out"),
                                onClick = {
                                    closeProfileSheet()
                                    askSignOut = true
                                },
                            )
                        } else {
                            SheetRow(
                                icon = R.drawable.icon_person,
                                label = word("door.sign_in"),
                                onClick = {
                                    closeProfileSheet()
                                    shell.go(Address.SIGN_IN)
                                },
                            )
                        }
                    }
                }
            }
        }

        // PIN dialog when switching into a PIN-locked profile from the Profile Sheet.
        val lockedTarget = pinProfile
        if (lockedTarget != null) {
            PinSheet(
                shell = shell,
                seen = seen,
                person = lockedTarget,
                onDismiss = { pinProfile = null },
            )
        }

        // Sign-out confirmation modal.
        if (askSignOut) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.75f))
                    .padding(24.dp),
                contentAlignment = Alignment.Center,
            ) {
                Column(
                    Modifier
                        .fillMaxWidth()
                        .widthIn(max = 420.dp)
                        .clip(cardShape)
                        .background(Plate)
                        .border(1.dp, Color.White.copy(alpha = 0.14f), cardShape)
                        .padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(16.dp),
                ) {
                    Text(word("menu.sign_out.ask_here").ifBlank { word("menu.sign_out.ask") }, color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Box(
                            Modifier
                                .weight(1f)
                                .clip(buttonShape)
                                .background(Raised)
                                .clickable { askSignOut = false }
                                .saysItsWords()
                                .padding(vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(word("common.cancel"), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                        }
                        Box(
                            Modifier
                                .weight(1f)
                                .clip(buttonShape)
                                .background(Join)
                                .clickable {
                                    askSignOut = false
                                    shell.act(ActionSignOut(everywhere = false))
                                }
                                .saysItsWords()
                                .padding(vertical = 12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(word("menu.sign_out"), color = Color.White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }
        }
    }
}

/** Compact horizontal empty shelf card matching Netflix Android's My Netflix (`mobile_my_netflix.png`). */
@Composable
private fun EmptyShelfCard(
    heading: String,
    emptyCopy: String,
    art: ShelfArt,
    actionLabel: String?,
    onAction: (() -> Unit)?,
    edge: androidx.compose.ui.unit.Dp,
) {
    val cardShape = RoundedCornerShape(Corner.CARD.dp)
    Box(Modifier.fillMaxWidth().padding(horizontal = edge)) {
        Row(
            Modifier
                .widthIn(max = 760.dp)
                .fillMaxWidth()
                .clip(cardShape)
                .background(Plate)
                .border(1.dp, Color.White.copy(alpha = 0.14f), cardShape)
                .padding(horizontal = 16.dp, vertical = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalAlignment = Alignment.Top,
        ) {
            ShelfArtwork(art = art, size = 56.dp)
            Column(
                Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    heading,
                    color = Color.White,
                    fontSize = 17.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                if (emptyCopy.isNotBlank()) {
                    Text(
                        emptyCopy,
                        color = Muted,
                        fontSize = 14.sp,
                        lineHeight = 19.sp,
                    )
                }
                if (!actionLabel.isNullOrBlank() && onAction != null) {
                    Spacer(Modifier.height(4.dp))
                    Box(
                        Modifier
                            .clip(RoundedCornerShape(Corner.BUTTON.dp))
                            .background(Raised)
                            .clickable(onClick = onAction)
                            .saysItsWords()
                            .padding(horizontal = 18.dp, vertical = 10.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(actionLabel, color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }
    }
}

@Composable
private fun SheetRow(
    icon: Int,
    label: String,
    onClick: () -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 58.dp)
            .clip(RoundedCornerShape(Corner.CARD.dp))
            .background(Color.White.copy(alpha = 0.05f))
            .clickable(onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 14.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Icon(painterResource(icon), null, Modifier.size(24.dp), tint = Color.White)
        Text(
            label,
            Modifier.weight(1f),
            color = Color.White,
            fontSize = 17.sp,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Icon(
            painterResource(R.drawable.icon_onward),
            null,
            Modifier.size(20.dp),
            tint = Color.White.copy(alpha = 0.72f),
        )
    }
}
