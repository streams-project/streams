package streams.tv.browse;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotSame;
import static org.junit.Assert.assertSame;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.view.View;
import androidx.test.core.app.ApplicationProvider;
import org.junit.After;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;
import streams.shared.Speaking;
import streams.tv.views.Ref;

/** The big numerals of a Top 10 row are one set of drawings, 1 to 10, whatever digits the language writes. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 34, qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public final class RankTest {
    @After
    public void latinDigits() {
        Speaking.INSTANCE.setDigits("latn");
    }

    private static Bitmap drawn(int rank, String digits) {
        return drawn(rank, digits, false);
    }

    private static Bitmap drawn(int rank, String digits, boolean rtl) {
        Speaking.INSTANCE.setDigits(digits);
        Context context = ApplicationProvider.getApplicationContext();
        Cards.Rank view = new Cards.Rank(context);
        view.show(rank);
        view.mirror(rtl);
        int wide = Ref.px(context, Cards.Rank.WIDE);
        int high = Ref.px(context, Cards.Rank.DOWN + Cards.Rank.HIGH);
        view.measure(
                View.MeasureSpec.makeMeasureSpec(wide, View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(high, View.MeasureSpec.EXACTLY));
        view.layout(0, 0, wide, high);
        Bitmap out = Bitmap.createBitmap(wide, high, Bitmap.Config.ARGB_8888);
        view.draw(new Canvas(out));
        return out;
    }

    @Test
    public void redraw_uses_the_same_fitted_outline() {
        Context context = ApplicationProvider.getApplicationContext();
        Cards.Rank view = new Cards.Rank(context);
        view.show(4);
        view.layout(0, 0, Cards.Rank.WIDE, Cards.Rank.HIGH);
        class RecordingCanvas extends Canvas {
            Path last;

            @Override
            public void drawPath(Path path, Paint paint) {
                last = path;
            }
        }
        RecordingCanvas canvas = new RecordingCanvas();
        view.onDraw(canvas);
        Path first = canvas.last;
        view.onDraw(canvas);
        assertSame(first, canvas.last);
        view.show(5);
        view.onDraw(canvas);
        assertNotSame(first, canvas.last);
    }

    @Test
    public void the_numerals_are_the_same_drawings_in_every_language() {
        assertFalse("two places are drawn alike", drawn(1, "latn").sameAs(drawn(2, "latn")));
        for (int rank = 1; rank <= 10; rank++) {
            Bitmap plain = drawn(rank, "latn");
            assertTrue(rank + " in Arabic", plain.sameAs(drawn(rank, "arab")));
            assertTrue(rank + " in Persian", plain.sameAs(drawn(rank, "arabext")));
        }
    }

    /** The drawn line, and not the dark inside of the figure. */
    private static boolean line(Bitmap on, int x, int y) {
        int at = on.getPixel(x, y);
        return Color.alpha(at) > 100 && Color.red(at) > 90;
    }

    /** The first and last column, then the first and last row, that hold any of the line. */
    private static int[] edges(Bitmap on) {
        int[] out = {on.getWidth(), -1, on.getHeight(), -1};
        for (int y = 0; y < on.getHeight(); y++) {
            for (int x = 0; x < on.getWidth(); x++) {
                if (line(on, x, y)) {
                    out[0] = Math.min(out[0], x);
                    out[1] = Math.max(out[1], x);
                    out[2] = Math.min(out[2], y);
                    out[3] = Math.max(out[3], y);
                }
            }
        }
        return out;
    }

    @Test
    public void every_figure_is_whole_as_high_as_the_measured_one_and_ends_at_its_tile() {
        for (int rank = 1; rank <= 10; rank++) {
            Bitmap plain = drawn(rank, "latn");
            int[] at = edges(plain);
            assertTrue(rank + " starts inside its box: " + at[0], at[0] > 0);
            assertEquals(rank + " ends before its tile", plain.getWidth() - Cards.Rank.GAP, at[1] + 1, 2);
            assertEquals(rank + " starts under the top of its tile", Cards.Rank.DOWN, at[2], 2);
            assertEquals(rank + " is as high as the others", Cards.Rank.HIGH, at[3] + 1 - at[2], 3);

            Bitmap rtlBitmap = drawn(rank, "latn", true);
            int[] turned = edges(rtlBitmap);
            assertEquals(rank + " starts after its tile, right to left", Cards.Rank.GAP, turned[0], 2);
            assertEquals(rank + " is as wide right to left", at[1] - at[0], turned[1] - turned[0], 2);
            // Same drawing shifted horizontally, never mirrored ("10" still reads 1 then 0).
            int shift = at[0] - turned[0];
            int sameShifted = 0;
            int sameMirrored = 0;
            int total = 0;
            for (int y = at[2]; y <= at[3]; y += 4) {
                for (int x = turned[0]; x <= turned[1]; x++) {
                    boolean rtlPx = line(rtlBitmap, x, y);
                    int shiftedX = x + shift;
                    int mirroredX = at[1] - (x - turned[0]);
                    if (shiftedX >= 0 && shiftedX < plain.getWidth()
                            && mirroredX >= 0 && mirroredX < plain.getWidth()) {
                        total++;
                        if (rtlPx == line(plain, shiftedX, y)) sameShifted++;
                        if (rtlPx == line(plain, mirroredX, y)) sameMirrored++;
                    }
                }
            }
            assertTrue(rank + " must keep its unmirrored shape right to left ("
                    + sameShifted + "/" + total + ")", sameShifted * 10 >= total * 9);
            if (rank != 8) {
                assertTrue(rank + " must not mirror right to left (shifted=" + sameShifted
                        + ", mirrored=" + sameMirrored + ")", sameShifted > sameMirrored);
            }
        }
    }

    @Test
    public void a_four_is_drawn_by_its_edge_alone() {
        Bitmap four = drawn(4, "latn");
        int y = Cards.Rank.DOWN + Cards.Rank.HIGH / 8;
        int crossed = 0;
        for (int x = 1; x < four.getWidth(); x++) {
            if (line(four, x, y) && !line(four, x - 1, y)) {
                crossed++;
            }
        }
        assertEquals("lines crossed near the top of the 4", 2, crossed);
    }
}
