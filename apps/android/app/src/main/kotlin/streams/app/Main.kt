package streams.app

import android.app.UiModeManager
import android.content.Intent
import android.content.res.Configuration
import android.os.Bundle
import androidx.activity.enableEdgeToEdge
import android.view.KeyEvent
import android.view.MotionEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import contract.v1.Form
import org.json.JSONObject
import streams.adapters.FileStore
import streams.adapters.HttpNetwork
import streams.adapters.CoilPictures
import streams.adapters.LocalMediaPlayback
import streams.adapters.Media3Player
import streams.adapters.DownloadLine
import streams.adapters.Media3Reel
import streams.adapters.PrefsSecrets
import streams.adapters.ThisDevice
import streams.core.Host
import streams.phone.Root
import streams.ports.parseActivateDeepLink
import streams.tv.Television

/** Plugs adapters into ports and hands the surfaces the result. Nothing else knows both sides. */
class Main : ComponentActivity() {
    private lateinit var host: Host
    private var isTelevision: Boolean = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val modes = getSystemService(UiModeManager::class.java)
        val tv = modes.currentModeType == Configuration.UI_MODE_TYPE_TELEVISION
        isTelevision = tv
        host = Host(
            network = HttpNetwork(this),
            secrets = PrefsSecrets(this),
            store = FileStore(this),
            player = Media3Player(this),
            reel = Media3Reel(),
            pictures = CoilPictures(this),
            deviceClass = ThisDevice.deviceClass(this),
            form = if (tv) Form.FORM_TV else Form.FORM_PHONE,
            version = "0.1.0",
            server = BuildConfig.SERVER,
            downloads = if (tv) null else DownloadLine.of(this),
            offlineWordsByLanguage = readOfflineWords(isTelevision = tv),
        )
        if (savedInstanceState == null) {
            handleDeepLink(intent)
        }
        // A phone draws under its status and gesture bars, as the reference does; the pages pad for them.
        if (!tv) enableEdgeToEdge()
        setContent {
            if (tv) Television(host) else {
                Root(host, false)
                val seen by host.seen.collectAsState()
                seen.localPlayback?.let { address ->
                    val closeLabel = seen.words["say.close"]?.takeIf { it.isNotBlank() }
                        ?: seen.offlineWords["say.close"]
                    LocalFile(address, closeLabel, host::closeLocalPlayback, host::onLocalPlaybackError)
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleDeepLink(intent)
    }

    private fun handleDeepLink(intent: Intent?) {
        if (intent == null) return
        if (!isTelevision && intent.action == Intent.ACTION_VIEW) {
            val activateAddress = parseActivateDeepLink(
                rawUri = intent.dataString,
                boundServer = BuildConfig.SERVER,
                allowedScheme = BuildConfig.APP_SCHEME,
            )
            if (activateAddress != null) {
                intent.data = null
                host.openActivateAddress(activateAddress)
                return
            }
        }
        val titleKey = intent.getStringExtra("title_key") ?: return
        intent.removeExtra("title_key")
        host.openTitleKey(titleKey)
    }

    /** Bundled offline labels for the active locale (+ English fallback) so startup avoids parsing all locales. */
    private fun readOfflineWords(isTelevision: Boolean): Map<String, Map<String, String>> {
        if (isTelevision) return emptyMap()
        return runCatching {
            val locale = java.util.Locale.getDefault()
            val wanted = buildSet {
                val tag = locale.toLanguageTag().lowercase(java.util.Locale.ROOT)
                if (tag.isNotBlank()) add(tag)
                val lang = locale.language.lowercase(java.util.Locale.ROOT)
                if (lang.isNotBlank()) add(lang)
                add("en")
            }
            val files = assets.list("offline-words").orEmpty()
            val matched = files.filter { filename ->
                val code = filename.removeSuffix(".json").lowercase(java.util.Locale.ROOT)
                code in wanted || wanted.any { it.startsWith("$code-") }
            }.ifEmpty { files.filter { it == "en.json" } }
            matched.associate { filename ->
                val raw = assets.open("offline-words/$filename").bufferedReader().use { it.readText() }
                val json = JSONObject(raw)
                val map = buildMap {
                    val keys = json.keys()
                    while (keys.hasNext()) {
                        val key = keys.next()
                        val value = json.optString(key, "")
                        if (value.isNotEmpty()) put(key, value)
                    }
                }
                filename.removeSuffix(".json") to map
            }
        }.getOrDefault(emptyMap())
    }

    override fun onStart() {
        super.onStart()
        host.shown(true)
    }

    override fun onStop() {
        host.closeLocalPlayback()
        host.shown(false)
        super.onStop()
    }

    override fun onDestroy() {
        host.close()
        super.onDestroy()
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.action == KeyEvent.ACTION_DOWN) host.touched()
        return super.dispatchKeyEvent(event)
    }

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        if (event.action == MotionEvent.ACTION_DOWN) host.touched()
        return super.dispatchTouchEvent(event)
    }
}

@Composable
private fun LocalFile(
    address: String,
    closeLabel: String?,
    close: () -> Unit,
    onError: () -> Unit,
) {
    Dialog(onDismissRequest = close, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        val context = LocalContext.current
        var playback by remember(address) { mutableStateOf<LocalMediaPlayback?>(null) }
        DisposableEffect(context, address) {
            val local = LocalMediaPlayback.open(context, address, close, closeLabel, onError)
            playback = local
            if (local == null) onError()
            onDispose { local?.release() }
        }
        playback?.let { local ->
            AndroidView(factory = { local.view }, modifier = Modifier.fillMaxSize())
        }
    }
}
