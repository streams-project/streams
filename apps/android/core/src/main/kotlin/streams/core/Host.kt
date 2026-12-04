package streams.core

import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import contract.ABI_VERSION
import contract.WIRE_VERSION
import contract.v1.Action
import contract.v1.BodyTarget
import contract.v1.ContractDate
import contract.v1.CoreConfig
import contract.v1.CoreIn
import contract.v1.CoreMode
import contract.v1.CoreOut
import contract.v1.DeviceClass
import contract.v1.DriverEvent
import contract.v1.Effect
import contract.v1.Event
import contract.v1.Form
import contract.v1.HttpMethod
import contract.v1.Nav
import contract.v1.NoAnswerReason
import contract.v1.NotificationCount
import contract.v1.Profile
import contract.v1.Screen
import contract.v1.SecretOp
import contract.v1.StoreOp
import contract.v1.Strings
import contract.v1.TextDirection
import contract.v1.TitleDetail
import java.io.IOException
import java.security.SecureRandom
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import streams.ports.Actions
import streams.ports.Call
import streams.ports.Events
import streams.ports.Network
import streams.ports.NoReply
import streams.ports.Pictures
import streams.ports.Player
import streams.ports.Reel
import streams.ports.Reply
import streams.ports.Secrets
import streams.ports.Seen
import streams.ports.Shell
import streams.ports.Store
import streams.ports.after
import streams.ports.bytesOf
import streams.ports.readOrNull
import streams.ports.wakeAfter

/**
 * Steps the core and performs what it asks, through the ports. It holds no rules and no screens.
 * Everything runs on one thread, because a core handle is used from one thread at a time.
 *
 * The handle speaks contract.v1 protobuf everywhere (decision 82): the config, every step, every
 * body the core sends and reads, and everything it keeps. A screen reads an answer it asked for with
 * the generated class's `parseFrom`.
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
) : Shell {
    private companion object {
        const val DEFAULT_LANGUAGE = "en"
        const val WAKE_CAP_MS = 60_000L
        const val TOUCH_EVERY_MS = 10_000L
    }

    private val thread = HandlerThread("core").apply { start() }
    private val loop = Handler(thread.looper)
    private val state = MutableStateFlow(Seen())
    private var handle = 0L
    private var base = ""
    private var matched: String? = null
    private val queue = ArrayDeque<Event>()
    private var asks = 0
    private val waiting = HashMap<String, (Int, ByteArray) -> Unit>()
    private val trail = ArrayDeque<String>()
    private var here = "/"
    private val wake = Runnable { send(emptyList()) }
    private var lastTouch = 0L
    private val contract = ContractDate.newBuilder().setYmd(WIRE_VERSION.filter(Char::isDigit).toLong()).build()

    override val seen: StateFlow<Seen> = state

    init {
        network.watch { online ->
            send(listOf(Event.newBuilder().setNetwork(Event.Network.newBuilder().setOnline(online)).build()))
        }
        player.listen { generation, event ->
            if (event.kindCase == DriverEvent.KindCase.POSITION) {
                val position = event.position
                state.update {
                    it.copy(
                        positionMs = position.timeMs,
                        lengthMs = if (position.hasDurationMs()) position.durationMs else it.lengthMs,
                    )
                }
            }
            if (event.kindCase == DriverEvent.KindCase.TRACKS) {
                state.update { it.copy(audio = event.tracks.audioList, text = event.tracks.textList) }
            }
            val driver = Event.Driver.newBuilder().setGeneration(generation.toInt()).setEvent(event)
            send(listOf(Event.newBuilder().setDriver(driver).build()))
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
            waiting.values.forEach { it(0, ByteArray(0)) }
            waiting.clear()
            if (base.isNotEmpty()) open()
        }
    }

    private fun open() {
        val config = CoreConfig.newBuilder()
            .setApp("android")
            .setClass_(deviceClass)
            .setContract(contract)
            .setForm(form)
            .setMode(CoreMode.CORE_MODE_LOCAL)
            .setOs("android")
            .setSeed(seed())
            .setVersion(version)
            .build()
        check(NativeCore.abi() == ABI_VERSION) { "this core has another ABI" }
        handle = NativeCore.openProto(config.toByteArray())
        check(handle != 0L) { "the core did not open" }
        send(listOf(Events.address("/")))
    }

    private fun seed(): String {
        val bytes = ByteArray(16).also { SecureRandom().nextBytes(it) }
        return bytes.joinToString("") { "%02x".format(it) }
    }

    override fun go(address: String) {
        loop.post {
            trail.addLast(here)
            here = address
            send(listOf(Events.address(address)))
        }
    }

    /** The app left the screen or came back. Nobody can see a film off screen, so it pauses. */
    fun shown(visible: Boolean) {
        reel.hold(!visible)
        val pause = if (visible) emptyList() else listOf(Events.action(Actions.pause()))
        val seen = Event.newBuilder().setVisibility(Event.Visibility.newBuilder().setVisible(visible)).build()
        send(pause + seen)
    }

    /** A key or a touch. The core only needs to hear this now and then. */
    fun touched() {
        val now = SystemClock.elapsedRealtime()
        if (now - lastTouch < TOUCH_EVERY_MS) return
        lastTouch = now
        send(listOf(Event.newBuilder().setActivity(Event.Activity.getDefaultInstance()).build()))
    }

    override fun swap(address: String) {
        loop.post {
            here = address
            send(listOf(Events.address(address)))
        }
    }

    override fun back() {
        loop.post {
            here = trail.removeLastOrNull() ?: "/"
            send(listOf(Events.address(here)))
        }
    }

    override fun act(action: Action) = send(listOf(Events.action(action)))

    override fun ask(path: String, reply: (Int, ByteArray) -> Unit) = request("GET", path, null, reply)

    override fun send(method: String, path: String, body: ByteArray, reply: (Int, ByteArray) -> Unit) =
        request(method, path, body, reply)

    private fun request(method: String, path: String, body: ByteArray?, reply: (Int, ByteArray) -> Unit) {
        loop.post {
            asks += 1
            val id = "ask-$asks"
            waiting[id] = reply
            val prepared = Action.Request.newBuilder()
                .setMethod(HttpMethod.valueOf("HTTP_METHOD_${method.uppercase()}"))
                .setPath(path)
                .apply { body?.let { setBody(bytesOf(it)) } }
            send(listOf(Events.action(Action.newBuilder().setRequest(prepared).build(), id)))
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
        ask("/v1/notifications/count") { status, body ->
            if (status in 200..299) {
                readOrNull { NotificationCount.parseFrom(body) }?.let { count ->
                    state.update { it.copy(unreadNotifications = count.unread) }
                }
            }
        }
    }

    private fun send(events: List<Event>) {
        loop.post {
            if (handle == 0L) return@post
            queue.addAll(events)
            var rounds = 0
            do {
                val batch = queue.toList()
                queue.clear()
                val input = CoreIn.newBuilder()
                    .setContract(contract)
                    .addAllEvents(batch)
                    .setMonoMs(SystemClock.elapsedRealtime())
                    .setNowMs(System.currentTimeMillis())
                    .build()
                val out = NativeCore.step(handle, input.toByteArray())
                apply(CoreOut.parseFrom(out))
                rounds += 1
            } while (queue.isNotEmpty() && rounds < 64)
        }
    }

    /** The words of the interface, with the brand's name in them. */
    private fun readWords(language: String, brand: String) {
        ask("/v1/strings/$language") { status, body ->
            // A language this server does not have falls back to English, so a screen always has words.
            if (status !in 200..299 && language != DEFAULT_LANGUAGE) {
                readWords(DEFAULT_LANGUAGE, brand)
                return@ask
            }
            if (status in 200..299) {
                val read = readOrNull { Strings.parseFrom(body) } ?: return@ask
                state.update { now ->
                    now.copy(
                        words = read.texts.valuesMap.mapValues { (_, word) -> word.replace("{brand}", brand) },
                        language = read.lang,
                        rtl = read.dir == TextDirection.TEXT_DIRECTION_RTL,
                    )
                }
            }
        }
    }

    /** A profile kept from an earlier run speaks its own language from the start. */
    private fun matchLanguage() {
        val now = state.value
        val profile = now.profiles.firstOrNull { it.id == now.active } ?: return
        if (!profile.hasLanguage()) return
        val wanted = profile.language
        if (wanted != now.language && wanted != matched) {
            matched = wanted
            readWords(wanted, now.brand)
        }
    }

    private fun apply(out: CoreOut) {
        if (out.hasView()) {
            val view = out.view
            // Before any profile, the screens speak the device's language when the server has it.
            if (view.hasHello() && state.value.words.isEmpty()) {
                readWords(java.util.Locale.getDefault().language.ifEmpty { DEFAULT_LANGUAGE }, view.hello.brand.name)
            }
            val prevActive = state.value.active
            state.update { it.after(view) }
            matchLanguage()
            if (state.value.active != null && state.value.active != prevActive) {
                refreshNotifications()
            }
        }
        loop.removeCallbacks(wake)
        wakeAfter(out, SystemClock.elapsedRealtime(), WAKE_CAP_MS)?.let { after -> loop.postDelayed(wake, after) }
        out.effectsList.forEach(::perform)
    }

    private fun perform(effect: Effect) {
        when (effect.bodyCase) {
            Effect.BodyCase.HTTP -> http(effect.id, effect.http)
            Effect.BodyCase.SECRET -> queue.addLast(secret(effect.id, effect.secret))
            Effect.BodyCase.STORE -> queue.addLast(kept(effect.id, effect.store))
            Effect.BodyCase.PLAYER -> player.command(effect.player.command)
            Effect.BodyCase.VIEW -> if (effect.view.hasNotice()) {
                val notice = effect.view.notice
                state.update { now ->
                    now.copy(
                        notice = notice.text.ifEmpty { now.words[notice.label] },
                        notices = now.notices + 1,
                    )
                }
            }
            Effect.BodyCase.OPEN, Effect.BodyCase.LOG -> Unit
            else -> queue.addLast(unsupported(effect.id))
        }
    }

    private fun unsupported(id: String): Event =
        Event.newBuilder().setId(id).setUnsupported(Event.Unsupported.getDefaultInstance()).build()

    private fun storeDone(id: String, value: ByteArray? = null, keys: List<String> = emptyList()): Event {
        val done = Event.StoreDone.newBuilder().addAllKeys(keys).apply { value?.let { setValue(bytesOf(it)) } }
        return Event.newBuilder().setId(id).setStoreDone(done).build()
    }

    private fun secretDone(id: String, value: ByteArray? = null): Event {
        val done = Event.SecretDone.newBuilder().apply { value?.let { setValue(bytesOf(it)) } }
        return Event.newBuilder().setId(id).setSecretDone(done).build()
    }

    private fun kept(id: String, effect: Effect.Store): Event = try {
        val key = effect.key
        when (effect.op) {
            StoreOp.STORE_OP_GET -> storeDone(id, value = store.get(key))
            StoreOp.STORE_OP_PUT -> {
                store.put(key, effect.value.toByteArray())
                storeDone(id)
            }
            StoreOp.STORE_OP_DELETE -> {
                store.delete(key)
                storeDone(id)
            }
            StoreOp.STORE_OP_LIST -> storeDone(id, keys = store.keys(key))
            else -> unsupported(id)
        }
    } catch (_: IOException) {
        Event.newBuilder().setId(id).setCancelled(Event.Cancelled.getDefaultInstance()).build()
    }

    private fun secret(id: String, effect: Effect.Secret): Event {
        val name = "core:${effect.name}"
        return when (effect.op) {
            SecretOp.SECRET_OP_GET -> secretDone(id, secrets.get(name))
            SecretOp.SECRET_OP_PUT -> {
                // A refused write is not a write. Saying it was done would sign the viewer out at
                // the next launch with no signal, where the core keeps the tokens in memory instead.
                if (secrets.put(name, effect.value.toByteArray())) secretDone(id) else unsupported(id)
            }
            SecretOp.SECRET_OP_DELETE -> {
                secrets.drop(name)
                secretDone(id)
            }
            else -> unsupported(id)
        }
    }

    private fun http(id: String, effect: Effect.Http) {
        val method = effect.method.name.removePrefix("HTTP_METHOD_")
        val body = if (effect.hasBody()) effect.body.toByteArray() else null
        val call = Call(method, base + effect.path, effect.headersMap, body, effect.deadlineMs.toLong())
        network.send(call) { answer ->
            when (answer) {
                is NoReply -> {
                    loop.post { waiting.remove(id)?.invoke(0, ByteArray(0)) }
                    val reason = NoAnswerReason.valueOf("NO_ANSWER_REASON_${answer.reason.uppercase()}")
                    val failed = Event.HttpFailed.newBuilder().setReason(reason)
                    send(listOf(Event.newBuilder().setId(id).setHttpFailed(failed).build()))
                }
                is Reply -> {
                    val good = answer.status in 200..299
                    val toScreen = effect.to == BodyTarget.BODY_TARGET_SCREEN && good
                    if (toScreen) keep(effect.path, answer.body)
                    loop.post { waiting.remove(id)?.invoke(answer.status, answer.body) }
                    val done = Event.HttpDone.newBuilder().setStatus(answer.status)
                    if (!toScreen && answer.body.isNotEmpty()) done.setBody(bytesOf(answer.body))
                    answer.etag?.let { done.putHeaders("etag", it) }
                    send(listOf(Event.newBuilder().setId(id).setHttpDone(done).build()))
                }
            }
        }
    }

    private fun keep(path: String, body: ByteArray) {
        when {
            path.startsWith("/v1/nav") ->
                readOrNull { Nav.parseFrom(body) }?.let { nav -> state.update { it.copy(nav = nav.itemsList) } }
            path.startsWith("/v1/screens/") ->
                readOrNull { Screen.parseFrom(body) }?.let { screen -> state.update { it.copy(screen = screen) } }
            path.startsWith("/v1/notifications/count") ->
                readOrNull { NotificationCount.parseFrom(body) }?.let { count ->
                    state.update { it.copy(unreadNotifications = count.unread) }
                }
            path.contains("/titles/") && !path.contains("/seasons/") ->
                readOrNull { TitleDetail.parseFrom(body) }?.let { detail -> state.update { it.copy(detail = detail) } }
        }
    }
}
