package streams.phone

import contract.v1.NavItem
import contract.v1.ScreenName
import org.junit.Assert.assertEquals
import org.junit.Test

/** The server sends the genres of films and of series in one menu, and some names come for both. */
class GenresTest {
    private fun item(screen: ScreenName, label: String, genre: String = ""): NavItem =
        NavItem.newBuilder().setId(genre.ifEmpty { label }).setScreen(screen).setLabel(label)
            .apply { if (genre.isNotEmpty()) setGenre(genre) }.build()

    private val nav = listOf(
        item(ScreenName.SCREEN_NAME_SERIES, "Series"),
        item(ScreenName.SCREEN_NAME_FILMS, "Films"),
        item(ScreenName.SCREEN_NAME_GENRE, "Classics", "film.classics"),
        item(ScreenName.SCREEN_NAME_GENRE, "Action", "film.action"),
        item(ScreenName.SCREEN_NAME_GENRE, "Action", "series.action"),
        item(ScreenName.SCREEN_NAME_GENRE, "Science & Arts", "kids.science-arts"),
    )

    private fun names(page: String?) = genresOf(nav, page, "en").map { it.second }

    @Test
    fun `films and series each list their own, and home says which of two it means`() {
        assertEquals(listOf("Action", "Classics", "Science & Arts"), names("films"))
        assertEquals(listOf("Action", "Science & Arts"), names("series"))
        assertEquals(listOf("Action · Films", "Action · Series", "Classics", "Science & Arts"), names(null))
        assertEquals("series.action", genresOf(nav, "series", "en").first().first.genre)
    }
}
