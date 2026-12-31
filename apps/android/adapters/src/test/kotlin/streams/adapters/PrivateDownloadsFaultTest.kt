package streams.adapters

import com.sun.net.httpserver.HttpExchange
import com.sun.net.httpserver.HttpServer
import contract.v1.DownloadGrant
import contract.v1.EpisodeRef
import contract.v1.TitleKey
import contract.v1.TransferFile
import streams.ports.text
import streams.ports.titleKey
import java.io.File
import java.net.HttpURLConnection
import java.net.InetSocketAddress
import java.net.URI
import java.net.URL
import java.security.MessageDigest
import java.util.Base64
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class PrivateDownloadsFaultTest {
    @get:Rule
    val tempFolder = TemporaryFolder()

    private data class RecordedRequest(
        val path: String,
        val range: String?,
        val ifMatch: String?,
    )

    private fun startServer(handler: (HttpExchange, RecordedRequest) -> Unit): Pair<HttpServer, MutableList<RecordedRequest>> {
        val requests = CopyOnWriteArrayList<RecordedRequest>()
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/") { exchange ->
            val rec = RecordedRequest(
                path = exchange.requestURI.path,
                range = exchange.requestHeaders.getFirst("Range"),
                ifMatch = exchange.requestHeaders.getFirst("If-Match"),
            )
            requests.add(rec)
            handler(exchange, rec)
        }
        server.start()
        return server to requests
    }

    private fun newDownloads(folder: File, port: Int): PrivateDownloads {
        return PrivateDownloads(
            folder = folder,
            openConnection = { url ->
                val target = URL("http", "127.0.0.1", port, url.file)
                target.openConnection() as HttpURLConnection
            },
            syncDir = {},
            fileUri = { file -> URI("file", "", file.absolutePath, null).toString() },
        )
    }

    private fun sha256Hex(bytes: ByteArray): String =
        MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

    @Test
    fun startupPreservesLegacyAndUnreadableDownloadRecords() {
        val folder = tempFolder.newFolder()
        val scope = "https://example.invalid/account/profile"
        val title = "movie:101"
        val bytes = deterministicBytes(1024)
        val key = sha256Hex("$scope\n$title\n\n".toByteArray())
        val expires = System.currentTimeMillis() + 600_000L
        val encodedTitle = Base64.getEncoder().encodeToString(title.toByteArray())
        // Eight fields, including the empty season, episode and label from the old writer.
        val legacy = "$expires\n${sha256Hex(bytes)}\n${sha256Hex(scope.toByteArray())}\n${bytes.size}\n$encodedTitle\n\n\n"
        val media = File(folder, "$key.media").apply { writeBytes(bytes) }
        val record = File(folder, "$key.meta").apply { writeText(legacy) }
        val unreadable = File(folder, "unreadable.meta").apply { writeText("truncated") }
        val otherMedia = File(folder, "unreadable.media").apply { writeBytes(bytes) }

        assertTrue(newDownloads(folder, 0).whole().isEmpty())

        assertTrue("startup deleted the legacy film", media.isFile)
        assertEquals(legacy, record.readText())
        assertTrue("startup deleted the film with an unreadable record", otherMedia.isFile)
        assertEquals("truncated", unreadable.readText())
    }

    private fun deterministicBytes(size: Int, seed: Int = 7): ByteArray {
        val out = ByteArray(size)
        for (i in out.indices) {
            out[i] = ((i * 31 + seed) and 0xFF).toByte()
        }
        return out
    }

    private fun parseRangeStart(rangeHeader: String?): Int {
        assertNotNull("expected Range header on resume", rangeHeader)
        val raw = rangeHeader!!
        assertTrue("unexpected Range header: $raw", raw.startsWith("bytes=") && raw.endsWith("-"))
        return raw.removePrefix("bytes=").removeSuffix("-").toInt()
    }

    private data class Saved(val title: TitleKey, val episode: EpisodeRef?)

    private fun name(scope: String, title: TitleKey, episode: EpisodeRef?) =
        "$scope\n${title.text}\n${episode?.season ?: ""}\n${episode?.episode ?: ""}"

    private fun fileOf(grant: DownloadGrant): TransferFile = TransferFile.newBuilder()
        .setUrl(grant.url).setTotalBytes(grant.totalBytes).setSha256(grant.sha256).setExpiresAtMs(grant.expiresAtMs)
        .build()

    private fun PrivateDownloads.download(scope: String, grant: DownloadGrant): Boolean =
        fetch(name(scope, grant.title, grant.takeIf { it.hasEpisode() }?.episode), fileOf(grant)) == Moved.WHOLE

    private fun PrivateDownloads.ready(scope: String, title: TitleKey, episode: EpisodeRef?) = ready(name(scope, title, episode))

    private fun PrivateDownloads.remove(scope: String, title: TitleKey, episode: EpisodeRef?) = remove(name(scope, title, episode))

    private fun PrivateDownloads.list(scope: String): List<Saved> = whole().keys.map { it.split('\n') }
        .filter { it[0] == scope }
        .map { (_, title, season, number) ->
            val episode = season.toIntOrNull()?.let { EpisodeRef.newBuilder().setSeason(it).setEpisode(number.toInt()).build() }
            Saved(tk(title), episode)
        }

    private fun tk(raw: String): TitleKey = requireNotNull(titleKey(raw))

    private fun grantFor(
        title: TitleKey,
        payload: ByteArray,
        path: String = "/media.mp4",
        episode: EpisodeRef? = null,
        profileId: String = "profile-a",
        expiresAtMs: Long = System.currentTimeMillis() + 600_000L,
    ): DownloadGrant = DownloadGrant.newBuilder()
        .setTitle(title)
        .apply { episode?.let(::setEpisode) }
        .setProfileId(profileId)
        .setUrl("https://mock.local$path")
        .setTotalBytes(payload.size.toLong())
        .setSha256(sha256Hex(payload))
        .setExpiresAtMs(expiresAtMs)
        .build()

    @Test
    fun happyPathSaveVerifyReopenAndLibraryListing() {
        val folder = tempFolder.newFolder("happy")
        val movieBytes = deterministicBytes(64 * 1024, seed = 1)
        val epBytes = deterministicBytes(32 * 1024, seed = 2)
        val (server, _) = startServer { exchange, rec ->
            val body = if (rec.path == "/ep.mp4") epBytes else movieBytes
            exchange.responseHeaders.add("ETag", "\"happy-1\"")
            exchange.sendResponseHeaders(200, body.size.toLong())
            exchange.responseBody.use { it.write(body) }
        }
        try {
            val dl = newDownloads(folder, server.address.port)
            val movieTitle = tk("movie:27205")
            val epTitle = tk("tv:1396")
            val epRef = EpisodeRef.newBuilder().setSeason(1).setEpisode(2).build()

            assertTrue(dl.download("profile-a", grantFor(movieTitle, movieBytes, "/movie.mp4")))
            assertTrue(dl.download("profile-a", grantFor(epTitle, epBytes, "/ep.mp4", episode = epRef)))

            val movieUri = dl.ready("profile-a", movieTitle, null)
            assertNotNull(movieUri)
            assertTrue(movieUri!!.startsWith("file:///"))
            val savedFile = File(URI(movieUri))
            assertEquals(sha256Hex(movieBytes), sha256Hex(savedFile.readBytes()))

            val listed = dl.list("profile-a")
            assertEquals(2, listed.size)
            val savedMovie = listed.first { it.title == movieTitle }
            assertNull(savedMovie.episode)
            val savedEp = listed.first { it.title == epTitle }
            assertEquals(epRef, savedEp.episode)

            // Reject insecure http:// or credentialed URLs even in test wrapper.
            val badHttp = grantFor(movieTitle, movieBytes).toBuilder().setUrl("http://mock.local/movie.mp4").build()
            assertFalse(dl.download("profile-a", badHttp))
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun midTransferDropPersistsResumeCheckpointAndResumesWithRangeAndIfMatch() {
        val folder = tempFolder.newFolder("resume-ok")
        val payload = deterministicBytes(1_400_000, seed = 11) // > 1 MiB checkpoint
        val calls = AtomicInteger(0)
        val (server, requests) = startServer { exchange, rec ->
            val attempt = calls.incrementAndGet()
            exchange.responseHeaders.add("ETag", "\"strong-v1\"")
            if (attempt == 1) {
                // Promise full length, send 1_150_000 bytes (crosses 1 MiB checkpoint), then drop.
                exchange.sendResponseHeaders(200, payload.size.toLong())
                runCatching {
                    exchange.responseBody.write(payload, 0, 1_150_000)
                    exchange.responseBody.flush()
                }
                exchange.close()
            } else {
                val offset = parseRangeStart(rec.range)
                assertTrue("checkpoint offset should be >= 1 MiB, got $offset", offset >= 1_048_576 && offset < payload.size)
                assertEquals("\"strong-v1\"", rec.ifMatch)
                val remaining = payload.size - offset
                exchange.responseHeaders.add("Content-Range", "bytes $offset-${payload.size - 1}/${payload.size}")
                exchange.sendResponseHeaders(206, remaining.toLong())
                exchange.responseBody.use { it.write(payload, offset, remaining) }
            }
        }
        try {
            val dl = newDownloads(folder, server.address.port)
            val title = tk("movie:603")
            val grant = grantFor(title, payload, "/matrix.mp4")

            assertFalse(dl.download("profile-a", grant))
            assertNull(dl.ready("profile-a", title, null))
            assertEquals(1, folder.listFiles().orEmpty().count { it.name.endsWith(".part") })
            assertEquals(1, folder.listFiles().orEmpty().count { it.name.endsWith(".resume") })

            assertTrue(dl.download("profile-a", grant))
            assertEquals(2, requests.size)
            val uri = dl.ready("profile-a", title, null)
            assertNotNull(uri)
            assertEquals(sha256Hex(payload), sha256Hex(File(URI(uri!!)).readBytes()))
            assertEquals(0, folder.listFiles().orEmpty().count { it.name.endsWith(".part") || it.name.endsWith(".resume") })
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun wrongContentRangeOrUnexpected200OnResumeDiscardsPartialSafely() {
        val folder = tempFolder.newFolder("bad-range")
        val payload = deterministicBytes(1_300_000, seed = 23)
        val calls = AtomicInteger(0)
        val (server, requests) = startServer { exchange, rec ->
            when (calls.incrementAndGet()) {
                1 -> {
                    exchange.responseHeaders.add("ETag", "\"v1\"")
                    exchange.sendResponseHeaders(200, payload.size.toLong())
                    runCatching { exchange.responseBody.write(payload, 0, 1_120_000); exchange.responseBody.flush() }
                    exchange.close()
                }
                2 -> {
                    // Wrong 206 Content-Range must discard .part and .resume.
                    val offset = parseRangeStart(rec.range)
                    exchange.responseHeaders.add("ETag", "\"v1\"")
                    exchange.responseHeaders.add("Content-Range", "bytes 0-${payload.size - 1}/${payload.size}")
                    exchange.sendResponseHeaders(206, (payload.size - offset).toLong())
                    exchange.responseBody.use { it.write(payload, offset, payload.size - offset) }
                }
                3 -> {
                    // Fresh attempt after discard (must NOT send Range), drop again to test 200-on-resume.
                    assertNull(rec.range)
                    exchange.responseHeaders.add("ETag", "\"v1\"")
                    exchange.sendResponseHeaders(200, payload.size.toLong())
                    runCatching { exchange.responseBody.write(payload, 0, 1_120_000); exchange.responseBody.flush() }
                    exchange.close()
                }
                4 -> {
                    // Unexpected 200 OK instead of 206 Partial Content must discard .part and .resume.
                    assertNotNull(rec.range)
                    exchange.responseHeaders.add("ETag", "\"v1\"")
                    exchange.sendResponseHeaders(200, payload.size.toLong())
                    exchange.responseBody.use { it.write(payload) }
                }
                else -> {
                    // Next retry starts cleanly from byte 0 with no Range and succeeds.
                    assertNull(rec.range)
                    exchange.responseHeaders.add("ETag", "\"v1\"")
                    exchange.sendResponseHeaders(200, payload.size.toLong())
                    exchange.responseBody.use { it.write(payload) }
                }
            }
        }
        try {
            val dl = newDownloads(folder, server.address.port)
            val grant = grantFor(tk("movie:101"), payload)

            assertFalse(dl.download("p1", grant))
            assertEquals(1, folder.listFiles().orEmpty().count { it.name.endsWith(".part") })

            assertFalse(dl.download("p1", grant))
            assertEquals(0, folder.listFiles().orEmpty().count { it.name.endsWith(".part") || it.name.endsWith(".resume") })

            assertFalse(dl.download("p1", grant))
            assertEquals(1, folder.listFiles().orEmpty().count { it.name.endsWith(".part") })

            assertFalse(dl.download("p1", grant))
            assertEquals(0, folder.listFiles().orEmpty().count { it.name.endsWith(".part") || it.name.endsWith(".resume") })

            assertTrue(dl.download("p1", grant))
            assertEquals(5, requests.size)
            val uri = dl.ready("p1", tk("movie:101"), null)!!
            assertEquals(sha256Hex(payload), sha256Hex(File(URI(uri)).readBytes()))
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun strongEtagChange412OrMismatchedEtagDiscardsPartialCleanly() {
        val folder = tempFolder.newFolder("etag-change")
        val payload = deterministicBytes(1_250_000, seed = 31)
        val calls = AtomicInteger(0)
        val (server, _) = startServer { exchange, rec ->
            when (calls.incrementAndGet()) {
                1 -> {
                    exchange.responseHeaders.add("ETag", "\"old-etag\"")
                    exchange.sendResponseHeaders(200, payload.size.toLong())
                    runCatching { exchange.responseBody.write(payload, 0, 1_100_000); exchange.responseBody.flush() }
                    exchange.close()
                }
                2 -> {
                    assertEquals("\"old-etag\"", rec.ifMatch)
                    exchange.sendResponseHeaders(412, -1)
                }
                3 -> {
                    assertNull(rec.range)
                    exchange.responseHeaders.add("ETag", "\"old-etag-2\"")
                    exchange.sendResponseHeaders(200, payload.size.toLong())
                    runCatching { exchange.responseBody.write(payload, 0, 1_100_000); exchange.responseBody.flush() }
                    exchange.close()
                }
                else -> {
                    // Server returns 206 with a DIFFERENT strong ETag.
                    val offset = parseRangeStart(rec.range)
                    assertEquals("\"old-etag-2\"", rec.ifMatch)
                    exchange.responseHeaders.add("ETag", "\"new-etag-3\"")
                    exchange.responseHeaders.add("Content-Range", "bytes $offset-${payload.size - 1}/${payload.size}")
                    exchange.sendResponseHeaders(206, (payload.size - offset).toLong())
                    exchange.responseBody.use { it.write(payload, offset, payload.size - offset) }
                }
            }
        }
        try {
            val dl = newDownloads(folder, server.address.port)
            val grant = grantFor(tk("movie:202"), payload)

            assertFalse(dl.download("p1", grant))
            assertEquals(1, folder.listFiles().orEmpty().count { it.name.endsWith(".resume") })

            assertFalse(dl.download("p1", grant))
            assertEquals(0, folder.listFiles().orEmpty().count { it.name.endsWith(".part") || it.name.endsWith(".resume") })

            assertFalse(dl.download("p1", grant))
            assertEquals(1, folder.listFiles().orEmpty().count { it.name.endsWith(".resume") })

            assertFalse(dl.download("p1", grant))
            assertEquals(0, folder.listFiles().orEmpty().count { it.name.endsWith(".part") || it.name.endsWith(".resume") })
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun weakOrMissingEtagAllowsFullDownloadAndRefusesPartialResume() {
        val folder = tempFolder.newFolder("weak-etag")
        val payload = deterministicBytes(1_200_000, seed = 41)
        val calls = AtomicInteger(0)
        val (server, requests) = startServer { exchange, rec ->
            when (calls.incrementAndGet()) {
                1 -> {
                    // Weak ETag: drop past checkpoint must NOT write .resume.
                    exchange.responseHeaders.add("ETag", "W/\"weak-1\"")
                    exchange.sendResponseHeaders(200, payload.size.toLong())
                    runCatching { exchange.responseBody.write(payload, 0, 1_100_000); exchange.responseBody.flush() }
                    exchange.close()
                }
                2 -> {
                    // Missing ETag: full download allowed, no Range header sent.
                    assertNull(rec.range)
                    assertNull(rec.ifMatch)
                    exchange.sendResponseHeaders(200, payload.size.toLong())
                    exchange.responseBody.use { it.write(payload) }
                }
                else -> {
                    // Full download with weak ETag also succeeds.
                    assertNull(rec.range)
                    exchange.responseHeaders.add("ETag", "W/\"weak-2\"")
                    exchange.sendResponseHeaders(200, payload.size.toLong())
                    exchange.responseBody.use { it.write(payload) }
                }
            }
        }
        try {
            val dl = newDownloads(folder, server.address.port)
            val t1 = tk("movie:301")
            val t2 = tk("movie:302")

            assertFalse(dl.download("p1", grantFor(t1, payload)))
            assertEquals(0, folder.listFiles().orEmpty().count { it.name.endsWith(".resume") })

            assertTrue(dl.download("p1", grantFor(t1, payload)))
            assertTrue(dl.download("p1", grantFor(t2, payload)))
            assertEquals(3, requests.size)
            assertTrue(requests.all { it.range == null && it.ifMatch == null })
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun appRestartFreshInstanceResumesAndListsProperly() {
        val folder = tempFolder.newFolder("restart")
        val donePayload = deterministicBytes(16 * 1024, seed = 51)
        val resumePayload = deterministicBytes(1_300_000, seed = 52)
        val resumeCalls = AtomicInteger(0)

        val (server, requests) = startServer { exchange, rec ->
            if (rec.path == "/done.mp4") {
                exchange.responseHeaders.add("ETag", "\"done-etag\"")
                exchange.sendResponseHeaders(200, donePayload.size.toLong())
                exchange.responseBody.use { it.write(donePayload) }
            } else if (resumeCalls.incrementAndGet() == 1) {
                exchange.responseHeaders.add("ETag", "\"restart-etag\"")
                exchange.sendResponseHeaders(200, resumePayload.size.toLong())
                runCatching { exchange.responseBody.write(resumePayload, 0, 1_100_000); exchange.responseBody.flush() }
                exchange.close()
            } else {
                val offset = parseRangeStart(rec.range)
                assertTrue("checkpoint offset should be >= 1 MiB, got $offset", offset >= 1_048_576 && offset < resumePayload.size)
                assertEquals("\"restart-etag\"", rec.ifMatch)
                exchange.responseHeaders.add("ETag", "\"restart-etag\"")
                exchange.responseHeaders.add("Content-Range", "bytes $offset-${resumePayload.size - 1}/${resumePayload.size}")
                exchange.sendResponseHeaders(206, (resumePayload.size - offset).toLong())
                exchange.responseBody.use { it.write(resumePayload, offset, resumePayload.size - offset) }
            }
        }
        try {
            val doneTitle = tk("movie:401")
            val resumeTitle = tk("movie:402")

            // First app process instance.
            val firstInstance = newDownloads(folder, server.address.port)
            assertTrue(firstInstance.download("profile-a", grantFor(doneTitle, donePayload, "/done.mp4")))
            assertFalse(firstInstance.download("profile-a", grantFor(resumeTitle, resumePayload, "/resume.mp4")))

            // Simulated cold restart: brand-new PrivateDownloads instance on the same directory.
            val restartedInstance = newDownloads(folder, server.address.port)
            val beforeResumeList = restartedInstance.list("profile-a")
            assertEquals(1, beforeResumeList.size)
            assertEquals(doneTitle, beforeResumeList[0].title)
            assertNotNull(restartedInstance.ready("profile-a", doneTitle, null))
            assertNull(restartedInstance.ready("profile-a", resumeTitle, null))

            assertTrue(restartedInstance.download("profile-a", grantFor(resumeTitle, resumePayload, "/resume.mp4")))
            assertEquals(2, restartedInstance.list("profile-a").size)
            assertNotNull(restartedInstance.ready("profile-a", resumeTitle, null))
            assertTrue(parseRangeStart(requests.last().range) >= 1_048_576)
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun profileSwitchIsolatesUnfinishedAndCompletedDownloadsStrictly() {
        val folder = tempFolder.newFolder("profile-isolation")
        val donePayload = deterministicBytes(24 * 1024, seed = 61)
        val partPayload = deterministicBytes(1_250_000, seed = 62)
        val partCalls = AtomicInteger(0)

        val (server, requests) = startServer { exchange, rec ->
            if (rec.path == "/a-done.mp4") {
                exchange.responseHeaders.add("ETag", "\"a-done\"")
                exchange.sendResponseHeaders(200, donePayload.size.toLong())
                exchange.responseBody.use { it.write(donePayload) }
            } else if (partCalls.incrementAndGet() == 1) {
                exchange.responseHeaders.add("ETag", "\"a-part\"")
                exchange.sendResponseHeaders(200, partPayload.size.toLong())
                runCatching { exchange.responseBody.write(partPayload, 0, 1_100_000); exchange.responseBody.flush() }
                exchange.close()
            } else {
                // Profile B requesting the SAME title/grant must NOT send Range from Profile A's .resume.
                assertNull(rec.range)
                assertNull(rec.ifMatch)
                exchange.responseHeaders.add("ETag", "\"a-part\"")
                exchange.sendResponseHeaders(200, partPayload.size.toLong())
                exchange.responseBody.use { it.write(partPayload) }
            }
        }
        try {
            val dl = newDownloads(folder, server.address.port)
            val completedTitle = tk("movie:501")
            val sharedTitle = tk("movie:502")
            val sharedGrant = grantFor(sharedTitle, partPayload, "/shared.mp4")

            assertTrue(dl.download("profile-a", grantFor(completedTitle, donePayload, "/a-done.mp4")))
            assertFalse(dl.download("profile-a", sharedGrant))

            // Profile B cannot see, play, or resume Profile A's completed or partial downloads.
            assertTrue(dl.list("profile-b").isEmpty())
            assertNull(dl.ready("profile-b", completedTitle, null))
            assertNull(dl.ready("profile-b", sharedTitle, null))

            // Profile B downloading the same grant starts from 0 and leaves Profile A isolated.
            assertTrue(dl.download("profile-b", sharedGrant))
            assertEquals(1, dl.list("profile-b").size)
            assertNotNull(dl.ready("profile-b", sharedTitle, null))
            assertNull(dl.ready("profile-a", sharedTitle, null))
            assertEquals(1, dl.list("profile-a").size)
            assertEquals(1, folder.listFiles().orEmpty().count { it.name.endsWith(".part") })
            assertEquals(1, folder.listFiles().orEmpty().count { it.name.endsWith(".resume") })
            assertNull(requests.last().range)
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun deleteRemovesMediaMetaPartAndResumeCleanlyAndCorruptShaDeletesPartial() {
        val folder = tempFolder.newFolder("delete-and-corrupt")
        val donePayload = deterministicBytes(16 * 1024, seed = 71)
        val partPayload = deterministicBytes(1_250_000, seed = 72)
        val corruptPayload = deterministicBytes(16 * 1024, seed = 73)
        val badSha = "0".repeat(64)

        val (server, _) = startServer { exchange, rec ->
            when (rec.path) {
                "/done.mp4" -> {
                    exchange.responseHeaders.add("ETag", "\"d\"")
                    exchange.sendResponseHeaders(200, donePayload.size.toLong())
                    exchange.responseBody.use { it.write(donePayload) }
                }
                "/part.mp4" -> {
                    exchange.responseHeaders.add("ETag", "\"p\"")
                    exchange.sendResponseHeaders(200, partPayload.size.toLong())
                    runCatching { exchange.responseBody.write(partPayload, 0, 1_100_000); exchange.responseBody.flush() }
                    exchange.close()
                }
                else -> {
                    exchange.responseHeaders.add("ETag", "\"corrupt\"")
                    exchange.sendResponseHeaders(200, corruptPayload.size.toLong())
                    exchange.responseBody.use { it.write(corruptPayload) }
                }
            }
        }
        try {
            val dl = newDownloads(folder, server.address.port)
            val tDone = tk("movie:601")
            val tPart = tk("movie:602")
            val tCorrupt = tk("movie:603")

            assertTrue(dl.download("p1", grantFor(tDone, donePayload, "/done.mp4")))
            assertFalse(dl.download("p1", grantFor(tPart, partPayload, "/part.mp4")))

            // Corrupt SHA-256 download must fail and delete poisoned .part/.resume.
            val corruptGrant = DownloadGrant.newBuilder()
                .setTitle(tCorrupt)
                .setProfileId("p1")
                .setUrl("https://mock.local/corrupt.mp4")
                .setTotalBytes(corruptPayload.size.toLong())
                .setSha256(badSha)
                .setExpiresAtMs(System.currentTimeMillis() + 600_000L)
                .build()
            assertFalse(dl.download("p1", corruptGrant))

            assertTrue(dl.remove("p1", tDone, null))
            assertTrue(dl.remove("p1", tPart, null))
            assertNull(dl.ready("p1", tDone, null))
            assertTrue(dl.list("p1").isEmpty())

            val leftover = folder.listFiles().orEmpty().filter {
                it.name.endsWith(".media") || it.name.endsWith(".meta") ||
                    it.name.endsWith(".part") || it.name.endsWith(".resume") ||
                    it.name.endsWith(".resume.tmp")
            }
            assertTrue("expected no leftover download files, found $leftover", leftover.isEmpty())
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun subCheckpointCleanEofPersistsResumeAndCompletes() {
        val folder = tempFolder.newFolder("sub-checkpoint-eof")
        val payload = deterministicBytes(320 * 1024, seed = 88) // < 1 MiB checkpoint
        val firstCut = 180 * 1024
        val calls = AtomicInteger(0)
        val (server, requests) = startServer { exchange, rec ->
            val attempt = calls.incrementAndGet()
            exchange.responseHeaders.add("ETag", "\"sub-v1\"")
            if (attempt == 1) {
                exchange.sendResponseHeaders(200, payload.size.toLong())
                runCatching {
                    exchange.responseBody.write(payload, 0, firstCut)
                    exchange.responseBody.flush()
                }
                exchange.close()
            } else {
                val offset = parseRangeStart(rec.range)
                assertEquals("sub-checkpoint clean EOF must resume from exact synced bytes", firstCut, offset)
                assertEquals("\"sub-v1\"", rec.ifMatch)
                val remaining = payload.size - offset
                exchange.responseHeaders.add("Content-Range", "bytes $offset-${payload.size - 1}/${payload.size}")
                exchange.sendResponseHeaders(206, remaining.toLong())
                exchange.responseBody.use { it.write(payload, offset, remaining) }
            }
        }
        try {
            val dl = newDownloads(folder, server.address.port)
            val title = tk("movie:701")
            val grant = grantFor(title, payload, "/short.mp4")

            assertFalse(dl.download("p1", grant))
            assertNull(dl.ready("p1", title, null))
            assertTrue(dl.download("p1", grant))
            assertEquals(2, requests.size)
            val uri = dl.ready("p1", title, null)
            assertNotNull(uri)
            assertEquals(sha256Hex(payload), sha256Hex(File(URI(uri!!)).readBytes()))
            assertEquals(listOf(title), dl.list("p1").map { it.title })
        } finally {
            server.stop(0)
        }
    }
}
