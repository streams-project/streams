package streams.phone

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** The second line of a card and the story of a title: words that are not the first to read. */
internal val SecondInk = Color.White.copy(alpha = 0.75f)

/** A picture for the start of a settings line that the brand has no icon for, drawn in a box of 24 with a stroke of 1.7. */
private fun lineMark(name: String, path: String): ImageVector =
    ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f).addPath(
        addPathNodes(path),
        stroke = SolidColor(Color.White),
        strokeLineWidth = 1.7f,
        strokeLineCap = StrokeCap.Round,
        strokeLineJoin = StrokeJoin.Round,
    ).build()

/** This device and the others: a phone, 13 by 21 with its line at the foot. */
internal val PhoneMark: ImageVector = lineMark(
    "phone",
    "M8.1 1.5H15.9A2.6 2.6 0 0 1 18.5 4.1V19.9A2.6 2.6 0 0 1 15.9 22.5H8.1A2.6 2.6 0 0 1 5.5 19.9V4.1A2.6 2.6 0 0 1 8.1 1.5ZM10.5 19H13.5",
)

/** The network: a mast with waves on both sides (reference: the picture of its network page). */
internal val AerialMark: ImageVector = lineMark(
    "aerial",
    "M9.98 9.56A2.02 2.02 0 1 0 14.02 9.56A2.02 2.02 0 1 0 9.98 9.56Z" +
        "M15.75 6.19A5.04 5.04 0 0 1 15.75 12.93M8.25 6.19A5.04 5.04 0 0 0 8.25 12.93" +
        "M18.24 3.94A8.4 8.4 0 0 1 18.24 15.18M5.76 3.94A8.4 8.4 0 0 0 5.76 15.18M12 11.58V22",
)
