package streams.phone

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import contract.v1.TitleDetail
import streams.ports.text
import streams.phone.PhoneTokens
import streams.shared.AgeInk
import streams.shared.AgeTicket
import streams.shared.Corner
import streams.shared.Muted
import streams.shared.SheetPlate
import streams.shared.says

/**
 * The rest of what is known about a title: its cast, who made it, its age mark and its kinds, in
 * centred lists under bold headings. Measured on the reference phone: rows 39 apart, a heading 57
 * under the list before it and 48 over its own, headings 20 bold, names 17, a cross in a 28 circle.
 */
@Composable
internal fun TitleMore(data: TitleDetail, words: Map<String, String>, close: () -> Unit) {
    Dialog(onDismissRequest = close, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Column(Modifier.fillMaxSize().background(SheetPlate).statusBarsPadding()) {
            Box(Modifier.fillMaxWidth().heightIn(min = 56.dp)) {
                Text(
                    text = data.name,
                    color = Color.White,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.align(Alignment.Center).padding(horizontal = 48.dp).semantics { heading() },
                )
                Box(
                    Modifier
                        .align(Alignment.CenterEnd)
                        .padding(end = 10.dp)
                        .size(48.dp)
                        .clickable(onClick = close)
                        .says(words["say.close"].orEmpty()),
                    contentAlignment = Alignment.Center,
                ) {
                    Box(
                        Modifier.size(28.dp).clip(RoundedCornerShape(Corner.BUTTON.dp)).background(Color.White.copy(alpha = 0.2f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        Canvas(Modifier.size(14.dp)) {
                            val stroke = 2.dp.toPx()
                            drawLine(Color.White, Offset.Zero, Offset(size.width, size.height), stroke, StrokeCap.Round)
                            drawLine(Color.White, Offset(0f, size.height), Offset(size.width, 0f), stroke, StrokeCap.Round)
                        }
                    }
                }
            }
            Column(
                Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .navigationBarsPadding()
                    .padding(start = 24.dp, end = 24.dp, bottom = 56.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                val series = data.title.text.startsWith("tv:")
                Names(words["title.cast"], data.castList.orEmpty())
                Names(words[if (series) "title.creator" else "title.director"], data.madeByList.orEmpty())
                data.takeIf { it.hasAge() }?.age?.let { mark ->
                    Heading(words["title.age_rating"])
                    MoreRow { AgeTicket(mark.label, AgeInk.of(mark), 15.sp) }
                }
                Names(words["title.genres"], data.genresList.orEmpty())
            }
        }
    }
}

@Composable
private fun MoreRow(inside: @Composable () -> Unit) {
    Box(Modifier.heightIn(min = 39.dp), contentAlignment = Alignment.Center) { inside() }
}

@Composable
private fun Heading(says: String?) {
    Box(Modifier.padding(top = 18.dp, bottom = 9.dp)) {
        MoreRow {
            Text(
                text = says.orEmpty(),
                color = Color.White,
                fontSize = 20.sp,
                fontWeight = FontWeight.Bold,
                textAlign = TextAlign.Center,
                modifier = Modifier.semantics { heading() },
            )
        }
    }
}

@Composable
private fun Names(heading: String?, all: List<String>) {
    if (all.isEmpty()) return
    Heading(heading)
    all.forEach { MoreRow { Text(it, color = Muted, fontSize = 17.sp, textAlign = TextAlign.Center) } }
}

/**
 * Who is in it and who made it, under the synopsis. The first line opens [TitleMore]; a title with
 * no cast sent says its kinds there instead, so the way in is never lost.
 */
@Composable
internal fun Credits(data: TitleDetail, words: Map<String, String>, open: () -> Unit) {
    val cast = data.castList.orEmpty().take(3).joinToString(", ")
    val first = if (cast.isEmpty()) {
        AnnotatedString(data.genresList.orEmpty().take(3).joinToString(", "))
    } else {
        credit(words["title.starring"].orEmpty(), cast)
    }
    if (first.isNotEmpty()) {
        val moreLabel = words["common.more"].orEmpty().replace(' ', '\u00A0')
        Text(
            text = buildAnnotatedString {
                append(first)
                append(" ")
                withStyle(SpanStyle(color = Color.White, fontWeight = FontWeight.Medium)) { append(moreLabel) }
            },
            color = Muted,
            fontSize = PhoneTokens.TITLE_CREDITS_SIZE,
            lineHeight = PhoneTokens.TITLE_CREDITS_LINE,
            modifier = Modifier
                .padding(top = PhoneTokens.TITLE_CREDITS_TOP)
                .fillMaxWidth()
                .clickable(onClick = open)
                .says(first.text, words["say.show_more"].orEmpty()),
        )
    }
    val makers = data.madeByList.orEmpty().joinToString(", ")
    if (makers.isNotEmpty()) {
        val series = data.title.text.startsWith("tv:")
        Text(
            text = credit(words[if (series) "title.created_by" else "title.directed_by"].orEmpty(), makers),
            color = Muted,
            fontSize = PhoneTokens.TITLE_CREDITS_SIZE,
            lineHeight = PhoneTokens.TITLE_CREDITS_LINE,
            modifier = Modifier.padding(top = PhoneTokens.TITLE_MADE_BY_TOP).fillMaxWidth(),
        )
    }
}

/** A credit's line, "Starring: {names}", with everything but the names bold. */
private fun credit(line: String, names: String): AnnotatedString = buildAnnotatedString {
    val bold = SpanStyle(fontWeight = FontWeight.Bold)
    withStyle(bold) { append(line.substringBefore("{names}")) }
    append("\u2068$names\u2069")
    withStyle(bold) { append(line.substringAfter("{names}", "")) }
}
