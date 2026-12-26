package streams.core

import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import contract.ABI_VERSION
import contract.Action
import contract.ActionPause
import contract.ActionRequest
import contract.Address
import contract.BodyTarget
import contract.CoreConfig
import contract.CoreConfigTag
import contract.CoreIn
import contract.CoreInTag
import contract.CoreMode
import contract.CoreOut
import contract.DeviceClass
import contract.DriverEvent
import contract.DriverEventPosition
import contract.DriverEventTracks
import contract.Effect
import contract.EffectHttp
import contract.EffectLog
import contract.EffectOpen
import contract.EffectPlayer
import contract.EffectSecret
import contract.EffectStore
import contract.EffectView
import contract.Event
import contract.EventAction
import contract.EventActivity
import contract.EventAddress
import contract.EventDriver
import contract.EventHttpDone
import contract.EventHttpFailed
import contract.EventNetwork
import contract.EventSecretDone
import contract.EventStoreDone
import contract.EventUnsupported
import contract.EventVisibility
import contract.Form
import contract.HttpMethod
import contract.Nav
import contract.NoAnswerReason
import contract.NotificationCount
import contract.Profile
import contract.Screen
import contract.SecretOp
import contract.SessionState
import contract.StoreOp
import contract.Strings
import contract.Target
import contract.TextDirection
import contract.TitleDetail
import contract.WIRE_VERSION
import contract.WireDate
import contract.contractJson
import java.security.SecureRandom
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import streams.ports.Call
import streams.ports.Network
import streams.ports.NoReply
import streams.ports.Pictures
import streams.ports.Downloads
import streams.ports.SavedDownload
import streams.ports.Player
import streams.ports.Reel
import streams.ports.Reply
import streams.ports.Secrets
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.Store
import streams.ports.accountsRequiredAfter

/**
 * Steps the core and performs what it asks, through the ports. It holds no rules and no screens.
 * Everything runs on one thread, because a core handle is used from one thread at a time.
 */
class Host(
    private val network: Network,
    private val secrets: Secrets,
    private val store: Store,
    override val player: Player,
    override val reel: Reel,
    override val pictures: Pictures,
    private val deviceClass: DeviceClass,
    private val form: Form,
    private val version: String,
    private val server: String,
    override val downloads: Downloads? = null,
    private val offlineWordsByLanguage: Map<String, Map<String, String>> = emptyMap(),
) : Shell {
    private companion object {
        const val DEFAULT_LANGUAGE = "en"
        const val WAKE_CAP_MS = 60_000L
        const val TOUCH_EVERY_MS = 10_000L
        const val LOCAL_PLAYBACK_CHECK_MS = 30_000L
        val TITLE_KEY_PATTERN = Regex("^(movie|tv):[A-Za-z0-9_-]{1,64}$")
    }

    private val closed = AtomicBoolean(false)
    private val thread = HandlerThread("core").apply { start() }
    private val loop = Handler(thread.looper)
    private val localIo = Executors.newSingleThreadExecutor { task -> Thread(task, "offline-playback-check") }
    private val localPlaybackGeneration = AtomicLong()
    private val initialLanguage = java.util.Locale.getDefault().language.ifEmpty { DEFAULT_LANGUAGE }
    private val state = MutableStateFlow(Seen(offlineWords = offlineWordsByLanguage[initialLanguage]?.takeIf { it.isNotEmpty() }
        ?: offlineWordsByLanguage[initialLanguage.substringBefore('-')]?.takeIf { it.isNotEmpty() }
        ?: offlineWordsByLanguage[DEFAULT_LANGUAGE].orEmpty()))
    private var handle = 0L
    private var base = ""
    private var matched: String? = null
    private val queue = ArrayDeque<Event>()
    private var asks = 0
    private val waiting = HashMap<String, (Int, String) -> Unit>()
    private val retrying = HashSet<String>()
    private val trail = ArrayDeque<String>()
    private var here = "/"
    private var pendingTitleAddress: String? = null
    private var savedPlayback: SavedDownload? = null
    private var localPlaybackError: (() -> Unit)? = null
    private val wake = Runnable { send(emptyList()) }
    private val localPlaybackCheck = object : Runnable {
        override fun run() {
            val current = state.value
            val path = current.localPlayback ?: return
            val saved = savedPlayback
            val play = current.play
            val scope = current.sessionScope
            val active = current.active
            val server = current.server.trimEnd('/')
            if ((play == null && saved == null) || scope == null || active.isNullOrBlank() || server.isBlank() || downloads == null) return
            val title = saved?.title ?: play!!.title
            val episode = saved?.episode ?: play?.episode
            localIo.execute {
                val ready = downloads.ready("$server/$scope", title, episode)
                loop.post {
                    val latest = state.value
                    if (latest.localPlayback != path || latest.server.trimEnd('/') != server || latest.active != active || latest.sessionScope != scope || savedPlayback != saved || (saved == null && (latest.play?.title != play?.title || latest.play?.episode != play?.episode))) return@post
                    if (ready != path) state.update { it.copy(localPlayback = null) }
                    else loop.postDelayed(this, LOCAL_PLAYBACK_CHECK_MS)
                }
            }
        }
    }
    private var lastTouch = 0L

    override val seen: StateFlow<Seen> = state

    init {
        network.watch { online -> send(listOf(EventNetwork(online = online))) }
        player.listen { generation, event ->
            if (event is DriverEventPosition) {
                state.update { it.copy(positionMs = event.timeMs, lengthMs = event.durationMs ?: it.lengthMs) }
            }
            if (event is DriverEventTracks) state.update { it.copy(audio = event.audio, text = event.text) }
            send(listOf(EventDriver(event = event, generation = generation)))
        }
        base = server.trim().trimEnd('/')
        state.update { it.copy(server = base) }
        if (base.isNotEmpty()) {
            loop.post { open() }
        }
    }

    override fun retry() {
        loop.post {
            loop.removeCallbacks(wake)
            queue.clear()
            if (handle != 0L) {
                NativeCore.close(handle)
                handle = 0L
            }
            waiting.values.forEach { it(0, "") }
            waiting.clear()
            if (base.isNotEmpty()) open()
        }
    }

    private fun open() {
        val config = CoreConfig(
            app = "android",
            `class` = deviceClass,
            contract = WireDate(WIRE_VERSION),
            form = form,
            mode = CoreMode.LOCAL,
            os = "android",
            seed = seed(),
            type = CoreConfigTag.VALUE,
            version = version,
        )
        check(NativeCore.abi() == ABI_VERSION) { "this core has another ABI" }
        handle = NativeCore.open(contractJson.encodeToString(CoreConfig.serializer(), config).toByteArray())
        check(handle != 0L) { "the core did not open" }
        send(listOf(EventAddress(address = "/")))
    }

    private fun seed(): String {
        val bytes = ByteArray(16).also { SecureRandom().nextBytes(it) }
        return bytes.joinToString("") { "%02x".format(it) }
    }

    /** Validates and opens a title key from a reminder notification deep link once browsable. */
    fun openTitleKey(rawKey: String?) {
        val key = rawKey?.trim().orEmpty()
        if (!TITLE_KEY_PATTERN.matches(key)) return
        val address = Address.TITLE + key.replace(':', '-')
        loop.post {
            if (closed.get()) return@post
            val target = state.value.route?.target
            if (target in setOf(Target.HOME, Target.KIDS_HOME, Target.SCREEN, Target.TITLE, Target.WATCH)) {
                pendingTitleAddress = null
                if (here != address) {
                    trail.addLast(here)
                    here = address
                    deliver(listOf(EventAddress(address = address)))
                }
            } else {
                pendingTitleAddress = address
            }
        }
    }

    /** Stops timers, releases adapters and closes the native core handle cleanly on Activity teardown. */
    fun close() {
        if (!closed.compareAndSet(false, true)) return
        localPlaybackGeneration.incrementAndGet()
        loop.removeCallbacks(wake)
        loop.removeCallbacks(localPlaybackCheck)
        network.close()
        reel.releaseAll()
        player.release()
        localIo.shutdownNow()
        loop.post {
            queue.clear()
            retrying.clear()
            waiting.values.forEach { it(0, "") }
            waiting.clear()
            if (handle != 0L) {
                NativeCore.close(handle)
                handle = 0L
            }
            thread.quitSafely()
        }
    }

    override fun go(address: String) {
        loop.post {
            trail.addLast(here)
            here = address
            send(listOf(EventAddress(address = address)))
        }
    }

    /** The app left the screen or came back. Nobody can see a film off screen, so it pauses. */
    fun shown(visible: Boolean) {
        reel.hold(!visible)
        val pause = if (visible) emptyList() else listOf(EventAction(action = ActionPause))
        send(pause + EventVisibility(visible = visible))
    }

    /** A key or a touch. The core only needs to hear this now and then. */
    fun touched() {
        val now = SystemClock.elapsedRealtime()
        if (now - lastTouch < TOUCH_EVERY_MS) return
        lastTouch = now
        send(listOf(EventActivity()))
    }

    override fun swap(address: String) {
        loop.post {
            here = address
            send(listOf(EventAddress(address = address)))
        }
    }

    override fun back() {
        loop.post {
            here = trail.removeLastOrNull() ?: "/"
            send(listOf(EventAddress(address = here)))
        }
    }

    override fun act(action: Action) = send(listOf(EventAction(action = action)))

    override fun ask(path: String, reply: (Int, String) -> Unit) {
        loop.post {
            asks += 1
            val id = "ask-$asks"
            waiting[id] = reply
            val action = ActionRequest(method = HttpMethod.GET, path = path)
            send(listOf(EventAction(id = id, action = action)))
        }
    }

    override fun send(method: String, path: String, body: String, reply: (Int, String) -> Unit) {
        loop.post {
            asks += 1
            val id = "ask-$asks"
            waiting[id] = reply
            val action = ActionRequest(method = HttpMethod(method), path = path, body = body)
            send(listOf(EventAction(id = id, action = action)))
        }
    }

    override fun keep(profile: Profile) {
        state.update { now ->
            now.copy(profiles = now.profiles.map { if (it.id == profile.id) profile else it })
        }
    }

    override fun keepAll(profiles: List<Profile>) = state.update { it.copy(profiles = profiles) }

    override fun speak(language: String?) = readWords(language ?: DEFAULT_LANGUAGE, state.value.brand)

    override fun refreshNotifications() {
        if (state.value.active == null) return
        ask("/v1/notifications/count") { status, text ->
            if (status in 200..299) {
                val count = contractJson.decodeFromString(NotificationCount.serializer(), text)
                state.update { it.copy(unreadNotifications = count.unread.toInt()) }
            }
        }
    }

    override fun openLocalPlayback(path: String) {
        if (path.isBlank()) return
        val generation = localPlaybackGeneration.incrementAndGet()
        loop.post {
            savedPlayback = null
            val current = state.value
            val play = current.play ?: return@post
            val scope = current.sessionScope ?: return@post
            val adapter = downloads ?: return@post
            localIo.execute {
                val ready = adapter.ready("${current.server.trimEnd('/')}/$scope", play.title, play.episode)
                loop.post {
                    val latest = state.value
                    if (generation != localPlaybackGeneration.get() || ready != path || latest.server != current.server || latest.active != current.active || latest.sessionScope != scope || latest.play?.title != play.title || latest.play?.episode != play.episode) return@post
                    loop.removeCallbacks(localPlaybackCheck)
                    deliver(listOf(EventAction(action = ActionPause)))
                    state.update { it.copy(localPlayback = path) }
                    loop.postDelayed(localPlaybackCheck, LOCAL_PLAYBACK_CHECK_MS)
                }
            }
        }
    }

    override fun openSavedDownload(item: SavedDownload, onError: () -> Unit) {
        val generation = localPlaybackGeneration.incrementAndGet()
        loop.post {
            val current = state.value
            val scope = current.sessionScope
            val serverNow = current.server.trimEnd('/')
            if (scope.isNullOrBlank() || serverNow.isBlank() || current.active.isNullOrBlank() || downloads == null) { onError(); return@post }
            val active = current.active
            localIo.execute {
                val path = downloads.ready("$serverNow/$scope", item.title, item.episode)
                loop.post {
                    val latest = state.value
                    if (generation != localPlaybackGeneration.get()) return@post
                    if (path.isNullOrBlank() || latest.server.trimEnd('/') != serverNow || latest.active != active || latest.sessionScope != scope) { onError(); return@post }
                    loop.removeCallbacks(localPlaybackCheck)
                    localPlaybackGeneration.incrementAndGet()
                    deliver(listOf(EventAction(action = ActionPause)))
                    savedPlayback = item
                    localPlaybackError = onError
                    state.update { it.copy(localPlayback = path) }
                    loop.postDelayed(localPlaybackCheck, LOCAL_PLAYBACK_CHECK_MS)
                }
            }
        }
    }

    override fun removeSavedDownload(item: SavedDownload, onDone: (Boolean) -> Unit) {
        loop.post {
            val current = state.value
            val scope = current.sessionScope
            val serverNow = current.server.trimEnd('/')
            val active = current.active
            if (scope.isNullOrBlank() || serverNow.isBlank() || active.isNullOrBlank() || downloads == null) {
                onDone(false)
                return@post
            }
            localIo.execute {
                val removed = downloads.remove("$serverNow/$scope", item.title, item.episode)
                loop.post {
                    val latest = state.value
                    if (removed && latest.server.trimEnd('/') == serverNow && latest.active == active && latest.sessionScope == scope) {
                        val playingSame = savedPlayback?.let { it.title == item.title && it.episode == item.episode } == true
                        if (playingSame) {
                            closeLocalPlayback()
                        }
                    }
                    onDone(removed)
                }
            }
        }
    }

    override fun closeLocalPlayback() {
        localPlaybackGeneration.incrementAndGet()
        loop.removeCallbacks(localPlaybackCheck)
        savedPlayback = null
        localPlaybackError = null
        state.update { it.copy(localPlayback = null) }
    }

    override fun onLocalPlaybackError() {
        loop.post {
            val callback = localPlaybackError
            closeLocalPlayback()
            callback?.invoke()
        }
    }

    private fun send(events: List<Event>) {
        if (closed.get()) return
        loop.post {
            deliver(events)
        }
    }

    /** Runs events on the core loop when the caller already owns it. */
    private fun deliver(events: List<Event>) {
        if (closed.get() || handle == 0L) return
        queue.addAll(events)
        var rounds = 0
        do {
            val batch = queue.toList()
            queue.clear()
            val input = CoreIn(
                contract = WireDate(WIRE_VERSION),
                events = batch,
                monoMs = SystemClock.elapsedRealtime(),
                nowMs = System.currentTimeMillis(),
                type = CoreInTag.VALUE,
            )
            val text = contractJson.encodeToString(CoreIn.serializer(), input)
            val out = NativeCore.step(handle, text.toByteArray())
            apply(contractJson.decodeFromString(CoreOut.serializer(), String(out)))
            rounds += 1
        } while (queue.isNotEmpty() && rounds < 64)
    }

    /** The words of the interface, with the brand's name in them. */
    private fun readWords(language: String, brand: String) {
        ask("/v1/strings/$language") { status, text ->
            // A language this server does not have falls back to English, so a screen always has words.
            if (status !in 200..299 && language != DEFAULT_LANGUAGE) {
                readWords(DEFAULT_LANGUAGE, brand)
                return@ask
            }
            if (status in 200..299) {
                val read = contractJson.decodeFromString(Strings.serializer(), text)
                state.update { now ->
                    now.copy(
                        words = read.texts.mapValues { (_, word) -> word.replace("{brand}", brand) },
                        language = read.lang,
                        offlineWords = offlineWordsByLanguage[read.lang]?.takeIf { it.isNotEmpty() }
                            ?: offlineWordsByLanguage[read.lang.substringBefore('-')]?.takeIf { it.isNotEmpty() }
                            ?: offlineWordsByLanguage[DEFAULT_LANGUAGE].orEmpty(),
                        rtl = read.dir == TextDirection.RTL,
                    )
                }
            }
        }
    }

    /** A profile kept from an earlier run speaks its own language from the start. */
    private fun matchLanguage() {
        val now = state.value
        val wanted = now.profiles.firstOrNull { it.id == now.active }?.language ?: return
        if (wanted != now.language && wanted != matched) {
            matched = wanted
            readWords(wanted, now.brand)
        }
    }

    private fun apply(out: CoreOut) {
        out.view?.hello?.let { hello ->
            // Before any profile, the screens speak the device's language when the server has it.
            if (state.value.words.isEmpty()) {
                readWords(java.util.Locale.getDefault().language.ifEmpty { DEFAULT_LANGUAGE }, hello.brand.name)
            }
        }
        out.view?.let { view ->
            val prevActive = state.value.active
            val session = view.session
            if (session?.state == SessionState.SIGNED_OUT && retrying.isNotEmpty()) {
                val expired = retrying.toList()
                retrying.clear()
                expired.forEach { id -> waiting.remove(id)?.invoke(401, "") }
            }
            val incomingPlay = view.play
            val previousPlay = state.value.play
            state.update { now ->
                now.copy(
                    route = view.route ?: now.route,
                    device = view.deviceSignIn ?: now.device,
                    profiles = view.profiles?.profiles ?: now.profiles,
                    play = view.play ?: now.play,
                    brand = view.hello?.brand?.name ?: now.brand,
                    accountsRequired = accountsRequiredAfter(view.hello, now.accountsRequired),
                    active = if (session != null) session.profile else now.active,
                    sessionScope = if (session != null) session.scope else now.sessionScope,
                    localPlayback = if ((session != null && session.scope != now.sessionScope) || (view.route != null && view.route != now.route) || (incomingPlay != null && (incomingPlay.title != previousPlay?.title || incomingPlay.episode != previousPlay?.episode))) null else now.localPlayback,
                )
            }
            matchLanguage()
            if (state.value.active != null && state.value.active != prevActive) {
                refreshNotifications()
            }
            val routeTarget = state.value.route?.target
            if (routeTarget == Target.START || routeTarget == Target.SIGN_IN) {
                pendingTitleAddress = null
            } else {
                val queued = pendingTitleAddress
                if (queued != null && routeTarget in setOf(Target.HOME, Target.KIDS_HOME, Target.SCREEN)) {
                    pendingTitleAddress = null
                    trail.addLast(here)
                    here = queued
                    queue.addLast(EventAddress(address = queued))
                }
            }
        }
        loop.removeCallbacks(wake)
        out.nextWakeMs?.let { at ->
            val after = (at - SystemClock.elapsedRealtime()).coerceIn(0, WAKE_CAP_MS)
            loop.postDelayed(wake, after)
        }
        out.effects.forEach(::perform)
    }

    private fun perform(effect: Effect) {
        when (effect) {
            is EffectHttp -> http(effect)
            is EffectSecret -> queue.addLast(secret(effect))
            is EffectStore -> queue.addLast(kept(effect))
            is EffectPlayer -> player.command(effect.command)
            is EffectView -> effect.notice?.let { notice ->
                state.update { now ->
                    now.copy(
                        notice = notice.text.ifEmpty { now.words[notice.label] },
                        notices = now.notices + 1,
                    )
                }
            }
            is EffectOpen, is EffectLog -> Unit
            else -> queue.addLast(EventUnsupported(id = effect.id))
        }
    }

    private fun kept(effect: EffectStore): Event {
        val key = effect.key.orEmpty()
        return when (effect.op) {
            StoreOp.GET -> EventStoreDone(id = effect.id, value = store.get(key))
            StoreOp.PUT -> {
                store.put(key, effect.value.orEmpty())
                EventStoreDone(id = effect.id)
            }
            StoreOp.DELETE -> {
                store.delete(key)
                EventStoreDone(id = effect.id)
            }
            StoreOp.LIST -> EventStoreDone(id = effect.id, keys = store.keys(key))
            else -> EventUnsupported(id = effect.id)
        }
    }

    private fun secret(effect: EffectSecret): Event {
        val name = "core:${effect.name}"
        return when (effect.op) {
            SecretOp.GET -> EventSecretDone(id = effect.id, value = secrets.get(name))
            SecretOp.PUT -> {
                // A refused write is not a write. Saying it was done would sign the viewer out at
                // the next launch with no signal, where the core keeps the tokens in memory instead.
                if (secrets.put(name, effect.value.orEmpty())) {
                    EventSecretDone(id = effect.id)
                } else {
                    EventUnsupported(id = effect.id)
                }
            }
            else -> {
                secrets.drop(name)
                EventSecretDone(id = effect.id)
            }
        }
    }

    private fun http(effect: EffectHttp) {
        val call = Call(effect.method.value, base + effect.path, effect.headers.orEmpty(), effect.body, effect.deadlineMs)
        network.send(call) { answer ->
            when (answer) {
                is NoReply -> {
                    loop.post {
                        retrying.remove(effect.id)
                        waiting.remove(effect.id)?.invoke(0, "")
                    }
                    send(listOf(EventHttpFailed(id = effect.id, reason = NoAnswerReason(answer.reason))))
                }
                is Reply -> {
                    val good = answer.status in 200..299
                    val toScreen = effect.to == BodyTarget.SCREEN && good
                    if (toScreen) keep(effect.path, answer.text)
                    val carriedToken = effect.headers?.keys?.any { it.equals("Authorization", ignoreCase = true) } == true
                    loop.post {
                        if (answer.status == 401 && carriedToken && retrying.add(effect.id)) {
                            // Core answers a 401 on a token-carrying request by refreshing and
                            // re-emitting the same effect id; keep waiting until retry or sign-out.
                        } else {
                            retrying.remove(effect.id)
                            waiting.remove(effect.id)?.invoke(answer.status, answer.text)
                        }
                    }
                    val done = EventHttpDone(
                        id = effect.id,
                        body = answer.text.takeIf { !toScreen && it.isNotEmpty() },
                        headers = answer.etag?.let { mapOf("etag" to it) },
                        status = answer.status.toLong(),
                    )
                    send(listOf(done))
                }
            }
        }
    }

    private fun keep(path: String, text: String) {
        when {
            path.startsWith("/v1/nav") ->
                state.update { it.copy(nav = contractJson.decodeFromString(Nav.serializer(), text).items) }
            path.startsWith("/v1/screens/") ->
                state.update { it.copy(screen = contractJson.decodeFromString(Screen.serializer(), text)) }
            path.startsWith("/v1/notifications/count") ->
                state.update { it.copy(unreadNotifications = contractJson.decodeFromString(NotificationCount.serializer(), text).unread.toInt()) }
            path.contains("/titles/") && !path.contains("/seasons/") ->
                state.update { it.copy(detail = contractJson.decodeFromString(TitleDetail.serializer(), text)) }
        }
    }
}
