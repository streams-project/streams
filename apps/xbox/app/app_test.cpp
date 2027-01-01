// Falsifiable tests for `apps/xbox/app/` (plain C++20 app controller, zero Windows headers).
//
// Proves:
//  - Waiting -> Lost (16s timeout) -> OK retry
//  - Door Landing -> Sign In (remote email/password, password forgotten) -> Profile Gate
//  - Profile Gate Back refusal at initial entry vs Back return after entering Browse
//  - Browse focus memory kept across Title -> Episodes -> Watch -> Back -> Back
//  - Watch pause/unpause, auto-hide timer, stop-on-back
//  - Search debounce + preserved state on Back
//  - Settings toggle emits Command::Setting
//  - RTL mirrors Left/Right on Browse and leaves Watch LTR
//  - Zero heap allocations across `App::press()` + `App::render()` during Browse focus moves
#include <atomic>
#include <cstdio>
#include <cstdlib>
#include <memory>
#include <new>
#include <string>
#include <vector>

#include "app.h"
#include "media_tracks.h"

namespace {

std::atomic<bool> g_count_allocs{false};
std::atomic<std::size_t> g_alloc_count{0};

} // namespace

void *operator new(std::size_t size) {
    if (g_count_allocs.load(std::memory_order_relaxed)) {
        g_alloc_count.fetch_add(1, std::memory_order_relaxed);
    }
    void *p = std::malloc(size == 0 ? 1 : size);
    if (!p) throw std::bad_alloc();
    return p;
}

void operator delete(void *p) noexcept { std::free(p); }
void operator delete(void *p, std::size_t) noexcept { std::free(p); }

namespace {

using namespace streams::app;
using streams::remote::Word;

int g_checks = 0;
int g_failures = 0;

void ok(bool held, const char *what) {
    g_checks += 1;
    if (!held) {
        g_failures += 1;
        std::printf("FAIL %s\n", what);
    } else {
        std::printf("ok   %s\n", what);
    }
}

// Deterministic in-memory bridge simulating the Rust core for Step 1 unit tests.
class FakeBridge : public ICoreBridge {
public:
    bool open_called = false;
    int open_count = 0;
    bool closed = false;
    std::vector<CoreActionMsg> actions;
    std::vector<PlayerEvent> driver_events;
    std::vector<std::string> addresses;
    std::uint64_t address_wall_ms = 0;
    std::uint64_t address_mono_ms = 0;
    std::map<std::string, std::string> http_replies;
    bool signed_out_on_activity = false;

    bool open(const CoreConfigMsg &cfg) override {
        open_called = !cfg.contract_date.empty() && !cfg.seed.empty();
        open_count += 1;
        closed = false;
        return open_called;
    }

    void close() override { closed = true; }

    std::optional<CoreOutMsg> step(const CoreInMsg &in) override {
        CoreOutMsg out;
        for (const auto &ev : in.events) {
            if (ev.kind == CoreEventMsg::Kind::Address) {
                addresses.push_back(ev.address);
                address_wall_ms = in.now_ms;
                address_mono_ms = in.mono_ms;
                handleAddress(ev.address, out);
            } else if (ev.kind == CoreEventMsg::Kind::Action) {
                actions.push_back(ev.action);
                handleAction(ev.id, ev.action, out);
            } else if (ev.kind == CoreEventMsg::Kind::HttpDone) {
                handleHttpDone(ev, out);
            } else if (ev.kind == CoreEventMsg::Kind::Driver) {
                driver_events.push_back(ev.driver_event);
            } else if (ev.kind == CoreEventMsg::Kind::Activity && profile_on_activity) {
                CoreActionMsg enter;
                enter.kind = CoreActionMsg::Kind::EnterProfile;
                enter.profile = *profile_on_activity;
                profile_on_activity.reset();
                handleAction("", enter, out);
            } else if (ev.kind == CoreEventMsg::Kind::Activity && gate_on_activity) {
                if (!out.view.has_value()) out.view.emplace();
                out.view->gate_ask = *gate_on_activity;
                gate_on_activity.reset();
            } else if (ev.kind == CoreEventMsg::Kind::Activity && signed_out_on_activity) {
                signed_out_on_activity = false;
                if (!out.view.has_value()) out.view.emplace();
                CoreRoute r;
                r.target = "sign_in";
                out.view->route = r;
                CoreSession gone;
                gone.state = "signed_out";
                out.view->session = gone;
            }
        }
        return out;
    }

    std::string encodeNotificationRead(const std::string &up_to) override { return up_to; }
    std::string encodeProfileCreate(const std::string &name, bool kids) override {
        return name + (kids ? ":kids" : ":adult");
    }
    std::string encodeProfileUpdate(const streams::gate::EditProfile::ProfilePatch &p) override {
        return p.name;
    }
    std::string encodePinSet(const std::optional<std::string> &pin) override {
        return pin.value_or("");
    }
    std::string encodeProfileEnter(const std::string &pin) override { return pin; }
    std::string encodeConfirm(const std::string &pw) override { return pw; }
    std::string encodeReport(const std::string &code, const std::string &build,
                             const std::optional<std::string> &detail) override {
        return code + "|" + build + "|" + detail.value_or("");
    }

    std::optional<contract::Screen> decodeScreen(const std::string &bytes) override {
        try {
            return contract::Screen::read(contract::Json::parse(bytes));
        } catch (const std::exception &e) {
            std::printf("     decodeScreen failed: %s\n", e.what());
            return std::nullopt;
        }
    }
    std::optional<contract::Nav> decodeNav(const std::string &bytes) override {
        try {
            return contract::Nav::read(contract::Json::parse(bytes));
        } catch (const std::exception &e) {
            std::printf("     decodeNav failed: %s\n", e.what());
            return std::nullopt;
        }
    }
    std::optional<contract::TitleDetail> decodeTitleDetail(const std::string &bytes) override {
        try {
            return contract::TitleDetail::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::Season> decodeSeason(const std::string &bytes) override {
        try {
            return contract::Season::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::More> decodeMore(const std::string &bytes) override {
        try {
            return contract::More::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::Strings> decodeStrings(const std::string &bytes) override {
        try {
            return contract::Strings::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::Hello> decodeHello(const std::string &bytes) override {
        try {
            return contract::Hello::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::ProfileList> decodeProfileList(const std::string &bytes) override {
        try {
            return contract::ProfileList::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::Profile> decodeProfile(const std::string &bytes) override {
        try {
            return contract::Profile::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::ProfileGate> decodeProfileGate(const std::string &bytes) override {
        try {
            return contract::ProfileGate::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::ProfileSettings> decodeProfileSettings(
        const std::string &bytes) override {
        try {
            return contract::ProfileSettings::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::ProfileLimits> decodeProfileLimits(const std::string &bytes) override {
        try {
            return contract::ProfileLimits::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::AvatarSets> decodeAvatarSets(const std::string &bytes) override {
        try {
            return contract::AvatarSets::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::LanguageList> decodeLanguageList(const std::string &bytes) override {
        try {
            return contract::LanguageList::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::DeviceList> decodeDeviceList(const std::string &bytes) override {
        try {
            return contract::DeviceList::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::Account> decodeAccount(const std::string &bytes) override {
        try {
            return contract::Account::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::Notifications> decodeNotifications(const std::string &bytes) override {
        try {
            return contract::Notifications::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::NotificationCount> decodeNotificationCount(
        const std::string &bytes) override {
        try {
            return contract::NotificationCount::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::Suggestions> decodeSuggestions(const std::string &bytes) override {
        try {
            return contract::Suggestions::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::PublicTitles> decodePublicTitles(const std::string &bytes) override {
        try {
            return contract::PublicTitles::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::HelpHome> decodeHelpHome(const std::string &bytes) override {
        try {
            return contract::HelpHome::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::HelpArticle> decodeHelpArticle(const std::string &bytes) override {
        try {
            return contract::HelpArticle::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::HelpPolicy> decodeHelpPolicy(const std::string &bytes) override {
        try {
            return contract::HelpPolicy::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }
    std::optional<contract::SubtitleBody> decodeSubtitleBody(const std::string &bytes) override {
        try {
            return contract::SubtitleBody::read(contract::Json::parse(bytes));
        } catch (...) {
            return std::nullopt;
        }
    }

    bool respond_to_start = false;
    std::vector<contract::Profile> starting_profiles;
    std::optional<std::string> profile_on_activity;
    std::optional<bool> gate_on_activity;
    bool enter_my_list = false;

private:
    int seq_ = 0;
    int watch_season_ = 1;
    int watch_episode_ = 1;

    void handleAddress(const std::string &addr, CoreOutMsg &out) {
        if (!out.view.has_value()) out.view.emplace();
        if (addr == "/") {
            if (!respond_to_start) {
                CoreRoute r;
                r.target = "wait";
                out.view->route = r;
                return;
            }
            out.view->hello = contract::Hello::read(contract::Json::parse(
                "{\"brand\":{\"name\":\"Demo\",\"support_email\":\"\"},"
                "\"client_min\":[{\"class\":\"tv\",\"version\":\"1.0.0\"}],"
                "\"contract\":{\"min\":\"2026-11-05\",\"max\":\"2026-11-05\"},"
                "\"features\":{\"accounts_required\":true,\"clips\":false,"
                "\"games\":false,\"original_audio\":false},"
                "\"limits\":{\"blocked_title_max\":100,\"blocked_titles_max\":200,"
                "\"code_digits\":8,\"code_valid_s\":600,\"command_batch_max\":500,"
                "\"handle_max\":16,\"handle_min\":3,\"name_max\":60,\"password_min\":8,"
                "\"phone_digits_max\":15,\"phone_digits_min\":6,\"pin_digits\":4,"
                "\"profile_name_max\":30,\"profiles_max\":5,\"step_up_s\":300},"
                "\"playback\":true,\"start_deadline_ms\":[{\"class\":\"tv\",\"value\":12000}],"
                "\"ttl_s\":300}"));
            CoreRoute r;
            r.target = starting_profiles.empty() ? "start" : "profiles";
            if (!starting_profiles.empty()) out.view->profiles = starting_profiles;
            out.view->route = r;
        } else if (addr == "/login") {
            CoreRoute r;
            r.target = "sign_in";
            out.view->route = r;
        } else if (addr == "/profiles") {
            CoreRoute r;
            r.target = "profiles";
            out.view->route = r;
        } else if (addr == "/browse") {
            CoreRoute r;
            r.target = "home";
            out.view->route = r;
            emitScreenFetch("/v1/nav", out);
            emitScreenFetch("/v1/screens/home", out);
        } else if (addr == "/browse/my-list") {
            CoreRoute r;
            r.target = "screen";
            r.screen = "my-list";
            out.view->route = r;
            emitScreenFetch("/v1/screens/my-list", out);
        } else if (addr == "/search") {
            CoreRoute r;
            r.target = "screen";
            r.screen = "search";
            out.view->route = r;
        } else if (addr == "/settings") {
            CoreRoute r;
            r.target = "screen";
            r.screen = "settings";
            out.view->route = r;
        } else if (addr.rfind("/title/", 0) == 0) {
            std::string slug = addr.substr(7);
            std::string key = slug;
            auto dash = key.find('-');
            if (dash != std::string::npos) key[dash] = ':';
            std::string path = key;
            auto colon = path.find(':');
            if (colon != std::string::npos) path[colon] = '/';
            CoreRoute r;
            r.target = "title";
            r.title = key;
            out.view->route = r;
            emitScreenFetch("/v1/titles/" + path, out);
        } else if (addr.rfind("/watch/", 0) == 0) {
            CoreRoute r;
            r.target = "watch";
            r.title = "tv:20";
            int season = 1;
            int ep = 1;
            // Parse `/watch/tv/20/<season>/<episode>` when present.
            const std::size_t s_pos = addr.find("/tv/20/");
            if (s_pos != std::string::npos) {
                const std::string tail = addr.substr(s_pos + 7);
                const std::size_t slash = tail.find('/');
                if (slash != std::string::npos) {
                    season = std::stoi(tail.substr(0, slash));
                    ep = std::stoi(tail.substr(slash + 1));
                }
            }
            watch_season_ = season;
            watch_episode_ = ep;
            out.view->route = r;
            out.view->play = contract::PlayView::read(contract::Json::parse(
                "{\"state\":\"playing\",\"title\":\"tv:20\","
                "\"episode\":{\"season\":" + std::to_string(season) +
                ",\"episode\":" + std::to_string(ep) + "},\"windows\":[]}"));
            CoreEffect open;
            open.kind = CoreEffect::Kind::Player;
            open.player.kind = PlayerOp::Kind::Open;
            open.player.generation = 1;
            out.effects.push_back(open);
        }
    }

    void handleAction(const std::string &id, const CoreActionMsg &a, CoreOutMsg &out) {
        if (a.kind == CoreActionMsg::Kind::Request) {
            CoreEffect eff;
            eff.id = id;
            eff.kind = CoreEffect::Kind::Http;
            eff.http.method = a.req_method;
            eff.http.path = a.req_path;
            eff.http.body = a.req_body.value_or("");
            eff.http.to_screen = false;
            out.effects.push_back(std::move(eff));
        } else if (a.kind == CoreActionMsg::Kind::SignIn) {
            if (!out.view.has_value()) out.view.emplace();
            CoreSession s;
            s.state = "signed_in";
            s.user_id = "u1";
            s.email = a.email;
            out.view->session = s;
            contract::Profile p1;
            p1.id = "p1";
            p1.name = "Alex";
            p1.kids = false;
            p1.main = true;
            p1.has_pin = false;
            p1.language = "en";
            out.view->profiles = std::vector<contract::Profile>{p1};
            CoreRoute r;
            r.target = "profiles";
            out.view->route = r;
        } else if (a.kind == CoreActionMsg::Kind::EnterProfile) {
            if (!out.view.has_value()) out.view.emplace();
            CoreSession s;
            s.state = "signed_in";
            s.profile = a.profile;
            s.scope = "u1:" + a.profile;
            out.view->session = s;
            if (enter_my_list) {
                handleAddress("/browse/my-list", out);
                return;
            }
            CoreRoute r;
            r.target = "home";
            out.view->route = r;
            emitScreenFetch("/v1/nav", out);
            emitScreenFetch("/v1/screens/home", out);
        } else if (a.kind == CoreActionMsg::Kind::Pause) {
            if (!out.view.has_value()) out.view.emplace();
            out.view->play = contract::PlayView::read(contract::Json::parse(
                "{\"state\":\"paused\",\"title\":\"tv:20\","
                "\"episode\":{\"season\":" + std::to_string(watch_season_) +
                ",\"episode\":" + std::to_string(watch_episode_) + "},\"windows\":[]}"));
        } else if (a.kind == CoreActionMsg::Kind::Unpause) {
            if (!out.view.has_value()) out.view.emplace();
            out.view->play = contract::PlayView::read(contract::Json::parse(
                "{\"state\":\"playing\",\"title\":\"tv:20\","
                "\"episode\":{\"season\":" + std::to_string(watch_season_) +
                ",\"episode\":" + std::to_string(watch_episode_) + "},\"windows\":[]}"));
        }
    }

    void handleHttpDone(const CoreEventMsg &, CoreOutMsg &) {}

    void emitScreenFetch(const std::string &path, CoreOutMsg &out) {
        seq_ += 1;
        CoreEffect eff;
        eff.id = "core-http-" + std::to_string(seq_);
        eff.kind = CoreEffect::Kind::Http;
        eff.http.method = "GET";
        eff.http.path = path;
        eff.http.to_screen = true;
        out.effects.push_back(std::move(eff));
    }
};

std::string sampleStringsJson(bool rtl = false) {
    return std::string("{\"lang\":\"") + (rtl ? "ar" : "en") + "\",\"dir\":\"" +
           (rtl ? "rtl" : "ltr") +
           "\",\"texts\":{"
           "\"door.sign_in\":\"Sign In\",\"door.join\":\"Get Started\","
           "\"door.help\":\"Get Help\",\"signin.phone\":\"Use Phone\","
           "\"signin.remote\":\"Use Remote\",\"signin.email\":\"Email\","
           "\"signin.password\":\"Password\",\"common.back\":\"Back\","
           "\"common.next\":\"Next\",\"common.play\":\"Play\",\"common.cancel\":\"Cancel\","
           "\"common.done\":\"Done\",\"error.try_again\":\"Busy right now. Try again in a moment.\","
           "\"player.audio\":\"Audio\",\"player.subtitles\":\"Subtitles\",\"player.other\":\"Other…\","
           "\"report.problem\":\"Report a problem\",\"report.sent\":\"Thanks — your report has been sent.\","
           "\"title.episodes\":\"Episodes\",\"title.episodes_more\":\"Episodes & More\","
           "\"title.more_like\":\"More Like This\",\"title.resume\":\"Resume\","
           "\"row.continue.remove\":\"Remove from row\","
           "\"title.length.minutes.one\":\"{n} minute\",\"title.length.minutes.many\":\"{n} minutes\","
           "\"player.back\":\"Back\",\"player.restart\":\"Start Over\",\"player.next\":\"Next Episode\","
           "\"list.add\":\"Add to My List\",\"list.added\":\"In My List\","
           "\"title.season.number\":\"Season {n}\",\"title.episodes.count\":\"{n} Episodes\","
           "\"title.episode\":\"Episode {n}\",\"title.play_episode\":\"Play Episode {n}\","
           "\"menu.switch\":\"Switch Profiles\",\"menu.settings\":\"Settings\","
           "\"menu.help\":\"Get Help\",\"menu.exit\":\"Exit {brand}\","
           "\"settings.title\":\"Settings\",\"settings.playback\":\"Playback\","
           "\"settings.autoplay_next\":\"Autoplay next episode\",\"settings.on\":\"On\","
           "\"settings.off\":\"Off\",\"search.recommended\":\"Recommended\","
           "\"error.no_server\":\"Cannot connect\",\"say.try_again\":\"Try Again\","
           "\"problem.offline\":\"Offline\",\"problem.retry\":\"Try Again\"}}";
}

std::string sampleNavJson() {
    return "{\"ttl_s\":600,\"items\":["
           "{\"id\":\"n1\",\"label\":\"Home\",\"screen\":\"home\"},"
           "{\"id\":\"n2\",\"label\":\"Films\",\"screen\":\"films\"},"
           "{\"id\":\"n3\",\"label\":\"Series\",\"screen\":\"series\"}]}";
}

std::string sampleHomeJson() {
    return "{\"name\":\"home\",\"ttl_s\":300,\"refresh_on\":[\"focus\"],\"sections\":["
           "{\"id\":\"hero\",\"kind\":\"hero\",\"tiles\":["
           "{\"title\":\"movie:1\",\"name\":\"Lead Film\",\"images\":[]}]},"
           "{\"id\":\"row-1\",\"title\":\"Trending\",\"kind\":\"row\",\"tiles\":["
           "{\"title\":\"movie:10\",\"name\":\"First Movie\",\"images\":[]},"
           "{\"title\":\"movie:11\",\"name\":\"Second Movie\",\"images\":[]}]},"
           "{\"id\":\"row-2\",\"title\":\"Series\",\"kind\":\"row\",\"tiles\":["
           "{\"title\":\"tv:20\",\"name\":\"Star Show\",\"images\":[]},"
           "{\"title\":\"tv:21\",\"name\":\"Night Show\",\"images\":[]}]}]}";
}

std::string sampleSeriesDetailJson() {
    return "{\"title\":\"tv:20\",\"name\":\"Star Show\",\"overview\":\"A space story.\","
           "\"year\":2025,\"genres\":[\"Sci-Fi\"],"
           "\"seasons\":[{\"number\":1,\"episode_count\":2}]}";
}

std::string sampleSeasonJson() {
    return "{\"name\":\"Season 1\",\"number\":1,\"episodes\":["
           "{\"number\":1,\"name\":\"Pilot\",\"overview\":\"Opening chapter.\",\"runtime_min\":48},"
           "{\"number\":2,\"name\":\"Orbit\",\"overview\":\"Second chapter.\",\"runtime_min\":51}]}";
}

void pumpHttp(App &app, const std::map<std::string, std::string> &routes, std::int64_t &t) {
    for (int guard = 0; guard < 16 && !app.outbox().http.empty(); ++guard) {
        auto reqs = app.outbox().http;
        app.clearOutbox();
        for (const auto &req : reqs) {
            t += 5;
            auto it = routes.find(req.path);
            if (it != routes.end()) {
                app.onHttpDone(req.id, 200, {}, it->second, 1700000000000LL + t, t);
            } else {
                app.onHttpDone(req.id, 404, {}, "", 1700000000000LL + t, t);
            }
        }
    }
}

} // namespace

int main() {
    auto bridge = std::make_unique<FakeBridge>();
    FakeBridge *fb = bridge.get();
    App app(std::move(bridge));

    AppConfig cfg;
    cfg.server = "http://127.0.0.1:18499/";
    cfg.brand_name = "Demo";
    cfg.offline_words["error.no_server"] = "No server";
    cfg.offline_words["problem.retry"] = "Try Again";

    {
        auto review = std::make_unique<FakeBridge>();
        auto *core = review.get();
        core->respond_to_start = true;
        core->enter_my_list = true;
        App list_app(std::move(review));
        std::int64_t tick = 100;
        auto wall = [&] { return 1700000000000LL + tick; };
        list_app.start(cfg, wall(), tick);
        pumpHttp(list_app, {{"/v1/strings/en", sampleStringsJson()}}, tick);
        auto resumeAs = [&](const char *profile) {
            core->profile_on_activity = profile;
            list_app.onResume(wall(), tick);
        };
        auto requestId = [&] {
            for (const auto &req : list_app.outbox().http) {
                if (req.path == "/v1/screens/my-list") return req.id;
            }
            return std::string();
        };
        auto listBody = [](const char *name) {
            return std::string(R"({"name":"my-list","ttl_s":300,"refresh_on":[],"sections":[
                {"id":"saved","kind":"row","tiles":[{"title":"movie:1","name":")") +
                name + R"(","images":[]}]}]})";
        };
        resumeAs("p1");
        const auto first = requestId();
        list_app.clearOutbox();
        list_app.onHttpDone(first, 200, {}, listBody("Alex's film"), wall(), tick);
        ok(!first.empty() && list_app.activeScreen() == ActiveScreen::Browse,
           "first profile's My List displays its saved film");
        list_app.clearOutbox();

        list_app.onSuspend(wall(), tick);
        tick += App::kResumeStaleMs + 1;
        list_app.onResume(wall(), tick);
        const auto old = requestId();
        list_app.clearOutbox();
        resumeAs("p2");
        const auto current = requestId();
        list_app.clearOutbox();
        ok(list_app.activeProfile() == std::optional<std::string>("p2") &&
               list_app.activeScreen() == ActiveScreen::Waiting && list_app.currentBrowsePlace() == nullptr,
           "switching profiles hides the first My List while the new list loads");
        list_app.onHttpDone(current, 200, {}, listBody("Chris's film"), wall(), tick);
        list_app.onHttpDone(old, 200, {}, listBody("Alex's film"), wall(), tick);
        const auto *place = list_app.currentBrowsePlace();
        ok(!old.empty() && !current.empty() && place && !place->feed().rows.empty() &&
               place->feed().rows.front().cards.front().name == "Chris's film",
           "a late My List refresh cannot replace the current profile's list");
    }

    {
        using streams::gate::Step;
        auto review = std::make_unique<FakeBridge>();
        review->respond_to_start = true;
        for (const char *id : {"p1", "p2"}) {
            contract::Profile profile;
            profile.id = id;
            profile.name = id;
            profile.has_pin = true;
            profile.language = "en";
            review->starting_profiles.push_back(profile);
        }
        App gate_app(std::move(review));
        std::int64_t tick = 100;
        gate_app.start(cfg, 1700000000000LL + tick, tick);
        pumpHttp(gate_app, {{"/v1/strings/en", sampleStringsJson()}}, tick);
        auto press = [&](Word word) { gate_app.press(word, 1700000000000LL + tick, tick); };
        press(Word::Left);
        press(Word::Ok);
        press(Word::Ok);
        const auto first = gate_app.outbox().http.back();
        gate_app.clearOutbox();
        press(Word::Back);
        press(Word::Down);
        press(Word::Left);
        press(Word::Ok);
        ok(first.path == "/v1/profiles/p1/enter" && gate_app.gate().step() == Step::Pin &&
               gate_app.gate().entered()->id == "p2", "second locked profile has its own PIN panel");
        gate_app.onHttpDone(first.id, 200, {}, "", 1700000000000LL + tick, tick);
        ok(gate_app.gate().step() == Step::Pin && gate_app.gate().editor() == nullptr,
           "first profile's late PIN success cannot open the second profile editor");
        gate_app.clearOutbox();
        press(Word::Ok);
        if (!gate_app.outbox().http.empty()) {
            const auto second = gate_app.outbox().http.back();
            gate_app.onHttpDone(second.id, 200, {}, "", 1700000000000LL + tick, tick);
        }
        ok(gate_app.gate().editor() && gate_app.gate().editor()->person().id == "p2",
           "the current profile's own PIN success opens its editor");
    }

    {
        // Who is watching, asked again after time away: in place of whatever is up, and no way round.
        using streams::gate::Step;
        auto review = std::make_unique<FakeBridge>();
        auto *core = review.get();
        core->respond_to_start = true;
        for (const char *id : {"p1", "p2"}) {
            contract::Profile profile;
            profile.id = id;
            profile.name = id;
            profile.has_pin = true;
            core->starting_profiles.push_back(profile);
        }
        App idle_app(std::move(review));
        std::int64_t tick = 100;
        auto wall = [&] { return 1700000000000LL + tick; };
        idle_app.start(cfg, wall(), tick);
        pumpHttp(idle_app, {{"/v1/strings/en", sampleStringsJson()}}, tick);
        core->profile_on_activity = "p1";
        idle_app.onResume(wall(), tick);
        pumpHttp(idle_app, {{"/v1/screens/home", sampleHomeJson()}}, tick);
        const auto up = idle_app.activeScreen();
        ok(up == ActiveScreen::Browse, "the page is up first");
        auto gate = [&](bool ask) {
            core->gate_on_activity = ask;
            idle_app.onResume(wall(), tick);
        };
        auto press = [&](Word word) { idle_app.press(word, wall(), tick); };
        gate(true);
        ok(idle_app.activeScreen() == ActiveScreen::ProfileGate && idle_app.gate().step() == Step::Chooser,
           "the picker stands in place of the page once it asks");
        const auto asked = core->addresses.size();
        idle_app.clearOutbox();
        for (int n = 0; n < 3; ++n) press(Word::Back);
        press(Word::Search);
        ok(core->addresses.size() == asked && !idle_app.outbox().back_unhandled &&
               idle_app.activeScreen() == ActiveScreen::ProfileGate,
           "Back and Search do not get past it");
        press(Word::Ok);
        ok(idle_app.gate().step() == Step::Pin, "a locked profile asks for its PIN there");
        idle_app.onResume(wall(), tick);
        ok(idle_app.activeScreen() == ActiveScreen::ProfileGate && idle_app.gate().step() == Step::Pin,
           "a view that says nothing of it changes nothing");
        gate(false);
        ok(idle_app.activeScreen() == up, "the page that was up is back");
        gate(true);
        ok(idle_app.gate().step() == Step::Chooser, "a PIN half typed is gone when it asks anew");
        core->signed_out_on_activity = true;
        idle_app.onResume(wall(), tick);
        ok(idle_app.activeScreen() == ActiveScreen::DoorSignIn, "signing out answers it");
    }

    std::int64_t t = 1000;
    ok(app.start(cfg, 1700000000000LL + t, t), "app starts and opens core");
    ok(fb->open_called && app.server() == "http://127.0.0.1:18499",
       "server trailing slash trimmed and core opened");
    ok(app.activeScreen() == ActiveScreen::Waiting, "starts on Waiting while core waits");

    // 1. Lost after 16s timeout, then OK retries.
    app.onTimer(kTimerLost, 1700000000000LL + t + kLostAfterMs, t + kLostAfterMs);
    ok(app.activeScreen() == ActiveScreen::Lost, "switches to Lost after 16s wait");
    const auto &lost_frame = app.render(1700000000000LL + t + kLostAfterMs, t + kLostAfterMs);
    ok(!lost_frame.commands().empty() && streams::scene::clipsAndOpacityBalanced(lost_frame),
       "Lost scene renders cleanly");

    fb->respond_to_start = true;
    t += 20000;
    app.clearOutbox();
    app.press(Word::Ok, 1700000000000LL + t, t);
    ok(fb->open_count == 2, "OK on Lost retries and reopens core");

    std::map<std::string, std::string> routes{
        {"/v1/strings/en", sampleStringsJson(false)},
        {"/v1/strings/ar", sampleStringsJson(true)},
        {"/v1/nav", sampleNavJson()},
        {"/v1/screens/home", sampleHomeJson()},
        {"/v1/titles/tv/20", sampleSeriesDetailJson()},
        {"/v1/titles/tv/20/seasons/1", sampleSeasonJson()},
        {"/v1/screens/search", sampleHomeJson()},
        {"/v1/search/suggest?q=", "{\"items\":[\"Star Show\"]}"},
        {"/v1/search/suggest?q=a", "{\"items\":[\"Alpha\"]}"},
        {"/v1/search?q=a", sampleHomeJson()},
        {"/v1/profiles/me/settings", "{\"autoplay_next\":true,\"autoplay_previews\":true}"},
        {"/v1/devices", "{\"devices\":[]}"},
        {"/v1/account", "{\"id\":\"u1\",\"email\":\"a@b.c\",\"first_name\":\"A\",\"last_name\":\"B\"}"},
        {"/v1/languages", "{\"languages\":[{\"code\":\"en\",\"name\":\"English\",\"dir\":\"ltr\"}]}"},
        {"/v1/notifications/count", "{\"unread\":2}"},
    };
    pumpHttp(app, routes, t);
    ok(app.activeScreen() == ActiveScreen::DoorLanding, "arrives on DoorLanding once strings load");

    // 2. DoorLanding -> SignIn (OK on Get Started).
    app.press(Word::Ok, 1700000000000LL + t, t);
    ok(app.activeScreen() == ActiveScreen::DoorSignIn, "OK on DoorLanding opens SignIn");

    // Switch to Remote tab, enter keyboard, submit SignIn directly via state check.
    app.press(Word::Right, 1700000000000LL + t, t);
    app.press(Word::Down, 1700000000000LL + t, t);
    ok(app.signIn().onKeys(), "Down on Remote pill enters keyboard");

    // Simulate signed-in profile gate by feeding SignIn action via remote keyboard (type 'a', Next, 'b', Next)
    // First letter 'a' is on row 1 col 0; let's just move to Next (row 4 col 1) after pressing a key.
    app.press(Word::Ok, 1700000000000LL + t, t); // types first key ('1')
    for (int i = 0; i < 4; ++i) app.press(Word::Down, 1700000000000LL + t, t);
    app.press(Word::Right, 1700000000000LL + t, t); // Done/Next pill
    app.press(Word::Ok, 1700000000000LL + t, t);    // finishes email -> password
    ok(app.signIn().ask() == streams::door::Ask::Password, "advances from email to password");
    app.press(Word::Up, 1700000000000LL + t, t);    // move off Done pill onto keys
    app.press(Word::Ok, 1700000000000LL + t, t);    // types one char in password
    app.press(Word::Down, 1700000000000LL + t, t);  // back to bottom pill row
    app.press(Word::Right, 1700000000000LL + t, t); // Done pill
    app.press(Word::Ok, 1700000000000LL + t, t);    // submits SignIn
    ok(app.signIn().password().empty(), "password forgotten immediately after submit");
    ok(app.activeScreen() == ActiveScreen::ProfileGate, "sign in lands on ProfileGate");

    // Back at initial ProfileGate must not leave.
    app.press(Word::Back, 1700000000000LL + t, t);
    ok(app.activeScreen() == ActiveScreen::ProfileGate, "Back on initial ProfileGate stays open");

    // Enter Profile -> Home (Browse).
    app.press(Word::Ok, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    ok(app.activeScreen() == ActiveScreen::Browse, "entering profile lands on Browse Home");

    // 3. Zero-allocation check on Browse focus movement (warm up first, then measure).
    t += 100;
    app.clearOutbox();
    app.press(Word::Down, 1700000000000LL + t, t); // Hero -> Row 0
    app.press(Word::Right, 1700000000000LL + t, t); // touches Row 0 memory
    app.render(1700000000000LL + t, t);
    app.clearOutbox();

    g_alloc_count.store(0, std::memory_order_relaxed);
    g_count_allocs.store(true, std::memory_order_relaxed);
    t += 16;
    app.press(Word::Left, 1700000000000LL + t, t);
    (void)app.render(1700000000000LL + t, t);
    t += 16;
    app.press(Word::Right, 1700000000000LL + t, t);
    (void)app.render(1700000000000LL + t, t);
    t += 16;
    app.press(Word::Down, 1700000000000LL + t, t);
    (void)app.render(1700000000000LL + t, t);
    t += 16;
    app.press(Word::Up, 1700000000000LL + t, t);
    (void)app.render(1700000000000LL + t, t);
    g_count_allocs.store(false, std::memory_order_relaxed);
    const std::size_t focus_allocs = g_alloc_count.load(std::memory_order_relaxed);
    std::printf("     browse focus move (4 press+render cycles): %zu heap allocations\n",
                focus_allocs);
    ok(focus_allocs == 0, "zero heap allocations through App::press + App::render on focus move");

    // 4. Down to row 1 (tv:20), open Title -> Episodes -> Watch -> Pause -> Back -> Back -> Browse
    //    must keep row 1 tile 0 focused!
    app.press(Word::Down, 1700000000000LL + t, t); // Row 1 (tv:20)
    ok(app.currentBrowsePlace() != nullptr && app.currentBrowsePlace()->row() == 1 &&
           app.currentBrowsePlace()->column() == 0,
       "focused row 1 col 0 on Browse");
    app.press(Word::Ok, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    ok(app.activeScreen() == ActiveScreen::Title, "OK on tile opens Title");

    auto pressPlay = [&] {
        app.clearOutbox();
        app.press(Word::Ok, 1700000000000LL + t, t);
        for (const auto &req : app.outbox().http) {
            if (req.path == "/v1/titles/tv/20/seasons/1") return req.id;
        }
        return std::string();
    };
    const auto abandoned_play = pressPlay();
    app.clearOutbox();
    app.press(Word::Back, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    app.onHttpDone(abandoned_play, 200, {}, sampleSeasonJson(), 1700000000000LL + t, t);
    ok(!abandoned_play.empty() && app.activeScreen() == ActiveScreen::Browse,
       "a first-season answer arriving after Back stays on Browse");
    if (app.activeScreen() == ActiveScreen::Watch) app.press(Word::Back, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    app.press(Word::Ok, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    const auto failed_play = pressPlay();
    app.clearOutbox();
    app.onHttpDone(failed_play, 503, {}, "", 1700000000000LL + t, t);
    ok(!failed_play.empty() && app.activeScreen() == ActiveScreen::Title,
       "a failed first-season answer cannot start episode one");
    if (app.activeScreen() == ActiveScreen::Watch) app.press(Word::Back, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    const auto chosen_play = pressPlay();
    app.clearOutbox();
    t += 120;
    app.onHttpDone(chosen_play, 200, {}, sampleSeasonJson(), 1700000000000LL + t, t);
    ok(!chosen_play.empty() && app.activeScreen() == ActiveScreen::Watch &&
           fb->address_wall_ms == static_cast<std::uint64_t>(1700000000000LL + t) &&
           fb->address_mono_ms == static_cast<std::uint64_t>(t),
       "the wanted first season starts playback with the reply clocks");
    if (app.activeScreen() == ActiveScreen::Watch) app.press(Word::Back, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);

    // Menu: Play (0), Episodes (1)
    app.press(Word::Down, 1700000000000LL + t, t);
    app.press(Word::Ok, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    ok(app.activeScreen() == ActiveScreen::Episodes, "OK on Episodes opens Episodes scene");
    ok(app.currentTitle() != nullptr && app.currentTitle()->episodes() != nullptr &&
           app.currentTitle()->episodes()->episodes().size() == 2,
       "season 1 episodes loaded");

    // OK on Episode 1 -> Watch
    app.press(Word::Ok, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    ok(app.activeScreen() == ActiveScreen::Watch, "OK on episode opens Watch");
    PlayerEvent embedded;
    embedded.kind = PlayerEvent::Kind::Tracks;
    embedded.audio = {{"0", "English", "en", true, false}, {"1", "French", "fr", false, false}};
    embedded.text = {{"0", "French", "fr", false, false}};
    const auto track_events = fb->driver_events.size();
    app.onPlayerEvent(14, embedded, 1700000000000LL + t, t);
    ok(fb->driver_events.size() == track_events,
       "a track event from another playback generation cannot change the current item");
    app.onPlayerEvent(1, embedded, 1700000000000LL + t, t);
    ok(fb->driver_events.size() > track_events && fb->driver_events.back().audio[1].lang == "fr",
       "the active track report keeps the embedded choices and selection");
    ok(mediaTrackIndex(embedded.audio[1].id, 2) == std::optional<std::uint32_t>(1) &&
           !mediaTrackIndex("2", 2) && !mediaTrackIndex("1x", 2) &&
           !mediaTrackIndex(std::nullopt, 2),
       "native selection IDs identify in-range tracks and Off has no index");

    // Gap 5: in-player Episodes picker pauses playback, lists episodes, Back resumes, and
    // selecting another episode swaps playback directly to that episode.
    {
        auto frameHasText = [](const streams::scene::Frame &fr, std::string_view needle) {
            for (const auto &c : fr.commands()) {
                if (c.kind == streams::scene::Kind::Text && fr.view(c.span) == needle) return true;
            }
            return false;
        };
        // Navigate from Bar up to Top controls and find the Episodes control.
        app.press(Word::Up, 1700000000000LL + t, t);
        bool saw_episodes_ctrl = false;
        for (int step = 0; step < 5; ++step) {
            if (frameHasText(app.render(1700000000000LL + t, t), "Episodes")) {
                saw_episodes_ctrl = true;
                break;
            }
            app.press(Word::Right, 1700000000000LL + t, t);
        }
        ok(saw_episodes_ctrl, "series playback offers an Episodes control in Watch");

        // Open the in-player Episodes picker -> pauses video and fetches season episodes.
        app.press(Word::Ok, 1700000000000LL + t, t);
        pumpHttp(app, routes, t);
        const auto &ep_frame = app.render(1700000000000LL + t, t);
        ok(app.watch().paused() && frameHasText(ep_frame, "Pilot") &&
               frameHasText(ep_frame, "Orbit"),
           "opening in-player Episodes pauses playback and renders the season's episodes");

        // Back closes the picker and resumes playback without leaving Watch.
        app.press(Word::Back, 1700000000000LL + t, t);
        ok(app.activeScreen() == ActiveScreen::Watch && !app.watch().paused(),
           "Back closes in-player Episodes and resumes playback");

        // Re-open picker, move to episode 2 (Orbit), and press OK -> switches to S1:E2.
        app.press(Word::Ok, 1700000000000LL + t, t);
        pumpHttp(app, routes, t);
        app.press(Word::Down, 1700000000000LL + t, t);
        app.press(Word::Ok, 1700000000000LL + t, t);
        pumpHttp(app, routes, t);
        ok(app.activeScreen() == ActiveScreen::Watch && app.watch().play().has_episode &&
               app.watch().play().episode.season == 1 && app.watch().play().episode.episode == 2,
           "picking episode 2 inside Watch switches playback directly to S1:E2");
    }

    // Pause in Watch
    app.press(Word::Ok, 1700000000000LL + t, t);
    ok(app.watch().paused(), "OK toggles Watch to paused");

    // Back from Watch -> stops playback & returns to Title (Episodes remembered) -> Back -> Title -> Back -> Browse
    app.press(Word::Back, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    ok(app.activeScreen() == ActiveScreen::Episodes, "Back from Watch returns to Episodes");
    app.press(Word::Back, 1700000000000LL + t, t);
    ok(app.activeScreen() == ActiveScreen::Title, "Back from Episodes returns to Title Summary");
    app.press(Word::Back, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    ok(app.activeScreen() == ActiveScreen::Browse, "Back from Title returns to Browse");
    ok(app.currentBrowsePlace() != nullptr &&
           app.currentBrowsePlace()->where() == streams::place::Place::Where::Row &&
           app.currentBrowsePlace()->row() == 1 && app.currentBrowsePlace()->column() == 0,
       "Browse focus preserved on row 1 col 0 after round-trip");

    // 5. Open ProfileMenu -> Settings -> toggle setting -> Back
    app.press(Word::Back, 1700000000000LL + t, t); // Row -> Hero
    app.press(Word::Back, 1700000000000LL + t, t); // Hero -> Top
    app.press(Word::Left, 1700000000000LL + t, t); // Tab 0 -> Search
    app.press(Word::Left, 1700000000000LL + t, t); // Search -> Who
    app.press(Word::Ok, 1700000000000LL + t, t);
    ok(app.profileMenuOpen(), "OK on Who opens ProfileMenu");
    app.press(Word::Down, 1700000000000LL + t, t); // Settings
    app.press(Word::Ok, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    ok(app.activeScreen() == ActiveScreen::Settings, "ProfileMenu opens Settings");
    app.press(Word::Right, 1700000000000LL + t, t); // enters right pane
    const std::size_t actions_before = fb->actions.size();
    app.press(Word::Ok, 1700000000000LL + t, t); // toggles autoplay_next
    ok(fb->actions.size() > actions_before &&
           fb->actions.back().kind == CoreActionMsg::Kind::Command &&
           fb->actions.back().command.kind == CoreCommandMsg::Kind::Setting,
       "Settings toggle emits Command::Setting");
    app.press(Word::Back, 1700000000000LL + t, t); // right -> left
    app.press(Word::Back, 1700000000000LL + t, t); // leaves Settings -> Browse
    pumpHttp(app, routes, t);
    ok(app.activeScreen() == ActiveScreen::Browse, "Back from Settings returns to Browse");

    // 6. Search debounce and state preservation.
    app.press(Word::Right, 1700000000000LL + t, t); // Who -> Search
    app.press(Word::Ok, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    ok(app.activeScreen() == ActiveScreen::Search, "Search opens from TopBar");
    app.press(Word::Ok, 1700000000000LL + t, t); // types 'a'
    ok(app.search().text() == "a", "LetterGrid types 'a'");
    app.onTimer(kTimerSearchDebounce, 1700000000000LL + t + kSearchSettleMs, t + kSearchSettleMs);
    pumpHttp(app, routes, t);
    ok(!app.search().results().empty(), "Search debounce fetches and lands results");
    app.press(Word::Back, 1700000000000LL + t, t);
    pumpHttp(app, routes, t);
    ok(app.activeScreen() == ActiveScreen::Browse, "Back from Search returns to Browse");

    // 7. RTL mirroring on Browse, LTR preserved on Watch.
    // Switch strings to Arabic via fake reload of /v1/strings/ar:
    {
        auto b2 = std::make_unique<FakeBridge>();
        b2->respond_to_start = true;
        App rtl_app(std::move(b2));
        AppConfig rcfg = cfg;
        rcfg.initial_language = "ar";
        std::int64_t rt = 1000;
        rtl_app.start(rcfg, 1700000000000LL + rt, rt);
        pumpHttp(rtl_app, routes, rt);
        ok(rtl_app.isRtl(), "Arabic strings activate RTL");
        // On Landing, default stop is Join (rightmost). Turning Left in RTL moves to next logical
        // stop (Right -> trending card if any, or stays on Join; pressing Right in RTL turns to
        // Left -> moves from Join to SignIn!).
        rtl_app.press(Word::Right, 1700000000000LL + rt, rt);
        ok(rtl_app.landing().at() == streams::door::Stop::SignIn,
           "RTL mirrors Right to logical Left on non-Watch screen");
    }

    // ------------------------------------------------------------------ Xbox shortcuts (Point 1)
    // Every screen above was reached strictly with {Up, Down, Left, Right, Ok, Back}, proving
    // every shortcut below is a pure second way.
    {
        // Back on Browse Home (app is currently on Browse after Search Back).
        ok(app.activeScreen() == ActiveScreen::Browse, "shortcuts start on Browse");
        // Move into row 1 (tv:20) and test View toggle to TopBar and back to exact row & col.
        while (app.currentBrowsePlace() &&
               (app.currentBrowsePlace()->where() != streams::place::Place::Where::Row ||
                app.currentBrowsePlace()->row() < 1)) {
            app.press(Word::Down, 1700000000000LL + t, t);
        }
        const int r0 = app.currentBrowsePlace()->row();
        const int c0 = app.currentBrowsePlace()->column();
        app.press(Word::TopBar, 1700000000000LL + t, t);
        ok(app.currentBrowsePlace()->where() == streams::place::Place::Where::Top,
           "View (Word::TopBar) jumps from Browse row to TopBar");
        app.press(Word::TopBar, 1700000000000LL + t, t);
        ok(app.currentBrowsePlace()->where() == streams::place::Place::Where::Row &&
               app.currentBrowsePlace()->row() == r0 && app.currentBrowsePlace()->column() == c0,
           "View again returns to the exact same Browse row and tile");

        // Menu (Word::Options) on a focused tile opens that title's options page (Title).
        app.press(Word::Options, 1700000000000LL + t, t);
        pumpHttp(app, routes, t);
        ok(app.activeScreen() == ActiveScreen::Title,
           "Menu (Word::Options) on a focused tile opens Title page");

        // Y (Word::Search) from Title opens Search; Y while on Search (keyboard open) stays put.
        app.press(Word::Search, 1700000000000LL + t, t);
        pumpHttp(app, routes, t);
        ok(app.activeScreen() == ActiveScreen::Search, "Y (Word::Search) opens Search from Title");
        app.press(Word::Search, 1700000000000LL + t, t);
        ok(app.activeScreen() == ActiveScreen::Search,
           "Y does not re-trigger Search when Search keyboard is already open");
        app.press(Word::Back, 1700000000000LL + t, t); // Search -> Title
        pumpHttp(app, routes, t);
        ok(app.activeScreen() == ActiveScreen::Title, "Back from Y-opened Search returns to Title");

        // Open Watch from Title (line 0 = Play), verify Y is ignored in Watch, and LB/RB seek.
        app.press(Word::Up, 1700000000000LL + t, t);   // ensure line 0 (Play)
        app.press(Word::Ok, 1700000000000LL + t, t);   // Play
        pumpHttp(app, routes, t);
        ok(app.activeScreen() == ActiveScreen::Watch, "Play enters Watch for shortcut check");
        PlayerEvent pos_ev;
        pos_ev.kind = PlayerEvent::Kind::Position;
        pos_ev.time_ms = 60000;
        pos_ev.has_duration = true;
        pos_ev.duration_ms = 600000;
        app.onPlayerEvent(1, pos_ev, 1700000000000LL + t, t);
        app.press(Word::Search, 1700000000000LL + t, t);
        ok(app.activeScreen() == ActiveScreen::Watch, "Y (Word::Search) is ignored inside Watch");

        app.press(Word::PageRight, 1700000000000LL + t, t); // RB skips forward 10 s
        ok(app.watch().displayedPositionMs() == 60000 + streams::watch::SeekMs,
           "RB (Word::PageRight) skips forward by SeekMs in Watch");
        app.press(Word::PageLeft, 1700000000000LL + t, t); // LB skips back 10 s
        ok(app.watch().displayedPositionMs() == 60000,
           "LB (Word::PageLeft) skips back by SeekMs in Watch");
        app.press(Word::Back, 1700000000000LL + t, t); // Watch -> Title
        pumpHttp(app, routes, t);
        app.press(Word::Back, 1700000000000LL + t, t); // Title -> Browse
        pumpHttp(app, routes, t);
    }

    // ------------------------------------------------------------------ Unified B rule (Point 2)
    // Closes what is open, then goes back, then to the top bar, and at the top of Home on its own
    // tab leaves B unhandled (`outbox().back_unhandled == true`) so the console leaves the app.
    // Never a trap, never two steps for one press.
    {
        // On Browse row 1: B steps to Hero (1 step, handled).
        ok(app.activeScreen() == ActiveScreen::Browse &&
               app.currentBrowsePlace()->where() == streams::place::Place::Where::Row,
           "B test starts on Browse row");
        app.press(Word::Back, 1700000000000LL + t, t);
        ok(!app.outbox().back_unhandled &&
               app.currentBrowsePlace()->where() == streams::place::Place::Where::Hero,
           "B from Browse row steps once to Hero (handled)");
        // B from Hero steps to TopBar (1 step, handled).
        app.press(Word::Back, 1700000000000LL + t, t);
        ok(!app.outbox().back_unhandled &&
               app.currentBrowsePlace()->where() == streams::place::Place::Where::Top,
           "B from Hero steps once to TopBar (handled)");
        // Wander to Who, open ProfileMenu -> B closes ProfileMenu (1 step, handled).
        app.press(Word::Left, 1700000000000LL + t, t); // Tab 0 -> Search
        app.press(Word::Left, 1700000000000LL + t, t); // Search -> Who
        app.press(Word::Ok, 1700000000000LL + t, t);
        ok(app.profileMenuOpen(), "ProfileMenu opened for B overlay check");
        app.press(Word::Back, 1700000000000LL + t, t);
        ok(!app.profileMenuOpen() && !app.outbox().back_unhandled &&
               app.currentBrowsePlace()->tab() == streams::place::Feed::WHO_TAB,
           "B closes ProfileMenu in one step without moving bar focus");
        // B while focused on Who returns focus to Home's own tab first (1 step, handled).
        app.press(Word::Back, 1700000000000LL + t, t);
        ok(!app.outbox().back_unhandled && app.currentBrowsePlace()->tab() == 0,
           "B from wandered TopBar focus returns to Home tab (1 step, handled)");
        // B at the top of Home on its own tab leaves B to the system!
        app.press(Word::Back, 1700000000000LL + t, t);
        ok(app.outbox().back_unhandled && app.activeScreen() == ActiveScreen::Browse,
           "B at the top of Home leaves back_unhandled=true for the system");

        // DoorLanding page 0 also leaves B to the system (never traps).
        auto b_door = std::make_unique<FakeBridge>();
        b_door->respond_to_start = true;
        App door_app(std::move(b_door));
        std::int64_t dt = 1000;
        door_app.start(cfg, 1700000000000LL + dt, dt);
        pumpHttp(door_app, routes, dt);
        ok(door_app.activeScreen() == ActiveScreen::DoorLanding, "door app at DoorLanding");
        door_app.press(Word::Back, 1700000000000LL + dt, dt);
        ok(door_app.outbox().back_unhandled,
           "B on DoorLanding page 0 leaves back_unhandled=true for the system");
    }

    // -------------------------------------------------------- Console lifecycle (Point 3)
    // Leaving to Xbox Home, coming back, and Quick Resume:
    //  * Watch flushes position + pauses on suspend;
    //  * Short resume keeps page & focus with no redundant fetch;
    //  * Long Quick Resume refreshes stale rows while keeping exact page & tile focus;
    //  * Signed-out session on resume goes cleanly to SignIn / DoorLanding.
    {
        // 3a. Move to row 1 col 0 (`tv:20`), open Title -> Play -> report position -> suspend.
        while (app.currentBrowsePlace() &&
               (app.currentBrowsePlace()->where() != streams::place::Place::Where::Row ||
                app.currentBrowsePlace()->row() < 1)) {
            app.press(Word::Down, 1700000000000LL + t, t);
        }
        app.press(Word::Ok, 1700000000000LL + t, t); // Title (already focused on Play)
        pumpHttp(app, routes, t);
        app.press(Word::Ok, 1700000000000LL + t, t); // Watch
        pumpHttp(app, routes, t);
        ok(app.activeScreen() == ActiveScreen::Watch, "lifecycle test enters Watch");
        PlayerEvent pe;
        pe.kind = PlayerEvent::Kind::Position;
        pe.time_ms = 95000;
        pe.has_duration = true;
        pe.duration_ms = 600000;
        app.onPlayerEvent(1, pe, 1700000000000LL + t, t);

        const std::size_t actions_before_susp = fb->actions.size();
        const std::size_t drivers_before_susp = fb->driver_events.size();
        app.clearOutbox();
        app.onSuspend(1700000000000LL + t, t);
        bool saw_pause_action = false;
        for (std::size_t i = actions_before_susp; i < fb->actions.size(); ++i) {
            if (fb->actions[i].kind == CoreActionMsg::Kind::Pause) saw_pause_action = true;
        }
        bool saw_pos_flush = false;
        for (std::size_t i = drivers_before_susp; i < fb->driver_events.size(); ++i) {
            if (fb->driver_events[i].kind == PlayerEvent::Kind::Position &&
                fb->driver_events[i].time_ms == 95000) {
                saw_pos_flush = true;
            }
        }
        bool saw_player_pause = false;
        for (const auto &pop : app.outbox().player) {
            if (pop.kind == PlayerOp::Kind::Pause) saw_player_pause = true;
        }
        ok(saw_pos_flush && saw_pause_action && saw_player_pause,
           "onSuspend in Watch flushes position (95000 ms) and pauses both core and video player");

        // Resume Watch after 20 s -> stays in Watch.
        t += 20000;
        app.onResume(1700000000000LL + t, t);
        ok(app.activeScreen() == ActiveScreen::Watch, "short resume stays on Watch");

        // Return to Browse row 1 col 0 (`tv:20`).
        app.press(Word::Back, 1700000000000LL + t, t); // Watch -> Title
        pumpHttp(app, routes, t);
        app.press(Word::Back, 1700000000000LL + t, t); // Title -> Browse
        pumpHttp(app, routes, t);
        ok(app.activeScreen() == ActiveScreen::Browse &&
               app.currentBrowsePlace()->row() == 1 && app.currentBrowsePlace()->column() == 0,
           "back on Browse row 1 col 0 before Quick Resume check");

        // 3b. Short suspend (10 s < TTL) on Browse -> resumes on same row/col with no refetch.
        app.onSuspend(1700000000000LL + t, t);
        app.clearOutbox();
        t += 10000;
        app.onResume(1700000000000LL + t, t);
        ok(app.outbox().http.empty() && app.currentBrowsePlace()->row() == 1 &&
               app.currentBrowsePlace()->column() == 0,
           "short resume keeps same Browse focus with no redundant HTTP refresh");

        // 3c. Long Quick Resume (10 min > TTL) -> refreshes rows while preserving exact row & col!
        app.onSuspend(1700000000000LL + t, t);
        app.clearOutbox();
        t += 10 * 60 * 1000;
        app.onResume(1700000000000LL + t, t);
        bool asked_refresh = !app.outbox().http.empty();
        pumpHttp(app, routes, t);
        ok(asked_refresh && app.activeScreen() == ActiveScreen::Browse &&
               app.currentBrowsePlace()->row() == 1 && app.currentBrowsePlace()->column() == 0,
           "Quick Resume after stale interval refreshes rows and keeps exact focus");

        // -------------------------------------------------------- Media manners (Point 4)
        // Before Watch: screen sleep allowed, HDMI/HDCP inactive, SMTC inactive.
        ok(!app.keepScreenAwake() && !app.desiredDisplayMode().active &&
               !app.mediaControlState().active,
           "Browse keeps screen awake off, HDMI/HDCP off, and SMTC inactive");

        // Enter Watch on tv:20.
        app.press(Word::Ok, 1700000000000LL + t, t); // Title
        pumpHttp(app, routes, t);
        app.press(Word::Ok, 1700000000000LL + t, t); // Watch
        pumpHttp(app, routes, t);
        PlayerEvent pe2;
        pe2.kind = PlayerEvent::Kind::Position;
        pe2.time_ms = 50000;
        pe2.has_duration = true;
        pe2.duration_ms = 600000;
        pe2.has_video_width = true;
        pe2.video_width = 3840;
        app.onPlayerEvent(1, pe2, 1700000000000LL + t, t);
        ok(app.keepScreenAwake() && app.desiredDisplayMode().active &&
               app.desiredDisplayMode().hdr && app.desiredDisplayMode().hdcp_required &&
               app.mediaControlState().active && app.mediaControlState().playing &&
               app.mediaControlState().can_seek,
           "playing Watch activates DisplayRequest, HDMI HDR/HDCP mode, and playing SMTC");

        // SMTC Pause -> pauses playback and releases DisplayRequest (keepScreenAwake == false),
        // while keeping HDMI/HDCP active until Watch exits or suspends.
        app.onMediaControl(MediaControlCmd::Pause, 1700000000000LL + t, t);
        ok(app.watch().paused() && !app.keepScreenAwake() && !app.mediaControlState().playing &&
               app.desiredDisplayMode().active,
           "SMTC Pause pauses playback and releases screen wake lock");

        // SMTC Play -> resumes playback and re-acquires DisplayRequest.
        app.onMediaControl(MediaControlCmd::Play, 1700000000000LL + t, t);
        ok(!app.watch().paused() && app.keepScreenAwake() && app.mediaControlState().playing,
           "SMTC Play unpauses playback and restores screen wake lock");

        // SMTC SkipForward / SkipBack -> seeks by SeekMs.
        app.onMediaControl(MediaControlCmd::SkipForward, 1700000000000LL + t, t);
        ok(app.watch().displayedPositionMs() == 50000 + streams::watch::SeekMs,
           "SMTC SkipForward skips forward by SeekMs");
        app.onMediaControl(MediaControlCmd::SkipBack, 1700000000000LL + t, t);
        ok(app.watch().displayedPositionMs() == 50000, "SMTC SkipBack skips back by SeekMs");

        // Suspend during Watch -> releases DisplayRequest, HDMI mode, HDCP, and SMTC immediately!
        app.onSuspend(1700000000000LL + t, t);
        ok(!app.keepScreenAwake() && !app.desiredDisplayMode().active &&
               !app.desiredDisplayMode().hdcp_required && !app.mediaControlState().active,
           "onSuspend releases screen wake lock, restores HDMI mode, drops HDCP, and disables SMTC");
        t += 5000;
        app.onResume(1700000000000LL + t, t);

        // SMTC Stop -> exits Watch and restores HDMI/HDCP/awake/SMTC to inactive!
        app.onMediaControl(MediaControlCmd::Stop, 1700000000000LL + t, t);
        pumpHttp(app, routes, t);
        ok(app.activeScreen() == ActiveScreen::Title && !app.keepScreenAwake() &&
               !app.desiredDisplayMode().active && !app.mediaControlState().active,
           "SMTC Stop leaves Watch and restores display mode, HDCP, wake lock, and SMTC");
        app.press(Word::Back, 1700000000000LL + t, t); // Title -> Browse
        pumpHttp(app, routes, t);

        // -------------------------------------------------------- Navigation sounds (Point 5)
        // Browse move -> Move; ProfileMenu open/close -> Open/Close; OK on tile -> Choose;
        // Back -> Back; inside Watch -> strictly None; sound disabled -> strictly None.
        app.press(Word::Right, 1700000000000LL + t, t);
        ok(app.outbox().sound == SoundCue::Move, "Browse focus move emits SoundCue::Move");
        app.press(Word::Left, 1700000000000LL + t, t); // back to col 0 (tv:20)
        app.press(Word::Ok, 1700000000000LL + t, t);   // Title
        ok(app.outbox().sound == SoundCue::Choose, "OK on Browse tile emits SoundCue::Choose");
        pumpHttp(app, routes, t);
        app.press(Word::Ok, 1700000000000LL + t, t); // Watch
        pumpHttp(app, routes, t);
        app.press(Word::Ok, 1700000000000LL + t, t); // Pause inside Watch
        ok(app.outbox().sound == SoundCue::None, "press inside Watch emits no UI sound");
        app.press(Word::PageRight, 1700000000000LL + t, t);
        ok(app.outbox().sound == SoundCue::None, "seek inside Watch emits no UI sound");
        app.press(Word::Back, 1700000000000LL + t, t); // Watch -> Title
        ok(app.outbox().sound == SoundCue::None, "Back inside Watch emits no UI sound");
        pumpHttp(app, routes, t);
        app.press(Word::Back, 1700000000000LL + t, t); // Title -> Browse
        ok(app.outbox().sound == SoundCue::Back, "Back from Title emits SoundCue::Back");
        pumpHttp(app, routes, t);

        // Open/Close ProfileMenu emit Open and Close cues.
        app.press(Word::TopBar, 1700000000000LL + t, t); // Jump to TopBar
        app.press(Word::Left, 1700000000000LL + t, t);   // Search
        app.press(Word::Left, 1700000000000LL + t, t);   // Who
        app.press(Word::Ok, 1700000000000LL + t, t);     // Open ProfileMenu
        ok(app.profileMenuOpen() && app.outbox().sound == SoundCue::Open,
           "opening ProfileMenu emits SoundCue::Open");
        app.press(Word::Back, 1700000000000LL + t, t);   // Close ProfileMenu
        ok(!app.profileMenuOpen() && app.outbox().sound == SoundCue::Close,
           "closing ProfileMenu emits SoundCue::Close");
        app.press(Word::TopBar, 1700000000000LL + t, t); // Return to Row 1

        // Muted console sounds suppress every cue.
        app.setSoundEnabled(false);
        app.press(Word::Right, 1700000000000LL + t, t);
        ok(app.outbox().sound == SoundCue::None, "disabled sound suppresses Move cue");
        app.setSoundEnabled(true);

        // Same-frame focus move (Point 6): pressing Left updates the rendered focused tile index
        // in the very next render() call with zero frame lag.
        const auto &before_f = app.render(1700000000000LL + t, t);
        int focused_before = -1;
        for (const auto &c : before_f.commands()) {
            if (c.focused && c.role == streams::scene::Role::Tile) {
                focused_before = c.index;
                break;
            }
        }
        app.press(Word::Left, 1700000000000LL + t, t);
        const auto &after_f = app.render(1700000000000LL + t, t);
        int focused_after = -1;
        for (const auto &c : after_f.commands()) {
            if (c.focused && c.role == streams::scene::Role::Tile) {
                focused_after = c.index;
                break;
            }
        }
        ok(focused_before >= 0 && focused_after >= 0 && focused_after != focused_before,
           "focus moves in the exact same frame as the press (zero frame lag)");

        // Controller Y hint toggle (Point 7): hidden by default / on remote input, shown beside
        // Search only while last press came from a controller, hidden again on remote press.
        auto hasYHint = [](const streams::scene::Frame &fr) {
            for (const auto &c : fr.commands()) {
                if (c.kind == streams::scene::Kind::Text && c.role == streams::scene::Role::Badge &&
                    c.index == streams::place::Feed::SEARCH_TAB && fr.view(c.span) == "Y") {
                    return true;
                }
            }
            return false;
        };
        ok(!app.controllerHintsVisible() && !hasYHint(app.render(1700000000000LL + t, t)),
           "Y controller hint is hidden by default before controller input");
        app.press(Word::Right, 1700000000000LL + t, t, streams::remote::InputSource::Controller);
        ok(app.controllerHintsVisible() && hasYHint(app.render(1700000000000LL + t, t)),
           "controller press shows icon-only Y hint beside Search");
        app.press(Word::Left, 1700000000000LL + t, t, streams::remote::InputSource::Remote);
        ok(!app.controllerHintsVisible() && !hasYHint(app.render(1700000000000LL + t, t)),
           "remote press hides Y hint again");

        // Idle animation window (Review 10): vertical row glide animates for RISE_MS and settles.
        t += streams::paint::Glide::RISE_MS + 10;
        ok(!app.animating(t), "idle Browse home is not animating after prior move settles");
        app.press(Word::Up, 1700000000000LL + t, t);
        ok(app.animating(t), "Browse row glide animates immediately after vertical move");
        ok(app.animating(t + streams::paint::Glide::RISE_MS - 1),
           "Browse row glide stays animating until RISE_MS completes");
        ok(!app.animating(t + streams::paint::Glide::RISE_MS),
           "Browse row glide stops animating once settled");

        // 3d. Quick Resume when session was signed out while away -> routes cleanly to Sign In!
        app.onSuspend(1700000000000LL + t, t);
        app.clearOutbox();
        t += 15 * 60 * 1000;
        fb->signed_out_on_activity = true;
        app.onResume(1700000000000LL + t, t);
        ok(app.activeScreen() == ActiveScreen::DoorSignIn,
           "Quick Resume with signed-out session routes cleanly to Sign In");
    }

    // ------------------------------------------------------------------ Gap 11: Remove from Continue Watching
    {
        auto cw_bridge = std::make_unique<FakeBridge>();
        auto *cw_core = cw_bridge.get();
        cw_core->respond_to_start = true;
        contract::Profile p1;
        p1.id = "p1";
        p1.name = "Alex";
        p1.kids = false;
        p1.main = true;
        p1.has_pin = false;
        p1.language = "en";
        cw_core->starting_profiles = {p1};
        App cw_app(std::move(cw_bridge));
        std::int64_t ct = 2000;
        const std::string cw_home =
            "{\"name\":\"home\",\"ttl_s\":300,\"refresh_on\":[\"focus\"],\"sections\":["
            "{\"id\":\"cw\",\"title\":\"Continue Watching\",\"kind\":\"continue\",\"tiles\":["
            "{\"title\":\"movie:10\",\"name\":\"Started Film\",\"images\":[],\"percent\":42},"
            "{\"title\":\"movie:11\",\"name\":\"Other Started\",\"images\":[],\"percent\":15}]},"
            "{\"id\":\"row-1\",\"title\":\"Popular\",\"kind\":\"row\",\"tiles\":["
            "{\"title\":\"movie:12\",\"name\":\"Popular Film\",\"images\":[]}]}]}";
        const std::string cw_detail =
            "{\"title\":\"movie:10\",\"name\":\"Started Film\",\"overview\":\"Half watched.\","
            "\"year\":2025,\"genres\":[\"Drama\"],\"runtime_min\":95,"
            "\"resume\":{\"position_s\":1800}}";
        std::map<std::string, std::string> cw_routes{
            {"/v1/strings/en", sampleStringsJson(false)},
            {"/v1/nav", sampleNavJson()},
            {"/v1/screens/home", cw_home},
            {"/v1/titles/movie/10", cw_detail},
            {"/v1/notifications/count", "{\"unread\":0}"},
        };
        cw_app.start(cfg, 1700000000000LL + ct, ct);
        pumpHttp(cw_app, cw_routes, ct);
        cw_app.press(Word::Ok, 1700000000000LL + ct, ct); // enter profile p1 -> Home
        pumpHttp(cw_app, cw_routes, ct);

        // Focus Continue Watching row (row 0, movie:10) and open its Title page.
        while (cw_app.currentBrowsePlace() != nullptr &&
               cw_app.currentBrowsePlace()->where() != streams::place::Place::Where::Row) {
            cw_app.press(Word::Down, 1700000000000LL + ct, ct);
        }
        cw_app.press(Word::Ok, 1700000000000LL + ct, ct);
        pumpHttp(cw_app, cw_routes, ct);
        ok(cw_app.activeScreen() == ActiveScreen::Title,
           "opening a Continue Watching tile enters its Title page");

        auto hasText = [](const streams::scene::Frame &fr, std::string_view needle) {
            for (const auto &c : fr.commands()) {
                if (c.kind == streams::scene::Kind::Text && fr.view(c.span) == needle) return true;
            }
            return false;
        };
        const auto &before_rm = cw_app.render(1700000000000LL + ct, ct);
        ok(hasText(before_rm, "Remove from row"),
           "a title with resume progress offers Remove from row on its Title page");

        // Menu: Resume (0), My List (1), Remove from row (2). Move to Remove and press OK.
        cw_app.press(Word::Down, 1700000000000LL + ct, ct);
        cw_app.press(Word::Down, 1700000000000LL + ct, ct);
        cw_app.press(Word::Ok, 1700000000000LL + ct, ct);
        bool sent_hide = false;
        for (const auto &a : cw_core->actions) {
            if (a.kind == CoreActionMsg::Kind::Command &&
                a.command.kind == CoreCommandMsg::Kind::Hide && a.command.title == "movie:10") {
                sent_hide = true;
            }
        }
        ok(sent_hide, "Remove from row emits Command::Hide for the title");
        const auto &after_rm = cw_app.render(1700000000000LL + ct, ct);
        ok(!hasText(after_rm, "Remove from row") && hasText(after_rm, "Play"),
           "removing from Continue Watching clears the Remove from row line and restores Play");

        // Back to Browse (before any HTTP reload): movie:10 is already removed from Continue Watching.
        cw_app.press(Word::Back, 1700000000000LL + ct, ct);
        const auto *place = cw_app.currentBrowsePlace();
        bool still_in_cw = false;
        if (place != nullptr) {
            for (const auto &row : place->feed().rows) {
                if (!row.isContinue()) continue;
                for (const auto &card : row.cards) {
                    if (card.key == "movie:10") still_in_cw = true;
                }
            }
        }
        ok(!still_in_cw, "removed title disappears from Continue Watching on Home immediately");
    }

    // ------------------------------------------------------------------ Gap 16: In-player Report a problem
    {
        auto rep_bridge = std::make_unique<FakeBridge>();
        auto *rep_core = rep_bridge.get();
        rep_core->respond_to_start = true;
        contract::Profile p1;
        p1.id = "p1";
        p1.name = "Alex";
        p1.kids = false;
        p1.main = true;
        p1.has_pin = false;
        p1.language = "en";
        rep_core->starting_profiles = {p1};
        App rep_app(std::move(rep_bridge));
        std::int64_t rt = 3000;
        std::map<std::string, std::string> rep_routes{
            {"/v1/strings/en", sampleStringsJson(false)},
            {"/v1/nav", sampleNavJson()},
            {"/v1/screens/home", sampleHomeJson()},
            {"/v1/titles/tv/20", sampleSeriesDetailJson()},
            {"/v1/titles/tv/20/seasons/1", sampleSeasonJson()},
            {"/v1/profiles/me/settings", "{\"autoplay_next\":true,\"autoplay_previews\":true}"},
            {"/v1/notifications/count", "{\"unread\":0}"},
        };
        rep_app.start(cfg, 1700000000000LL + rt, rt);
        pumpHttp(rep_app, rep_routes, rt);
        rep_app.press(Word::Ok, 1700000000000LL + rt, rt); // enter profile p1 -> Home
        pumpHttp(rep_app, rep_routes, rt);
        // Open tv:20 (row 1) -> Play -> Watch S1:E1.
        rep_app.press(Word::Down, 1700000000000LL + rt, rt); // Hero -> Row 0
        rep_app.press(Word::Down, 1700000000000LL + rt, rt); // Row 0 -> Row 1 (tv:20)
        rep_app.press(Word::Ok, 1700000000000LL + rt, rt);   // Title
        pumpHttp(rep_app, rep_routes, rt);
        rep_app.press(Word::Ok, 1700000000000LL + rt, rt);   // Play -> Season 1 -> Watch
        pumpHttp(rep_app, rep_routes, rt);
        ok(rep_app.activeScreen() == ActiveScreen::Watch, "report test enters Watch");

        PlayerEvent pos_ev;
        pos_ev.kind = PlayerEvent::Kind::Position;
        pos_ev.time_ms = 45000;
        pos_ev.has_duration = true;
        pos_ev.duration_ms = 600000;
        rep_app.onPlayerEvent(1, pos_ev, 1700000000000LL + rt, rt);

        auto hasText = [](const streams::scene::Frame &fr, std::string_view needle) {
            for (const auto &c : fr.commands()) {
                if (c.kind == streams::scene::Kind::Text && fr.view(c.span) == needle) return true;
            }
            return false;
        };

        // Navigate Up to Top controls and step right to Report a problem.
        rep_app.press(Word::Up, 1700000000000LL + rt, rt);
        bool saw_report_ctrl = false;
        for (int step = 0; step < 6; ++step) {
            if (hasText(rep_app.render(1700000000000LL + rt, rt), "Report a problem")) {
                saw_report_ctrl = true;
                break;
            }
            rep_app.press(Word::Right, 1700000000000LL + rt, rt);
        }
        ok(saw_report_ctrl, "Watch offers Report a problem when signed in with report words");

        // Open Report dialog -> pauses playback and lists the four trouble kinds.
        rep_app.press(Word::Ok, 1700000000000LL + rt, rt);
        const auto &rep_open = rep_app.render(1700000000000LL + rt, rt);
        ok(rep_app.watch().paused() && hasText(rep_open, "Report a problem") &&
               hasText(rep_open, "Playback") && hasText(rep_open, "Audio") &&
               hasText(rep_open, "Subtitles"),
           "opening Report a problem pauses playback and shows the four trouble kinds");

        // Pick Audio (Down once) and press OK -> POST /v1/reports once (duplicate ignored).
        rep_app.clearOutbox();
        rep_app.press(Word::Down, 1700000000000LL + rt, rt);
        rep_app.press(Word::Ok, 1700000000000LL + rt, rt);
        std::string report_req_id;
        std::string report_body;
        int report_posts = 0;
        for (const auto &req : rep_app.outbox().http) {
            if (req.method == "POST" && req.path == "/v1/reports") {
                report_req_id = req.id;
                report_body = req.body;
                ++report_posts;
            }
        }
        rep_app.clearOutbox();
        rep_app.press(Word::Ok, 1700000000000LL + rt, rt); // ignored while sending
        for (const auto &req : rep_app.outbox().http) {
            if (req.method == "POST" && req.path == "/v1/reports") ++report_posts;
        }
        ok(report_posts == 1 && report_body.find("viewer_audio") != std::string::npos &&
               report_body.find("title=tv:20 episode=1x1 at_ms=45000") != std::string::npos &&
               report_body.find("p1") == std::string::npos &&
               report_body.find("u1") == std::string::npos,
           "Report posts once to /v1/reports with viewer_audio, playback moment, and no profile/account");

        // Server 500 -> shows error.try_again and allows retry.
        rep_app.onHttpDone(report_req_id, 500, {}, "", 1700000000000LL + rt, rt);
        const auto &rep_fail = rep_app.render(1700000000000LL + rt, rt);
        ok(hasText(rep_fail, "Busy right now. Try again in a moment."),
           "a failed report shows error.try_again");

        // Retry -> HTTP 200 -> shows report.sent, OK closes and resumes playback.
        rep_app.clearOutbox();
        rep_app.press(Word::Ok, 1700000000000LL + rt, rt);
        std::string retry_req_id;
        for (const auto &req : rep_app.outbox().http) {
            if (req.method == "POST" && req.path == "/v1/reports") retry_req_id = req.id;
        }
        rep_app.onHttpDone(retry_req_id, 200, {}, "", 1700000000000LL + rt, rt);
        const auto &rep_sent = rep_app.render(1700000000000LL + rt, rt);
        ok(!retry_req_id.empty() && hasText(rep_sent, "Thanks — your report has been sent.") &&
               hasText(rep_sent, "Done"),
           "a succeeded report shows confirmation and Done");
        rep_app.press(Word::Ok, 1700000000000LL + rt, rt);
        ok(rep_app.activeScreen() == ActiveScreen::Watch && !rep_app.watch().paused(),
           "OK on Done closes the Report card and resumes playback");

        // Closing the Report card while a submission is in-flight discards the late reply.
        rep_app.press(Word::Ok, 1700000000000LL + rt, rt); // re-open Report card
        rep_app.clearOutbox();
        rep_app.press(Word::Ok, 1700000000000LL + rt, rt); // submit Playback
        std::string late_id;
        for (const auto &req : rep_app.outbox().http) {
            if (req.method == "POST" && req.path == "/v1/reports") late_id = req.id;
        }
        rep_app.press(Word::Back, 1700000000000LL + rt, rt); // close card while in flight
        rep_app.press(Word::Ok, 1700000000000LL + rt, rt);   // open a fresh Report card
        rep_app.onHttpDone(late_id, 200, {}, "", 1700000000000LL + rt, rt);
        ok(!late_id.empty() &&
               rep_app.watch().report().stands() == streams::watch::ReportPanel::Stands::Asking,
           "a late report reply after closing the card cannot mark a new card Sent");
    }

    if (g_failures > 0) {
        std::printf("%d of %d failed\n", g_failures, g_checks);
        return 1;
    }
    std::printf("%d of %d held\n", g_checks, g_checks);
    return 0;
}
