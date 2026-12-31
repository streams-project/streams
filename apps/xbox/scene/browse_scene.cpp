#include "browse_scene.h"

#include "brand_shape.h"

#include <algorithm>
#include <array>
#include <cmath>

#include "parts.h"

namespace streams::scene {

namespace {

using Feed = streams::place::Feed;
using Where = streams::place::Place::Where;

void drawProgressBar(Frame &frame, Rect card_rect, int percent, bool wide_card) {
    if (percent <= 0) return;
    int clamped = std::clamp(percent, 0, 100);
    constexpr float h = static_cast<float>(paint::Row::PROGRESS_HIGH);
    float y = card_rect.bottom() - h;
    frame.fillRect({card_rect.x, y, card_rect.w, h}, 0.0f, paint::Ink::white(28),
                   Role::ProgressTrack);
    float min_w = wide_card ? 18.0f : 12.0f;
    float fill_w = std::max(min_w, std::round(card_rect.w * static_cast<float>(clamped) / 100.0f));
    frame.fillRect({card_rect.x, y, fill_w, h}, 0.0f, paint::Row::PROGRESS_COLOR,
                   Role::ProgressFill);
}

void drawRankNumeral(Frame &frame, float x, float y, int rank) {
    // Owner decision (2026-12-31): the big Top 10 row numerals are ALWAYS drawn in ASCII 0-9
    // ("1".."10") with `rtl = false` (so "10" always reads 1 then 0) in every language including
    // Arabic, while the row itself still runs right-to-left.
    if (rank <= 0) return;
    Rect r{x, y, static_cast<float>(paint::Top10::RANK_WIDE),
           static_cast<float>(paint::Top10::RANK_HIGH)};
    if (!r.intersects(CanvasRect)) return;
    Span num = frame.internInt(rank);
    frame.textSpan(r, num, 200.0f, Weight::ExtraBold, paint::Ink::white(48), 1, Align::Center,
                   VAlign::Center, false, false, Role::RankNumeral, rank);
}

void drawClosedPoster(Frame &frame, const Feed::Card &card, Rect screen_rect, int tile_index,
                      int alpha_share, const Context &ctx) {
    if (!screen_rect.intersects(CanvasRect)) return;
    float card_r = static_cast<float>(paint::Corner::card());
    bool dim = (alpha_share < 100);
    if (dim) frame.pushOpacity(static_cast<float>(alpha_share) / 100.0f);

    frame.pushClip(screen_rect, card_r);
    frame.fillRect(screen_rect, card_r, paint::Ink::RAISED, Role::Tile, tile_index, false);

    // Fallback card styling when artwork is empty or not yet decoded (`Cards.java:148-163`).
    const GradientStop wash[2] = {{0.0f, paint::Ink::PLATE}, {1.0f, paint::Ink::RAISED}};
    frame.linearGradient(screen_rect, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, wash, 2, Role::None);

    float progress_pad = (card.has_percent && card.percent > 0) ? 10.0f : 0.0f;
    float badge_pad = !card.badges.empty() ? 58.0f : 20.0f;
    float text_bottom = screen_rect.bottom() - badge_pad - progress_pad;

    if (card.tall.empty()) {
        // Estimate wrapped lines (1..3) so the accent pill sits 14px above the title (`Cards.java:258`).
        float text_w = screen_rect.w - 40.0f;
        float est_w = measureTextWidth(card.name, 28.0f, Weight::Bold);
        int est_lines = std::clamp(static_cast<int>(std::ceil(est_w / std::max(1.0f, text_w))), 1, 3);
        float text_h = static_cast<float>(est_lines) * 34.0f + 4.0f;
        float name_y = text_bottom - text_h;
        Rect accent_r = mirrorInside(
            screen_rect, {screen_rect.x + 20.0f, name_y - 20.0f, 44.0f, 6.0f}, ctx.rtl);
        frame.fillRect(accent_r, 3.0f, paint::Ink::ACCENT);
        Rect name_r{screen_rect.x + 20.0f, name_y, text_w, text_h};
        frame.text(name_r, card.name, 28.0f, Weight::Bold, paint::Ink::white(92), 3, Align::Start,
                   VAlign::Bottom, true, ctx.rtl, Role::None, tile_index);
    } else {
        frame.picture(screen_rect, card.tall, Crop::Cover, 0.0f, 1.0f, paint::Ink::RAISED,
                      Role::None, tile_index);
    }

    if (!card.badges.empty()) {
        float logical_x = ctx.rtl ? (static_cast<float>(paint::Ref::W) - screen_rect.right() + 12.0f)
                                  : (screen_rect.x + 12.0f);
        drawBadges(frame, logical_x, screen_rect.bottom() - 12.0f - progress_pad - 34.0f,
                   card.badges, ctx);
    }
    if (card.has_percent && card.percent > 0) {
        drawProgressBar(frame, screen_rect, card.percent, false);
    }
    frame.popClip();

    if (dim) frame.popOpacity();
}

void drawOpenCard(Frame &frame, const Feed::Card &card, Rect screen_rect, int tile_index,
                  bool outline, const Context &ctx) {
    if (!screen_rect.intersects(CanvasRect)) return;
    float card_r = static_cast<float>(paint::Corner::card());

    frame.pushClip(screen_rect, card_r);
    frame.fillRect(screen_rect, card_r, paint::Ink::RAISED, Role::Tile, tile_index, outline);

    if (!card.wide.empty()) {
        frame.picture(screen_rect, card.wide, Crop::Cover, 0.0f, 1.0f, paint::Ink::RAISED,
                      Role::Backdrop, tile_index);
    }

    // Bottom 200px foot shade (`Cards.java:328-334`: transparent -> black(70)).
    const GradientStop foot[2] = {{0.0f, 0u}, {1.0f, paint::Ink::black(70)}};
    frame.linearGradient({screen_rect.x, screen_rect.bottom() - 200.0f, screen_rect.w, 200.0f},
                         0.0f, 0.0f, 0.0f, 0.0f, 1.0f, foot, 2, Role::Scrim);

    float progress_pad = (card.has_percent && card.percent > 0) ? 12.0f : 0.0f;
    constexpr float inset = 24.0f;
    if (!card.logo.empty()) {
        Rect lr = mirrorInside(
            screen_rect,
            {screen_rect.x + inset, screen_rect.bottom() - 22.0f - progress_pad - 110.0f, 360.0f,
             110.0f},
            ctx.rtl);
        frame.picture(lr, card.logo, Crop::Contain, 0.0f, 1.0f, 0u, Role::Logo, tile_index);
    } else {
        Rect nr{screen_rect.x + inset, screen_rect.bottom() - 16.0f - progress_pad - 54.0f,
                screen_rect.w - inset * 2.0f, 54.0f};
        frame.text(nr, card.name, 44.0f, Weight::ExtraBold, kWhite, 1, Align::Start, VAlign::Bottom,
                   true, ctx.rtl, Role::Heading, tile_index);
    }

    if (!card.badges.empty()) {
        // Chips at bottom-end (`Cards.java:547`).
        float logical_x = ctx.rtl ? (screen_rect.x + inset)
                                  : (screen_rect.right() - inset - 160.0f);
        if (ctx.rtl) {
            // Convert screen x back to logical for drawBadges which mirrors internally.
            logical_x = static_cast<float>(paint::Ref::W) - (screen_rect.x + inset + 160.0f);
        }
        drawBadges(frame, logical_x, screen_rect.bottom() - 22.0f - progress_pad - 34.0f,
                   card.badges, ctx);
    }

    if (card.has_percent && card.percent > 0) {
        drawProgressBar(frame, screen_rect, card.percent, true);
    }
    frame.popClip();

    if (outline) {
        frame.strokeRect(screen_rect, card_r, kWhite, static_cast<float>(paint::Row::OUTLINE),
                         Role::FocusRing, tile_index, true);
    }
}

void formatStoryFacts(Frame &frame, const BrowseStory *story, const Feed::Card *card,
                      std::array<std::string_view, 4> &out, std::size_t &n) {
    n = 0;
    if (card != nullptr && card->has_episode && card->episode > 0) {
        Span ep_span{};
        if (card->season > 0) {
            Span s = frame.internInt(card->season);
            Span e = frame.internInt(card->episode);
            Span p1 = frame.internJoin3("S", frame.view(s), ": E");
            ep_span = frame.internJoin(frame.view(p1), frame.view(e));
        } else {
            Span e = frame.internInt(card->episode);
            ep_span = frame.internJoin("E", frame.view(e));
        }
        out[n++] = frame.view(ep_span);
    }
    if (story == nullptr) return;
    if (!story->genre.empty()) out[n++] = story->genre;
    if (story->year > 0) {
        out[n++] = frame.view(frame.internInt(story->year));
    }
    if (story->seasons > 0) {
        Span s = frame.internInt(story->seasons);
        out[n++] = frame.view(frame.internJoin(frame.view(s),
                                               story->seasons == 1 ? " Season" : " Seasons"));
    } else if (story->runtime_min > 0) {
        std::int64_t h = story->runtime_min / 60;
        std::int64_t m = story->runtime_min % 60;
        if (h > 0 && m > 0) {
            Span hs = frame.internInt(h);
            Span ms = frame.internInt(m);
            Span p1 = frame.internJoin3(frame.view(hs), h == 1 ? " hour " : " hours ",
                                        frame.view(ms));
            out[n++] = frame.view(frame.internJoin(frame.view(p1),
                                                   m == 1 ? " minute" : " minutes"));
        } else if (h > 0) {
            Span hs = frame.internInt(h);
            out[n++] = frame.view(frame.internJoin(frame.view(hs), h == 1 ? " hour" : " hours"));
        } else {
            Span ms = frame.internInt(m);
            out[n++] = frame.view(frame.internJoin(frame.view(ms),
                                                   m == 1 ? " minute" : " minutes"));
        }
    }
}

void drawNextPeekingRow(Frame &frame, const Feed::Row &row, int saved_at, bool under_hero,
                        float y_offset, const Context &ctx) {
    float name_y =
        static_cast<float>(under_hero ? paint::Row::NEXT_NAME_UNDER_HERO
                                      : paint::Row::NEXT_NAME_UNDER_CARD) +
        y_offset;
    int top_y = static_cast<int>(std::round(
        static_cast<float>(under_hero ? paint::Row::NEXT_TOP_UNDER_HERO
                                      : paint::Row::NEXT_TOP_UNDER_CARD) +
        y_offset));
    if (name_y >= static_cast<float>(paint::Ref::H)) return;

    frame.pushOpacity(static_cast<float>(paint::Row::NEXT_ROW_SHARE) / 100.0f);
    frame.text(mirrorX({static_cast<float>(paint::Corner::PAGE_EDGE), name_y, 1200.0f, 40.0f},
                       ctx.rtl),
               row.title, 32.0f, Weight::Bold, kWhite, 1, Align::Start, VAlign::Top, true, ctx.rtl,
               Role::Heading);

    auto &scratch = frame.tileScratch();
    paint::Rtl::nextRowPlacesInto(static_cast<int>(row.cards.size()), saved_at, ctx.rtl,
                                  row.ranked(), top_y, scratch);
    for (const auto &tp : scratch) {
        const Feed::Card *c = row.at(tp.index);
        if (!c) continue;
        if (tp.rank > 0) {
            drawRankNumeral(frame, static_cast<float>(tp.rank_x), static_cast<float>(tp.y),
                            tp.rank);
        }
        drawClosedPoster(frame, *c,
                         {static_cast<float>(tp.x), static_cast<float>(tp.y),
                          static_cast<float>(tp.wide), static_cast<float>(tp.high)},
                         tp.index, 100, ctx);
    }
    frame.popOpacity();
}

void drawHero(Frame &frame, const Feed &feed, const BrowseStory *story, int button, float y_offset,
              const Context &ctx) {
    namespace H = paint::Hero;
    Rect hero_r{static_cast<float>(H::X), static_cast<float>(H::Y) + y_offset,
                static_cast<float>(H::WIDE), static_cast<float>(H::HIGH)};
    if (!hero_r.intersects(CanvasRect)) return;

    float panel_r = static_cast<float>(paint::Corner::panel());
    frame.pushClip(hero_r, panel_r);
    frame.fillRect(hero_r, panel_r, paint::Ink::PLATE, Role::Card, 0, false);

    if (!feed.hero.wide.empty()) {
        frame.picture(hero_r, feed.hero.wide, Crop::Cover, 0.0f, 1.0f, paint::Ink::PLATE,
                      Role::Backdrop, 0);
    }

    // Side shade (`HeroView.java:301`: black(80) -> transparent at 0.62, mirrored in RTL).
    const GradientStop side_stops[2] = {{0.0f, paint::Ink::black(80)}, {0.62f, 0u}};
    frame.linearGradient(hero_r, 0.0f, ctx.rtl ? 1.0f : 0.0f, 0.0f, ctx.rtl ? 0.0f : 1.0f, 0.0f,
                         side_stops, 2, Role::Scrim);

    // Bottom shade (`HeroView.java:93`: 0.55 -> transparent, 1.0 -> black(55)).
    const GradientStop foot_stops[2] = {{static_cast<float>(H::SHADE_FROM) / 100.0f, 0u},
                                        {1.0f, paint::Ink::black(H::SHADE_STRENGTH)}};
    frame.linearGradient(hero_r, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, foot_stops, 2, Role::Scrim);

    // Bottom-start column stacked upwards from `hero_r.bottom() - FOOT`.
    float col_x = static_cast<float>(H::X + H::INSET);
    float btn_y = hero_r.bottom() - static_cast<float>(H::FOOT) - static_cast<float>(H::PILL_HIGH);

    float play_w = drawPill(frame, col_x, btn_y, word(ctx, "common.play"), button == 0,
                            IconId::Play, ctx.rtl, Role::Button, 0);
    drawPill(frame, col_x + play_w + static_cast<float>(H::PILL_GAP), btn_y,
             word(ctx, "common.more_info"), button == 1, IconId::None, ctx.rtl, Role::Button, 1);

    float cursor_y = btn_y - 30.0f;
    if (story != nullptr && !story->overview.empty()) {
        float story_h = 84.0f; // 2-3 lines at 30px/39px
        cursor_y -= story_h;
        frame.text(mirrorX({col_x, cursor_y, static_cast<float>(H::COLUMN), story_h}, ctx.rtl),
                   story->overview, 30.0f, Weight::Normal, paint::Ink::white(80), 3, Align::Start,
                   VAlign::Bottom, true, ctx.rtl, Role::Body);
        cursor_y -= 16.0f;
    }

    std::array<std::string_view, 4> fact_items{};
    std::size_t fact_n = 0;
    formatStoryFacts(frame, story, nullptr, fact_items, fact_n);
    std::string_view age_lbl = story ? std::string_view(story->age_label) : std::string_view{};
    std::string_view age_tone = story ? std::string_view(story->age_tone) : std::string_view{};
    if (fact_n > 0 || !age_lbl.empty()) {
        cursor_y -= 34.0f;
        drawFacts(frame, col_x, cursor_y, static_cast<float>(H::COLUMN), fact_items.data(), fact_n,
                  age_lbl, age_tone, ctx);
        cursor_y -= 16.0f;
    }

    std::string_view logo =
        (story != nullptr && !story->logo.empty()) ? std::string_view(story->logo)
                                                   : std::string_view(feed.hero.logo);
    if (!logo.empty()) {
        Rect lr = mirrorX({col_x, cursor_y - 180.0f, 600.0f, 180.0f}, ctx.rtl);
        frame.picture(lr, logo, Crop::Contain, 0.0f, 1.0f, 0u, Role::Logo);
    } else {
        Rect nr = mirrorX({col_x, cursor_y - 96.0f, static_cast<float>(H::COLUMN), 96.0f}, ctx.rtl);
        frame.text(nr, feed.hero.name, 76.0f, Weight::ExtraBold, kWhite, 2, Align::Start,
                   VAlign::Bottom, true, ctx.rtl, Role::Heading);
    }

    if (!feed.hero.badges.empty()) {
        drawBadges(frame,
                   static_cast<float>(H::X + H::WIDE - H::INSET) - 180.0f,
                   hero_r.bottom() - static_cast<float>(H::FOOT) - 34.0f, feed.hero.badges, ctx);
    }

    frame.popClip();

    // 2 px border (`HeroView.java:78`: `Ink.white(28)`).
    frame.strokeRect(hero_r, panel_r, paint::Ink::white(H::EDGE_SHARE),
                     static_cast<float>(H::EDGE), Role::None, 0);
}

void drawProfileMenuOverlay(Frame &frame, const streams::gate::ProfileMenu &menu,
                            const streams::gate::Person *current, const Context &ctx) {
    namespace P = paint::Profile;
    using Kind = streams::gate::ProfileMenu::EntryKind;

    // 55% black scrim over the dimmed browse screen (`ProfileMenu.kt:159`).
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::black(P::MENU_SCRIM_SHARE), Role::Scrim);

    const auto &entries = menu.entries();
    float pad = static_cast<float>(P::MENU_INSET);
    float line_h = static_cast<float>(P::MENU_LINE_HIGH);
    float card_h = pad * 2.0f + static_cast<float>(entries.size()) * line_h;
    Rect card_r = mirrorX({static_cast<float>(P::MENU_X), static_cast<float>(P::MENU_Y),
                           static_cast<float>(P::MENU_WIDE), card_h},
                          ctx.rtl);
    float panel_r = static_cast<float>(paint::Corner::panel());
    float inner_r = static_cast<float>(paint::Corner::inside(paint::Corner::panel(), P::MENU_INSET));

    frame.fillRect(card_r, panel_r, paint::Ink::PLATE, Role::Dialog);
    frame.strokeRect(card_r, panel_r, paint::Ink::white(14), 2.0f, Role::None);

    for (std::size_t i = 0; i < entries.size(); ++i) {
        int idx = static_cast<int>(i);
        bool on = (idx == menu.at());
        float ly = static_cast<float>(P::MENU_Y) + pad + static_cast<float>(i) * line_h;
        float lx = static_cast<float>(P::MENU_X) + pad;
        float lw = static_cast<float>(P::MENU_WIDE) - pad * 2.0f;
        Rect row_r = mirrorX({lx, ly, lw, line_h}, ctx.rtl);

        if (on) {
            frame.fillRect(row_r, inner_r, kWhite, Role::MenuItem, idx, true);
        }

        std::uint32_t fg = on ? paint::Ink::BACK : kWhite;
        const auto &e = entries[i];
        float face_x = lx + 16.0f;
        float face_y = ly + (line_h - static_cast<float>(P::MENU_FACE)) * 0.5f;
        float text_x = face_x + static_cast<float>(P::MENU_FACE) + 20.0f;
        float text_w = lx + lw - text_x - 16.0f;

        if (e.kind == Kind::Switch) {
            std::string_view p_name = current ? std::string_view(current->name) : std::string_view{};
            std::string_view p_pic =
                current ? std::string_view(current->picture) : std::string_view{};
            bool p_kids = current ? current->kids : false;
            drawFace(frame,
                     {face_x, face_y, static_cast<float>(P::MENU_FACE),
                      static_cast<float>(P::MENU_FACE)},
                     p_pic, p_name, p_kids, faceCorner(P::MENU_FACE), false, ctx.rtl, Role::Avatar,
                     idx);
            frame.text(mirrorX({text_x, ly + 14.0f, text_w, 34.0f}, ctx.rtl), p_name, 28.0f,
                       Weight::Bold, fg, 1, Align::Start, VAlign::Center, true, ctx.rtl,
                       on ? Role::None : Role::MenuItem, idx);
            frame.text(mirrorX({text_x, ly + 46.0f, text_w, 28.0f}, ctx.rtl),
                       word(ctx, "menu.switch"), 22.0f, Weight::Normal,
                       on ? paint::Ink::BACK : paint::Ink::MUTED, 1, Align::Start, VAlign::Center,
                       true, ctx.rtl);
        } else if (e.kind == Kind::Other) {
            drawFace(frame,
                     {face_x, face_y, static_cast<float>(P::MENU_FACE),
                      static_cast<float>(P::MENU_FACE)},
                     e.person.picture, e.person.name, e.person.kids, faceCorner(P::MENU_FACE),
                     false, ctx.rtl, Role::Avatar, idx);
            frame.text(mirrorX({text_x, ly, text_w, line_h}, ctx.rtl), e.person.name, 28.0f,
                       Weight::Normal, fg, 1, Align::Start, VAlign::Center, true, ctx.rtl,
                       on ? Role::None : Role::MenuItem, idx);
        } else {
            IconId ic = IconId::Gear;
            Span lbl_span{};
            if (e.kind == Kind::Settings) {
                ic = IconId::Gear;
                lbl_span = frame.intern(word(ctx, "menu.settings"));
            } else if (e.kind == Kind::Help) {
                ic = IconId::Question;
                lbl_span = frame.intern(word(ctx, "menu.help"));
            } else {
                ic = IconId::Leave;
                std::string_view brand =
                    ctx.brand.empty() ? streams::paint::brand::name : ctx.brand;
                lbl_span = frame.internFill(word(ctx, "menu.exit"), "{brand}", brand);
            }
            Rect ir = mirrorX({face_x + (P::MENU_FACE - 38.0f) * 0.5f,
                               ly + (line_h - 38.0f) * 0.5f, 38.0f, 38.0f},
                              ctx.rtl);
            frame.icon(ir, ic, fg, false, Role::Icon, idx);
            frame.textSpan(mirrorX({text_x, ly, text_w, line_h}, ctx.rtl), lbl_span, 28.0f,
                           Weight::Normal, fg, 1, Align::Start, VAlign::Center, true, ctx.rtl,
                           on ? Role::None : Role::MenuItem, idx);
        }
    }
}

} // namespace

void buildBrowseScene(Frame &frame, const BrowseView &view, const Context &ctx) {
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);
    if (view.place == nullptr) return;

    const auto &place = *view.place;
    const auto &feed = place.feed();
    Where where = place.where();

    float y_offset = 0.0f;
    if (view.rise_direction != 0 && view.rise_elapsed_ms < paint::Glide::RISE_MS) {
        y_offset = static_cast<float>(view.rise_direction) *
                   paint::Glide::remaining(view.rise_elapsed_ms);
    }

    // 1. TopBar.
    int top_focus = (where == Where::Top && view.profile_menu == nullptr) ? place.tab() : -1;
    drawTopBar(frame, feed, top_focus, ctx);

    // 2. Empty state when there is neither hero nor rows.
    if (!feed.has_hero && feed.rows.empty()) {
        std::string_view msg = !feed.empty.empty() ? std::string_view(feed.empty)
                                                   : word(ctx, "list.empty");
        if (!msg.empty()) {
            frame.text({200.0f, 480.0f, 1520.0f, 120.0f}, msg, 34.0f, Weight::Normal,
                       paint::Ink::MUTED, 2, Align::Center, VAlign::Center, true, ctx.rtl,
                       Role::Body);
        }
        if (view.profile_menu != nullptr) {
            drawProfileMenuOverlay(frame, *view.profile_menu, view.menu_person, ctx);
        }
        return;
    }

    // 3. Body: Hero view OR Open Row view.
    bool show_hero = (where == Where::Hero) || (where == Where::Top && feed.has_hero);
    if (show_hero && feed.has_hero) {
        int btn = (where == Where::Hero && view.profile_menu == nullptr) ? place.button() : -1;
        drawHero(frame, feed, view.story, btn, y_offset, ctx);
        if (const Feed::Row *first_row = feed.row(0)) {
            drawNextPeekingRow(frame, *first_row, place.columnOf(0), true, y_offset, ctx);
        }
    } else if (const Feed::Row *row = feed.row(place.row())) {
        bool row_focused = (where == Where::Row && view.profile_menu == nullptr);
        int at = place.column();
        bool ranked = row->ranked();

        // Row heading at (PAGE_EDGE, Row::NAME_Y = 146).
        frame.text(mirrorX({static_cast<float>(paint::Corner::PAGE_EDGE),
                            static_cast<float>(paint::Row::NAME_Y) + y_offset, 1200.0f, 44.0f},
                           ctx.rtl),
                   row->title, 32.0f, Weight::Bold, kWhite, 1, Align::Start, VAlign::Top, true,
                   ctx.rtl, Role::Heading);

        // Emit ONLY visible tiles in the open row using zero-alloc scratch buffer.
        auto &scratch = frame.tileScratch();
        paint::Rtl::rowPlacesInto(static_cast<int>(row->cards.size()), at, ctx.rtl, ranked,
                                  row_focused, scratch);

        // Pass 1: rank numerals + closed posters; Pass 2: open focused card on top.
        for (const auto &tp : scratch) {
            const Feed::Card *c = row->at(tp.index);
            if (!c || tp.open) continue;
            if (tp.rank > 0) {
                drawRankNumeral(frame, static_cast<float>(tp.rank_x),
                                static_cast<float>(tp.y) + y_offset, tp.rank);
            }
            drawClosedPoster(frame, *c,
                             {static_cast<float>(tp.x), static_cast<float>(tp.y) + y_offset,
                              static_cast<float>(tp.wide), static_cast<float>(tp.high)},
                             tp.index, tp.alpha_share, ctx);
        }
        for (const auto &tp : scratch) {
            const Feed::Card *c = row->at(tp.index);
            if (!c || !tp.open) continue;
            if (tp.rank > 0) {
                drawRankNumeral(frame, static_cast<float>(tp.rank_x),
                                static_cast<float>(tp.y) + y_offset, tp.rank);
            }
            drawOpenCard(frame, *c,
                         {static_cast<float>(tp.x), static_cast<float>(tp.y) + y_offset,
                          static_cast<float>(tp.wide), static_cast<float>(tp.high)},
                         tp.index, tp.outline, ctx);
        }

        // Open card's facts (y=728) and 2-line story (y=768, w=990).
        float text_x = static_cast<float>(ranked ? paint::Top10::LEAD : paint::Row::CARD_X);
        const Feed::Card *active_card = row->at(at);
        std::array<std::string_view, 4> fact_items{};
        std::size_t fact_n = 0;
        formatStoryFacts(frame, view.story, active_card, fact_items, fact_n);
        std::string_view age_lbl =
            view.story ? std::string_view(view.story->age_label) : std::string_view{};
        std::string_view age_tone =
            view.story ? std::string_view(view.story->age_tone) : std::string_view{};
        if (fact_n > 0 || !age_lbl.empty()) {
            drawFacts(frame, text_x, static_cast<float>(paint::Row::FACTS_Y) + y_offset,
                      static_cast<float>(paint::Row::STORY_WIDE), fact_items.data(), fact_n,
                      age_lbl, age_tone, ctx);
        }
        if (view.story != nullptr && !view.story->overview.empty()) {
            frame.text(mirrorX({text_x, static_cast<float>(paint::Row::STORY_Y) + y_offset,
                                static_cast<float>(paint::Row::STORY_WIDE), 92.0f},
                               ctx.rtl),
                       view.story->overview, 30.0f, Weight::Normal, paint::Ink::white(80),
                       paint::Row::STORY_LINES, Align::Start, VAlign::Top, true, ctx.rtl,
                       Role::Body);
        }

        // Peeking next row below open row (only if one exists).
        if (const Feed::Row *next_row = feed.row(place.row() + 1)) {
            drawNextPeekingRow(frame, *next_row, place.columnOf(place.row() + 1), false, y_offset,
                               ctx);
        }
    }

    // 4. Optional Profile Menu overlay.
    if (view.profile_menu != nullptr) {
        drawProfileMenuOverlay(frame, *view.profile_menu, view.menu_person, ctx);
    }
}

} // namespace streams::scene
