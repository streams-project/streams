// The actions and commands a screen hands the core, under the names the screens already use
// (decision 82, D2b). Each is a contract.v1 message built once here, so a call site reads
// `shell.act(ActionSeek(toMs = 0))` as it did before and no screen spells out a builder. Messages
// compare by value, so a test that compares an action it expects keeps working.
@file:Suppress("FunctionName")

package streams.ports

import contract.v1.Action
import contract.v1.Command
import contract.v1.DownloadCard
import contract.v1.DownloadOp
import contract.v1.EpisodeRef
import contract.v1.Rating
import contract.v1.SettingKey
import contract.v1.TitleKey

private fun action(build: Action.Builder.() -> Unit): Action = Action.newBuilder().apply(build).build()

private fun command(build: Command.Builder.() -> Unit): Command = Command.newBuilder().apply(build).build()

val ActionPause: Action = action { setPause(Action.Pause.getDefaultInstance()) }
val ActionUnpause: Action = action { setUnpause(Action.Unpause.getDefaultInstance()) }
val ActionStop: Action = action { setStop(Action.Stop.getDefaultInstance()) }
val ActionDeviceSignInStop: Action = action { setDeviceSignInStop(Action.DeviceSignInStop.getDefaultInstance()) }
val ActionNextSubtitleFile: Action = action { setNextSubtitleFile(Action.NextSubtitleFile.getDefaultInstance()) }

fun ActionSeek(toMs: Long): Action = action { setSeek(Action.Seek.newBuilder().setToMs(toMs)) }

fun ActionSetRate(percent: Int): Action = action { setSetRate(Action.SetRate.newBuilder().setPercent(percent)) }

fun ActionSelectAudio(track: String): Action = action { setSelectAudio(Action.SelectAudio.newBuilder().setTrack(track)) }

/** No track turns the subtitles off. */
fun ActionSelectText(track: String?): Action =
    action { setSelectText(Action.SelectText.newBuilder().apply { track?.let(::setTrack) }) }

fun ActionSignIn(email: String, password: String): Action =
    action { setSignIn(Action.SignIn.newBuilder().setEmail(email).setPassword(password)) }

fun ActionSendCode(email: String): Action = action { setSendCode(Action.SendCode.newBuilder().setEmail(email)) }

fun ActionSignInCode(email: String, code: String): Action =
    action { setSignInCode(Action.SignInCode.newBuilder().setEmail(email).setCode(code)) }

fun ActionDeviceSignIn(deviceName: String): Action =
    action { setDeviceSignIn(Action.DeviceSignIn.newBuilder().setDeviceName(deviceName)) }

fun ActionSignOut(everywhere: Boolean = false): Action =
    action { setSignOut(Action.SignOut.newBuilder().setEverywhere(everywhere)) }

fun ActionEnterProfile(profile: String, pin: String? = null): Action =
    action { setEnterProfile(Action.EnterProfile.newBuilder().setProfile(profile).apply { pin?.let(::setPin) }) }

fun ActionPlay(title: TitleKey, episode: EpisodeRef? = null): Action =
    action { setPlay(Action.Play.newBuilder().setTitle(title).apply { episode?.let(::setEpisode) }) }

/** Something asked of one download. A new one brings the [card] the list draws with no connection. */
fun ActionDownload(op: DownloadOp, title: TitleKey, episode: EpisodeRef? = null, card: DownloadCard? = null): Action = action {
    setDownload(Action.Download.newBuilder().setOp(op).setTitle(title).apply { episode?.let(::setEpisode); card?.let(::setCard) })
}

fun ActionDownloadsWifiOnly(on: Boolean): Action =
    action { setDownloadsWifiOnly(Action.DownloadsWifiOnly.newBuilder().setOn(on)) }

fun ActionCommand(command: Command): Action = action { setCommand(Action.CommandAction.newBuilder().setCommand(command)) }

fun CommandList(inList: Boolean, title: TitleKey): Command =
    command { setList(Command.List.newBuilder().setInList(inList).setTitle(title)) }

/** No rating takes the rating away. */
fun CommandRate(rating: Rating?, title: TitleKey): Command =
    command { setRate(Command.Rate.newBuilder().setTitle(title).apply { rating?.let(::setRating) }) }

fun CommandHide(title: TitleKey): Command = command { setHide(Command.Hide.newBuilder().setTitle(title)) }

val CommandClearHistory: Command = command { setClearHistory(Command.ClearHistory.getDefaultInstance()) }

fun CommandSetting(key: SettingKey, value: String): Command =
    command { setSetting(Command.Setting.newBuilder().setKey(key).setValue(value)) }

fun CommandRemind(on: Boolean, title: TitleKey): Command =
    command { setRemind(Command.Remind.newBuilder().setOn(on).setTitle(title)) }
