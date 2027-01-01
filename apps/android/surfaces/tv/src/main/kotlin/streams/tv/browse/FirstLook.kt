package streams.tv

import android.content.Context
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import streams.ports.Shell
import streams.ports.Stop
import streams.ports.Want
import streams.ports.titleKey
import streams.shared.DetailStore
import streams.shared.keepDetail
import streams.tv.browse.Ahead
import streams.tv.browse.Place
import streams.tv.views.Ref

/**
 * Whether everything the page shows now is there: its rows, the words of the title on top, and every
 * picture, painted or given up. The opening waits for it, and so does the reading ahead, so that what
 * is on screen is never behind what may come next.
 *
 * Main thread only. It is a flow and not Compose state because pictures are asked for while Compose
 * is drawing the page, which would then be drawn again for each one that arrives.
 */
internal class FirstLook {
    private val whole = MutableStateFlow(false)
    val settled: StateFlow<Boolean> = whole

    private var open = 0
    private var placed = false
    private var told = false

    /** One picture is being read. Call what it returns when that is over, however it ends. */
    fun reading(): () -> Unit {
        open += 1
        say()
        var over = false
        return {
            if (!over) {
                over = true
                open -= 1
                say()
            }
        }
    }

    /** The rows are on the page, and every picture of them has been asked for. */
    fun placed() {
        placed = true
        say()
    }

    /** What is known about the title on top is on the page, its drawn name asked for too. */
    fun told() {
        told = true
        say()
    }

    private fun say() {
        whole.value = placed && told && open == 0
    }
}

/** How long the remote rests before the next press is read for, so that holding an arrow reads nothing. */
internal const val REST_MS = 120L

/** Reads what one more press would show, until the remote moves. */
internal suspend fun readAhead(shell: Shell, store: DetailStore, place: Place, context: Context) {
    val reads = mutableListOf<Stop>()
    try {
        Ahead.of(place).forEach { one ->
            reads += shell.pictures.fetch(Want(one.url, Ref.px(context, one.wide), Ref.px(context, one.high))) {}
        }
        Ahead.title(place)?.let(::titleKey)?.let { keepDetail(shell, store, it) }
        awaitCancellation()
    } finally {
        reads.forEach(Stop::stop)
    }
}
