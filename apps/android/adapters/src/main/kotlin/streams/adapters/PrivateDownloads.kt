package streams.adapters

import android.content.Context
import android.net.Uri
import android.system.Os
import android.system.OsConstants
import contract.v1.TransferFile
import java.io.File
import java.io.FileOutputStream
import java.io.RandomAccessFile
import java.net.HttpURLConnection
import java.net.URL
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.security.MessageDigest
import java.util.Base64
import java.util.LinkedHashMap
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

/** How a file's journey ended. */
enum class Moved {
    WHOLE,
    /** Its grant or its address ran out. */
    STALE,
    NO_ROOM,
    /** It is not the file the grant promised, or the server will not give it. */
    FAILED,
    /** The connection was lost. What came is kept when the server can go on from there. */
    LOST,
    /** What was kept no longer fits the server's file and is gone, so it starts from nothing. */
    AGAIN,
    STOPPED,
}

/**
 * Media files in this app's private folder, each under the hash of its key. It checks the size and
 * the digest before a file counts as whole, and goes on from where a lost one stopped.
 */
class PrivateDownloads internal constructor(
    private val folder: File,
    private val openConnection: (URL) -> HttpURLConnection = { it.openConnection() as HttpURLConnection },
    private val syncDir: (File) -> Unit = ::defaultSyncDirectory,
    private val fileUri: (File) -> String = { Uri.fromFile(it).toString() },
) {
    constructor(context: Context) : this(File(context.filesDir, "offline-downloads"))

    init {
        folder.mkdirs()
    }

    /** Gives a file that is already whole its new end, with no network. False when there is none. */
    fun renew(name: String, file: TransferFile): Boolean {
        val key = hash(name)
        enterAsset(key)
        try {
            return synchronized(itemLocks.computeIfAbsent(key) { Any() }) {
                val dest = dataFile(key)
                val meta = metaFile(key)
                val held = readMeta(meta) ?: return@synchronized false
                if (!allowed(file) || !dest.isFile || dest.length() != file.totalBytes || held.bytes != file.totalBytes || held.digest != file.sha256) return@synchronized false
                if (!integrityKnown(key, signature(dest, held.digest)) && sha256(dest) != file.sha256) return@synchronized false
                writeMeta(meta, name, file).also { if (it) rememberIntegrity(key, dest, file.sha256) }
            }
        } finally {
            exitAsset(key)
        }
    }

    private fun allowed(file: TransferFile) = System.currentTimeMillis() < file.expiresAtMs && file.totalBytes > 0L &&
        file.sha256.matches(Regex("[0-9a-f]{64}")) && validUrl(file.url)

    /** Fetches a file. [stop] is asked between reads, and [came] is told how much is here. */
    fun fetch(name: String, grant: TransferFile, stop: () -> Boolean = { false }, came: (Long) -> Unit = {}): Moved {
        if (renew(name, grant)) return Moved.WHOLE
        val key = hash(name)
        enterAsset(key)
        try {
            return synchronized(itemLocks.computeIfAbsent(key) { Any() }) {
                val dest = dataFile(key)
                val meta = metaFile(key)
                if (System.currentTimeMillis() >= grant.expiresAtMs) return@synchronized Moved.STALE
                if (!allowed(grant)) return@synchronized Moved.FAILED
                if (grant.totalBytes > MAX_FILE_BYTES) return@synchronized Moved.NO_ROOM

                var reservedAmount = 0L
                val refusal: Moved? = synchronized(quotaLock) {
                    cleanExpiredAndStale()
                    val current = folder.listFiles().orEmpty().filter { it.name.endsWith(".media") || it.name.endsWith(".part") }.sumOf { it.length() }
                    val partial = File(folder, "$key.part").length()
                    if (partial > grant.totalBytes) {
                        File(folder, "$key.part").delete()
                        return@synchronized Moved.AGAIN
                    }
                    val need = (grant.totalBytes - partial).coerceAtLeast(0)
                    if (current + reservedBytes + need <= MAX_STORE_BYTES && need <= folder.usableSpace - KEEP_FREE_BYTES) {
                        reservedBytes += need
                        reservedAmount = need
                        null
                    } else {
                        Moved.NO_ROOM
                    }
                }
                if (refusal != null) return@synchronized refusal

                val tmp = File(folder, "$key.part")
                val metatmp = File(folder, "$key.meta.part")
                val resumeFile = File(folder, "$key.resume")
                val resume = readResume(resumeFile)
                val offset = if (resume != null && resume.digest == grant.sha256 &&
                    resume.bytes == grant.totalBytes &&
                    strongEtag(resume.etag) && tmp.isFile && tmp.length() >= resume.offset &&
                    resume.offset in 1 until grant.totalBytes) resume.offset else 0L
                if (offset == 0L) { tmp.delete(); resumeFile.delete() } else if (tmp.length() > offset) RandomAccessFile(tmp, "rw").use { it.setLength(offset); it.fd.sync() }
                var conn: HttpURLConnection? = null
                var publishing = false
                var etag: String? = null
                var count = offset
                var lastCheckpoint = offset
                fun checkpointPartial() {
                    val tag = etag
                    if (!publishing && count in (lastCheckpoint + 1) until grant.totalBytes &&
                        tag != null && strongEtag(tag) &&
                        tmp.isFile && tmp.length() >= count
                    ) {
                        runCatching {
                            if (tmp.length() > count) RandomAccessFile(tmp, "rw").use { it.setLength(count); it.fd.sync() }
                            else FileOutputStream(tmp, true).use { it.fd.sync() }
                            writeResume(resumeFile, grant, tag, count)
                            lastCheckpoint = count
                        }
                    }
                }
                try {
                    conn = openConnection(URL(grant.url))
                    conn.instanceFollowRedirects = false
                    conn.connectTimeout = CONNECT_TIMEOUT_MS
                    conn.readTimeout = READ_TIMEOUT_MS
                    conn.requestMethod = "GET"
                    conn.setRequestProperty("Accept-Encoding", "identity")
                    if (offset > 0) {
                        conn.setRequestProperty("Range", "bytes=$offset-")
                        conn.setRequestProperty("If-Match", resume!!.etag)
                    }
                    val status = conn.responseCode
                    if (offset == 0L && status != HttpURLConnection.HTTP_OK) return@synchronized refused(status)
                    if (offset > 0 && status != HttpURLConnection.HTTP_PARTIAL) {
                        if (refused(status) == Moved.LOST) return@synchronized Moved.LOST
                        tmp.delete(); resumeFile.delete()
                        return@synchronized if (refused(status) == Moved.STALE) Moved.STALE else Moved.AGAIN
                    }
                    val encoding = conn.getHeaderField("Content-Encoding")
                    if (!encoding.isNullOrBlank() && !encoding.equals("identity", true)) {
                        if (offset > 0) { tmp.delete(); resumeFile.delete(); return@synchronized Moved.AGAIN }
                        return@synchronized Moved.FAILED
                    }
                    val responseEtag = conn.getHeaderField("ETag")
                    etag = responseEtag
                    if (offset > 0 && (responseEtag == null || !strongEtag(responseEtag) || responseEtag != resume!!.etag)) { tmp.delete(); resumeFile.delete(); return@synchronized Moved.AGAIN }
                    if (responseEtag != null && !strongEtag(responseEtag)) { if (offset > 0) { tmp.delete(); resumeFile.delete(); return@synchronized Moved.AGAIN } }
                    val expectedLength = grant.totalBytes - offset
                    if (conn.contentLengthLong >= 0 && conn.contentLengthLong != expectedLength) {
                        if (offset > 0) { tmp.delete(); resumeFile.delete(); return@synchronized Moved.AGAIN }
                        return@synchronized Moved.FAILED
                    }
                    if (offset > 0 && conn.getHeaderField("Content-Range") != "bytes $offset-${grant.totalBytes - 1}/${grant.totalBytes}") { tmp.delete(); resumeFile.delete(); return@synchronized Moved.AGAIN }

                    val digest = MessageDigest.getInstance("SHA-256")
                    if (offset > 0) tmp.inputStream().buffered().use { prior ->
                        val buf = ByteArray(64 * 1024); var seen = 0L
                        while (true) { val n = prior.read(buf); if (n < 0) break; seen += n; digest.update(buf, 0, n) }
                        if (seen != offset) { tmp.delete(); resumeFile.delete(); return@synchronized Moved.AGAIN }
                    }
                    if (offset == 0L && responseEtag != null && strongEtag(responseEtag)) writeResume(resumeFile, grant, responseEtag, 0L)
                    var early: Moved? = null
                    conn.inputStream.use { input ->
                        FileOutputStream(tmp, offset > 0).buffered().use { output ->
                            val buffer = ByteArray(64 * 1024)
                            while (true) {
                                if (stop()) early = Moved.STOPPED
                                if (System.currentTimeMillis() >= grant.expiresAtMs) early = Moved.STALE
                                if (early != null) break
                                val n = input.read(buffer)
                                if (n < 0) break
                                count += n
                                if (count > grant.totalBytes || count > MAX_FILE_BYTES) throw IllegalStateException("download exceeds grant")
                                digest.update(buffer, 0, n)
                                output.write(buffer, 0, n)
                                came(count)
                                if (count - lastCheckpoint >= CHECKPOINT_BYTES && responseEtag != null && strongEtag(responseEtag)) {
                                    output.flush()
                                    FileOutputStream(tmp, true).use { it.fd.sync() }
                                    writeResume(resumeFile, grant, responseEtag, count)
                                    lastCheckpoint = count
                                }
                            }
                        }
                    }
                    FileOutputStream(tmp, true).use { it.fd.sync() }
                    checkpointPartial()
                    early?.let { return@synchronized it }
                    val actual = digest.digest().joinToString("") { "%02x".format(it) }
                    if (count != grant.totalBytes) return@synchronized Moved.LOST
                    if (actual != grant.sha256) {
                        tmp.delete()
                        resumeFile.delete()
                        return@synchronized Moved.FAILED
                    }
                    if (System.currentTimeMillis() >= grant.expiresAtMs) return@synchronized Moved.STALE
                    check(writeMeta(metatmp, name, grant))
                    makePrivate(tmp)
                    makePrivate(metatmp)

                    // Metadata is removed first so a crash cannot pair old metadata with new bytes.
                    meta.delete()
                    publishing = true
                    atomicReplace(tmp, dest)
                    atomicReplace(metatmp, meta)
                    resumeFile.delete()
                    syncDir(folder)
                    rememberIntegrity(key, dest, grant.sha256)
                    publishing = false
                    Moved.WHOLE
                } catch (problem: Exception) {
                    if (publishing) {
                        dest.delete()
                        meta.delete()
                        forgetIntegrity(key)
                        runCatching { syncDir(folder) }
                    } else {
                        checkpointPartial()
                    }
                    when {
                        problem is IllegalStateException -> Moved.FAILED
                        folder.usableSpace < KEEP_FREE_BYTES -> Moved.NO_ROOM
                        else -> Moved.LOST
                    }
                } finally {
                    conn?.disconnect()
                    metatmp.delete()
                    synchronized(quotaLock) { reservedBytes = (reservedBytes - reservedAmount).coerceAtLeast(0L) }
                }
            }
        } finally {
            exitAsset(key)
        }
    }

    /** What a refusal of the media server means. An address that ran out is a new grant away. */
    private fun refused(status: Int): Moved = when {
        status == 401 || status == 403 || status == 410 -> Moved.STALE
        status == 408 || status == 429 || status >= 500 -> Moved.LOST
        else -> Moved.FAILED
    }

    /** The address of a whole file that may still be played. */
    fun ready(name: String): String? {
        val key = hash(name)
        enterAsset(key)
        try {
            return synchronized(itemLocks.computeIfAbsent(key) { Any() }) {
                val data = dataFile(key)
                val metadata = readMeta(metaFile(key))
                if (!data.isFile || metadata == null || metadata.name != name || metadata.expires <= System.currentTimeMillis() ||
                    data.length() != metadata.bytes || data.length() <= 0L || !metadata.digest.matches(Regex("[0-9a-f]{64}"))) {
                    null
                } else {
                    val sig = signature(data, metadata.digest)
                    val valid = integrityKnown(key, sig) || runCatching { sha256(data) == metadata.digest }.getOrDefault(false).also {
                        if (it) rememberIntegrity(key, data, metadata.digest) else forgetIntegrity(key)
                    }
                    if (valid) fileUri(data)
                    else { data.delete(); metaFile(key).delete(); null }
                }
            }
        } finally {
            exitAsset(key)
        }
    }

    fun remove(name: String): Boolean {
        val key = hash(name)
        enterAsset(key)
        try {
            return synchronized(itemLocks.computeIfAbsent(key) { Any() }) {
                forgetIntegrity(key)
                val a = dataFile(key).delete() || !dataFile(key).exists()
                val b = metaFile(key).delete() || !metaFile(key).exists()
                val c = File(folder, "$key.part").delete() || !File(folder, "$key.part").exists()
                val d = File(folder, "$key.resume").delete() || !File(folder, "$key.resume").exists()
                val e = File(folder, "$key.resume.tmp").delete() || !File(folder, "$key.resume.tmp").exists()
                a && b && c && d && e
            }
        } finally {
            exitAsset(key)
        }
    }

    /** The keys of the files that are whole, and how large each is. */
    fun whole(): Map<String, Long> {
        synchronized(quotaLock) { cleanExpiredAndStale() }
        return folder.listFiles().orEmpty()
            .filter { it.name.endsWith(".meta") }
            .mapNotNull { file -> readMeta(file)?.takeIf { dataFile(hash(it.name)).length() == it.bytes } }
            .associate { it.name to it.bytes }
    }

    /** Every byte this folder takes, half-fetched files with the rest. */
    fun used(): Long = folder.listFiles().orEmpty().sumOf { it.length() }

    fun free(): Long = folder.usableSpace

    fun total(): Long = folder.totalSpace

    private data class Meta(val expires: Long, val digest: String, val name: String, val bytes: Long)
    private data class Resume(val digest: String, val bytes: Long, val etag: String, val offset: Long)
    private data class FileSignature(val length: Long, val modified: Long, val digest: String)

    private fun readMeta(file: File): Meta? = runCatching {
        if (!file.isFile || file.length() > MAX_META_BYTES) return null
        val lines = file.readText(Charsets.UTF_8).split('\n')
        if (lines.size != 4 || lines[2].length > MAX_NAME_LENGTH * 2) return null
        Meta(lines[0].toLong(), lines[1], String(Base64.getDecoder().decode(lines[2]), Charsets.UTF_8), lines[3].toLong())
    }.getOrNull()

    private fun readResume(file: File): Resume? = runCatching {
        if (!file.isFile || file.length() > MAX_RESUME_BYTES) return null
        val l = file.readLines()
        if (l.size != 4 || l[0].length != 64 || l[2].length > MAX_ETAG_LENGTH) return null
        Resume(l[0], l[1].toLong(), l[2], l[3].toLong())
    }.getOrNull()

    private fun writeResume(file: File, grant: TransferFile, etag: String, offset: Long) {
        val temp = File(folder, file.name + ".tmp")
        FileOutputStream(temp).use { out ->
            out.write("${grant.sha256}\n${grant.totalBytes}\n$etag\n$offset".toByteArray(Charsets.UTF_8))
            out.fd.sync()
        }
        atomicReplace(temp, file)
    }

    private fun validUrl(value: String): Boolean {
        if (value.length > MAX_URL_LENGTH || value.any { it == '\r' || it == '\n' }) return false
        return runCatching {
            val url = URL(value)
            url.protocol.equals("https", true) && url.userInfo == null
        }.getOrDefault(false)
    }

    private fun strongEtag(tag: String) = tag.matches(Regex("\"[!#-~\\x80-\\xFF]*\""))

    private fun dataFile(key: String) = File(folder, "$key.media")
    private fun metaFile(key: String) = File(folder, "$key.meta")
    private fun hash(value: String) = MessageDigest.getInstance("SHA-256").digest(value.toByteArray()).joinToString("") { "%02x".format(it) }

    private fun sha256(file: File): String = MessageDigest.getInstance("SHA-256").let { digest ->
        file.inputStream().buffered().use { input ->
            val buffer = ByteArray(64 * 1024)
            while (true) { val n = input.read(buffer); if (n < 0) break; digest.update(buffer, 0, n) }
        }
        digest.digest().joinToString("") { "%02x".format(it) }
    }

    private fun writeMeta(file: File, name: String, grant: TransferFile): Boolean = runCatching {
        require(name.length <= MAX_NAME_LENGTH)
        FileOutputStream(file).use { stream ->
            val encoded = Base64.getEncoder().encodeToString(name.toByteArray(Charsets.UTF_8))
            stream.write("${grant.expiresAtMs}\n${grant.sha256}\n$encoded\n${grant.totalBytes}".toByteArray(Charsets.UTF_8))
            stream.fd.sync()
        }
        true
    }.getOrDefault(false)

    private fun atomicReplace(source: File, target: File) {
        Files.move(source.toPath(), target.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
    }

    private fun makePrivate(file: File) {
        check(file.setReadable(false, false) && file.setReadable(true, true))
        check(file.setWritable(false, false) && file.setWritable(true, true))
    }

    private fun cleanExpiredAndStale() {
        val now = System.currentTimeMillis()
        folder.listFiles().orEmpty().forEach { file ->
            if (file.name.endsWith(".part") || file.name.endsWith(".meta.part")) {
                val key = file.name.removeSuffix(".meta.part").removeSuffix(".part")
                if (now - file.lastModified() > STALE_PART_MS) ifAssetIdle(key) { file.delete() }
            }
            else if (file.name.endsWith(".media")) {
                val key = file.name.removeSuffix(".media")
                ifAssetIdle(key) {
                    val meta = File(folder, "$key.meta")
                    if (!meta.exists() && now - file.lastModified() > STALE_PART_MS) { file.delete(); forgetIntegrity(key) }
                }
            } else if (file.name.endsWith(".resume") || file.name.endsWith(".resume.tmp")) {
                val key = file.name.removeSuffix(".resume.tmp").removeSuffix(".resume")
                ifAssetIdle(key) {
                    val partial = File(folder, "$key.part")
                    val complete = metaFile(key).exists()
                    if (complete || !partial.exists() || now - file.lastModified() > STALE_PART_MS) file.delete()
                }
            } else if (file.name.endsWith(".meta")) {
                val key = file.name.removeSuffix(".meta")
                // Older or unreadable records cannot tell us that the film has expired.
                ifAssetIdle(key) { if (readMeta(file)?.expires?.let { it <= now - STALE_PART_MS } == true) {
                    dataFile(key).delete(); file.delete(); forgetIntegrity(key)
                } }
            }
        }
    }

    private fun signature(file: File, digest: String) = FileSignature(file.length(), file.lastModified(), digest)
    private fun integrityKnown(key: String, signature: FileSignature) = synchronized(integrityCache) { integrityCache[key] == signature }
    private fun rememberIntegrity(key: String, file: File, digest: String) = synchronized(integrityCache) {
        integrityCache[key] = signature(file, digest)
    }
    private fun forgetIntegrity(key: String) = synchronized(integrityCache) { integrityCache.remove(key); Unit }
    private fun enterAsset(key: String) = synchronized(activeLock) { activeAssets.computeIfAbsent(key) { AtomicInteger() }.incrementAndGet() }
    private fun exitAsset(key: String) {
        synchronized(activeLock) {
            val count = activeAssets[key] ?: return
            if (count.decrementAndGet() <= 0) activeAssets.remove(key, count)
        }
    }
    private fun ifAssetIdle(key: String, action: () -> Unit) {
        synchronized(activeLock) { if (!activeAssets.containsKey(key)) action() }
    }

    private companion object {
        fun defaultSyncDirectory(folder: File) {
            val fd = Os.open(folder.absolutePath, OsConstants.O_RDONLY, 0)
            try { Os.fsync(fd) } finally { Os.close(fd) }
        }

        val itemLocks = ConcurrentHashMap<String, Any>()
        val activeLock = Any()
        val activeAssets = ConcurrentHashMap<String, AtomicInteger>()
        val quotaLock = Any()
        var reservedBytes = 0L
        val integrityCache = object : LinkedHashMap<String, FileSignature>(INTEGRITY_CACHE_SIZE, 0.75f, true) {
            override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, FileSignature>?): Boolean = size > INTEGRITY_CACHE_SIZE
        }
        const val MAX_FILE_BYTES = 8L * 1024 * 1024 * 1024
        const val MAX_STORE_BYTES = 20L * 1024 * 1024 * 1024
        const val CONNECT_TIMEOUT_MS = 15_000
        const val READ_TIMEOUT_MS = 30_000
        /** A paused film waits this long for the rest of it, and one past its end for a later one. */
        const val STALE_PART_MS = 30L * 24 * 60 * 60 * 1000
        /** Left for the rest of the device. */
        const val KEEP_FREE_BYTES = 200L * 1024 * 1024
        const val CHECKPOINT_BYTES = 1024L * 1024
        const val MAX_META_BYTES = 4096L
        const val MAX_RESUME_BYTES = 8192L
        const val MAX_URL_LENGTH = 4096
        const val MAX_ETAG_LENGTH = 1024
        const val MAX_NAME_LENGTH = 1024
        const val INTEGRITY_CACHE_SIZE = 256
    }
}
