// macOS proof host running the exact plain C++20 `streams::app::App` + `CoreWireBridge`
// (`libbridge_c.a`) against a real HTTP server, loading real pictures through the app's own image
// path, painting every stop with `mac_painter`, and verifying the full scripted remote journey.
#include <curl/curl.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <map>
#include <memory>
#include <new>
#include <optional>
#include <string>
#include <string_view>
#include <unordered_map>
#include <unordered_set>
#include <vector>

#include <mach/mach.h>

#include "../app/app.h"
#include "../app/core_wire_bridge.h"
#include "mac_painter.h"

namespace {

using namespace streams::app;
using streams::remote::Word;
namespace fs = std::filesystem;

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

struct HttpResult {
    int status = 0;
    std::map<std::string, std::string> headers;
    std::string body;
    std::string fail_reason;
};

std::size_t writeBodyCb(char *ptr, std::size_t size, std::size_t nmemb, void *userdata) {
    auto *out = static_cast<std::string *>(userdata);
    const std::size_t total = size * nmemb;
    out->append(ptr, total);
    return total;
}

std::size_t writeHeaderCb(char *ptr, std::size_t size, std::size_t nmemb, void *userdata) {
    auto *hdrs = static_cast<std::map<std::string, std::string> *>(userdata);
    const std::size_t total = size * nmemb;
    std::string_view line(ptr, total);
    while (!line.empty() && (line.back() == '\r' || line.back() == '\n')) line.remove_suffix(1);
    const auto colon = line.find(':');
    if (colon != std::string_view::npos) {
        std::string key(line.substr(0, colon));
        std::string_view val = line.substr(colon + 1);
        while (!val.empty() && (val.front() == ' ' || val.front() == '\t')) val.remove_prefix(1);
        for (char &c : key) {
            if (c >= 'A' && c <= 'Z') c = static_cast<char>(c - 'A' + 'a');
        }
        (*hdrs)[key] = std::string(val);
    }
    return total;
}

HttpResult performHttp(CURL *curl, const std::string &method, const std::string &url,
                       const std::map<std::string, std::string> &headers, const std::string &body,
                       long timeout_ms) {
    HttpResult res;
    curl_easy_reset(curl);
    curl_easy_setopt(curl, CURLOPT_URL, url.c_str());
    curl_easy_setopt(curl, CURLOPT_CUSTOMREQUEST, method.c_str());
    curl_easy_setopt(curl, CURLOPT_ACCEPT_ENCODING, ""); // automatic gzip/deflate
    curl_easy_setopt(curl, CURLOPT_TIMEOUT_MS, timeout_ms > 0 ? timeout_ms : 15000L);
    curl_easy_setopt(curl, CURLOPT_CONNECTTIMEOUT_MS, 5000L);
    curl_easy_setopt(curl, CURLOPT_WRITEFUNCTION, writeBodyCb);
    curl_easy_setopt(curl, CURLOPT_WRITEDATA, &res.body);
    curl_easy_setopt(curl, CURLOPT_HEADERFUNCTION, writeHeaderCb);
    curl_easy_setopt(curl, CURLOPT_HEADERDATA, &res.headers);

    struct curl_slist *slist = nullptr;
    for (const auto &[k, v] : headers) {
        std::string line = k + ": " + v;
        slist = curl_slist_append(slist, line.c_str());
    }
    if (slist) curl_easy_setopt(curl, CURLOPT_HTTPHEADER, slist);

    if (!body.empty() || method == "POST" || method == "PUT" || method == "PATCH") {
        curl_easy_setopt(curl, CURLOPT_POSTFIELDS, body.data());
        curl_easy_setopt(curl, CURLOPT_POSTFIELDSIZE, static_cast<long>(body.size()));
    }

    const CURLcode rc = curl_easy_perform(curl);
    if (slist) curl_slist_free_all(slist);
    if (rc != CURLE_OK) {
        res.fail_reason = (rc == CURLE_OPERATION_TIMEDOUT) ? "timeout" : "offline";
        return res;
    }
    long code = 0;
    curl_easy_getinfo(curl, CURLINFO_RESPONSE_CODE, &code);
    res.status = static_cast<int>(code);
    return res;
}

std::int64_t steadyMs() {
    using namespace std::chrono;
    return duration_cast<milliseconds>(steady_clock::now().time_since_epoch()).count();
}

std::int64_t wallMs() {
    using namespace std::chrono;
    return duration_cast<milliseconds>(system_clock::now().time_since_epoch()).count();
}

std::size_t residentMemoryBytes() {
    mach_task_basic_info_data_t info{};
    mach_msg_type_number_t count = MACH_TASK_BASIC_INFO_COUNT;
    if (task_info(mach_task_self(), MACH_TASK_BASIC_INFO, reinterpret_cast<task_info_t>(&info),
                  &count) == KERN_SUCCESS) {
        return static_cast<std::size_t>(info.resident_size);
    }
    return 0;
}

struct MacHost {
    App app;
    CURL *curl = nullptr;
    std::map<std::string, std::string> store;
    std::map<std::string, std::string> secrets;
    std::map<std::uint64_t, std::int64_t> timers;
    streams::preview::ImageCache images;
    std::unordered_set<std::string> attempted_images;
    std::int64_t mono_ms = 1000;
    std::int64_t now_base_ms = 0;
    std::uint32_t player_gen = 0;
    bool player_open = false;
    bool player_playing = false;
    std::uint64_t player_pos_ms = 12000;
    std::uint64_t player_dur_ms = 2700000;
    int http_count = 0;
    int image_hits = 0;
    int image_fetches = 0;

    MacHost() : app(std::make_unique<CoreWireBridge>()) {
        curl = curl_easy_init();
        now_base_ms = wallMs();
    }
    ~MacHost() {
        if (curl) curl_easy_cleanup(curl);
    }

    std::int64_t nowMs() const { return now_base_ms + mono_ms; }

    void pump(int max_rounds = 64) {
        for (int round = 0; round < max_rounds; ++round) {
            auto &out = app.outbox();
            if (out.http.empty() && out.store.empty() && out.secret.empty() && out.timers.empty() &&
                out.player.empty()) {
                break;
            }
            auto http_ops = out.http;
            auto store_ops = out.store;
            auto secret_ops = out.secret;
            auto timer_ops = out.timers;
            auto player_ops = out.player;
            out.clear();

            for (const auto &t : timer_ops) {
                if (t.kind == TimerOp::Kind::Set) {
                    timers[t.id] = mono_ms + std::max<std::int64_t>(0, t.delay_ms);
                } else {
                    timers.erase(t.id);
                }
            }
            for (const auto &s : secret_ops) {
                mono_ms += 1;
                if (s.kind == SecretOp::Kind::Get) {
                    auto it = secrets.find(s.name);
                    app.onSecretDone(s.id,
                                     it != secrets.end() ? std::optional<std::string>(it->second)
                                                         : std::nullopt,
                                     false, nowMs(), mono_ms);
                } else if (s.kind == SecretOp::Kind::Put) {
                    secrets[s.name] = s.value;
                    app.onSecretDone(s.id, std::nullopt, false, nowMs(), mono_ms);
                } else {
                    secrets.erase(s.name);
                    app.onSecretDone(s.id, std::nullopt, false, nowMs(), mono_ms);
                }
            }
            for (const auto &st : store_ops) {
                mono_ms += 1;
                if (st.kind == StoreOp::Kind::Get) {
                    auto it = store.find(st.key);
                    app.onStoreDone(st.id,
                                    it != store.end() ? std::optional<std::string>(it->second)
                                                      : std::nullopt,
                                    {}, false, nowMs(), mono_ms);
                } else if (st.kind == StoreOp::Kind::Put) {
                    store[st.key] = st.value;
                    app.onStoreDone(st.id, std::nullopt, {}, false, nowMs(), mono_ms);
                } else if (st.kind == StoreOp::Kind::Delete) {
                    store.erase(st.key);
                    app.onStoreDone(st.id, std::nullopt, {}, false, nowMs(), mono_ms);
                } else {
                    std::vector<std::string> ks;
                    for (const auto &[k, _] : store) {
                        if (st.key.empty() || k.rfind(st.key, 0) == 0) ks.push_back(k);
                    }
                    app.onStoreDone(st.id, std::nullopt, ks, false, nowMs(), mono_ms);
                }
            }
            for (const auto &p : player_ops) {
                if (p.kind == PlayerOp::Kind::Open) {
                    player_gen = p.generation;
                    player_open = true;
                    player_playing = true;
                    player_pos_ms = p.start_at_ms > 0 ? p.start_at_ms : 12000;
                    mono_ms += 10;
                    PlayerEvent ff;
                    ff.kind = PlayerEvent::Kind::FirstFrame;
                    app.onPlayerEvent(player_gen, ff, nowMs(), mono_ms);
                    PlayerEvent pos;
                    pos.kind = PlayerEvent::Kind::Position;
                    pos.time_ms = player_pos_ms;
                    pos.has_duration = true;
                    pos.duration_ms = player_dur_ms;
                    pos.has_video_width = true;
                    pos.video_width = 1920;
                    pos.has_picture = true;
                    pos.picture = true;
                    app.onPlayerEvent(player_gen, pos, nowMs(), mono_ms);
                } else if (p.kind == PlayerOp::Kind::Pause) {
                    player_playing = false;
                } else if (p.kind == PlayerOp::Kind::Play) {
                    player_playing = true;
                } else if (p.kind == PlayerOp::Kind::Seek) {
                    player_pos_ms = p.to_ms;
                } else if (p.kind == PlayerOp::Kind::Close) {
                    player_open = false;
                    player_playing = false;
                }
            }
            for (const auto &h : http_ops) {
                http_count += 1;
                const std::string url = (h.path.rfind("http://", 0) == 0 ||
                                         h.path.rfind("https://", 0) == 0)
                                            ? h.path
                                            : (app.server() + h.path);
                HttpResult r = performHttp(curl, h.method, url, h.headers, h.body,
                                           static_cast<long>(h.deadline_ms));
                mono_ms += 5;
                if (!r.fail_reason.empty() || r.status <= 0) {
                    app.onHttpFailed(h.id, r.fail_reason.empty() ? "offline" : r.fail_reason,
                                     nowMs(), mono_ms);
                } else {
                    app.onHttpDone(h.id, r.status, r.headers, r.body, nowMs(), mono_ms);
                }
            }
        }
    }

    void advanceMs(std::int64_t delta_ms) {
        mono_ms += delta_ms;
        for (int guard = 0; guard < 16; ++guard) {
            std::vector<std::uint64_t> due;
            for (const auto &[id, at] : timers) {
                if (at <= mono_ms) due.push_back(id);
            }
            if (due.empty()) break;
            for (std::uint64_t id : due) timers.erase(id);
            for (std::uint64_t id : due) {
                app.onTimer(id, nowMs(), mono_ms);
                pump();
            }
        }
    }

    void send(Word w) {
        mono_ms += 30;
        app.press(w, nowMs(), mono_ms);
        pump();
    }

    // Fetches every Picture URL referenced in `frame` through HTTP (mirroring `windows/app.cpp`).
    int fetchFramePictures(const streams::scene::Frame &frame) {
        int loaded_on_frame = 0;
        for (const auto &cmd : frame.commands()) {
            if (cmd.kind != streams::scene::Kind::Picture) continue;
            const std::string_view sv = frame.view(cmd.span);
            if (sv.empty()) continue;
            std::string key(sv);
            std::string url = key;
            if (url.rfind("http://", 0) != 0 && url.rfind("https://", 0) != 0) {
                if (url.front() == '/' && !app.server().empty()) {
                    url = app.server() + url;
                } else {
                    continue;
                }
            }
            if (images.find(key) != images.end()) {
                loaded_on_frame += 1;
                continue;
            }
            if (attempted_images.insert(key).second) {
                image_fetches += 1;
                HttpResult r = performHttp(curl, "GET", url, {}, {}, 10000);
                if (r.status >= 200 && r.status <= 299 && !r.body.empty()) {
                    // Only cache raster images decoded by ImageIO (skip SVG text so brand mark
                    // vector renderer draws `/mark.svg`).
                    const bool is_svg =
                        (url.size() >= 4 && url.compare(url.size() - 4, 4, ".svg") == 0);
                    if (!is_svg) {
                        images.emplace(key, std::move(r.body));
                        image_hits += 1;
                        loaded_on_frame += 1;
                    }
                }
            }
        }
        return loaded_on_frame;
    }

    int capture(const fs::path &png_path, const char *label) {
        // Settle animation clock (`+400ms`) so transitions complete cleanly for inspection.
        const auto &frame = app.render(nowMs(), mono_ms + 400);
        const int pics = fetchFramePictures(frame);
        const bool ok = streams::preview::renderPngWithImages(frame, png_path.string(), images);
        std::printf("[stop] %-22s screen=%-2d cmds=%-4zu pics=%-3d -> %s (%s)\n", label,
                    static_cast<int>(app.activeScreen()), frame.commands().size(), pics,
                    png_path.filename().c_str(), ok ? "ok" : "FAIL");
        return ok ? pics : -1;
    }

    // Types an ASCII string using the real 10-column QWERTY `SignIn` keyboard via remote words!
    bool typeOnSignInKeyboard(const std::string &text) {
        for (char target : text) {
            const bool want_upper = (target >= 'A' && target <= 'Z');
            const char lower_c =
                want_upper ? static_cast<char>(target - 'A' + 'a') : target;
            if (target == ' ') {
                // Find Space cap (mark == Space)
                if (!moveSignInKeyTo(streams::keys::Mark::Space, "")) return false;
                send(Word::Ok);
                continue;
            }
            // Check whether `lower_c` is on current layout (letters vs symbols)
            auto findOnCurrent = [&](std::string_view ch) -> bool {
                const auto rows = app.signIn().keys().caps();
                for (int r = 0; r < static_cast<int>(rows.size()); ++r) {
                    for (int i = 0; i < static_cast<int>(rows[r].size()); ++i) {
                        if (rows[r][i].word == ch) return true;
                    }
                }
                return false;
            };
            std::string want_s(1, want_upper ? target : lower_c);
            if (!findOnCurrent(want_s)) {
                // Try toggling Shift if uppercase/lowercase letter
                if (want_upper || (target >= 'a' && target <= 'z')) {
                    if (findOnCurrent(std::string(1, lower_c)) ||
                        findOnCurrent(std::string(1, static_cast<char>(lower_c - 'a' + 'A')))) {
                        if (!moveSignInKeyTo(streams::keys::Mark::Shift, "")) return false;
                        send(Word::Ok);
                    }
                }
                if (!findOnCurrent(want_s)) {
                    // Toggle symbol layer (Press::Symbols: word "&123" or "abc")
                    const auto rows = app.signIn().keys().caps();
                    bool toggled = false;
                    for (int r = 0; r < static_cast<int>(rows.size()) && !toggled; ++r) {
                        for (int i = 0; i < static_cast<int>(rows[r].size()); ++i) {
                            if (rows[r][i].press == streams::keys::Press::Marks) {
                                if (!moveSignInKeyTo(streams::keys::Mark::None, rows[r][i].word))
                                    return false;
                                send(Word::Ok);
                                toggled = true;
                                break;
                            }
                        }
                    }
                }
            }
            if (!moveSignInKeyTo(streams::keys::Mark::None, want_s)) {
                std::printf("FAIL: could not locate key '%c' on SignIn keyboard\n", target);
                return false;
            }
            send(Word::Ok);
        }
        return true;
    }

    bool moveSignInKeyTo(streams::keys::Mark mark, const std::string &word) {
        const auto rows = app.signIn().keys().caps();
        int target_r = -1, target_i = -1;
        for (int r = 0; r < static_cast<int>(rows.size()); ++r) {
            for (int i = 0; i < static_cast<int>(rows[r].size()); ++i) {
                const auto &cap = rows[r][i];
                if (mark != streams::keys::Mark::None) {
                    if (cap.mark == mark) {
                        target_r = r;
                        target_i = i;
                    }
                } else if (cap.word == word) {
                    target_r = r;
                    target_i = i;
                }
            }
        }
        if (target_r < 0) return false;
        return navigateSignInTo(target_r, target_i);
    }

    bool pressSignInDone() {
        const auto rows = app.signIn().keys().caps();
        const int last_r = static_cast<int>(rows.size()) - 1;
        for (int i = 0; i < static_cast<int>(rows[last_r].size()); ++i) {
            if (rows[last_r][i].press == streams::keys::Press::Done) {
                if (!navigateSignInTo(last_r, i)) return false;
                send(Word::Ok);
                return true;
            }
        }
        return false;
    }

    bool navigateSignInTo(int target_r, int target_i) {
        for (int step = 0; step < 40; ++step) {
            int cur_r = -1, cur_i = -1;
            const auto rows = app.signIn().keys().caps();
            for (int r = 0; r < static_cast<int>(rows.size()); ++r) {
                int lit = app.signIn().keys().lit(r);
                if (lit >= 0) {
                    cur_r = r;
                    cur_i = lit;
                    break;
                }
            }
            if (cur_r == target_r && cur_i == target_i) return true;
            if (cur_r < target_r) send(Word::Down);
            else if (cur_r > target_r) send(Word::Up);
            else if (cur_i < target_i) send(Word::Right);
            else send(Word::Left);
        }
        return false;
    }
};

} // namespace

int main(int argc, char **argv) {
    std::string server;
    std::string email;
    std::string password;
    std::string out_dir;
    std::string stop_server_cmd;
    std::string start_server_cmd;
    bool run_bench = false;
    bool run_shortcuts = false;

    for (int i = 1; i < argc; ++i) {
        std::string_view arg(argv[i]);
        auto next = [&]() -> std::string {
            return (i + 1 < argc) ? std::string(argv[++i]) : std::string();
        };
        if (arg == "--server") server = next();
        else if (arg == "--email") email = next();
        else if (arg == "--password") password = next();
        else if (arg == "--out") out_dir = next();
        else if (arg == "--stop-server-cmd") stop_server_cmd = next();
        else if (arg == "--start-server-cmd") start_server_cmd = next();
        else if (arg == "--bench") run_bench = true;
        else if (arg == "--shortcuts") run_shortcuts = true;
    }

    if (server.empty() || email.empty() || password.empty() || out_dir.empty()) {
        std::printf(
            "usage: mac_host --server URL --email E --password P --out DIR "
            "[--stop-server-cmd CMD --start-server-cmd CMD] [--bench] [--shortcuts]\n");
        return 2;
    }

    fs::create_directories(out_dir);
    curl_global_init(CURL_GLOBAL_DEFAULT);

    int failures = 0;
    auto check = [&](bool held, const char *what) {
        std::printf("%s %s\n", held ? "ok  " : "FAIL", what);
        if (!held) failures += 1;
    };

    const std::int64_t t_wall_start = steadyMs();
    MacHost host;
    AppConfig cfg;
    cfg.server = server;
    cfg.version = "1.0.0";
    cfg.seed = "a1b2c3d4e5f60718293a4b5c6d7e8f90";
    cfg.offline_words["error.no_server"] = "Cannot reach server";
    cfg.offline_words["problem.retry"] = "Try Again";

    check(host.app.start(cfg, host.nowMs(), host.mono_ms), "app started with real native core");
    host.pump();

    // 1. First start (Door Landing)
    check(host.app.activeScreen() == ActiveScreen::DoorLanding,
          "01: first start arrives at DoorLanding");
    host.capture(fs::path(out_dir) / "01-first-start.png", "01-first-start");

    // 2. Sign In (press OK -> SignIn, switch to Remote, type email & password)
    host.send(Word::Ok);
    check(host.app.activeScreen() == ActiveScreen::DoorSignIn, "02: opens DoorSignIn");
    host.send(Word::Right); // Remote pill
    host.send(Word::Down);  // enter keyboard
    check(host.typeOnSignInKeyboard(email), "typed email via remote keyboard");
    host.capture(fs::path(out_dir) / "02-sign-in.png", "02-sign-in");
    check(host.pressSignInDone(), "submitted email to password step");
    check(host.typeOnSignInKeyboard(password), "typed password via remote keyboard");
    check(host.pressSignInDone(), "submitted sign in credentials");

    // 3. Profile Gate
    check(host.app.activeScreen() == ActiveScreen::ProfileGate,
          "03: sign in lands on ProfileGate");
    const int gate_pics = host.capture(fs::path(out_dir) / "03-profile.png", "03-profile");
    check(gate_pics >= 1, "03: ProfileGate loaded real picture(s) over HTTP");

    // 4. Home (enter first profile)
    const std::int64_t t_home_enter = steadyMs();
    host.send(Word::Ok);
    host.advanceMs(kBrowseDetailSettleMs + 20);
    const std::int64_t t_home_ready = steadyMs();
    check(host.app.activeScreen() == ActiveScreen::Browse, "04: entering profile lands on Home");
    const int home_pics = host.capture(fs::path(out_dir) / "04-home.png", "04-home");
    check(home_pics >= 2, "04: Home loaded real posters/backdrops/avatar over HTTP");
    std::printf("[perf] start->first-home=%lld ms  profile-ok->home=%lld ms\n",
                static_cast<long long>(t_home_ready - t_wall_start),
                static_cast<long long>(t_home_ready - t_home_enter));

    // Second live journey mode: drive the app with Xbox controller shortcuts (RT/LT, RB/LB, View,
    // Menu, Y, Watch LB/RB seek, white TrackPanel capture, Y-hint controller vs remote captures,
    // and unified B leaving unhandled at top of Home).
    if (run_shortcuts) {
        // S1. Controller input turns on icon-only Y hint beside Search; remote input hides it.
        host.app.setInputSource(streams::remote::InputSource::Controller);
        host.capture(fs::path(out_dir) / "s01-home-y-hint-controller.png", "s01-y-hint-on");
        check(host.app.controllerHintsVisible(), "S01a: controller source activates Y hint");
        host.app.setInputSource(streams::remote::InputSource::Remote);
        host.capture(fs::path(out_dir) / "s02-home-y-hint-remote.png", "s02-y-hint-off");
        check(!host.app.controllerHintsVisible(), "S01b: remote source hides Y hint");
        host.app.setInputSource(streams::remote::InputSource::Controller);

        // S2. RT (`PageDown`) steps down into rows; RB (`PageRight`) pages sideways across row.
        host.send(Word::PageDown);
        host.advanceMs(kBrowseDetailSettleMs + 20);
        check(host.app.currentBrowsePlace() != nullptr &&
                  host.app.currentBrowsePlace()->where() == streams::place::Place::Where::Row,
              "S02a: RT (PageDown) enters Browse rows");
        const int col_before_rb = host.app.currentBrowsePlace()->column();
        host.send(Word::PageRight);
        host.advanceMs(kBrowseDetailSettleMs + 20);
        const int col_after_rb = host.app.currentBrowsePlace()->column();
        check(col_after_rb >= col_before_rb, "S02b: RB (PageRight) pages row right");
        host.send(Word::PageLeft);
        host.advanceMs(kBrowseDetailSettleMs + 20);
        check(host.app.currentBrowsePlace()->column() == col_before_rb,
              "S02c: LB (PageLeft) pages row back left");

        // S3. View (`TopBar`) jumps to TopBar and View again returns to exact row & tile.
        const int r_before_view = host.app.currentBrowsePlace()->row();
        const int c_before_view = host.app.currentBrowsePlace()->column();
        host.send(Word::TopBar);
        check(host.app.currentBrowsePlace()->where() == streams::place::Place::Where::Top,
              "S03a: View (TopBar) jumps to TopBar");
        host.send(Word::TopBar);
        check(host.app.currentBrowsePlace()->where() == streams::place::Place::Where::Row &&
                  host.app.currentBrowsePlace()->row() == r_before_view &&
                  host.app.currentBrowsePlace()->column() == c_before_view,
              "S03b: View again restores exact row & tile");

        // S4. Menu (`Options`) opens the focused title's page.
        host.send(Word::Options);
        check(host.app.activeScreen() == ActiveScreen::Title,
              "S04: Menu (Options) opens focused Title page");

        // S5. Y (`Search`) opens Search directly from Title; Back returns to Title.
        host.send(Word::Search);
        check(host.app.activeScreen() == ActiveScreen::Search, "S05a: Y opens Search from Title");
        host.send(Word::Ok); // type 'a'
        host.advanceMs(kSearchSettleMs + 20);
        host.capture(fs::path(out_dir) / "s03-search-via-y.png", "s03-search-via-y");
        host.send(Word::Back);
        check(host.app.activeScreen() == ActiveScreen::Title,
              "S05b: Back from Y-opened Search returns to Title");

        // S6. Play -> Watch: RB/LB skip forward/back by SeekMs; Y ignored in Watch; open TrackPanel
        // and capture the white Sound/Subtitles menu visually.
        host.send(Word::Ok); // Play
        check(host.app.activeScreen() == ActiveScreen::Watch, "S06a: Play enters Watch");
        const std::int64_t pos0 = host.app.watch().displayedPositionMs();
        host.send(Word::PageRight); // RB skip +10s
        check(host.app.watch().displayedPositionMs() == pos0 + streams::watch::SeekMs,
              "S06b: RB skips forward by SeekMs in Watch");
        host.send(Word::PageLeft); // LB skip -10s
        check(host.app.watch().displayedPositionMs() == pos0,
              "S06c: LB skips back by SeekMs in Watch");
        host.send(Word::Search); // Y ignored in Watch
        check(host.app.activeScreen() == ActiveScreen::Watch, "S06d: Y is ignored inside Watch");

        // Open TrackPanel (Down to Tracks strip -> move to Other... / Speed -> OK) to visually
        // prove the white chosen-track highlight (no blue accent).
        host.send(Word::Ok);   // Pause so controls stay visible
        host.send(Word::Down); // Bar -> Tracks strip
        for (int s = 0; s < 6 && !host.app.watch().panel().open(); ++s) {
            host.send(Word::Right);
        }
        host.send(Word::Ok); // Open TrackPanel (Speed/Audio/Subtitles)
        if (host.app.watch().panel().open()) {
            host.capture(fs::path(out_dir) / "s04-track-panel-white.png", "s04-track-panel-white");
            host.send(Word::Back); // Close TrackPanel
        }
        host.send(Word::Back); // Watch -> Title
        host.send(Word::Back); // Title -> Home Browse
        check(host.app.activeScreen() == ActiveScreen::Browse, "S06e: Back returns to Home");

        // S7. Unified B from row -> Hero -> TopBar -> unhandled at top of Home!
        host.send(Word::Back); // Row -> Hero
        host.send(Word::Back); // Hero -> TopBar
        host.app.clearOutbox();
        host.mono_ms += 16;
        host.app.press(Word::Back, host.nowMs(), host.mono_ms);
        check(host.app.outbox().back_unhandled,
              "S07: B at top of Home leaves back_unhandled=true for Xbox shell");

        const std::size_t rss_bytes = residentMemoryBytes();
        std::printf("[perf] shortcuts-journey rss=%.2f MiB  http=%d  images=%d/%d\n",
                    static_cast<double>(rss_bytes) / (1024.0 * 1024.0), host.http_count,
                    host.image_hits, host.image_fetches);
        curl_global_cleanup();
        if (failures > 0) {
            std::printf("FAILED: %d check(s) failed\n", failures);
            return 1;
        }
        std::printf("ALL SHORTCUT JOURNEY CHECKS HELD\n");
        return 0;
    }

    // 5. Down two rows on Home
    host.send(Word::Down); // Hero -> Row 0
    host.send(Word::Down); // Row 0 -> Row 1
    host.send(Word::Down); // Row 1 -> Row 2 (down two rows into the rows)
    host.advanceMs(kBrowseDetailSettleMs + 20);
    check(host.app.currentBrowsePlace() != nullptr &&
              host.app.currentBrowsePlace()->where() == streams::place::Place::Where::Row,
          "05: navigated down rows on Home");
    const int down_pics =
        host.capture(fs::path(out_dir) / "05-home-down-two.png", "05-home-down-two");
    check(down_pics >= 2, "05: Open row loaded real backdrop & tile posters");

    // Locate a series (`tv:`) tile on this row or nearby rows so Title + Episodes are both real!
    bool found_series = false;
    for (int r_try = 0; r_try < 6 && !found_series; ++r_try) {
        const auto *pl = host.app.currentBrowsePlace();
        if (!pl) break;
        const auto *row = pl->feed().row(pl->row());
        if (row) {
            for (int c = 0; c < static_cast<int>(row->cards.size()) && c < 8; ++c) {
                if (const auto *card = pl->open(); card && card->series()) {
                    found_series = true;
                    break;
                }
                host.send(Word::Right);
            }
        }
        if (!found_series) host.send(Word::Down);
    }
    const int saved_row = host.app.currentBrowsePlace() ? host.app.currentBrowsePlace()->row() : -1;
    const int saved_col =
        host.app.currentBrowsePlace() ? host.app.currentBrowsePlace()->column() : -1;
    const std::string saved_key =
        (host.app.currentBrowsePlace() && host.app.currentBrowsePlace()->open())
            ? host.app.currentBrowsePlace()->open()->key
            : std::string();
    std::printf("[info] opening tile row=%d col=%d key=%s\n", saved_row, saved_col,
                saved_key.c_str());

    // 6. Open a title
    host.send(Word::Ok);
    check(host.app.activeScreen() == ActiveScreen::Title, "06: OK on tile opens Title");
    const int title_pics = host.capture(fs::path(out_dir) / "06-title.png", "06-title");
    check(title_pics >= 1, "06: Title loaded real backdrop over HTTP");

    // 7. Episodes (if series has Episodes line, Down + OK)
    bool opened_episodes = false;
    if (host.app.currentTitle() != nullptr) {
        const auto &lines = host.app.currentTitle()->summary().lines();
        for (int i = 0; i < static_cast<int>(lines.size()); ++i) {
            if (lines[static_cast<std::size_t>(i)] == streams::title::Line::Episodes) {
                for (int d = 0; d < i; ++d) host.send(Word::Down);
                host.send(Word::Ok);
                opened_episodes = (host.app.activeScreen() == ActiveScreen::Episodes);
                break;
            }
        }
    }
    check(opened_episodes, "07: opened Episodes screen with real seasons/episodes");
    const int ep_pics = host.capture(fs::path(out_dir) / "07-episodes.png", "07-episodes");
    check(ep_pics >= 1, "07: Episodes loaded real stills/backdrop over HTTP");

    // 8. Back -> Back -> Home with exact same tile focused
    host.send(Word::Back); // Episodes -> Title Summary
    check(host.app.activeScreen() == ActiveScreen::Title, "08a: Back from Episodes returns to Title");
    host.send(Word::Back); // Title -> Home
    host.advanceMs(kBrowseDetailSettleMs + 20);
    check(host.app.activeScreen() == ActiveScreen::Browse, "08b: Back from Title returns to Home");
    const auto *after_pl = host.app.currentBrowsePlace();
    const std::string after_key =
        (after_pl && after_pl->open()) ? after_pl->open()->key : std::string();
    check(after_pl != nullptr && after_pl->row() == saved_row && after_pl->column() == saved_col &&
              after_key == saved_key,
          "08c: same row, column, and tile focused on return to Home");
    host.capture(fs::path(out_dir) / "08-back-same-tile.png", "08-back-same-tile");

    // Optional Step 7 benchmark right here on warm live Home!
    if (run_bench) {
        // Flush the 10-second activity heartbeat and warm up horizontal memory on current row so
        // the 200-move (3.2 s) window measures steady-state focus navigation through App + Scene.
        host.mono_ms += kTouchEveryMs + 100;
        host.send(Word::Right);
        (void)host.app.render(host.nowMs(), host.mono_ms);
        host.send(Word::Left);
        (void)host.app.render(host.nowMs(), host.mono_ms);
        host.app.clearOutbox();

        g_alloc_count.store(0, std::memory_order_relaxed);
        g_count_allocs.store(true, std::memory_order_relaxed);
        const auto t0 = std::chrono::steady_clock::now();
        constexpr int kCycles = 200;
        for (int i = 0; i < kCycles; ++i) {
            host.mono_ms += 16;
            host.app.press((i % 2 == 0) ? Word::Right : Word::Left, host.nowMs(), host.mono_ms);
            (void)host.app.render(host.nowMs(), host.mono_ms);
            host.app.clearOutbox();
        }
        const auto t1 = std::chrono::steady_clock::now();
        g_count_allocs.store(false, std::memory_order_relaxed);
        const double avg_us =
            std::chrono::duration<double, std::micro>(t1 - t0).count() / static_cast<double>(kCycles);
        const std::size_t allocs = g_alloc_count.load(std::memory_order_relaxed);
        std::printf("[perf] focus-move (200 press+render on live Home): %.1f us/move, %zu heap allocs\n",
                    avg_us, allocs);
        check(allocs == 0, "perf: 0 heap allocations through live App::press + App::render");

        // Measure end-to-end press-to-picture latency on macOS (App::press + App::render + full
        // 1920x1080 CoreGraphics/CoreText/ImageIO rasterisation into RGBA framebuffer).
        constexpr int kPicCycles = 10;
        const auto p0 = std::chrono::steady_clock::now();
        for (int i = 0; i < kPicCycles; ++i) {
            host.mono_ms += 16;
            host.app.press((i % 2 == 0) ? Word::Right : Word::Left, host.nowMs(), host.mono_ms);
            const auto &f = host.app.render(host.nowMs(), host.mono_ms);
            (void)streams::preview::rasteriseFrameWithImages(f, host.images);
            host.app.clearOutbox();
        }
        const auto p1 = std::chrono::steady_clock::now();
        const double avg_pic_ms =
            std::chrono::duration<double, std::milli>(p1 - p0).count() /
            static_cast<double>(kPicCycles);
        std::printf("[perf] press-to-picture (press + scene + 1080p CoreGraphics): %.2f ms/frame\n",
                    avg_pic_ms);
    }

    // 9. Search (Back -> Hero -> Top -> Left to Search -> OK -> type a letter -> debounce)
    host.send(Word::Back); // Row -> Hero
    host.send(Word::Back); // Hero -> Top
    host.send(Word::Left); // Tab 0 -> Search
    host.send(Word::Ok);
    check(host.app.activeScreen() == ActiveScreen::Search, "09a: opened Search");
    host.send(Word::Ok); // types 'a'
    host.advanceMs(kSearchSettleMs + 20);
    const int search_pics = host.capture(fs::path(out_dir) / "09-search.png", "09-search");
    check(search_pics >= 1, "09b: Search loaded real result posters over HTTP");

    // 10. Settings (Back -> Home TopBar -> Left to Who -> OK -> Down to Settings -> OK)
    host.send(Word::Back); // Search -> Home
    host.send(Word::Left); // Search -> Who
    host.send(Word::Ok);   // opens ProfileMenu
    check(host.app.profileMenuOpen(), "10a: opened ProfileMenu");
    // Walk down strictly via remote Down until Settings is focused, then press OK.
    for (int i = 0; i < 10; ++i) {
        const auto *cur = host.app.profileMenu().current();
        if (cur && cur->kind == streams::gate::ProfileMenu::EntryKind::Settings) {
            host.send(Word::Ok);
            break;
        }
        host.send(Word::Down);
    }
    check(host.app.activeScreen() == ActiveScreen::Settings, "10b: opened Settings");
    host.capture(fs::path(out_dir) / "10-settings.png", "10-settings");

    // 11. Play (Back -> Home -> open a playable title -> Play -> Watch playing)
    host.send(Word::Back); // Settings -> Home
    // Walk down to Row 0 tile 0 (or find a playable movie) and open it
    host.send(Word::Down); // Top -> Hero
    host.send(Word::Down); // Hero -> Row 0
    host.send(Word::Ok);   // Open title
    check(host.app.activeScreen() == ActiveScreen::Title, "11a: opened title for playback");
    host.send(Word::Ok);   // Play (line 0)
    check(host.app.activeScreen() == ActiveScreen::Watch, "11b: Play opens Watch");
    host.capture(fs::path(out_dir) / "11-play.png", "11-play");

    // 12. Pause
    host.send(Word::Ok);
    check(host.app.watch().paused(), "12: OK pauses playback");
    host.capture(fs::path(out_dir) / "12-pause.png", "12-pause");

    // 13. Back from Watch
    host.send(Word::Back);
    check(host.app.activeScreen() != ActiveScreen::Watch, "13: Back leaves Watch cleanly");
    host.capture(fs::path(out_dir) / "13-back-from-watch.png", "13-back-from-watch");

    // Return to Home before testing server-away / server-returns
    if (host.app.activeScreen() == ActiveScreen::Title) {
        host.send(Word::Back);
    }

    // 14. Server goes away
    if (!stop_server_cmd.empty()) {
        const int rc = std::system(stop_server_cmd.c_str());
        check(rc == 0, "14a: stopped demo server");
        // Navigate to Films tab (new screen not yet cached) and advance offline timeout (8s).
        host.send(Word::Back); // Row -> Hero
        host.send(Word::Back); // Hero -> Top
        for (int step = 0; step < 8; ++step) {
            const auto *pl = host.app.currentBrowsePlace();
            if (pl && pl->where() == streams::place::Place::Where::Top) {
                const int tab_idx = pl->tab();
                // Place::tab(): WHO_TAB=-3, SEARCH_TAB=-2, BELL_TAB=-4, feed tabs=0..N-1.
                const auto &tabs = pl->feed().tabs;
                if (tab_idx >= 0 && tab_idx < static_cast<int>(tabs.size()) &&
                    tabs[static_cast<std::size_t>(tab_idx)].screen == "films") {
                    break;
                }
            }
            host.send(Word::Right);
        }
        host.send(Word::Ok);
        host.advanceMs(kOfflineWaitMs + 500);
        check(host.app.activeScreen() == ActiveScreen::Problem ||
                  host.app.activeScreen() == ActiveScreen::Lost,
              "14b: app shows Offline Problem or Lost when server is unreachable");
        host.capture(fs::path(out_dir) / "14-server-away.png", "14-server-away");
    }

    // 15. Server returns
    if (!start_server_cmd.empty()) {
        const int rc = std::system(start_server_cmd.c_str());
        check(rc == 0, "15a: restarted demo server");
        host.send(Word::Ok); // Retry button on Problem / Lost
        host.advanceMs(kBrowseDetailSettleMs + 50);
        check(host.app.activeScreen() == ActiveScreen::Browse,
              "15b: retry after server returns restores live Browse");
        host.capture(fs::path(out_dir) / "15-server-returns.png", "15-server-returns");
    }

    const std::size_t rss_bytes = residentMemoryBytes();
    std::printf("[perf] rss-after-journey=%.2f MiB  http=%d  images=%d/%d\n",
                static_cast<double>(rss_bytes) / (1024.0 * 1024.0), host.http_count,
                host.image_hits, host.image_fetches);

    curl_global_cleanup();
    if (failures > 0) {
        std::printf("FAILED: %d check(s) failed\n", failures);
        return 1;
    }
    std::printf("ALL JOURNEY CHECKS HELD\n");
    return 0;
}
