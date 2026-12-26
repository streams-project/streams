package streams.tv

import contract.v1.NavItem
import contract.v1.RouteTarget
import contract.v1.ScreenName
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.Target
import contract.v1.Tile
import contract.v1.TitleKey
import streams.ports.titleKey

internal fun keyOf(text: String): TitleKey = requireNotNull(titleKey(text))

internal fun tile(name: String, title: TitleKey): Tile =
    Tile.newBuilder().setName(name).setTitle(title).build()

internal fun section(id: String, kind: SectionKind, title: String? = null, tiles: List<Tile>): Section =
    Section.newBuilder().setId(id).setKind(kind).apply { title?.let(::setTitle) }.addAllTiles(tiles).build()

internal fun tab(id: String, label: String, screen: ScreenName): NavItem =
    NavItem.newBuilder().setId(id).setLabel(label).setScreen(screen).build()

internal fun route(target: Target, screen: ScreenName? = null, title: TitleKey? = null): RouteTarget =
    RouteTarget.newBuilder().setTarget(target).apply {
        screen?.let(::setScreen)
        title?.let(::setTitle)
    }.build()
