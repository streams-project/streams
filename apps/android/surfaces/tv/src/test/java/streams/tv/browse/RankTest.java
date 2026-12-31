package streams.tv.browse;

import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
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
        Speaking.INSTANCE.setDigits(digits);
        Context context = ApplicationProvider.getApplicationContext();
        Cards.Rank view = new Cards.Rank(context);
        view.show(rank);
        int wide = Ref.px(context, Cards.Rank.WIDE);
        int high = Ref.px(context, Cards.Rank.HIGH);
        view.measure(
                View.MeasureSpec.makeMeasureSpec(wide, View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(high, View.MeasureSpec.EXACTLY));
        view.layout(0, 0, wide, high);
        Bitmap out = Bitmap.createBitmap(wide, high, Bitmap.Config.ARGB_8888);
        view.draw(new Canvas(out));
        return out;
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
}
