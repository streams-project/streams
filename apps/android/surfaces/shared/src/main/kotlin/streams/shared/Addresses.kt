package streams.shared

import contract.Address
import contract.v1.ScreenName
import contract.v1.Tile
import contract.v1.TitleKey
import contract.v1.TitleKind
import streams.ports.text

/** A title's page. */
fun titleAddress(key: TitleKey) = Address.TITLE + key.text.replace(':', '-')

/** Where a title plays. */
fun watchAddress(key: TitleKey) = Address.WATCH + key.text.replace(':', '/')

/** A tab's page, from the screen name the server gives it. */
fun tabAddress(screen: ScreenName) = Address.of(screen.text)

fun tabAddress(screen: String) = Address.of(screen)

/** True for a series. */
fun Tile.isSeries() = title.kind == TitleKind.TITLE_KIND_TV
