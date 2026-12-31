package streams.ports

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class OfflineWordsTest {
    @Test
    fun loadsOnlyRequestedLanguageAndFallsBackThroughRegionToDefault() {
        val bundled = mapOf(
            "en" to mapOf("error.no_server" to "No server", "problem.retry" to "Retry"),
            "ar" to mapOf("error.no_server" to "لا يمكن الوصول", "problem.retry" to "أعد المحاولة"),
            "fr" to mapOf("error.no_server" to "Serveur inaccessible", "problem.retry" to "Réessayer"),
        )
        val opened = mutableListOf<String>()
        val cache = OfflineWordsCache(
            readFile = { code ->
                opened += code
                bundled[code].orEmpty()
            },
            defaultLanguage = "en",
        )

        // Startup on en-US opens en-us (miss) and en (hit), never ar or fr.
        assertEquals("No server", cache.load("en-US")["error.no_server"])
        assertEquals(listOf("en-us", "en"), opened)

        // Profile switches to Arabic: not cached yet.
        assertNull(cache.cached("ar"))
        assertEquals("لا يمكن الوصول", cache.load("ar")["error.no_server"])
        assertEquals(listOf("en-us", "en", "ar"), opened)

        // Region variant ar-EG misses ar-eg, then reuses cached ar without re-reading ar or en.
        assertEquals("لا يمكن الوصول", cache.load("ar-EG")["error.no_server"])
        assertEquals(listOf("en-us", "en", "ar", "ar-eg"), opened)
        assertEquals("لا يمكن الوصول", cache.cached("ar-EG")?.get("error.no_server"))

        // Unknown language falls back to cached en without re-reading en.
        assertEquals("No server", cache.load("zz-ZZ")["error.no_server"])
        assertEquals(listOf("en-us", "en", "ar", "ar-eg", "zz-zz", "zz"), opened)
    }
}
