package streams.phone.mine

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.lazy.LazyRow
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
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
import streams.phone.NavigationRailBar
import streams.phone.RowKinds
import streams.phone.SectionRow
import streams.phone.TOP_BAR
import streams.phone.WaitingRows
import streams.phone.pageEdge
import streams.phone.pageStamp
import streams.phone.phoneBottomBar
import streams.phone.profiles.EditProfile
import streams.phone.profiles.PinSheet
import streams.phone.rememberDepth
import streams.phone.rememberPage
import streams.phone.useNavigationRail
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Accent
import streams.shared.Back
import streams.shared.Corner
import streams.shared.Face
import streams.shared.Join
import streams.shared.Muted
import streams.shared.Plate
import streams.shared.R
import streams.shared.Raised
import streams.shared.decoration
import streams.shared.fill
import streams.shared.number
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.titleAddress

private data class ShelfSpec(
    val id: String,
    val titleKey: String,
    val art: ShelfArt,
    val browseAction: Boolean = false,
)

private val CanonicalShelves = listOf(
    ShelfSpec(id = "continue", titleKey = "row.continue_watching", art = ShelfArt.CLOCK),
    ShelfSpec(id = "my-list", titleKey = "row.my_list", art = ShelfArt.CHEST, browseAction = true),
    ShelfSpec(id = "liked", titleKey = "row.liked", art = ShelfArt.THUMBS_UP),
)

/**
 * Personal entertainment library (`nav.mine`, `Address.MINE`): renders the actual personal
 * sections returned by the server (`Continue Watching`, `My List`, `Series & Films You've Liked`,
 * plus honest brand-blue vector empty states when a shelf has no titles yet), a Downloads shortcut
 * card, Notifications access, and a Profile Sheet that separates profile switching/editing,
 * App Settings (`Address.SETTINGS`), Get Help (`Address.HELP`), and Sign Out while enforcing Kids
 * profile boundaries.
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

    var profileSheetOpen by remember { mutableStateOf(false) }
    var editingProfile by remember { mutableStateOf<Profile?>(null) }
    var pinProfile by remember { mutableStateOf<Profile?>(null) }
    var askSignOut by remember { mutableStateOf(false) }
    var savedDownloadCount by remember { mutableIntStateOf(0) }

    val downloadsAdapter = shell.downloads
    val downloadScope = seen.sessionScope
    val serverBase = seen.server.trimEnd('/')
    LaunchedEffect(downloadsAdapter, serverBase, downloadScope, seen.active) {
        savedDownloadCount = if (downloadsAdapter != null && !downloadScope.isNullOrBlank() && serverBase.isNotBlank()) {
            withContext(Dispatchers.IO) { downloadsAdapter.list("$serverBase/$downloadScope").size }
        } else {
            0
        }
    }

    val list = rememberLazyListState()
    val stamp = pageStamp("mine:${seen.active.orEmpty()}", seen.screen)
    val sections = rememberPage(shell, seen.screen, stamp, list)
    val depth = rememberDepth(shell, stamp)
    val hasMineScreen = seen.screen?.takeIf { it.hasName() }?.name?.text == "mine"
    val sectionById = remember(sections, hasMineScreen) {
        if (hasMineScreen) sections.associateBy { it.id } else emptyMap()
    }
    val canonicalIds = remember { CanonicalShelves.map { it.id }.toSet() }
    val extraSections = remember(sections, hasMineScreen) {
        if (hasMineScreen) {
            sections.filter { it.id !in canonicalIds && it.kind in RowKinds && it.tilesList.isNotEmpty() }
        } else {
            emptyList()
        }
    }

    BackHandler(enabled = editingProfile != null || pinProfile != null || askSignOut || profileSheetOpen) {
        when {
            askSignOut -> askSignOut = false
            pinProfile != null -> pinProfile = null
            editingProfile != null -> editingProfile = null
            profileSheetOpen -> profileSheetOpen = false
        }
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
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    val rail = useNavigationRail()
    val barItems = phoneBottomBar(shell, seen, activeScreen = "mine", openDownloads = openDownloads)

    Box(Modifier.fillMaxSize().background(Back)) {
        Row(Modifier.fillMaxSize()) {
            if (rail) {
                NavigationRailBar(barItems)
            }
            Column(
                Modifier
                    .weight(1f)
                    .fillMaxHeight()
                    .statusBarsPadding()
                    .then(if (rail) Modifier.navigationBarsPadding() else Modifier),
            ) {
            // Top bar: profile face + name + caret (opens Profile Sheet), Downloads & Notifications on right.
            Row(
                Modifier
                    .fillMaxWidth()
                    .height(TOP_BAR.dp)
                    .padding(horizontal = edge),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(Corner.BUTTON.dp))
                        .clickable { profileSheetOpen = true }
                        .says(person?.name ?: pageLabel)
                        .padding(vertical = 6.dp, horizontal = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    if (person != null) {
                        Face(
                            person = person,
                            server = seen.server,
                            modifier = Modifier.size(34.dp),
                            shape = cardShape,
                            fontSize = 16.sp,
                        )
                    }
                    Text(
                        person?.name ?: pageLabel,
                        color = Color.White,
                        fontSize = 22.sp,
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
                        Modifier.size(20.dp),
                        tint = Color.White,
                    )
                }

                if (openDownloads != null) {
                    Box(
                        Modifier
                            .size(48.dp)
                            .clip(RoundedCornerShape(Corner.BUTTON.dp))
                            .clickable(onClick = openDownloads)
                            .says(word("downloads.title")),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(painterResource(R.drawable.icon_download), null, Modifier.size(22.dp), tint = Color.White)
                        if (savedDownloadCount > 0) {
                            val countText = if (savedDownloadCount > 9) "${number(9)}+" else number(savedDownloadCount)
                            Box(
                                Modifier
                                    .align(Alignment.TopEnd)
                                    .padding(top = 6.dp, end = 4.dp)
                                    .defaultMinSize(minWidth = 18.dp, minHeight = 18.dp)
                                    .background(Accent, buttonShape)
                                    .padding(horizontal = 5.dp, vertical = 1.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(countText, color = Color.White, fontSize = 10.sp, lineHeight = 12.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                }

                // Note 77: Kids profile top bar hides the notifications bell.
                if (!isKids) {
                    val bellSays = if (seen.unreadNotifications > 0) {
                        word("say.notifications_unread").fill("n", seen.unreadNotifications)
                    } else {
                        word("notifications.title")
                    }
                    Box(
                        Modifier
                            .size(48.dp)
                            .clip(RoundedCornerShape(Corner.BUTTON.dp))
                            .clickable { shell.go(Address.NOTIFICATIONS) }
                            .says(bellSays),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(painterResource(R.drawable.icon_bell), null, Modifier.size(22.dp), tint = Color.White)
                        if (seen.unreadNotifications > 0) {
                            val countText = if (seen.unreadNotifications > 9) "${number(9)}+" else number(seen.unreadNotifications)
                            Box(
                                Modifier
                                    .align(Alignment.TopEnd)
                                    .padding(top = 6.dp, end = 4.dp)
                                    .defaultMinSize(minWidth = 18.dp, minHeight = 18.dp)
                                    .background(Accent, buttonShape)
                                    .padding(horizontal = 5.dp, vertical = 1.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(countText, color = Color.White, fontSize = 10.sp, lineHeight = 12.sp, fontWeight = FontWeight.Bold)
                            }
                        }
                    }
                }

                Box(
                    Modifier
                        .size(48.dp)
                        .clip(RoundedCornerShape(Corner.BUTTON.dp))
                        .clickable { profileSheetOpen = true }
                        .says(word("say.more_options")),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(painterResource(R.drawable.icon_more), null, Modifier.size(22.dp), tint = Color.White)
                }
            }

            // Personal content body: Downloads card + Continue Watching + My List + Liked shelves.
            LazyColumn(
                state = list,
                modifier = Modifier.weight(1f).fillMaxWidth(),
                contentPadding = PaddingValues(top = 8.dp, bottom = 24.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                if (openDownloads != null) {
                    item(key = "downloads-card") {
                        Box(Modifier.fillMaxWidth().padding(horizontal = edge)) {
                            Row(
                                Modifier
                                    .widthIn(max = 760.dp)
                                    .fillMaxWidth()
                                    .clip(cardShape)
                                    .background(Plate)
                                    .border(1.dp, Color.White.copy(alpha = 0.08f), cardShape)
                                    .clickable(onClick = openDownloads)
                                    .saysItsWords()
                                    .padding(horizontal = 16.dp, vertical = 14.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(14.dp),
                            ) {
                                Box(
                                    Modifier
                                        .size(44.dp)
                                        .clip(cardShape)
                                        .background(Accent.copy(alpha = 0.22f)),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(painterResource(R.drawable.icon_download), null, Modifier.size(22.dp), tint = Color.White)
                                }
                                Column(Modifier.weight(1f)) {
                                    Text(
                                        word("downloads.title"),
                                        color = Color.White,
                                        fontSize = 16.sp,
                                        fontWeight = FontWeight.Bold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        if (savedDownloadCount > 0) number(savedDownloadCount) else word("downloads.empty"),
                                        color = Muted,
                                        fontSize = 13.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                Icon(
                                    painterResource(R.drawable.icon_caret_down),
                                    null,
                                    Modifier.size(18.dp).graphicsLayer { rotationZ = if (rtl) 90f else -90f },
                                    tint = Muted,
                                )
                            }
                        }
                    }
                }

                if (!hasMineScreen) {
                    item(key = "mine-loading") {
                        WaitingRows(Modifier.padding(top = 4.dp))
                    }
                } else {
                    items(CanonicalShelves, key = { it.id }) { spec ->
                        val section: Section? = sectionById[spec.id]?.takeIf { it.tilesList.isNotEmpty() }
                        if (section != null) {
                            SectionRow(
                                section = section,
                                words = words,
                                depth = depth,
                                open = { shell.go(titleAddress(it.title)) },
                                openInfo = { shell.go(titleAddress(it.title)) },
                                onRemove = { shell.act(ActionCommand(CommandHide(it.title))) },
                                openGrid = if (spec.id == "my-list") ({ shell.go(Address.MY_LIST) }) else null,
                            )
                        } else {
                            EmptyShelfCard(
                                heading = word(spec.titleKey),
                                emptyCopy = word("mine.empty"),
                                art = spec.art,
                                actionLabel = if (spec.browseAction) word("nav.home") else null,
                                onAction = if (spec.browseAction) ({ shell.go(Address.HOME) }) else null,
                                edge = edge,
                            )
                        }
                    }

                    items(extraSections, key = { it.id }) { extra ->
                        SectionRow(
                            section = extra,
                            words = words,
                            depth = depth,
                            open = { shell.go(titleAddress(it.title)) },
                            openInfo = { shell.go(titleAddress(it.title)) },
                            onRemove = { shell.act(ActionCommand(CommandHide(it.title))) },
                        )
                    }
                }
            }

            // Dedicated non-occluding bottom navigation slot when not using the side rail.
            if (!rail) {
                Box(
                    Modifier
                        .fillMaxWidth()
                        .navigationBarsPadding()
                        .padding(top = 6.dp, bottom = 9.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    BottomBar(barItems)
                }
            }
            }
        }

        // Profile Sheet overlay: switch/edit profiles + separate Settings, Help, and Sign Out routes.
        if (profileSheetOpen) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.72f))
                    .clickable { profileSheetOpen = false }
                    .says(word("say.close")),
                contentAlignment = Alignment.BottomCenter,
            ) {
                val sheetShape = RoundedCornerShape(topStart = Corner.PANEL.dp, topEnd = Corner.PANEL.dp)
                Column(
                    Modifier
                        .widthIn(max = 560.dp)
                        .fillMaxWidth()
                        .clip(sheetShape)
                        .background(Plate)
                        .border(1.dp, Color.White.copy(alpha = 0.12f), sheetShape)
                        .clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                            onClick = {},
                        )
                        .navigationBarsPadding()
                        .verticalScroll(rememberScrollState())
                        .padding(horizontal = 20.dp, vertical = 14.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    // Drag handle pill per 08-account-settings-hierarchy-android.md.
                    Box(
                        Modifier
                            .align(Alignment.CenterHorizontally)
                            .width(36.dp)
                            .height(4.dp)
                            .background(Color.White.copy(alpha = 0.25f), CircleShape),
                    )
                    // Header row: Profile title + close button
                    Row(
                        Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            person?.name ?: pageLabel,
                            color = Color.White,
                            fontSize = 20.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        Box(
                            Modifier
                                .size(48.dp)
                                .clip(buttonShape)
                                .background(Raised)
                                .clickable { profileSheetOpen = false }
                                .says(word("say.close")),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text("✕", color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                        }
                    }

                    // Active profile card with inline edit pencil (hidden on Kids profiles per note 77).
                    if (person != null) {
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .clip(cardShape)
                                .background(Raised)
                                .padding(12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            Face(
                                person = person,
                                server = seen.server,
                                modifier = Modifier.size(52.dp),
                                shape = cardShape,
                                fontSize = 22.sp,
                            )
                            Column(Modifier.weight(1f)) {
                                Text(
                                    person.name,
                                    color = Color.White,
                                    fontSize = 16.sp,
                                    fontWeight = FontWeight.Bold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                if (person.kids) {
                                    Text(word("profile.badge.kids"), color = Muted, fontSize = 12.sp)
                                }
                            }
                            if (!isKids) {
                                Box(
                                    Modifier
                                        .size(48.dp)
                                        .clip(buttonShape)
                                        .background(Plate)
                                        .clickable {
                                            profileSheetOpen = false
                                            editingProfile = person
                                        }
                                        .says(word("profile.edit")),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(painterResource(R.drawable.icon_pencil), null, Modifier.size(20.dp), tint = Color.White)
                                }
                            }
                        }
                    }

                    // Other profiles quick switcher strip.
                    val others = seen.profiles.filter { it.id != person?.id }
                    if (others.isNotEmpty()) {
                        LazyRow(
                            horizontalArrangement = Arrangement.spacedBy(14.dp),
                            contentPadding = PaddingValues(horizontal = 2.dp),
                        ) {
                            items(others, key = { it.id }) { other ->
                                val otherSays = if (other.hasPin) {
                                    word("say.profile_locked").fill("name", other.name)
                                } else {
                                    other.name
                                }
                                Column(
                                    Modifier
                                        .width(72.dp)
                                        .clip(cardShape)
                                        .clickable {
                                            profileSheetOpen = false
                                            if (other.hasPin) {
                                                pinProfile = other
                                            } else {
                                                shell.act(ActionEnterProfile(profile = other.id))
                                            }
                                        }
                                        .says(otherSays)
                                        .padding(vertical = 4.dp),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                    verticalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Box(Modifier.size(56.dp)) {
                                        Face(
                                            person = other,
                                            server = seen.server,
                                            modifier = Modifier.fillMaxSize(),
                                            shape = cardShape,
                                            fontSize = 22.sp,
                                        )
                                        if (other.kids) {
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
                                    }
                                    Text(
                                        other.name,
                                        color = Color.White,
                                        fontSize = 12.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        textAlign = TextAlign.Center,
                                    )
                                    if (other.hasPin) {
                                        Icon(
                                            painterResource(R.drawable.icon_locked),
                                            null,
                                            Modifier.size(12.dp).decoration(),
                                            tint = Muted,
                                        )
                                    }
                                }
                            }
                        }
                    }

                    // Switch / Manage Profiles
                    if (signedIn) {
                        SheetRow(
                            icon = R.drawable.icon_person,
                            label = if (isKids) word("menu.switch") else word("profiles.manage"),
                            rtl = rtl,
                            onClick = {
                                profileSheetOpen = false
                                shell.go(Address.PROFILES)
                            },
                        )
                    }

                    // App Settings & Account (non-Kids signed-in profiles only).
                    if (signedIn && !isKids) {
                        SheetRow(
                            icon = R.drawable.icon_language,
                            label = word("menu.settings"),
                            rtl = rtl,
                            onClick = {
                                profileSheetOpen = false
                                shell.go(Address.SETTINGS)
                            },
                        )
                    }

                    // Get Help (available to all profiles including Kids and visitors).
                    SheetRow(
                        icon = R.drawable.icon_question,
                        label = word("menu.help"),
                        rtl = rtl,
                        onClick = {
                            profileSheetOpen = false
                            shell.go(Address.HELP)
                        },
                    )

                    // Sign Out (with confirmation) or Sign In for visitors.
                    if (signedIn) {
                        SheetRow(
                            icon = R.drawable.icon_leave,
                            label = word("menu.sign_out"),
                            warn = true,
                            rtl = rtl,
                            onClick = {
                                profileSheetOpen = false
                                askSignOut = true
                            },
                        )
                    } else {
                        SheetRow(
                            icon = R.drawable.icon_person,
                            label = word("door.sign_in"),
                            rtl = rtl,
                            onClick = {
                                profileSheetOpen = false
                                shell.go(Address.SIGN_IN)
                            },
                        )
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
                    Text(word("menu.sign_out.ask"), color = Color.White, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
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
    Column(
        Modifier.fillMaxWidth().padding(horizontal = edge),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(
            heading,
            color = Color.White,
            fontSize = 18.sp,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Column(
            Modifier
                .widthIn(max = 760.dp)
                .fillMaxWidth()
                .clip(cardShape)
                .background(Plate)
                .border(1.dp, Color.White.copy(alpha = 0.08f), cardShape)
                .padding(horizontal = 20.dp, vertical = 22.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            ShelfArtwork(art = art, size = 64.dp)
            if (emptyCopy.isNotBlank()) {
                Text(
                    emptyCopy,
                    color = Muted,
                    fontSize = 14.sp,
                    textAlign = TextAlign.Center,
                )
            }
            if (!actionLabel.isNullOrBlank() && onAction != null) {
                Box(
                    Modifier
                        .clip(RoundedCornerShape(Corner.BUTTON.dp))
                        .background(Raised)
                        .clickable(onClick = onAction)
                        .saysItsWords()
                        .padding(horizontal = 20.dp, vertical = 10.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(actionLabel, color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}

@Composable
private fun SheetRow(
    icon: Int,
    label: String,
    warn: Boolean = false,
    rtl: Boolean = false,
    onClick: () -> Unit,
) {
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Corner.BUTTON.dp))
            .background(Raised)
            .clickable(onClick = onClick)
            .saysItsWords()
            .padding(horizontal = 14.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(painterResource(icon), null, Modifier.size(20.dp), tint = if (warn) Join else Color.White)
        Text(
            label,
            Modifier.weight(1f),
            color = if (warn) Join else Color.White,
            fontSize = 15.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Icon(
            painterResource(R.drawable.icon_caret_down),
            null,
            Modifier.size(18.dp).graphicsLayer { rotationZ = if (rtl) 90f else -90f },
            tint = Muted,
        )
    }
}
