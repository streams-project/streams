package streams.shared

import contract.v1.AgeMark
import contract.v1.AgeTone
import java.io.File
import kotlin.math.pow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The maturity ticket's colours and ranks. The drawing itself is `AgeTicketTest` in the phone's module. */
class AgeInkTest {
    /** Relative luminance, WCAG 2.2. Integer reads only: `android.graphics.Color` answers 0 on this JVM. */
    private fun luminance(argb: Int): Double {
        fun part(shift: Int): Double {
            val share = (argb shr shift and 0xFF) / 255.0
            return if (share <= 0.04045) share / 12.92 else ((share + 0.055) / 1.055).pow(2.4)
        }
        return 0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0)
    }

    private fun contrast(one: Int, other: Int): Double {
        val (a, b) = luminance(one) to luminance(other)
        return (maxOf(a, b) + 0.05) / (minOf(a, b) + 0.05)
    }

    @Test
    fun theContrastFormulaIsWcags() {
        assertEquals(21.0, contrast(0xFF000000.toInt(), 0xFFFFFFFF.toInt()), 0.001)
        assertEquals(4.48, contrast(0xFF777777.toInt(), 0xFFFFFFFF.toInt()), 0.01)
        assertEquals(1.0, contrast(0xFFDC1420.toInt(), 0xFFDC1420.toInt()), 0.001)
    }

    @Test
    fun everyPairReadsAtAa() {
        assertEquals(8, AgeInk.entries.size)
        assertEquals("two ranks paint alike", 8, AgeInk.entries.map { it.fill }.toSet().size)
        AgeInk.entries.forEach {
            val measured = contrast(it.fill, it.ink)
            assertTrue("$it reads at $measured", measured >= 4.5)
        }
    }

    /** One look across the two apps: the web's style sheet carries the same eight pairs. */
    @Test
    fun theWebPaintsTheSameEightPairs() {
        val css = repo("apps/web/style.css").readText().replace(Regex("/\\*.*?\\*/", RegexOption.DOT_MATCHES_ALL), " ")
        AgeInk.entries.forEach {
            fun hex(argb: Int) = "#%06x".format(argb and 0xFFFFFF)
            val name = it.name.lowercase().replace('_', '-')
            val rule = ".age-$name { --age-bg: ${hex(it.fill)}; --age-fg: ${hex(it.ink)}; }"
            assertTrue("apps/web/style.css has no $rule", css.contains(rule))
        }
    }

    /** And the same shape, which both write as shares of the type size. */
    @Test
    fun theWebCutsTheSameTicket() {
        val rule = repo("apps/web/style.css").readText().substringAfter(".age-ticket {").substringBefore("}")
        fun number(pattern: String) = Regex(pattern).find(rule)?.groupValues?.get(1)?.toFloat() ?: error("no $pattern in $rule")
        assertEquals(TicketPlate.HIGH, number("\\bheight: ([\\d.]+)em"), 0f)
        assertEquals(TicketPlate.LEAST_WIDE, number("min-width: ([\\d.]+)em"), 0f)
        assertEquals(TicketPlate.BESIDE, number("padding: 0 ([\\d.]+)em"), 0f)
        assertEquals(TicketPlate.NOTCH, number("--notch: min\\(([\\d.]+)em"), 0f)
        assertEquals(TicketPlate.CORNER, number("border-radius: ([\\d.]+)px"), 0f)
    }

    @Test
    fun everyPublishedLabelHasItsRank() {
        mapOf(
            AgeInk.GREEN to listOf("U", "G", "TV-Y", "TV-G", "All"),
            AgeInk.YELLOW to listOf("PG", "TV-PG", "TV-Y7", "TV-Y7-FV", "8+"),
            AgeInk.ORANGE to listOf("12", "12A", "PG-13", "TV-14", "12+"),
            AgeInk.PINK to listOf("15", "15+"),
            AgeInk.RED to listOf("18", "R", "TV-MA", "18+", "16+"),
            AgeInk.DARK_RED to listOf("NC-17"),
            AgeInk.BLUE to listOf("R18"),
            AgeInk.GREY to listOf("NR"),
        ).forEach { (rank, labels) -> labels.forEach { assertEquals(it, rank, AgeInk.ofLabel(it)) } }
        assertEquals(AgeInk.RED, AgeInk.ofLabel(" tv-ma "))
    }

    /** A word that only looks like a certificate is not rated. It is never the nearest one. */
    @Test
    fun aLabelNobodyPublishedIsNotRated() {
        listOf("", " ", "X", "Unrated", "17", "1", "R 18", "PG13", "TV", "FSK 16")
            .forEach { assertEquals("'$it'", AgeInk.GREY, AgeInk.ofLabel(it)) }
    }

    /** The server's tone stands, even where the same label would rank otherwise on its own. */
    @Test
    fun theServersToneIsNeverWorkedOutAgain() {
        fun mark(label: String, tone: AgeTone) = AgeMark.newBuilder().setLabel(label).setTone(tone).build()
        // Israel's 16+ is the fourth band there (`server-rules/src/age.rs`).
        assertEquals(AgeInk.PINK, AgeInk.of(mark("16+", AgeTone.AGE_TONE_PINK)))
        assertEquals(AgeInk.PINK, AgeInk.of(mark("FSK 16", AgeTone.AGE_TONE_PINK)))
        assertEquals(AgeInk.GREY, AgeInk.of(mark("18", AgeTone.AGE_TONE_GREY)))
        // Every tone the contract names has a colour of its own.
        val named = AgeTone.entries.filter { it != AgeTone.UNRECOGNIZED && it != AgeTone.AGE_TONE_UNSPECIFIED }
        assertEquals(8, named.size)
        assertEquals(8, named.map { AgeInk.of(mark("?", it)) }.toSet().size)
        // Only a tone this build cannot read falls back on the label.
        val newer = AgeMark.newBuilder().setLabel("PG-13").setToneValue(99).build()
        assertEquals(AgeInk.ORANGE, AgeInk.of(newer))
        assertEquals(AgeInk.GREY, AgeInk.of(AgeMark.newBuilder().setLabel("FSK 16").setToneValue(99).build()))
    }

    private fun repo(path: String): File =
        generateSequence(File("").absoluteFile) { it.parentFile }.map { File(it, path) }.firstOrNull { it.isFile }
            ?: error("no $path above here")
}
