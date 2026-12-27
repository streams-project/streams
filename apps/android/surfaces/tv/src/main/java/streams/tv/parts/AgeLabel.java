package streams.tv.parts;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.TextView;
import streams.shared.AgeInk;
import streams.shared.TicketPlate;
import streams.shared.Type;
import streams.tv.views.Ref;

/**
 * The maturity ticket in Views: the same {@link TicketPlate} the Compose screens draw, behind a real
 * {@link TextView}, so its label stays a node a screen reader is handed.
 */
public final class AgeLabel {
    /**
     * The size of a ticket's label beside facts of 24, and the room before it. At 20 a ticket is 34
     * high, which is what fits: a row's facts start at 728 and its story at 768
     * ({@code browse/RowsView.java}).
     */
    public static final int TYPE = 20;

    public static final int BEFORE = 20;

    private AgeLabel() {
    }

    /** A mark, saying {@code label} in the colours of its rank. */
    public static TextView of(Context context, String label, AgeInk colours) {
        TextView mark = Type.line(context, TYPE, Type.HEAVY, colours.ink);
        float em = mark.getTextSize();
        int beside = Math.round(em * TicketPlate.BESIDE);
        mark.setText(label);
        mark.setTextDirection(View.TEXT_DIRECTION_LTR);
        mark.setGravity(Gravity.CENTER);
        mark.setPadding(beside, 0, beside, 0);
        mark.setMinWidth(Math.round(em * TicketPlate.LEAST_WIDE));
        mark.setHeight(Math.round(em * TicketPlate.HIGH));
        mark.setBackground(new TicketPlate(colours.fill, em, Ref.px(context, 1)));
        return mark;
    }
}
