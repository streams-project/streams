package streams.phone

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import contract.v1.NavItem
import java.text.Collator
import java.util.Locale
import streams.ports.text
import streams.shared.Corner
import streams.shared.Raised
import streams.shared.says
import streams.shared.saysItsWords

/** Films or Series: which of the two holds this genre page. Nothing for one that holds both. */
internal fun pageOfGenre(genre: String?): String? = when (genre?.substringBefore('.')) {
    "film", "kids-film" -> "films"
    "series", "kids-series" -> "series"
    else -> null
}

/**
 * The genres a page offers, by name: Films its own, Series its own, any other page every one. Where a
 * name comes twice, once for films and once for series, each says which it is.
 */
internal fun genresOf(nav: List<NavItem>, page: String?, language: String): List<Pair<NavItem, String>> {
    val held = nav.filter { it.screen.text == "genre" }
        .filter { item -> page == null || pageOfGenre(item.genre).let { it == null || it == page } }
    val twice = held.groupingBy { it.label }.eachCount().filterValues { it > 1 }.keys
    val collator = Collator.getInstance(Locale.forLanguageTag(language.ifEmpty { "en" }))
    return held
        .map { item ->
            val kind = nav.firstOrNull { it.screen.text == pageOfGenre(item.genre) }?.label
            item to if (item.label in twice && kind != null) "${item.label} · $kind" else item.label
        }
        .sortedWith { a, b -> collator.compare(a.second, b.second) }
}

/**
 * The list of genres: a plate hung under the status bar, over the chips it was opened from (captures
 * 161107 and 161129, and `05-mobile-app-other-screens.md` for Home). A press beside it shuts it.
 */
@Composable
internal fun GenreList(
    genres: List<Pair<NavItem, String>>,
    chosen: String?,
    onHome: Boolean,
    close: String,
    shut: () -> Unit,
    pick: (NavItem) -> Unit,
) {
    val quiet = remember { MutableInteractionSource() }
    Box(Modifier.fillMaxSize()) {
        Box(Modifier.fillMaxSize().clickable(quiet, indication = null, onClick = shut).says(close))
        LazyColumn(
            Modifier
                .align(Alignment.TopStart)
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(start = if (onHome) PhoneTokens.GENRES_EDGE_HOME else PhoneTokens.GENRES_EDGE, top = 6.dp, bottom = 6.dp)
                .widthIn(max = PhoneTokens.GENRES_WIDTH)
                .clip(RoundedCornerShape(Corner.CARD.dp))
                .background(Raised.copy(alpha = 0.96f))
                .padding(vertical = 6.dp),
        ) {
            items(genres, key = { it.first.id }) { (item, name) ->
                Box(
                    Modifier
                        .fillMaxWidth()
                        .heightIn(min = PhoneTokens.GENRES_LINE)
                        .clickable { pick(item) }
                        .saysItsWords()
                        .padding(horizontal = PhoneTokens.GENRES_PAD),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    Text(
                        name,
                        color = Color.White,
                        fontSize = PhoneTokens.GENRES_TEXT_SIZE,
                        fontWeight = if (item.genre == chosen) FontWeight.Bold else FontWeight.Normal,
                    )
                }
            }
        }
    }
}
