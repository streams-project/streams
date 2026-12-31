// Can a C++ surface read the contract, and does it read it into the right page?
//
// Held against the contract's own fixtures and not against a copy of them: the files under
// `platform/contract/fixtures/<wire>/valid/` are the ones every other arm of the contract is
// checked with, so a field that moves there fails here. That is the pattern `paint_test.cpp` uses
// against `brand.json` and `NumbersTest.java` uses against the television reference.
//
// Nothing here needs an Xbox, Windows, Win2D or a controller. What it proves is the half of note
// 220's blocker that is already gone: `gen/src/cpp.rs` emits `Contract.hpp`, C++ reads it directly,
// and this family needs no equivalent of the Kotlin seam the Android television surface must have.
//
//     c++ -std=c++17 -Wall -Wextra -I platform/contract/generated/types \
//         apps/xbox/surfaces/remote/remote.cpp apps/xbox/surfaces/remote/place.cpp \
//         apps/xbox/surfaces/remote/reading.cpp apps/xbox/surfaces/remote/reading_test.cpp \
//         -o reading && ./reading platform/contract/fixtures/2026-11-05/valid
#include <cstdio>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>

#include "place.h"
#include "reading.h"

using streams::place::Feed;
using streams::place::Place;
using streams::remote::Word;

namespace {

int checks = 0;
int failures = 0;

void ok(bool held, const char *what) {
    checks += 1;
    std::printf("%s %s\n", held ? "ok  " : "FAIL", what);
    if (!held) {
        failures += 1;
    }
}

std::string slurp(const std::string &path) {
    std::ifstream file(path);
    if (!file) {
        std::printf("FAIL cannot read %s\n", path.c_str());
        failures += 1;
        return std::string();
    }
    std::ostringstream all;
    all << file.rdbuf();
    return all.str();
}

// The one card in a row, by its key, or nothing.
const Feed::Card *cardIn(const Feed::Row &row, const std::string &key) {
    for (const Feed::Card &card : row.cards) {
        if (card.key == key) {
            return &card;
        }
    }
    return nullptr;
}

} // namespace

int main(int count, char **args) {
    if (count < 2) {
        std::printf("usage: reading <contract fixtures>/valid\n");
        return 2;
    }
    const std::string folder = std::string(args[1]) + "/";

    // ------------------------------------------------- the contract reads, in C++, with no seam
    const std::string homeText = slurp(folder + "Screen.home.json");
    const contract::Screen home = contract::Screen::read(contract::Json::parse(homeText));
    ok(home.name.value == "home", "a screen fixture reads straight into contract::Screen");
    ok(home.sections.size() == 2, "with both of its sections");
    ok(home.sections[0].kind.value == contract::SectionKind::hero &&
           home.sections[1].kind.value == contract::SectionKind::row,
       "a hero and a row, read as the kinds the contract names");
    ok(home.ttl_s == 120 && home.cursor.has_value() && *home.cursor == "c-page-2",
       "and the numbers and the cursor beside them");

    // What a reader kept, measured rather than assumed: write it back out and compare the two
    // documents. A field this surface silently dropped would show here.
    ok(contract::Json::same(contract::Json::parse(contract::Json::render(home)),
                            contract::Json::parse(homeText)),
       "and what was read writes back as the same document, field for field");

    // The contract refuses what it should refuse. A title key is a shape, not a string.
    {
        bool refused = false;
        try {
            contract::TitleKey::read(contract::Json::parse("\"film:1001\""));
        } catch (const contract::Refused &) {
            refused = true;
        }
        ok(refused, "and a title key that is not one is refused rather than carried into a page");
    }

    const std::string listText = slurp(folder + "Screen.my_list.json");
    const contract::Screen list = contract::Screen::read(contract::Json::parse(listText));
    ok(list.sections.size() == 1 && list.sections[0].kind.value == contract::SectionKind::grid,
       "the saved list is one grid, which this surface draws as a row");

    const contract::Nav nav = contract::Nav::read(contract::Json::parse(slurp(folder + "Nav.basic.json")));
    const contract::Profile kid =
            contract::Profile::read(contract::Json::parse(slurp(folder + "Profile.kids.json")));
    const contract::Profile sam =
            contract::Profile::read(contract::Json::parse(slurp(folder + "Profile.main.json")));

    // ------------------------------------------------------------- which rows a page may draw
    {
        const std::vector<contract::Section> none;
        const std::optional<std::string> unasked;
        const std::optional<std::string> askedHome("home");

        ok(streams::reading::answerIsThisPage("home", unasked, "home"),
           "home names no screen on the route, so the answer's own name stands for it");
        ok(!streams::reading::answerIsThisPage("home", std::optional<std::string>("my-list"), "home"),
           "an answer for another screen is not this page's");
        ok(!streams::reading::answerIsThisPage("games", unasked, "games"),
           "and games never owns one, which is the defect of 2026-11-11");

        const std::vector<contract::Section> rows =
                streams::reading::rowsOn("home", askedHome, home.name.value, home.sections, none);
        ok(rows.size() == 1 && rows[0].id == "s1",
           "a home page draws its row and not its hero section");

        const std::vector<contract::Section> grown =
                streams::reading::rowsOn("home", askedHome, home.name.value, home.sections,
                                         list.sections);
        ok(grown.size() == 2 && grown[1].id == "s1" && grown[1].kind.value == "grid",
           "rows read past the first twelve are added when the answer in hand is this page's");

        const std::vector<contract::Section> elsewhere =
                streams::reading::rowsOn("home", std::optional<std::string>("my-list"),
                                         home.name.value, home.sections, list.sections);
        ok(elsewhere.size() == 1,
           "and are left out when it is not, so a page never grows with another page's rows");

        const std::vector<contract::Section> games =
                streams::reading::rowsOn("games", unasked, home.name.value, home.sections,
                                         list.sections);
        ok(games.empty(), "games draws nothing at all, whatever answer is held behind it");
        ok(!streams::reading::heroOn("games", home.sections).has_value(),
           "and has no hero either");

        const std::optional<contract::Tile> lead = streams::reading::heroOn("home", home.sections);
        ok(lead.has_value() && lead->title.value == "movie:1001",
           "the hero is the first tile of the first hero section");

        // A notice is a section and is not a row, and a section with no tiles is not drawn.
        const contract::Section notice =
                contract::Section::read(contract::Json::parse(slurp(folder + "Section.notice.json")));
        const std::vector<contract::Section> noticed = {notice};
        ok(streams::reading::rowsOn("home", askedHome, home.name.value, noticed, none).empty(),
           "a notice is not a row");
        ok(!streams::reading::heroOn("home", noticed).has_value(), "and is not a hero");

        std::vector<contract::Section> hollow = home.sections;
        hollow[1].tiles = std::vector<contract::Tile>();
        ok(streams::reading::rowsOn("home", askedHome, home.name.value, hollow, none).empty(),
           "and a row with no titles in it is an empty line under a name, so it is not drawn");
        hollow[0].tiles = std::vector<contract::Tile>();
        ok(!streams::reading::heroOn("home", hollow).has_value(),
           "nor is a hero section with nothing in it");
    }

    // ------------------------------------------------------------------- the bar, and the face
    {
        const std::vector<contract::NavItem> bar = streams::reading::tabs(nav.items);
        ok(nav.items.size() == 2 && bar.size() == 1 && bar[0].screen.value == "home",
           "the genre item of the menu is not a tab of the bar");

        ok(streams::reading::face(kid, "https://box.invalid").empty(),
           "an avatar that is neither a path nor an address is no picture");
        ok(streams::reading::face(sam, "https://box.invalid").empty(),
           "and a profile with no avatar at all is none either");

        // The same fixture with a path, and with a whole address, read again rather than built.
        const std::string text = slurp(folder + "Profile.kids.json");
        const std::string pathed = [&] {
            std::string made = text;
            const std::size_t at = made.find("\"a2\"");
            return at == std::string::npos ? made : made.replace(at, 4, "\"/pictures/a2.png\"");
        }();
        const contract::Profile onServer =
                contract::Profile::read(contract::Json::parse(pathed));
        ok(streams::reading::face(onServer, "https://box.invalid") ==
                   "https://box.invalid/pictures/a2.png",
           "a path is made absolute against the server, here and nowhere below here");

        const std::string whole = [&] {
            std::string made = text;
            const std::size_t at = made.find("\"a2\"");
            return at == std::string::npos ? made : made.replace(at, 4, "\"https://pics.invalid/a.png\"");
        }();
        const contract::Profile away = contract::Profile::read(contract::Json::parse(whole));
        ok(streams::reading::face(away, "https://box.invalid") == "https://pics.invalid/a.png",
           "and a whole address is left alone");
    }

    // ------------------------------------------------------------------ a tile becomes a card
    {
        const contract::Tile film =
                contract::Tile::read(contract::Json::parse(slurp(folder + "Tile.film.json")));
        const Feed::Card card = streams::reading::cardOf(film);
        ok(card.key == film.title.value && card.name == film.name,
           "a tile's key and name cross unchanged");
        ok(!card.tall.empty() && card.tall == card.wide,
           "a tile with only a poster uses it in both a tall place and a wide one");

        const contract::Tile series = contract::Tile::read(
                contract::Json::parse(slurp(folder + "Tile.series_in_progress.json")));
        const Feed::Card both = streams::reading::cardOf(series);
        ok(both.tall.empty() && both.wide.empty(),
           "and a tile with no pictures at all asks for none rather than for an empty address");
        ok(both.series(), "a tv: key is a series, which is what the hero's Play branch reads");
        ok(both.badges.size() == 1 && both.badges[0].kind == "ranked" && both.badges[0].has_rank &&
               both.badges[0].rank == 2,
           "and its mark crosses as the kind and the number, with no word made for it here");
        ok(both.has_percent && both.percent == 40 && both.has_episode && both.season == 1 &&
               both.episode == 3,
           "and Continue Watching percent (40) and episode (S1 E3) cross cleanly into Feed::Card");
    }

    // ------------------------------------------------- the whole way: a fixture to a key press
    {
        const std::optional<std::string> asked("home");
        const std::vector<contract::Section> rows = streams::reading::rowsOn(
                "home", asked, home.name.value, home.sections, list.sections);
        const std::optional<contract::Tile> lead = streams::reading::heroOn("home", home.sections);
        const std::vector<contract::NavItem> bar = streams::reading::tabs(nav.items);
        const contract::NotificationCount notifCount = contract::NotificationCount::read(
                contract::Json::parse(slurp(folder + "NotificationCount.basic.json")));
        const int unread = streams::reading::unreadCountOf(notifCount);
        const Feed feed = streams::reading::feedOf(bar, 0, kid, "https://box.invalid", rows, lead,
                                                   std::string(), unread);

        ok(feed.tabs.size() == 1 && feed.tabs[0].label == "Home",
           "the page carries the bar's own label, which the server sent and nobody here wrote");
        ok(feed.has_who && feed.who.kids && feed.who.name == "Kids",
           "and who is watching, with the plate a child's profile asks for");
        ok(feed.unread == 3 && feed.rows[0].kind == "row" && feed.rows[0].cursor == "c-row-1" &&
               feed.rows[1].kind == "grid",
           "feed preserves unread count, section kind, and row pagination cursor");
        const Feed visitor = streams::reading::feedOf(bar, 0, std::nullopt, "", rows, lead, "");
        ok(feed.has_bell && !visitor.has_bell, "only a profile feed offers notifications");
        Place bell(feed, 0);
        bell.press(Word::Up);
        bell.press(Word::Right);
        ok(bell.choose() == Place::Chose::Notifications, "a profile can reach the bell from Home");
        bell.arrived(visitor);
        ok(bell.choose() != Place::Chose::Notifications, "sign-out revokes a focused bell");
        ok(feed.has_hero && feed.hero.key == "movie:1001", "and the hero");
        ok(feed.rows.size() == 2 && feed.rows[0].cards.size() == 2,
           "and both rows, the first with both of its tiles");
        ok(cardIn(feed.rows[0], "tv:1001") != nullptr, "including the series in it");
        ok(feed.empty.empty(), "and a page with rows says nothing about being empty");

        Place place(feed, 0);
        ok(place.where() == Place::Where::Hero && place.choose() == Place::Chose::Watch,
           "the remote opens on the hero, whose Play starts a film");
        place.press(Word::Down);
        place.press(Word::Right);
        ok(place.where() == Place::Where::Row && place.column() == 1,
           "Down then Right reaches the second tile of the first row");
        const Feed::Card *chosen = place.chosenCard();
        ok(place.choose() == Place::Chose::Title && chosen != nullptr && chosen->key == "tv:1001",
           "and OK there chooses the series the fixture put second, read out of the contract");
        ok(place.wantsMore(), "a page of two rows is already asking for its next ones");
    }

    // ----------------------------------------- the player fixtures: Marks and View.playing
    {
        const contract::Marks marks =
                contract::Marks::read(contract::Json::parse(slurp(folder + "Marks.basic.json")));
        const std::vector<streams::watch::Window> windows =
                streams::reading::windowsOf(marks.windows);
        ok(windows.size() == 2 && windows[0].kind == "intro" && windows[1].kind == "credits",
           "Marks.basic.json reads straight into two watch::Window spans");
        ok(windows[0].start_ms == 30000 && windows[0].end_ms == 90000 &&
               windows[0].has_seek_to && windows[0].seek_to_ms == 90000,
           "with the intro window's start, end, and seek target intact");

        const contract::View playingView =
                contract::View::read(contract::Json::parse(slurp(folder + "View.playing.json")));
        ok(playingView.play.has_value(), "View.playing.json carries a contract::PlayView");
        const streams::watch::Play play = streams::reading::playOf(*playingView.play);
        ok(play.title == "tv:1001" && play.state == streams::watch::State::Switching &&
               play.has_episode && play.episode.season == 1 && play.episode.episode == 3,
           "which flattens into watch::Play with its title, state, and episode");
        ok(play.windows.size() == 4, "and all four of its TimeWindow entries");
        ok(play.rate_percent == 100, "and defaults absent rate_percent to 100 (1.0x)");

        const contract::SubtitleList subList = contract::SubtitleList::read(
                contract::Json::parse(slurp(folder + "SubtitleList.basic.json")));
        const contract::SubtitleBody subBody = contract::SubtitleBody::read(
                contract::Json::parse(slurp(folder + "SubtitleBody.basic.json")));
        contract::PlayView withSubsView = *playingView.play;
        withSubsView.rate_percent = 150;
        withSubsView.subtitles = subList;
        withSubsView.active_subtitle_file = std::string("f2");
        const streams::watch::Play subPlay = streams::reading::playOf(withSubsView);
        ok(subPlay.rate_percent == 150 && subPlay.active_subtitle_file == "f2" &&
               subPlay.subtitles.size() == 1 && subPlay.subtitles[0].files.size() == 2 &&
               streams::watch::canCycleSubtitleFile(subPlay),
           "SubtitleList.basic.json + rate_percent + active_subtitle_file flatten into watch::Play");
        const auto cues = streams::reading::cuesOf(subBody);
        ok(cues.size() == 1 && streams::watch::cueAt(cues, 1500) == "An invented line." &&
               streams::watch::cueAt(cues, 2500).empty(),
           "SubtitleBody.basic.json flattens cues with half-open [start_ms, end_ms) timing");

        streams::watch::Watch player(play);
        player.tick(2000, 1200000);
        ok(player.age() == "15", "at two seconds the age_card window from the fixture is active");
        player.tick(45000, 1200000);
        player.hide();
        ok(player.moment().kind == streams::watch::MomentKind::SkipIntro &&
               player.moment().key == "player.skip_intro" && player.moment().on,
           "at forty-five seconds with controls hidden, the intro window offers player.skip_intro");
        ok(player.press(Word::Ok) == streams::watch::Did::Seek && player.seekToMs() == 90000,
           "and OK skips the intro to the fixture's seek_to_ms");
    }

    // ----------------------------- Help, Settings, and Gate fixtures into surface state types
    {
        const contract::HelpHome helpHome =
                contract::HelpHome::read(contract::Json::parse(slurp(folder + "HelpHome.basic.json")));
        const streams::help::Home helpHomeView = streams::reading::helpHomeOf(helpHome);
        ok(helpHomeView.topics.size() == helpHome.topics.size() &&
               helpHomeView.policies.size() == helpHome.policies.size(),
           "HelpHome.basic.json flattens topics and policies into help::Home");

        const contract::HelpArticle helpArt = contract::HelpArticle::read(
                contract::Json::parse(slurp(folder + "HelpArticle.basic.json")));
        const streams::help::Document doc = streams::reading::helpArticleOf(helpArt);
        ok(doc.title == helpArt.title && !doc.sections.empty(),
           "HelpArticle.basic.json flattens sections into help::Document");

        const contract::HelpPolicy helpPol = contract::HelpPolicy::read(
                contract::Json::parse(slurp(folder + "HelpPolicy.basic.json")));
        const streams::help::Document polDoc = streams::reading::helpPolicyOf(helpPol);
        ok(polDoc.title == helpPol.title,
           "HelpPolicy.basic.json flattens policy sections into help::Document");

        const contract::LanguageList langList = contract::LanguageList::read(
                contract::Json::parse(slurp(folder + "LanguageList.basic.json")));
        const auto langs = streams::reading::languagesOf(langList.languages);
        ok(langs.size() == langList.languages.size(),
           "LanguageList.basic.json flattens languages into settings::Language");

        const contract::DeviceList devList = contract::DeviceList::read(
                contract::Json::parse(slurp(folder + "DeviceList.basic.json")));
        const auto devs = streams::reading::devicesOf(devList.devices);
        ok(devs.size() == devList.devices.size(),
           "DeviceList.basic.json flattens devices into settings::Device");

        const contract::Account acct =
                contract::Account::read(contract::Json::parse(slurp(folder + "Account.basic.json")));
        const streams::settings::AccountInfo info = streams::reading::accountOf(acct);
        ok(info.email == acct.email,
           "Account.basic.json flattens email into settings::AccountInfo");

        const contract::ProfileSettings profSet = contract::ProfileSettings::read(
                contract::Json::parse(slurp(folder + "ProfileSettings.basic.json")));
        const streams::settings::Preferences prefs = streams::reading::preferencesOf(profSet);
        const std::string expectedColor =
                profSet.subtitle_style.has_value() && profSet.subtitle_style->count("color")
                        ? profSet.subtitle_style->at("color")
                        : std::string("#ffffff");
        ok(prefs.autoplay_next == profSet.autoplay_next && prefs.sub_color == expectedColor,
           "ProfileSettings.basic.json flattens preferences into settings::Preferences");

        const contract::AvatarSets sets = contract::AvatarSets::read(
                contract::Json::parse(slurp(folder + "AvatarSets.basic.json")));
        const auto avatarRows = streams::reading::avatarSetsOf(sets);
        ok(avatarRows.size() == sets.sets.size(),
           "AvatarSets.basic.json flattens sets into gate::AvatarRow");

        const contract::Profile prof =
                contract::Profile::read(contract::Json::parse(slurp(folder + "Profile.main.json")));
        const streams::gate::Person person =
                streams::reading::personOf(prof, "https://stream.invalid");
        ok(person.id == prof.id && person.name == prof.name && person.main == prof.main,
           "Profile.main.json flattens into gate::Person");

        const contract::Notifications notif = contract::Notifications::read(
                contract::Json::parse(slurp(folder + "Notifications.basic.json")));
        const streams::notifications::Notices notices = streams::reading::notificationsOf(notif);
        ok(notices.size() == 1 && notices.items[0].kind == "notification.coming" &&
               notices.items[0].key == "movie:1001" && !notices.more,
           "Notifications.basic.json flattens into notifications::Notices with kind key");

        const contract::Suggestions sugg = contract::Suggestions::read(
                contract::Json::parse(slurp(folder + "Suggestions.basic.json")));
        const auto suggItems = streams::reading::suggestionsOf(sugg);
        ok(suggItems.size() == 2 && suggItems[0] == "sample" && suggItems[1] == "sample film",
           "Suggestions.basic.json flattens non-blank search suggestions");

        // ProfileGate.three.json: logo, backdrop, coming, seasons_coming, and ranked line.
        const contract::ProfileGate gateDoc = contract::ProfileGate::read(
                contract::Json::parse(slurp(folder + "ProfileGate.three.json")));
        const auto gateItems = streams::reading::gateTitlesOf(gateDoc);
        ok(gateItems.size() == 3 &&
               gateItems[0].logo == "https://images.example/l/2001.png" &&
               gateItems[0].backdrop == "https://images.example/b/2001.jpg" &&
               gateItems[0].line_kind == "coming" && gateItems[0].date == "2026-11-20" &&
               gateItems[2].line_kind == "ranked" && gateItems[2].media == "tv" &&
               gateItems[2].has_rank && gateItems[2].rank == 5,
           "ProfileGate.three.json flattens logo, backdrop, and GateLine fields into gate::FeatureItem");

        const contract::ProfileGate emptyGate = contract::ProfileGate::read(
                contract::Json::parse(slurp(folder + "ProfileGate.empty.json")));
        ok(streams::reading::gateTitlesOf(emptyGate).empty(),
           "ProfileGate.empty.json produces an empty feature list");

        // GET /v1/screens/search recommended section (`ecf5dc8c`) keeps exact server title & order.
        const std::string searchScreenJson =
            R"json({"name":"search","ttl_s":120,"refresh_on":[],"sections":[)json"
            R"json({"id":"recommended","kind":"grid","title":"Top Picks for You","tiles":[)json"
            R"json({"title":"movie:1001","name":"First Film"},)json"
            R"json({"title":"tv:1002","name":"Second Series"}]}]})json";
        const contract::Screen searchScreen =
            contract::Screen::read(contract::Json::parse(searchScreenJson));
        const streams::search::Recommended rec =
            streams::reading::recommendedFromScreen(searchScreen);
        ok(rec.title == "Top Picks for You" && rec.cards.size() == 2 &&
               rec.cards[0].key == "movie:1001" && rec.cards[1].key == "tv:1002",
           "GET /v1/screens/search recommended grid preserves server title and tile order");
        ok(streams::reading::recommendedFromScreen(home).cards.empty(),
           "a Home screen without a recommended section never leaks into Search recommendations");

        // TitleDetail.film.json & Season.basic.json flatten into title::Detail & title::Episode.
        const contract::TitleDetail filmDoc = contract::TitleDetail::read(
                contract::Json::parse(slurp(folder + "TitleDetail.film.json")));
        const streams::title::Detail filmDetail = streams::reading::detailOf(filmDoc);
        ok(filmDetail.key == "movie:1001" && filmDetail.year == 2024 &&
               filmDetail.runtime_min == 101 && filmDetail.more.size() == 1 &&
               filmDetail.more[0].has_percent && filmDetail.more[0].percent == 40,
           "TitleDetail.film.json flattens year, runtime, and more-like-this tiles into title::Detail");

        const contract::TitleDetail creditedDoc = contract::TitleDetail::read(contract::Json::parse(
            R"json({"title":"tv:7","name":"A Series","cast":["Ana","Tom"],"made_by":["Jon"]})json"));
        const streams::title::Detail credited = streams::reading::detailOf(creditedDoc);
        ok(credited.cast == std::vector<std::string>{"Ana", "Tom"} &&
               credited.made_by == std::vector<std::string>{"Jon"} && filmDetail.cast.empty(),
           "TitleDetail cast and made_by flatten in order, and an answer without them gives none");

        const contract::Season seasonDoc = contract::Season::read(
                contract::Json::parse(slurp(folder + "Season.basic.json")));
        const auto eps = streams::reading::episodesOf(seasonDoc);
        ok(eps.size() == 2 && eps[0].has_percent && eps[0].percent == 100 &&
               eps[0].runtime_min == 42 && !eps[1].has_percent &&
               eps[1].overview == "An invented episode.",
           "Season.basic.json flattens episode progress percent, runtime, and overview");

        // Right-sized picture selection: 1280, 780, 500 offered for 400/600/1000/1600 px,
        // unsized images, single image, and 1080p vs 4K reading helpers.
        const contract::Tile sizedTile = contract::Tile::read(contract::Json::parse(
            R"json({"title":"movie:42","name":"Sized","images":[)json"
            R"json({"role":"backdrop","url":"https://img.example/w1280.jpg","width":1280},)json"
            R"json({"role":"backdrop","url":"https://img.example/w780.jpg","width":780},)json"
            R"json({"role":"backdrop","url":"https://img.example/w500.jpg","width":500}]})json"));
        ok(streams::reading::wide(sizedTile.images, 400) == "https://img.example/w500.jpg",
           "wide(400) picks 500 when 1280/780/500 are offered");
        ok(streams::reading::wide(sizedTile.images, 600) == "https://img.example/w780.jpg",
           "wide(600) picks 780 when 1280/780/500 are offered");
        ok(streams::reading::wide(sizedTile.images, 1000) == "https://img.example/w1280.jpg",
           "wide(1000) picks 1280 when 1280/780/500 are offered");
        ok(streams::reading::wide(sizedTile.images, 1600) == "https://img.example/w1280.jpg",
           "wide(1600) never upscales below widest and picks 1280");

        const contract::Tile unsizedTile = contract::Tile::read(contract::Json::parse(
            R"json({"title":"movie:43","name":"Unsized","images":[)json"
            R"json({"role":"backdrop","url":"https://img.example/first.jpg"},)json"
            R"json({"role":"backdrop","url":"https://img.example/second.jpg"}]})json"));
        ok(streams::reading::wide(unsizedTile.images, 400) == "https://img.example/first.jpg" &&
               streams::reading::wide(unsizedTile.images, 1600) == "https://img.example/first.jpg",
           "wide() picks the first matching image when no widths are given");

        const contract::Tile singleTile = contract::Tile::read(contract::Json::parse(
            R"json({"title":"movie:44","name":"Single","images":[)json"
            R"json({"role":"backdrop","url":"https://img.example/only.jpg","width":780}]})json"));
        ok(streams::reading::wide(singleTile.images, 400) == "https://img.example/only.jpg" &&
               streams::reading::wide(singleTile.images, 1600) == "https://img.example/only.jpg",
           "wide() returns the only image when one picture is offered");

        const auto card1080 = streams::reading::cardOf(sizedTile, 1920);
        const auto card4k = streams::reading::cardOf(sizedTile, 3840);
        ok(card1080.tall == "https://img.example/w500.jpg" &&
               card1080.wide == "https://img.example/w1280.jpg",
           "cardOf at 1080p picks 500 for 311 px tall fallback and 1280 for 904 px open card");
        ok(card4k.tall == "https://img.example/w780.jpg" &&
               card4k.wide == "https://img.example/w1280.jpg",
           "cardOf at 4K picks 780 for 622 px tall fallback and 1280 for 1808 px open card");
    }

    if (failures > 0) {
        std::printf("%d of %d failed\n", failures, checks);
        return 1;
    }
    std::printf("%d of %d held\n", checks, checks);
    return 0;
}
