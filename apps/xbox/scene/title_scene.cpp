#include "title_scene.h"

#include <algorithm>
#include <array>
#include <cmath>

#include "parts.h"

namespace streams::scene {

namespace {

namespace TP = paint::TitlePage;

Span formatPlayLabel(Frame &frame, const streams::title::Detail &d, const Context &ctx) {
    if (!d.series()) {
        std::string_view k = d.has_resume ? "title.resume" : "common.play";
        return frame.intern(word(ctx, k));
    }
    std::int64_t ep = (d.has_resume && d.resume_episode && d.resume_number > 0) ? d.resume_number : 1;
    std::string_view k =
        (d.has_resume && d.resume_episode && d.resume_position_s > 0) ? "title.continue_episode"
                                                                      : "title.play_episode";
    Span n_span = frame.internInt(ep);
    return frame.internFill(word(ctx, k), "{n}", frame.view(n_span));
}

void drawReactions(Frame &frame, const streams::title::Summary &summary, const Context &ctx) {
    using Face = streams::title::Face;
    int focus = (summary.part() == streams::title::Part::Reactions) ? summary.face() : -1;

    static constexpr Face kFaces[3] = {Face::Down, Face::Up, Face::Love};
    static constexpr IconId kPlain[3] = {IconId::ThumbDown, IconId::ThumbUp, IconId::Love};
    static constexpr IconId kFilled[3] = {IconId::ThumbDownFilled, IconId::ThumbUpFilled,
                                          IconId::LoveFilled};
    static constexpr const char *kWordKeys[3] = {"player.down", "player.up", "player.love"};

    // Floating white tooltip pill above the focused reaction (`Reactions.kt:55-96`).
    if (focus >= 0 && focus < 3) {
        std::string_view lbl = word(ctx, kWordKeys[focus]);
        if (!lbl.empty()) {
            float center_x = static_cast<float>(TP::REACTIONS_X + focus * TP::REACTION_STEP +
                                                TP::REACTION_SIZE / 2);
            float pill_w = measureTextWidth(lbl, 24.0f, Weight::Bold) + 44.0f;
            float pill_x = std::max(static_cast<float>(paint::Corner::PAGE_EDGE),
                                    center_x - pill_w * 0.5f);
            Rect pr = mirrorX({pill_x, static_cast<float>(TP::REACTIONS_Y - 66), pill_w, 46.0f},
                              ctx.rtl);
            frame.fillRect(pr, 23.0f, kWhite, Role::Pill);
            frame.text(pr, lbl, 24.0f, Weight::Bold, paint::Ink::BACK, 1, Align::Center,
                       VAlign::Center, false, ctx.rtl);
        }
    }

    for (int i = 0; i < 3; ++i) {
        bool on = (i == focus);
        bool chosen = (summary.hasRating() && summary.rating() == kFaces[i]);
        float x = static_cast<float>(TP::REACTIONS_X + i * TP::REACTION_STEP);
        Rect cr = mirrorX({x, static_cast<float>(TP::REACTIONS_Y),
                           static_cast<float>(TP::REACTION_SIZE),
                           static_cast<float>(TP::REACTION_SIZE)},
                          ctx.rtl);
        if (on) {
            frame.fillRect(cr, TP::REACTION_SIZE * 0.5f, kWhite, Role::Button, i, true);
        }
        Rect ir{cr.x + (TP::REACTION_SIZE - 38.0f) * 0.5f,
                cr.y + (TP::REACTION_SIZE - 38.0f) * 0.5f, 38.0f, 38.0f};
        frame.icon(ir, chosen ? kFilled[i] : kPlain[i], on ? paint::Ink::BACK : kWhite, false,
                   on ? Role::Icon : Role::Button, i, false);
    }
}

void drawSummary(Frame &frame, const TitleSceneView &view, const Context &ctx) {
    const auto &title = *view.title;
    const auto &detail = title.detail();
    const auto &summary = title.summary();

    // 1. Full-screen TitleBackdrop + side & foot fades (`TitlePage.kt:52-53, 74-78`).
    if (!detail.backdrop.empty()) {
        frame.picture(CanvasRect, detail.backdrop, Crop::Cover, 0.0f, 1.0f, paint::Ink::BACK,
                      Role::Backdrop);
    }
    const GradientStop side_stops[2] = {{0.0f, paint::Ink::black(82)},
                                        {0.62f, paint::Ink::black(12)}};
    frame.linearGradient(CanvasRect, 0.0f, ctx.rtl ? 1.0f : 0.0f, 0.0f, ctx.rtl ? 0.0f : 1.0f, 0.0f,
                         side_stops, 2, Role::Scrim);
    const GradientStop foot_stops[2] = {{0.42f, 0u}, {0.92f, paint::Ink::BACK}};
    frame.linearGradient(CanvasRect, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, foot_stops, 2, Role::Scrim);

    // 2. Title Logo (max 600x200) or 76px ExtraBold name at (72, 26) (`TitlePage.kt:252-274`).
    if (!detail.logo.empty()) {
        Rect lr = mirrorX({static_cast<float>(TP::LOGO_X), static_cast<float>(TP::LOGO_Y), 600.0f,
                           static_cast<float>(TP::LOGO_HIGH)},
                          ctx.rtl);
        frame.picture(lr, detail.logo, Crop::Contain, 0.0f, 1.0f, 0u, Role::Logo);
    } else {
        Rect nr = mirrorX({static_cast<float>(TP::LOGO_X), static_cast<float>(TP::LOGO_Y), 900.0f,
                           static_cast<float>(TP::LOGO_HIGH)},
                          ctx.rtl);
        frame.text(nr, detail.name, 76.0f, Weight::ExtraBold, kWhite, 2, Align::Start,
                   VAlign::Bottom, true, ctx.rtl, Role::Heading);
    }

    // 3. Facts at (72, 244).
    drawTitleFacts(frame, detail, static_cast<float>(TP::LOGO_X), static_cast<float>(TP::FACTS_Y),
                   820.0f, ctx);

    // 4. Story overview at (72, 300, 820, max 3 lines) + cast/makers credits directly below.
    int story_lines = 0;
    if (!detail.overview.empty()) {
        float est_w = measureTextWidth(detail.overview, static_cast<float>(TP::STORY_TYPE),
                                       Weight::Normal);
        story_lines = std::clamp(
            static_cast<int>(std::ceil(est_w / static_cast<float>(TP::STORY_WIDE))), 1,
            TP::STORY_LINES);
        Rect sr = mirrorX({static_cast<float>(TP::LOGO_X), static_cast<float>(TP::STORY_Y),
                           static_cast<float>(TP::STORY_WIDE),
                           static_cast<float>(story_lines * TP::STORY_LINE + 4)},
                          ctx.rtl);
        frame.text(sr, detail.overview, static_cast<float>(TP::STORY_TYPE), Weight::Normal,
                   paint::Ink::white(85), TP::STORY_LINES, Align::Start, VAlign::Top, true,
                   ctx.rtl, Role::Body);
    }

    if (ctx.words != nullptr && (!detail.cast.empty() || !detail.made_by.empty())) {
        auto credits = summary.creditLines(*ctx.words, ctx.rtl, story_lines);
        for (int i = 0; i < static_cast<int>(credits.size()); ++i) {
            const auto &cl = credits[static_cast<std::size_t>(i)];
            frame.text({static_cast<float>(cl.x), static_cast<float>(cl.y),
                        static_cast<float>(cl.wide), static_cast<float>(cl.high)},
                       cl.text, static_cast<float>(cl.type_size), Weight::Normal, cl.color,
                       cl.max_lines, Align::Start, VAlign::Top, true, ctx.rtl, Role::Credit, i);
        }
    }

    // 5. Three Reactions at (90, 504).
    drawReactions(frame, summary, ctx);

    // 6. Vertical Action Menu at (72, 581, width 570).
    const auto &lines = summary.lines();
    std::array<MenuItem, 6> items{};
    std::size_t n = 0;
    Span play_span{};
    for (std::size_t i = 0; i < lines.size() && n < items.size(); ++i) {
        using Line = streams::title::Line;
        switch (lines[i]) {
        case Line::Play:
            play_span = formatPlayLabel(frame, detail, ctx);
            items[n++] = {frame.view(play_span), IconId::Play};
            break;
        case Line::Episodes:
            items[n++] = {word(ctx, "title.episodes_more"), IconId::Episodes};
            break;
        case Line::More:
            items[n++] = {word(ctx, "title.more_like"), IconId::Grid};
            break;
        case Line::List:
            items[n++] = {word(ctx, summary.inList() ? "list.added" : "list.add"),
                          summary.inList() ? IconId::Check : IconId::Plus};
            break;
        case Line::Remove:
            items[n++] = {word(ctx, "row.continue.remove"), IconId::Erase};
            break;
        }
    }
    if (view.show_remind_line && n < items.size()) {
        items[n++] = {word(ctx, view.reminded ? "remind.set" : "remind.me"),
                      view.reminded ? IconId::Check : IconId::Bell};
    }

    int menu_focus = (summary.part() == streams::title::Part::Menu) ? summary.line() : -1;
    drawMenu(frame, static_cast<float>(TP::LOGO_X), static_cast<float>(TP::MENU_Y),
             static_cast<float>(TP::MENU_WIDE), items.data(), n, menu_focus, -1, ctx.rtl);
}

void drawMoreLike(Frame &frame, const streams::title::Title &title, const Context &ctx) {
    const auto &detail = title.detail();
    const auto *posters = const_cast<streams::title::Title &>(title).posters();
    int focus = posters ? posters->at() : 0;

    // 4-across poster grid at (566, 232) (`MoreLike.kt:61`).
    drawPosterGrid(frame, detail.more, focus, static_cast<float>(paint::Grid::LEFT), 232.0f, ctx);

    // Left title + facts column (`MoreLike.kt:63-74`).
    float name_h = detail.name.size() > 26 ? 132.0f : 72.0f;
    frame.text(mirrorX({static_cast<float>(paint::Corner::PAGE_EDGE), 70.0f, 440.0f, name_h},
                       ctx.rtl),
               detail.name, 56.0f, Weight::ExtraBold, kWhite, 3, Align::Start, VAlign::Top, true,
               ctx.rtl, Role::Heading);
    drawTitleFacts(frame, detail, static_cast<float>(paint::Corner::PAGE_EDGE), 70.0f + name_h + 20.0f,
                   440.0f, ctx);

    // "More Like This" heading at (566, 150) (`MoreLike.kt:75`).
    frame.text(mirrorX({static_cast<float>(paint::Grid::LEFT), 150.0f, 1200.0f, 52.0f}, ctx.rtl),
               word(ctx, "title.more_like"), 40.0f, Weight::Normal, kWhite, 1, Align::Start,
               VAlign::Top, true, ctx.rtl, Role::Heading);
}

} // namespace

void drawTitleFacts(Frame &frame, const streams::title::Detail &detail, float logical_x,
                    float logical_y, float max_w, const Context &ctx) {
    std::array<std::string_view, 3> items{};
    std::size_t n = 0;
    if (!detail.genres.empty()) items[n++] = detail.genres[0];
    if (detail.year > 0) {
        items[n++] = frame.view(frame.internInt(detail.year));
    }
    if (!detail.seasons.empty()) {
        std::int64_t sc = static_cast<std::int64_t>(detail.seasons.size());
        Span ss = frame.internInt(sc);
        items[n++] = frame.view(frame.internJoin(frame.view(ss), sc == 1 ? " Season" : " Seasons"));
    } else if (detail.runtime_min > 0) {
        std::int64_t h = detail.runtime_min / 60;
        std::int64_t m = detail.runtime_min % 60;
        if (h > 0 && m > 0) {
            Span hs = frame.internInt(h);
            Span ms = frame.internInt(m);
            Span p1 = frame.internJoin3(frame.view(hs), h == 1 ? " hour " : " hours ",
                                        frame.view(ms));
            items[n++] = frame.view(frame.internJoin(frame.view(p1),
                                                     m == 1 ? " minute" : " minutes"));
        } else if (h > 0) {
            Span hs = frame.internInt(h);
            items[n++] = frame.view(frame.internJoin(frame.view(hs), h == 1 ? " hour" : " hours"));
        } else {
            Span ms = frame.internInt(m);
            items[n++] = frame.view(frame.internJoin(frame.view(ms),
                                                     m == 1 ? " minute" : " minutes"));
        }
    }
    drawFacts(frame, logical_x, logical_y, max_w, items.data(), n, detail.age_label,
              detail.age_tone, ctx);
}

void buildTitleScene(Frame &frame, const TitleSceneView &view, const Context &ctx) {
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);
    if (view.title == nullptr) return;

    if (view.title->page() == streams::title::Page::More) {
        drawMoreLike(frame, *view.title, ctx);
    } else {
        drawSummary(frame, view, ctx);
    }
}

void buildReminderScene(Frame &frame, const ReminderSceneView &view, const Context &ctx) {
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);

    constexpr float sub_edge = static_cast<float>(paint::Corner::SUB_EDGE);
    constexpr float head_w = static_cast<float>(paint::Ref::W - 2 * paint::Corner::SUB_EDGE);
    frame.text(mirrorX({sub_edge, 74.0f, head_w, 56.0f}, ctx.rtl), view.title_name, 44.0f,
               Weight::Bold, kWhite, 1, Align::Start, VAlign::Top, true, ctx.rtl, Role::Heading);
    if (!view.coming_words.empty()) {
        frame.text(mirrorX({sub_edge, 148.0f, head_w, 42.0f}, ctx.rtl), view.coming_words, 30.0f,
                   Weight::Normal, paint::Ink::MUTED, 1, Align::Start, VAlign::Top, true, ctx.rtl,
                   Role::Body);
    }

    constexpr float first_y = 203.0f; // ReminderView.FIRST = 178 + 25
    constexpr float poster_w = 311.0f;
    constexpr float poster_h = 504.0f;
    float card_r = static_cast<float>(paint::Corner::card());
    Rect pr = mirrorX({sub_edge, first_y, poster_w, poster_h}, ctx.rtl);
    frame.fillRect(pr, card_r, paint::Ink::RAISED, Role::Card);
    if (!view.poster_url.empty()) {
        frame.picture(pr, view.poster_url, Crop::Cover, card_r, 1.0f, paint::Ink::RAISED);
    }

    MenuItem lines[2] = {
        {word(ctx, view.reminded ? "remind.set" : "remind.me"),
         view.reminded ? IconId::Check : IconId::Bell},
        {word(ctx, "common.back"), IconId::Back},
    };
    drawMenu(frame, sub_edge + poster_w + 25.0f, first_y, 440.0f, lines, 2, view.focus, -1,
             ctx.rtl);
}

} // namespace streams::scene
