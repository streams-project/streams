// The wire types every family reads, made easy to name from Kotlin (decision 82). The types are the
// Java lite classes generated from platform/contract-proto/proto, read from Kotlin; this file only
// adds what a Kotlin caller would otherwise spell out with a builder each time.
package streams.ports

import com.google.protobuf.ByteString
import com.google.protobuf.InvalidProtocolBufferException
import com.google.protobuf.MessageLite
import contract.v1.Action
import contract.v1.CalendarDay
import contract.v1.Event
import contract.v1.ScreenName
import contract.v1.TitleKey
import contract.v1.TitleKind

/** A title key as the address bar and the screens write it: `movie:550`. */
val TitleKey.text: String
    get() = "${if (kind == TitleKind.TITLE_KIND_TV) "tv" else "movie"}:$id"

/** The route's screen name, as used in addresses and UI keys. */
val ScreenName.text: String
    get() = when (this) {
        ScreenName.UNRECOGNIZED, ScreenName.SCREEN_NAME_UNSPECIFIED -> ""
        else -> name.removePrefix("SCREEN_NAME_").lowercase().replace('_', '-')
    }

/** A packed calendar date rendered in the same ISO format as the JSON contract. */
val CalendarDay.text: String
    get() {
        val digits = ymd.toString().padStart(8, '0')
        return "${digits.substring(0, 4)}-${digits.substring(4, 6)}-${digits.substring(6)}"
    }

/** A title key read from `movie:550` or `tv:1399`; null for anything else. */
fun titleKey(text: String): TitleKey? {
    val kind = when (text.substringBefore(':', "")) {
        "movie" -> TitleKind.TITLE_KIND_MOVIE
        "tv" -> TitleKind.TITLE_KIND_TV
        else -> return null
    }
    val digits = text.substringAfter(':')
    if (digits.firstOrNull() !in '1'..'9' || digits.any { it !in '0'..'9' }) return null
    val id = digits.toIntOrNull() ?: return null
    return TitleKey.newBuilder().setKind(kind).setId(id.toLong()).build()
}

/** An answer read as one message, or null when the bytes are not one. A screen draws nothing then. */
inline fun <T : MessageLite> readOrNull(read: () -> T): T? =
    try {
        read()
    } catch (_: InvalidProtocolBufferException) {
        null
    }

fun bytesOf(bytes: ByteArray): ByteString = ByteString.copyFrom(bytes)

/** The events a host hands the core, built once here. */
object Events {
    fun address(address: String): Event =
        Event.newBuilder().setAddress(Event.Address.newBuilder().setAddress(address)).build()

    fun action(action: Action, id: String? = null): Event =
        Event.newBuilder().apply { id?.let(::setId) }
            .setAction(Event.ActionEvent.newBuilder().setAction(action)).build()
}

/** The actions a screen asks for, built once here. */
object Actions {
    fun pause(): Action = Action.newBuilder().setPause(Action.Pause.getDefaultInstance()).build()
}
