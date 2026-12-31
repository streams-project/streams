package streams.tv

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DontMemoize
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import contract.v1.Account
import streams.ports.ActionCommand
import streams.ports.ActionSignOut
import streams.ports.CommandClearHistory
import streams.ports.CommandSetting
import contract.v1.DeviceList
import contract.v1.DeviceSession
import contract.v1.Language
import contract.v1.LanguageList
import contract.v1.ProfileSettings
import contract.v1.SettingKey
import kotlinx.coroutines.launch
import streams.ports.Seen
import streams.ports.Shell
import streams.shared.Back
import streams.shared.ref
import streams.shared.refType
import streams.shared.sendStatus

private const val MOVE_MS = 240
private const val SCREEN = 1080
private const val FIRST_LINE = 262
private const val LINE = 78

private enum class LanguageTarget { AUDIO, SUBTITLE }

private class SettingsMemory {
    val sectionIndex = mutableIntStateOf(0)
    val right = mutableStateOf(false)
    val line = mutableIntStateOf(0)
}

/** Settings: seven sections on the left and their rows on the right. */
@Composable
fun Settings(shell: Shell, seen: Seen) {
    val words = seen.words
    val scope = rememberCoroutineScope()

    var autoplayNext by remember { mutableStateOf(true) }
    var autoplayPreviews by remember { mutableStateOf(true) }
    var audioLanguage by remember { mutableStateOf<String?>(null) }
    var subtitleLanguage by remember { mutableStateOf<String?>(null) }
    var subSize by remember { mutableStateOf("1") }
    var subColor by remember { mutableStateOf("#ffffff") }
    var subBg by remember { mutableStateOf("none") }
    var historyCleared by remember { mutableStateOf(false) }
    var devices by remember { mutableStateOf<List<DeviceSession>>(emptyList()) }
    var account by remember { mutableStateOf<Account?>(null) }
    // What was asked for and did not happen, said under the title until the next move on.
    var refused by remember { mutableStateOf<String?>(null) }

    val languages by produceState<List<Language>>(emptyList()) {
        value = shell.read("/v1/languages", LanguageList::parseFrom)?.languagesList
            .orEmpty()
    }

    // What the viewer has set here: an answer read before that is older than it.
    val edited = remember(seen.active) { mutableSetOf<SettingKey>() }

    LaunchedEffect(seen.active) {
        shell.read("/v1/profiles/me/settings", ProfileSettings::parseFrom)?.let { loaded ->
            if (loaded.hasAutoplayNext() && SettingKey.SETTING_KEY_AUTOPLAY_NEXT !in edited) autoplayNext = loaded.autoplayNext
            if (loaded.hasAutoplayPreviews() && SettingKey.SETTING_KEY_AUTOPLAY_PREVIEWS !in edited) autoplayPreviews = loaded.autoplayPreviews
            if (SettingKey.SETTING_KEY_AUDIO_LANGUAGE !in edited) audioLanguage = loaded.audioLanguage.takeIf { loaded.hasAudioLanguage() }
            if (SettingKey.SETTING_KEY_SUBTITLE_LANGUAGE !in edited) subtitleLanguage = loaded.subtitleLanguage.takeIf { loaded.hasSubtitleLanguage() }
            loaded.subtitleStyleMap.takeIf { it.isNotEmpty() && SettingKey.SETTING_KEY_SUBTITLE_STYLE !in edited }?.let { style ->
                subSize = style["size"] ?: "1"
                subColor = style["color"] ?: "#ffffff"
                subBg = style["background"] ?: "none"
            }
        }
        shell.read("/v1/devices", DeviceList::parseFrom)?.let { loaded ->
            devices = loaded.devicesList
        }
        account = shell.read("/v1/account", Account::parseFrom)
    }

    val pages = LocalPages.current
    val memoryKey = "${seen.active} settings"
    val memory = remember(memoryKey) {
        pages?.getOrPut(memoryKey) { SettingsMemory() } as? SettingsMemory ?: SettingsMemory()
    }
    var sectionIndex by memory.sectionIndex
    var right by memory.right
    var line by memory.line
    var langPicker by remember { mutableStateOf<LanguageTarget?>(null) }
    var pendingConfirm by remember { mutableStateOf<SettingsAction?>(null) }
    // The removal that waits for the password.
    var proving by remember { mutableStateOf<SettingsAction?>(null) }
    var confirmAt by remember { mutableIntStateOf(1) }

    fun sendSetting(key: SettingKey, value: String) {
        edited += key
        shell.act(ActionCommand(command = CommandSetting(key = key, value = value)))
    }

    fun sendSubtitleStyle(size: String, color: String, bg: String) {
        val json = """{"size":"$size","color":"$color","background":"$bg"}"""
        sendSetting(SettingKey.SETTING_KEY_SUBTITLE_STYLE, json)
    }

    fun refreshDevices() {
        scope.launch {
            shell.read("/v1/devices", DeviceList::parseFrom)?.let { loaded ->
                devices = loaded.devicesList
            }
        }
    }

    langPicker?.let { target ->
        val list = if (target == LanguageTarget.SUBTITLE) {
            listOf(Language.newBuilder().setCode("").setName(words["settings.off"].orEmpty()).build()) + languages
        } else {
            languages
        }
        val current = if (target == LanguageTarget.SUBTITLE) {
            subtitleLanguage.orEmpty()
        } else {
            audioLanguage?.takeIf { it.isNotEmpty() } ?: seen.language
        }
        EditLanguage(
            words,
            list,
            current,
            heading = words[if (target == LanguageTarget.AUDIO) "settings.audio_language" else "settings.subtitle_language"].orEmpty(),
        ) { chosen ->
            langPicker = null
            if (chosen != null) {
                if (target == LanguageTarget.AUDIO) {
                    audioLanguage = chosen
                    sendSetting(SettingKey.SETTING_KEY_AUDIO_LANGUAGE, chosen)
                } else {
                    subtitleLanguage = chosen.ifEmpty { null }
                    sendSetting(SettingKey.SETTING_KEY_SUBTITLE_LANGUAGE, chosen)
                }
            }
        }
        return
    }

    val sections = SettingsSection.entries
    val section = sections[sectionIndex]
    val rows = buildSettingsRows(
        section = section,
        words = words,
        autoplayNext = autoplayNext,
        autoplayPreviews = autoplayPreviews,
        audioLanguage = audioLanguage,
        subtitleLanguage = subtitleLanguage,
        languages = languages,
        uiLanguage = seen.language.ifEmpty { "en" },
        subSize = subSize,
        subColor = subColor,
        subBg = subBg,
        historyCleared = historyCleared,
        devices = devices,
        account = account,
    )

    if (line > rows.lastIndex && rows.isNotEmpty()) {
        line = rows.lastIndex
    }

    fun remove(path: String, asked: SettingsAction) {
        scope.launch {
            val reply = shell.sendStatus("DELETE", path)
            if (wantsPassword(reply)) {
                proving = asked
                return@launch
            }
            if (reply.status !in 200..299) refused = words[pinRefusal(reply.status, "error.try_again")]
            refreshDevices()
        }
    }

    fun executeConfirmed(action: SettingsAction) {
        pendingConfirm = null
        refused = null
        when (action) {
            AskClearHistory -> {
                historyCleared = true
                shell.act(ActionCommand(command = CommandClearHistory))
            }
            is AskRemoveDevice -> remove("/v1/devices?id=${action.id}", action)
            AskRemoveOtherDevices -> remove("/v1/devices", action)
            AskSignOutEverywhere -> {
                shell.act(ActionSignOut(everywhere = true))
            }
            else -> Unit
        }
    }

    proving?.let { asked ->
        ConfirmPassword(shell, seen) { proved ->
            proving = null
            if (proved) executeConfirmed(asked)
        }
        return
    }

    fun activateRow(action: SettingsAction?) {
        when (action) {
            null -> Unit
            FlipAutoplayNext -> {
                autoplayNext = !autoplayNext
                sendSetting(SettingKey.SETTING_KEY_AUTOPLAY_NEXT, autoplayNext.toString())
            }
            FlipAutoplayPreviews -> {
                autoplayPreviews = !autoplayPreviews
                sendSetting(SettingKey.SETTING_KEY_AUTOPLAY_PREVIEWS, autoplayPreviews.toString())
            }
            PickAudioLanguage -> langPicker = LanguageTarget.AUDIO
            PickSubtitleLanguage -> langPicker = LanguageTarget.SUBTITLE
            CycleSubtitleSize -> {
                subSize = when (subSize) {
                    "0" -> "1"
                    "1" -> "2"
                    else -> "0"
                }
                sendSubtitleStyle(subSize, subColor, subBg)
            }
            CycleSubtitleColor -> {
                subColor = if (isYellow(subColor)) "#ffffff" else "#ffff00"
                sendSubtitleStyle(subSize, subColor, subBg)
            }
            CycleSubtitleBackground -> {
                subBg = if (subBg == "black") "none" else "black"
                sendSubtitleStyle(subSize, subColor, subBg)
            }
            AskClearHistory, is AskRemoveDevice, AskRemoveOtherDevices, AskSignOutEverywhere -> {
                pendingConfirm = action
                confirmAt = 1
            }
        }
    }

    val scrolled by animateFloatAsState(maxOf(0, line - 7).toFloat(), tween(MOVE_MS, easing = Glide), label = "list")
    val step = with(LocalDensity.current) { LINE.ref.toPx() }

    fun press(word: Word): Boolean {
        val asking = pendingConfirm
        if (asking != null) {
            when (word) {
                Word.UP -> if (confirmAt > 0) confirmAt -= 1
                Word.DOWN -> if (confirmAt < 1) confirmAt += 1
                Word.OK -> if (confirmAt == 0) executeConfirmed(asking) else pendingConfirm = null
                Word.BACK, Word.LEFT -> pendingConfirm = null
                else -> Unit
            }
            return true
        }
        when {
            word == Word.BACK && right -> right = false
            word == Word.BACK -> shell.back()
            right && word == Word.LEFT -> right = false
            // On the sections, the left edge of the page, Left goes back.
            word == Word.LEFT -> shell.back()
            right && word == Word.UP -> if (line > 0) line -= 1
            right && word == Word.DOWN -> if (line < rows.lastIndex) line += 1
            right && word == Word.OK -> activateRow(rows.getOrNull(line)?.action)
            word == Word.UP -> if (sectionIndex > 0) {
                sectionIndex -= 1
                line = 0
                historyCleared = false
                refused = null
            }
            word == Word.DOWN -> if (sectionIndex < sections.lastIndex) {
                sectionIndex += 1
                line = 0
                historyCleared = false
                refused = null
            }
            (word == Word.RIGHT || word == Word.OK) && rows.isNotEmpty() -> right = true
        }
        return true
    }

    BackHandler { press(Word.BACK) }

    val menuLines = sections.map { MenuLine(words[it.key].orEmpty()) }
    val here = when (val asking = pendingConfirm) {
        null -> if (right) {
            rows.getOrNull(line)?.let { sayBoth(it.label, it.value) }.orEmpty()
        } else {
            words[section.key].orEmpty()
        }
        else -> {
            val yesWord = when (asking) {
                AskClearHistory -> words["settings.clear_history"]
                is AskRemoveDevice -> words["settings.device_remove"]
                AskRemoveOtherDevices -> words["settings.devices_sign_out_others"]
                AskSignOutEverywhere -> words["settings.sign_out_everywhere"]
                else -> null
            }
            (if (confirmAt == 0) yesWord else words["common.cancel"]).orEmpty()
        }
    }
    Box(Modifier.fillMaxSize().background(Back).remote(sayBoth(refused, here), @DontMemoize { press(it) })) {
        PageHead(words["settings.title"].orEmpty(), refused ?: words["settings.intro"].orEmpty())
        Menu(
            menuLines,
            if (right) -1 else sectionIndex,
            Modifier.offset((SUB_EDGE - MENU_WORDS).ref, FIRST_LINE.ref),
            width = 480,
            kept = sectionIndex,
        )
        Box(Modifier.offset(700.ref, FIRST_LINE.ref).size(1100.ref, (SCREEN - FIRST_LINE - 60).ref).clipToBounds()) {
            val asking = pendingConfirm
            if (asking != null) {
                val (askPrompt, yesWord) = when (asking) {
                    AskClearHistory -> words["settings.clear_history.ask"].orEmpty() to words["settings.clear_history"].orEmpty()
                    is AskRemoveDevice -> words["settings.device_remove.ask"].orEmpty() to words["settings.device_remove"].orEmpty()
                    AskRemoveOtherDevices -> words["settings.devices_sign_out_others.ask"].orEmpty() to words["settings.devices_sign_out_others"].orEmpty()
                    AskSignOutEverywhere -> words["settings.sign_out_everywhere.ask"].orEmpty() to words["settings.sign_out_everywhere"].orEmpty()
                    else -> "" to ""
                }
                Column(Modifier.padding(start = 16.ref, top = 8.ref)) {
                    Text(askPrompt, Modifier.padding(start = MENU_WORDS.ref).width(960.ref), fontSize = 32.refType, color = Color.White)
                    Spacer(Modifier.height(24.ref))
                    Menu(
                        listOf(MenuLine(yesWord), MenuLine(words["common.cancel"].orEmpty())),
                        confirmAt,
                        width = 520,
                    )
                }
            } else {
                Column(
                    Modifier
                        .wrapContentHeight(Alignment.Top, unbounded = true)
                        .graphicsLayer { translationY = -scrolled * step },
                ) {
                    rows.forEachIndexed { index, row ->
                        SettingsRowItem(row, right && index == line)
                    }
                    if (section == SettingsSection.SUBTITLES) {
                        SubtitlePreview(words, subSize, subColor, subBg)
                    }
                }
            }
        }
    }
}
