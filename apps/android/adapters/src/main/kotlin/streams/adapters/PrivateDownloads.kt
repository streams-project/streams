package streams.adapters

import android.content.Context
import android.net.Uri
import android.system.Os
import android.system.OsConstants
import contract.v1.DownloadGrant
import contract.v1.EpisodeRef
import contract.v1.TitleKey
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
import streams.ports.Downloads
import streams.ports.SavedDownload
import streams.ports.text
import streams.ports.titleKey

/** Stores explicitly authorized, direct media files in this app's private files directory. */
class PrivateDownloads internal constructor(
    private val folder: File,
    private val openConnection: (URL) -> HttpURLConnection = { it.openConnection() as HttpURLConnection },
    private val syncDir: (File) -> Unit = ::defaultSyncDirectory,
    private val fileUri: (File) -> String = { Uri.fromFile(it).toString() },
) : Downloads {
    constructor(context: Context) : this(File(context.filesDir, "offline-downloads"))

    init {
        folder.mkdirs()
    }

    override fun download(scope: String, grant: DownloadGrant, label: String?): Boolean {
        val episode = grant.takeIf { it.hasEpisode() }?.episode
        val key = key(scope, grant.title, episode)
        enterAsset(key)
        try {
            return synchronized(itemLocks.computeIfAbsent(key) { Any() }) {
                val dest = dataFile(key)
                val meta = metaFile(key)
                if (System.currentTimeMillis() >= grant.expiresAtMs || grant.totalBytes <= 0L || grant.totalBytes > MAX_FILE_BYTES ||
                    !grant.sha256.matches(Regex("[0-9a-f]{64}")) || !validUrl(grant.url)) return@synchronized false

                // A cached file is only reused after rechecking its bytes against this fresh grant.
                if (dest.isFile && dest.length() == grant.totalBytes &&
                    readMeta(meta)?.let { it.digest == grant.sha256 && it.bytes == grant.totalBytes && sha256(dest) == grant.sha256 } == true
                ) {
                    if (System.currentTimeMillis() >= grant.expiresAtMs) return@synchronized false
                    if (writeMeta(meta, grant.expiresAtMs, grant.sha256, scope, grant.totalBytes, grant.title, episode, label)) {
                        rememberIntegrity(key, dest, grant.sha256)
                        return@synchronized true
                    }
                }

                var reservedAmount = 0L
                synchronized(quotaLock) {
                    cleanExpiredAndStale()
                    val current = folder.listFiles().orEmpty().filter { it.name.endsWith(".media") || it.name.endsWith(".part") }.sumOf { it.length() }
                    val partial = File(folder, "$key.part").length()
                    if (partial > grant.totalBytes || partial > MAX_FILE_BYTES) return@synchronized false
                    val need = (grant.totalBytes - partial).coerceAtLeast(0)
                    if (current + reservedBytes + need <= MAX_STORE_BYTES) {
                        reservedBytes += need
                        reservedAmount = need
                    } else {
                        return@synchronized false
                    }
                }

                val tmp = File(folder, "$key.part")
                val metatmp = File(folder, "$key.meta.part")
                val resumeFile = File(folder, "$key.resume")
                val resume = readResume(resumeFile)
                val offset = if (resume != null && resume.url == grant.url && resume.digest == grant.sha256 &&
                    resume.bytes == grant.totalBytes && resume.scopeHash == hash(scope) &&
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
                        tag != null && strongEtag(tag) && System.currentTimeMillis() < grant.expiresAtMs &&
                        tmp.isFile && tmp.length() >= count
                    ) {
                        runCatching {
                            if (tmp.length() > count) RandomAccessFile(tmp, "rw").use { it.setLength(count); it.fd.sync() }
                            else FileOutputStream(tmp, true).use { it.fd.sync() }
                            writeResume(resumeFile, grant, scope, tag, count)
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
                    if (offset == 0L && status != HttpURLConnection.HTTP_OK) return@synchronized false
                    if (offset > 0 && status != HttpURLConnection.HTTP_PARTIAL) { tmp.delete(); resumeFile.delete(); return@synchronized false }
                    val encoding = conn.getHeaderField("Content-Encoding")
                    if (!encoding.isNullOrBlank() && !encoding.equals("identity", true)) {
                        if (offset > 0) { tmp.delete(); resumeFile.delete() }
                        return@synchronized false
                    }
                    val responseEtag = conn.getHeaderField("ETag")
                    etag = responseEtag
                    if (offset > 0 && (responseEtag == null || !strongEtag(responseEtag) || responseEtag != resume!!.etag)) { tmp.delete(); resumeFile.delete(); return@synchronized false }
                    if (responseEtag != null && !strongEtag(responseEtag)) { if (offset > 0) { tmp.delete(); resumeFile.delete(); return@synchronized false } }
                    val expectedLength = grant.totalBytes - offset
                    if (conn.contentLengthLong >= 0 && conn.contentLengthLong != expectedLength) {
                        if (offset > 0) { tmp.delete(); resumeFile.delete() }
                        return@synchronized false
                    }
                    if (offset > 0 && conn.getHeaderField("Content-Range") != "bytes $offset-${grant.totalBytes - 1}/${grant.totalBytes}") { tmp.delete(); resumeFile.delete(); return@synchronized false }

                    val digest = MessageDigest.getInstance("SHA-256")
                    if (offset > 0) tmp.inputStream().buffered().use { prior ->
                        val buf = ByteArray(64 * 1024); var seen = 0L
                        while (true) { val n = prior.read(buf); if (n < 0) break; seen += n; digest.update(buf, 0, n) }
                        if (seen != offset) { tmp.delete(); resumeFile.delete(); return@synchronized false }
                    }
                    if (offset == 0L && responseEtag != null && strongEtag(responseEtag)) writeResume(resumeFile, grant, scope, responseEtag, 0L)
                    conn.inputStream.use { input ->
                        FileOutputStream(tmp, offset > 0).buffered().use { output ->
                            val buffer = ByteArray(64 * 1024)
                            while (true) {
                                if (System.currentTimeMillis() >= grant.expiresAtMs) return@synchronized false
                                val n = input.read(buffer)
                                if (n < 0) break
                                count += n
                                if (count > grant.totalBytes || count > MAX_FILE_BYTES) throw IllegalStateException("download exceeds grant")
                                digest.update(buffer, 0, n)
                                output.write(buffer, 0, n)
                                if (count - lastCheckpoint >= CHECKPOINT_BYTES && responseEtag != null && strongEtag(responseEtag)) {
                                    output.flush()
                                    FileOutputStream(tmp, true).use { it.fd.sync() }
                                    writeResume(resumeFile, grant, scope, responseEtag, count)
                                    lastCheckpoint = count
                                }
                            }
                        }
                    }
                    FileOutputStream(tmp, true).use { it.fd.sync() }
                    checkpointPartial()
                    val actual = digest.digest().joinToString("") { "%02x".format(it) }
                    if (count != grant.totalBytes || actual != grant.sha256 || System.currentTimeMillis() >= grant.expiresAtMs) {
                        if (count == grant.totalBytes && actual != grant.sha256) {
                            tmp.delete()
                            resumeFile.delete()
                        }
                        return@synchronized false
                    }
                    check(writeMeta(metatmp, grant.expiresAtMs, grant.sha256, scope, grant.totalBytes, grant.title, episode, label))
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
                    true
                } catch (_: Exception) {
                    if (publishing) {
                        dest.delete()
                        meta.delete()
                        forgetIntegrity(key)
                        runCatching { syncDir(folder) }
                    } else {
                        checkpointPartial()
                    }
                    false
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

    override fun ready(scope: String, title: TitleKey, episode: EpisodeRef?): String? {
        val key = key(scope, title, episode)
        enterAsset(key)
        try {
            return synchronized(itemLocks.computeIfAbsent(key) { Any() }) {
                val data = dataFile(key)
                val metadata = readMeta(metaFile(key))
                if (!data.isFile || metadata == null || metadata.scopeHash != hash(scope) || metadata.expires <= System.currentTimeMillis() ||
                    data.length() != metadata.bytes || data.length() <= 0L || !metadata.digest.matches(Regex("[0-9a-f]{64}"))) {
                    if (metadata?.expires?.let { it <= System.currentTimeMillis() } == true) {
                        data.delete(); metaFile(key).delete(); forgetIntegrity(key)
                    }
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

    override fun remove(scope: String, title: TitleKey, episode: EpisodeRef?): Boolean {
        val key = key(scope, title, episode)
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

    override fun list(scope: String): List<SavedDownload> {
        if (scope.isBlank()) return emptyList()
        return folder.listFiles().orEmpty().asSequence()
            .filter { it.name.endsWith(".meta") }
            .mapNotNull { file ->
                val key = file.name.removeSuffix(".meta")
                val metadata = readMeta(file) ?: return@mapNotNull null
                if (metadata.scopeHash != hash(scope) || metadata.expires <= System.currentTimeMillis()) return@mapNotNull null
                val lines = runCatching { file.readText(Charsets.UTF_8).split('\n') }.getOrNull() ?: return@mapNotNull null
                if (lines.size < 6) return@mapNotNull null
                val title = runCatching { titleKey(String(Base64.getDecoder().decode(lines[4]), Charsets.UTF_8)) }.getOrNull() ?: return@mapNotNull null
                val season = lines[5].toIntOrNull()
                val episode = lines.getOrNull(6)?.toIntOrNull()
                val label = lines.getOrNull(7)?.takeIf { it.isNotEmpty() }?.let { runCatching { String(Base64.getDecoder().decode(it), Charsets.UTF_8) }.getOrNull() }
                val ref = if (season != null && episode != null) EpisodeRef.newBuilder().setSeason(season).setEpisode(episode).build() else null
                if (key(scope, title, ref) != key || ready(scope, title, ref) == null) return@mapNotNull null
                SavedDownload(title, ref, label)
            }.toList()
    }

    private data class Meta(val expires: Long, val digest: String, val scopeHash: String, val bytes: Long)
    private data class Resume(val url: String, val digest: String, val bytes: Long, val expires: Long, val scopeHash: String, val etag: String, val offset: Long)
    private data class FileSignature(val length: Long, val modified: Long, val digest: String)

    private fun readMeta(file: File): Meta? = runCatching {
        if (!file.isFile || file.length() > MAX_META_BYTES) return null
        val lines = file.readText(Charsets.UTF_8).split('\n')
        if (lines.size != 4 && lines.size != 8) return null
        if (lines.size == 8 && (lines[4].length > MAX_ENCODED_TITLE || lines[7].length > MAX_ENCODED_LABEL)) return null
        Meta(lines[0].toLong(), lines[1], lines[2], lines[3].toLong())
    }.getOrNull()

    private fun readResume(file: File): Resume? = runCatching {
        if (!file.isFile || file.length() > MAX_RESUME_BYTES) return null
        val l = file.readLines()
        if (l.size != 7 || l[0].length > MAX_URL_LENGTH || l[1].length != 64 || l[4].length != 64 || l[5].length > MAX_ETAG_LENGTH) return null
        Resume(l[0], l[1], l[2].toLong(), l[3].toLong(), l[4], l[5], l[6].toLong())
    }.getOrNull()

    private fun writeResume(file: File, grant: DownloadGrant, scope: String, etag: String, offset: Long) {
        val temp = File(folder, file.name + ".tmp")
        FileOutputStream(temp).use { out ->
            out.write("${grant.url}\n${grant.sha256}\n${grant.totalBytes}\n${grant.expiresAtMs}\n${hash(scope)}\n$etag\n$offset".toByteArray(Charsets.UTF_8))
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

    private fun key(scope: String, title: TitleKey, episode: EpisodeRef?) =
        hash("$scope\n${title.text}\n${episode?.season ?: ""}\n${episode?.episode ?: ""}")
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

    private fun writeMeta(file: File, expires: Long, digest: String, scope: String, bytes: Long, title: TitleKey, episode: EpisodeRef?, label: String?): Boolean = runCatching {
        require(title.text.length <= MAX_TITLE_LENGTH && (label?.length ?: 0) <= MAX_LABEL_LENGTH)
        FileOutputStream(file).use { stream ->
            val encodedTitle = Base64.getEncoder().encodeToString(title.text.toByteArray(Charsets.UTF_8))
            val encodedLabel = label?.let { Base64.getEncoder().encodeToString(it.toByteArray(Charsets.UTF_8)) }.orEmpty()
            stream.write("$expires\n$digest\n${hash(scope)}\n$bytes\n$encodedTitle\n${episode?.season ?: ""}\n${episode?.episode ?: ""}\n$encodedLabel".toByteArray(Charsets.UTF_8))
            check(file.length() <= MAX_META_BYTES)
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
                ifAssetIdle(key) { if (readMeta(file)?.expires?.let { it <= now } == true) {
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
        const val STALE_PART_MS = 24L * 60 * 60 * 1000
        const val CHECKPOINT_BYTES = 1024L * 1024
        const val MAX_META_BYTES = 4096L
        const val MAX_RESUME_BYTES = 8192L
        const val MAX_URL_LENGTH = 4096
        const val MAX_ETAG_LENGTH = 1024
        const val MAX_TITLE_LENGTH = 512
        const val MAX_LABEL_LENGTH = 512
        const val MAX_ENCODED_TITLE = 2048
        const val MAX_ENCODED_LABEL = 2048
        const val INTEGRITY_CACHE_SIZE = 256
    }
}
