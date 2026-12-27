package streams.ports

import contract.Address
import java.net.URI
import java.net.URLDecoder
import java.nio.charset.StandardCharsets

private val ACTIVATE_CODE_PATTERN = Regex("^[A-Za-z0-9-]{1,32}$")

/**
 * Parses an Android `ACTION_VIEW` deep-link URI into an internal `/activate` route address for
 * [contract.v1.Target.TARGET_ACTIVATE], or returns `null` if the URI is not a valid activation
 * link for this app/server.
 *
 * Accepted forms:
 * - `https://<bound-host>/activate?code=ABCD-1234` (and `/tv2`, `http://` when bound server matches)
 * - `<allowedScheme>://activate?code=ABCD-1234` (and `tv2`)
 * - Without `?code=...`: returns bare `/activate`
 */
fun parseActivateDeepLink(
    rawUri: String?,
    boundServer: String = "",
    allowedScheme: String = "",
): String? {
    val trimmed = rawUri?.trim().orEmpty()
    if (trimmed.isEmpty()) return null
    val uri = runCatching { URI(trimmed) }.getOrNull() ?: return null
    val scheme = uri.scheme?.lowercase().orEmpty()
    if (scheme.isEmpty()) return null

    val isHttp = scheme == "http" || scheme == "https"
    val validRoute = if (isHttp) {
        val uriHost = uri.host?.lowercase().orEmpty()
        if (uriHost.isEmpty()) return null
        val boundHost = extractHost(boundServer)
        if (boundHost.isEmpty() || !uriHost.equals(boundHost, ignoreCase = true)) {
            return null
        }
        if (scheme == "http" && boundServer.trim().lowercase().startsWith("https://")) {
            return null
        }
        val path = uri.path.orEmpty().trimEnd('/').lowercase()
        path == "/activate" || path == "/tv2"
    } else {
        if (allowedScheme.isBlank() || !scheme.equals(allowedScheme.trim(), ignoreCase = true)) {
            return null
        }
        val host = uri.host?.lowercase().orEmpty()
        val path = uri.path.orEmpty().trim('/').lowercase()
        host == "activate" || host == "tv2" || (host.isEmpty() && (path == "activate" || path == "tv2"))
    }
    if (!validRoute) return null

    val rawQuery = uri.rawQuery.orEmpty()
    if (rawQuery.isEmpty()) return Address.ACTIVATE

    val codePair = rawQuery.split('&')
        .mapNotNull { part ->
            val eq = part.indexOf('=')
            if (eq < 0) null else part.substring(0, eq) to part.substring(eq + 1)
        }
        .firstOrNull { (k, _) -> k.equals("code", ignoreCase = true) }
        ?: return Address.ACTIVATE

    val decoded = runCatching {
        URLDecoder.decode(codePair.second, StandardCharsets.UTF_8.name())
    }.getOrNull()?.trim().orEmpty()

    if (decoded.isEmpty()) return Address.ACTIVATE
    if (!ACTIVATE_CODE_PATTERN.matches(decoded)) return null
    return "${Address.ACTIVATE}?code=${decoded.uppercase()}"
}

private fun extractHost(serverUrl: String): String {
    val clean = serverUrl.trim()
    if (clean.isEmpty()) return ""
    return runCatching { URI(clean).host?.lowercase().orEmpty() }.getOrDefault("")
}
