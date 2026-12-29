package streams.adapters

import com.sun.net.httpserver.HttpServer
import contract.v1.TransferFile
import contract.v1.TransferState
import java.io.File
import java.net.HttpURLConnection
import java.net.InetSocketAddress
import java.net.URI
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.CountDownLatch
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** The line of downloads over a real connection to a server on this machine. */
class DownloadLineTest {
    @get:Rule
    val temp = TemporaryFolder()

    private val payload = ByteArray(3_000_000) { (it * 31 + 7).toByte() }
    private val asked = CopyOnWriteArrayList<String>()
    private val said = CopyOnWriteArrayList<Triple<String, TransferState, Long?>>()

    /** Holds the rest of a body back until the test lets it go. */
    private var gate = CountDownLatch(0)
    private var refuseWith = 0
    private val pool = java.util.concurrent.Executors.newCachedThreadPool()
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
        executor = pool
        createContext("/") { exchange ->
            val range = exchange.requestHeaders.getFirst("Range")
            asked += exchange.requestURI.path + (range?.let { " from" } ?: "")
            if (refuseWith != 0) {
                exchange.sendResponseHeaders(refuseWith, -1)
                exchange.close()
                return@createContext
            }
            val from = range?.removePrefix("bytes=")?.removeSuffix("-")?.toInt() ?: 0
            exchange.responseHeaders.add("ETag", "\"one\"")
            if (from > 0) exchange.responseHeaders.add("Content-Range", "bytes $from-${payload.size - 1}/${payload.size}")
            exchange.sendResponseHeaders(if (from > 0) 206 else 200, (payload.size - from).toLong())
            runCatching {
                val half = maxOf(from, payload.size / 2)
                exchange.responseBody.write(payload, from, half - from)
                exchange.responseBody.flush()
                gate.await(10, TimeUnit.SECONDS)
                exchange.responseBody.write(payload, half, payload.size - half)
            }
            exchange.close()
        }
        start()
    }

    @Volatile
    private var reach = Reach.FREE
    private val folder by lazy { temp.newFolder("kept") }
    private fun files() = PrivateDownloads(
        folder,
        { url -> URL("http", "127.0.0.1", server.address.port, url.file).openConnection() as HttpURLConnection },
        {},
        { file -> URI("file", "", file.absolutePath, null).toString() },
    )

    private fun line() = DownloadLine(files(), { reach }, retryMs = 50, sayEveryMs = 0).also {
        it.listen { key, state, bytes -> said += Triple(key, state, bytes) }
    }

    private fun file(name: String, wifiOnly: Boolean = false, end: Long = System.currentTimeMillis() + 600_000, bytes: ByteArray = payload) =
        TransferFile.newBuilder().setUrl("https://mock.local/$name").setTotalBytes(bytes.size.toLong()).setExpiresAtMs(end)
            .setSha256(MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) })
            .setWifiOnly(wifiOnly).build()

    private fun until(what: String, holds: () -> Boolean) {
        val end = System.currentTimeMillis() + 10_000
        while (!holds()) {
            assertTrue("never came: $what; said ${said.map { it.first to it.second }.distinct()}", System.currentTimeMillis() < end)
            Thread.sleep(5)
        }
    }

    private fun last(key: String) = said.lastOrNull { it.first == key }?.second

    @After
    fun stop() {
        gate.countDown()
        server.stop(0)
        pool.shutdownNow()
    }

    @Test
    fun filesMoveOneAfterAnotherAndReportTheBytesThatCame() {
        val line = line()
        line.start("a", file("a"))
        line.start("b", file("b"))
        until("both whole") { last("a") == TransferState.TRANSFER_STATE_DONE && last("b") == TransferState.TRANSFER_STATE_DONE }
        assertEquals(listOf("/a", "/b"), asked)
        val bytes = said.filter { it.first == "a" }.mapNotNull { it.third }
        assertEquals(bytes.sorted(), bytes)
        assertTrue(bytes.first() < payload.size)
        assertEquals(payload.size.toLong(), bytes.last())
        assertNotNull(line.ready("a"))
        assertTrue(line.storage().used >= payload.size * 2L)
    }

    @Test
    fun aPauseStopsTheMovingFileAndTheRestComesFromWhereItStopped() {
        gate = CountDownLatch(1)
        val line = line()
        line.start("a", file("a"))
        until("half") { said.any { (it.third ?: 0) >= payload.size / 2 } }
        line.pause("a")
        gate.countDown()
        line.start("b", file("b"))
        until("the next one") { last("b") == TransferState.TRANSFER_STATE_DONE }
        assertEquals(TransferState.TRANSFER_STATE_RUNNING, last("a"))
        // The next grant has another address for the same bytes, as a signed one does.
        line.start("a", file("a-again"))
        until("whole") { last("a") == TransferState.TRANSFER_STATE_DONE }
        assertTrue("$asked", "/a-again from" in asked)
    }

    @Test
    fun wifiOnlyWaitsOnAMeteredConnectionAndGoesWhenItIsLetOrReachesWifi() {
        reach = Reach.METERED
        val line = line()
        line.start("a", file("a", wifiOnly = true))
        until("waiting") { last("a") == TransferState.TRANSFER_STATE_WAITING_WIFI }
        assertTrue(asked.isEmpty())
        line.start("a", file("a", wifiOnly = false))
        until("whole") { last("a") == TransferState.TRANSFER_STATE_DONE }

        line.start("b", file("b", wifiOnly = true))
        until("waiting") { last("b") == TransferState.TRANSFER_STATE_WAITING_WIFI }
        reach = Reach.FREE
        line.reached()
        until("whole") { last("b") == TransferState.TRANSFER_STATE_DONE }
    }

    @Test
    fun losingWifiHaltsAMovingFile() {
        gate = CountDownLatch(1)
        val line = line()
        line.start("a", file("a", wifiOnly = true))
        until("half") { said.any { (it.third ?: 0) >= payload.size / 2 } }
        reach = Reach.METERED
        line.reached()
        gate.countDown()
        until("waiting") { last("a") == TransferState.TRANSFER_STATE_WAITING_WIFI }
    }

    @Test
    fun withNoConnectionItWaitsAndALostOneIsTriedAgain() {
        reach = Reach.NONE
        val line = line()
        line.start("a", file("a"))
        until("waiting") { last("a") == TransferState.TRANSFER_STATE_WAITING_CONNECTION }
        refuseWith = 503
        reach = Reach.FREE
        line.reached()
        until("tried") { asked.size > 1 }
        assertEquals(TransferState.TRANSFER_STATE_WAITING_CONNECTION, said.last { it.second != TransferState.TRANSFER_STATE_RUNNING }.second)
        refuseWith = 0
        until("whole") { last("a") == TransferState.TRANSFER_STATE_DONE }
    }

    @Test
    fun aRefusedAddressIsStaleAndOtherBytesAreAFailure() {
        val line = line()
        refuseWith = 403
        line.start("a", file("a"))
        until("stale") { last("a") == TransferState.TRANSFER_STATE_STALE }
        refuseWith = 0
        line.start("b", file("b", bytes = payload.copyOf().also { it[9] = 0 }))
        until("failed") { last("b") == TransferState.TRANSFER_STATE_FAILED }
        assertEquals(null, line.ready("b"))
    }

    @Test
    fun aRestartSaysWhatIsHereRenewsItWithNoRequestAndARemovedOneIsGone() {
        line().start("a", file("a"))
        until("whole") { last("a") == TransferState.TRANSFER_STATE_DONE }
        said.clear()
        reach = Reach.NONE
        val next = line()
        assertEquals(listOf(Triple("a", TransferState.TRANSFER_STATE_DONE, payload.size.toLong())), said.toList())
        next.start("a", file("a", end = System.currentTimeMillis() + 900_000))
        until("renewed") { said.size == 2 }
        assertEquals(TransferState.TRANSFER_STATE_DONE, last("a"))
        assertEquals(1, asked.size)
        next.remove("a")
        until("gone") { folder.listFiles().orEmpty().isEmpty() }
        assertEquals(0L, next.storage().used)
    }

    @Test
    fun aFilePastItsEndIsNotOpened() {
        val line = line()
        line.start("a", file("a", end = System.currentTimeMillis() + 1_500))
        until("whole") { last("a") == TransferState.TRANSFER_STATE_DONE }
        assertNotNull(line.ready("a"))
        until("past its end") { line.ready("a") == null }
        assertTrue(folder.listFiles().orEmpty().any { it.name.endsWith(".media") })
    }
}
