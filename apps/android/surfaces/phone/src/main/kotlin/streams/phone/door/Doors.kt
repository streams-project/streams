package streams.phone

import android.animation.ValueAnimator
import android.os.SystemClock
import androidx.activity.compose.BackHandler
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import contract.Address
import contract.v1.AccountStep
import contract.v1.AccountStepState
import contract.v1.Action
import contract.v1.DeviceDecision
import contract.v1.DeviceSignInState
import contract.v1.ImageRole
import contract.v1.PublicTitles
import contract.v1.RecoveryFinish
import contract.v1.RecoveryStart
import contract.v1.SignUp
import contract.v1.TitleDetail
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import streams.ports.ActionDeviceSignIn
import streams.ports.ActionSendCode
import streams.ports.ActionSignIn
import streams.ports.ActionSignInCode
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Accent
import streams.shared.Art
import streams.shared.Corner
import streams.shared.Join
import streams.shared.Muted
import streams.shared.PhoneBack as Back
import streams.shared.R
import streams.shared.Raised
import streams.shared.decoration
import streams.shared.fill
import streams.shared.number
import streams.shared.read
import streams.shared.sendStatus
import streams.shared.tall
import streams.shared.wide

/** How long each title stands behind the first page, and how long one takes to become the next. */
private const val STANDS_MS = 4400
private const val TURNS_MS = 500

private val DoorShade = Brush.verticalGradient(
    0f to Back.copy(alpha = 0.7f),
    0.2f to Back.copy(alpha = 0f),
    0.38f to Back.copy(alpha = 0f),
    0.7f to Back.copy(alpha = 0.94f),
    1f to Back,
)

/**
 * The first page for someone who has not signed in (`Target.TARGET_START`): today's titles, one
 * after another behind the words, and the two ways in. A server offers a visitor those titles only
 * when its owner has said it may; with none the page stands on its mark. [joins] is told that the
 * way in was to join, so the page it opens starts there.
 */
@Composable
fun Door(shell: Shell, seen: Seen, joins: (Boolean) -> Unit = {}) {
    val titles by produceState(emptyList<TitleDetail>()) {
        value = shell.read("/v1/public/trending", PublicTitles::parseFrom)?.titlesList.orEmpty()
            .filter { wide(it.imagesList) != null || tall(it.imagesList) != null }.take(6)
    }
    var at by remember { mutableStateOf(0) }
    val near = remember { Animatable(1f) }
    // Without movement the pictures change and do not draw nearer.
    val moves = remember { ValueAnimator.areAnimatorsEnabled() }
    LaunchedEffect(titles.size) {
        while (titles.size > 1) {
            near.snapTo(1f)
            if (moves) near.animateTo(1.06f, tween(STANDS_MS, easing = LinearEasing)) else delay(STANDS_MS.toLong())
            at = (at + 1) % titles.size
        }
    }
    fun enter(joining: Boolean) {
        joins(joining)
        shell.go(Address.SIGN_IN)
    }

    Box(Modifier.fillMaxSize().background(Back)) {
        if (titles.isNotEmpty()) {
            BoxWithConstraints(Modifier.fillMaxSize().decoration()) {
                Crossfade(at, animationSpec = tween(TURNS_MS)) { one ->
                    val images = titles[one].imagesList
                    val widePx = with(androidx.compose.ui.platform.LocalDensity.current) { maxWidth.roundToPx() }
                    val bare = streams.shared.findArt(images, ImageRole.IMAGE_ROLE_ART, widePx)
                    val url = if (maxWidth > maxHeight) wide(images, widePx) else bare ?: tall(images, widePx) ?: wide(images, widePx)
                    Art(
                        url,
                        Modifier.fillMaxSize().clipToBounds().graphicsLayer {
                            val size = if (one == at) near.value else 1.06f
                            scaleX = size
                            scaleY = size
                        },
                        wide = maxWidth,
                        high = maxHeight,
                    )
                }
                Box(Modifier.fillMaxSize().background(DoorShade))
            }
        }
        Column(Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding()) {
            Row(
                Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 6.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                DoorMark(38, Modifier.semantics { contentDescription = seen.brand })
                DoorHelp(seen, 8) { shell.go(Address.HELP) }
            }
            Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.BottomCenter) {
                Column(
                    Modifier.verticalScroll(rememberScrollState()).padding(start = 20.dp, end = 20.dp, bottom = 16.dp)
                        .widthIn(max = 420.dp).fillMaxWidth(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    if (titles.isEmpty()) {
                        DoorMark(96)
                        Spacer(Modifier.height(48.dp))
                    } else {
                        Crossfade(at, animationSpec = tween(TURNS_MS)) { one -> DoorTitle(titles[one], seen.word("door.trending")) }
                        Row(
                            Modifier.padding(top = 18.dp, bottom = 26.dp).decoration(),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            titles.indices.forEach { dot ->
                                Box(Modifier.size(6.dp).background(Color.White.copy(alpha = if (dot == at) 1f else 0.35f), CircleShape))
                            }
                        }
                    }
                    Say(together(seen.word("door.lead")), 17, Modifier.padding(bottom = 20.dp), weight = FontWeight.Medium, align = TextAlign.Center)
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        WideButton(seen.word("door.join"), high = 52.dp, size = 17, fill = Join) { enter(true) }
                        WideButton(seen.word("door.sign_in"), high = 52.dp, size = 17, fill = Color.White.copy(alpha = 0.16f)) { enter(false) }
                    }
                }
            }
        }
    }
}

/** The mark in a square of [box], with the room round it that its own file leaves. */
@Composable
private fun DoorMark(box: Int, modifier: Modifier = Modifier) {
    Box(modifier.size(box.dp), contentAlignment = Alignment.Center) { Mark((box * 0.72f).dp) }
}

/** One of today's titles over its picture: what it is, and its own lettering or its name. */
@Composable
private fun DoorTitle(title: TitleDetail, trending: String) {
    val logo = title.imagesList.firstOrNull { it.role == ImageRole.IMAGE_ROLE_LOGO }?.url?.takeIf { it.isNotBlank() }
    var failed by remember(logo) { mutableStateOf(false) }
    Column(
        Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Say(trending, 14, ink = QuietInk, weight = FontWeight.Bold, align = TextAlign.Center)
        if (logo != null && !failed) {
            AsyncImage(logo, title.name, Modifier.size(240.dp, 84.dp), alignment = Alignment.BottomCenter, contentScale = ContentScale.Fit, onError = { failed = true })
        } else {
            Say(title.name, 30, weight = FontWeight.ExtraBold, align = TextAlign.Center, most = 2)
        }
    }
}

/** The way to the help, at the end of the bar of the pages before anyone is signed in. */
@Composable
private fun DoorHelp(seen: Seen, side: Int, go: () -> Unit) {
    WordButton(seen.word("door.help"), side = side.dp, go = go)
}

private enum class Way { PASSWORD, CODE, JOIN, RECOVER }

/**
 * Signing in with a password or a code sent by mail, joining, and choosing a new password
 * (`Target.TARGET_SIGN_IN`). The core signs people in and says how far it has got; joining and a new
 * password are asked for from here. [joining] opens the page on joining.
 */
@Composable
fun SignIn(shell: Shell, seen: Seen, joining: Boolean = false) {
    var way by remember { mutableStateOf(if (joining) Way.JOIN else Way.PASSWORD) }
    var email by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var name by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    var fresh by remember { mutableStateOf("") }
    // The mail with the new password's code has been asked for.
    var recovering by remember { mutableStateOf(false) }
    // The mail with the code to sign in by has gone out.
    var mailed by remember { mutableStateOf(false) }
    var working by remember { mutableStateOf(false) }
    var good by remember { mutableStateOf<String?>(null) }
    var wrong by remember { mutableStateOf<String?>(null) }
    // How many notices had been said when the core was last asked. Only a later one is its answer.
    var before by remember { mutableStateOf<Int?>(null) }
    // When another code may be asked for, on the clock that does not stop.
    var again by remember { mutableLongStateOf(0L) }
    val scope = rememberCoroutineScope()

    val step = seen.account
    val busy = working || step?.state == AccountStepState.ACCOUNT_STEP_STATE_SENDING
    val sent = way == Way.CODE && mailed
    val address = email.trim()
    val digits = code.trim()

    // Where the last visit got to is not news to this one.
    var known by remember { mutableStateOf(step) }
    LaunchedEffect(step) {
        if (step == known) return@LaunchedEffect
        known = step
        if (step?.step == AccountStep.ACCOUNT_STEP_SEND_CODE && step.state == AccountStepState.ACCOUNT_STEP_STATE_DONE) {
            mailed = true
            again = SystemClock.elapsedRealtime() + step.resendIn * 1000L
        }
    }
    LaunchedEffect(seen.notices) {
        val asked = before ?: return@LaunchedEffect
        if (seen.notices <= asked) return@LaunchedEffect
        wrong = seen.notice?.takeIf { it.isNotBlank() } ?: seen.word("error.try_again")
        before = null
    }

    fun turn(to: Way) {
        way = to
        wrong = null
        good = null
        code = ""
        fresh = ""
        password = ""
        before = null
        recovering = false
        mailed = false
    }

    fun ask(action: Action) {
        wrong = null
        good = null
        before = seen.notices
        shell.act(action)
    }

    fun post(path: String, body: ByteArray, done: () -> Unit) {
        working = true
        wrong = null
        scope.launch {
            val reply = shell.sendStatus("POST", path, body)
            working = false
            if (reply.status in 200..299) done() else wrong = seen.refusal(reply.body)
        }
    }

    fun longEnough(typed: String): Boolean {
        if (typed.codePointCount(0, typed.length) >= seen.limits.passwordMin) return true
        wrong = seen.word("error.password")
        return false
    }

    val ready = address.contains('@') && when (way) {
        Way.PASSWORD -> password.isNotEmpty()
        Way.CODE -> !sent || digits.isNotEmpty()
        Way.JOIN -> password.isNotEmpty() && name.isNotBlank()
        Way.RECOVER -> !recovering || (digits.isNotEmpty() && fresh.isNotEmpty())
    }

    fun send() {
        if (busy || !ready) return
        when (way) {
            Way.PASSWORD -> ask(ActionSignIn(email = address, password = password))
            Way.CODE -> ask(if (mailed) ActionSignInCode(email = address, code = digits) else ActionSendCode(email = address))
            Way.JOIN -> if (longEnough(password)) {
                val body = SignUp.newBuilder().setEmail(address).setPassword(password).setFirstName(name.trim()).setLastName("").build()
                post("/v1/auth/signup", body.toByteArray()) {
                    turn(Way.PASSWORD)
                    good = seen.word("signin.join_done")
                }
            }
            Way.RECOVER -> if (!recovering) {
                post("/v1/auth/recovery/start", RecoveryStart.newBuilder().setEmail(address).build().toByteArray()) { recovering = true }
            } else if (longEnough(fresh)) {
                val chosen = fresh
                val body = RecoveryFinish.newBuilder().setEmail(address).setCode(digits).setNewPassword(chosen).build()
                post("/v1/auth/recovery/finish", body.toByteArray()) {
                    turn(Way.PASSWORD)
                    password = chosen
                }
            }
        }
    }

    fun back() = if (way == Way.PASSWORD) shell.back() else turn(Way.PASSWORD)
    BackHandler { back() }

    Column(Modifier.fillMaxSize().background(Back).statusBarsPadding().navigationBarsPadding().imePadding()) {
        Box(Modifier.fillMaxWidth().height(52.dp).padding(horizontal = 4.dp), contentAlignment = Alignment.Center) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                BackBox(seen.word("common.back"), ::back)
                DoorHelp(seen, 12) { shell.go(Address.HELP) }
            }
            DoorMark(32, Modifier.decoration())
        }
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                Modifier.padding(start = 20.dp, end = 20.dp, top = 28.dp, bottom = 32.dp).widthIn(max = 420.dp).fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                val heading = when (way) {
                    Way.PASSWORD, Way.CODE -> seen.word("door.sign_in")
                    Way.JOIN -> seen.word("signup.title")
                    Way.RECOVER -> seen.word("recover.title")
                }
                Say(heading, 30, Modifier.semantics { heading() }, weight = FontWeight.Bold)
                val lead = when {
                    way == Way.JOIN -> seen.word("signup.lead").fill("brand", seen.brand)
                    way == Way.RECOVER && !recovering -> seen.word("recover.lead")
                    sent || recovering -> {
                        val lives = step?.expiresIn?.takeIf { it > 0 } ?: seen.limits.codeValidS
                        seen.word("signin.code.sent").fill("n", seen.limits.codeDigits).fill("email", address).fill("minutes", (lives / 60).coerceAtLeast(1))
                    }
                    else -> ""
                }
                if (lead.isNotBlank()) Say(lead, 16, ink = QuietInk, gap = 3)
                good?.takeIf { it.isNotBlank() }?.let {
                    Say(it, 15, Modifier.fillMaxWidth().background(Raised, RoundedCornerShape(Corner.CARD.dp)).padding(14.dp), weight = FontWeight.Medium)
                }

                if (way == Way.JOIN) {
                    Typed(seen.word("profile.name"), name, { name = it }, kind = ContentType.PersonFirstName, capitals = KeyboardCapitalization.Words)
                }
                if (!sent && !recovering) {
                    Typed(
                        seen.word("signin.email"), email, { email = it },
                        kind = ContentType.Username, keys = KeyboardType.Email,
                        wrong = wrong.takeIf { way != Way.JOIN }, last = way == Way.CODE || way == Way.RECOVER, submit = ::send,
                    )
                } else {
                    Typed(
                        seen.word("signin.code"), code, { code = it },
                        kind = ContentType.SmsOtpCode, keys = KeyboardType.Number, wrong = wrong, last = sent, submit = ::send,
                    )
                }
                val show = seen.word("signin.password.show")
                val hide = seen.word("signin.password.hide")
                if (way == Way.PASSWORD || way == Way.JOIN) {
                    Secret(seen.word("signin.password"), show, hide, password, { password = it }, new = way == Way.JOIN, wrong, ::send)
                }
                if (recovering) Secret(seen.word("signin.new_password"), show, hide, fresh, { fresh = it }, new = true, wrong, ::send)
                if ((way == Way.JOIN || recovering) && seen.limits.passwordMin > 0) {
                    Say(seen.word("signup.password.hint").fill("n", seen.limits.passwordMin), 13, ink = QuietInk)
                }
                Wrong(wrong)

                val main = when (way) {
                    Way.PASSWORD -> "door.sign_in"
                    Way.CODE -> if (sent) "door.sign_in" else "signin.code.send"
                    Way.JOIN -> "door.join"
                    Way.RECOVER -> if (recovering) "signin.reset_password" else "recover.send"
                }
                FinishButton(seen.word(main), enabled = ready, working = busy, Modifier.padding(top = 4.dp), ::send)

                // The other ways, under the main one.
                Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    when (way) {
                        Way.PASSWORD -> {
                            Or(seen)
                            WideButton(seen.word("signin.use_code"), !busy) { turn(Way.CODE) }
                            WordButton(seen.word("signin.forgot"), enabled = !busy) { turn(Way.RECOVER) }
                            Beside(seen.word("signin.new_here").fill("brand", seen.brand), seen.word("door.join"), !busy) { turn(Way.JOIN) }
                        }
                        Way.CODE -> {
                            if (sent) Resend(seen, again, !busy) { ask(ActionSendCode(email = address)) }
                            Or(seen)
                            WideButton(seen.word("signin.use_password"), !busy) { turn(Way.PASSWORD) }
                        }
                        Way.JOIN -> Beside(seen.word("signin.have_account"), seen.word("door.sign_in"), !busy) { turn(Way.PASSWORD) }
                        Way.RECOVER -> WordButton(seen.word("recover.back"), enabled = !busy) { turn(Way.PASSWORD) }
                    }
                }
            }
        }
    }
}

@Composable
private fun Or(seen: Seen) {
    Say(seen.word("signin.or"), 14, Modifier.padding(vertical = 4.dp), QuietInk, FontWeight.Medium)
}

/** A question and the way it is answered beside it, or under it where the words are long. */
@Composable
private fun Beside(words: String, way: String, enabled: Boolean, go: () -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally), itemVerticalAlignment = Alignment.CenterVertically) {
        Say(words, 15, ink = QuietInk)
        WordButton(way, enabled = enabled, go = go)
    }
}

/** Asking for another code, once the server will send one. */
@Composable
private fun Resend(seen: Seen, again: Long, enabled: Boolean, go: () -> Unit) {
    val left by produceState(waits(again), again) {
        while (true) {
            value = waits(again)
            if (value == 0L) break
            delay(250)
        }
    }
    if (left > 0) {
        Box(Modifier.heightIn(min = 44.dp), contentAlignment = Alignment.Center) {
            val clock = number("${left / 60}:${(left % 60).toString().padStart(2, '0')}")
            Say(seen.word("signin.code.resend_in").fill("time", clock), 15, ink = QuietInk, weight = FontWeight.Medium)
        }
    } else {
        WordButton(seen.word("signin.code.resend"), enabled = enabled, go = go)
    }
}

/** Whole seconds until a moment on the clock that does not stop, the one begun counted. */
private fun waits(until: Long): Long = (until - SystemClock.elapsedRealtime()).coerceAtLeast(0).let { (it + 999) / 1000 }

/**
 * Letting a television in (`Target.TARGET_ACTIVATE`, from Settings and from `/activate` links): the
 * code it shows is typed here, or came with the address, and is said yes or no to.
 */
@Composable
fun ActivateScreen(shell: Shell, seen: Seen) {
    val given = seen.route?.takeIf { it.hasCode() }?.code.orEmpty().uppercase()
    var code by remember(given) { mutableStateOf(given) }
    var going by remember { mutableStateOf<Boolean?>(null) }
    var done by remember { mutableStateOf(false) }
    var wrong by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val typed = code.trim().uppercase()

    fun decide(yes: Boolean) {
        if (typed.isEmpty() || going != null) return
        going = yes
        wrong = null
        scope.launch {
            val body = DeviceDecision.newBuilder().setUserCode(typed).build().toByteArray()
            val reply = shell.sendStatus("POST", if (yes) "/v1/auth/device/approve" else "/v1/auth/device/deny", body)
            going = null
            when {
                reply.status !in 200..299 -> wrong = seen.refusal(reply.body)
                yes -> done = true
                else -> shell.back()
            }
        }
    }

    BackHandler { shell.back() }

    StepPage(seen.word("settings.pair_tv"), seen.word("common.back"), { shell.back() }) {
        Column(
            Modifier.align(Alignment.CenterHorizontally).padding(start = 20.dp, end = 20.dp, top = 36.dp).widthIn(max = 420.dp).fillMaxWidth(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            val ink = if (done) Accent else Color.White
            Column(Modifier.decoration(), horizontalAlignment = Alignment.CenterHorizontally) {
                Box(Modifier.size(132.dp, 78.dp), contentAlignment = Alignment.Center) {
                    // The line stands half in and half out of the screen's own edge.
                    Box(Modifier.requiredSize(135.dp, 81.dp).border(3.dp, ink, RoundedCornerShape(11.5.dp)))
                    if (done) Icon(painterResource(R.drawable.icon_check), null, Modifier.size(40.dp), tint = Color.White) else DoorMark(30)
                }
                Box(Modifier.padding(top = 7.dp).size(46.dp, 3.dp).background(ink, CircleShape))
            }
            if (done) {
                Say(seen.word("common.done"), 22, weight = FontWeight.Bold)
                LightButton(seen.word("common.back")) { shell.back() }
            } else {
                Say(together(seen.word("signin.step2")), 16, ink = QuietInk, align = TextAlign.Center)
                Typed(
                    seen.word("signin.code"), code, { code = it.uppercase() },
                    capitals = KeyboardCapitalization.Characters, wrong = wrong, last = true, submit = { decide(true) },
                )
                Wrong(wrong)
                FinishButton(seen.word("common.done"), enabled = typed.isNotEmpty() && going != false, working = going == true) { decide(true) }
                EdgedButton(seen.word("common.cancel"), enabled = going == null) { if (typed.isEmpty()) shell.back() else decide(false) }
            }
        }
    }
}

/** A remote has no keyboard to speak of, so a television signs in with a code a phone approves. */
@Composable
fun Code(shell: Shell, seen: Seen) {
    LaunchedEffect(Unit) { shell.act(ActionDeviceSignIn(deviceName = "Android TV")) }
    val words = seen.words
    Column(Modifier.fillMaxSize().padding(64.dp), verticalArrangement = Arrangement.Center) {
        Text(words["signin.phone"].orEmpty(), fontSize = 40.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(24.dp))
        val device = seen.device
        when {
            device?.state == DeviceSignInState.DEVICE_SIGN_IN_STATE_OFF -> {
                Text(words["signin.off"].orEmpty(), color = Muted, fontSize = 24.sp)
            }
            device == null || !device.hasUserCode() -> {
                Text(words["signin.getting"].orEmpty(), color = Muted, fontSize = 24.sp)
            }
            else -> {
                Text(
                    words["signin.step1"].orEmpty(),
                    color = Muted,
                    fontSize = 24.sp,
                )
                Spacer(Modifier.height(12.dp))
                Text(words["signin.step2"].orEmpty(), color = Muted, fontSize = 24.sp)
                Text(device.userCode.orEmpty(), fontSize = 72.sp, fontWeight = FontWeight.Black)
            }
        }
    }
}
