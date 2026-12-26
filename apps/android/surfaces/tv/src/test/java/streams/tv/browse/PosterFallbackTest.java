package streams.tv.browse;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.graphics.Bitmap;
import android.view.View;
import android.widget.TextView;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

/**
 * Verifies that TV closed poster cards show a legible typographic fallback when artwork is empty
 * or fails to load, and hide the fallback immediately once a real poster bitmap is painted.
 */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 34)
public class PosterFallbackTest {
    private static TextView findTitleView(Cards.Poster poster) {
        for (int i = 0; i < poster.getChildCount(); i++) {
            View child = poster.getChildAt(i);
            if (child instanceof TextView) {
                return (TextView) child;
            }
        }
        throw new AssertionError("Poster should contain a fallback TextView");
    }

    @Test
    public void poster_shows_title_fallback_when_artwork_is_empty_and_hides_on_paint() {
        Context context = RuntimeEnvironment.getApplication();
        final Art.Done[] pending = new Art.Done[1];
        Art.Source source = new Art.Source() {
            @Override
            public Art.Stop fetch(String url, int wide, int high, Art.Done done) {
                pending[0] = done;
                return new Art.Stop() {
                    @Override
                    public void stop() {
                    }
                };
            }
        };

        Cards.Poster poster = new Cards.Poster(context, source);
        poster.show(new Feed.Card("movie:100", "Copsun Lanbel", "", "", null));
        TextView title = findTitleView(poster);
        assertEquals("Copsun Lanbel", title.getText().toString());
        assertEquals("empty artwork must show fallback title", View.VISIBLE, title.getVisibility());

        // Switching to a URL keeps fallback visible until bitmap arrives, then hides on success.
        poster.show(new Feed.Card("movie:101", "Norpen Lanlom", "http://box/poster/101.jpg", "", null));
        assertEquals("Norpen Lanlom", title.getText().toString());
        assertEquals("loading artwork must keep fallback visible", View.VISIBLE, title.getVisibility());
        assertTrue(pending[0] != null);

        Bitmap bmp = Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888);
        pending[0].painted(bmp);
        assertEquals("painted artwork must hide fallback title", View.GONE, title.getVisibility());

        // Failed fetch (null bitmap) keeps fallback visible.
        poster.show(new Feed.Card("movie:102", "Broken Poster", "http://box/poster/404.jpg", "", null));
        pending[0].painted(null);
        assertEquals("failed artwork fetch must keep fallback visible", View.VISIBLE, title.getVisibility());
    }
}
