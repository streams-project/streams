package streams.phone

import androidx.activity.ComponentActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.unit.LayoutDirection
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import streams.shared.Brand
import streams.shared.Speaking

/** The app's language may read the other way from the phone's own, which is all a new window knows. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "w914dp-h411dp-xhdpi")
class DirectionTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Before fun latinDigits() {
        Speaking.arabicDigits = false
        Speaking.digits = "latn"
    }

    private fun rightToLeft(content: @Composable () -> Unit) {
        compose.setContent { CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) { Brand { content() } } }
        compose.waitForIdle()
    }

    @Test fun `a window over an Arabic page reads the way the page does`() {
        var dialog: LayoutDirection? = null
        var popup: LayoutDirection? = null
        rightToLeft {
            PageDialog(onDismissRequest = {}) { dialog = LocalLayoutDirection.current }
            PagePopup { popup = LocalLayoutDirection.current }
        }
        assertEquals(LayoutDirection.Rtl, dialog)
        assertEquals(LayoutDirection.Rtl, popup)
    }
}
