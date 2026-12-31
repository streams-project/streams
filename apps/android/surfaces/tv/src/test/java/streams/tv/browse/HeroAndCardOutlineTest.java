package streams.tv.browse;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNotEquals;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Outline;
import android.graphics.Rect;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.TextView;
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
 * Proves that HeroView draws its light outline on top of its artwork (never buried in the
 * background), and that HeroView and row cards clip children to their rounded outlines.
 */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 34, qualifiers = "w960dp-h540dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public final class HeroAndCardOutlineTest {
    private static Art.Source solidSource(int color) {
        Bitmap bmp = Bitmap.createBitmap(64, 64, Bitmap.Config.ARGB_8888);
        bmp.eraseColor(color);
        return new Art.Source() {
            @Override
            public Art.Stop fetch(String url, int width, int height, Art.Done done) {
                done.painted(bmp);
                return () -> {};
            }
        };
    }

    private static Bitmap render(View view, int w, int h) {
        view.measure(
                View.MeasureSpec.makeMeasureSpec(w, View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(h, View.MeasureSpec.EXACTLY));
        view.layout(0, 0, w, h);
        Bitmap out = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
        out.eraseColor(Color.MAGENTA);
        view.draw(new Canvas(out));
        return out;
    }

    @Test
    public void heroOutlineSitsAboveArtworkAndClipsRoundedCorners() {
        Context ctx = ApplicationProvider.getApplicationContext();
        int w = Ref.px(ctx, Ref.W - 2 * Round.PAGE_EDGE);
        int h = Ref.px(ctx, HeroView.HIGH);
        HeroView hero = new HeroView(ctx, solidSource(Color.BLACK));
        Feed.Card lead = new Feed.Card("tv:1", "Lantern Hill", "", "http://art/hero.png",
                new String[] {"New", "#4"});
        Feed.Story story = new Feed.Story(new String[] {"Drama", "2025", "3 Seasons"},
                "An archival crew uncovers a forgotten broadcast.", "");
        hero.show(lead, story, 0);

        Bitmap drawn = render(hero, w, h);
        assertTrue("hero must clip children to its rounded outline", hero.getClipToOutline());
        Outline outline = new Outline();
        hero.getOutlineProvider().getOutline(hero, outline);
        Rect rect = new Rect();
        assertTrue(outline.getRect(rect));
        assertEquals(Ref.px(ctx, Round.PANEL), outline.getRadius(), 0.5f);

        // Outline sits on the View foreground so art, shades, and rebuilt chips stay beneath it.
        assertNotNull("hero must carry a foreground outline drawable", hero.getForeground());

        // Top-left corner (0, 0) lies outside the 36 ref-px rounded corner and must remain unclipped background (MAGENTA).
        assertEquals("corner pixel must be clipped outside the rounded outline", Color.MAGENTA, drawn.getPixel(0, 0));
        // Top-edge midpoint (w/2, 1) must show the light foreground outline over pure black art.
        int edgePixel = drawn.getPixel(w / 2, 1);
        assertTrue("hero foreground outline must be brighter than black artwork, got 0x" + Integer.toHexString(edgePixel),
                Color.red(edgePixel) > 30);
    }

    /**
     * The hero is a wider box than the still inside it, so some of the still is lost. It is lost
     * from the foot, where the words lie over it: the top is where a person's head is.
     */
    @Test
    public void heroKeepsTheTopOfItsPicture() {
        Context ctx = ApplicationProvider.getApplicationContext();
        // A 16:9 still with a red band across its top tenth.
        Bitmap still = Bitmap.createBitmap(1600, 900, Bitmap.Config.ARGB_8888);
        still.eraseColor(Color.BLUE);
        Canvas paint = new Canvas(still);
        paint.clipRect(0, 0, 1600, 90);
        paint.drawColor(Color.RED);
        HeroView hero = new HeroView(ctx, (url, wide, high, done) -> {
            done.painted(still);
            return () -> {};
        });
        hero.show(new Feed.Card("tv:1", "Lantern Hill", "", "http://art/hero.png", new String[0]), null, -1);

        int w = Ref.px(ctx, Ref.W - 2 * Round.PAGE_EDGE);
        int h = Ref.px(ctx, HeroView.HIGH);
        // Past the shade on the words' side and above the one at the foot, so the still's own colour.
        int top = render(hero, w, h).getPixel(w * 9 / 10, Ref.px(ctx, 20));
        assertTrue("the top of the still is cut off, got 0x" + Integer.toHexString(top),
                Color.red(top) > 200 && Color.blue(top) < 60);
    }

    @Test
    public void rowPosterAndOpenCardClipRoundedCorners() {
        Context ctx = ApplicationProvider.getApplicationContext();
        int pw = Ref.px(ctx, Cards.Poster.WIDE);
        int ph = Ref.px(ctx, Cards.Poster.HIGH);
        Cards.Poster poster = new Cards.Poster(ctx, solidSource(Color.BLUE));
        poster.show(new Feed.Card("movie:2", "Night Ferry", "http://art/p.png", "", new String[0]));
        Bitmap pDrawn = render(poster, pw, ph);
        assertTrue(poster.getClipToOutline());
        Outline po = new Outline();
        poster.getOutlineProvider().getOutline(poster, po);
        assertEquals(Ref.px(ctx, Round.CARD), po.getRadius(), 0.5f);
        assertEquals("poster corner must be clipped", Color.MAGENTA, pDrawn.getPixel(0, 0));
        assertNotEquals("poster interior must be painted", Color.MAGENTA, pDrawn.getPixel(pw / 2, ph / 2));

        int ow = Ref.px(ctx, Cards.Open.WIDE);
        int oh = Ref.px(ctx, Cards.Open.HIGH);
        Cards.Open open = new Cards.Open(ctx, solidSource(Color.BLUE));
        open.show(new Feed.Card("movie:2", "Night Ferry", "", "http://art/w.png", new String[0]), false, 0);
        Bitmap oDrawn = render(open, ow, oh);
        assertTrue(open.getClipToOutline());
        Outline oo = new Outline();
        open.getOutlineProvider().getOutline(open, oo);
        assertEquals(Ref.px(ctx, Round.CARD), oo.getRadius(), 0.5f);
        assertEquals("open card corner must be clipped", Color.MAGENTA, oDrawn.getPixel(0, 0));
        assertNotEquals("open card interior must be painted", Color.MAGENTA, oDrawn.getPixel(ow / 2, oh / 2));
    }

    @Test
    public void rowTitleAndSynopsisAlignToLeadingEdgeInRightToLeft() {
        Context ctx = ApplicationProvider.getApplicationContext();
        Feed.Card card = new Feed.Card("tv:1", "Northern Harbour", "", "", new String[0]);
        Feed.Row row = new Feed.Row("top10", "Top 10 Series Today", Feed.Row.Kind.RANKED,
                Collections.singletonList(card));
        Feed.Story story = new Feed.Story(new String[] {"Crime", "2026"},
                "After a storm cuts off a quiet fishing port.", "");

        RowsView.Open openRow = new RowsView.Open(ctx, solidSource(Color.BLACK));
        openRow.show(row, 0, false);
        openRow.tell(story);
        openRow.mirror(true);

        int rightAligned = 0;
        for (int i = 0; i < openRow.getChildCount(); i++) {
            View child = openRow.getChildAt(i);
            if (child instanceof TextView) {
                assertEquals("row TextView must align right in RTL",
                        Gravity.RIGHT, ((TextView) child).getGravity() & Gravity.HORIZONTAL_GRAVITY_MASK);
                rightAligned++;
            } else if (child instanceof Cards.Open) {
                ViewGroup openCard = (ViewGroup) child;
                for (int j = 0; j < openCard.getChildCount(); j++) {
                    View inner = openCard.getChildAt(j);
                    if (inner instanceof TextView) {
                        assertEquals("open card name must align right in RTL",
                                Gravity.RIGHT, ((TextView) inner).getGravity() & Gravity.HORIZONTAL_GRAVITY_MASK);
                        rightAligned++;
                    }
                }
            }
        }
        assertTrue("expected title, story, and open-card name TextViews", rightAligned >= 3);

        openRow.mirror(false);
        for (int i = 0; i < openRow.getChildCount(); i++) {
            View child = openRow.getChildAt(i);
            if (child instanceof TextView) {
                assertEquals("row TextView must align left in LTR",
                        Gravity.LEFT, ((TextView) child).getGravity() & Gravity.HORIZONTAL_GRAVITY_MASK);
            }
        }
    }

    @Test
    public void rankedBadgeInRightToLeftPlacesHashToTheRightOfArabicDigit() {
        Context ctx = ApplicationProvider.getApplicationContext();
        String arabicRank = "#\u2068\u0661\u2069";
        ViewGroup rtlRow = Parts.badges(ctx, new String[] {arabicRank}, true);
        TextView chip = (TextView) rtlRow.getChildAt(0);
        chip.measure(
                View.MeasureSpec.makeMeasureSpec(400, View.MeasureSpec.AT_MOST),
                View.MeasureSpec.makeMeasureSpec(100, View.MeasureSpec.AT_MOST));
        chip.layout(0, 0, chip.getMeasuredWidth(), chip.getMeasuredHeight());
        String drawn = chip.getText().toString();
        int hashIdx = drawn.indexOf('#');
        int digitIdx = drawn.indexOf('\u0661');
        assertTrue("badge text must contain '#' and Arabic digit '١'", hashIdx >= 0 && digitIdx >= 0);
        float hashX = chip.getLayout().getPrimaryHorizontal(hashIdx);
        float digitX = chip.getLayout().getPrimaryHorizontal(digitIdx);
        assertTrue("In Arabic RTL, '#' (x=" + hashX + ") must sit to the right of '١' (x=" + digitX + ")",
                hashX > digitX);
    }
}
