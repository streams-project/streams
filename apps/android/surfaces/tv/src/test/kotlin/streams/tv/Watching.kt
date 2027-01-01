package streams.tv

import contract.v1.Action
import contract.v1.DriverCommand
import contract.v1.DriverEvent
import contract.v1.Profile
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import streams.ports.NoPictures
import streams.ports.Pictures
import streams.ports.Player
import streams.ports.Reel
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.HttpReply
import streams.shared.parsing

/**
 * A shell a whole television screen can be composed against, and a record of what that screen did.
 *
 * The television twin of `phone/.../Showing.kt`, which cannot be imported: a test source set is not
 * published to another module's. Three deliberate differences, each for a thing a television screen
 * does that a phone screen does not.
 *
 * Pictures are [NoPictures], which refuses in the open, so a tile falls back to its words. That is
 * the state a screen reading test wants, because the words are the thing being read.
 *
 * Travel is recorded rather than refused. A screen draws controls that could travel, and a shell
 * that threw on one would be testing whichever control the test happened to touch first.
 *
 * [retry] is recorded too, and this is the difference that matters. On the phone it is
 * `error("a screen reading test is already connected")`, because no phone screen offers to reconnect.
 * The television's way out of an unreachable server is exactly that call, so a shell that refused it
 * would make the dead end untestable -- which is how it stayed unmeasured.
 *
 * Asks are held unanswered unless a test answers them, for the phone's reason: the gap between a
 * request and its answer is where screens are wrong, and a shell that closed it would pass a test
 * against broken code.
 */
internal class Watching(
    seen: Seen = Seen(),
    private val filmReel: Reel? = null,
    override val pictures: Pictures = NoPictures,
) : Shell {
    init {
        // An answer given to this shell is on the page when `waitForIdle` returns.
        parsing = Dispatchers.Unconfined
    }

    private val state = MutableStateFlow(seen)
    override val seen: StateFlow<Seen> = state

    /** What the screen asked the server for, in order. */
    val asks = mutableListOf<String>()

    /** Where the screen was told to travel, in order. "back" for a step back. */
    val went = mutableListOf<String>()

    /** Those of them that took this screen's place. */
    val swapped = mutableListOf<String>()

    /** How many times the screen asked to retry the bound server. */
    var retries = 0

    /** Everything the screen asked the core to do, in order. */
    val acted = mutableListOf<Action>()

    /** Everything the screen asked the player to do, in order. */
    val commanded = mutableListOf<DriverCommand>()

    private val replies = mutableListOf<Pair<String, (Int, ByteArray) -> Unit>>()

    /** Puts a new state in front of the screen, as the core would. */
    fun show(next: Seen) { state.value = next }

    override fun ask(path: String, reply: (status: Int, body: ByteArray) -> Unit) {
        asks += path
        replies += path to reply
    }

    /** Answers the oldest ask still waiting, as the server would. */
    fun answer(status: Int, body: ByteArray) {
        check(replies.isNotEmpty()) { "nothing was asked" }
        replies.removeAt(0).second(status, body)
    }

    /** Answers the oldest waiting ask whose path matches [predicate]. */
    fun answerWhere(status: Int, body: ByteArray, predicate: (String) -> Boolean) {
        val index = replies.indexOfFirst { predicate(it.first) }
        check(index >= 0) { "no pending ask matched among ${replies.map { it.first }}" }
        replies.removeAt(index).second(status, body)
    }

    /** Answers the newest waiting ask whose path matches [predicate]. */
    fun answerLatestWhere(status: Int, body: ByteArray, predicate: (String) -> Boolean) {
        val index = replies.indexOfLast { predicate(it.first) }
        check(index >= 0) { "no pending ask matched among ${replies.map { it.first }}" }
        replies.removeAt(index).second(status, body)
    }

    /**
     * A player that does nothing and refuses nothing. The player screen asks it for a picture and a
     * position while composing, so one that threw would stop a sweep at whichever screen reached it
     * first -- which is how a sweep comes to cover less than it claims.
     */
    override val player: Player = object : Player {
        override fun command(given: DriverCommand) { commanded += given }
        override fun listen(report: (Long, DriverEvent) -> Unit) = Unit
        // A real View, because that is what `Watch.kt` does with it:
        // `AndroidView({ shell.player.picture(it) as View })`. A fake returning `Any()` compiles,
        // satisfies the signature, and throws ClassCastException the moment the picture is drawn.
        override fun picture(context: Any): Any =
            android.view.View(context as android.content.Context)
        override fun now(): Long = 0
        override fun lift(share: Float) = Unit
        override fun wordsLook(size: Int, color: String, background: String) = Unit
    }

    /**
     * A reel that hands back a real `View` and plays nothing.
     *
     * It threw until 2026-11-14, on the stated ground that no screen reading test has a brand film.
     * That stopped being true the day a test composed the whole of `app/Television.kt` to prove a
     * route reaches its screen: the opening layer is drawn over every signed in screen and draws
     * the landing's film (`door/Door.kt`'s `Film`), so a reel that threw made every route in this
     * surface untestable -- which is how they came to be untested.
     *
     * A real `View` and not `Any()`, for the reason the player above gives: `Film` casts it.
     */
    private val viewReel: Reel = object : Reel {
        override fun picture(
            context: Any,
            url: String,
            loop: Boolean,
            ready: () -> Unit,
            ended: () -> Unit,
        ): Any = android.view.View(context as android.content.Context)
        override fun play(picture: Any, on: Boolean) = Unit
        override fun release(picture: Any) = Unit
        override fun hold(still: Boolean) = Unit
    }

    /** A test that brings its own reel gets it; every other gets the one above. */
    override val reel: Reel get() = filmReel ?: viewReel
    override fun go(address: String) { went += address }
    override fun swap(address: String) {
        went += address
        swapped += address
    }
    override fun back() { went += "back" }
    override fun retry() { retries += 1 }
    override fun act(action: Action) { acted += action }
    /** What every change is answered with. Without one a change is refused in the open, as below. */
    var changesAnswered: Int? = null

    /** For a test whose answer depends on what was sent, or has a body. Wins over [changesAnswered]. */
    var changeAnswer: ((path: String) -> HttpReply)? = null

    /** The changes the screen sent, in order, as "DELETE /v1/devices". */
    val sent = mutableListOf<String>()

    /** What went with each of them. */
    val bodies = mutableListOf<ByteArray>()

    override fun send(method: String, path: String, body: ByteArray, reply: (Int, ByteArray) -> Unit) {
        val answer = changeAnswer?.invoke(path)
            ?: HttpReply(changesAnswered ?: error("a screen reading test reads, it never sends"), ByteArray(0))
        sent += "$method $path"
        bodies += body
        reply(answer.status, answer.body)
    }
    override fun keep(profile: Profile) = Unit
    override fun keepAll(profiles: List<Profile>) = Unit
    override fun speak(language: String?) = Unit
    override fun refreshNotifications() = Unit
}
