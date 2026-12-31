// Generates 1920x1080 Xbox preview PNGs and side-by-side Android TV vs Xbox comparison sheets
// into the evidence directory for visual verification of every screen.
#include <filesystem>
#include <fstream>
#include <iostream>
#include <map>
#include <string>
#include <vector>

#include "../scene/browse_scene.h"
#include "../scene/door_scene.h"
#include "../scene/episodes_scene.h"
#include "../scene/gate_scene.h"
#include "../scene/help_scene.h"
#include "../scene/notifications_scene.h"
#include "../scene/parts.h"
#include "../scene/scene.h"
#include "../scene/search_scene.h"
#include "../scene/settings_scene.h"
#include "../scene/status_scene.h"
#include "../scene/title_scene.h"
#include "../scene/watch_scene.h"
#include "brand_shape.h"
#include "mac_painter.h"

namespace {

using namespace streams::scene;

// Minimal flat JSON string-map parser for `strings/*.json` (avoids pulling Contract.hpp).
std::map<std::string, std::string> loadWords(const std::string &path) {
    std::ifstream in(path);
    std::string s((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
    std::map<std::string, std::string> out;
    std::size_t i = 0;
    auto skipWs = [&]() {
        while (i < s.size() && (s[i] == ' ' || s[i] == '\t' || s[i] == '\r' || s[i] == '\n')) ++i;
    };
    auto readStr = [&](std::string &dst) -> bool {
        skipWs();
        if (i >= s.size() || s[i] != '"') return false;
        ++i;
        dst.clear();
        while (i < s.size() && s[i] != '"') {
            if (s[i] == '\\' && i + 1 < s.size()) {
                ++i;
                if (s[i] == 'n') dst.push_back('\n');
                else if (s[i] == 't') dst.push_back('\t');
                else dst.push_back(s[i]);
            } else {
                dst.push_back(s[i]);
            }
            ++i;
        }
        if (i < s.size() && s[i] == '"') {
            ++i;
            return true;
        }
        return false;
    };
    skipWs();
    if (i < s.size() && s[i] == '{') ++i;
    while (i < s.size()) {
        skipWs();
        if (i >= s.size() || s[i] == '}') break;
        std::string k, v;
        if (!readStr(k)) break;
        skipWs();
        if (i < s.size() && s[i] == ':') ++i;
        if (!readStr(v)) break;
        out[k] = v;
        skipWs();
        if (i < s.size() && s[i] == ',') ++i;
    }
    return out;
}

std::string g_only_prefix;

void renderAndSheet(const Frame &frame, const std::string &out_dir, const std::string &ref_dir,
                    const std::string &slug, const std::string &ref_file,
                    const std::string &title) {
    if (!g_only_prefix.empty() && slug.rfind(g_only_prefix, 0) != 0) return;
    std::string raw_png = out_dir + "/raw-" + slug + ".png";
    std::string sheet_png = out_dir + "/" + slug + "-sheet.png";
    if (!streams::preview::renderPng(frame, raw_png)) {
        std::cerr << "failed to render " << raw_png << "\n";
        std::exit(1);
    }
    std::string ref_path = ref_file.empty() ? std::string() : (ref_dir + "/" + ref_file);
    if (!streams::preview::composeSheet(ref_path, raw_png, sheet_png, title)) {
        std::cerr << "failed to compose sheet " << sheet_png << "\n";
        std::exit(1);
    }
    std::cout << "  wrote " << sheet_png << "\n";
}

} // namespace

int main(int argc, char **argv) {
    std::string words_path = argc > 1 ? argv[1] : "strings/en.json";
    std::string out_dir = argc > 2 ? argv[2] : ".notes/dec29-night/evidence/xbox-screens";
    std::string ref_dir = argc > 3 ? argv[3] : ".notes/streams-client-readiness/screenshots";
    if (argc > 4) g_only_prefix = argv[4];

    std::filesystem::create_directories(out_dir);
    auto words = loadWords(words_path);
    const std::string brand_str(streams::paint::brand::name);
    const std::string my_brand_tab = "My " + brand_str;
    Context ctx{&words, "http://127.0.0.1:18080", "en", brand_str, "2026-12-30", false, 0};
    Frame frame;

    // 1. Door — Landing
    {
        std::vector<streams::door::Card> cards = {{"mv:1", "Vellin Compbel"}};
        std::vector<DoorCardVisual> visuals = {{
            "mv:1",
            "Vellin Compbel",
            "",
            "",
            "An invented story about Vellin Compbel that only exists for tests of this server.",
            "Action",
            1977,
            100,
            0,
            "12+",
            "teen",
        }};
        streams::door::Landing landing(cards);
        frame.reset();
        buildDoorLanding(frame, {&landing, &visuals, 0, 320, {}}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "01-door-landing", "gtv-01-door.png",
                       "01 · Door — Landing");
    }

    // 2. Door — Sign In (Phone)
    {
        streams::door::SignIn si;
        si.setPhone(streams::door::PhoneState::Ready, "http://127.0.0.1:18080/activate", "XHQCGZHC");
        frame.reset();
        buildSignInScene(frame, {&si, {}, "http://127.0.0.1:18080/activate?code=XHQCGZHC"}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "02-door-signin-phone", "gtv-02-signin.png",
                       "02 · Door — Sign In (Phone)");
    }

    // 3. Door — Sign In (Remote + Keyboard)
    {
        streams::door::SignIn si;
        si.press(streams::remote::Word::Right);
        si.press(streams::remote::Word::Down);
        si.keys().hold("viewer@streams.local");
        frame.reset();
        buildSignInScene(frame, {&si, {}, {}}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "02b-door-signin-remote", "",
                       "02b · Door — Sign In (Remote Keyboard)");
    }

    // 4. Profile Gate — Chooser
    {
        std::vector<streams::gate::Person> people = {
            {"p1", "Test", "", false, false, "en", true, ""},
            {"p2", "Kids", "", true, false, "en", false, ""},
        };
        streams::gate::FeatureItem feat;
        feat.key = "mv:1";
        feat.name = "Norric Orchcot";
        streams::gate::Gate gate(people, 5, 4, false);
        frame.reset();
        buildGateScene(frame, {&gate, &feat, "Crime"}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "03-gate-chooser", "gtv-03-profiles.png",
                       "03 · Profile Gate — Chooser");

        // Sub-states: Edit Menu & PIN panel & Add Profile
        gate.press(streams::remote::Word::Left);
        gate.press(streams::remote::Word::Ok);
        frame.reset();
        buildGateScene(frame, {&gate, nullptr, {}}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "03b-gate-edit", "",
                       "03b · Profile Gate — Edit Profile");
    }

    // 5. Browse — Home Hero, Open Row, Profile Menu
    {
        streams::place::Feed feed;
        feed.has_who = true;
        feed.who.name = "Test";
        feed.has_bell = true;
        feed.unread = 0;
        feed.active = 0;
        feed.server = "http://127.0.0.1:18080";
        feed.tabs = {{"Home", "home"},           {"Series", "series"}, {"Films", "films"},
                     {"New & Popular", "new"},   {"Games", "games"},   {my_brand_tab, "list"}};
        feed.has_hero = true;
        feed.hero.key = "mv:hero";
        feed.hero.name = "Copsun Lanbel";

        streams::place::Feed::Row r0;
        r0.id = "picked";
        r0.title = "Drama Evenings";
        r0.kind = "row";
        for (const char *n : {"Coptor Orchfel", "Quilin Complom", "Amvex Compjar", "Vellin Compbel",
                              "Norric Orchcot", "Pappen Meadjar"}) {
            streams::place::Feed::Card c;
            c.key = std::string("mv:") + n;
            c.name = n;
            r0.cards.push_back(c);
        }
        feed.rows.push_back(r0);

        streams::place::Feed::Row r1;
        r1.id = "comedy";
        r1.title = "Comedy Evenings";
        r1.kind = "row";
        for (int i = 0; i < 6; ++i) {
            streams::place::Feed::Card c;
            c.key = "mv:c" + std::to_string(i);
            c.name = "Comedy " + std::to_string(i + 1);
            r1.cards.push_back(c);
        }
        feed.rows.push_back(r1);

        streams::place::Place place(feed, 0);

        BrowseStory hero_story;
        hero_story.overview =
            "An invented story about Copsun Lanbel that only exists for tests of this server.";
        hero_story.genre = "History";
        hero_story.year = 1980;
        hero_story.runtime_min = 100;
        hero_story.age_label = "12+";
        hero_story.age_tone = "teen";

        frame.reset();
        buildBrowseScene(frame, {&place, &hero_story, 320, 0, nullptr, nullptr}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "04-browse-home", "gtv-04-home.png",
                       "04 · Browse — Home Hero");

        // Open Row view
        feed.rows[0].title = "Picked for You Today";
        place.arrived(feed);
        place.press(streams::remote::Word::Down);
        BrowseStory row_story;
        row_story.overview =
            "An invented story about Coptor Orchfel that only exists for tests of this server.";
        row_story.genre = "Romance";
        row_story.year = 1986;
        row_story.runtime_min = 45;
        row_story.age_label = "TV-14";
        row_story.age_tone = "teen";
        frame.reset();
        buildBrowseScene(frame, {&place, &row_story, 320, 0, nullptr, nullptr}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "04b-browse-row", "gtv-after-browse-row.png",
                       "04b · Browse — Open Row");

        // Profile Menu overlay over Hero
        place.press(streams::remote::Word::Up);
        streams::gate::Person cur{"p2", "Kids", "", true, false, "en", false, ""};
        std::vector<streams::gate::Person> all = {
            cur,
            {"p1", "Test", "", false, false, "en", true, ""},
        };
        streams::gate::ProfileMenu menu(cur, all, true);
        menu.press(streams::remote::Word::Down);
        frame.reset();
        buildBrowseScene(frame, {&place, &hero_story, 320, 0, &menu, &cur}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "04c-browse-profile-menu", "gtv-10-settings.png",
                       "04c · Browse — Profile Menu Overlay");
    }

    // 6. Title Page — Summary, More Like This, Reminder
    {
        streams::title::Detail detail;
        detail.key = "mv:pappen";
        detail.name = "Pappen Meadjar";
        detail.overview =
            "An invented story about Pappen Meadjar that only exists for tests of this server.";
        detail.genres = {"Drama"};
        detail.year = 2023;
        detail.runtime_min = 100;
        detail.age_label = "15+";
        detail.age_tone = "adult";
        for (int i = 0; i < 8; ++i) {
            streams::place::Feed::Card c;
            c.key = "mv:m" + std::to_string(i);
            c.name = "Title " + std::to_string(i + 1);
            detail.more.push_back(c);
        }

        streams::title::Title title(detail, streams::paint::Grid::ACROSS);
        frame.reset();
        buildTitleScene(frame, {&title, false, false}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "05-title-summary", "gtv-05-title.png",
                       "05 · Title Page — Summary");

        detail.name = "Amtor Orchbel";
        detail.genres = {"Action"};
        detail.year = 2001;
        detail.runtime_min = 45;
        detail.age_label = "TV-14";
        detail.age_tone = "teen";
        streams::title::Title ml(detail, streams::paint::Grid::ACROSS);
        ml.press(streams::remote::Word::Down);
        ml.press(streams::remote::Word::Ok);
        frame.reset();
        buildTitleScene(frame, {&ml, false, false}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "05b-title-morelike", "gtv-15b-morelike-fixed.png",
                       "05b · Title Page — More Like This");

        frame.reset();
        buildReminderScene(frame, {"Coming Horizon", "Arriving 14 January", "", false, 0}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "05c-title-reminder", "",
                       "05c · Title Page — Reminder Panel");
    }

    // 7. Episodes
    {
        streams::title::Detail detail;
        detail.key = "tv:twin";
        detail.name = "Twin Series";
        detail.genres = {"Comedy"};
        detail.year = 2020;
        detail.age_label = "All";
        detail.age_tone = "clear";
        detail.seasons = {{1, 2}};

        streams::title::Episodes eps(detail);
        eps.arrived(1, {
            {1, "First Episode", "", "It begins.", false, 0, 45},
            {2, "Second Episode", "", "It goes on.", false, 0, 44},
        });
        frame.reset();
        buildEpisodesScene(frame, {&detail, &eps}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "06-episodes", "gtv-after-episodes-real.png",
                       "06 · Episodes");
    }

    // 8. Search
    {
        streams::search::Search s;
        s.setNav({{"Home", "home"},           {"Series", "series"}, {"Films", "films"},
                  {"New & Popular", "new"},   {"Games", "games"},   {my_brand_tab, "list"}},
                 {}, "Test", false, 0);
        s.setText("a");
        int sg = s.nextSuggestGeneration();
        s.landSuggestions(sg, {"Amtor Meadfel", "Ammor Lanmir", "Amzal Statgan", "Amsun Compard",
                               "Amber Orchlom"});
        std::vector<streams::place::Feed::Card> res;
        for (const char *n : {"Amtor Meadfel", "Ammor Lanmir", "Amzal Statgan", "Amsun Compard",
                              "Amber Orchlom", "Amwyn", "Ampen", "Amvex"}) {
            streams::place::Feed::Card c;
            c.key = std::string("mv:") + n;
            c.name = n;
            res.push_back(c);
        }
        int qg = s.nextSearchGeneration();
        s.landResults(qg, res, false);
        streams::place::Feed::Who who{"Test", "", false};
        frame.reset();
        buildSearchScene(frame, {&s, &who}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "07-search", "gtv-08-search.png",
                       "07 · Search");
    }

    // 9. Notifications (empty + populated)
    {
        streams::notifications::Notices empty_feed;
        streams::notifications::Spot empty_spot(empty_feed);
        frame.reset();
        buildNotificationsScene(frame, {&empty_spot}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "08-notifications-empty",
                       "gtv-14-notifications.png", "08 · Notifications (Empty)");

        streams::notifications::Notices feed;
        feed.items = {
            {"n1", "tv:1", "Twin Series — Season 2", "", "notification.new_season", "2026-12-28",
             true},
            {"n2", "mv:2", "Copsun Lanbel", "", "notification.reminder_live", "2026-12-20", false},
        };
        streams::notifications::Spot spot(feed);
        frame.reset();
        buildNotificationsScene(frame, {&spot}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "08b-notifications-list", "",
                       "08b · Notifications (Populated)");
    }

    // 10. Settings (Subtitles + Live Preview)
    {
        streams::settings::Settings st("en");
        st.setLanguages({{"en", "English", false}, {"ar", "العربية", true}, {"fr", "Français", false}});
        st.press(streams::remote::Word::Down, words); // Languages
        st.press(streams::remote::Word::Down, words); // Subtitles
        st.press(streams::remote::Word::Right, words);
        frame.reset();
        buildSettingsScene(frame, {&st}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "09-settings-subtitles", "tv-settings-1920x1080.png",
                       "09 · Settings — Subtitles & Preview");
    }

    // 11. Help (Get Help)
    {
        streams::help::GetHelp::Info info;
        info.signed_in = true;
        info.profile_name = "Kids";
        info.kids = true;
        info.account_email = "tvtest@streams.local";
        info.language_display = "English";
        info.server = "http://127.0.0.1:18080";
        info.can_exit = true;
        streams::help::GetHelp gh(info);
        frame.reset();
        buildHelpScene(frame, {&gh}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "10-help", "gtv-11-help.png", "10 · Get Help");
    }

    // 12. Player / Watch (Paused with Ratings & Track Strip + Full Track Panel)
    {
        streams::watch::Play play;
        play.title = "mv:breakwater";
        play.name = "Signal at Breakwater";
        play.state = streams::watch::State::Paused;
        streams::watch::Watch w(play);
        w.tick(1240000, 5400000); // 20:40 / 1:30:00
        std::vector<streams::watch::Track> audio = {{"a1", "English", "en", true, false}};
        std::vector<streams::watch::Track> text = {{"t1", "English", "en", true, false}};
        w.tracks(audio, text, {}, "en");

        frame.reset();
        buildWatchScene(frame, {&w, &audio, &text, {}, {}, {34, kWhite, 0u}}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "11-watch-paused", "tv-watch-1920x1080.png",
                       "11 · Player — Paused Controls & Track Strip");

        // Full TrackPanel sub-state
        w.panel().show(audio, text, {});
        frame.reset();
        buildWatchScene(frame, {&w, &audio, &text, {}, {}, {34, kWhite, 0u}}, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "11b-watch-tracks", "",
                       "11b · Player — Audio, Subtitles & Speed Panel");
    }

    // 13. Status screens: Empty library (vs gtv-after-library.png), Offline / Lost, Problem
    {
        streams::place::Feed f;
        f.has_who = true;
        f.who.name = "Test";
        f.has_bell = true;
        f.active = 5;
        f.tabs = {{"Home", "home"},           {"Series", "series"}, {"Films", "films"},
                  {"New & Popular", "new"},   {"Games", "games"},   {my_brand_tab, "list"}};
        const std::string empty_msg =
            words.count("mine.empty") ? words.at("mine.empty")
                                      : "Titles you save, like or start will show up here.";
        frame.reset();
        buildEmptyScene(frame, &f, 5, empty_msg, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "12-status-empty", "gtv-after-library.png",
                       "12 · Empty Screen (My Library)");

        frame.reset();
        buildLostScene(frame, "http://127.0.0.1:18080", words, &words, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "12b-status-lost", "",
                       "12b · Offline / Lost Screen");

        streams::help::Problem offline_prob(streams::help::ProblemKind::Offline);
        offline_prob.tick(streams::help::OfflineWaitMs, false);
        frame.reset();
        buildProblemScene(frame, offline_prob, words, ctx);
        renderAndSheet(frame, out_dir, ref_dir, "12c-status-problem", "",
                       "12c · Offline Problem Screen");
    }

    return 0;
}
