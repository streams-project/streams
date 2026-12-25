package streams.adapters

import android.content.Context
import android.content.SharedPreferences
import java.io.File
import java.lang.reflect.Proxy
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * Verifies real persistence behavior for [FileStore] (atomic rename, prefix key listing,
 * account/profile key isolation, delete cleanup) and [PrefsSecrets] (honest write-failure reporting,
 * read/write/drop semantics).
 */
class PersistenceScopingTest {
    @get:Rule
    val tempFolder = TemporaryFolder()

    private fun fakeContext(filesDir: File, prefs: SharedPreferences? = null): Context {
        return object : android.content.ContextWrapper(null) {
            override fun getFilesDir(): File = filesDir
            override fun getSharedPreferences(name: String?, mode: Int): SharedPreferences =
                prefs ?: error("no prefs wired")
        }
    }

    private fun inMemoryPrefs(commitSucceeds: () -> Boolean = { true }): SharedPreferences {
        val map = LinkedHashMap<String, String>()
        val editor = Proxy.newProxyInstance(
            SharedPreferences.Editor::class.java.classLoader,
            arrayOf(SharedPreferences.Editor::class.java),
        ) { proxy, method, args ->
            when (method.name) {
                "putString" -> {
                    if (commitSucceeds()) {
                        val k = args[0] as String
                        val v = args[1] as? String
                        if (v == null) map.remove(k) else map[k] = v
                    }
                    proxy
                }
                "remove" -> {
                    if (commitSucceeds()) map.remove(args[0] as String)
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
                "getString" -> map[args[0] as String] ?: (args[1] as? String)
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

        store1.put("acct:u1/prof:p1/screen:home", "{\"rows\":3}")
        store1.put("acct:u1/prof:p1/screen:films", "{\"rows\":2}")
        store1.put("acct:u1/prof:p2/screen:home", "{\"rows\":1}")
        store1.put("acct:u2/prof:p1/screen:home", "{\"rows\":9}")

        // Re-open with a fresh FileStore instance against the same disk directory.
        val store2 = FileStore(ctx)
        assertEquals("{\"rows\":3}", store2.get("acct:u1/prof:p1/screen:home"))
        assertEquals("{\"rows\":1}", store2.get("acct:u1/prof:p2/screen:home"))
        assertEquals(
            setOf("acct:u1/prof:p1/screen:home", "acct:u1/prof:p1/screen:films"),
            store2.keys("acct:u1/prof:p1/").toSet(),
        )
        assertEquals(
            listOf("acct:u2/prof:p1/screen:home"),
            store2.keys("acct:u2/"),
        )

        // Overwrite atomically and delete.
        store2.put("acct:u1/prof:p1/screen:home", "{\"rows\":5}")
        assertEquals("{\"rows\":5}", store2.get("acct:u1/prof:p1/screen:home"))
        store2.delete("acct:u1/prof:p1/screen:home")
        assertNull(store2.get("acct:u1/prof:p1/screen:home"))
        assertEquals(listOf("acct:u1/prof:p1/screen:films"), store2.keys("acct:u1/prof:p1/"))

        // No leftover .part staging files.
        val storeDir = File(dir, "store")
        assertTrue(storeDir.listFiles().orEmpty().none { it.name.endsWith(".part") })
    }

    @Test
    fun prefsSecretsReportsWriteSuccessAndHonestRefusal() {
        var allowWrite = true
        val dir = tempFolder.newFolder("prefs-files")
        val secrets = PrefsSecrets(fakeContext(dir, inMemoryPrefs { allowWrite }))

        assertTrue(secrets.put("core:session", "{\"user_id\":\"u1\"}"))
        assertEquals("{\"user_id\":\"u1\"}", secrets.get("core:session"))

        allowWrite = false
        assertFalse("refused commit must return false honestly", secrets.put("core:session", "{\"user_id\":\"u2\"}"))
        assertEquals("{\"user_id\":\"u1\"}", secrets.get("core:session"))

        allowWrite = true
        secrets.drop("core:session")
        assertNull(secrets.get("core:session"))
    }
}
