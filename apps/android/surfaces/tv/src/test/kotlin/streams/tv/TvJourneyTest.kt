package streams.tv

import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.KeyEvent
import android.view.View
import androidx.activity.ComponentActivity
import java.io.FileOutputStream
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onRoot
import contract.Address
import contract.v1.Episode
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Profile
import contract.v1.RouteTarget
import contract.v1.ScreenName
import contract.v1.Season
import contract.v1.SeasonSummary
import contract.v1.Target
import contract.v1.TitleDetail
import contract.v1.Track
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import streams.ports.ActionPause
import streams.ports.ActionStop
import streams.ports.Seen
import streams.ports.titleKey
import streams.shared.Speaking
import streams.tv.views.RemoteHost

/**
 * End-to-end TV remote / D-pad / gamepad user journeys across Browse, ProfileMenu, Settings,
 * TitlePage -> Episodes -> Watch -> Back focus restoration, and Watch controls.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class TvJourneyTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.digits = "latn"
        Speaking.code = "en"
    }

    private val book: Map<String, String> by lazy {
        readWords(File(repoRoot(), "strings/en.json"))
    }

    private fun press(code: Int) {
        compose.activity.window.decorView.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        compose.waitForIdle()
    }

    private fun up() = press(KeyEvent.KEYCODE_DPAD_UP)
    private fun down() = press(KeyEvent.KEYCODE_DPAD_DOWN)
    private fun left() = press(KeyEvent.KEYCODE_DPAD_LEFT)
    private fun right() = press(KeyEvent.KEYCODE_DPAD_RIGHT)
    private fun ok() = press(KeyEvent.KEYCODE_DPAD_CENTER)
    private fun back() = press(KeyEvent.KEYCODE_BACK)

    private fun heard(): List<HeardScreen> = HeardScreen.under(compose.onRoot().fetchSemanticsNode())

    @Test
    fun `remote host restores focusableInTouchMode when returning from an overlay`() {
        val host = RemoteHost(compose.activity)
        assertTrue(host.isFocusable)
        assertTrue(host.isFocusableInTouchMode)
        host.setLive(false)
        assertFalse(host.isFocusable)
        host.setLive(true)
        assertTrue(host.isFocusable)
        assertTrue("setLive(true) must restore focusableInTouchMode", host.isFocusableInTouchMode)
    }

    @Test
    fun `profile menu reaches settings directly and announces focused item`() {
        val adult = Profile.newBuilder().setId("p1").setName("Ibrahim").setKids(false).setHasPin(false).setMain(true).build()
        val seen = Seen(
            words = book,
            server = "http://box",
            active = adult.id,
            profiles = listOf(adult),
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_HOME).setScreen(ScreenName.SCREEN_NAME_HOME).build(),
        )
        val shell = Watching(seen)
        var closed = false
        compose.setContent { ProfileMenu(shell, seen, adult) { closed = true } }
        compose.waitForIdle()

        // First item is Switch Profiles; Down reaches Settings directly.
        down()
        val focusedWord = heard().firstOrNull { it.focusable }?.label.orEmpty()
        assertEquals(book["menu.settings"], focusedWord)

        // Controller Button A also activates Settings.
        press(KeyEvent.KEYCODE_BUTTON_A)
        assertTrue("choosing Settings closes the menu overlay", closed)
        assertEquals(listOf(Address.SETTINGS), shell.went)
    }

    @Test
    fun `settings announces focused row, remembers focus across remount, and steps back cleanly`() {
        val pages = HashMap<String, Any>()
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            active = "p1",
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_SETTINGS).build(),
        )
        val shell = Watching(seen)
        val mounted = mutableStateOf(true)
        compose.setContent {
            CompositionLocalProvider(LocalPages provides pages) {
                if (mounted.value) Settings(shell, seen)
            }
        }
        compose.waitForIdle()

        // Down twice to Subtitles section, Right into right-hand rows, Down to Text color.
        down()
        down()
        right()
        down()
        val liveLabel = heard().firstOrNull { it.focusable }?.label.orEmpty()
        assertTrue("Settings live region should announce Text color, got: $liveLabel",
            liveLabel.contains(book.getValue("settings.subtitle_color")))

        // Unmount and remount with the same LocalPages map (round-trip navigation).
        compose.runOnIdle { mounted.value = false }
        compose.waitForIdle()
        compose.runOnIdle { mounted.value = true }
        compose.waitForIdle()

        val restoredLabel = heard().firstOrNull { it.focusable }?.label.orEmpty()
        assertTrue("Settings should restore section and row after remount, got: $restoredLabel",
            restoredLabel.contains(book.getValue("settings.subtitle_color")))

        // First Back returns from rows to section rail; second Back leaves Settings.
        press(KeyEvent.KEYCODE_BUTTON_B)
        assertEquals(emptyList<String>(), shell.went)
        back()
        assertEquals(listOf("back"), shell.went)
    }

    @Test
    fun `title episodes focus restores after watching and back returns to title menu`() {
        val key = requireNotNull(titleKey("tv:9"))
        val detail = TitleDetail.newBuilder()
            .setName("Signal")
            .setTitle(key)
            .addSeasons(SeasonSummary.newBuilder().setEpisodeCount(4).setNumber(1))
            .addSeasons(SeasonSummary.newBuilder().setEpisodeCount(4).setNumber(2))
            .build()
        val pages = HashMap<String, Any>()
        val titleSeen = Seen(
            words = book,
            server = "http://box",
            active = "p1",
            detail = detail,
            route = RouteTarget.newBuilder().setTarget(Target.TARGET_TITLE).setTitle(key).build(),
        )
        val shell = Watching(titleSeen)
        val onTitle = mutableStateOf(true)
        compose.setContent {
            CompositionLocalProvider(LocalPages provides pages) {
                if (onTitle.value) TitlePage(shell, titleSeen)
            }
        }
        compose.waitForIdle()

        // Open Episodes & More (second menu row under Play).
        down()
        ok()
        val s1Body = Season.newBuilder()
            .setNumber(1)
            .addAllEpisodes((1..4).map { Episode.newBuilder().setName("S1E$it").setNumber(it).build() })
            .build().toByteArray()
        compose.runOnIdle { shell.answer(200, s1Body) }
        compose.waitForIdle()

        // Switch to Season 2 and move to Episode 3, then launch Watch.
        left()
        down()
        ok()
        val s2Body = Season.newBuilder()
            .setNumber(2)
            .addAllEpisodes((1..4).map { Episode.newBuilder().setName("S2E$it").setNumber(it).build() })
            .build().toByteArray()
        compose.runOnIdle { shell.answer(200, s2Body) }
        compose.waitForIdle()

        down()
        down()
        ok()
        assertEquals(listOf("/watch/tv/9/2/3"), shell.went)

        // Unmount TitlePage (as Television does when Target.WATCH mounts) and return.
        compose.runOnIdle { onTitle.value = false }
        compose.waitForIdle()
        compose.runOnIdle { onTitle.value = true }
        compose.waitForIdle()
        compose.runOnIdle { shell.answer(200, s2Body) }
        compose.waitForIdle()

        val selected = heard().filter { it.selected == true }.map { it.label }
        assertTrue("returning from Watch should restore focus on S2E3, got: $selected",
            selected.any { it.contains("S2E3") })

        // Back closes Episodes subpage back to Title summary with Episodes & More still focused.
        back()
        val summarySelected = heard().filter { it.selected == true }.map { it.label }
        assertTrue("Back from Episodes returns to Title summary on Episodes & More, got: $summarySelected",
            summarySelected.any { it.contains(book.getValue("title.episodes_more")) })
    }

    @Test
    fun `watch Back from top dismisses controls first and second Back exits`() {
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PLAYING).setTitle(requireNotNull(titleKey("movie:12"))).build(),
            positionMs = 41_000,
            lengthMs = 634_000,
        )
        val shell = Watching(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent { Watch(shell, seen) }
        compose.waitForIdle()

        // Up moves from BAR to TOP (Control.BACK); Back dismisses controls while playing.
        up()
        back()
        assertEquals("Back from TOP while playing should dismiss controls without leaving", emptyList<String>(), shell.went)

        // Second Back leaves the player cleanly.
        back()
        assertEquals(listOf(ActionStop), shell.acted)
        assertEquals(listOf("back"), shell.went)
    }

    @Test
    fun `watch top back icon stops and exits on OK`() {
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PLAYING).setTitle(requireNotNull(titleKey("movie:12"))).build(),
            positionMs = 41_000,
            lengthMs = 634_000,
        )
        val shell = Watching(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent { Watch(shell, seen) }
        compose.waitForIdle()

        up()
        ok()
        assertEquals(listOf(ActionStop), shell.acted)
        assertEquals(listOf("back"), shell.went)
    }

    @Test
    fun `watch handles hardware media keys and empty audio track panel without trapping focus`() {
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PLAYING).setTitle(requireNotNull(titleKey("movie:12"))).build(),
            positionMs = 30_000,
            lengthMs = 600_000,
            audio = emptyList(),
            text = listOf(
                Track.newBuilder().setId("t1").setLabel("English").setLang("en").setSelected(false).build(),
                Track.newBuilder().setId("t2").setLabel("French").setLang("fr").setSelected(false).build(),
            ),
        )
        val shell = Watching(seen)
        compose.mainClock.autoAdvance = false
        compose.setContent { Watch(shell, seen) }
        compose.waitForIdle()

        // Media play/pause pauses playback directly.
        press(KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE)
        assertEquals(listOf(ActionPause), shell.acted)

        // Media fast-forward seeks forward after settle delay.
        press(KeyEvent.KEYCODE_MEDIA_FAST_FORWARD)
        compose.mainClock.advanceTimeBy(400)
        compose.waitForIdle()
        assertTrue("expected forward seek, got ${shell.acted}",
            shell.acted.any { it.hasSeek() && it.seek.toMs == 40_000L })

        // TrackPanel with empty audio opens directly on subtitles and never traps on LEFT.
        val panel = TrackPanelState()
        panel.show(seen)
        assertEquals("empty audio must open on subtitles column", 1, panel.column)
        panel.press(streams.tv.Word.LEFT, shell, seen, emptyList()) { }
        assertEquals("LEFT must not trap focus on empty audio column", 1, panel.column)
        var picked: Track? = null
        panel.press(streams.tv.Word.DOWN, shell, seen, emptyList()) { picked = it }
        panel.press(streams.tv.Word.OK, shell, seen, emptyList()) { picked = it }
        assertEquals("t1", picked?.id)
    }

    @Test
    fun `watch failed playback exposes actionable back pill and exits on OK`() {
        val failedSeen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_FAILED).setTitle(requireNotNull(titleKey("movie:12"))).build(),
        )
        val failedShell = Watching(failedSeen)
        compose.setContent { Watch(failedShell, failedSeen) }
        compose.waitForIdle()
        assertTrue("failed state must expose player.back control",
            heard().any { it.label == book["player.back"] })
        ok()
        assertEquals(listOf(ActionStop), failedShell.acted)
        assertEquals(listOf("back"), failedShell.went)
    }

    @Test
    @Config(sdk = [34], qualifiers = "w960dp-h540dp-xhdpi")
    fun `tv 1080p watch controls and settings render cleanly for visual inspection`() {
        val dir = File(repoRoot(), ".notes/streams-client-readiness/screenshots").apply { mkdirs() }
        val key = requireNotNull(titleKey("movie:12"))
        val seen = Seen(
            words = book,
            language = "en",
            server = "http://box",
            active = "p1",
            play = PlayView.newBuilder().setState(PlayState.PLAY_STATE_PAUSED).setTitle(key).build(),
            detail = TitleDetail.newBuilder().setName("Signal at Breakwater").setTitle(key).build(),
            positionMs = 1_240_000,
            lengthMs = 5_400_000,
            audio = listOf(Track.newBuilder().setId("a1").setLabel("English").setLang("en").setSelected(true).build()),
            text = listOf(Track.newBuilder().setId("t1").setLabel("English").setLang("en").setSelected(true).build()),
        )
        val showSettings = mutableStateOf(false)
        compose.setContent {
            streams.shared.Brand {
                if (showSettings.value) Settings(Watching(seen), seen) else Watch(Watching(seen), seen)
            }
        }
        compose.waitForIdle()
        compose.runOnIdle {
            val view: View = compose.activity.window.decorView.rootView
            val bmp = Bitmap.createBitmap(view.width.coerceAtLeast(1), view.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bmp))
            FileOutputStream(File(dir, "tv-watch-1920x1080.png")).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bmp.recycle()
        }
        compose.runOnIdle { showSettings.value = true }
        compose.waitForIdle()
        down()
        down()
        right()
        compose.runOnIdle {
            val view: View = compose.activity.window.decorView.rootView
            val bmp = Bitmap.createBitmap(view.width.coerceAtLeast(1), view.height.coerceAtLeast(1), Bitmap.Config.ARGB_8888)
            view.draw(Canvas(bmp))
            FileOutputStream(File(dir, "tv-settings-1920x1080.png")).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bmp.recycle()
        }
    }
}
