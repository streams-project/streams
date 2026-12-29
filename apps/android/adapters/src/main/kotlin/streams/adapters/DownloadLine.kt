package streams.adapters

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import contract.v1.TransferFile
import contract.v1.TransferState
import streams.ports.Downloads
import streams.ports.Storage

/** What a download may use now. */
enum class Reach { NONE, METERED, FREE }

/**
 * One line of downloads, moved one after another in the order they were asked for. It says how each
 * is doing and decides nothing: what may be kept, and until when, comes with each order.
 */
class DownloadLine internal constructor(
    private val files: PrivateDownloads,
    private val reach: () -> Reach,
    private val retryMs: Long = RETRY_MS,
    private val sayEveryMs: Long = SAY_EVERY_MS,
) : Downloads {
    private val lock = Object()
    private val orders = LinkedHashMap<String, TransferFile>()
    private val removed = LinkedHashSet<String>()
    private var moving: String? = null
    private var wifiOnly = true
    private var worker: Thread? = null
    private var said = HashMap<String, TransferState>()

    /** Set when the one that moves must stop, for a pause, a removal or a connection it may not use. */
    @Volatile
    private var halt = false

    /** Moves whenever waiting has a reason to end. */
    private var stirs = 0

    @Volatile
    private var say: (String, TransferState, Long?) -> Unit = { _, _, _ -> }

    override fun listen(say: (key: String, state: TransferState, bytes: Long?) -> Unit) {
        this.say = say
        begin()
        val now = synchronized(lock) { HashMap(said) }
        files.whole().forEach { (key, bytes) -> if (key !in now) say(key, TransferState.TRANSFER_STATE_DONE, bytes) }
        now.forEach { (key, state) -> say(key, state, null) }
    }

    override fun quiet() {
        say = { _, _, _ -> }
    }

    override fun start(key: String, file: TransferFile) {
        synchronized(lock) {
            wifiOnly = file.wifiOnly
            orders[key] = file
            stir()
        }
        begin()
    }

    override fun pause(key: String) = synchronized(lock) { drop(key) }

    override fun remove(key: String) {
        synchronized(lock) {
            drop(key)
            removed += key
            stir()
        }
        begin()
    }

    override fun ready(key: String): String? = files.ready(key)

    override fun storage() = Storage(files.used(), files.free(), files.total())

    /** The connection changed. */
    internal fun reached() = synchronized(lock) { stir() }

    private fun drop(key: String) {
        orders.remove(key)
        said.remove(key)
        if (moving == key) halt = true
    }

    private fun stir() {
        stirs += 1
        if (moving != null && waitingState() != null) halt = true
        lock.notifyAll()
    }

    private fun waitingState(): TransferState? = when (reach()) {
        Reach.NONE -> TransferState.TRANSFER_STATE_WAITING_CONNECTION
        Reach.METERED -> TransferState.TRANSFER_STATE_WAITING_WIFI.takeIf { wifiOnly }
        Reach.FREE -> null
    }

    private fun begin() = synchronized(lock) {
        if (worker == null) worker = Thread(::work, "downloads").apply { isDaemon = true; start() }
    }

    private fun tell(key: String, state: TransferState, bytes: Long? = null) {
        synchronized(lock) { if (key in orders) said[key] = state else return }
        say(key, state, bytes)
    }

    /** Every file in the line waits for the same thing. */
    private fun wait(state: TransferState, before: Int, ms: Long) {
        synchronized(lock) { orders.keys.toList() }.forEach { tell(it, state) }
        synchronized(lock) { if (stirs == before) lock.wait(ms) }
    }

    /** The file left the line, unless a newer order for it came in the meantime. */
    private fun leave(key: String, file: TransferFile, state: TransferState, bytes: Long?) {
        synchronized(lock) {
            if (orders[key] !== file) return
            orders.remove(key)
            said.remove(key)
        }
        say(key, state, bytes)
    }

    private fun work() {
        var again = 0
        while (true) {
            var gone = emptyList<String>()
            var next: Map.Entry<String, TransferFile>? = null
            var before = 0
            synchronized(lock) {
                moving = null
                while (removed.isEmpty() && orders.isEmpty()) lock.wait()
                gone = removed.toList()
                removed.clear()
                next = orders.entries.firstOrNull()?.let { java.util.AbstractMap.SimpleEntry(it.key, it.value) }
                moving = next?.key
                halt = false
                before = stirs
            }
            gone.forEach(files::remove)
            val (key, file) = next ?: continue
            if (files.renew(key, file)) {
                leave(key, file, TransferState.TRANSFER_STATE_DONE, file.totalBytes)
                continue
            }
            val waiting = synchronized(lock) { waitingState() }
            if (waiting != null) {
                wait(waiting, before, 0)
                continue
            }
            tell(key, TransferState.TRANSFER_STATE_RUNNING)
            var lastSaid = 0L
            val moved = files.fetch(key, file, { halt }) { bytes ->
                val now = System.nanoTime() / 1_000_000
                if (now - lastSaid >= sayEveryMs) {
                    lastSaid = now
                    tell(key, TransferState.TRANSFER_STATE_RUNNING, bytes)
                }
            }
            if (moved != Moved.AGAIN) again = 0
            when (moved) {
                Moved.WHOLE -> leave(key, file, TransferState.TRANSFER_STATE_DONE, file.totalBytes)
                Moved.STALE -> leave(key, file, TransferState.TRANSFER_STATE_STALE, null)
                Moved.NO_ROOM -> leave(key, file, TransferState.TRANSFER_STATE_NO_ROOM, null)
                Moved.FAILED -> leave(key, file, TransferState.TRANSFER_STATE_FAILED, null)
                Moved.STOPPED -> Unit
                Moved.AGAIN -> if (++again > AGAIN_MAX) {
                    again = 0
                    leave(key, file, TransferState.TRANSFER_STATE_FAILED, null)
                }
                Moved.LOST -> wait(TransferState.TRANSFER_STATE_WAITING_CONNECTION, before, retryMs)
            }
        }
    }

    companion object {
        private const val RETRY_MS = 10_000L
        private const val SAY_EVERY_MS = 1_000L
        private const val AGAIN_MAX = 2

        @Volatile
        private var one: DownloadLine? = null

        /** The one line of this process, which outlives any screen. */
        fun of(context: Context): DownloadLine = one ?: synchronized(this) {
            one ?: run {
                val app = context.applicationContext
                val links = app.getSystemService(ConnectivityManager::class.java)
                val line = DownloadLine(PrivateDownloads(app), { reachOf(links) })
                val changed = object : ConnectivityManager.NetworkCallback() {
                    override fun onCapabilitiesChanged(network: android.net.Network, now: NetworkCapabilities) = line.reached()
                    override fun onLost(network: android.net.Network) = line.reached()
                }
                runCatching { links.registerDefaultNetworkCallback(changed) }
                line.also { one = it }
            }
        }

        private fun reachOf(links: ConnectivityManager): Reach {
            val now = links.activeNetwork?.let(links::getNetworkCapabilities) ?: return Reach.NONE
            return when {
                !now.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) -> Reach.NONE
                now.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) -> Reach.FREE
                else -> Reach.METERED
            }
        }
    }
}
