package streams.tv.browse;

import static org.junit.Assert.assertSame;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.view.View;
import android.view.ViewGroup;
import android.widget.TextView;
import androidx.test.core.app.ApplicationProvider;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;
import streams.shared.Type;

/**
 * Proves that {@link Type#face(Context, int)} moves the variable font's {@code wght} axis across
 * all five declared weights rather than leaving every weight at regular or fake bold, and caches
 * one {@link Typeface} per weight.
 */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 34, qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public final class TypeWeightTest {
    private static float widthOf(Context context, int weight, String sample) {
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setTextSize(64f);
        paint.setTypeface(Type.face(context, weight));
        return paint.measureText(sample);
    }

    @Test
    public void each_declared_weight_moves_the_variable_axis_and_widens_text() {
        Context context = ApplicationProvider.getApplicationContext();
        String sample = "Northern Harbour 1234567890";
        float w400 = widthOf(context, Type.BOOK, sample);
        float w500 = widthOf(context, Type.MIDDLE, sample);
        float w600 = widthOf(context, Type.STRONG, sample);
        float w700 = widthOf(context, Type.BOLD, sample);
        float w800 = widthOf(context, Type.HEAVY, sample);

        assertTrue("500 (" + w500 + ") must be wider than 400 (" + w400 + ")", w500 > w400 + 1f);
        assertTrue("600 (" + w600 + ") must be wider than 500 (" + w500 + ")", w600 > w500 + 1f);
        assertTrue("700 (" + w700 + ") must be wider than 600 (" + w600 + ")", w700 > w600 + 1f);
        assertTrue("800 (" + w800 + ") must be wider than 700 (" + w700 + ")", w800 > w700 + 1f);
    }

    @Test
    public void face_caches_one_typeface_per_weight() {
        Context context = ApplicationProvider.getApplicationContext();
        for (int weight : new int[] {Type.BOOK, Type.MIDDLE, Type.STRONG, Type.BOLD, Type.HEAVY}) {
            assertSame("weight " + weight + " should return cached Typeface",
                    Type.face(context, weight), Type.face(context, weight));
        }
    }

    @Test
    public void hero_title_uses_heavy_weight_like_apple_tv_and_roku() {
        Context context = ApplicationProvider.getApplicationContext();
        HeroView hero = new HeroView(context, (url, w, h, done) -> () -> {});
        hero.show(new Feed.Card("movie:1", "Northern Harbour", "", "", new String[0]),
                new Feed.Story(new String[0], "Story line.", ""), -1);
        TextView titleView = findByText(hero, "Northern Harbour");
        assertTrue("hero title view must exist", titleView != null);
        assertSame("hero title must use Type.HEAVY (800)",
                Type.face(context, Type.HEAVY), titleView.getTypeface());
    }

    private static TextView findByText(View view, String expected) {
        if (view instanceof TextView && expected.contentEquals(((TextView) view).getText())) {
            return (TextView) view;
        }
        if (view instanceof ViewGroup) {
            ViewGroup group = (ViewGroup) view;
            for (int i = 0; i < group.getChildCount(); i++) {
                TextView found = findByText(group.getChildAt(i), expected);
                if (found != null) {
                    return found;
                }
            }
        }
        return null;
    }
}
