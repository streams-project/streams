package streams.app

import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import contract.v1.DeviceClass
import contract.v1.DriverCommand
import contract.v1.DriverEvent
import contract.v1.Form
import contract.v1.Strings
import contract.v1.TextDirection
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import streams.core.Host
import streams.ports.Answer
import streams.ports.Call
import streams.ports.Network
import streams.ports.NoPictures
import streams.ports.Player
import streams.ports.Reel
import streams.ports.Secrets
import streams.ports.Store
import streams.tv.Lost

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class OfflineWordsHostTest {
    @get:Rule
    val compose = createComposeRule()

    private fun repoStrings(code: String): Map<String, String> {
        var dir: File? = File(System.getProperty("user.dir") ?: ".")
        while (dir != null && !File(dir, "strings/$code.json").isFile) {
            dir = dir.parentFile
        }
        val file = File(requireNotNull(dir) { "repo root not found" }, "strings/$code.json")
        return parseOfflineWordsJson(file.readText())
    }

    private fun hostFor(
        form: Form,
        initialLanguage: String,
        readOfflineWords: (String) -> Map<String, String>,
    ): Host = Host(
        network = object : Network {
            override fun send(call: Call, done: (Answer) -> Unit) = Unit
            override fun watch(changed: (online: Boolean) -> Unit) = Unit
        },
        secrets = object : Secrets {
            override fun get(name: String): ByteArray? = null
            override fun put(name: String, value: ByteArray): Boolean = true
            override fun drop(name: String) = Unit
        },
        store = object : Store {
            override fun get(key: String): ByteArray? = null
            override fun put(key: String, value: ByteArray) = Unit
            override fun delete(key: String) = Unit
            override fun keys(prefix: String): List<String> = emptyList()
        },
        player = object : Player {
            override fun command(given: DriverCommand) = Unit
            override fun listen(report: (Long, DriverEvent) -> Unit) = Unit
            override fun picture(context: Any): Any = Any()
            override fun now(): Long = 0L
            override fun lift(share: Float) = Unit
            override fun wordsLook(size: Int, color: String, background: String) = Unit
        },
        reel = object : Reel {
            override fun picture(context: Any, url: String, loop: Boolean, ready: () -> Unit, ended: () -> Unit): Any = Any()
            override fun play(picture: Any, on: Boolean) = Unit
            override fun release(picture: Any) = Unit
            override fun hold(still: Boolean) = Unit
        },
        pictures = NoPictures,
        deviceClass = if (form == Form.FORM_TV) DeviceClass.DEVICE_CLASS_TV else DeviceClass.DEVICE_CLASS_PHONE,
        form = form,
        version = "0.1.0",
        server = "",
        downloads = null,
        readOfflineWords = readOfflineWords,
        initialLanguage = initialLanguage,
    )

    private fun collectLabels(node: SemanticsNode, out: MutableList<String>) {
        node.config.getOrNull(SemanticsProperties.Text)?.forEach { out += it.text }
        node.config.getOrNull(SemanticsProperties.ContentDescription)?.forEach { out += it }
        node.children.forEach { collectLabels(it, out) }
    }

    @Test
    fun tvWithNoServerHeardShowsBothOfflineWordsThroughMainAndHost() {
        val assets = RuntimeEnvironment.getApplication().assets
        val enBook = repoStrings("en")
        val opened = CopyOnWriteArrayList<String>()
        val realMainReader = offlineWordsReader(assets, isTelevision = true)
        val host = hostFor(
            form = Form.FORM_TV,
            initialLanguage = "en-GB",
            readOfflineWords = { code ->
                opened += code
                realMainReader(code)
            },
        )
        try {
            // Startup on TV parsed only the active locale chain (en-gb miss + en hit), never all 18 files.
            assertEquals(listOf("en-gb", "en"), opened.toList())
            assertFalse("TV must keep say.close offline", host.seen.value.offlineWords["say.close"].isNullOrBlank())

            val seen = host.seen.value.copy(server = "https://bramble.example")
            compose.setContent { Lost(host, seen) }
            compose.waitForIdle()

            val labels = mutableListOf<String>()
            collectLabels(compose.onRoot().fetchSemanticsNode(), labels)
            val expectedNoServer = enBook.getValue("error.no_server")
            val expectedRetry = enBook.getValue("problem.retry")
            assertTrue("TV Lost screen must show error.no_server ($expectedNoServer), saw: $labels", labels.any { it.contains(expectedNoServer) })
            assertTrue("TV Lost screen must show problem.retry ($expectedRetry), saw: $labels", labels.any { it.contains(expectedRetry) })
        } finally {
            host.close()
        }
    }

    @Test
    fun deviceEnglishWithArabicProfileLoadsArabicOfflineWordsOffMainThread() {
        val assets = RuntimeEnvironment.getApplication().assets
        val enBook = repoStrings("en")
        val arBook = repoStrings("ar")
        val mainThreadName = Thread.currentThread().name
        val arLoadedLatch = CountDownLatch(1)
        val arThread = AtomicReference<String>("")
        val opened = CopyOnWriteArrayList<String>()
        val realMainReader = offlineWordsReader(assets, isTelevision = false)

        val host = hostFor(
            form = Form.FORM_PHONE,
            initialLanguage = "en-US",
            readOfflineWords = { code ->
                opened += code
                val loaded = realMainReader(code)
                if (code == "ar") {
                    arThread.set(Thread.currentThread().name)
                    arLoadedLatch.countDown()
                }
                loaded
            },
        )
        try {
            // Device is English: startup loaded English offline words and did not touch Arabic yet.
            assertEquals(enBook.getValue("error.no_server"), host.seen.value.offlineWords["error.no_server"])
            assertFalse("Startup on English device must not parse ar.json", "ar" in opened)

            // Open profile whose server strings language is Arabic.
            val arStrings = Strings.newBuilder()
                .setLang("ar")
                .setDir(TextDirection.TEXT_DIRECTION_RTL)
                .build()
            host.applyStrings(arStrings, "Streams")

            assertTrue("Arabic offline words must load on demand", arLoadedLatch.await(3, TimeUnit.SECONDS))
            assertNotEquals("Profile language offline words must load off main thread", mainThreadName, arThread.get())

            // Wait briefly for StateFlow update after read returns.
            val deadline = System.currentTimeMillis() + 3_000
            while (host.seen.value.offlineWords["error.no_server"] != arBook.getValue("error.no_server") && System.currentTimeMillis() < deadline) {
                Thread.sleep(10)
            }
            assertEquals(arBook.getValue("error.no_server"), host.seen.value.offlineWords["error.no_server"])
            assertEquals(arBook.getValue("problem.retry"), host.seen.value.offlineWords["problem.retry"])

            // Region tag ar-EG falls back to cached ar without re-reading ar.json.
            val arReadsBeforeRegion = opened.count { it == "ar" }
            host.applyStrings(Strings.newBuilder().setLang("ar-EG").setDir(TextDirection.TEXT_DIRECTION_RTL).build(), "Streams")
            val regionDeadline = System.currentTimeMillis() + 3_000
            while ("ar-eg" !in opened && System.currentTimeMillis() < regionDeadline) {
                Thread.sleep(10)
            }
            Thread.sleep(50)
            assertEquals(arBook.getValue("error.no_server"), host.seen.value.offlineWords["error.no_server"])
            assertEquals("Cached ar.json must not be re-read for ar-EG", arReadsBeforeRegion, opened.count { it == "ar" })

            // Unknown language falls back to cached English.
            host.applyStrings(Strings.newBuilder().setLang("zz").setDir(TextDirection.TEXT_DIRECTION_LTR).build(), "Streams")
            val fallbackDeadline = System.currentTimeMillis() + 3_000
            while (host.seen.value.offlineWords["error.no_server"] != enBook.getValue("error.no_server") && System.currentTimeMillis() < fallbackDeadline) {
                Thread.sleep(10)
            }
            assertEquals(enBook.getValue("error.no_server"), host.seen.value.offlineWords["error.no_server"])
        } finally {
            host.close()
        }
    }
}
