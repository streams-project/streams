package streams.adapters

import android.content.Context
import android.content.SharedPreferences
import java.io.File
import java.lang.reflect.Proxy
import java.security.GeneralSecurityException
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * Verifies real persistence behavior for [FileStore] (atomic rename, prefix key listing,
 * account/profile key isolation, delete cleanup) and [PrefsSecrets] (AES-GCM encryption at rest,
 * AAD binding, legacy plaintext migration, corruption fail-closed, honest write-failure reporting).
 */
class PersistenceScopingTest {
    @get:Rule
    val tempFolder = TemporaryFolder()

    private fun testAesKey(): SecretKey =
        KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()

    private fun fakeContext(filesDir: File, prefs: SharedPreferences? = null): Context {
        return object : android.content.ContextWrapper(null) {
            override fun getFilesDir(): File = filesDir
            override fun getSharedPreferences(name: String?, mode: Int): SharedPreferences =
                prefs ?: error("no prefs wired")
        }
    }

    private fun inMemoryPrefs(
        backing: MutableMap<String, String> = LinkedHashMap(),
        commitSucceeds: () -> Boolean = { true },
    ): SharedPreferences {
        val editor = Proxy.newProxyInstance(
            SharedPreferences.Editor::class.java.classLoader,
            arrayOf(SharedPreferences.Editor::class.java),
        ) { proxy, method, args ->
            when (method.name) {
                "putString" -> {
                    if (commitSucceeds()) {
                        val k = args[0] as String
                        val v = args[1] as? String
                        if (v == null) backing.remove(k) else backing[k] = v
                    }
                    proxy
                }
                "remove" -> {
                    if (commitSucceeds()) backing.remove(args[0] as String)
                    proxy
                }
                "commit" -> commitSucceeds()
                "apply" -> Unit
                else -> proxy
            }
        } as SharedPreferences.Editor

        return Proxy.newProxyInstance(
            SharedPreferences::class.java.classLoader,
            arrayOf(SharedPreferences::class.java),
        ) { _, method, args ->
            when (method.name) {
                "getString" -> backing[args[0] as String] ?: (args[1] as? String)
                "edit" -> editor
                else -> null
            }
        } as SharedPreferences
    }

    @Test
    fun fileStorePersistsAcrossInstancesIsolatesPrefixesAndDeletesCleanly() {
        val dir = tempFolder.newFolder("app-files")
        val ctx = fakeContext(dir)
        val store1 = FileStore(ctx)

        store1.put("acct:u1/prof:p1/screen:home", "{\"rows\":3}".toByteArray())
        store1.put("acct:u1/prof:p1/screen:films", "{\"rows\":2}".toByteArray())
        store1.put("acct:u1/prof:p2/screen:home", "{\"rows\":1}".toByteArray())
        store1.put("acct:u2/prof:p1/screen:home", "{\"rows\":9}".toByteArray())

        // Re-open with a fresh FileStore instance against the same disk directory.
        val store2 = FileStore(ctx)
        assertArrayEquals("{\"rows\":3}".toByteArray(), store2.get("acct:u1/prof:p1/screen:home"))
        assertArrayEquals("{\"rows\":1}".toByteArray(), store2.get("acct:u1/prof:p2/screen:home"))
        assertEquals(
            setOf("acct:u1/prof:p1/screen:home", "acct:u1/prof:p1/screen:films"),
            store2.keys("acct:u1/prof:p1/").toSet(),
        )
        assertEquals(
            listOf("acct:u2/prof:p1/screen:home"),
            store2.keys("acct:u2/"),
        )

        // Overwrite atomically and delete.
        store2.put("acct:u1/prof:p1/screen:home", "{\"rows\":5}".toByteArray())
        assertArrayEquals("{\"rows\":5}".toByteArray(), store2.get("acct:u1/prof:p1/screen:home"))
        store2.delete("acct:u1/prof:p1/screen:home")
        assertNull(store2.get("acct:u1/prof:p1/screen:home"))
        assertEquals(listOf("acct:u1/prof:p1/screen:films"), store2.keys("acct:u1/prof:p1/"))

        // No leftover .part staging files.
        val storeDir = File(dir, "store")
        assertTrue(storeDir.listFiles().orEmpty().none { it.name.endsWith(".part") })
    }

    @Test
    fun prefsSecretsEncryptsAtRestAndReportsHonestRefusal() {
        var allowWrite = true
        val backing = LinkedHashMap<String, String>()
        val key = testAesKey()
        val dir = tempFolder.newFolder("prefs-files")
        val ctx = fakeContext(dir, inMemoryPrefs(backing) { allowWrite })
        val secrets = PrefsSecrets(ctx) { key }

        val token = "{\"user_id\":\"u1\",\"refresh\":\"tok-secret-value\"}".toByteArray()
        assertTrue(secrets.put("core:session", token))
        val rawFirst = backing["core:session"]
        assertNotNull(rawFirst)
        assertTrue("stored secret must carry ciphertext version prefix", rawFirst!!.startsWith("v1:"))
        assertFalse("plaintext must not appear on disk", rawFirst.contains("tok-secret-value"))
        assertArrayEquals(token, secrets.get("core:session"))

        // Fresh IV on every write of identical plaintext.
        assertTrue(secrets.put("core:session", token))
        val rawSecond = backing["core:session"]
        assertNotEquals("fresh IV must produce distinct ciphertext", rawFirst, rawSecond)
        assertArrayEquals(token, PrefsSecrets(ctx) { key }.get("core:session"))

        // Disk commit refusal returns false without clobbering existing ciphertext.
        allowWrite = false
        assertFalse("refused commit must return false honestly", secrets.put("core:session", "{\"user_id\":\"u2\"}".toByteArray()))
        assertArrayEquals(token, secrets.get("core:session"))

        // Keystore failure returns false and never falls back to plaintext.
        allowWrite = true
        val broken = PrefsSecrets(ctx) { throw GeneralSecurityException("keystore locked") }
        assertFalse("keystore error must return false honestly", broken.put("core:new", "never-plaintext".toByteArray()))
        assertNull("keystore error must not write plaintext", backing["core:new"])

        secrets.drop("core:session")
        assertNull(secrets.get("core:session"))
    }

    @Test
    fun prefsSecretsMigratesLegacyPlaintextAndRejectsTampering() {
        val backing = LinkedHashMap<String, String>()
        backing["core:session"] = "{\"legacy\":\"plaintext-token\"}"
        val key = testAesKey()
        val dir = tempFolder.newFolder("prefs-migrate")
        val ctx = fakeContext(dir, inMemoryPrefs(backing))
        val secrets = PrefsSecrets(ctx) { key }

        // First read returns legacy plaintext and re-encrypts it in place.
        assertArrayEquals("{\"legacy\":\"plaintext-token\"}".toByteArray(), secrets.get("core:session"))
        val migrated = backing["core:session"]
        assertNotNull(migrated)
        assertTrue("legacy entry must be migrated to ciphertext", migrated!!.startsWith("v1:"))
        assertFalse(migrated.contains("plaintext-token"))
        assertArrayEquals("{\"legacy\":\"plaintext-token\"}".toByteArray(), secrets.get("core:session"))

        // AAD binds ciphertext to its key name: copying to another key fails closed.
        backing["core:other"] = migrated
        assertNull("ciphertext moved to another key must fail authentication", secrets.get("core:other"))

        // Corrupt Base64, truncated payload, and flipped ciphertext fail closed as null.
        backing["core:bad1"] = "v1:%%%not-base64%%%"
        backing["core:bad2"] = "v1:AAAA"
        val flipped = migrated.substring(0, migrated.length - 2) +
            if (migrated.endsWith("AA")) "BB" else "AA"
        backing["core:bad3"] = flipped
        assertNull(secrets.get("core:bad1"))
        assertNull(secrets.get("core:bad2"))
        assertNull(secrets.get("core:bad3"))
    }
}
