package streams.adapters

import android.content.Context
import java.io.File
import java.io.IOException
import java.security.MessageDigest
import streams.ports.Store

private const val PART = ".part"

/**
 * The store port, as one file per key in this app's private folder. A key can be longer than a
 * file name, so the name is its hash and the first line of the file is the key itself.
 */
class FileStore(context: Context) : Store {
    private val folder = File(context.filesDir, "store").apply { mkdirs() }

    private fun fileOf(key: String): File {
        val hash = MessageDigest.getInstance("SHA-256").digest(key.toByteArray())
        return File(folder, hash.joinToString("") { "%02x".format(it) })
    }

    /** The bytes after the key's line. A value a JSON build wrote reads back as its UTF-8 bytes. */
    override fun get(key: String): ByteArray? {
        val file = fileOf(key).takeIf(File::exists) ?: return null
        val all = file.readBytes()
        val start = all.indexOf('\n'.code.toByte()) + 1
        return all.copyOfRange(start, all.size)
    }

    /** Written whole and then moved into place, so a killed app leaves the old value or the new. */
    override fun put(key: String, value: ByteArray) {
        val file = fileOf(key)
        val part = File.createTempFile(file.name, PART, folder)
        try {
            part.writeBytes("$key\n".toByteArray() + value)
            if (!part.renameTo(file)) throw IOException("Could not replace a stored value")
        } finally {
            part.delete()
        }
    }

    override fun delete(key: String) {
        val file = fileOf(key)
        if (!file.delete() && file.exists()) throw IOException("Could not delete a stored value")
    }

    override fun keys(prefix: String): List<String> =
        folder.listFiles().orEmpty()
            .filterNot { it.name.endsWith(PART) }
            .map { file -> file.bufferedReader().use { it.readLine().orEmpty() } }
            .filter { it.startsWith(prefix) }
}
