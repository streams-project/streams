package streams.tv

import contract.v1.TitleDetail
import contract.v1.TitleKind
import streams.shared.fill

/**
 * The lines under a title's story that name who is in it and who made it, as the reference's title
 * page carries them (`Cast:` and `Creators:` under the synopsis, frame t0247.53 of the TV walkthrough).
 *
 * Words from `strings/`: `title.starring`, then `title.created_by` for a series or `title.directed_by`
 * for a film (`made_by` is "a film's directors, or the creators of a series", screen.proto). A list
 * the server leaves empty draws no line, and a run without the words draws none either: a bare list
 * of names with no label would say nothing about who they are.
 *
 * Names are joined with a comma, the Arabic comma in a right to left language.
 */
fun credits(detail: TitleDetail, words: Map<String, String>, rtl: Boolean): List<String> = buildList {
    val comma = if (rtl) "\u060C " else ", "
    fun line(key: String, names: List<String>) {
        val said = words[key].orEmpty()
        val shown = names.map { it.trim() }.filter { it.isNotEmpty() }
        if (said.isNotEmpty() && shown.isNotEmpty()) add(said.fill("names", shown.joinToString(comma)))
    }
    line("title.starring", detail.castList)
    line(if (detail.title.kind == TitleKind.TITLE_KIND_TV) "title.created_by" else "title.directed_by", detail.madeByList)
}
