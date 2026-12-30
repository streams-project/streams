package streams.phone.profiles

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import contract.v1.Profile
import streams.ports.Seen
import streams.shared.Corner
import streams.shared.Face
import streams.shared.decoration
import streams.shared.fill
import streams.shared.says
import streams.shared.saysItsWords
import streams.shared.Join
import streams.shared.Muted
import streams.shared.R

// Measured reference grey for edit/action tiles on chooser screen
private val TileGrey = Color(0xFF333333)

/** From a face to its name: 14.8 to the top of the letters, which stand 3.4 down in their line. */
private val NAME_GAP = 11.4.dp

/** The tile that adds a profile, over whatever colour the sheet has taken. */
private val AddTile = Color.White.copy(alpha = 0.16f)

/** A 3-column grid of profile tiles on the chooser screen. */
@Composable
fun GateGrid(
    seen: Seen,
    profiles: List<Profile>,
    manageMode: Boolean,
    profilesMax: Int,
    onEnterManage: () -> Unit,
    onExitManage: () -> Unit,
    onEditProfile: (Profile) -> Unit,
    onAddProfile: () -> Unit,
    onPickPin: (Profile) -> Unit,
    onEnterProfile: (Profile) -> Unit,
    modifier: Modifier = Modifier,
    editTileColor: Color = TileGrey,
) {
    val words = seen.words
    val avatarShape = RoundedCornerShape(10.8.dp)
    val canAdd = profiles.size < profilesMax
    val activeIsKids = seen.profiles.firstOrNull { it.id == seen.active }?.kids == true
    val showEditAction = !activeIsKids || manageMode

    // Cells to display in the 3-column grid:
    // When manageMode:
    //   profiles + (if canAdd AddTile) + DoneTile
    // When normal:
    //   profiles + (if !activeIsKids EditTile)
    val itemsCount = profiles.size + (if (manageMode && canAdd) 1 else 0) + (if (showEditAction) 1 else 0)
    val rows = (itemsCount + 2) / 3

    Column(
        modifier = modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        for (rowIndex in 0 until rows) {
            // From one row's faces to the next's: 121.3 on the reference. Larger type makes it more.
            Row(
                modifier = Modifier.heightIn(min = 121.3.dp),
                horizontalArrangement = Arrangement.spacedBy(40.dp),
                verticalAlignment = Alignment.Top,
            ) {
                for (colIndex in 0 until 3) {
                    val index = rowIndex * 3 + colIndex
                    if (index < itemsCount) {
                        when {
                            index < profiles.size -> {
                                val person = profiles[index]
                                ProfileTile(
                                    seen = seen,
                                    person = person,
                                    manageMode = manageMode,
                                    avatarShape = avatarShape,
                                    onClick = {
                                        if (manageMode) {
                                            onEditProfile(person)
                                        } else if (person.hasPin) {
                                            onPickPin(person)
                                        } else {
                                            onEnterProfile(person)
                                        }
                                    },
                                )
                            }
                            manageMode && canAdd && index == profiles.size -> {
                                // Add Profile tile
                                ActionTile(
                                    avatarShape = avatarShape,
                                    iconRes = R.drawable.icon_plus,
                                    label = words["profile.add"].orEmpty(),
                                    iconSize = 28,
                                    tileColor = AddTile,
                                    onClick = onAddProfile,
                                )
                            }
                            else -> {
                                // Edit / Done tile
                                if (manageMode) {
                                    ActionTile(
                                        avatarShape = avatarShape,
                                        iconRes = R.drawable.icon_check,
                                        label = words["common.done"].orEmpty(),
                                        iconSize = 24,
                                        tileColor = editTileColor,
                                        onClick = onExitManage,
                                    )
                                } else {
                                    ActionTile(
                                        avatarShape = avatarShape,
                                        iconRes = R.drawable.icon_pencil,
                                        label = words["profiles.edit"].orEmpty(),
                                        iconSize = 23,
                                        tileColor = editTileColor,
                                        onClick = onEnterManage,
                                    )
                                }
                            }
                        }
                    } else {
                        // Invisible spacer cell to maintain 3-column alignment
                        Spacer(Modifier.width(72.dp))
                    }
                }
            }
        }
    }
}

/** One profile avatar tile with its name, kids badge, lock icon and manage overlay. */
@Composable
private fun ProfileTile(
    seen: Seen,
    person: Profile,
    manageMode: Boolean,
    avatarShape: RoundedCornerShape,
    onClick: () -> Unit,
) {
    val words = seen.words
    // The name is drawn under the face, so it is gathered rather than given again. A lock on the
    // profile is drawn as a padlock and nothing else, which is why it is said here: whoever cannot
    // see the padlock would otherwise reach the profile and be asked for a PIN with no warning.
    Column(
        modifier = Modifier
            .width(72.dp)
            .clickable(onClick = onClick)
            .then(
                if (!manageMode && person.hasPin) {
                    Modifier.says(words["say.profile_locked"].orEmpty().fill("name", person.name))
                } else {
                    Modifier.saysItsWords()
                },
            ),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            Modifier
                .size(72.dp)
                .shadow(8.dp, avatarShape)
                .clip(avatarShape),
            contentAlignment = Alignment.Center,
        ) {
            Face(
                person = person,
                server = seen.server,
                modifier = Modifier.fillMaxSize(),
                shape = avatarShape,
                fontSize = 32.sp,
            )

            // Kids badge in normal mode
            if (!manageMode && person.kids) {
                Box(
                    Modifier
                        .align(Alignment.BottomEnd)
                        .offset(x = (-4.7).dp, y = (-4.7).dp)
                        .background(Join, CircleShape)
                        .border(0.75.dp, Color.White, CircleShape)
                        .padding(horizontal = 4.dp, vertical = 1.5.dp),
                ) {
                    Text(
                        words["profile.badge.kids"] ?: "kids",
                        color = Color.White,
                        fontSize = 8.sp,
                        lineHeight = 10.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }

            // In manage mode: dim avatar and show white pencil icon in center
            if (manageMode) {
                Box(
                    Modifier
                        .fillMaxSize()
                        .background(Color.Black.copy(alpha = 0.5f))
                        .decoration(),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painterResource(R.drawable.icon_pencil),
                        null,
                        Modifier.size(26.dp),
                        tint = Color.White,
                    )
                }
            }
        }

        Spacer(Modifier.height(NAME_GAP))

        Text(
            person.name,
            color = Color.White,
            fontSize = 14.sp,
            lineHeight = 17.sp,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )

        if (!manageMode && person.hasPin) {
            Spacer(Modifier.height(2.dp))
            // Said by the tile above, as its whole label.
            Icon(
                painterResource(R.drawable.icon_locked),
                null,
                Modifier.size(12.dp).decoration(),
                tint = Color.White.copy(alpha = 0.8f),
            )
        }
    }
}

/** Action tile for Add Profile or Edit / Done. */
@Composable
private fun ActionTile(
    avatarShape: RoundedCornerShape,
    iconRes: Int,
    label: String,
    iconSize: Int,
    tileColor: Color,
    onClick: () -> Unit,
) {
    Column(
        modifier = Modifier
            .width(72.dp)
            .clickable(onClick = onClick)
            .saysItsWords(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            Modifier
                .size(72.dp)
                .clip(avatarShape)
                .background(tileColor),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                painterResource(iconRes),
                null,
                Modifier.size(iconSize.dp),
                tint = Color.White,
            )
        }

        Spacer(Modifier.height(NAME_GAP))

        Text(
            label,
            color = Color.White,
            fontSize = 14.sp,
            lineHeight = 17.sp,
            fontWeight = FontWeight.Normal,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}
