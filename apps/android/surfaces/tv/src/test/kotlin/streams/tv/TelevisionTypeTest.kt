package streams.tv

import androidx.activity.ComponentActivity
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import streams.shared.Brand
import streams.shared.BrandFont

/**
 * Text no screen styles itself (the title page, Search) is spaced as Home's is: no tracking. Under
 * `Brand`'s Material theme the body style carries 0.5 sp of letter spacing, and setting only the
 * face, as Television did, kept it.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class TelevisionTypeTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private fun spacingUnder(style: TextStyle): TextUnit {
        var spacing = TextUnit.Unspecified
        compose.setContent { Brand { ProvideTextStyle(style) { spacing = LocalTextStyle.current.letterSpacing } } }
        compose.waitForIdle()
        return spacing
    }

    @Test fun television_text_has_no_added_letter_spacing() {
        assertEquals(0.sp, spacingUnder(TelevisionType))
        assertEquals(BrandFont, TelevisionType.fontFamily)
    }

    @Test fun the_face_alone_would_keep_materials_tracking() {
        // The fault this guards: the face alone leaves Material's spacing in place.
        assertNotEquals(0.sp, spacingUnder(TextStyle(fontFamily = BrandFont)))
    }
}
