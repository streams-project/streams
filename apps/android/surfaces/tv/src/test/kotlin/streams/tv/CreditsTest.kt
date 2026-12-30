package streams.tv

import contract.v1.TitleDetail
import contract.v1.TitleKey
import contract.v1.TitleKind
import org.junit.Assert.assertEquals
import org.junit.Test

/** Who is in a title and who made it, under its story (`Credits.kt`). */
class CreditsTest {
    private val words = mapOf(
        "title.starring" to "Starring: {names}",
        "title.directed_by" to "Directed by: {names}",
        "title.created_by" to "Created by: {names}",
    )

    private fun detail(kind: TitleKind, cast: List<String>, madeBy: List<String>): TitleDetail =
        TitleDetail.newBuilder()
            .setTitle(TitleKey.newBuilder().setKind(kind).setId(7))
            .addAllCast(cast)
            .addAllMadeBy(madeBy)
            .build()

    @Test fun a_film_names_its_cast_and_its_directors() {
        assertEquals(
            listOf("Starring: \u2068Ana Ruiz, Tom Hale\u2069", "Directed by: \u2068Jon Vale\u2069"),
            credits(detail(TitleKind.TITLE_KIND_MOVIE, listOf("Ana Ruiz", "Tom Hale"), listOf("Jon Vale")), words, rtl = false),
        )
    }

    @Test fun a_series_names_its_creators() {
        assertEquals(
            listOf("Created by: \u2068Jon Vale\u2069"),
            credits(detail(TitleKind.TITLE_KIND_TV, emptyList(), listOf("Jon Vale")), words, rtl = false),
        )
    }

    @Test fun right_to_left_names_are_joined_with_the_arabic_comma() {
        assertEquals(
            listOf("Starring: \u2068A\u060C B\u2069"),
            credits(detail(TitleKind.TITLE_KIND_MOVIE, listOf("A", "B"), emptyList()), words, rtl = true),
        )
    }

    @Test fun nothing_sent_or_no_words_draws_no_line() {
        assertEquals(emptyList<String>(), credits(detail(TitleKind.TITLE_KIND_MOVIE, emptyList(), emptyList()), words, rtl = false))
        assertEquals(emptyList<String>(), credits(detail(TitleKind.TITLE_KIND_MOVIE, listOf("A"), listOf("B")), emptyMap(), rtl = false))
    }
}
