// Generated from the contract. Do not edit.

@file:OptIn(ExperimentalSerializationApi::class)

package contract

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonClassDiscriminator
import kotlinx.serialization.modules.SerializersModule
import kotlinx.serialization.modules.polymorphic

const val WIRE_VERSION = "2026-11-05"
const val ABI_VERSION = 2

/** Every address the apps open. */
object Address {
    const val START = "/"
    const val HOME = "/browse"
    const val KIDS = "/kids"
    const val SERIES = "/browse/genre/83"
    const val FILMS = "/browse/genre/34399"
    const val NEW = "/latest"
    const val GAMES = "/games"
    const val MY_LIST = "/browse/my-list"
    const val MINE = "/mine"
    const val LANGUAGE = "/browse/original-audio"
    const val SEARCH = "/search"
    const val NOTIFICATIONS = "/notifications"
    const val ACTIVITY = "/settings/viewed"
    const val CLIPS = "/clips"
    const val HELP = "/help"
    const val SETTINGS = "/settings"
    const val PROFILES = "/profiles"
    const val SIGN_IN = "/login"
    const val ACTIVATE = "/activate"
    const val GENRE = "/browse/genre/"
    const val TITLE = "/title/"
    const val WATCH = "/watch/"

    /** Where a tab lives, by the screen's word. */
    fun of(screen: String): String = when (screen) {
        "home" -> "/browse"
        "kids" -> "/kids"
        "series" -> "/browse/genre/83"
        "films" -> "/browse/genre/34399"
        "new" -> "/latest"
        "games" -> "/games"
        "my-list" -> "/browse/my-list"
        "mine" -> "/mine"
        "language" -> "/browse/original-audio"
        "search" -> "/search"
        "notifications" -> "/notifications"
        "activity" -> "/settings/viewed"
        "clips" -> "/clips"
        "help" -> "/help"
        "settings" -> "/settings"
        else -> HOME
    }
}

/** Ignores unknown fields and reads an unknown tag as the Unknown variant. */
val contractJson = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
    serializersModule = SerializersModule {
        polymorphic(Action::class) { defaultDeserializer { ActionUnknown.serializer() } }
        polymorphic(Change::class) { defaultDeserializer { ChangeUnknown.serializer() } }
        polymorphic(Command::class) { defaultDeserializer { CommandUnknown.serializer() } }
        polymorphic(CommandOp::class) { defaultDeserializer { CommandOpUnknown.serializer() } }
        polymorphic(DriverCommand::class) { defaultDeserializer { DriverCommandUnknown.serializer() } }
        polymorphic(DriverEvent::class) { defaultDeserializer { DriverEventUnknown.serializer() } }
        polymorphic(Effect::class) { defaultDeserializer { EffectUnknown.serializer() } }
        polymorphic(Event::class) { defaultDeserializer { EventUnknown.serializer() } }
    }
}

@Serializable
data class Account(
    @SerialName("email") val email: String,
    @SerialName("first_name") val firstName: String,
    @SerialName("id") val id: String,
    @SerialName("last_name") val lastName: String,
    @SerialName("phone") val phone: String? = null,
)

/** Everything held about an account, in plain JSON. */
@Serializable
data class AccountExport(
    @SerialName("account") val account: Account,
    @SerialName("devices") val devices: List<DeviceSession>,
    @SerialName("profiles") val profiles: List<Profile>,
)

/** Which account action `View.account` speaks of. Each word is an `Action` of the same name. */
@Serializable
@JvmInline
value class AccountStep(val value: String) {
    companion object {
        val SIGN_IN = AccountStep("sign_in")
        val SEND_CODE = AccountStep("send_code")
        val SIGN_IN_CODE = AccountStep("sign_in_code")
        val SIGN_UP = AccountStep("sign_up")
        val START_RECOVERY = AccountStep("start_recovery")
        val FINISH_RECOVERY = AccountStep("finish_recovery")
        val CONFIRM = AccountStep("confirm")
        val APPROVE_DEVICE = AccountStep("approve_device")
        val DENY_DEVICE = AccountStep("deny_device")
    }
}

/** Where that action stands. */
@Serializable
@JvmInline
value class AccountStepState(val value: String) {
    companion object {
        val SENDING = AccountStepState("sending")
        val DONE = AccountStepState("done")
        val IDLE = AccountStepState("idle")
        val FAILED = AccountStepState("failed")
    }
}

/** Where the last account action stands, so a screen can show that it is working and move on when it is done. */
@Serializable
data class AccountStepView(
    /** Seconds the code that was sent lives, or the proof that was given holds. */
    @SerialName("expires_in") val expiresIn: Long? = null,
    /** Seconds until another code may be asked for, counted from when it reached this view. */
    @SerialName("resend_in") val resendIn: Long? = null,
    @SerialName("state") val state: AccountStepState,
    @SerialName("step") val step: AccountStep,
)

@Serializable
data class AccountUpdate(
    @SerialName("first_name") val firstName: String? = null,
    @SerialName("last_name") val lastName: String? = null,
)

/** What a screen asks for. */
@Serializable
@JsonClassDiscriminator("action")
sealed interface Action

@Serializable
@SerialName("sign_in")
data class ActionSignIn(
    @SerialName("email") val email: String,
    @SerialName("password") val password: String,
) : Action

@Serializable
@SerialName("send_code")
data class ActionSendCode(
    @SerialName("email") val email: String,
) : Action

/** The code as it was typed. The core drops spaces and hyphens, here and in every other action that carries one. */
@Serializable
@SerialName("sign_in_code")
data class ActionSignInCode(
    @SerialName("code") val code: String,
    @SerialName("email") val email: String,
) : Action

/** Make an account and sign in to it. `name` is the whole name in one field. */
@Serializable
@SerialName("sign_up")
data class ActionSignUp(
    @SerialName("email") val email: String,
    @SerialName("name") val name: String,
    @SerialName("password") val password: String,
) : Action

/** Ask for a code that sets a new password. */
@Serializable
@SerialName("start_recovery")
data class ActionStartRecovery(
    @SerialName("email") val email: String,
) : Action

/** Set the new password with that code, and sign in with it. */
@Serializable
@SerialName("finish_recovery")
data class ActionFinishRecovery(
    @SerialName("code") val code: String,
    @SerialName("email") val email: String,
    @SerialName("new_password") val newPassword: String,
) : Action

/** Prove it is the account holder, with either one, before a change that asks for it. */
@Serializable
@SerialName("confirm")
data class ActionConfirm(
    @SerialName("code") val code: String? = null,
    @SerialName("password") val password: String? = null,
) : Action

/** Let the device that shows this code sign in to this account. */
@Serializable
@SerialName("approve_device")
data class ActionApproveDevice(
    @SerialName("user_code") val userCode: String,
) : Action

@Serializable
@SerialName("deny_device")
data class ActionDenyDevice(
    @SerialName("user_code") val userCode: String,
) : Action

/** Start device sign in. The core asks for a code, polls and renews it, and the screen draws `View.device_sign_in`. While a code is live this changes nothing. */
@Serializable
@SerialName("device_sign_in")
data class ActionDeviceSignIn(
    @SerialName("device_name") val deviceName: String,
) : Action

@Serializable
@SerialName("device_sign_in_stop")
data object ActionDeviceSignInStop : Action

@Serializable
@SerialName("sign_out")
data class ActionSignOut(
    @SerialName("everywhere") val everywhere: Boolean,
) : Action

@Serializable
@SerialName("enter_profile")
data class ActionEnterProfile(
    @SerialName("pin") val pin: String? = null,
    @SerialName("profile") val profile: String,
) : Action

@Serializable
@SerialName("play")
data class ActionPlay(
    @SerialName("episode") val episode: EpisodeRef? = null,
    @SerialName("title") val title: TitleKey,
) : Action

@Serializable
@SerialName("pause")
data object ActionPause : Action

@Serializable
@SerialName("unpause")
data object ActionUnpause : Action

@Serializable
@SerialName("seek")
data class ActionSeek(
    @SerialName("to_ms") val toMs: Long,
) : Action

@Serializable
@SerialName("select_audio")
data class ActionSelectAudio(
    @SerialName("track") val track: String,
) : Action

@Serializable
@SerialName("select_text")
data class ActionSelectText(
    @SerialName("track") val track: String? = null,
) : Action

@Serializable
@SerialName("next_subtitle_file")
data object ActionNextSubtitleFile : Action

/** Set playback speed as a percentage of normal speed (e.g. 100 = 1.0x, 150 = 1.5x). */
@Serializable
@SerialName("set_rate")
data class ActionSetRate(
    @SerialName("percent") val percent: Long,
) : Action

@Serializable
@SerialName("stop")
data object ActionStop : Action

@Serializable
@SerialName("command")
data class ActionCommand(
    @SerialName("command") val command: Command,
) : Action

/** Send a prepared request with this session's token. The http effect takes the id of this event and its class is always plain, so whoever prepared it gets the answer under that id. Tokens stay in the core. */
@Serializable
@SerialName("request")
data class ActionRequest(
    @SerialName("body") val body: String? = null,
    @SerialName("method") val method: HttpMethod,
    @SerialName("path") val path: String,
) : Action

/** Something asked of one download. `card` comes with an `add`. */
@Serializable
@SerialName("download")
data class ActionDownload(
    @SerialName("card") val card: DownloadCard? = null,
    @SerialName("episode") val episode: EpisodeRef? = null,
    @SerialName("op") val op: DownloadOp,
    @SerialName("title") val title: TitleKey,
) : Action

/** Whether downloads move over Wi-Fi alone. True until the viewer says otherwise. */
@Serializable
@SerialName("downloads_wifi_only")
data class ActionDownloadsWifiOnly(
    @SerialName("on") val on: Boolean,
) : Action

/** A tag this build does not know. */
@Serializable
data object ActionUnknown : Action

/** Age card shown once at the start of play. */
@Serializable
data class AgeCard(
    @SerialName("label") val label: String,
    @SerialName("reasons") val reasons: List<String>? = null,
)

/** An age mark, as this viewer reads it. Each screen picks its shape. */
@Serializable
data class AgeMark(
    @SerialName("label") val label: String,
    @SerialName("tone") val tone: AgeTone,
)

/** The colour family of an age mark. The server picks it and each app paints it. */
@Serializable
@JvmInline
value class AgeTone(val value: String) {
    companion object {
        val GREEN = AgeTone("green")
        val YELLOW = AgeTone("yellow")
        val ORANGE = AgeTone("orange")
        val PINK = AgeTone("pink")
        val RED = AgeTone("red")
        val DARK_RED = AgeTone("dark_red")
        val BLUE = AgeTone("blue")
        val GREY = AgeTone("grey")
    }
}

/** One way to play. Attempts arrive in the order to try, ranked once on the server. `headers` is required, even when empty, and no provider name is carried. */
@Serializable
data class Attempt(
    @SerialName("audio") val audio: List<String>? = null,
    /** Bits per second the source declares. Absent when nothing read one. */
    @SerialName("bitrate") val bitrate: Long? = null,
    @SerialName("codecs") val codecs: List<String>? = null,
    @SerialName("container") val container: String? = null,
    /** Wall time, ms since 1970, after which the address stops working. */
    @SerialName("expires_at_ms") val expiresAtMs: Long? = null,
    /** Opaque group. After a failure the core skips other attempts of this group. */
    @SerialName("group") val group: String,
    /** Headers the player must send, such as Referer, Origin, User-Agent. */
    @SerialName("headers") val headers: Map<String, String>,
    @SerialName("height") val height: Long? = null,
    @SerialName("id") val id: String,
    /** Key delivery path for a protected stream. Filled only by the server. */
    @SerialName("key") val key: KeyDelivery? = null,
    @SerialName("kind") val kind: AttemptKind,
    @SerialName("url") val url: String,
    /** True when the finder fetched and read this address. */
    @SerialName("verified") val verified: Boolean,
)

/** How an attempt is played. */
@Serializable
@JvmInline
value class AttemptKind(val value: String) {
    companion object {
        val HLS = AttemptKind("hls")
        val DASH = AttemptKind("dash")
        val FILE = AttemptKind("file")
        val EMBED = AttemptKind("embed")
    }
}

/** One picture a profile can wear. */
@Serializable
data class AvatarPicture(
    @SerialName("name") val name: String,
    /** Where the picture sits on this server. */
    @SerialName("path") val path: String,
)

/** A row of pictures on one theme. `kids` says a Kids profile may wear them. */
@Serializable
data class AvatarSet(
    @SerialName("kids") val kids: Boolean,
    @SerialName("name") val name: String,
    @SerialName("pictures") val pictures: List<AvatarPicture>,
)

@Serializable
data class AvatarSets(
    @SerialName("sets") val sets: List<AvatarSet>,
)

/** A mark on a tile. */
@Serializable
data class Badge(
    @SerialName("kind") val kind: BadgeKind,
    @SerialName("rank") val rank: Long? = null,
)

/** Marks on a tile. */
@Serializable
@JvmInline
value class BadgeKind(val value: String) {
    companion object {
        val RANKED = BadgeKind("ranked")
        val NEW = BadgeKind("new")
    }
}

/** Where the body of an answer goes. An answer outside 200 to 299 always comes to the core, because the core reads its error code. */
@Serializable
@JvmInline
value class BodyTarget(val value: String) {
    companion object {
        val CORE = BodyTarget("core")
        val SCREEN = BodyTarget("screen")
    }
}

/** Name and contact, filled into text at render time. */
@Serializable
data class BrandValues(
    @SerialName("name") val name: String,
    @SerialName("support_email") val supportEmail: String,
)

/** Whether a resolved source link may be reused across viewers on the server. Absent defaults to `Private` (fail-closed: never shared across users). */
@Serializable
@JvmInline
value class CacheScope(val value: String) {
    companion object {
        val PRIVATE = CacheScope("private")
        val SHARED = CacheScope("shared")
    }
}

/** A day of the calendar, YYYY-MM-DD. The app writes it out in the viewer's own words. */
@Serializable
@JvmInline
value class CalendarDay(val value: String) {
    init {
        require(Regex("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])\$").matches(value)) { "not a CalendarDay" }
    }
}

/** What a device can do. The server filters attempts and sections by this card. */
@Serializable
data class CapabilityCard(
    /** True when the player switches variants during play. */
    @SerialName("adaptive") val adaptive: Boolean,
    @SerialName("app") val app: String,
    /** Attempt kinds this player opens. An embed appears only when listed here. */
    @SerialName("attempt_kinds") val attemptKinds: List<AttemptKind>,
    @SerialName("class") val `class`: DeviceClass,
    /** Codecs this player opens, such as avc1, hvc1, mp4a. */
    @SerialName("codecs") val codecs: List<String>,
    /** Containers this player opens, such as ts, fmp4, mp4. */
    @SerialName("containers") val containers: List<String>,
    @SerialName("form") val form: Form,
    @SerialName("input") val input: List<InputKind>,
    /** Key systems this player opens. Empty means none, and a protected attempt is dropped for this device. */
    @SerialName("key_systems") val keySystems: List<KeySystem>? = null,
    @SerialName("languages") val languages: List<String>,
    @SerialName("max_height") val maxHeight: Long,
    /** Request headers the player can set on media, such as Referer. */
    @SerialName("media_headers") val mediaHeaders: List<String>,
    @SerialName("os") val os: String,
    @SerialName("os_version") val osVersion: String,
    /** True when the driver reports video width or has_picture. */
    @SerialName("reports_picture") val reportsPicture: Boolean,
    @SerialName("screen_height") val screenHeight: Long,
    @SerialName("screen_width") val screenWidth: Long,
    /** True when the device has a durable secret store. */
    @SerialName("secret_store") val secretStore: Boolean,
    /** Section kinds this build draws. Others fall back to a plain row. */
    @SerialName("section_kinds") val sectionKinds: List<SectionKind>,
    /** Tallest picture this device plays with a secure path. Absent means not known. */
    @SerialName("secure_max_height") val secureMaxHeight: Long? = null,
    /** True when the player can load a side subtitle file. */
    @SerialName("side_subtitles") val sideSubtitles: Boolean,
    /** Bytes this device gives to kept commands and screens. 0 means none. */
    @SerialName("storage_bytes") val storageBytes: Long,
    @SerialName("version") val version: String,
)

/** Approved artwork and lettering for a wide card. Image roles are backdrop and logo. Coordinates are physical, measured from the left and top in whole thousandths of a 16:9 picture. The rectangle includes the logo file's transparent margins. */
@Serializable
data class CardArt(
    @SerialName("high") val high: Long,
    @SerialName("images") val images: List<Image>? = null,
    @SerialName("left") val left: Long,
    @SerialName("logo") val logo: String? = null,
    /** Empty means the standard raster logo widths, 45, 92, 154, 185, 300 and 500. */
    @SerialName("logo_widths") val logoWidths: List<Long>? = null,
    /** Templates use one `{width}` placeholder for the numeric width. */
    @SerialName("picture") val picture: String? = null,
    /** Empty means the standard card backdrop widths, 500, 780 and 1280. */
    @SerialName("picture_widths") val pictureWidths: List<Long>? = null,
    @SerialName("top") val top: Long,
    /** When true, use the logo's alpha as a mask in the text colour. */
    @SerialName("white") val white: Boolean? = null,
    @SerialName("wide") val wide: Long,
)

/** One change a device reads. */
@Serializable
@JsonClassDiscriminator("change")
sealed interface Change

@Serializable
@SerialName("title")
data class ChangeTitle(
    @SerialName("list") val list: ListState,
    @SerialName("rating") val rating: RatingState,
    @SerialName("title") val title: TitleKey,
) : Change

@Serializable
@SerialName("progress")
data class ChangeProgress(
    @SerialName("state") val state: ProgressState,
) : Change

/** Hidden as a whole, every episode of a series included. */
@Serializable
@SerialName("hidden")
data class ChangeHidden(
    @SerialName("title") val title: TitleKey,
) : Change

@Serializable
@SerialName("history_cleared")
data class ChangeHistoryCleared(
    @SerialName("changed_at_ms") val changedAtMs: Long,
) : Change

@Serializable
@SerialName("setting")
data class ChangeSetting(
    @SerialName("key") val key: SettingKey,
    @SerialName("value") val value: String,
) : Change

/** Reminder set or cleared on a coming title. */
@Serializable
@SerialName("remind")
data class ChangeRemind(
    @SerialName("on") val on: Boolean,
    @SerialName("title") val title: TitleKey,
) : Change

/** A tag this build does not know. */
@Serializable
data object ChangeUnknown : Change

/** `GET /v1/changes`. */
@Serializable
data class Changes(
    @SerialName("changes") val changes: List<Change>,
    @SerialName("cursor") val cursor: Cursor,
    @SerialName("has_more") val hasMore: Boolean,
)

/** One value per client class. */
@Serializable
data class ClassValue(
    @SerialName("class") val `class`: DeviceClass,
    @SerialName("value") val value: Long,
)

/** Lowest app version a class may run. */
@Serializable
data class ClientFloor(
    @SerialName("class") val `class`: DeviceClass,
    @SerialName("version") val version: String,
)

@Serializable
data class CodeSend(
    @SerialName("email") val email: String,
)

/** A code was sent, or would have been. The answer never says whether the account exists. */
@Serializable
data class CodeSent(
    @SerialName("expires_in") val expiresIn: Long,
)

@Serializable
data class CodeSignIn(
    @SerialName("code") val code: String,
    @SerialName("email") val email: String,
)

/** One change to a profile's facts. */
@Serializable
@JsonClassDiscriminator("command")
sealed interface Command

/** Add to or remove from the saved list. Leaves the rating alone. */
@Serializable
@SerialName("list")
data class CommandList(
    @SerialName("in_list") val inList: Boolean,
    @SerialName("title") val title: TitleKey,
) : Command

/** Set or clear a rating. Leaves the list entry alone. */
@Serializable
@SerialName("rate")
data class CommandRate(
    @SerialName("rating") val rating: Rating? = null,
    @SerialName("title") val title: TitleKey,
) : Command

/** Hide a title from history. For a series this covers every episode. */
@Serializable
@SerialName("hide")
data class CommandHide(
    @SerialName("title") val title: TitleKey,
) : Command

/** Clear all history of this profile, as one operation. */
@Serializable
@SerialName("clear_history")
data object CommandClearHistory : Command

/** Save a position, in whole seconds. */
@Serializable
@SerialName("position")
data class CommandPosition(
    @SerialName("base_version") val baseVersion: Long? = null,
    @SerialName("duration_s") val durationS: Long,
    @SerialName("episode") val episode: EpisodeRef? = null,
    @SerialName("intent") val intent: PositionIntent? = null,
    @SerialName("position_s") val positionS: Long,
    @SerialName("title") val title: TitleKey,
    @SerialName("watch_session_id") val watchSessionId: String? = null,
) : Command

/** Change one profile setting. Booleans as true or false, style as JSON text. */
@Serializable
@SerialName("setting")
data class CommandSetting(
    @SerialName("key") val key: SettingKey,
    @SerialName("value") val value: String,
) : Command

/** A viewer signal. Discarded by the server when consent is off. */
@Serializable
@SerialName("feedback")
data class CommandFeedback(
    @SerialName("event") val event: FeedbackEvent,
    @SerialName("title") val title: TitleKey,
) : Command

/** A trailer failed to play for this title. */
@Serializable
@SerialName("trailer_refused")
data class CommandTrailerRefused(
    @SerialName("title") val title: TitleKey,
) : Command

/** Set or clear a reminder on a coming title. */
@Serializable
@SerialName("remind")
data class CommandRemind(
    @SerialName("on") val on: Boolean,
    @SerialName("title") val title: TitleKey,
) : Command

/** A tag this build does not know. */
@Serializable
data object CommandUnknown : Command

/** Answer for a batch, one entry per op. */
@Serializable
data class CommandAnswer(
    @SerialName("answers") val answers: List<OpAnswer>,
)

/** `POST /v1/commands`. Idempotent by op id. */
@Serializable
data class CommandBatch(
    @SerialName("ops") val ops: List<CommandOp>,
)

/** One queued op. A missing `age_ms` means age unknown, and the server orders by arrival. */
@Serializable
@JsonClassDiscriminator("command")
sealed interface CommandOp {
    val ageMs: Long?
    val opId: String
}

/** Add to or remove from the saved list. Leaves the rating alone. */
@Serializable
@SerialName("list")
data class CommandOpList(
    @SerialName("age_ms") override val ageMs: Long? = null,
    @SerialName("op_id") override val opId: String,
    @SerialName("in_list") val inList: Boolean,
    @SerialName("title") val title: TitleKey,
) : CommandOp

/** Set or clear a rating. Leaves the list entry alone. */
@Serializable
@SerialName("rate")
data class CommandOpRate(
    @SerialName("age_ms") override val ageMs: Long? = null,
    @SerialName("op_id") override val opId: String,
    @SerialName("rating") val rating: Rating? = null,
    @SerialName("title") val title: TitleKey,
) : CommandOp

/** Hide a title from history. For a series this covers every episode. */
@Serializable
@SerialName("hide")
data class CommandOpHide(
    @SerialName("age_ms") override val ageMs: Long? = null,
    @SerialName("op_id") override val opId: String,
    @SerialName("title") val title: TitleKey,
) : CommandOp

/** Clear all history of this profile, as one operation. */
@Serializable
@SerialName("clear_history")
data class CommandOpClearHistory(
    @SerialName("age_ms") override val ageMs: Long? = null,
    @SerialName("op_id") override val opId: String,
) : CommandOp

/** Save a position, in whole seconds. */
@Serializable
@SerialName("position")
data class CommandOpPosition(
    @SerialName("age_ms") override val ageMs: Long? = null,
    @SerialName("op_id") override val opId: String,
    @SerialName("base_version") val baseVersion: Long? = null,
    @SerialName("duration_s") val durationS: Long,
    @SerialName("episode") val episode: EpisodeRef? = null,
    @SerialName("intent") val intent: PositionIntent? = null,
    @SerialName("position_s") val positionS: Long,
    @SerialName("title") val title: TitleKey,
    @SerialName("watch_session_id") val watchSessionId: String? = null,
) : CommandOp

/** Change one profile setting. Booleans as true or false, style as JSON text. */
@Serializable
@SerialName("setting")
data class CommandOpSetting(
    @SerialName("age_ms") override val ageMs: Long? = null,
    @SerialName("op_id") override val opId: String,
    @SerialName("key") val key: SettingKey,
    @SerialName("value") val value: String,
) : CommandOp

/** A viewer signal. Discarded by the server when consent is off. */
@Serializable
@SerialName("feedback")
data class CommandOpFeedback(
    @SerialName("age_ms") override val ageMs: Long? = null,
    @SerialName("op_id") override val opId: String,
    @SerialName("event") val event: FeedbackEvent,
    @SerialName("title") val title: TitleKey,
) : CommandOp

/** A trailer failed to play for this title. */
@Serializable
@SerialName("trailer_refused")
data class CommandOpTrailerRefused(
    @SerialName("age_ms") override val ageMs: Long? = null,
    @SerialName("op_id") override val opId: String,
    @SerialName("title") val title: TitleKey,
) : CommandOp

/** Set or clear a reminder on a coming title. */
@Serializable
@SerialName("remind")
data class CommandOpRemind(
    @SerialName("age_ms") override val ageMs: Long? = null,
    @SerialName("op_id") override val opId: String,
    @SerialName("on") val on: Boolean,
    @SerialName("title") val title: TitleKey,
) : CommandOp

/** A tag this build does not know. */
@Serializable
data class CommandOpUnknown(
    @SerialName("age_ms") val rawAgeMs: Long? = null,
    @SerialName("op_id") val rawOpId: String? = null,
) : CommandOp {
    override val ageMs: Long? get() = rawAgeMs
    override val opId: String get() = rawOpId ?: ""
}

/** Step up. Send a password or an emailed code. */
@Serializable
data class Confirm(
    @SerialName("code") val code: String? = null,
    @SerialName("password") val password: String? = null,
)

/** A step up holds for this many seconds and a refresh never renews it. */
@Serializable
data class Confirmed(
    @SerialName("valid_s") val validS: Long,
)

/** Consent for personal rows. */
@Serializable
data class Consent(
    @SerialName("personal") val personal: Boolean,
)

/** Given to `core_open`, once. The seed is the only random input the core ever gets. */
@Serializable
data class CoreConfig(
    @SerialName("app") val app: String,
    /** What this device can do. The core sends its hash after sign in. */
    @SerialName("card") val card: CapabilityCard? = null,
    @SerialName("class") val `class`: DeviceClass,
    @SerialName("contract") val contract: WireDate,
    @SerialName("form") val form: Form,
    /** Asks for the offline layer. Absent, the core runs alone. The core itself never reads it; the bridge's machine does. */
    @SerialName("layer") val layer: LayerConfig? = null,
    @SerialName("mode") val mode: CoreMode,
    @SerialName("os") val os: String,
    /** Hex digits, at least 32. */
    @SerialName("seed") val seed: String,
    @SerialName("type") val type: CoreConfigTag,
    @SerialName("version") val version: String,
)

/** Type tag of `CoreConfig`. */
@Serializable
enum class CoreConfigTag {
    @SerialName("core_config")
    VALUE,
}

/** One step of input. Every input carries wall time and monotonic time. */
@Serializable
data class CoreIn(
    @SerialName("contract") val contract: WireDate,
    @SerialName("events") val events: List<Event>,
    /** Monotonic time, ms. Restarts at boot. */
    @SerialName("mono_ms") val monoMs: Long,
    /** Wall time, ms since 1970. */
    @SerialName("now_ms") val nowMs: Long,
    @SerialName("type") val type: CoreInTag,
)

/** Type tag of `CoreIn`. */
@Serializable
enum class CoreInTag {
    @SerialName("core_in")
    VALUE,
}

/** Where the core runs for this device. */
@Serializable
@JvmInline
value class CoreMode(val value: String) {
    companion object {
        val LOCAL = CoreMode("local")
        val HOSTED = CoreMode("hosted")
    }
}

/** One step of output. */
@Serializable
data class CoreOut(
    @SerialName("contract") val contract: WireDate,
    @SerialName("effects") val effects: List<Effect>,
    /** Monotonic time at which the host steps the core again. Absent means no wake. */
    @SerialName("next_wake_ms") val nextWakeMs: Long? = null,
    @SerialName("type") val type: CoreOutTag,
    /** Ids of in events of a type this core does not know. */
    @SerialName("unsupported") val unsupported: List<String>? = null,
    @SerialName("view") val view: View? = null,
)

/** Type tag of `CoreOut`. */
@Serializable
enum class CoreOutTag {
    @SerialName("core_out")
    VALUE,
}

/** One cue. */
@Serializable
data class Cue(
    @SerialName("end_ms") val endMs: Long,
    @SerialName("start_ms") val startMs: Long,
    @SerialName("text") val text: String,
)

/** An opaque position in a list. Clients hand it back and never read it. */
typealias Cursor = String

/** True when the server wants the whole card. */
@Serializable
data class DeviceCardAnswer(
    @SerialName("send_card") val sendCard: Boolean,
)

/** Sent at each start. The card travels only when the server asks or the app or OS changed. */
@Serializable
data class DeviceCardRequest(
    @SerialName("card") val card: CapabilityCard? = null,
    @SerialName("card_hash") val cardHash: String,
    @SerialName("device_key") val deviceKey: String,
)

/** Client class. Minimum versions, start deadlines and reachability are kept per class. */
@Serializable
@JvmInline
value class DeviceClass(val value: String) {
    companion object {
        val WEB = DeviceClass("web")
        val PHONE = DeviceClass("phone")
        val TABLET = DeviceClass("tablet")
        val DESKTOP = DeviceClass("desktop")
        val TV = DeviceClass("tv")
        val BOX = DeviceClass("box")
        val CAR = DeviceClass("car")
    }
}

/** Device sign in. The screen shows `user_code` even when it shows a QR code. */
@Serializable
data class DeviceCode(
    @SerialName("device_code") val deviceCode: String,
    @SerialName("expires_in") val expiresIn: Long,
    @SerialName("interval") val interval: Long,
    @SerialName("user_code") val userCode: String,
    @SerialName("verification_uri") val verificationUri: String,
    @SerialName("verification_uri_complete") val verificationUriComplete: String,
)

@Serializable
data class DeviceCodeRequest(
    @SerialName("device_name") val deviceName: String,
)

@Serializable
data class DeviceDecision(
    @SerialName("user_code") val userCode: String,
)

@Serializable
data class DeviceList(
    @SerialName("devices") val devices: List<DeviceSession>,
)

/** Answers while a device waits for approval. */
@Serializable
@JvmInline
value class DevicePoll(val value: String) {
    companion object {
        val AUTHORIZATION_PENDING = DevicePoll("authorization_pending")
        val SLOW_DOWN = DevicePoll("slow_down")
        val ACCESS_DENIED = DevicePoll("access_denied")
        val EXPIRED_TOKEN = DevicePoll("expired_token")
    }
}

/** One signed in device. */
@Serializable
data class DeviceSession(
    @SerialName("class") val `class`: DeviceClass,
    @SerialName("current") val current: Boolean,
    @SerialName("id") val id: String,
    @SerialName("last_seen_ms") val lastSeenMs: Long,
    @SerialName("name") val name: String,
)

/** Where a device sign in stands. */
@Serializable
@JvmInline
value class DeviceSignInState(val value: String) {
    companion object {
        val IDLE = DeviceSignInState("idle")
        val WAITING = DeviceSignInState("waiting")
        val DENIED = DeviceSignInState("denied")
        val EXPIRED = DeviceSignInState("expired")
        val OFF = DeviceSignInState("off")
    }
}

/** Device sign in state for screens. A dead code is left out, so no screen can show one, and the device code has no field here. */
@Serializable
data class DeviceSignInView(
    /** Seconds this code lives, counted from when it reached this view. */
    @SerialName("expires_in") val expiresIn: Long? = null,
    @SerialName("state") val state: DeviceSignInState,
    /** The screen shows this even when it shows a QR code. */
    @SerialName("user_code") val userCode: String? = null,
    @SerialName("verification_uri") val verificationUri: String? = null,
    /** The same address with the code in it, for a QR code. */
    @SerialName("verification_uri_complete") val verificationUriComplete: String? = null,
)

/** Either tokens or a word saying to wait or stop. */
@Serializable
data class DeviceTokenAnswer(
    @SerialName("poll") val poll: DevicePoll? = null,
    @SerialName("signed_in") val signedIn: SignedIn? = null,
)

@Serializable
data class DeviceTokenRequest(
    @SerialName("device_code") val deviceCode: String,
)

/** Answer with no data. */
@Serializable
data class Done(
    @SerialName("done") val done: Boolean,
)

/** Ask for a title or an episode to keep on this device. The answer is a `DownloadGrant`. */
@Serializable
data class DownloadAsk(
    @SerialName("episode") val episode: EpisodeRef? = null,
    @SerialName("title") val title: TitleKey,
)

/** What a page already shows of a title, kept with its download so the list can be drawn with no connection. */
@Serializable
data class DownloadCard(
    @SerialName("episode_name") val episodeName: String? = null,
    /** A picture's address on the server. */
    @SerialName("image") val image: String? = null,
    @SerialName("name") val name: String,
    @SerialName("runtime_min") val runtimeMin: Long? = null,
)

/** Exact, profile-bound authorization for one direct media asset. */
@Serializable
data class DownloadGrant(
    @SerialName("episode") val episode: EpisodeRef? = null,
    /** Wall time, ms since 1970, when this grant stops authorizing use. */
    @SerialName("expires_at_ms") val expiresAtMs: Long,
    @SerialName("profile_id") val profileId: String,
    /** SHA-256 digest as 64 lowercase hexadecimal characters. */
    @SerialName("sha256") val sha256: String,
    @SerialName("title") val title: TitleKey,
    @SerialName("total_bytes") val totalBytes: Long,
    @SerialName("url") val url: String,
)

/** Request an offline grant for one attempt in a profile-owned play session. */
@Serializable
data class DownloadGrantRequest(
    @SerialName("attempt_id") val attemptId: String,
)

/** `/v1/titles/{kind}/{id}/download`. For a series it holds for each episode. */
@Serializable
data class DownloadOffer(
    /** Absent when this title cannot be downloaded, so no button is drawn. */
    @SerialName("total_bytes") val totalBytes: Long? = null,
)

/** What a viewer asks of a download. An add asks again after it failed or ran out. */
@Serializable
@JvmInline
value class DownloadOp(val value: String) {
    companion object {
        val ADD = DownloadOp("add")
        val PAUSE = DownloadOp("pause")
        val RESUME = DownloadOp("resume")
        val REMOVE = DownloadOp("remove")
    }
}

/** Where a download stands, as a screen draws it. */
@Serializable
@JvmInline
value class DownloadState(val value: String) {
    companion object {
        val QUEUED = DownloadState("queued")
        val RUNNING = DownloadState("running")
        val PAUSED = DownloadState("paused")
        val WAITING_WIFI = DownloadState("waiting_wifi")
        val WAITING_CONNECTION = DownloadState("waiting_connection")
        val FAILED = DownloadState("failed")
        val DONE = DownloadState("done")
        val EXPIRED = DownloadState("expired")
        val NO_ROOM = DownloadState("no_room")
    }
}

/** One download of the profile in use. */
@Serializable
data class DownloadView(
    @SerialName("bytes") val bytes: Long? = null,
    @SerialName("card") val card: DownloadCard,
    @SerialName("episode") val episode: EpisodeRef? = null,
    @SerialName("expires_at_ms") val expiresAtMs: Long? = null,
    /** Names its file at the host, and nothing else. */
    @SerialName("key") val key: String,
    @SerialName("state") val state: DownloadState,
    @SerialName("title") val title: TitleKey,
    /** Absent until the server has said how large it is. */
    @SerialName("total_bytes") val totalBytes: Long? = null,
)

/** The downloads of the profile in use, in the order they were asked for. */
@Serializable
data class DownloadsView(
    @SerialName("items") val items: List<DownloadView>? = null,
    @SerialName("wifi_only") val wifiOnly: Boolean? = null,
)

/** A command to the player. Attempts carry their headers here. */
@Serializable
@JsonClassDiscriminator("op")
sealed interface DriverCommand

@Serializable
@SerialName("open")
data class DriverCommandOpen(
    @SerialName("generation") val generation: Long,
    @SerialName("headers") val headers: Map<String, String>,
    /** Absent for a stream that needs no key, which is every stream today. */
    @SerialName("key") val key: KeyDelivery? = null,
    @SerialName("max_bitrate") val maxBitrate: Long? = null,
    @SerialName("max_height") val maxHeight: Long? = null,
    @SerialName("start_at_ms") val startAtMs: Long,
    @SerialName("url") val url: String,
) : DriverCommand

@Serializable
@SerialName("play")
data object DriverCommandPlay : DriverCommand

@Serializable
@SerialName("pause")
data object DriverCommandPause : DriverCommand

@Serializable
@SerialName("seek")
data class DriverCommandSeek(
    @SerialName("to_ms") val toMs: Long,
) : DriverCommand

@Serializable
@SerialName("rate")
data class DriverCommandRate(
    @SerialName("percent") val percent: Long,
) : DriverCommand

@Serializable
@SerialName("volume")
data class DriverCommandVolume(
    @SerialName("percent") val percent: Long,
) : DriverCommand

@Serializable
@SerialName("select_audio")
data class DriverCommandSelectAudio(
    @SerialName("track") val track: String,
) : DriverCommand

@Serializable
@SerialName("select_text")
data class DriverCommandSelectText(
    @SerialName("track") val track: String? = null,
) : DriverCommand

@Serializable
@SerialName("close")
data object DriverCommandClose : DriverCommand

/** A tag this build does not know. */
@Serializable
data object DriverCommandUnknown : DriverCommand

/** What the driver reports. No driver decides failover or no picture by itself. */
@Serializable
@JsonClassDiscriminator("kind")
sealed interface DriverEvent

@Serializable
@SerialName("first_frame")
data object DriverEventFirstFrame : DriverEvent

@Serializable
@SerialName("position")
data class DriverEventPosition(
    /** 0 or absent when not known. */
    @SerialName("duration_ms") val durationMs: Long? = null,
    /** Absent means unknown, and the no picture rule stays off. */
    @SerialName("has_picture") val hasPicture: Boolean? = null,
    @SerialName("time_ms") val timeMs: Long,
    @SerialName("video_width") val videoWidth: Long? = null,
) : DriverEvent

@Serializable
@SerialName("stalled")
data object DriverEventStalled : DriverEvent

@Serializable
@SerialName("ended")
data object DriverEventEnded : DriverEvent

@Serializable
@SerialName("tracks")
data class DriverEventTracks(
    @SerialName("audio") val audio: List<Track>,
    @SerialName("text") val text: List<Track>,
) : DriverEvent

@Serializable
@SerialName("error")
data class DriverEventError(
    @SerialName("class") val `class`: ErrorClass,
) : DriverEvent

/** A tag this build does not know. */
@Serializable
data object DriverEventUnknown : DriverEvent

/** One effect. The result comes back as an event with this id. */
@Serializable
@JsonClassDiscriminator("kind")
sealed interface Effect {
    val id: String
}

/** A path, never an address. The host holds the base address. */
@Serializable
@SerialName("http")
data class EffectHttp(
    @SerialName("id") override val id: String,
    @SerialName("body") val body: String? = null,
    @SerialName("class") val `class`: HttpClass,
    @SerialName("deadline_ms") val deadlineMs: Long,
    @SerialName("headers") val headers: Map<String, String>? = null,
    @SerialName("method") val method: HttpMethod,
    @SerialName("path") val path: String,
    /** Opaque scope of an account and profile, for kept copies. */
    @SerialName("scope") val scope: String? = null,
    @SerialName("to") val to: BodyTarget,
) : Effect

@Serializable
@SerialName("store")
data class EffectStore(
    @SerialName("id") override val id: String,
    @SerialName("key") val key: String? = null,
    @SerialName("op") val op: StoreOp,
    @SerialName("value") val value: String? = null,
) : Effect

@Serializable
@SerialName("secret")
data class EffectSecret(
    @SerialName("id") override val id: String,
    @SerialName("name") val name: String,
    @SerialName("op") val op: SecretOp,
    @SerialName("value") val value: String? = null,
) : Effect

@Serializable
@SerialName("timer")
data class EffectTimer(
    @SerialName("id") override val id: String,
    @SerialName("after_ms") val afterMs: Long? = null,
    @SerialName("op") val op: TimerOp,
) : Effect

@Serializable
@SerialName("player")
data class EffectPlayer(
    @SerialName("id") override val id: String,
    @SerialName("command") val command: DriverCommand,
) : Effect

/** A one time notice or a kept page. Lasting state travels in `view`. */
@Serializable
@SerialName("view")
data class EffectView(
    @SerialName("id") override val id: String,
    @SerialName("body") val body: ScreenBody? = null,
    @SerialName("notice") val notice: Notice? = null,
) : Effect

@Serializable
@SerialName("open")
data class EffectOpen(
    @SerialName("id") override val id: String,
    @SerialName("target") val target: RouteTarget,
) : Effect

@Serializable
@SerialName("log")
data class EffectLog(
    @SerialName("id") override val id: String,
    @SerialName("code") val code: String,
    @SerialName("detail") val detail: String? = null,
    @SerialName("level") val level: LogLevel,
) : Effect

/** Move a file to this device. The host checks the size and the digest before it says done, and keeps the file until it is told to remove it. */
@Serializable
@SerialName("transfer")
data class EffectTransfer(
    @SerialName("id") override val id: String,
    /** With a start. */
    @SerialName("file") val file: TransferFile? = null,
    @SerialName("key") val key: String,
    @SerialName("op") val op: TransferOp,
) : Effect

/** A tag this build does not know. */
@Serializable
data class EffectUnknown(
    @SerialName("id") val rawId: String? = null,
) : Effect {
    override val id: String get() = rawId ?: ""
}

@Serializable
data class EmailChange(
    @SerialName("email") val email: String,
)

/** Why a session ended. */
@Serializable
@JvmInline
value class EndReason(val value: String) {
    companion object {
        val SIGNED_OUT = EndReason("signed_out")
        val EVERYWHERE = EndReason("everywhere")
        val REFUSED = EndReason("refused")
        val ELSEWHERE = EndReason("elsewhere")
    }
}

/** One episode. */
@Serializable
data class Episode(
    @SerialName("images") val images: List<Image>? = null,
    @SerialName("name") val name: String,
    @SerialName("number") val number: Long,
    @SerialName("overview") val overview: String? = null,
    /** Whole percent watched. */
    @SerialName("percent") val percent: Long? = null,
    @SerialName("runtime_min") val runtimeMin: Long? = null,
)

/** One episode of a series. A film has none. */
@Serializable
data class EpisodeRef(
    @SerialName("episode") val episode: Long,
    @SerialName("season") val season: Long,
)

/** Body of every error answer. */
@Serializable
data class ErrorBody(
    /** The build that answered. */
    @SerialName("build") val build: String,
    @SerialName("code") val code: ErrorCode,
    /** Label key for this error. */
    @SerialName("label") val label: String,
    @SerialName("notice") val notice: Notice? = null,
    @SerialName("retry_after_s") val retryAfterS: Long? = null,
)

/** Failure classes a driver reports. The core picks the next attempt from these. */
@Serializable
@JvmInline
value class ErrorClass(val value: String) {
    companion object {
        val NETWORK = ErrorClass("network")
        val MANIFEST = ErrorClass("manifest")
        val SEGMENT = ErrorClass("segment")
        val DECODE = ErrorClass("decode")
        val KEY = ErrorClass("key")
        val FORMAT = ErrorClass("format")
        val REFUSED = ErrorClass("refused")
    }
}

/** Stable error code. A code this build does not know reads as `Unknown`. */
@Serializable
@JvmInline
value class ErrorCode(val value: String) {
    companion object {
        val BAD_REQUEST = ErrorCode("bad_request")
        val UNAUTHORIZED = ErrorCode("unauthorized")
        val SESSION_ENDED = ErrorCode("session_ended")
        val PROFILE_REQUIRED = ErrorCode("profile_required")
        val PIN_REQUIRED = ErrorCode("pin_required")
        val STEP_UP_REQUIRED = ErrorCode("step_up_required")
        val REFUSED = ErrorCode("refused")
        val NOT_FOUND = ErrorCode("not_found")
        val NO_LONGER_AVAILABLE = ErrorCode("no_longer_available")
        val CONFLICT = ErrorCode("conflict")
        val RATE_LIMITED = ErrorCode("rate_limited")
        val OVERLOADED = ErrorCode("overloaded")
        val DEADLINE_EXCEEDED = ErrorCode("deadline_exceeded")
        val UPGRADE_REQUIRED = ErrorCode("upgrade_required")
        val UNSUPPORTED = ErrorCode("unsupported")
        val NO_SOURCE = ErrorCode("no_source")
        val CLOCK_WRONG = ErrorCode("clock_wrong")
        val INTERNAL = ErrorCode("internal")
    }
}

/** One event. `id` is the id of the effect it answers, when it answers one. */
@Serializable
@JsonClassDiscriminator("type")
sealed interface Event {
    val id: String?
}

/** An http effect got an answer. Every status is data. */
@Serializable
@SerialName("http_done")
data class EventHttpDone(
    @SerialName("id") override val id: String? = null,
    /** Absent when the body went to the screen. */
    @SerialName("body") val body: String? = null,
    @SerialName("headers") val headers: Map<String, String>? = null,
    @SerialName("status") val status: Long,
) : Event

/** An http effect got no answer at all. */
@Serializable
@SerialName("http_failed")
data class EventHttpFailed(
    @SerialName("id") override val id: String? = null,
    @SerialName("reason") val reason: NoAnswerReason,
) : Event

@Serializable
@SerialName("store_done")
data class EventStoreDone(
    @SerialName("id") override val id: String? = null,
    @SerialName("keys") val keys: List<String>? = null,
    @SerialName("value") val value: String? = null,
) : Event

@Serializable
@SerialName("secret_done")
data class EventSecretDone(
    @SerialName("id") override val id: String? = null,
    @SerialName("value") val value: String? = null,
) : Event

@Serializable
@SerialName("timer_fired")
data class EventTimerFired(
    @SerialName("id") override val id: String? = null,
) : Event

/** The host cannot perform this effect. */
@Serializable
@SerialName("unsupported")
data class EventUnsupported(
    @SerialName("id") override val id: String? = null,
) : Event

/** The effect with this id was dropped. */
@Serializable
@SerialName("cancelled")
data class EventCancelled(
    @SerialName("id") override val id: String? = null,
) : Event

@Serializable
@SerialName("suspend")
data class EventSuspend(
    @SerialName("id") override val id: String? = null,
) : Event

@Serializable
@SerialName("resume")
data class EventResume(
    @SerialName("id") override val id: String? = null,
) : Event

@Serializable
@SerialName("visibility")
data class EventVisibility(
    @SerialName("id") override val id: String? = null,
    @SerialName("visible") val visible: Boolean,
) : Event

@Serializable
@SerialName("network")
data class EventNetwork(
    @SerialName("id") override val id: String? = null,
    @SerialName("online") val online: Boolean,
) : Event

/** Touch, key, wheel or playing video in view. */
@Serializable
@SerialName("activity")
data class EventActivity(
    @SerialName("id") override val id: String? = null,
) : Event

/** Another tab of this browser ended the session. The server has heard already. */
@Serializable
@SerialName("ended_elsewhere")
data class EventEndedElsewhere(
    @SerialName("id") override val id: String? = null,
) : Event

/** An address or deep link to open. */
@Serializable
@SerialName("address")
data class EventAddress(
    @SerialName("id") override val id: String? = null,
    @SerialName("address") val address: String,
) : Event

@Serializable
@SerialName("action")
data class EventAction(
    @SerialName("id") override val id: String? = null,
    @SerialName("action") val action: Action,
) : Event

/** A driver event, stamped with the generation of the open that made it. */
@Serializable
@SerialName("driver")
data class EventDriver(
    @SerialName("id") override val id: String? = null,
    @SerialName("event") val event: DriverEvent,
    @SerialName("generation") val generation: Long,
) : Event

/** How a file of `EffectBody::Transfer` is doing. About one a second while bytes move, and one for each file the host holds when it starts. */
@Serializable
@SerialName("transfer")
data class EventTransfer(
    @SerialName("id") override val id: String? = null,
    /** Bytes on the device. */
    @SerialName("bytes") val bytes: Long? = null,
    @SerialName("key") val key: String,
    @SerialName("state") val state: TransferState,
) : Event

/** A tag this build does not know. */
@Serializable
data class EventUnknown(
    @SerialName("id") val rawId: String? = null,
) : Event {
    override val id: String? get() = rawId
}

/** Feature values. With no answer from the server, accounts are required. */
@Serializable
data class Features(
    @SerialName("accounts_required") val accountsRequired: Boolean? = null,
    @SerialName("clips") val clips: Boolean? = null,
    @SerialName("games") val games: Boolean? = null,
    @SerialName("original_audio") val originalAudio: Boolean? = null,
    /** Tier for visitors. Present only when accounts are not required. */
    @SerialName("visitor_tier") val visitorTier: String? = null,
)

/** Signals a viewer gives. */
@Serializable
@JvmInline
value class FeedbackEvent(val value: String) {
    companion object {
        val CLICK = FeedbackEvent("click")
        val START = FeedbackEvent("start")
        val COMPLETE = FeedbackEvent("complete")
        val LIKE = FeedbackEvent("like")
        val SKIP = FeedbackEvent("skip")
    }
}

/** Answer, possibly partial when the budget ran out. */
@Serializable
data class FindAnswer(
    /** Read the rest through `/v1/find/{job}`. */
    @SerialName("job") val job: String? = null,
    @SerialName("outcome") val outcome: FindOutcome,
    @SerialName("sources") val sources: List<FoundSource>,
)

/** How a search for sources ended. */
@Serializable
@JvmInline
value class FindOutcome(val value: String) {
    companion object {
        val FOUND = FindOutcome("found")
        val PARTIAL = FindOutcome("partial")
        val NOT_FOUND = FindOutcome("not_found")
        val PENDING = FindOutcome("pending")
    }
}

/** Title facts come from the server, so a finder never looks them up. */
@Serializable
data class FindRequest(
    /** Total time this search may take. */
    @SerialName("budget_ms") val budgetMs: Long,
    @SerialName("episode") val episode: EpisodeRef? = null,
    /** External IMDb identifier when known (e.g. `tt0063350`). */
    @SerialName("imdb_id") val imdbId: String? = null,
    /** True when the catalogue marks this title as anime. */
    @SerialName("is_anime") val isAnime: Boolean? = null,
    @SerialName("name") val name: String,
    /** ISO 639-1 original language of the title when known. */
    @SerialName("original_language") val originalLanguage: String? = null,
    /** Alternate and original-language names of the title. */
    @SerialName("other_names") val otherNames: List<String>? = null,
    /** Runtime in minutes (movie runtime or median episode runtime) when known. */
    @SerialName("runtime_min") val runtimeMin: Long? = null,
    @SerialName("title") val title: TitleKey,
    @SerialName("year") val year: Long? = null,
)

/** `/v1/health` of a finder. */
@Serializable
data class FinderHealth(
    @SerialName("build") val build: String,
    @SerialName("slots") val slots: List<SlotHealth>? = null,
    @SerialName("state") val state: ServiceState,
)

/** The form a client draws in. A browser on a phone is class web, form phone. */
@Serializable
@JvmInline
value class Form(val value: String) {
    companion object {
        val PHONE = Form("phone")
        val TABLET = Form("tablet")
        val DESKTOP = Form("desktop")
        val TV = Form("tv")
    }
}

/** One source as facts. The server turns these into ranked attempts. */
@Serializable
data class FoundSource(
    @SerialName("audio") val audio: List<String>? = null,
    /** Whether a cached link may be reused across viewers. Absent defaults to `Private`. */
    @SerialName("cache_scope") val cacheScope: CacheScope? = null,
    @SerialName("container") val container: String? = null,
    @SerialName("group") val group: String,
    @SerialName("headers") val headers: Map<String, String>,
    @SerialName("height") val height: Long? = null,
    /** Key system a protected source requires. The server holds every licence address. */
    @SerialName("key_system") val keySystem: KeySystem? = null,
    @SerialName("kind") val kind: AttemptKind,
    /** How many seconds this link remains valid (e.g. 86400 for 24h+ links). Absent means do not cache past the play session. */
    @SerialName("ttl_s") val ttlS: Long? = null,
    @SerialName("url") val url: String,
    @SerialName("verified") val verified: Boolean,
)

/** The facts of the line under a title's logo on the profile chooser. Never words: the app writes them in the viewer's language, with the date in its own month names and digits. */
@Serializable
data class GateLine(
    /** The day, for `coming` and `seasons_coming`. */
    @SerialName("date") val date: CalendarDay? = null,
    @SerialName("kind") val kind: GateLineKind,
    /** Films or series, for `ranked`. */
    @SerialName("media") val media: TitleKind? = null,
    /** The place from 1, for `ranked`. */
    @SerialName("rank") val rank: Long? = null,
)

/** What the line under a title's logo on the profile chooser tells. The app writes the words. */
@Serializable
@JvmInline
value class GateLineKind(val value: String) {
    companion object {
        val COMING = GateLineKind("coming")
        val SEASONS_COMING = GateLineKind("seasons_coming")
        val RANKED = GateLineKind("ranked")
        val NONE = GateLineKind("none")
    }
}

/** One title shown over the profile chooser: its tile, with art, logo and poster, and its line. */
@Serializable
data class GateTitle(
    @SerialName("line") val line: GateLine,
    @SerialName("tile") val tile: Tile,
)

/** True while the who is watching prompt should show. */
@Serializable
data class GateView(
    @SerialName("ask") val ask: Boolean,
)

/** First answer a client reads. */
@Serializable
data class Hello(
    @SerialName("brand") val brand: BrandValues,
    @SerialName("client_min") val clientMin: List<ClientFloor>,
    /** Wire dates this server answers. */
    @SerialName("contract") val contract: VersionRange,
    @SerialName("features") val features: Features,
    /** Builds refused by name. */
    @SerialName("killed_builds") val killedBuilds: List<String>? = null,
    @SerialName("limits") val limits: Limits,
    @SerialName("moved") val moved: List<MovedAddress>? = null,
    /** False stops playback everywhere with a notice. */
    @SerialName("playback") val playback: Boolean,
    @SerialName("rollouts") val rollouts: List<Rollout>? = null,
    @SerialName("start_deadline_ms") val startDeadlineMs: List<ClassValue>,
    /** Seconds this answer stays good. */
    @SerialName("ttl_s") val ttlS: Long,
)

/** `/v1/help/articles/{slug}`. */
@Serializable
data class HelpArticle(
    @SerialName("related") val related: List<HelpLink>? = null,
    @SerialName("sections") val sections: List<HelpSection>,
    @SerialName("slug") val slug: String,
    @SerialName("title") val title: String,
)

@Serializable
data class HelpBlock(
    @SerialName("kind") val kind: HelpBlockKind,
    @SerialName("lines") val lines: List<HelpLine>? = null,
    /** The action of a tool block. */
    @SerialName("tool") val tool: String? = null,
)

/** What a block of an article is. */
@Serializable
@JvmInline
value class HelpBlockKind(val value: String) {
    companion object {
        val PARAGRAPH = HelpBlockKind("paragraph")
        val HEADING = HelpBlockKind("heading")
        val STEPS = HelpBlockKind("steps")
        val LIST = HelpBlockKind("list")
        val NOTE = HelpBlockKind("note")
        val TOOL = HelpBlockKind("tool")
    }
}

@Serializable
data class HelpGroup(
    @SerialName("articles") val articles: List<HelpLink>,
    @SerialName("id") val id: String,
    @SerialName("title") val title: String,
)

/** `/v1/help`. */
@Serializable
data class HelpHome(
    @SerialName("policies") val policies: List<HelpPolicyLink>,
    @SerialName("popular") val popular: List<HelpLink>,
    @SerialName("topics") val topics: List<HelpTopic>,
)

/** One line of a block. A paragraph has one, a list has one per item. */
@Serializable
data class HelpLine(
    @SerialName("runs") val runs: List<HelpRun>,
)

/** An article as a list shows it. */
@Serializable
data class HelpLink(
    @SerialName("slug") val slug: String,
    @SerialName("summary") val summary: String? = null,
    @SerialName("title") val title: String,
)

/** `/v1/help/policies/{id}`. */
@Serializable
data class HelpPolicy(
    @SerialName("id") val id: String,
    @SerialName("sections") val sections: List<HelpSection>,
    @SerialName("title") val title: String,
    @SerialName("updated") val updated: String? = null,
)

@Serializable
data class HelpPolicyLink(
    @SerialName("id") val id: String,
    @SerialName("title") val title: String,
)

/** `/v1/help/search`. */
@Serializable
data class HelpResults(
    @SerialName("articles") val articles: List<HelpLink>,
)

/** Some words of a line, with how they are marked. */
@Serializable
data class HelpRun(
    @SerialName("bold") val bold: Boolean? = null,
    /** Where the words lead: an address in the app, a web page or a mail address. */
    @SerialName("link") val link: String? = null,
    @SerialName("text") val text: String,
)

/** A part of a page. A folded one starts closed where the app can open and close it. */
@Serializable
data class HelpSection(
    @SerialName("blocks") val blocks: List<HelpBlock>,
    @SerialName("folded") val folded: Boolean? = null,
    @SerialName("title") val title: String? = null,
)

@Serializable
data class HelpTopic(
    @SerialName("groups") val groups: List<HelpGroup>,
    @SerialName("id") val id: String,
    @SerialName("title") val title: String,
)

/** `POST /v1/core/step`. `config` is sent on the first step of a hosted session. */
@Serializable
data class HostedStep(
    @SerialName("config") val config: CoreConfig? = null,
    @SerialName("input") val input: CoreIn,
)

/** How an http effect may be handled. */
@Serializable
@JvmInline
value class HttpClass(val value: String) {
    companion object {
        val COMMAND = HttpClass("command")
        val CACHEABLE = HttpClass("cacheable")
        val PLAIN = HttpClass("plain")
    }
}

/** Methods of an http effect. */
@Serializable
@JvmInline
value class HttpMethod(val value: String) {
    companion object {
        val GET = HttpMethod("GET")
        val POST = HttpMethod("POST")
        val PUT = HttpMethod("PUT")
        val PATCH = HttpMethod("PATCH")
        val DELETE = HttpMethod("DELETE")
    }
}

/** One image address. Images go straight from the host to the viewer. */
@Serializable
data class Image(
    @SerialName("role") val role: ImageRole,
    @SerialName("url") val url: String,
    /** The picture's own width in pixels. One role may stand several times at different widths: a client takes the narrowest that fills its place, and the first when it cannot tell. */
    @SerialName("width") val width: Long? = null,
)

/** What an image is for. */
@Serializable
@JvmInline
value class ImageRole(val value: String) {
    companion object {
        val POSTER = ImageRole("poster")
        val BACKDROP = ImageRole("backdrop")
        val LOGO = ImageRole("logo")
        val STILL = ImageRole("still")
        val AVATAR = ImageRole("avatar")
        val ART = ImageRole("art")
    }
}

/** Input a device has. */
@Serializable
@JvmInline
value class InputKind(val value: String) {
    companion object {
        val TOUCH = InputKind("touch")
        val POINTER = InputKind("pointer")
        val KEYBOARD = InputKind("keyboard")
        val REMOTE = InputKind("remote")
        val GAMEPAD = InputKind("gamepad")
        val ROTARY = InputKind("rotary")
    }
}

/** Where a protected stream's keys come from.  A path, never an address, as an http effect is. The host holds the base address, so the licence server is the same server the core already talks to, and there is nowhere in this type to name another one. */
@Serializable
data class KeyDelivery(
    /** Where the key system's server certificate is read, for the systems that ask for one before the first request. A path, never an address. */
    @SerialName("certificate_path") val certificatePath: String? = null,
    /** Headers the player must send with the licence request. */
    @SerialName("headers") val headers: Map<String, String>? = null,
    /** A path, never an address. */
    @SerialName("path") val path: String,
    @SerialName("system") val system: KeySystem,
)

/** A key system a player can open a protected stream with. The word is the contract's own; each adapter maps it to the name its platform uses. */
@Serializable
@JvmInline
value class KeySystem(val value: String) {
    companion object {
        val WIDEVINE = KeySystem("widevine")
        val PLAY_READY = KeySystem("play_ready")
        val FAIR_PLAY = KeySystem("fair_play")
        val CLEAR_KEY = KeySystem("clear_key")
    }
}

/** A language this server has text for, named in itself. */
@Serializable
data class Language(
    @SerialName("code") val code: String,
    @SerialName("dir") val dir: TextDirection? = null,
    @SerialName("name") val name: String,
)

@Serializable
data class LanguageList(
    @SerialName("languages") val languages: List<Language>,
)

/** Asks `core_open` for the offline layer, as `CoreConfig.layer`. */
@Serializable
data class LayerConfig(
    /** Names this boot. It changes when monotonic time restarts. */
    @SerialName("boot_id") val bootId: String,
    /** True keeps the list of downloads and nothing else: pages and commands go through as they would with no layer. */
    @SerialName("downloads_only") val downloadsOnly: Boolean? = null,
    /** The byte cap from the capability card. 0 means nothing is kept across a restart. */
    @SerialName("storage_bytes") val storageBytes: Long,
)

/** Limits served from one place, so no client holds a copy. */
@Serializable
data class Limits(
    @SerialName("blocked_title_max") val blockedTitleMax: Long,
    @SerialName("blocked_titles_max") val blockedTitlesMax: Long,
    @SerialName("code_digits") val codeDigits: Long,
    @SerialName("code_valid_s") val codeValidS: Long,
    @SerialName("command_batch_max") val commandBatchMax: Long,
    @SerialName("handle_max") val handleMax: Long,
    @SerialName("handle_min") val handleMin: Long,
    @SerialName("name_max") val nameMax: Long,
    @SerialName("password_min") val passwordMin: Long,
    @SerialName("phone_digits_max") val phoneDigitsMax: Long,
    @SerialName("phone_digits_min") val phoneDigitsMin: Long,
    @SerialName("pin_digits") val pinDigits: Long,
    @SerialName("profile_name_max") val profileNameMax: Long,
    @SerialName("profiles_max") val profilesMax: Long,
    @SerialName("step_up_s") val stepUpS: Long,
)

/** List state of a title, versioned apart from its rating. */
@Serializable
data class ListState(
    @SerialName("changed_at_ms") val changedAtMs: Long,
    @SerialName("in_list") val inList: Boolean,
    @SerialName("version") val version: Long,
)

/** Log levels. */
@Serializable
@JvmInline
value class LogLevel(val value: String) {
    companion object {
        val DEBUG = LogLevel("debug")
        val INFO = LogLevel("info")
        val WARN = LogLevel("warn")
        val ERROR = LogLevel("error")
    }
}

/** Skip marks. */
@Serializable
data class Marks(
    @SerialName("windows") val windows: List<TimeWindow>,
)

/** Ask for skip marks, after first frame, series only. */
@Serializable
data class MarksRequest(
    @SerialName("attempt") val attempt: String,
    @SerialName("delay_ms") val delayMs: Long? = null,
    @SerialName("duration_ms") val durationMs: Long,
    @SerialName("file") val file: String? = null,
)

/** The next part of a screen or a section. */
@Serializable
data class More(
    @SerialName("cursor") val cursor: Cursor? = null,
    @SerialName("sections") val sections: List<Section>? = null,
    @SerialName("tiles") val tiles: List<Tile>? = null,
)

/** Late attempts. */
@Serializable
data class MoreAttempts(
    @SerialName("attempts") val attempts: List<Attempt>,
    @SerialName("more") val more: Boolean,
)

/** One row of the moved address table. */
@Serializable
data class MovedAddress(
    @SerialName("from") val from: String,
    @SerialName("to") val to: String,
)

/** The menu for this class and profile. */
@Serializable
data class Nav(
    @SerialName("items") val items: List<NavItem>,
    @SerialName("ttl_s") val ttlS: Long,
)

/** One entry of the menu. */
@Serializable
data class NavItem(
    @SerialName("genre") val genre: String? = null,
    @SerialName("id") val id: String,
    @SerialName("label") val label: String,
    @SerialName("screen") val screen: ScreenName,
)

/** Why an http effect got no answer. Any status at all is an answer. */
@Serializable
@JvmInline
value class NoAnswerReason(val value: String) {
    companion object {
        val OFFLINE = NoAnswerReason("offline")
        val TIMEOUT = NoAnswerReason("timeout")
        val TLS = NoAnswerReason("tls")
        val CLOCK_WRONG = NoAnswerReason("clock_wrong")
        val CANCELLED = NoAnswerReason("cancelled")
    }
}

/** Text a client can draw with no other knowledge, including a client below the floor. */
@Serializable
data class Notice(
    @SerialName("action_address") val actionAddress: String? = null,
    @SerialName("action_label") val actionLabel: String? = null,
    /** Label key, for clients with the strings. */
    @SerialName("label") val label: String,
    /** Plain text in the viewer's language. */
    @SerialName("text") val text: String,
)

/** One item in the notification feed. */
@Serializable
data class NoticeItem(
    @SerialName("date") val date: CalendarDay,
    @SerialName("id") val id: String,
    @SerialName("kind") val kind: NoticeKind,
    @SerialName("tile") val tile: Tile,
    @SerialName("unread") val unread: Boolean,
)

/** What kind of notice this is. */
@Serializable
@JvmInline
value class NoticeKind(val value: String) {
    companion object {
        val NEW_ARRIVAL = NoticeKind("new_arrival")
        val COMING = NoticeKind("coming")
        val REMINDER_LIVE = NoticeKind("reminder_live")
        val NEW_SEASON = NoticeKind("new_season")
        val NEW_EPISODE = NoticeKind("new_episode")
    }
}

/** `GET /v1/notifications/count`. */
@Serializable
data class NotificationCount(
    @SerialName("unread") val unread: Long,
)

/** `POST /v1/notifications/read`. */
@Serializable
data class NotificationRead(
    @SerialName("up_to") val upTo: String,
)

/** `GET /v1/notifications`. */
@Serializable
data class Notifications(
    @SerialName("cursor") val cursor: String? = null,
    @SerialName("has_more") val hasMore: Boolean,
    @SerialName("items") val items: List<NoticeItem>,
)

/** Answer for one op. */
@Serializable
data class OpAnswer(
    @SerialName("op_id") val opId: String,
    @SerialName("outcome") val outcome: Outcome,
)

/** Answer per op. */
@Serializable
@JvmInline
value class Outcome(val value: String) {
    companion object {
        val APPLIED = Outcome("applied")
        val SUPERSEDED = Outcome("superseded")
        val REJECTED = Outcome("rejected")
    }
}

@Serializable
data class PasswordChange(
    @SerialName("new_password") val newPassword: String,
)

@Serializable
data class PasswordSignIn(
    @SerialName("email") val email: String,
    @SerialName("password") val password: String,
)

@Serializable
data class PhoneChange(
    @SerialName("phone") val phone: String,
)

/** Absent clears the PIN. */
@Serializable
data class PinSet(
    @SerialName("pin") val pin: String? = null,
)

/** Answer to a play request. */
@Serializable
data class PlayAnswer(
    @SerialName("age_card") val ageCard: AgeCard? = null,
    @SerialName("attempts") val attempts: List<Attempt>,
    @SerialName("audio_default") val audioDefault: String? = null,
    /** This profile's setting: the next episode starts by itself at the end of play. */
    @SerialName("autoplay_next") val autoplayNext: Boolean? = null,
    /** Attempts removed by the capability card. */
    @SerialName("dropped") val dropped: Long,
    /** The episode that plays: the one asked for, or the server's choice when none was. Absent for a film. */
    @SerialName("episode") val episode: EpisodeRef? = null,
    /** True when more attempts may arrive through `/v1/play/{id}/more`. */
    @SerialName("more") val more: Boolean,
    /** The next episode in the server's order, across seasons. Absent on the last one. */
    @SerialName("next_episode") val nextEpisode: EpisodeRef? = null,
    @SerialName("play_id") val playId: String,
    /** Where to start. */
    @SerialName("start_at_ms") val startAtMs: Long,
    @SerialName("subtitle_default") val subtitleDefault: String? = null,
)

/** One thing that happened during play. */
@Serializable
data class PlayEvent(
    @SerialName("at_ms") val atMs: Long,
    @SerialName("attempt") val attempt: String? = null,
    @SerialName("failure") val failure: ErrorClass? = null,
    @SerialName("first_frame_ms") val firstFrameMs: Long? = null,
    @SerialName("host") val host: String? = null,
    @SerialName("name") val name: PlayEventName,
    @SerialName("rung") val rung: CoreMode? = null,
)

/** What a play report says happened. */
@Serializable
@JvmInline
value class PlayEventName(val value: String) {
    companion object {
        val FIRST_FRAME = PlayEventName("first_frame")
        val REBUFFER = PlayEventName("rebuffer")
        val FAILURE = PlayEventName("failure")
        val ENDED = PlayEventName("ended")
    }
}

/** `/v1/play/{id}/events`. */
@Serializable
data class PlayEvents(
    @SerialName("events") val events: List<PlayEvent>,
)

/** Ask to play a title. */
@Serializable
data class PlayRequest(
    /** Absent for a film. A series without one plays where this profile is in it, and the answer names the episode. */
    @SerialName("episode") val episode: EpisodeRef? = null,
    @SerialName("title") val title: TitleKey,
)

/** Where the play session stands. */
@Serializable
@JvmInline
value class PlayState(val value: String) {
    companion object {
        val RESOLVING = PlayState("resolving")
        val STARTING = PlayState("starting")
        val PLAYING = PlayState("playing")
        val PAUSED = PlayState("paused")
        val STALLED = PlayState("stalled")
        val SWITCHING = PlayState("switching")
        val ENDED = PlayState("ended")
        val FAILED = PlayState("failed")
    }
}

/** Play session state for screens. */
@Serializable
data class PlayView(
    /** Currently selected sidecar subtitle file id (from `subtitles`), cycled by `NextSubtitleFile`. */
    @SerialName("active_subtitle_file") val activeSubtitleFile: String? = null,
    @SerialName("attempt") val attempt: String? = null,
    /** Server play id for direct downloads when the active attempt needs no request headers. */
    @SerialName("download_play_id") val downloadPlayId: String? = null,
    @SerialName("episode") val episode: EpisodeRef? = null,
    /** Absent on the last episode, so no screen offers one that does not exist. */
    @SerialName("next_episode") val nextEpisode: EpisodeRef? = null,
    /** Playback speed as a percentage of normal speed; absent when 100 (1.0x). */
    @SerialName("rate_percent") val ratePercent: Long? = null,
    @SerialName("state") val state: PlayState,
    /** Several episodes started by themselves with nobody touching anything, so the next one waits until the viewer says they are still there. */
    @SerialName("still_asking") val stillAsking: Boolean? = null,
    /** Sidecar subtitle files discovered from `/v1/subtitles` for this title/episode. */
    @SerialName("subtitles") val subtitles: SubtitleList? = null,
    @SerialName("title") val title: TitleKey,
    @SerialName("windows") val windows: List<TimeWindow>? = null,
)

/** Why a playback position command was emitted. */
@Serializable
@JvmInline
value class PositionIntent(val value: String) {
    companion object {
        val PROGRESS = PositionIntent("progress")
        val SEEK = PositionIntent("seek")
        val RESTART = PositionIntent("restart")
    }
}

/** One profile. */
@Serializable
data class Profile(
    @SerialName("avatar") val avatar: String? = null,
    @SerialName("has_pin") val hasPin: Boolean,
    @SerialName("id") val id: String,
    @SerialName("kids") val kids: Boolean,
    /** A language code from `/v1/languages`, absent until one is chosen. */
    @SerialName("language") val language: String? = null,
    @SerialName("main") val main: Boolean,
    @SerialName("name") val name: String,
)

@Serializable
data class ProfileCreate(
    @SerialName("kids") val kids: Boolean? = null,
    @SerialName("name") val name: String,
)

@Serializable
data class ProfileEnter(
    @SerialName("pin") val pin: String? = null,
)

/** The profile answer names its home, so the core can map it to a target. */
@Serializable
data class ProfileEntered(
    @SerialName("home") val home: ScreenName,
    @SerialName("profile") val profile: Profile,
)

/** Titles shown over the profile chooser before anyone has chosen a profile, at most three, in order. Chosen for the whole account: never above the most open tier among its profiles. */
@Serializable
data class ProfileGate(
    @SerialName("titles") val titles: List<GateTitle>,
    /** Seconds this answer stays good. */
    @SerialName("ttl_s") val ttlS: Long,
)

/** Needs a step up. Never reachable through a queued command. */
@Serializable
data class ProfileLimits(
    @SerialName("age_rating") val ageRating: String,
    @SerialName("blocked_titles") val blockedTitles: List<String>,
)

@Serializable
data class ProfileList(
    /** The profile this session is in, as the server has it. Absent when it is in none. */
    @SerialName("active") val active: String? = null,
    @SerialName("profiles") val profiles: List<Profile>,
)

@Serializable
data class ProfileSettings(
    @SerialName("audio_language") val audioLanguage: String? = null,
    @SerialName("autoplay_next") val autoplayNext: Boolean,
    @SerialName("autoplay_previews") val autoplayPreviews: Boolean,
    @SerialName("gender") val gender: String? = null,
    @SerialName("handle") val handle: String? = null,
    @SerialName("subtitle_language") val subtitleLanguage: String? = null,
    @SerialName("subtitle_style") val subtitleStyle: Map<String, String>? = null,
    @SerialName("ui_language") val uiLanguage: String? = null,
)

@Serializable
data class ProfileTransfer(
    @SerialName("to_account_email") val toAccountEmail: String,
)

@Serializable
data class ProfileUpdate(
    @SerialName("avatar") val avatar: String? = null,
    @SerialName("kids") val kids: Boolean? = null,
    @SerialName("language") val language: String? = null,
    @SerialName("name") val name: String? = null,
)

/** A position, key by title and episode. */
@Serializable
data class ProgressState(
    @SerialName("changed_at_ms") val changedAtMs: Long,
    @SerialName("completed") val completed: Boolean,
    @SerialName("duration_s") val durationS: Long,
    @SerialName("episode") val episode: EpisodeRef? = null,
    @SerialName("hidden") val hidden: Boolean,
    @SerialName("position_s") val positionS: Long,
    @SerialName("title") val title: TitleKey,
    @SerialName("version") val version: Long,
)

/** Titles a visitor may look at before signing in, most watched first. A series also carries pictures of its first episodes, so a television can show the title as a slideshow. */
@Serializable
data class PublicTitles(
    @SerialName("titles") val titles: List<TitleDetail>,
)

/** Rating words on the wire. Screens use the words like, love and dislike. */
@Serializable
@JvmInline
value class Rating(val value: String) {
    companion object {
        val DOWN = Rating("down")
        val UP = Rating("up")
        val LOVE = Rating("love")
    }
}

/** Rating state of a title, versioned apart from its list state. */
@Serializable
data class RatingState(
    @SerialName("changed_at_ms") val changedAtMs: Long,
    /** Absent when no rating is set. */
    @SerialName("rating") val rating: Rating? = null,
    @SerialName("version") val version: Long,
)

/** `/v1/ready`, for outside checks. */
@Serializable
data class Ready(
    @SerialName("build") val build: String,
    @SerialName("data_age_s") val dataAgeS: Long,
    @SerialName("data_hash") val dataHash: String,
    @SerialName("finder") val finder: ServiceState,
    @SerialName("index") val index: ServiceState,
)

@Serializable
data class RecoveryFinish(
    @SerialName("code") val code: String,
    @SerialName("email") val email: String,
    @SerialName("new_password") val newPassword: String,
)

@Serializable
data class RecoveryStart(
    @SerialName("email") val email: String,
)

@Serializable
data class RefreshRequest(
    @SerialName("refresh_token") val refreshToken: String,
)

/** Events after which a screen should be read again. */
@Serializable
@JvmInline
value class RefreshTrigger(val value: String) {
    companion object {
        val FOCUS = RefreshTrigger("focus")
        val SIGN_IN = RefreshTrigger("sign_in")
        val PROFILE_CHANGE = RefreshTrigger("profile_change")
        val LIST_CHANGE = RefreshTrigger("list_change")
        val HISTORY_CHANGE = RefreshTrigger("history_change")
    }
}

/** `/v1/reports`. */
@Serializable
data class Report(
    @SerialName("build") val build: String,
    @SerialName("code") val code: String,
    @SerialName("detail") val detail: String? = null,
)

/** Where play picks up: the episode of a series, and 0 for one not started yet. */
@Serializable
data class Resume(
    @SerialName("episode") val episode: EpisodeRef? = null,
    @SerialName("position_s") val positionS: Long,
)

/** A staged rollout. The bucket comes from the household, so a home moves together. */
@Serializable
data class Rollout(
    @SerialName("name") val name: String,
    @SerialName("percent") val percent: Long,
)

/** What an address opens. */
@Serializable
data class RouteTarget(
    /** The code an approve address carried, as it stood in the address. */
    @SerialName("code") val code: String? = null,
    @SerialName("episode") val episode: EpisodeRef? = null,
    /** The genre, for the genre screen. */
    @SerialName("genre") val genre: String? = null,
    /** A safe address to return to after sign in. */
    @SerialName("next") val next: String? = null,
    @SerialName("screen") val screen: ScreenName? = null,
    @SerialName("target") val target: Target,
    @SerialName("title") val title: TitleKey? = null,
)

/** A built page. */
@Serializable
data class Screen(
    /** Reads more sections through `/v1/more/{cursor}`. */
    @SerialName("cursor") val cursor: Cursor? = null,
    @SerialName("name") val name: ScreenName,
    @SerialName("refresh_on") val refreshOn: List<RefreshTrigger>? = null,
    @SerialName("sections") val sections: List<Section>,
    /** Seconds this answer stays good. */
    @SerialName("ttl_s") val ttlS: Long,
)

/** A page body handed to a screen. It stands in for the answer to an http effect whose body was going to the screen. */
@Serializable
data class ScreenBody(
    @SerialName("body") val body: String,
    /** Id of the http effect this answers. */
    @SerialName("request") val request: String,
    /** True when this copy is past its ttl and was kept for when the network is gone. */
    @SerialName("stale") val stale: Boolean? = null,
)

/** The screens the server builds. */
@Serializable
@JvmInline
value class ScreenName(val value: String) {
    companion object {
        val HOME = ScreenName("home")
        val FILMS = ScreenName("films")
        val SERIES = ScreenName("series")
        val GENRE = ScreenName("genre")
        val NEW = ScreenName("new")
        val MY_LIST = ScreenName("my-list")
        val KIDS = ScreenName("kids")
        val SEARCH = ScreenName("search")
        val NOTIFICATIONS = ScreenName("notifications")
        val ACTIVITY = ScreenName("activity")
        val GAMES = ScreenName("games")
        val CLIPS = ScreenName("clips")
        val LANGUAGE = ScreenName("language")
        val MINE = ScreenName("mine")
        val HELP = ScreenName("help")
        val SETTINGS = ScreenName("settings")
    }
}

/** One season with its episodes. */
@Serializable
data class Season(
    @SerialName("episodes") val episodes: List<Episode>,
    @SerialName("name") val name: String? = null,
    @SerialName("number") val number: Long,
)

/** A season named on a title page. */
@Serializable
data class SeasonSummary(
    @SerialName("episode_count") val episodeCount: Long,
    @SerialName("number") val number: Long,
)

/** Secret operations. */
@Serializable
@JvmInline
value class SecretOp(val value: String) {
    companion object {
        val GET = SecretOp("get")
        val PUT = SecretOp("put")
        val DELETE = SecretOp("delete")
    }
}

/** One row, hero, grid or notice of a screen. */
@Serializable
data class Section(
    /** Reads more of this section through `/v1/more/{cursor}`. */
    @SerialName("cursor") val cursor: Cursor? = null,
    @SerialName("id") val id: String,
    @SerialName("kind") val kind: SectionKind,
    @SerialName("notice") val notice: Notice? = null,
    @SerialName("tiles") val tiles: List<Tile>? = null,
    /** Translated title. */
    @SerialName("title") val title: String? = null,
)

/** Section kinds. A kind this build does not draw falls back to a plain row. */
@Serializable
@JvmInline
value class SectionKind(val value: String) {
    companion object {
        val HERO = SectionKind("hero")
        val ROW = SectionKind("row")
        val RANKED = SectionKind("ranked")
        val CONTINUE = SectionKind("continue")
        val GRID = SectionKind("grid")
        val NOTICE = SectionKind("notice")
    }
}

/** State of a part of the service. */
@Serializable
@JvmInline
value class ServiceState(val value: String) {
    companion object {
        val READY = ServiceState("ready")
        val DEGRADED = ServiceState("degraded")
        val DOWN = ServiceState("down")
    }
}

/** Where sign in stands. */
@Serializable
@JvmInline
value class SessionState(val value: String) {
    companion object {
        val STARTING = SessionState("starting")
        val SIGNED_OUT = SessionState("signed_out")
        val SIGNED_IN = SessionState("signed_in")
    }
}

/** Sign in state for screens. Tokens never appear here. */
@Serializable
data class SessionView(
    @SerialName("email") val email: String? = null,
    @SerialName("ended") val ended: EndReason? = null,
    @SerialName("expires_at_ms") val expiresAtMs: Long? = null,
    @SerialName("profile") val profile: String? = null,
    /** Opaque scope of this account and profile, the same value http effects carry. */
    @SerialName("scope") val scope: String? = null,
    @SerialName("state") val state: SessionState,
    @SerialName("user_id") val userId: String? = null,
)

/** Settings a queued command may change. Age rating and blocked titles are absent on purpose: they need a step up, so a queued write can never touch them. */
@Serializable
@JvmInline
value class SettingKey(val value: String) {
    companion object {
        val AUTOPLAY_NEXT = SettingKey("autoplay_next")
        val AUTOPLAY_PREVIEWS = SettingKey("autoplay_previews")
        val AUDIO_LANGUAGE = SettingKey("audio_language")
        val SUBTITLE_LANGUAGE = SettingKey("subtitle_language")
        val SUBTITLE_STYLE = SettingKey("subtitle_style")
        val UI_LANGUAGE = SettingKey("ui_language")
        val HANDLE = SettingKey("handle")
        val GENDER = SettingKey("gender")
    }
}

@Serializable
data class SignOut(
    /** True ends every session of this account. */
    @SerialName("everywhere") val everywhere: Boolean,
)

@Serializable
data class SignUp(
    @SerialName("email") val email: String,
    @SerialName("first_name") val firstName: String,
    @SerialName("last_name") val lastName: String,
    @SerialName("password") val password: String,
)

/** Opaque tokens. `expires_in` is seconds, so no device clock decides anything. */
@Serializable
data class SignedIn(
    @SerialName("access_token") val accessToken: String,
    @SerialName("email") val email: String,
    @SerialName("expires_in") val expiresIn: Long,
    @SerialName("refresh_token") val refreshToken: String,
    @SerialName("user_id") val userId: String,
)

/** Health of one source slot inside a finder. */
@Serializable
data class SlotHealth(
    @SerialName("consecutive_failures") val consecutiveFailures: Long? = null,
    @SerialName("name") val name: String,
    @SerialName("resting_remaining_s") val restingRemainingS: Long? = null,
    @SerialName("state") val state: ServiceState,
)

/** Store operations. Only the offline layer uses store. */
@Serializable
@JvmInline
value class StoreOp(val value: String) {
    companion object {
        val GET = StoreOp("get")
        val PUT = StoreOp("put")
        val DELETE = StoreOp("delete")
        val LIST = StoreOp("list")
    }
}

/** `/v1/strings/{lang}`. Text holds the placeholders below. */
@Serializable
data class Strings(
    /** Which way this language runs. Absent from older servers, which only spoke left to right. */
    @SerialName("dir") val dir: TextDirection? = null,
    @SerialName("lang") val lang: String,
    @SerialName("texts") val texts: Map<String, String>,
)

/** `/v1/subtitles/{file}`. The core checks `last_end_ms` against the driver's duration. */
@Serializable
data class SubtitleBody(
    @SerialName("cues") val cues: List<Cue>,
    @SerialName("last_end_ms") val lastEndMs: Long,
)

/** One subtitle file of a language, in the order to try. */
@Serializable
data class SubtitleFile(
    @SerialName("hearing_impaired") val hearingImpaired: Boolean? = null,
    @SerialName("id") val id: String,
)

/** One language. */
@Serializable
data class SubtitleLanguage(
    @SerialName("files") val files: List<SubtitleFile>,
    @SerialName("label") val label: String,
    @SerialName("lang") val lang: String,
)

/** `/v1/subtitles`. */
@Serializable
data class SubtitleList(
    @SerialName("languages") val languages: List<SubtitleLanguage>,
)

/** Search suggestions. */
@Serializable
data class Suggestions(
    @SerialName("items") val items: List<String>,
)

/** A semantic target. Each device maps it to one of its own screens. */
@Serializable
@JvmInline
value class Target(val value: String) {
    companion object {
        val START = Target("start")
        val SIGN_IN = Target("sign_in")
        val PROFILES = Target("profiles")
        val HOME = Target("home")
        val KIDS_HOME = Target("kids_home")
        val SCREEN = Target("screen")
        val TITLE = Target("title")
        val WATCH = Target("watch")
        val NOT_FOUND = Target("not_found")
        val WAIT = Target("wait")
        val UPGRADE = Target("upgrade")
        val ACTIVATE = Target("activate")
    }
}

/** Which way a language's lines run. The apps lay out, mirror and move focus by it; the player's timeline and the brand's art never turn. */
@Serializable
@JvmInline
value class TextDirection(val value: String) {
    companion object {
        val LTR = TextDirection("ltr")
        val RTL = TextDirection("rtl")
    }
}

/** One title in a section. */
@Serializable
data class Tile(
    @SerialName("badges") val badges: List<Badge>? = null,
    /** The chosen artwork for wide cards, when the catalogue has one. */
    @SerialName("card") val card: CardArt? = null,
    @SerialName("episode") val episode: EpisodeRef? = null,
    @SerialName("images") val images: List<Image>? = null,
    @SerialName("name") val name: String,
    /** Whole percent watched. */
    @SerialName("percent") val percent: Long? = null,
    @SerialName("tags") val tags: List<String>? = null,
    @SerialName("title") val title: TitleKey,
)

/** A span of a video the host compares to player time. Nothing ticks across the boundary. */
@Serializable
data class TimeWindow(
    @SerialName("end_ms") val endMs: Long,
    @SerialName("kind") val kind: WindowKind,
    /** Where a skip button moves to. */
    @SerialName("seek_to_ms") val seekToMs: Long? = null,
    @SerialName("start_ms") val startMs: Long,
    @SerialName("text") val text: String? = null,
)

/** Timer operations. A clear uses the id of the timer it clears. */
@Serializable
@JvmInline
value class TimerOp(val value: String) {
    companion object {
        val SET = TimerOp("set")
        val CLEAR = TimerOp("clear")
    }
}

/** Facts of one title. */
@Serializable
data class TitleDetail(
    /** Absent when the title has no rating in either system. */
    @SerialName("age") val age: AgeMark? = null,
    /** When this title becomes available to watch. Absent when already available. */
    @SerialName("available_from") val availableFrom: CalendarDay? = null,
    /** The best known of its cast, in billing order. */
    @SerialName("cast") val cast: List<String>? = null,
    @SerialName("genres") val genres: List<String>? = null,
    @SerialName("images") val images: List<Image>? = null,
    /** True when this profile has saved the title. */
    @SerialName("in_list") val inList: Boolean? = null,
    /** A film's directors, or the creators of a series. */
    @SerialName("made_by") val madeBy: List<String>? = null,
    /** Hidden when empty. */
    @SerialName("more_like_this") val moreLikeThis: List<Tile>? = null,
    @SerialName("name") val name: String,
    @SerialName("overview") val overview: String? = null,
    /** What this profile said about the title. */
    @SerialName("rating") val rating: Rating? = null,
    /** True when this profile set a reminder for when this title arrives. */
    @SerialName("reminder_set") val reminderSet: Boolean? = null,
    /** Where this profile left off. Absent when there is nothing to go back to. */
    @SerialName("resume") val resume: Resume? = null,
    @SerialName("runtime_min") val runtimeMin: Long? = null,
    @SerialName("seasons") val seasons: List<SeasonSummary>? = null,
    @SerialName("title") val title: TitleKey,
    @SerialName("year") val year: Long? = null,
)

/** movie:<id> or tv:<id>. A bare id does not parse. */
@Serializable
@JvmInline
value class TitleKey(val value: String) {
    init {
        require(Regex("^(movie|tv):(?:[1-9][0-9]{0,8}|1[0-9]{9}|20[0-9]{8}|21[0-3][0-9]{7}|214[0-6][0-9]{6}|2147[0-3][0-9]{5}|21474[0-7][0-9]{4}|214748[0-2][0-9]{3}|2147483[0-5][0-9]{2}|21474836[0-3][0-9]|214748364[0-7])\$").matches(value)) { "not a TitleKey" }
    }
}

/** The two kinds of title. Closed on purpose: a new kind reaches old clients only through a dated transform, so a key always names a kind this build can open. */
@Serializable
@JvmInline
value class TitleKind(val value: String) {
    companion object {
        val MOVIE = TitleKind("movie")
        val TV = TitleKind("tv")
    }
}

/** One audio or text track, with the tag the manifest gave it. */
@Serializable
data class Track(
    @SerialName("id") val id: String,
    @SerialName("label") val label: String? = null,
    @SerialName("lang") val lang: String? = null,
    /** True for the track playing now. */
    @SerialName("selected") val selected: Boolean? = null,
)

/** A file to fetch, from its grant. */
@Serializable
data class TransferFile(
    /** Wall time, ms since 1970, after which the file may not be played. */
    @SerialName("expires_at_ms") val expiresAtMs: Long,
    /** SHA-256 digest as 64 lowercase hexadecimal characters. */
    @SerialName("sha256") val sha256: String,
    @SerialName("total_bytes") val totalBytes: Long,
    @SerialName("url") val url: String,
    @SerialName("wifi_only") val wifiOnly: Boolean? = null,
)

/** Transfer operations for the host. Files are fetched one after another, in the order their starts came. A start for a file that is whole takes its new end date and answers done. A pause keeps what has arrived. */
@Serializable
@JvmInline
value class TransferOp(val value: String) {
    companion object {
        val START = TransferOp("start")
        val PAUSE = TransferOp("pause")
        val REMOVE = TransferOp("remove")
    }
}

/** What the host says of one transfer. */
@Serializable
@JvmInline
value class TransferState(val value: String) {
    companion object {
        val RUNNING = TransferState("running")
        val WAITING_WIFI = TransferState("waiting_wifi")
        val WAITING_CONNECTION = TransferState("waiting_connection")
        val DONE = TransferState("done")
        val NO_ROOM = TransferState("no_room")
        val FAILED = TransferState("failed")
        val STALE = TransferState("stale")
        val GONE = TransferState("gone")
    }
}

/** The wire dates a server answers. Never compared for equality. */
@Serializable
data class VersionRange(
    @SerialName("max") val max: WireDate,
    @SerialName("min") val min: WireDate,
)

/** Changed screen state. A part that is absent did not change. */
@Serializable
data class View(
    @SerialName("account") val account: AccountStepView? = null,
    @SerialName("device_sign_in") val deviceSignIn: DeviceSignInView? = null,
    @SerialName("downloads") val downloads: DownloadsView? = null,
    @SerialName("gate") val gate: GateView? = null,
    /** The last hello read, so a screen takes limits and features from one place. */
    @SerialName("hello") val hello: Hello? = null,
    @SerialName("play") val play: PlayView? = null,
    /** The account's profiles, for the picker. No PIN is ever held here. */
    @SerialName("profiles") val profiles: ProfileList? = null,
    @SerialName("route") val route: RouteTarget? = null,
    @SerialName("session") val session: SessionView? = null,
)

/** Windows of time inside a video. */
@Serializable
@JvmInline
value class WindowKind(val value: String) {
    companion object {
        val RECAP = WindowKind("recap")
        val INTRO = WindowKind("intro")
        val CREDITS = WindowKind("credits")
        val AGE_CARD = WindowKind("age_card")
        val CUE = WindowKind("cue")
    }
}

/** A wire date, YYYY-MM-DD. */
@Serializable
@JvmInline
value class WireDate(val value: String) {
    init {
        require(Regex("^[0-9]{4}-[0-9]{2}-[0-9]{2}\$").matches(value)) { "not a WireDate" }
    }
}
