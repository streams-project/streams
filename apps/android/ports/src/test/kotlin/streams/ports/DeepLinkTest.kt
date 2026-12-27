package streams.ports

import contract.Address
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class DeepLinkTest {
    @Test
    fun `parses https activate and tv2 links with code normalization`() {
        assertEquals(
            "${Address.ACTIVATE}?code=AB12-CD34",
            parseActivateDeepLink(
                rawUri = "https://watch.example.org/activate?code=ab12-cd34",
                boundServer = "https://watch.example.org",
                allowedScheme = "bramble",
            ),
        )
        assertEquals(
            "${Address.ACTIVATE}?code=WXYZ-99",
            parseActivateDeepLink(
                rawUri = "https://watch.example.org/tv2/?foo=1&code=wxyz-99",
                boundServer = "https://watch.example.org",
                allowedScheme = "bramble",
            ),
        )
        assertEquals(
            Address.ACTIVATE,
            parseActivateDeepLink(
                rawUri = "https://watch.example.org/activate",
                boundServer = "https://watch.example.org",
                allowedScheme = "bramble",
            ),
        )
        assertEquals(
            Address.ACTIVATE,
            parseActivateDeepLink(
                rawUri = "https://watch.example.org/activate?code=",
                boundServer = "https://watch.example.org",
                allowedScheme = "bramble",
            ),
        )
    }

    @Test
    fun `parses custom app scheme activate links and rejects foreign schemes or hosts`() {
        assertEquals(
            "${Address.ACTIVATE}?code=Q7R8",
            parseActivateDeepLink(
                rawUri = "bramble://activate?code=q7r8",
                boundServer = "https://watch.example.org",
                allowedScheme = "bramble",
            ),
        )
        assertEquals(
            "${Address.ACTIVATE}?code=Q7R8",
            parseActivateDeepLink(
                rawUri = "bramble://tv2?code=q7r8",
                boundServer = "https://watch.example.org",
                allowedScheme = "bramble",
            ),
        )
        assertNull(
            parseActivateDeepLink(
                rawUri = "other://activate?code=q7r8",
                boundServer = "https://watch.example.org",
                allowedScheme = "bramble",
            ),
        )
        assertNull(
            parseActivateDeepLink(
                rawUri = "https://evil.example/activate?code=q7r8",
                boundServer = "https://watch.example.org",
                allowedScheme = "bramble",
            ),
        )
        // Fails closed when boundServer is blank or malformed, and refuses http:// downgrade on https:// servers.
        assertNull(
            parseActivateDeepLink(
                rawUri = "https://evil.example/activate?code=q7r8",
                boundServer = "",
                allowedScheme = "bramble",
            ),
        )
        assertNull(
            parseActivateDeepLink(
                rawUri = "http://watch.example.org/activate?code=q7r8",
                boundServer = "https://watch.example.org",
                allowedScheme = "bramble",
            ),
        )
        assertEquals(
            "${Address.ACTIVATE}?code=Q7R8",
            parseActivateDeepLink(
                rawUri = "http://192.168.1.10:8080/activate?code=q7r8",
                boundServer = "http://192.168.1.10:8080",
                allowedScheme = "bramble",
            ),
        )
    }

    @Test
    fun `rejects non-activate paths and malformed activation codes`() {
        assertNull(parseActivateDeepLink("https://watch.example.org/browse?code=AB12", "https://watch.example.org", "bramble"))
        assertNull(parseActivateDeepLink("https://watch.example.org/activate?code=../../etc", "https://watch.example.org", "bramble"))
        assertNull(parseActivateDeepLink("https://watch.example.org/activate?code=AB%20CD", "https://watch.example.org", "bramble"))
        assertNull(parseActivateDeepLink("https://watch.example.org/activate?code=" + "A".repeat(40), "https://watch.example.org", "bramble"))
        assertNull(parseActivateDeepLink(null, "https://watch.example.org", "bramble"))
        assertNull(parseActivateDeepLink("   ", "https://watch.example.org", "bramble"))
    }
}
