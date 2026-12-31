package streams.shared;

import android.content.Context;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.os.Build;
import android.text.TextUtils;
import android.util.SparseArray;
import android.util.TypedValue;
import android.widget.TextView;

/**
 * The brand's text, in Views.
 *
 * {@code shared/Theme.kt:48} builds the family from one variable font at five weights, and
 * {@code tv/app/Television.kt:44} hands it to every screen through {@code ProvideTextStyle}. Views
 * has no such local, so a line of text is given its typeface where it is built, and this is the one
 * place that knows which file and which weights.
 *
 * <h2>The weights are the five the brand declares</h2>
 * 400, 500, 600, 700 and 800, from {@code Theme.kt:48}. {@code Typeface.create(font, weight, false)}
 * does not move the {@code wght} variation axis of a single variable font file: a device either
 * leaves every weight at regular or synthesises a smeared bold from 600 up. Instead {@link #face}
 * applies {@code Paint.setFontVariationSettings("'wght' " + weight)} (API 26, our minSdk) on the
 * variable font resource, takes the resulting {@link Typeface}, and caches one per weight so no
 * line of text rebuilds a font.
 *
 * <h2>Why the size is sp and not pixels</h2>
 * {@code Measure.kt:15}'s {@code refType} is half an sp, and {@code tv/app/Television.kt:56} lets a
 * language ask for larger text -- Arabic letters read small beside Latin at one size. Views carries
 * that through the font scale, which only applies to sp. Note 210 records the right answer for the
 * per language multiplier as {@code createConfigurationContext} with an adjusted
 * {@code Configuration.fontScale} on the activity's base context, and names the wrong answer as
 * multiplying at every call site, of which there would be 114 on this surface. Nothing here
 * multiplies: it asks for sp and the context decides.
 */
public final class Type {
    public static final int BOOK = 400;
    public static final int MIDDLE = 500;
    public static final int STRONG = 600;
    public static final int BOLD = 700;
    public static final int HEAVY = 800;

    private static final SparseArray<Typeface> FACES = new SparseArray<>();

    private Type() {
    }

    /** The brand's face at a weight, with the variable font's {@code wght} axis applied and cached. */
    public static Typeface face(Context context, int weight) {
        synchronized (FACES) {
            Typeface cached = FACES.get(weight);
            if (cached != null) {
                return cached;
            }
        }
        Typeface font = context.getResources().getFont(R.font.inter);
        Paint paint = new Paint();
        paint.setTypeface(font);
        paint.setFontVariationSettings("'wght' " + weight);
        Typeface varied = paint.getTypeface();
        Typeface out = varied != null ? varied : font;
        synchronized (FACES) {
            Typeface existing = FACES.get(weight);
            if (existing != null) {
                return existing;
            }
            FACES.put(weight, out);
            return out;
        }
    }

    /**
     * A line of catalogue text: a title's name, a row's name, a story. Its words come from the
     * answer and are already in the viewer's language, so it holds no key -- {@link WordText} is for
     * the words of the interface, and the difference is which file the words live in.
     */
    public static TextView of(Context context, int refType, int weight, int color) {
        TextView text = new TextView(context);
        text.setTextSize(TypedValue.COMPLEX_UNIT_SP, Scale.sp(refType));
        text.setTypeface(face(context, weight));
        text.setTextColor(color);
        text.setIncludeFontPadding(false);
        return text;
    }

    /**
     * One line that ends in an ellipsis when it does not fit, which is
     * {@code maxLines = 1, overflow = TextOverflow.Ellipsis} at {@code tv/browse/Rows.kt:106-107}.
     */
    public static TextView line(Context context, int refType, int weight, int color) {
        TextView text = of(context, refType, weight, color);
        text.setMaxLines(1);
        text.setEllipsize(TextUtils.TruncateAt.END);
        return text;
    }

    /**
     * A story: up to {@code lines} lines, ellipsised, with the line height the capture gives.
     *
     * {@code lineHeight} is a measured number on this surface -- 39 against a 30 size at
     * {@code tv/browse/Rows.kt:149-150} and {@code tv/browse/HeroCard.kt:86-87} -- and Views sets it
     * in pixels rather than in sp, so it is converted here and not left to a multiplier. A line
     * height expressed as a multiple would lose the measurement, which is section 6's whole rule.
     */
    public static TextView story(Context context, int refType, int refLine, int lines, int color) {
        TextView text = of(context, refType, BOOK, color);
        text.setMaxLines(lines);
        text.setEllipsize(TextUtils.TruncateAt.END);
        int wanted = Scale.px(context, refLine);
        if (Build.VERSION.SDK_INT >= 28) {
            text.setLineHeight(wanted);
        } else {
            // `setLineHeight` arrived at API 28 and this app's minSdk is 26, so on two releases the
            // same number is reached by adding what the font does not already give. This is what
            // `setLineHeight` itself does: it measures the paint's own line and adds the remainder.
            android.graphics.Paint.FontMetricsInt metrics = text.getPaint().getFontMetricsInt();
            text.setLineSpacing(Math.max(wanted - (metrics.descent - metrics.ascent), 0), 1f);
        }
        return text;
    }
}
