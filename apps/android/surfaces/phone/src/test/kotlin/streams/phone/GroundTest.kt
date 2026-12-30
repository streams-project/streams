package streams.phone

import androidx.compose.ui.graphics.toArgb
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import streams.shared.Back
import streams.shared.PhoneBack

/**
 * The phone and the tablet stand on black, as the reference's phone app does: 51 of its 110 captured
 * screens have #000000 as their commonest colour. The site, the computers and the televisions keep
 * the other ground, so a phone screen that takes it draws a grey page among black ones.
 */
class GroundTest {
    private val main = File(repoRoot(), "apps/android/surfaces/phone/src/main/kotlin")

    @Test
    fun `the phone's ground is the black of brand json and the televisions keep theirs`() {
        val colours = groovy.json.JsonSlurper().parse(File(repoRoot(), "brand.json")).let { (it as Map<*, *>)["colors"] as Map<*, *> }
        fun role(name: String) = "#%06x".format((if (name == "background_phone") PhoneBack else Back).toArgb() and 0xFFFFFF)
        assertEquals("#000000", colours["background_phone"])
        assertEquals(colours["background_phone"], role("background_phone"))
        assertEquals(colours["background"], role("background"))
    }

    @Test
    fun `no phone screen draws on the other ground`() {
        val files = main.walkTopDown().filter { it.extension == "kt" }.toList()
        val took = files.filter { Regex("""streams\.shared\.(Back|\*)\s*$|Colour\.BACKGROUND\b""", RegexOption.MULTILINE).containsMatchIn(it.readText()) }
        assertEquals(emptyList<String>(), took.map { it.toRelativeString(main) })
        val black = files.count { "import streams.shared.PhoneBack as Back" in it.readText() }
        assertTrue("the scan found the ground in $black files: it has stopped reading them", black >= 15)
    }
}
