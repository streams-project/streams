#include "gate_scene.h"

#include <algorithm>
#include <array>
#include <string>
#include <vector>

#include "parts.h"

namespace streams::scene {

namespace {

namespace P = paint::Profile;

void drawPinBoxes(Frame &frame, float top_y, int count, int at, const auto &digit_fn) {
    constexpr float box_sz = 96.0f;
    constexpr float gap = 16.0f;
    float total_w = static_cast<float>(count) * box_sz + static_cast<float>(std::max(0, count - 1)) * gap;
    float start_x = (static_cast<float>(paint::Ref::W) - total_w) * 0.5f;
    float r = static_cast<float>(paint::Corner::field());

    for (int i = 0; i < count; ++i) {
        bool on = (i == at);
        Rect box{start_x + static_cast<float>(i) * (box_sz + gap), top_y, box_sz, box_sz};
        frame.fillRect(box, r, on ? kWhite : paint::Ink::RAISED, Role::KeyCap, i, on);
        Span d = frame.internInt(digit_fn(i));
        frame.textSpan(box, d, 48.0f, Weight::Bold, on ? paint::Ink::BACK : kWhite, 1,
                       Align::Center, VAlign::Center, false, false);
    }
}

void drawProfileCard(Frame &frame, const streams::gate::Person &person, std::string_view display_name,
                     bool show_caret, std::string_view under, bool rtl) {
    constexpr float large = 300.0f;
    drawFace(frame, {1237.0f, 336.0f, large, large}, person.picture, person.name, person.kids,
             faceCorner(large), false, rtl, Role::Avatar, 0);

    Rect name_box = mirrorX({1085.0f, 676.0f, 600.0f, 52.0f}, rtl);
    if (show_caret) {
        float text_w = measureTextWidth(display_name, 40.0f, Weight::Medium);
        float group_w = text_w + 6.0f;
        float gx = name_box.x + (name_box.w - group_w) * 0.5f;
        if (!display_name.empty()) {
            frame.text({gx, name_box.y, text_w + 2.0f, name_box.h}, display_name, 40.0f,
                       Weight::Medium, kWhite, 1, Align::Start, VAlign::Center, true, false,
                       Role::Body);
        }
        frame.fillRect({gx + text_w + 3.0f, name_box.y + 4.0f, 3.0f, 44.0f}, 0.0f, kWhite);
    } else if (!display_name.empty()) {
        frame.text(name_box, display_name, 40.0f, Weight::Medium, kWhite, 1, Align::Center,
                   VAlign::Center, true, rtl, Role::Body);
    }

    if (!under.empty()) {
        frame.text(mirrorX({1085.0f, 748.0f, 600.0f, 44.0f}, rtl), under, 30.0f, Weight::Normal,
                   paint::Ink::MUTED, 2, Align::Center, VAlign::Top, true, rtl, Role::Body);
    }
}

void drawChooser(Frame &frame, const GateView &view, const Context &ctx) {
    const auto &gate = *view.gate;
    const auto &people = gate.people();

    // 1. Featured backdrop on the right (`ProfileFeature.kt`: x=480, w=1440, h=1080).
    if (view.feature != nullptr && !view.feature->name.empty()) {
        const auto &feat = *view.feature;
        Rect bg_r = mirrorX({static_cast<float>(P::FEATURE_X), 0.0f,
                             static_cast<float>(paint::Ref::W - P::FEATURE_X),
                             static_cast<float>(paint::Ref::H)},
                            ctx.rtl);
        if (!feat.backdrop.empty()) {
            frame.picture(bg_r, feat.backdrop, Crop::Cover, 0.0f, 1.0f, paint::Ink::BACK,
                          Role::Backdrop);
        }
        const GradientStop left_fade[2] = {{0.0f, paint::Ink::BACK}, {0.45f, 0u}};
        frame.linearGradient(bg_r, 0.0f, ctx.rtl ? 1.0f : 0.0f, 0.0f, ctx.rtl ? 0.0f : 1.0f, 0.0f,
                             left_fade, 2, Role::Scrim);
        const GradientStop foot_fade[2] = {{0.6f, 0u}, {1.0f, paint::Ink::dim(paint::Ink::BACK, 78)}};
        frame.linearGradient(bg_r, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f, foot_fade, 2, Role::Scrim);

        // Bottom-right feature logo/name + line/tags (`ProfileFeature.kt:79-112`).
        std::string line_str;
        std::string_view sub = view.feature_tags;
        if (sub.empty() && ctx.words != nullptr && !feat.line_kind.empty() && feat.line_kind != "none") {
            line_str = feat.lineText(*ctx.words, std::string(ctx.language), std::string(ctx.today));
            sub = line_str;
        }
        float bottom_y = static_cast<float>(paint::Ref::H) - 52.0f;
        if (!sub.empty()) {
            Rect tag_r = mirrorX({static_cast<float>(paint::Ref::W) - 64.0f - 900.0f,
                                  bottom_y - 36.0f, 900.0f, 36.0f},
                                 ctx.rtl);
            frame.text(tag_r, sub, 26.0f, Weight::Normal, paint::Ink::white(85), 1, Align::End,
                       VAlign::Bottom, true, ctx.rtl, Role::Body);
            bottom_y -= 46.0f;
        }
        if (!feat.logo.empty()) {
            Rect logo_r = mirrorX({static_cast<float>(paint::Ref::W) - 64.0f - 540.0f,
                                   bottom_y - 160.0f, 540.0f, 160.0f},
                                  ctx.rtl);
            frame.picture(logo_r, feat.logo, Crop::Contain, 0.0f, 1.0f, 0u, Role::Logo);
        } else {
            Rect title_r = mirrorX({static_cast<float>(paint::Ref::W) - 64.0f - 900.0f,
                                    bottom_y - 130.0f, 900.0f, 130.0f},
                                   ctx.rtl);
            frame.text(title_r, feat.name, 56.0f, Weight::ExtraBold, kWhite, 2, Align::End,
                       VAlign::Bottom, true, ctx.rtl, Role::Heading);
        }
    }

    // 2. Top-left brand mark + "Choose a Profile" (`Profiles.kt:162-171`).
    {
        Rect mark_r = mirrorX({static_cast<float>(P::MARK_X) + (200.0f - 68.0f) * 0.5f,
                               static_cast<float>(P::MARK_Y), 68.0f, 68.0f},
                              ctx.rtl);
        Span mark_url = ctx.server.empty() ? Span{} : frame.internJoin(ctx.server, "/mark.svg");
        frame.pictureSpan(mark_r, mark_url, Crop::Contain, 0.0f, 1.0f, 0u, Role::BrandMark);
        Rect choose_r = mirrorX({static_cast<float>(P::MARK_X) - 40.0f,
                                 static_cast<float>(P::MARK_Y) + 76.0f, 280.0f, 36.0f},
                                ctx.rtl);
        frame.text(choose_r, word(ctx, "profiles.choose"), 24.0f, Weight::Medium, kWhite, 1,
                   Align::Center, VAlign::Top, false, ctx.rtl, Role::Heading);
    }

    // 3. Profile column clipped to y=168..1080 (`Profiles.kt:172-186`).
    Rect col_clip = mirrorX({0.0f, static_cast<float>(P::COLUMN_Y), 720.0f,
                             static_cast<float>(paint::Ref::H - P::COLUMN_Y)},
                            ctx.rtl);
    frame.pushClip(col_clip, 0.0f);

    int at = gate.at();
    bool pencil = gate.pencil();
    int scroll_rows = std::max(0, at - 3);
    float y = static_cast<float>(P::COLUMN_Y) - static_cast<float>(scroll_rows) * 156.0f;

    for (int i = 0; i < static_cast<int>(people.size()); ++i) {
        const auto &person = people[static_cast<std::size_t>(i)];
        bool on = (i == at);
        float size = static_cast<float>(on ? P::FACE_LARGE : P::FACE_SMALL);
        float left = static_cast<float>(on ? P::FACE_LARGE_X : P::FACE_SMALL_X);

        // Cull rows completely outside the clip band.
        if (y + size >= static_cast<float>(P::COLUMN_Y) && y <= static_cast<float>(paint::Ref::H)) {
            if (on) {
                Rect pr = mirrorX({static_cast<float>(P::PENCIL_X), y + 67.0f,
                                   static_cast<float>(P::PENCIL_SIZE),
                                   static_cast<float>(P::PENCIL_SIZE)},
                                  ctx.rtl);
                if (pencil) {
                    frame.fillRect(pr, P::PENCIL_SIZE * 0.5f, kWhite, Role::Button, i, true);
                }
                Rect pi{pr.x + (P::PENCIL_SIZE - 30.0f) * 0.5f,
                        pr.y + (P::PENCIL_SIZE - 30.0f) * 0.5f, 30.0f, 30.0f};
                frame.icon(pi, IconId::Pencil, pencil ? paint::Ink::BACK : paint::Ink::MUTED, false,
                           Role::Icon, i, false);
            }

            float face_r = faceCorner(size);
            drawFace(frame, {left, y, size, size}, person.picture, person.name, person.kids, face_r,
                     false, ctx.rtl, Role::Avatar, i);

            if (person.kids) {
                std::string_view kids_badge = word(ctx, "profile.badge.kids");
                if (!kids_badge.empty()) {
                    float fsz = on ? 18.0f : 14.0f;
                    float bw = measureTextWidth(kids_badge, fsz, Weight::ExtraBold) + 16.0f;
                    float bh = fsz + 8.0f;
                    Rect br = mirrorX({left + size - 8.0f - bw, y + size - 8.0f - bh, bw, bh},
                                      ctx.rtl);
                    frame.fillRect(br, static_cast<float>(paint::Corner::chip()),
                                   paint::Ink::black(72), Role::Badge);
                    frame.text(br, kids_badge, fsz, Weight::ExtraBold, kWhite, 1, Align::Center,
                               VAlign::Center, false, ctx.rtl);
                }
            }

            if (on && !pencil) {
                frame.strokeRect(mirrorX({left, y, size, size}, ctx.rtl), face_r, kWhite,
                                 static_cast<float>(P::FACE_BORDER), Role::FocusRing, i, true);
            }

            if (on) {
                float name_w = std::min(280.0f, measureTextWidth(person.name, 40.0f, Weight::Bold) + 8.0f);
                Rect nr = mirrorX({static_cast<float>(P::NAME_X), y + 74.0f, name_w, 50.0f}, ctx.rtl);
                frame.text(nr, person.name, 40.0f, Weight::Bold, kWhite, 1, Align::Start,
                           VAlign::Center, true, ctx.rtl, Role::Body, i);
                if (person.has_pin) {
                    Rect lr = mirrorX({static_cast<float>(P::NAME_X) + name_w + 12.0f, y + 83.0f,
                                       32.0f, 32.0f},
                                      ctx.rtl);
                    frame.icon(lr, IconId::Locked, paint::Ink::MUTED, false, Role::Icon, i);
                }
            }
        }
        y += size + static_cast<float>(P::ROW_GAP);
    }

    if (gate.canAdd()) {
        int add_idx = static_cast<int>(people.size());
        bool on = (at == add_idx);
        float size = static_cast<float>(on ? P::FACE_LARGE : P::FACE_SMALL);
        float left = static_cast<float>(on ? P::FACE_LARGE_X : P::FACE_SMALL_X);
        if (y + size >= static_cast<float>(P::COLUMN_Y) && y <= static_cast<float>(paint::Ref::H)) {
            float face_r = faceCorner(size);
            Rect box = mirrorX({left, y, size, size}, ctx.rtl);
            frame.fillRect(box, face_r, paint::Ink::RAISED, Role::Button, add_idx, false);
            float isz = on ? 64.0f : 44.0f;
            frame.icon({box.x + (size - isz) * 0.5f, box.y + (size - isz) * 0.5f, isz, isz},
                       IconId::Plus, kWhite, false, Role::Icon, add_idx);
            if (on) {
                frame.strokeRect(box, face_r, kWhite, static_cast<float>(P::FACE_BORDER),
                                 Role::FocusRing, add_idx, true);
                Rect nr = mirrorX({static_cast<float>(P::NAME_X), y + 74.0f, 280.0f, 50.0f}, ctx.rtl);
                frame.text(nr, word(ctx, "profile.add"), 40.0f, Weight::Bold, kWhite, 1,
                           Align::Start, VAlign::Center, true, ctx.rtl, Role::Body, add_idx);
            }
        }
    }

    frame.popClip();
}

void drawPinStep(Frame &frame, const streams::gate::Gate &gate, const Context &ctx) {
    const auto *panel = gate.panel();
    const auto *person = gate.on();
    if (!panel || !person) return;

    float face_x = (static_cast<float>(paint::Ref::W) - static_cast<float>(P::FACE_LARGE)) * 0.5f;
    drawFace(frame, {face_x, 180.0f, static_cast<float>(P::FACE_LARGE),
                     static_cast<float>(P::FACE_LARGE)},
             person->picture, person->name, person->kids, faceCorner(P::FACE_LARGE), false, false,
             Role::Avatar, 0);

    frame.text({260.0f, 398.0f, 1400.0f, 68.0f}, person->name, 56.0f, Weight::ExtraBold, kWhite, 1,
               Align::Center, VAlign::Top, true, ctx.rtl, Role::Heading);

    std::string_view prompt = word(ctx, "profile.pin.enter");
    float boxes_y = 502.0f;
    if (!prompt.empty()) {
        frame.text({260.0f, 478.0f, 1400.0f, 42.0f}, prompt, 30.0f, Weight::Normal,
                   paint::Ink::MUTED, 1, Align::Center, VAlign::Top, true, ctx.rtl, Role::Body);
        boxes_y = 556.0f;
    }

    drawPinBoxes(frame, boxes_y, panel->digits(), panel->at(),
                 [&](int i) { return panel->digit(i); });

    if (panel->refused()) {
        frame.text({260.0f, boxes_y + 124.0f, 1400.0f, 44.0f}, word(ctx, panel->refusedKey()),
                   30.0f, Weight::Normal, paint::Ink::MUTED, 2, Align::Center, VAlign::Top, true,
                   ctx.rtl, Role::Body);
    }
}

void drawAddStep(Frame &frame, const streams::gate::AddProfile &adder, const Context &ctx) {
    using AddStep = streams::gate::AddProfile::AddStep;

    streams::gate::Person preview;
    preview.name = adder.previewName();
    preview.kids = adder.previewKids();

    if (adder.step() == AddStep::Name) {
        drawPageHead(frame, word(ctx, "profile.add"), word(ctx, "profile.add.help"), ctx.rtl);
        drawKeyboard(frame, static_cast<float>(paint::Corner::SUB_EDGE), 302.0f, adder.keys(),
                     word(ctx, "common.cancel"), word(ctx, "common.next"), true, ctx.rtl);
        std::string_view ref = adder.refused() ? word(ctx, adder.refusedKey()) : std::string_view{};
        drawProfileCard(frame, preview, adder.keys().text(), true, ref, ctx.rtl);
    } else {
        drawPageHead(frame, word(ctx, "profile.add"), word(ctx, "profile.add.kids"), ctx.rtl);
        MenuItem lines[2] = {
            {word(ctx, "profile.add.kids.no"), IconId::None},
            {word(ctx, "profile.add.kids.yes"), IconId::None},
        };
        drawMenu(frame, static_cast<float>(paint::Corner::SUB_EDGE - 36), 397.0f, 460.0f, lines, 2,
                 adder.kidsAt(), -1, ctx.rtl);
        drawProfileCard(frame, preview, adder.keys().text(), false, {}, ctx.rtl);
    }
}

void drawEditStep(Frame &frame, const streams::gate::EditProfile &ed, const Context &ctx) {
    using EditStep = streams::gate::EditProfile::EditStep;
    const auto &person = ed.person();
    std::string_view ref = ed.refused() ? word(ctx, ed.refusedKey()) : std::string_view{};

    switch (ed.step()) {
    case EditStep::Menu:
    case EditStep::Delete: {
        bool asking = ed.askingDelete();
        std::string_view help =
            !ref.empty() ? ref : word(ctx, asking ? "profile.delete.ask" : "profile.edit.help");
        drawPageHead(frame, word(ctx, "profile.edit"), help, ctx.rtl);

        if (asking) {
            MenuItem ask_lines[2] = {
                {word(ctx, "profile.delete"), IconId::None},
                {word(ctx, "common.cancel"), IconId::None},
            };
            drawMenu(frame, static_cast<float>(paint::Corner::SUB_EDGE - 36), 397.0f, 395.0f,
                     ask_lines, 2, ed.deleteAt(), -1, ctx.rtl);
        } else {
            auto steps = ed.menuLines();
            std::array<MenuItem, 6> items{};
            std::size_t n = std::min(steps.size(), items.size());
            for (std::size_t i = 0; i < n; ++i) {
                switch (steps[i]) {
                case EditStep::Name:
                    items[i] = {word(ctx, "profile.name"), IconId::Person};
                    break;
                case EditStep::Icon:
                    items[i] = {word(ctx, "profile.icon"), IconId::User};
                    break;
                case EditStep::Language:
                    items[i] = {word(ctx, "profile.language"), IconId::Language};
                    break;
                case EditStep::Lock:
                    items[i] = {word(ctx, person.has_pin ? "profile.lock.remove" : "profile.lock"),
                                person.has_pin ? IconId::LockOpen : IconId::Locked};
                    break;
                case EditStep::Delete:
                    items[i] = {word(ctx, "profile.delete"), IconId::None};
                    break;
                default:
                    break;
                }
            }
            drawMenu(frame, static_cast<float>(paint::Corner::SUB_EDGE), 397.0f, 395.0f,
                     items.data(), n, ed.onDonePill() ? -1 : ed.menuAt(), -1, ctx.rtl);

            if (ctx.words != nullptr) {
                auto note = ed.ageNote(*ctx.words);
                if (!note.chip.empty()) {
                    float chip_w = measureTextWidth(note.chip, 24.0f, Weight::Bold) + 20.0f;
                    Rect cr = mirrorX({157.0f, static_cast<float>(note.top_ref), chip_w, 34.0f},
                                      ctx.rtl);
                    frame.fillRect(cr, static_cast<float>(paint::Corner::chip()),
                                   paint::Ink::white(20), Role::Badge);
                    frame.text(cr, note.chip, 24.0f, Weight::Bold, kWhite, 1, Align::Center,
                               VAlign::Center, false, ctx.rtl);
                }
                if (!note.help.empty()) {
                    frame.text(mirrorX({157.0f, static_cast<float>(note.top_ref + 48), 900.0f,
                                        42.0f},
                                       ctx.rtl),
                               note.help, 30.0f, Weight::Normal, kWhite, 1, Align::Start,
                               VAlign::Top, true, ctx.rtl, Role::Body);
                }
            }

            drawLowPill(frame, 897.0f, word(ctx, "common.done"), ed.onDonePill(), ctx.rtl,
                        static_cast<std::int32_t>(n));
        }

        std::string lang = ed.languageName();
        drawProfileCard(frame, person, person.name, false, lang, ctx.rtl);
        break;
    }
    case EditStep::Name: {
        drawPageHead(frame, word(ctx, "profile.edit"), word(ctx, "profile.name.help"), ctx.rtl);
        drawKeyboard(frame, static_cast<float>(paint::Corner::SUB_EDGE), 302.0f, ed.nameKeys(),
                     word(ctx, "common.cancel"), word(ctx, "common.done"), true, ctx.rtl);
        drawProfileCard(frame, person, ed.nameKeys().text(), true, ref, ctx.rtl);
        break;
    }
    case EditStep::Icon: {
        // Avatar rows clipped to y = 260..1080 (`PictureRows.kt`).
        const auto &rows = ed.avatarRows();
        const auto &focus = ed.iconFocus();
        float card_r = static_cast<float>(paint::Corner::card());
        frame.pushClip({0.0f, static_cast<float>(streams::gate::pic::FirstY),
                        static_cast<float>(paint::Ref::W),
                        static_cast<float>(paint::Ref::H - streams::gate::pic::FirstY)},
                       0.0f);
        float scroll_y = static_cast<float>(focus.row() * streams::gate::pic::Down);
        for (int r = 0; r < static_cast<int>(rows.size()); ++r) {
            float ry = static_cast<float>(streams::gate::pic::FirstY + r * streams::gate::pic::Down) -
                       scroll_y;
            if (ry + streams::gate::pic::Tile < streams::gate::pic::FirstY ||
                ry > paint::Ref::H) {
                continue; // Off-screen avatar row culled.
            }
            frame.text(mirrorX({90.0f, ry + 94.0f, 300.0f, 80.0f}, ctx.rtl),
                       rows[static_cast<std::size_t>(r)].label, 30.0f, Weight::Normal, kWhite, 2,
                       Align::Center, VAlign::Top, true, ctx.rtl, Role::Heading, r);

            int col_at = focus.column(r);
            const auto &pics = rows[static_cast<std::size_t>(r)].pictures;
            int first_c = std::max(0, col_at - 1);
            int last_c = std::min(static_cast<int>(pics.size()) - 1,
                                  col_at + streams::gate::pic::Ahead);
            for (int c = first_c; c <= last_c; ++c) {
                float px = static_cast<float>(streams::gate::pic::FirstX) +
                           static_cast<float>(c - col_at) *
                               static_cast<float>(streams::gate::pic::Across);
                Rect tr = mirrorX({px, ry, static_cast<float>(streams::gate::pic::Tile),
                                   static_cast<float>(streams::gate::pic::Tile)},
                                  ctx.rtl);
                if (!tr.intersects(CanvasRect)) continue;
                Span url = ctx.server.empty()
                               ? frame.intern(pics[static_cast<std::size_t>(c)])
                               : frame.internJoin(ctx.server, pics[static_cast<std::size_t>(c)]);
                bool on = (r == focus.row() && c == col_at);
                frame.pictureSpan(tr, url, Crop::Cover, card_r, 1.0f, paint::Ink::RAISED,
                                  Role::Tile, r * 100 + c, on);
                if (on) {
                    frame.strokeRect(tr, card_r, kWhite, 4.0f, Role::FocusRing, r * 100 + c, true);
                }
            }
        }
        frame.popClip();

        drawPageHead(frame, word(ctx, "profile.edit"),
                     !ref.empty() ? ref : word(ctx, "profile.icon.help"), ctx.rtl);
        // ProfileCorner (`ProfileCard.kt:46-62`).
        frame.text(mirrorX({1085.0f, 70.0f, 550.0f, 122.0f}, ctx.rtl), person.name, 34.0f,
                   Weight::Medium, kWhite, 1, Align::End, VAlign::Center, true, ctx.rtl,
                   Role::Body);
        drawFace(frame, {1665.0f, 70.0f, 122.0f, 122.0f}, person.picture, person.name, person.kids,
                 faceCorner(122.0f), false, ctx.rtl, Role::Avatar, 0);
        break;
    }
    case EditStep::Language: {
        drawPageHead(frame, word(ctx, "profile.language"),
                     !ref.empty() ? ref : word(ctx, "profile.language.help"), ctx.rtl);
        const auto &picker = ed.languagePicker();
        std::vector<std::string_view> labels;
        labels.reserve(picker.options().size());
        for (const auto &opt : picker.options()) labels.push_back(opt.name);
        drawTickGrid(frame, labels, picker.ticked(), picker.onCancel() ? -1 : picker.at(), ctx.rtl);
        drawLowPill(frame, 900.0f, word(ctx, "common.cancel"), picker.onCancel(), ctx.rtl,
                    picker.cancelAt());
        break;
    }
    case EditStep::Lock: {
        const auto &lock = ed.lockFlow();
        using LockStep = streams::gate::EditLock::LockStep;
        if (lock.step() == LockStep::Password) {
            std::string_view title_k =
                person.has_pin ? "profile.lock.remove" : "profile.lock";
            drawPageHead(frame, word(ctx, title_k), word(ctx, "profile.lock.password.help"),
                         ctx.rtl);
            drawKeyboard(frame, static_cast<float>(paint::Corner::SUB_EDGE), 302.0f, lock.keys(),
                         word(ctx, "common.cancel"), word(ctx, "common.next"), true, ctx.rtl);
            std::string dots = lock.bullets();
            std::string_view err = lock.refused() ? word(ctx, "error.sign_in") : std::string_view{};
            drawProfileCard(frame, person, dots, true, err, ctx.rtl);
        } else {
            std::string_view help_k = lock.step() == LockStep::First ? "profile.lock.pin.help"
                                                                     : "profile.lock.confirm.help";
            drawPageHead(frame, word(ctx, "profile.lock"), word(ctx, help_k), ctx.rtl);
            float face_x =
                (static_cast<float>(paint::Ref::W) - static_cast<float>(P::FACE_LARGE)) * 0.5f;
            drawFace(frame, {face_x, 240.0f, static_cast<float>(P::FACE_LARGE),
                             static_cast<float>(P::FACE_LARGE)},
                     person.picture, person.name, person.kids, faceCorner(P::FACE_LARGE), false,
                     false, Role::Avatar, 0);
            frame.text({260.0f, 458.0f, 1400.0f, 68.0f}, person.name, 56.0f, Weight::ExtraBold,
                       kWhite, 1, Align::Center, VAlign::Top, true, ctx.rtl, Role::Heading);
            drawPinBoxes(frame, 566.0f, lock.digits(), lock.at(),
                         [&](int i) { return lock.digit(i); });
            if (lock.mismatch()) {
                frame.text({260.0f, 690.0f, 1400.0f, 44.0f}, word(ctx, "profile.lock.mismatch"),
                           30.0f, Weight::Normal, paint::Ink::MUTED, 1, Align::Center, VAlign::Top,
                           true, ctx.rtl, Role::Body);
            }
        }
        break;
    }
    }
}

} // namespace

void buildGateScene(Frame &frame, const GateView &view, const Context &ctx) {
    frame.fillRect(CanvasRect, 0.0f, paint::Ink::BACK, Role::Background);
    if (view.gate == nullptr) return;

    switch (view.gate->step()) {
    case streams::gate::Step::Chooser:
        drawChooser(frame, view, ctx);
        break;
    case streams::gate::Step::Pin:
        drawPinStep(frame, *view.gate, ctx);
        break;
    case streams::gate::Step::Add:
        if (view.gate->adder() != nullptr) drawAddStep(frame, *view.gate->adder(), ctx);
        break;
    case streams::gate::Step::Edit:
        if (view.gate->editor() != nullptr) drawEditStep(frame, *view.gate->editor(), ctx);
        break;
    }
}

} // namespace streams::scene
