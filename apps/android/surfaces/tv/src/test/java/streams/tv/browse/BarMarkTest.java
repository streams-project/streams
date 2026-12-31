package streams.tv.browse;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.view.View;
import android.widget.ImageView;
import androidx.test.core.app.ApplicationProvider;
import java.util.Collections;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;
import streams.tv.views.Ref;
import streams.tv.views.Round;

/**
 * Proves that {@link BarView} draws the bundled brand mark at the far end of the bar without
 * depending on a network download or a server URL, and marks it decorative for screen readers.
 */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 34, qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public final class BarMarkTest {
    private static final Art.Source NEVER_DOWNLOADS = new Art.Source() {
        @Override
        public Art.Stop fetch(String url, int wide, int high, Art.Done done) {
            done.painted(null);
            return () -> {};
        }
    };

    @Test
    public void bar_draws_bundled_brand_mark_without_server_or_network() {
        Context ctx = ApplicationProvider.getApplicationContext();
        int w = Ref.px(ctx, Ref.W);
        int h = Ref.px(ctx, BarView.BAR_MID + BarView.BAR_HIGH);
        BarView bar = new BarView(ctx, NEVER_DOWNLOADS);
        Feed feed = new Feed(
                Collections.singletonList(new Feed.Tab("Home", "home")),
                0,
                new Feed.Who("Ibrahim", "", false),
                "",
                Collections.emptyList(),
                null,
                "",
                0);
        bar.show(feed, -1);

        bar.measure(
                View.MeasureSpec.makeMeasureSpec(w, View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(h, View.MeasureSpec.EXACTLY));
        bar.layout(0, 0, w, h);

        Bitmap out = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
        out.eraseColor(Color.BLACK);
        bar.draw(new Canvas(out));

        int markLeft = Ref.px(ctx, Ref.W - Round.PAGE_EDGE - BarView.BAR_HIGH);
        int markTop = Ref.px(ctx, BarView.BAR_MID - BarView.BAR_HIGH / 2);
        int markSize = Ref.px(ctx, BarView.BAR_HIGH);
        int lit = 0;
        for (int y = markTop; y < markTop + markSize; y++) {
            for (int x = markLeft; x < markLeft + markSize; x++) {
                int px = out.getPixel(x, y);
                if (Color.red(px) + Color.green(px) + Color.blue(px) > 60) {
                    lit++;
                }
            }
        }
        assertTrue("bundled brand mark must paint visible pixels at the far end of BarView (lit=" + lit + ")",
                lit > 80);

        View last = bar.getChildAt(bar.getChildCount() - 1);
        assertTrue("far-end brand mark should be a bundled ImageView", last instanceof ImageView);
        assertEquals("brand mark must remain decorative",
                View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS, last.getImportantForAccessibility());
    }
}
