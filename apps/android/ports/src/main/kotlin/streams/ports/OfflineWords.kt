package streams.ports

import java.util.Locale

/**
 * Loads bundled offline-word files one language at a time and caches each result.
 *
 * Resolution order for a language tag (e.g. `ar-EG`):
 * 1. Exact lowercased tag (`ar-eg`)
 * 2. Plain language before `-` (`ar`)
 * 3. [defaultLanguage] (`en`)
 *
 * Missing files are cached as empty maps so they are never reopened on repeat lookups.
 */
class OfflineWordsCache(
    private val readFile: (String) -> Map<String, String>,
    private val defaultLanguage: String = "en",
) {
    private val cache = HashMap<String, Map<String, String>>()

    /** Lookup order for [language]: exact tag, base language without region, then [defaultLanguage]. */
    fun candidates(language: String): List<String> {
        val norm = language.trim().replace('_', '-').lowercase(Locale.ROOT)
        val out = ArrayList<String>(3)
        if (norm.isNotEmpty()) {
            out.add(norm)
            val base = norm.substringBefore('-')
            if (base.isNotEmpty() && base != norm) out.add(base)
        }
        val fallback = defaultLanguage.trim().lowercase(Locale.ROOT)
        if (fallback.isNotEmpty() && fallback !in out) out.add(fallback)
        return out
    }

    /**
     * Returns already-cached words for [language] if every candidate needed to resolve it is
     * cached, or `null` when at least one file still needs to be read.
     */
    @Synchronized
    fun cached(language: String): Map<String, String>? {
        for (code in candidates(language)) {
            val found = cache[code] ?: return null
            if (found.isNotEmpty()) return found
        }
        return emptyMap()
    }

    /**
     * Resolves [language] by reading only uncached candidate files in order and caching each one.
     */
    fun load(language: String): Map<String, String> {
        cached(language)?.let { return it }
        for (code in candidates(language)) {
            val already = synchronized(this) { cache[code] }
            val words = already ?: readFile(code).also { loaded ->
                synchronized(this) { cache[code] = loaded }
            }
            if (words.isNotEmpty()) return words
        }
        return emptyMap()
    }
}
