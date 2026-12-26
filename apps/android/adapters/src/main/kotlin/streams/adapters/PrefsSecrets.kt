package streams.adapters

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.security.KeyStore
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import streams.ports.Secrets

/**
 * The secrets port, encrypted at rest with AES-256-GCM backed by Android Keystore inside the
 * app's private `SharedPreferences`. Legacy plaintext entries written before encryption are
 * migrated in place on first read.
 */
class PrefsSecrets internal constructor(
    context: Context,
    private val keySupplier: KeySupplier,
) : Secrets {
    constructor(context: Context) : this(context, AndroidKeyStoreKeySupplier())

    internal fun interface KeySupplier {
        fun secretKey(): SecretKey
    }

    private val prefs = context.getSharedPreferences("secrets", Context.MODE_PRIVATE)

    override fun get(name: String): ByteArray? {
        val raw = prefs.getString(name, null) ?: return null
        if (!raw.startsWith(PREFIX)) {
            // One-time migration from legacy unencrypted storage (plaintext text or b64-marked bytes).
            // Best effort: if the Keystore succeeds, overwrite on disk with ciphertext; still return
            // the bytes so upgrades do not force an unexpected sign-out.
            val bytes = SecretText.read(raw)
            put(name, bytes)
            return bytes
        }
        return decrypt(name, raw.substring(PREFIX.length))
    }

    // Written before this returns, and the disk's answer is passed on. A session token lost to a
    // killed app ends the session, so a write that did not land (or could not be encrypted) must
    // be reported honestly as false, never silently downgraded to plaintext.
    override fun put(name: String, value: ByteArray): Boolean {
        val encoded = encrypt(name, value) ?: return false
        return prefs.edit().putString(name, PREFIX + encoded).commit()
    }

    override fun drop(name: String) {
        prefs.edit().remove(name).commit()
    }

    private fun encrypt(name: String, plaintext: ByteArray): String? = runCatching {
        val key = keySupplier.secretKey()
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key)
        val iv = cipher.iv
        require(iv != null && iv.size == IV_BYTES) { "unexpected GCM IV length" }
        cipher.updateAAD(name.toByteArray(Charsets.UTF_8))
        val ciphertext = cipher.doFinal(plaintext)
        val combined = ByteArray(IV_BYTES + ciphertext.size)
        System.arraycopy(iv, 0, combined, 0, IV_BYTES)
        System.arraycopy(ciphertext, 0, combined, IV_BYTES, ciphertext.size)
        Base64.getEncoder().encodeToString(combined)
    }.getOrNull()

    private fun decrypt(name: String, encoded: String): ByteArray? = runCatching {
        val combined = Base64.getDecoder().decode(encoded)
        if (combined.size < IV_BYTES + TAG_BYTES) return null
        val iv = combined.copyOfRange(0, IV_BYTES)
        val ciphertext = combined.copyOfRange(IV_BYTES, combined.size)
        val key = keySupplier.secretKey()
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, iv))
        cipher.updateAAD(name.toByteArray(Charsets.UTF_8))
        cipher.doFinal(ciphertext)
    }.getOrNull()

    private class AndroidKeyStoreKeySupplier : KeySupplier {
        private val lock = Any()

        @Volatile
        private var cached: SecretKey? = null

        override fun secretKey(): SecretKey {
            cached?.let { return it }
            synchronized(lock) {
                cached?.let { return it }
                val keyStore = KeyStore.getInstance(KEYSTORE_PROVIDER).apply { load(null) }
                val existing = keyStore.getKey(KEY_ALIAS, null) as? SecretKey
                val resolved = existing ?: generateKey()
                cached = resolved
                return resolved
            }
        }

        private fun generateKey(): SecretKey {
            val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
            val spec = KeyGenParameterSpec.Builder(
                KEY_ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(KEY_BITS)
                .build()
            generator.init(spec)
            return generator.generateKey()
        }
    }

    private companion object {
        const val KEYSTORE_PROVIDER = "AndroidKeyStore"
        const val KEY_ALIAS = "streams.secrets.v1"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val PREFIX = "v1:"
        const val KEY_BITS = 256
        const val IV_BYTES = 12
        const val TAG_BITS = 128
        const val TAG_BYTES = TAG_BITS / 8
    }
}
