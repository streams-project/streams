package streams.tv

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.viewinterop.AndroidView
import streams.ports.ActionCommand
import streams.ports.CommandRemind
import contract.v1.TitleDetail
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.ref
import streams.tv.reminder.Ask
import streams.tv.reminder.Coming
import streams.tv.reminder.ReminderView

/**
 * The reminder panel, over a title that has not arrived yet.
 *
 * The title page passes in its loaded detail. The panel uses the shell to update the reminder.
 */
@Composable
fun ReminderPage(
    shell: Shell,
    seen: Seen,
    data: TitleDetail,
    reminded: Boolean,
    turned: (Boolean) -> Unit,
    close: () -> Unit,
) {
    // A title already here has no `available_from` and nothing to be reminded of. `Coming.known()`
    // answers false for it and the panel draws no question, which is the same condition the phone's
    // button hangs on (`phone/title/Title.kt:300-301`).
    val posterWidePx = with(LocalDensity.current) { ReminderView.POSTER_WIDE.ref.roundToPx() }
    val coming = Coming.from(data, reminded, posterWidePx)
    // The question keeps which line the remote is on across a turn, which is `Ask.arrived`'s whole
    // point: the answer that comes back from setting a reminder is this panel with the words on the
    // first line the other way, and a focus reset by it would move under the viewer's hand.
    val ask = remember(data.title) { Ask(coming) }
    val pictures = remember(shell) { ShellArt(shell) }

    Box(Modifier.fillMaxSize()) {
        AndroidView(
            factory = { context -> ReminderView(context, pictures) },
            modifier = Modifier.fillMaxSize(),
        ) { view ->
            view.mirror(seen.rtl)
            view.speak(seen.words)
            view.asks(object : ReminderView.Asked {
                override fun turn(title: Coming, on: Boolean) {
                    // The panel has already drawn it turned. What is left is the command, and
                    // telling the page behind, so the line that opened this panel says the same
                    // thing when the viewer comes back to it.
                    turned(on)
                    shell.act(ActionCommand(CommandRemind(on = on, title = data.title)))
                }

                override fun leave() = close()
            })
            view.show(ask, coming)
        }
    }
}
