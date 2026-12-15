package streams.adapters

import android.content.Context
import android.net.Uri
import android.system.Os
import android.system.OsConstants
import contract.DownloadGrant
import contract.EpisodeRef
import contract.TitleKey
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.security.MessageDigest
import java.util.LinkedHashMap
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger
import streams.ports.Downloads

/** Stores explicitly authorized, direct media files in this app's private files directory. */
class PrivateDownloads(context: Context) : Downloads {
    private val folder = File(context.filesDir, "offline-downloads").apply { mkdirs() }

    override fun download(scope: String, grant: DownloadGrant): Boolean {
        val key = key(scope, grant.title, grant.episode)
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
                    if (writeMeta(meta, grant.expiresAtMs, grant.sha256, scope, grant.totalBytes)) {
                        rememberIntegrity(key, dest, grant.sha256)
                        return@synchronized true
                    }
                }

                var reserved = false
                synchronized(quotaLock) {
                    cleanExpiredAndStale()
                    val current = folder.listFiles().orEmpty().filter { it.name.endsWith(".media") }.sumOf { it.length() }
                    if (current + reservedBytes + grant.totalBytes <= MAX_STORE_BYTES) {
                        reservedBytes += grant.totalBytes
                        reserved = true
                    }
                }
                if (!reserved) return@synchronized false

                val tmp = File(folder, "$key.part")
                val metatmp = File(folder, "$key.meta.part")
                tmp.delete()
                metatmp.delete()
                var conn: HttpURLConnection? = null
                var publishing = false
                try {
                    conn = URL(grant.url).openConnection() as HttpURLConnection
                    conn.instanceFollowRedirects = false
                    conn.connectTimeout = CONNECT_TIMEOUT_MS
                    conn.readTimeout = READ_TIMEOUT_MS
                    conn.requestMethod = "GET"
                    conn.setRequestProperty("Accept-Encoding", "identity")
                    if (conn.responseCode != HttpURLConnection.HTTP_OK) return@synchronized false
                    val encoding = conn.getHeaderField("Content-Encoding")
                    if (!encoding.isNullOrBlank() && !encoding.equals("identity", true)) return@synchronized false
                    if (conn.contentLengthLong >= 0 && conn.contentLengthLong != grant.totalBytes) return@synchronized false

                    val digest = MessageDigest.getInstance("SHA-256")
                    var count = 0L
                    conn.inputStream.use { input ->
                        FileOutputStream(tmp).buffered().use { output ->
                            val buffer = ByteArray(64 * 1024)
                            while (true) {
                                if (System.currentTimeMillis() >= grant.expiresAtMs) return@synchronized false
                                val n = input.read(buffer)
                                if (n < 0) break
                                count += n
                                if (count > grant.totalBytes || count > MAX_FILE_BYTES) throw IllegalStateException("download exceeds grant")
                                digest.update(buffer, 0, n)
                                output.write(buffer, 0, n)
                            }
                        }
                    }
                    FileOutputStream(tmp, true).use { it.fd.sync() }
                    val actual = digest.digest().joinToString("") { "%02x".format(it) }
                    if (count != grant.totalBytes || actual != grant.sha256 || System.currentTimeMillis() >= grant.expiresAtMs) return@synchronized false
                    check(writeMeta(metatmp, grant.expiresAtMs, grant.sha256, scope, grant.totalBytes))
                    makePrivate(tmp)
                    makePrivate(metatmp)

                    // Metadata is removed first so a crash cannot pair old metadata with new bytes.
                    meta.delete()
                    publishing = true
                    atomicReplace(tmp, dest)
                    atomicReplace(metatmp, meta)
                    syncDirectory()
                    rememberIntegrity(key, dest, grant.sha256)
                    publishing = false
                    true
                } catch (_: Exception) {
                    if (publishing) {
                        dest.delete()
                        meta.delete()
                        forgetIntegrity(key)
                        runCatching { syncDirectory() }
                    }
                    false
                } finally {
                    conn?.disconnect()
                    tmp.delete()
                    metatmp.delete()
                    synchronized(quotaLock) { reservedBytes -= grant.totalBytes }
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
                    if (valid) Uri.fromFile(data).toString()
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
                a && b
            }
        } finally {
            exitAsset(key)
        }
    }

    private data class Meta(val expires: Long, val digest: String, val scopeHash: String, val bytes: Long)
    private data class FileSignature(val length: Long, val modified: Long, val digest: String)

    private fun readMeta(file: File): Meta? = runCatching {
        val lines = file.readLines()
        Meta(lines[0].toLong(), lines[1], lines[2], lines[3].toLong())
    }.getOrNull()

    private fun validUrl(value: String) = runCatching {
        val url = URL(value)
        url.protocol.equals("https", true) && url.userInfo == null
    }.getOrDefault(false)

    private fun key(scope: String, title: TitleKey, episode: EpisodeRef?) =
        hash("$scope\n${title.value}\n${episode?.season ?: ""}\n${episode?.episode ?: ""}")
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

    private fun writeMeta(file: File, expires: Long, digest: String, scope: String, bytes: Long): Boolean = runCatching {
        FileOutputStream(file).use { stream ->
            stream.write("$expires\n$digest\n${hash(scope)}\n$bytes".toByteArray(Charsets.UTF_8))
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

    private fun syncDirectory() {
        val fd = Os.open(folder.absolutePath, OsConstants.O_RDONLY, 0)
        try { Os.fsync(fd) } finally { Os.close(fd) }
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
        const val INTEGRITY_CACHE_SIZE = 256
    }
}
