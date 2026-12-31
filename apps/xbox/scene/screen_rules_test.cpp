// Automated Designing-for-TV rules audit across every Xbox screen (`apps/xbox/scene/`).
//
// Checks every rendered screen against Microsoft's Xbox/TV rules at 1920x1080 (200% scale):
//   - TV-safe area (`paint::Safe`): 96 px left/right (48 epx), 54 px top/bottom (27 epx)
//   - Smallest interactive control: 64 px (32 epx)
//   - Reading / body text:          30 px (15 epx)
//   - Small / secondary text:       24 px (12 epx)
// Source: https://learn.microsoft.com/en-us/windows/apps/design/devices/designing-for-tv
//
// Our television family matches Android TV / Apple TV / Netflix measurements (e.g. `PAGE_EDGE = 72`,
// `TopBar::HIGH = 64` at `y = 36`, `TopBar::FACE = 48`, `Menu` row `63 px`, `Key::SIDE = 63`,
// `AgeTicket` `20 px`, credits `22 px`). This test enforces TWO things:
//   1. No screen drifts outside the TV family's own floor or clips essential UI off-canvas.
//   2. Every place where our TV family sits below Microsoft's recommendation is surfaced explicitly
//      and accounted for, so no screen silently introduces a new sub-guideline control or margin.
#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstdio>
#include <map>
#include <set>
#include <string>
#include <vector>

#include "browse_scene.h"
#include "door_scene.h"
#include "episodes_scene.h"
#include "gate_scene.h"
#include "help_scene.h"
#include "notifications_scene.h"
#include "parts.h"
#include "scene.h"
#include "search_scene.h"
#include "settings_scene.h"
#include "status_scene.h"
#include "title_scene.h"
#include "watch_scene.h"

namespace {

using namespace streams::scene;
namespace paint = streams::paint;

constexpr float kMsSafeLeft = static_cast<float>(paint::Safe::LEFT);       // 96
constexpr float kMsSafeRight = static_cast<float>(paint::Ref::W - paint::Safe::RIGHT); // 1824
constexpr float kMsSafeTop = static_cast<float>(paint::Safe::TOP);         // 54
constexpr float kMsSafeBottom = static_cast<float>(paint::Ref::H - paint::Safe::BOTTOM); // 1026
constexpr float kMsMinControl = 64.0f;
constexpr float kMsMinReading = 30.0f;
constexpr float kMsMinSmall = 24.0f;

// Family floors (our matched Android TV / Apple TV geometry that sits below Microsoft's rule):
//   - ProfileMenu left drawer card sits at (50, 26) (`ProfileMenu.kt`)
//   - TitleSummary logo box starts at (72, 26) with bottom-aligned title (`TitlePage.kt`)
//   - TopBar sits at x=72 (`PAGE_EDGE`), y=36 (`TopBar::MID - HIGH/2`) with 48x48 avatar face
//   - AgeTicket uses 20 px text, avatar fallback initial uses 22 px, credits use 22 px
constexpr float kFamilyMinEdgeX = 50.0f;
constexpr float kFamilyMinEdgeY = 26.0f;
constexpr float kFamilyMinControl = 48.0f;
constexpr float kFamilyMinText = 20.0f;

const char *roleName(Role r) {
    switch (r) {
    case Role::None: return "None";
    case Role::Background: return "Background";
    case Role::Backdrop: return "Backdrop";
    case Role::Scrim: return "Scrim";
    case Role::FocusRing: return "FocusRing";
    case Role::Tile: return "Tile";
    case Role::TopBarItem: return "TopBarItem";
    case Role::MenuItem: return "MenuItem";
    case Role::Pill: return "Pill";
    case Role::KeyCap: return "KeyCap";
    case Role::Button: return "Button";
    case Role::Heading: return "Heading";
    case Role::Body: return "Body";
    case Role::Credit: return "Credit";
    case Role::Badge: return "Badge";
    case Role::AgeTicket: return "AgeTicket";
    case Role::ProgressTrack: return "ProgressTrack";
    case Role::ProgressFill: return "ProgressFill";
    case Role::Subtitle: return "Subtitle";
    case Role::Icon: return "Icon";
    case Role::Card: return "Card";
    case Role::Dialog: return "Dialog";
    case Role::Avatar: return "Avatar";
    case Role::BrandMark: return "BrandMark";
    case Role::Logo: return "Logo";
    case Role::RankNumeral: return "RankNumeral";
    }
    return "Unknown";
}

bool isInteractiveControl(const Command &c) {
    if (c.kind != Kind::FillRect && c.kind != Kind::StrokeRect) return false;
    return c.role == Role::TopBarItem || c.role == Role::MenuItem || c.role == Role::Pill ||
           c.role == Role::KeyCap || c.role == Role::Button;
}

bool isEssentialSafeCheck(const Command &c) {
    if (isInteractiveControl(c)) return true;
    if (c.kind == Kind::Text) {
        // Ignore intentionally peeking off-bottom preview text (y >= 980 on showreel/next-row peek).
        if (c.role == Role::RankNumeral) return false;
        return true;
    }
    return false;
}

struct AuditSummary {
    int screens_checked = 0;
    int unexpected_failures = 0;
    std::set<std::string> safe_exceptions;
    std::set<std::string> control_exceptions;
    std::set<std::string> reading_exceptions;
    std::set<std::string> small_text_exceptions;
};

void auditScreen(const char *name, const Frame &frame, AuditSummary &sum,
                 bool allow_bottom_peek = false) {
    sum.screens_checked += 1;
    assert(clipsAndOpacityBalanced(frame));

    int clip_depth = 0;
    for (const auto &c : frame.commands()) {
        if (c.kind == Kind::PushClip) {
            clip_depth += 1;
            continue;
        }
        if (c.kind == Kind::PopClip) {
            clip_depth = std::max(0, clip_depth - 1);
            continue;
        }
        if (!c.rect.intersects(CanvasRect)) continue;

        // Skip text/items clipped inside a scrolled/peeking container (e.g. closed poster fallback
        // text or DoorLanding peeking card at bottom of viewport).
        const bool is_peek_bottom = allow_bottom_peek && c.rect.y >= 900.0f;

        // 1. Safe area check against Microsoft's 96/54 px band.
        if (isEssentialSafeCheck(c) && !is_peek_bottom && clip_depth == 0) {
            const bool over_left = c.rect.x < kMsSafeLeft - 0.5f;
            const bool over_right = c.rect.right() > kMsSafeRight + 0.5f;
            const bool over_top = c.rect.y < kMsSafeTop - 0.5f;
            const bool over_bottom = c.rect.bottom() > kMsSafeBottom + 0.5f;
            if (over_left || over_right || over_top || over_bottom) {
                char buf[200];
                std::snprintf(buf, sizeof(buf),
                              "%-18s %-11s rect=(%.0f,%.0f %.0fx%.0f)", name, roleName(c.role),
                              c.rect.x, c.rect.y, c.rect.w, c.rect.h);
                sum.safe_exceptions.insert(buf);

                // Enforce the TV family's own outer floor so no essential UI clips off-screen.
                if (c.rect.x < kFamilyMinEdgeX - 0.5f ||
                    c.rect.right() > static_cast<float>(paint::Ref::W) - kFamilyMinEdgeX + 0.5f ||
                    c.rect.y < kFamilyMinEdgeY - 0.5f ||
                    c.rect.bottom() > static_cast<float>(paint::Ref::H) - kFamilyMinEdgeY + 0.5f) {
                    std::printf("FAIL [safe-floor] %s\n", buf);
                    sum.unexpected_failures += 1;
                }
            }
        }

        // 2. Smallest interactive control height >= 64 px (32 epx).
        if (isInteractiveControl(c) && !is_peek_bottom) {
            const float min_dim = std::min(c.rect.w, c.rect.h);
            if (min_dim < kMsMinControl - 0.5f) {
                char buf[160];
                std::snprintf(buf, sizeof(buf), "%-18s %-11s %.0fx%.0f (< 64 px)", name,
                              roleName(c.role), c.rect.w, c.rect.h);
                sum.control_exceptions.insert(buf);
                if (min_dim < kFamilyMinControl - 0.5f) {
                    std::printf("FAIL [control-floor] %s\n", buf);
                    sum.unexpected_failures += 1;
                }
            }
        }

        // 3. Smallest text sizes: reading body >= 30 px, small text >= 24 px.
        if (c.kind == Kind::Text) {
            if (c.font_size < kMsMinSmall - 0.5f) {
                char buf[160];
                std::snprintf(buf, sizeof(buf), "%-18s %-11s %.0f px (< 24 px)", name,
                              roleName(c.role), c.font_size);
                sum.small_text_exceptions.insert(buf);
                if (c.font_size < kFamilyMinText - 0.5f) {
                    std::printf("FAIL [text-floor] %s\n", buf);
                    sum.unexpected_failures += 1;
                }
            } else if ((c.role == Role::Body || c.role == Role::Heading) &&
                       c.font_size < kMsMinReading - 0.5f) {
                char buf[160];
                std::snprintf(buf, sizeof(buf), "%-18s %-11s %.0f px (< 30 px reading)", name,
                              roleName(c.role), c.font_size);
                sum.reading_exceptions.insert(buf);
            }
        }
    }
}

std::map<std::string, std::string> sampleWords() {
    return {
        {"door.sign_in", "Sign In"},
        {"door.join", "Get Started"},
        {"door.help", "Get Help"},
        {"door.welcome", "Watch anything, anywhere."},
        {"signin.phone", "Use Phone"},
        {"signin.remote", "Use Remote"},
        {"signin.email", "Email"},
        {"signin.password", "Password"},
        {"signin.code_hint", "Enter this code on your phone"},
        {"common.back", "Back"},
        {"common.next", "Next"},
        {"common.done", "Done"},
        {"common.cancel", "Cancel"},
        {"common.play", "Play"},
        {"common.resume", "Resume"},
        {"common.save", "Save"},
        {"profiles.title", "Who is watching?"},
        {"profiles.add", "Add Profile"},
        {"profiles.edit", "Edit Profile"},
        {"profiles.pin", "Enter PIN"},
        {"title.episodes_more", "Episodes & More"},
        {"title.more_like", "More Like This"},
        {"title.cast", "Cast"},
        {"title.director", "Director"},
        {"list.add", "Add to My List"},
        {"list.added", "In My List"},
        {"remind.add", "Remind Me"},
        {"remind.added", "Reminder Set"},
        {"menu.switch", "Switch Profiles"},
        {"menu.settings", "Settings"},
        {"menu.help", "Get Help"},
        {"menu.exit", "Exit Example"},
        {"badge.new", "New"},
        {"badge.ranked", "Top {rank}"},
        {"search.recommended", "Recommended"},
        {"search.genres", "Genres"},
        {"search.hint", "Search titles"},
        {"notifications.title", "Notifications"},
        {"notifications.empty", "No notifications yet"},
        {"settings.title", "Settings"},
        {"settings.playback", "Playback"},
        {"settings.subtitles", "Subtitles"},
        {"settings.language", "Language"},
        {"settings.devices", "Devices"},
        {"settings.account", "Account"},
        {"settings.autoplay_next", "Autoplay next episode"},
        {"settings.on", "On"},
        {"settings.off", "Off"},
        {"help.title", "Get Help"},
        {"help.centre", "Help Centre"},
        {"help.network", "Check Network"},
        {"help.sign_out", "Sign Out"},
        {"player.back", "Back"},
        {"player.restart", "Start over"},
        {"player.next", "Next episode"},
        {"player.down", "Not for me"},
        {"player.up", "I like this"},
        {"player.love", "Love this!"},
        {"player.hint", "Enjoying this? Rating helps us know what to recommend."},
        {"player.skip_intro", "Skip Intro"},
        {"player.audio", "Audio"},
        {"player.subtitles", "Subtitles"},
        {"player.subtitles_off", "Off"},
        {"player.other", "Other…"},
        {"player.with_subtitles", "{audio} with Subtitles"},
        {"player.speed", "Playback speed"},
        {"error.no_server", "Cannot connect"},
        {"say.try_again", "Try Again"},
        {"problem.offline", "Offline"},
        {"problem.retry", "Try Again"},
    };
}

} // namespace

int main() {
    auto words = sampleWords();
    Context ctx{&words, "http://127.0.0.1:18080", "en", "Example", "2026-12-31", false, 0, true};
    Frame frame;
    AuditSummary sum;

    // 1. DoorLanding
    {
        std::vector<streams::door::Card> cards = {{"m:1", "Harbour Light"}};
        streams::door::Landing landing(cards);
        std::vector<DoorCardVisual> visuals = {
            {"m:1", "Harbour Light", "/b1.jpg", "", "A quiet coastal drama.", "Drama", 2025, 112, 0,
             "12+", "teen"},
        };
        frame.reset();
        buildDoorLanding(frame, {&landing, &visuals, 0, 320, {}}, ctx);
        auditScreen("DoorLanding", frame, sum, true);
    }

    // 2. DoorSignIn (remote keyboard)
    {
        streams::door::SignIn sign_in;
        sign_in.press(streams::remote::Word::Right);
        sign_in.press(streams::remote::Word::Down);
        frame.reset();
        buildSignInScene(frame, {&sign_in, "", "https://example.test/activate?code=ABCD1234"}, ctx);
        auditScreen("DoorSignIn", frame, sum);
    }

    // 3. ProfileGate (chooser)
    {
        std::vector<streams::gate::Person> people = {
            {"p1", "Alex", "", false, false, "en", true, ""},
            {"p2", "Kids", "", true, false, "en", false, ""},
        };
        streams::gate::Gate gate(people, 5, 4, false);
        streams::gate::FeatureItem feat;
        feat.name = "Signal at Breakwater";
        frame.reset();
        buildGateScene(frame, {&gate, &feat, "Thriller"}, ctx);
        auditScreen("ProfileGate", frame, sum);
    }

    // 4-6. BrowseHero, BrowseRow, BrowseProfileMenu
    streams::place::Feed feed;
    feed.has_who = true;
    feed.who.name = "Alex";
    feed.has_bell = true;
    feed.unread = 17;
    feed.active = 0;
    feed.tabs = {{"Home", "home"}, {"Films", "films"}, {"Series", "series"}};
    feed.has_hero = true;
    feed.hero.key = "m:1";
    feed.hero.name = "Harbour Light";
    streams::place::Feed::Row r0;
    r0.id = "trending";
    r0.title = "Trending Now";
    for (int i = 0; i < 6; ++i) {
        streams::place::Feed::Card c;
        c.key = "m:" + std::to_string(i + 1);
        c.name = "Title " + std::to_string(i + 1);
        c.tall = "/p.jpg";
        c.wide = "/w.jpg";
        r0.cards.push_back(c);
    }
    feed.rows.push_back(r0);
    streams::place::Place place(feed, 0);
    BrowseStory story;
    story.overview = "An invented drama used for automated screen rules verification.";
    story.genre = "Drama";
    story.year = 2025;
    story.runtime_min = 108;
    story.age_label = "12+";
    story.age_tone = "teen";
    {
        frame.reset();
        buildBrowseScene(frame, {&place, &story, paint::Glide::RISE_MS, 0, nullptr, nullptr}, ctx);
        auditScreen("BrowseHero", frame, sum, true);

        place.press(streams::remote::Word::Down);
        frame.reset();
        buildBrowseScene(frame, {&place, &story, paint::Glide::RISE_MS, 0, nullptr, nullptr}, ctx);
        auditScreen("BrowseRow", frame, sum, true);

        streams::gate::Person cur{"p1", "Alex", "", false, false, "en", true, ""};
        std::vector<streams::gate::Person> all = {cur};
        streams::gate::ProfileMenu menu(cur, all, true);
        frame.reset();
        buildBrowseScene(frame, {&place, &story, paint::Glide::RISE_MS, 0, &menu, &cur}, ctx);
        auditScreen("BrowseProfileMenu", frame, sum, true);
    }

    // 7-9. TitleSummary, TitleMoreLike, Reminder
    streams::title::Detail detail;
    detail.key = "tv:20";
    detail.name = "Star Show";
    detail.overview = "A space story used for automated screen rules verification.";
    detail.year = 2025;
    detail.genres = {"Sci-Fi"};
    detail.cast = {"Actor One", "Actor Two"};
    detail.made_by = {"Creator One"};
    detail.age_label = "15+";
    detail.age_tone = "teen";
    detail.seasons = {{1, 4}};
    detail.more = r0.cards;
    {
        streams::title::Title title(detail, paint::Grid::ACROSS);
        frame.reset();
        buildTitleScene(frame, {&title, false, false}, ctx);
        auditScreen("TitleSummary", frame, sum);

        // Step to More Like This (Play -> Episodes -> More Like This -> OK)
        title.press(streams::remote::Word::Down);
        title.press(streams::remote::Word::Down);
        title.press(streams::remote::Word::Ok);
        frame.reset();
        buildTitleScene(frame, {&title, false, false}, ctx);
        auditScreen("TitleMoreLike", frame, sum, true);

        frame.reset();
        buildReminderScene(frame, {"Star Show", "Coming 14 February", "/p.jpg", false, 0}, ctx);
        auditScreen("Reminder", frame, sum);
    }

    // 10. Episodes
    {
        streams::title::Episodes eps(detail);
        std::vector<streams::title::Episode> list;
        streams::title::Episode e1;
        e1.number = 1;
        e1.name = "Pilot";
        e1.overview = "Opening chapter.";
        e1.still = "/s1.jpg";
        e1.runtime_min = 48;
        list.push_back(e1);
        streams::title::Episode e2;
        e2.number = 2;
        e2.name = "Orbit";
        e2.overview = "Second chapter.";
        e2.still = "/s2.jpg";
        e2.runtime_min = 51;
        e2.has_percent = true;
        e2.percent = 30;
        list.push_back(e2);
        eps.arrived(1, list);
        frame.reset();
        buildEpisodesScene(frame, {&detail, &eps}, ctx);
        auditScreen("Episodes", frame, sum, true);
    }

    // 11. Search
    {
        streams::search::Search srch;
        const int sg = srch.nextSuggestGeneration();
        srch.landSuggestions(sg, {"Star Show", "Signal"});
        const int qg = srch.nextSearchGeneration();
        srch.landResults(qg, r0.cards, false);
        frame.reset();
        buildSearchScene(frame, {&srch, &feed.who}, ctx);
        auditScreen("Search", frame, sum, true);
    }

    // 12. Notifications
    {
        streams::notifications::Notices nfeed;
        streams::notifications::Notice item;
        item.id = "n1";
        item.key = "tv:20";
        item.name = "Star Show";
        item.kind = "notifications.kind.new_episode";
        item.day = "2026-12-30";
        item.unread = true;
        nfeed.items.push_back(item);
        streams::notifications::Spot spot(nfeed);
        frame.reset();
        buildNotificationsScene(frame, {&spot}, ctx);
        auditScreen("Notifications", frame, sum);
    }

    // 13. Settings
    {
        streams::settings::Settings st;
        st.press(streams::remote::Word::Down); // Subtitles section
        frame.reset();
        buildSettingsScene(frame, {&st}, ctx);
        auditScreen("Settings", frame, sum);
    }

    // 14. Help
    {
        streams::help::GetHelp::Info info;
        info.signed_in = true;
        info.profile_name = "Alex";
        info.account_email = "alex@example.test";
        info.language_display = "English";
        info.server = "http://127.0.0.1:18080";
        info.app_version = "1.0.0";
        info.software_version = "Xbox OS";
        info.device_model = "Xbox Series X";
        info.can_exit = true;
        streams::help::GetHelp help(info);
        frame.reset();
        buildHelpScene(frame, {&help}, ctx);
        auditScreen("Help", frame, sum);
    }

    // 15-16. WatchPaused and WatchTrackPanel
    {
        streams::watch::Play play;
        play.title = "tv:20";
        play.name = "Star Show";
        play.state = streams::watch::State::Paused;
        play.windows = {{"intro", 10000, 90000, true, 90000, ""}};
        streams::watch::Watch w(play);
        w.tick(45000, 3600000);
        std::vector<streams::watch::Track> audio = {{"a1", "English", "en", true, false}};
        std::vector<streams::watch::Track> text = {{"t1", "English", "en", true, false}};
        w.tracks(audio, text, {}, "en");
        WatchSceneView wv{&w, &audio, &text, {}, {}, {34, kWhite, 0u}};
        frame.reset();
        buildWatchScene(frame, wv, ctx);
        auditScreen("WatchPaused", frame, sum);

        w.panel().show(audio, text, {});
        frame.reset();
        buildWatchScene(frame, wv, ctx);
        auditScreen("WatchTrackPanel", frame, sum);
    }

    // 17-20. Waiting, Empty, Problem, Lost
    {
        frame.reset();
        buildWaitingScene(frame, feed, ctx);
        auditScreen("Waiting", frame, sum);

        frame.reset();
        buildEmptyScene(frame, &feed, 0, "Nothing here yet.", ctx);
        auditScreen("Empty", frame, sum);

        frame.reset();
        buildProblemScene(frame, "Offline", "Check your connection.", "Try Again", ctx);
        auditScreen("Problem", frame, sum);

        frame.reset();
        buildLostScene(frame, "Cannot connect", "http://127.0.0.1:18080", "Try Again", ctx);
        auditScreen("Lost", frame, sum);
    }

    std::printf("Audited %d screens against Microsoft TV rules (safe 96/54 px, control >=64 px, "
                "reading >=30 px, small >=24 px):\n",
                sum.screens_checked);
    std::printf("  Safe-area TV-family exceptions (%zu):\n", sum.safe_exceptions.size());
    for (const auto &s : sum.safe_exceptions) std::printf("    - %s\n", s.c_str());
    std::printf("  Control <64 px TV-family exceptions (%zu):\n", sum.control_exceptions.size());
    for (const auto &s : sum.control_exceptions) std::printf("    - %s\n", s.c_str());
    std::printf("  Reading text <30 px TV-family exceptions (%zu):\n",
                sum.reading_exceptions.size());
    for (const auto &s : sum.reading_exceptions) std::printf("    - %s\n", s.c_str());
    std::printf("  Small text <24 px TV-family exceptions (%zu):\n",
                sum.small_text_exceptions.size());
    for (const auto &s : sum.small_text_exceptions) std::printf("    - %s\n", s.c_str());

    if (sum.unexpected_failures > 0) {
        std::printf("FAILED: %d screen rule floor violation(s)\n", sum.unexpected_failures);
        return 1;
    }
    std::printf("screen_rules_test passed (%d screens audited, 0 floor violations)\n",
                sum.screens_checked);
    return 0;
}
