package streams.shared

import contract.v1.Track
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class TrackLabelsTest {
    @Before
    fun resetDigits() {
        Speaking.digits = "latn"
        Speaking.code = "en"
    }

    @Test
    fun `raw sidecar language codes resolve to localized display names`() {
        assertEquals("English", formatTrackLabel("en", "en", "199b19dc", "en", "Subtitles"))
        assertEquals("Arabic", formatTrackLabel("ar", "ar", "8e1eed39", "en", "Subtitles"))
        assertEquals("French", formatTrackLabel("fr", "fr", "9dfc8397", "en", "Subtitles"))
        assertEquals("Portuguese (Brazil)", formatTrackLabel("pt-BR", "pt-br", "pt1", "en", "Subtitles"))

        // Non-English UI localizes even when server sends English label.
        assertEquals("Anglais", formatTrackLabel("en", "English", "sub-en", "fr", "Sous-titres"))
        assertEquals("العربية", formatTrackLabel("ar", "ar", "sub-ar", "ar", "الترجمة"))
        assertEquals("الإنجليزية", formatTrackLabel("en", "en", "sub-en", "ar", "الترجمة"))
    }

    @Test
    fun `internal Media3 audio identifiers and undetermined tags never leak raw ids`() {
        assertEquals("Audio", formatTrackLabel(null, null, "1:0", "en", "Audio"))
        assertEquals("Audio", formatTrackLabel("", "", "1:0", "en", "Audio"))
        assertEquals("Audio", formatTrackLabel("und", "und", "1:0", "en", "Audio"))
        assertEquals("Audio", formatTrackLabel("und", "mp4a.40.2", "0:0", "en", "Audio"))
        assertEquals("Audio", formatTrackLabel("", "audio_1", "1:0", "en", "Audio"))
        assertEquals("الصوت", formatTrackLabel("und", "", "1:0", "ar", "الصوت"))
        assertNull(normalizedTrackLanguage("und"))
        assertNull(normalizedTrackLanguage("  "))
    }

    @Test
    fun `multiple unlabeled tracks disambiguate with localized numerals while single stays clean`() {
        val single = listOf(
            Track.newBuilder().setId("1:0").setSelected(true).build(),
        )
        assertEquals(listOf("Audio"), formatTrackLabels(single, "en", "Audio"))

        val multiple = listOf(
            Track.newBuilder().setId("1:0").setSelected(true).build(),
            Track.newBuilder().setId("2:0").setSelected(false).build(),
        )
        assertEquals(listOf("Audio 1", "Audio 2"), formatTrackLabels(multiple, "en", "Audio"))

        Speaking.digits = "arab"
        assertEquals(listOf("الصوت ١", "الصوت ٢"), formatTrackLabels(multiple, "ar", "الصوت"))
    }

    @Test
    fun `meaningful human track descriptors are preserved`() {
        val commentary = formatTrackLabel("en", "Director's Commentary", "1:1", "en", "Audio")
        assertEquals("Director's Commentary", commentary)
        val sdh = formatTrackLabel("en", "English (SDH)", "sub-1", "en", "Subtitles")
        assertEquals("English (SDH)", sdh)
        assertFalse(commentary.contains("1:1"))
        assertTrue(sdh.contains("SDH"))
    }
}
