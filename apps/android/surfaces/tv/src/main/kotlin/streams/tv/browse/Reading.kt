package streams.tv

import contract.v1.BadgeKind
import contract.v1.ImageRole
import contract.v1.NavItem
import contract.v1.Profile
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.Tile
import contract.v1.TitleDetail
import streams.ports.Painted
import streams.ports.Picture
import streams.ports.Shell
import streams.ports.text
import streams.ports.Want
import streams.shared.tall
import streams.shared.wide
import streams.tv.browse.Art
import streams.tv.browse.Feed

/**
 * The pictures of a browse page, from the `Pictures` port.
 *
 * This is that port's first consumer anywhere in the application. Note 210 measured zero surface
 * calls to `shell.pictures` and recorded two consequences: `check_rings.py:117`'s exemption for
 * `io.coil-kt.coil3:coil-compose` stays load bearing while the port has no consumers, and the
 * television surface has no disk cache at all, because `shared/Loader.kt:21-23` never installs the
 * process loader on a television and the port's adapter is what owns the 64 MB cache.
 *
 * The adaptation is three lines and exists because `Pictures.fetch` takes a Kotlin function type and
 * `Want` has four parameters with defaults; wave 0's package S2 turns both into Java callable
 * shapes, and it owns `apps/android/ports`, which this package does not.
 */
internal class ShellArt(private val shell: Shell, private val look: FirstLook? = null) : Art.Source {
    override fun fetch(url: String, wide: Int, high: Int, done: Art.Done): Art.Stop {
        val over = look?.reading()
        val stop = shell.pictures.fetch(Want(url, wide, high, false)) { answer: Picture ->
            // `Painted.picture` is an `android.graphics.Bitmap`, which `CoilPictures.kt:86-87`
            // states as the port's bargain for this family. Anything else is no picture, and the
            // caller draws its plate instead of waiting for one that is not coming.
            done.painted((answer as? Painted)?.picture as? android.graphics.Bitmap)
            over?.invoke()
        }
        return Art.Stop {
            stop.stop()
            over?.invoke()
        }
    }
}

/** The picture for a tall place and for a wide one, as `shared/Art.kt` chooses them. */
internal fun cardOf(
    tile: Tile,
    words: Map<String, String>,
    tallWidthPx: Int = 0,
    wideWidthPx: Int = 0,
    ranked: Boolean = false,
): Feed.Card = Feed.Card(
    tile.title.text,
    tile.name,
    tall(tile.imagesList, tallWidthPx).orEmpty(),
    wide(tile.imagesList, wideWidthPx).orEmpty(),
    tile.imagesList.firstOrNull { it.role == ImageRole.IMAGE_ROLE_LOGO }?.url.orEmpty(),
    // A ranked row draws the place beside the tile, so the tile does not repeat it.
    tile.badgesList.filterNot { ranked && it.kind == BadgeKind.BADGE_KIND_RANKED }.map { badgeLabel(it, words) }.filter { it.isNotEmpty() }.toTypedArray(),
    if (tile.hasPercent()) tile.percent else 0,
    if (tile.hasEpisode()) tile.episode.season else 0,
    if (tile.hasEpisode()) tile.episode.episode else 0,
)

private fun rowKindOf(kind: SectionKind): Feed.Row.Kind = when (kind) {
    SectionKind.SECTION_KIND_RANKED -> Feed.Row.Kind.RANKED
    SectionKind.SECTION_KIND_CONTINUE -> Feed.Row.Kind.CONTINUE
    else -> Feed.Row.Kind.STANDARD
}

private fun rowOf(section: Section, words: Map<String, String>, tallWidthPx: Int, wideWidthPx: Int): Feed.Row = Feed.Row(
    section.id,
    section.title.orEmpty(),
    rowKindOf(section.kind),
    section.tilesList.map { cardOf(it, words, tallWidthPx, wideWidthPx, section.kind == SectionKind.SECTION_KIND_RANKED) },
)

/**
 * Everything a page of rows draws, flattened.
 *
 * The caller selects rows and a lead before this function prepares the view data.
 */
internal fun feedOf(
    tabs: List<NavItem>,
    active: Int,
    person: Profile?,
    server: String,
    rows: List<Section>,
    lead: Tile?,
    words: Map<String, String>,
    empty: String,
    unread: Int,
    tallWidthPx: Int = 0,
    wideWidthPx: Int = 0,
    heroWidthPx: Int = 0,
): Feed = Feed(
    tabs.map { Feed.Tab(it.label, it.screen.text) },
    active,
    person?.let {
        Feed.Who(
            it.name,
            // `shared/Face.kt:35`: a picture is a path on the server or a whole address, and
            // anything else is no picture. Made absolute here, once, so the Java holds no rule
            // about what a server address looks like.
            it.avatar?.let { a ->
                when {
                    a.startsWith("/") -> server + a
                    a.startsWith("http") -> a
                    else -> ""
                }
            }.orEmpty(),
            it.kids,
        )
    },
    server,
    rows.map { rowOf(it, words, tallWidthPx, wideWidthPx) },
    lead?.let { cardOf(it, words, tallWidthPx, if (heroWidthPx > 0) heroWidthPx else wideWidthPx) },
    empty,
    // The bell's count, as the server gave it. `core/Host.kt:278-283` fills `unreadNotifications`
    // from `GET /v1/notifications/count`; nothing on this surface counts it.
    unread,
)

/**
 * What is known about one title: its facts, its story, and its name drawn as a picture.
 *
 * The facts line is built by `parts/Facts.kt`'s own `facts`, not restated here, and that is note 210
 * section 3's rule: the CLDR plural table (`shared/Theme.kt:100-128`), the `{name}` filling with its
 * bidirectional isolates (`:66-67`) and the Arabic-Indic digits (`:86-96`) are called and never
 * copied, because a second statement of a language's plural forms is a second place for them to be
 * wrong. `platform/tools/check_patterns.py` exists to protect exactly that.
 */
internal fun storyOf(detail: TitleDetail?, lead: Tile?, words: Map<String, String>): Feed.Story? {
    if (detail == null) return null
    val logo = (lead?.imagesList.orEmpty() + detail.imagesList)
        .firstOrNull { it.role == ImageRole.IMAGE_ROLE_LOGO }
        ?.url
    val age = ageOf(detail, words)
    return Feed.Story(
        facts(detail, words).toTypedArray(),
        detail.overview.orEmpty(),
        logo.orEmpty(),
        age?.label.orEmpty(),
        age?.colours,
    )
}
