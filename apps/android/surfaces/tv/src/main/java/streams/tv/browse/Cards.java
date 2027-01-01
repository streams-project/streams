package streams.tv.browse;

import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.util.SparseArray;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.TextView;
import java.util.Arrays;
import java.util.WeakHashMap;
import streams.shared.Ink;
import streams.shared.Says;
import streams.shared.Shade;
import streams.shared.ThemeKt;
import streams.shared.Type;
import streams.tv.views.Ref;
import streams.tv.views.RefLayout;
import streams.tv.views.Round;

/**
 * The two cards a row is made of: the closed tile and the one the remote has opened.
 *
 * Every number in this file is a Netflix measurement or a derivation from one, and each one is
 * written as the integer literal it is written as at the line it came from. The provenance, carried
 * from {@code tv/browse/Rows.kt:99-102} rather than summarised:
 * {@code netflix-reference/tv/raw/tv-geometry-1920x1080.json}'s {@code row_screen.focused_tile} is
 * 906 x 510, matched to 904 x 508 in {@code 00-gaps.md} gap 9. {@code reference/netflix-on-the-tv.md:49} records
 * both, and the ten tests in {@code src/test/kotlin/streams/tv/NumbersTest.kt} hold the Kotlin
 * against that table; {@code src/test/java/streams/tv/browse/NumbersTest.java} holds this file
 * against the Kotlin, so the measurement has to survive the port to pass.
 */
final class Cards {
    private Cards() {
    }

    /**
     * The outlined figure of a tile's place, standing whole in the gutter before the tile.
     *
     * The box is the gutter, from the top of the tile. In {@code 04-top10-row-1920x1080.jpg} the "3"
     * is 111 wide and 219 high with its line, starts 5 below the top of the tile and ends 9 before
     * its edge. Every figure is that high; one too wide for the gutter is drawn closer.
     */
    static final class Rank extends View {
        /** The gutter of a Top 10 row. */
        static final int WIDE = 146;
        static final int DOWN = 5;
        static final int HIGH = 219;
        static final int GAP = 8;
        private static final int LINE = 5;
        /** How wide a figure is for its height, beside the face's own. */
        private static final float NARROW = 0.66f;
        private static final WeakHashMap<Typeface, SparseArray<Figure>> OUTLINES = new WeakHashMap<>();

        private record Figure(Path path, RectF bounds) {}

        private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Paint stroke = new Paint(Paint.ANTI_ALIAS_FLAG);
        private int rank;
        private boolean mirrored;
        private Path fitted;

        Rank(Context context) {
            super(context);
            setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            fill.setStyle(Paint.Style.FILL);
            fill.setColor(Ink.BACK);
            stroke.setStyle(Paint.Style.STROKE);
            stroke.setColor(Ink.white(52));
            stroke.setStrokeJoin(Paint.Join.ROUND);
            stroke.setTypeface(Type.face(context, Type.HEAVY));
        }

        void show(int rank) {
            // The same drawing in every language: only what is said of the place is in its own digits.
            if (this.rank != rank) {
                this.rank = rank;
                fit();
            }
        }

        void mirror(boolean rtl) {
            if (mirrored != rtl) {
                mirrored = rtl;
                fit();
            }
        }

        @Override
        protected void onSizeChanged(int w, int h, int oldw, int oldh) {
            super.onSizeChanged(w, h, oldw, oldh);
            fit();
        }

        @Override
        protected void onConfigurationChanged(Configuration configuration) {
            super.onConfigurationChanged(configuration);
            fit();
        }

        private Figure outline() {
            SparseArray<Figure> figures = OUTLINES.computeIfAbsent(stroke.getTypeface(), face -> new SparseArray<>());
            Figure cached = figures.get(rank);
            if (cached != null) return cached;

            String label = Integer.toString(rank);
            stroke.setTextSize(HIGH);
            Path figure = new Path();
            stroke.getTextPath(label, 0, label.length(), 0, 0, figure);
            // The face builds a 4 out of parts that lie over one another; only its edge is drawn.
            figure.op(figure, Path.Op.UNION);
            RectF own = new RectF();
            figure.computeBounds(own, true);
            Figure outline = new Figure(figure, own);
            if (rank <= 10) figures.put(rank, outline);
            return outline;
        }

        private void fit() {
            fitted = null;
            invalidate();
            if (rank <= 0 || getWidth() <= 0 || getHeight() <= 0) return;

            Figure outline = outline();
            RectF own = outline.bounds();
            if (own.isEmpty()) return;
            float line = Ref.px(this, LINE);
            stroke.setStrokeWidth(line);
            float gap = Ref.px(this, GAP);
            float up = (Ref.px(this, HIGH) - line) / own.height();
            float along = Math.min(up * NARROW, (getWidth() - gap * 2 - line) / own.width());
            float left = mirrored ? gap + line / 2 : getWidth() - gap - line / 2 - own.width() * along;
            Matrix place = new Matrix();
            place.setTranslate(-own.left, -own.top);
            place.postScale(along, up);
            place.postTranslate(left, Ref.px(this, DOWN) + line / 2);
            fitted = new Path();
            outline.path().transform(place, fitted);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            super.onDraw(canvas);
            if (fitted == null) return;
            canvas.drawPath(fitted, fill);
            canvas.drawPath(fitted, stroke);
        }
    }

    /**
     * A tile in a row, closed. {@code tv/browse/Rows.kt:59-66}.
     *
     * <h2>What a screen reader is handed, and why it is the title's name</h2>
     * The artwork <em>is</em> the title, so the title's name is what a person hears in place of
     * seeing it, and the badges drawn on top say the rest themselves ({@code Rows.kt:56-57}). The
     * name comes from the catalogue, which is already in the viewer's language, so no key and no
     * English is involved.
     */
    static final class Poster extends RefLayout {
        /** The closed tile, as the capture recorded it. {@code tv/browse/Rows.kt:61}. */
        static final int WIDE = 311;

        /** And its height, the same line. */
        static final int HIGH = 504;

        private static final int FALLBACK_INSET = 20;
        private static final int PROGRESS_HIGH = 6;

        private final View fallbackWash;
        private final View fallbackAccent;
        private final TextView fallbackName;
        private final Art art;
        private final View progressTrack;
        private final View progressFill;
        private View chips;
        private String[] lastBadges;
        private boolean hasPicture;
        private boolean lastMirrored;

        Poster(Context context, Art.Source pictures) {
            super(context);
            // A tile clips its artwork to the brand's card corner, which is what `.clip(shapeOf(
            // Round.card))` does at `Rows.kt:61`. `RefLayout` leaves its children unclipped by
            // design, for the row that slides its posters in from past the edge of the screen, so
            // the clip is asked for here, by the part that wants it.
            setClipChildren(true);
            setClipToOutline(true);
            setBackground(Round.plate(context, Round.CARD, Ink.RAISED));

            fallbackWash = new View(context);
            fallbackWash.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            fallbackWash.setBackground(Shade.down(
                    new int[] {Ink.PLATE, Ink.RAISED}, new float[] {0f, 1f}));
            addView(fallbackWash, RefLayout.at(0, 0, WIDE, HIGH));

            fallbackAccent = new View(context);
            fallbackAccent.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            fallbackAccent.setBackground(Round.pill(context, 6, Ink.ACCENT));
            addView(fallbackAccent, RefLayout.at(FALLBACK_INSET, 0, 44, 6));

            fallbackName = Type.story(context, 28, 34, 3, Ink.white(92));
            fallbackName.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            addView(fallbackName, RefLayout.at(FALLBACK_INSET, 0, WIDE - 2 * FALLBACK_INSET, RefLayout.WRAP));

            art = new Art(context, pictures, null);
            art.onState(new Art.State() {
                @Override
                public void changed(boolean painted) {
                    hasPicture = painted;
                    updateFallbackVisibility();
                }
            });
            addView(art, RefLayout.at(0, 0, WIDE, HIGH));

            progressTrack = new View(context);
            progressTrack.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            progressTrack.setBackgroundColor(Ink.white(28));
            progressTrack.setVisibility(GONE);
            addView(progressTrack, RefLayout.at(0, HIGH - PROGRESS_HIGH, WIDE, PROGRESS_HIGH));

            progressFill = new View(context);
            progressFill.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            progressFill.setBackgroundColor(Ink.ACCENT);
            progressFill.setVisibility(GONE);
            addView(progressFill, RefLayout.at(0, HIGH - PROGRESS_HIGH, 0, PROGRESS_HIGH));
        }

        private String lastName = "";

        private void updateFallbackVisibility() {
            boolean showFallback = !hasPicture && fallbackName.getText().length() > 0;
            int vis = showFallback ? VISIBLE : GONE;
            if (fallbackWash.getVisibility() != vis) fallbackWash.setVisibility(vis);
            if (fallbackAccent.getVisibility() != vis) fallbackAccent.setVisibility(vis);
            if (fallbackName.getVisibility() != vis) fallbackName.setVisibility(vis);
        }

        /** Points this tile at a title. Nothing is read twice, so a redraw is not a re-read. */
        void show(Feed.Card card) {
            String title = card == null ? "" : card.name;
            if (!title.equals(lastName)) {
                lastName = title;
                fallbackName.setText(title);
                Says.onto(this, Says.says(title));
            }
            art.show(card == null ? "" : card.tall, WIDE, HIGH);
            updateFallbackVisibility();

            int percent = card == null ? 0 : Math.max(0, Math.min(100, card.percent));
            if (percent > 0) {
                if (progressTrack.getVisibility() != VISIBLE) progressTrack.setVisibility(VISIBLE);
                if (progressFill.getVisibility() != VISIBLE) progressFill.setVisibility(VISIBLE);
                RefLayout.Params fillParams = (RefLayout.Params) progressFill.getLayoutParams();
                int nextW = Math.max(12, Math.round(WIDE * percent / 100f));
                if (fillParams.refW != nextW) {
                    fillParams.refW = nextW;
                    progressFill.setLayoutParams(fillParams);
                }
            } else {
                if (progressTrack.getVisibility() != GONE) progressTrack.setVisibility(GONE);
                if (progressFill.getVisibility() != GONE) progressFill.setVisibility(GONE);
            }

            String[] nextBadges = card == null ? null : card.badges;
            if (!Arrays.equals(nextBadges, lastBadges) || lastMirrored != isMirrored()) {
                lastBadges = nextBadges == null ? null : Arrays.copyOf(nextBadges, nextBadges.length);
                lastMirrored = isMirrored();
                rebuildChips();
            }
        }

        void mirror(boolean rtl) {
            setMirrored(rtl);
            fallbackName.setLayoutDirection(rtl ? LAYOUT_DIRECTION_RTL : LAYOUT_DIRECTION_LTR);
            fallbackName.setGravity(rtl ? Gravity.RIGHT : Gravity.LEFT);
            if (lastMirrored != rtl) {
                lastMirrored = rtl;
                rebuildChips();
            }
        }

        private void rebuildChips() {
            if (chips != null) {
                removeView(chips);
                chips = null;
            }
            if (lastBadges != null && lastBadges.length > 0) {
                chips = Parts.badges(getContext(), lastBadges, isMirrored());
                // `Rows.kt:64`: bottom left of the tile, inset 12. Compose aligns it to the bottom
                // and pads; here the inset is a coordinate, and the y is the tile's height less the
                // inset, measured after the row has laid itself out.
                addView(chips, RefLayout.at(12, 0));
            }
        }

        @Override
        protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
            super.onLayout(changed, left, top, right, bottom);
            int inset = Ref.px(this, FALLBACK_INSET);
            int progressPad = progressTrack.getVisibility() == VISIBLE
                    ? Ref.px(this, PROGRESS_HIGH + 4) : 0;
            int badgeClear = chips != null
                    ? chips.getMeasuredHeight() + Ref.px(this, 24) + progressPad
                    : inset + progressPad;
            if (fallbackName.getVisibility() == VISIBLE) {
                int nameY = getHeight() - badgeClear - fallbackName.getMeasuredHeight();
                int nameX = isMirrored() ? getWidth() - inset - fallbackName.getMeasuredWidth() : inset;
                fallbackName.layout(nameX, nameY, nameX + fallbackName.getMeasuredWidth(),
                        nameY + fallbackName.getMeasuredHeight());
                int accentY = nameY - Ref.px(this, 14) - fallbackAccent.getMeasuredHeight();
                int accentX = isMirrored() ? getWidth() - inset - fallbackAccent.getMeasuredWidth() : inset;
                fallbackAccent.layout(accentX, accentY, accentX + fallbackAccent.getMeasuredWidth(),
                        accentY + fallbackAccent.getMeasuredHeight());
            }
            if (chips != null) {
                // The badge row measures itself, so its top is only known here. `BottomStart` plus
                // `padding(12.ref)` at `Rows.kt:64` is the tile's foot less the badge's own height
                // and less the same inset.
                int chipInset = Ref.px(this, 12);
                int y = getHeight() - chipInset - progressPad - chips.getMeasuredHeight();
                int x = isMirrored() ? getWidth() - chipInset - chips.getMeasuredWidth() : chipInset;
                chips.layout(x, y, x + chips.getMeasuredWidth(), y + chips.getMeasuredHeight());
            }
        }
    }

    /**
     * The card the remote has opened: it stays still and its art crossfades.
     * {@code tv/browse/Rows.kt:80-112}.
     *
     * <h2>Why the name and the chips are drawn over the art</h2>
     * Netflix composites them into the artwork instead, which
     * {@code notes/netflix-reference/00-gaps.md} records as gap 4 and as an open owner decision, so
     * this stays as it is until he takes it. {@code Rows.kt:72-78} carries the rest of that history:
     * {@code 505652c} swapped the name for the title's LOGO asset in a 240 x 83 box inset 17 and 23
     * and moved the chips to the far corner at 20 and 30, and none of those five numbers is measured
     * anywhere in {@code notes/netflix-reference}, so they were removed rather than kept on an
     * unfiled reading of a frame. They are not re-introduced here.
     *
     * <h2>The card is always the one the remote is on</h2>
     * So its reading is {@code saysItsWords(on = true)} ({@code Rows.kt:91}): the name it draws is
     * its label, and it says the remote is on it. It is the one card of the row that is open, so
     * there is no state in which that is false.
     */
    static final class Open extends RefLayout {
        /** The focused card, matched to the capture. {@code tv/browse/Rows.kt:88}. */
        static final int WIDE = 904;

        /** And its height, the same line. */
        static final int HIGH = 508;

        /** The inset the name and the chips share. {@code tv/browse/Rows.kt:97} and {@code :103}. */
        static final int INSET = 24;

        /**
         * The name's own width: the card less that inset on each side. A derivation, and the one
         * {@code NumbersTest.kt}'s seventh test was written for -- a card widened with the name's
         * width left behind reads as a drawing bug and is a transcription one. 856 is the number at
         * {@code Rows.kt:103} and {@code WIDE - 2 * INSET} is where it comes from; the test holds the
         * two together on both sides of the port.
         */
        static final int NAME_WIDE = WIDE - 2 * INSET;

        private static final int PROGRESS_HIGH = 6;
        private static final int LOGO_MAX_W = 360;
        private static final int LOGO_MAX_H = 110;

        private final Art.Source pictures;
        private final Art art;
        private final Art fading;
        private final View foot;
        private final ImageView logo;
        private final TextView name;
        private final View progressTrack;
        private final View progressFill;
        private final View edge;
        private View chips;
        private String[] lastBadges;
        private String showing = "";
        private String logoUrl = "";
        private boolean logoLoaded;
        private Art.Stop logoReading;
        private boolean lastMirrored;

        Open(Context context, Art.Source pictures) {
            super(context);
            this.pictures = pictures;
            setClipChildren(true);
            setClipToOutline(true);
            setBackground(Round.plate(context, Round.CARD, Ink.RAISED));

            // Two pictures and not one, because `Crossfade` at `Rows.kt:93` fades the art of the
            // title that has gone out to the art of the one that has come in, over SLIDE_MS. One
            // ImageView cannot hold both frames, so the one going out is kept underneath and faded.
            fading = new Art(context, pictures, null);
            addView(fading, RefLayout.at(0, 0, WIDE, HIGH));
            art = new Art(context, pictures, null);
            addView(art, RefLayout.at(0, 0, WIDE, HIGH));

            // `Rows.kt:96`: the foot shade, the card's full width, 200 high, at its bottom.
            foot = new View(context);
            // `Rows.kt:53`: transparent at the card's top edge of this box, black at 0.7 strength
            // at its bottom. Two stops at 0 and 1, which is the one gradient on this page that is
            // evenly spaced.
            foot.setBackground(Shade.down(new int[] {Color.TRANSPARENT, Ink.black(70)},
                    new float[] {0f, 1f}));
            Says.onto(foot, Says.decoration());
            addView(foot, RefLayout.at(0, HIGH - 200, WIDE, 200));

            logo = new ImageView(context);
            logo.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            logo.setScaleType(ImageView.ScaleType.FIT_START);
            logo.setAdjustViewBounds(true);
            logo.setMaxWidth(Ref.px(context, LOGO_MAX_W));
            logo.setMaxHeight(Ref.px(context, LOGO_MAX_H));
            logo.setVisibility(GONE);
            addView(logo, RefLayout.at(INSET, 0));

            name = Type.line(context, 44, Type.HEAVY, Color.WHITE);
            addView(name, RefLayout.at(INSET, 0, NAME_WIDE, RefLayout.WRAP));

            progressTrack = new View(context);
            progressTrack.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            progressTrack.setBackgroundColor(Ink.white(28));
            progressTrack.setVisibility(GONE);
            addView(progressTrack, RefLayout.at(0, HIGH - PROGRESS_HIGH, WIDE, PROGRESS_HIGH));

            progressFill = new View(context);
            progressFill.setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
            progressFill.setBackgroundColor(Ink.ACCENT);
            progressFill.setVisibility(GONE);
            addView(progressFill, RefLayout.at(0, HIGH - PROGRESS_HIGH, 0, PROGRESS_HIGH));

            // `Rows.kt:110`: the white focus border, drawn over everything else, on the card's own
            // corner. A border and not a ring the platform draws: `RemoteHost` turns the platform's
            // own focus highlight off precisely so a viewer does not see two.
            edge = new View(context);
            edge.setBackground(Round.edged(context, Round.CARD, Color.TRANSPARENT, 3, Color.WHITE));
            Says.onto(edge, Says.decoration());
            addView(edge, RefLayout.at(0, 0, WIDE, HIGH));

            setFocusRing(true);
        }

        private void setFocusRing(boolean focused) {
            int vis = focused ? VISIBLE : GONE;
            if (edge.getVisibility() != vis) {
                edge.setVisibility(vis);
            }
            Says.onto(this, Says.saysItsWords(focused));
        }

        private String lastOpenName = "";

        void show(Feed.Card card, boolean fade, int slideMs) {
            show(card, fade, slideMs, true);
        }

        /**
         * Points the card at a title.
         *
         * @param fade true to crossfade from what it was showing, which is every move along a row,
         *             and false to arrive already showing it, which is a page the viewer has just
         *             come back to
         * @param focused false when the remote has moved up into the top bar on a hero-less page,
         *                keeping the card expanded without a duplicate white focus border
         */
        void show(Feed.Card card, boolean fade, int slideMs, boolean focused) {
            setFocusRing(focused);
            String wanted = card == null ? "" : card.wide;
            String nextName = card == null ? "" : card.name;
            if (!nextName.equals(lastOpenName)) {
                lastOpenName = nextName;
                name.setText(nextName);
            }

            String wantedLogo = card == null ? "" : card.logo;
            if (!wantedLogo.equals(logoUrl)) {
                abandonLogo();
                logoUrl = wantedLogo;
                logoLoaded = false;
                logo.setImageBitmap(null);
                logo.setVisibility(GONE);
                name.setAlpha(1f);
                if (!wantedLogo.isEmpty() && pictures != null) {
                    final String asked = wantedLogo;
                    logoReading = pictures.fetch(
                            wantedLogo,
                            Ref.px(getContext(), LOGO_MAX_W),
                            Ref.px(getContext(), LOGO_MAX_H),
                            new Art.Done() {
                                @Override
                                public void painted(Bitmap bitmap) {
                                    if (!asked.equals(logoUrl)) {
                                        return;
                                    }
                                    if (bitmap != null) {
                                        logoLoaded = true;
                                        logo.setImageBitmap(bitmap);
                                        logo.setVisibility(VISIBLE);
                                        name.setAlpha(0f);
                                        requestLayout();
                                    } else {
                                        logoLoaded = false;
                                        logo.setVisibility(GONE);
                                        name.setAlpha(1f);
                                    }
                                }
                            });
                }
            } else if (logoLoaded) {
                logo.setVisibility(VISIBLE);
                name.setAlpha(0f);
            } else {
                logo.setVisibility(GONE);
                name.setAlpha(1f);
            }

            int percent = card == null ? 0 : Math.max(0, Math.min(100, card.percent));
            if (percent > 0) {
                progressTrack.setVisibility(VISIBLE);
                progressFill.setVisibility(VISIBLE);
                RefLayout.Params fillParams = (RefLayout.Params) progressFill.getLayoutParams();
                int nextW = Math.max(18, Math.round(WIDE * percent / 100f));
                if (fillParams.refW != nextW) {
                    fillParams.refW = nextW;
                    progressFill.setLayoutParams(fillParams);
                }
            } else {
                progressTrack.setVisibility(GONE);
                progressFill.setVisibility(GONE);
            }

            String[] nextBadges = card == null ? null : card.badges;
            if (!Arrays.equals(nextBadges, lastBadges) || lastMirrored != isMirrored()) {
                lastBadges = nextBadges == null ? null : Arrays.copyOf(nextBadges, nextBadges.length);
                lastMirrored = isMirrored();
                rebuildChips();
            }
            if (wanted.equals(showing)) {
                return;
            }
            if (fade && !showing.isEmpty()) {
                fading.setImageDrawable(art.getDrawable());
                fading.setAlpha(1f);
                art.setAlpha(0f);
                art.show(wanted, WIDE, HIGH);
                art.animate().cancel();
                art.animate().alpha(1f).setDuration(slideMs).start();
                fading.animate().cancel();
                fading.animate().alpha(0f).setDuration(slideMs)
                        .withEndAction(() -> fading.setImageDrawable(null)).start();
            } else {
                art.animate().cancel();
                art.setAlpha(1f);
                fading.animate().cancel();
                fading.setAlpha(0f);
                fading.setImageDrawable(null);
                art.show(wanted, WIDE, HIGH);
            }
            showing = wanted;
        }

        void mirror(boolean rtl) {
            setMirrored(rtl);
            name.setLayoutDirection(rtl ? LAYOUT_DIRECTION_RTL : LAYOUT_DIRECTION_LTR);
            name.setGravity(rtl ? Gravity.RIGHT : Gravity.LEFT);
            logo.setScaleType(rtl ? ImageView.ScaleType.FIT_END : ImageView.ScaleType.FIT_START);
            if (lastMirrored != rtl) {
                lastMirrored = rtl;
                rebuildChips();
            }
        }

        private void rebuildChips() {
            if (chips != null) {
                removeView(chips);
                chips = null;
            }
            if (lastBadges != null && lastBadges.length > 0) {
                chips = Parts.badges(getContext(), lastBadges, isMirrored());
                addView(chips, RefLayout.at(INSET, 0));
                edge.bringToFront();
            }
        }

        private void abandonLogo() {
            if (logoReading != null) {
                logoReading.stop();
                logoReading = null;
            }
        }

        @Override
        protected void onDetachedFromWindow() {
            abandonLogo();
            logoLoaded = false;
            logoUrl = "";
            logo.setImageBitmap(null);
            super.onDetachedFromWindow();
        }

        @Override
        protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
            super.onLayout(changed, left, top, right, bottom);
            // The name/logo sits at the card's bottom-start and the chips sit at the card's
            // bottom-end corner, clearing the progress bar when present.
            int inset = Ref.px(this, INSET);
            int progressPad = progressTrack.getVisibility() == VISIBLE
                    ? Ref.px(this, PROGRESS_HIGH + 6) : 0;
            placeStart(name, inset, Ref.px(this, 16) + progressPad);
            if (logo.getVisibility() == VISIBLE) {
                placeStart(logo, inset, Ref.px(this, 22) + progressPad);
            }
            if (chips != null) {
                placeEnd(chips, inset, Ref.px(this, 22) + progressPad);
            }
        }

        private void placeStart(View child, int inset, int up) {
            int y = getHeight() - up - child.getMeasuredHeight();
            int x = isMirrored() ? getWidth() - inset - child.getMeasuredWidth() : inset;
            child.layout(x, y, x + child.getMeasuredWidth(), y + child.getMeasuredHeight());
        }

        private void placeEnd(View child, int inset, int up) {
            int y = getHeight() - up - child.getMeasuredHeight();
            int x = isMirrored() ? inset : getWidth() - inset - child.getMeasuredWidth();
            child.layout(x, y, x + child.getMeasuredWidth(), y + child.getMeasuredHeight());
        }
    }
}
