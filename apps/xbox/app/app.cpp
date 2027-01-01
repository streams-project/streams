#include "app.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <cstdio>
#include <ctime>
#include <utility>

#include "../surfaces/remote/days.h"
#include "../surfaces/remote/paint.h"

namespace streams::app {
namespace {

std::string trimTrailingSlashes(std::string s) {
    while (!s.empty() && std::isspace(static_cast<unsigned char>(s.front()))) {
        s.erase(s.begin());
    }
    while (!s.empty() && std::isspace(static_cast<unsigned char>(s.back()))) {
        s.pop_back();
    }
    while (!s.empty() && s.back() == '/') {
        s.pop_back();
    }
    return s;
}

std::string replaceAll(std::string text, std::string_view needle, std::string_view replacement) {
    if (needle.empty()) return text;
    std::size_t pos = 0;
    while ((pos = text.find(needle, pos)) != std::string::npos) {
        text.replace(pos, needle.size(), replacement);
        pos += replacement.size();
    }
    return text;
}

bool equalsIgnoreCase(std::string_view a, std::string_view b) {
    if (a.size() != b.size()) return false;
    for (std::size_t i = 0; i < a.size(); ++i) {
        if (std::tolower(static_cast<unsigned char>(a[i])) !=
            std::tolower(static_cast<unsigned char>(b[i]))) {
            return false;
        }
    }
    return true;
}

std::string ratingWordFromFace(streams::title::Face face) {
    switch (face) {
    case streams::title::Face::Down:
        return "down";
    case streams::title::Face::Up:
        return "up";
    case streams::title::Face::Love:
        return "love";
    }
    return "up";
}

std::string ratingWordFromWatch(streams::watch::Rate rate) {
    switch (rate) {
    case streams::watch::Rate::Down:
        return "down";
    case streams::watch::Rate::Up:
        return "up";
    case streams::watch::Rate::Love:
        return "love";
    }
    return "up";
}

streams::door::PhoneState phoneStateOf(std::string_view state, std::string_view user_code) {
    if (state == "denied") return streams::door::PhoneState::Denied;
    if (state == "expired") return streams::door::PhoneState::Expired;
    if (state == "off") return streams::door::PhoneState::Off;
    if (!user_code.empty()) return streams::door::PhoneState::Ready;
    return streams::door::PhoneState::Waiting;
}

bool isInsideTarget(std::string_view target) {
    return !target.empty() && target != "wait" && target != "profiles" && target != "start" &&
           target != "sign_in";
}

std::string makeSubtitleStyleJson(const streams::settings::Preferences &p) {
    return "{\"size\":\"" + p.sub_size + "\",\"color\":\"" + p.sub_color +
           "\",\"background\":\"" + p.sub_bg + "\"}";
}

} // namespace

App::App(std::unique_ptr<ICoreBridge> bridge) : bridge_(std::move(bridge)) {
    frame_.reserve(512, 128, 32768);
    outbox_.reserveTypical();
    pending_browse_detail_key_.reserve(64);
    active_story_key_.reserve(64);
    empty_message_.reserve(128);
}

App::~App() { stop(); }

bool App::start(const AppConfig &config, std::int64_t now_ms, std::int64_t mono_ms) {
    stop();
    config_ = config;
    server_ = trimTrailingSlashes(config.server);
    brand_ = config.brand_name;
    language_ = config.initial_language.empty() ? "en" : config.initial_language;
    offline_words_ = config.offline_words;
    lost_ = false;
    inside_ = false;
    trail_.clear();
    here_ = std::string(contract::Address::start);
    updateTodayFromNowMs(now_ms);
    started_ = true;

    if (server_.empty() || !bridge_) {
        return false;
    }
    return openCore(now_ms, mono_ms);
}

void App::stop() {
    if (core_open_ && bridge_) {
        bridge_->close();
        core_open_ = false;
    }
    started_ = false;
    queue_.clear();
    waiting_.clear();
    in_flight_http_.clear();
    retrying_.clear();
    core_effect_timers_.clear();
}

bool App::openCore(std::int64_t now_ms, std::int64_t mono_ms) {
    if (!bridge_) return false;
    CoreConfigMsg cfg;
    cfg.contract_date = std::string(contract::wire_version);
    cfg.device_class = config_.device_class;
    cfg.form = config_.form;
    cfg.mode = "local";
    cfg.app = config_.app;
    cfg.version = config_.version;
    cfg.os = config_.os;
    cfg.seed = config_.seed.empty() ? "0123456789abcdef0123456789abcdef" : config_.seed;

    if (!bridge_->open(cfg)) {
        core_open_ = false;
        return false;
    }
    core_open_ = true;
    lost_ = false;
    lost_timer_active_ = true;
    setTimer(kTimerLost, kLostAfterMs);

    CoreEventMsg ev;
    ev.kind = CoreEventMsg::Kind::Address;
    ev.address = std::string(contract::Address::start);
    here_ = ev.address;
    deliverOne(std::move(ev), now_ms, mono_ms);
    return true;
}

void App::retryCore(std::int64_t now_ms, std::int64_t mono_ms) {
    cancelTimer(kTimerCoreWake);
    cancelTimer(kTimerOffline);
    offline_timer_active_ = false;
    queue_.clear();
    if (core_open_ && bridge_) {
        bridge_->close();
        core_open_ = false;
    }
    retrying_.clear();
    waiting_.clear();
    in_flight_http_.clear();
    clearProfileData();
    lost_ = false;
    if (!server_.empty()) {
        openCore(now_ms, mono_ms);
    }
    outbox_.needs_redraw = true;
}

void App::setTimer(std::uint64_t id, std::int64_t delay_ms) {
    TimerOp op;
    op.kind = TimerOp::Kind::Set;
    op.id = id;
    op.delay_ms = std::max<std::int64_t>(0, delay_ms);
    outbox_.timers.push_back(op);
}

void App::cancelTimer(std::uint64_t id) {
    TimerOp op;
    op.kind = TimerOp::Kind::Cancel;
    op.id = id;
    outbox_.timers.push_back(op);
}

void App::deliverOne(CoreEventMsg event, std::int64_t now_ms, std::int64_t mono_ms) {
    if (!core_open_ || !bridge_) return;
    queue_.push_back(std::move(event));
    if (!delivering_) {
        deliver({}, now_ms, mono_ms);
    }
}

void App::deliver(std::vector<CoreEventMsg> events, std::int64_t now_ms, std::int64_t mono_ms) {
    if (!core_open_ || !bridge_) return;
    for (auto &ev : events) {
        queue_.push_back(std::move(ev));
    }
    if (delivering_) return;
    delivering_ = true;
    int rounds = 0;
    do {
        CoreInMsg in;
        in.contract_date = std::string(contract::wire_version);
        in.now_ms = static_cast<std::uint64_t>(std::max<std::int64_t>(0, now_ms));
        in.mono_ms = static_cast<std::uint64_t>(std::max<std::int64_t>(0, mono_ms));
        in.events.reserve(queue_.size());
        while (!queue_.empty()) {
            in.events.push_back(std::move(queue_.front()));
            queue_.pop_front();
        }
        auto out = bridge_->step(in);
        if (!out.has_value()) {
            break;
        }
        applyOut(*out, now_ms, mono_ms);
        rounds += 1;
    } while (!queue_.empty() && rounds < 64);
    delivering_ = false;
}

void App::applyOut(const CoreOutMsg &out, std::int64_t now_ms, std::int64_t mono_ms) {
    if (out.view.has_value()) {
        applyView(*out.view, now_ms, mono_ms);
    }
    cancelTimer(kTimerCoreWake);
    if (out.next_wake_ms.has_value()) {
        std::int64_t diff = static_cast<std::int64_t>(*out.next_wake_ms) - mono_ms;
        std::int64_t after = std::clamp<std::int64_t>(diff, 0, kWakeCapMs);
        setTimer(kTimerCoreWake, after);
    }
    for (const auto &effect : out.effects) {
        performEffect(effect, now_ms, mono_ms);
    }
}

void App::applyView(const CoreView &view, std::int64_t now_ms, std::int64_t mono_ms) {
    const auto prev_route = route_;
    const auto prev_active = active_profile_;
    const auto prev_scope = session_scope_;
    const auto prev_user = session_user_;
    const auto prev_play = play_view_;
    const bool asked = asksWho();

    // Hello: brand, limits, features, initial strings fetch (`Host.kt:384-386`).
    if (view.hello.has_value()) {
        const auto &hello = *view.hello;
        if (!hello.brand.name.empty()) {
            brand_ = hello.brand.name;
        }
        if (!hello.brand.support_email.empty()) {
            support_email_ = hello.brand.support_email;
        }
        if (hello.features.accounts_required.has_value()) {
            accounts_required_ = *hello.features.accounts_required;
        } else {
            accounts_required_ = true;
        }
        if (hello.limits.profiles_max > 0) {
            profiles_max_ = static_cast<int>(hello.limits.profiles_max);
        }
        if (hello.limits.profile_name_max > 0) {
            profile_name_max_ = static_cast<int>(hello.limits.profile_name_max);
        }
        if (hello.limits.pin_digits > 0) {
            pin_digits_ = static_cast<int>(hello.limits.pin_digits);
        }
    }

    // Session state (`Merge.kt:15-26`, `Host.kt:388-392`).
    if (view.session.has_value()) {
        const bool signed_out = (view.session->state == "signed_out");
        if (signed_out) {
            active_profile_.reset();
            session_scope_.reset();
            session_user_.clear();
            inside_ = false;
            gate_asks_ = false;
            profile_menu_open_ = false;
            trail_.clear();
        } else {
            if (view.session->profile.has_value()) {
                active_profile_ = *view.session->profile;
            }
            if (view.session->scope.has_value()) {
                session_scope_ = *view.session->scope;
            }
            if (!view.session->user_id.empty()) session_user_ = view.session->user_id;
        }
    }
    const bool account_changed = session_user_ != prev_user;
    const bool profile_changed =
        account_changed || active_profile_ != prev_active || session_scope_ != prev_scope;
    if (profile_changed) {
        clearProfileData();
        if (account_changed) {
            profiles_.clear();
            gate_ = streams::gate::Gate({}, profiles_max_, pin_digits_, inside_, profile_name_max_,
                                        language_);
        }
    }
    if (view.session.has_value() && view.session->state == "signed_out") {
        for (const auto &id : retrying_) {
            waiting_.erase(id);
            in_flight_http_.erase(id);
        }
        retrying_.clear();
    }

    if (view.gate_ask.has_value()) gate_asks_ = *view.gate_ask;
    if (view.profiles.has_value()) profiles_ = *view.profiles;
    if (asksWho() != asked) {
        // Another picker: a PIN half typed goes with the one before, and while it asks Back has
        // nowhere to go. What lay over the page goes too.
        gate_ = streams::gate::Gate({}, profiles_max_, pin_digits_, false, profile_name_max_,
                                    language_);
        profile_menu_open_ = false;
        watch_episodes_open_ = false;
        watch_episodes_resume_ = false;
        ++watch_episodes_generation_;
        outbox_.needs_redraw = true;
    }
    if (view.profiles.has_value() || asksWho() != asked) syncGateState(now_ms, mono_ms);

    if (view.device_sign_in.has_value()) {
        device_sign_in_ = *view.device_sign_in;
        sign_in_.setPhone(
            phoneStateOf(device_sign_in_->state, device_sign_in_->user_code),
            device_sign_in_->verification_uri, device_sign_in_->user_code);
    }

    if (view.route.has_value()) {
        route_ = *view.route;
        if (isInsideTarget(route_->target)) {
            inside_ = true;
        }
        // Keep `here_` aligned with core-driven redirects (e.g. SignIn -> profiles,
        // EnterProfile -> home) so `trail_` pushes the true origin when navigating away.
        const std::string &rt = route_->target;
        if (rt == "home") {
            here_ = std::string(contract::Address::home);
        } else if (rt == "kids_home") {
            here_ = std::string(contract::Address::kids);
        } else if (rt == "profiles") {
            here_ = std::string(contract::Address::profiles);
        } else if (rt == "sign_in") {
            here_ = std::string(contract::Address::sign_in);
        } else if (rt == "start") {
            here_ = std::string(contract::Address::start);
        } else if (rt == "screen" && route_->screen.has_value()) {
            if (*route_->screen == "genre" && route_->genre.has_value()) {
                here_ = std::string(contract::Address::genre) + *route_->genre;
            } else {
                here_ = std::string(contract::Address::of(*route_->screen));
            }
        } else if (rt == "title" && route_->title.has_value()) {
            here_ = titleAddressFromKey(*route_->title);
        } else if (rt == "watch" && route_->title.has_value()) {
            here_ = watchAddressFromKey(*route_->title);
            if (route_->has_episode) {
                here_ += "/" + std::to_string(route_->season) + "/" +
                         std::to_string(route_->episode);
            }
        }
    }

    if (route_ != prev_route || profile_changed) {
        ++route_generation_;
        ++first_episode_generation_;
        ++help_reading_generation_;
        ++help_check_generation_;
        ++subtitle_file_generation_;
        watch_loaded_subtitle_file_.clear();
    }
    if (words_.empty() && (view.hello || profile_changed)) {
        fetchWords(language_, brand_, now_ms, mono_ms);
    }

    if (view.play.has_value()) {
        const auto &pv = *view.play;
        bool play_changed = !prev_play.has_value() ||
                            prev_play->title.value != pv.title.value ||
                            prev_play->episode.has_value() != pv.episode.has_value() ||
                            (prev_play->episode.has_value() && pv.episode.has_value() &&
                             (prev_play->episode->season != pv.episode->season ||
                              prev_play->episode->episode != pv.episode->episode));
        play_view_ = pv;
        watch_play_ = streams::reading::playOf(pv);
        if (detail_.has_value() && detail_->title.value == pv.title.value) {
            watch_detail_ = streams::reading::detailOf(*detail_, config_.screen_wide);
            watch_play_.name = detail_->name;
            watch_title_logo_ = streams::reading::logo(detail_->images);
            watch_backdrop_ = streams::reading::wide(detail_->images, config_.screen_wide);
        }
        if (play_changed) {
            watch_audio_.clear();
            watch_text_.clear();
            watch_loaded_subtitle_file_.clear();
            watch_ = streams::watch::Watch(watch_play_);
            watch_.setHasEpisodes(!watch_detail_.seasons.empty());
            watch_.setCanReport(canReportNow());
            watch_last_shown_ = watch_.shown();
        } else {
            watch_.arrived(watch_play_);
            watch_.setHasEpisodes(!watch_detail_.seasons.empty());
            watch_.setCanReport(canReportNow());
        }
        fetchWatchSubtitlesIfNeeded(now_ms, mono_ms);
        syncWatchControlsTimers(now_ms, mono_ms);
        if (watch_.play().state == streams::watch::State::Ended && !watch_.asking()) {
            setTimer(kTimerWatchEnded, streams::watch::EndedWaitMs);
        }
    }

    // Cancel Lost timer once we have a non-wait route and words (or any non-wait non-start route).
    if (lost_timer_active_ && route_.has_value() && route_->target != "wait" &&
        (route_->target != "start" || !words_.empty())) {
        lost_timer_active_ = false;
        lost_ = false;
        cancelTimer(kTimerLost);
    }

    matchProfileLanguage(now_ms, mono_ms);

    if (active_profile_.has_value() && profile_changed) {
        refreshNotifications(now_ms, mono_ms);
    }

    if (route_ != prev_route || profile_changed) {
        onRouteChanged(now_ms, mono_ms);
    } else if (route_.has_value() &&
               (route_->target == "home" || route_->target == "kids_home" ||
                route_->target == "screen") &&
               activeBrowseState() != nullptr) {
        syncBrowsePage(now_ms, mono_ms);
    }

    outbox_.needs_redraw = true;
}

void App::clearProfileData() {
    ++session_generation_;
    latest_screen_request_.clear();
    screen_answer_ = nullptr;
    screen_answers_.clear();
    active_browse_ptr_ = nullptr;
    active_browse_story_ = nullptr;
    browse_pages_.clear();
    browse_detail_cache_.clear();
    active_story_key_.clear();
    pending_browse_detail_key_.clear();
    active_title_ptr_ = nullptr;
    title_pages_.clear();
    detail_.reset();
    nav_.clear();
    unread_notifications_ = 0;
    notifications_ = streams::notifications::Spot();
    notifications_busy_ = false;
    search_ = streams::search::Search();
    search_offered_loaded_ = false;
    settings_loaded_ = false;
    settings_profile_.clear();
    help_ = streams::help::GetHelp();
    help_loaded_ = false;
    gate_feature_busy_.clear();
    gate_features_.clear();
    gate_meta_loaded_ = false;
    matched_language_.clear();
}

void App::performEffect(const CoreEffect &effect, std::int64_t now_ms, std::int64_t mono_ms) {
    switch (effect.kind) {
    case CoreEffect::Kind::Http: {
        HttpRequest req = effect.http;
        req.id = effect.id;
        bool carried_token = false;
        for (const auto &[k, _] : req.headers) {
            if (equalsIgnoreCase(k, "Authorization")) {
                carried_token = true;
                break;
            }
        }
        auto [entry, created] = in_flight_http_.try_emplace(
            effect.id, InFlightHttp{req.path, req.to_screen, carried_token, session_generation_,
                                    route_generation_});
        entry->second.carried_token = carried_token;
        if (created && req.to_screen) latest_screen_request_[req.path] = effect.id;
        outbox_.http.push_back(std::move(req));
        break;
    }
    case CoreEffect::Kind::Store: {
        StoreOp op = effect.store;
        op.id = effect.id;
        outbox_.store.push_back(std::move(op));
        break;
    }
    case CoreEffect::Kind::Secret: {
        SecretOp op = effect.secret;
        op.id = effect.id;
        if (op.name.rfind("core:", 0) != 0) {
            op.name = "core:" + op.name;
        }
        outbox_.secret.push_back(std::move(op));
        break;
    }
    case CoreEffect::Kind::Timer: {
        if (effect.timer_cancel) {
            for (auto it = core_effect_timers_.begin(); it != core_effect_timers_.end();) {
                if (it->second == effect.id) {
                    cancelTimer(it->first);
                    it = core_effect_timers_.erase(it);
                } else {
                    ++it;
                }
            }
        } else {
            const std::uint64_t tid = next_core_timer_id_++;
            core_effect_timers_[tid] = effect.id;
            setTimer(tid, static_cast<std::int64_t>(effect.timer_after_ms));
        }
        break;
    }
    case CoreEffect::Kind::Player: {
        if (effect.player.kind == PlayerOp::Kind::Open ||
            effect.player.kind == PlayerOp::Kind::Close) {
            watch_audio_.clear();
            watch_text_.clear();
            watch_.resetClock();
            if (effect.player.kind == PlayerOp::Kind::Open) {
                watch_generation_ = effect.player.generation;
            } else {
                watch_generation_ = 0;
            }
        }
        outbox_.player.push_back(effect.player);
        break;
    }
    case CoreEffect::Kind::ViewNotice: {
        if (!effect.notice_text.empty()) {
            notice_ = effect.notice_text;
        } else if (!effect.notice_label.empty()) {
            auto it = words_.find(effect.notice_label);
            notice_ = (it != words_.end()) ? it->second : effect.notice_label;
        }
        notices_count_ += 1;
        if (activeScreen() == ActiveScreen::Watch) {
            watch_play_.notice = notice_;
            watch_.arrived(watch_play_);
        }
        outbox_.needs_redraw = true;
        break;
    }
    case CoreEffect::Kind::ViewBody: {
        auto it = in_flight_http_.find(effect.body_request_id);
        if (it != in_flight_http_.end() && wantsScreenReply(it->first, it->second)) {
            keepScreenBody(it->second.path, effect.body_bytes, now_ms, mono_ms);
        }
        break;
    }
    case CoreEffect::Kind::Transfer: {
        CoreEventMsg unsup;
        unsup.id = effect.id;
        unsup.kind = CoreEventMsg::Kind::Unsupported;
        queue_.push_back(std::move(unsup));
        break;
    }
    case CoreEffect::Kind::Open:
    case CoreEffect::Kind::Log:
        break;
    case CoreEffect::Kind::Unknown: {
        CoreEventMsg unsup;
        unsup.id = effect.id;
        unsup.kind = CoreEventMsg::Kind::Unsupported;
        queue_.push_back(std::move(unsup));
        break;
    }
    }
}

bool App::wantsScreenReply(const std::string &id, const InFlightHttp &info) const {
    if (!info.to_screen || info.session != session_generation_) return false;
    const auto latest = latest_screen_request_.find(info.path);
    return latest != latest_screen_request_.end() && latest->second == id &&
           (info.route == route_generation_ || info.path == "/v1/nav");
}

void App::keepScreenBody(const std::string &path, const std::string &body, std::int64_t now_ms,
                         std::int64_t mono_ms) {
    if (!bridge_) return;
    if (path.rfind("/v1/nav", 0) == 0) {
        if (auto nav = bridge_->decodeNav(body)) {
            nav_ = std::move(nav->items);
            syncBrowsePage(now_ms, mono_ms);
            if (activeScreen() == ActiveScreen::Search) {
                enterSearchScreen(now_ms, mono_ms);
            }
            outbox_.needs_redraw = true;
        }
    } else if (path.rfind("/v1/screens/", 0) == 0) {
        if (auto scr = bridge_->decodeScreen(body); scr && scr->name.value == currentBrowseScreenName()) {
            screen_answer_ = &screen_answers_.insert_or_assign(
                currentBrowsePageKey(), ScreenAnswer{std::move(*scr), now_ms}).first->second;
            if (offline_timer_active_) {
                const std::string current = currentBrowseScreenName();
                if (streams::help::screenHere(route_ ? route_->target : "",
                                              route_ ? route_->screen : std::nullopt,
                                              screen_answer_->page.name.value)) {
                    offline_timer_active_ = false;
                    cancelTimer(kTimerOffline);
                    problem_.resetWait(true);
                }
            }
            syncBrowsePage(now_ms, mono_ms);
            outbox_.needs_redraw = true;
        }
    } else if (path.rfind("/v1/notifications/count", 0) == 0) {
        if (auto count = bridge_->decodeNotificationCount(body)) {
            unread_notifications_ = streams::reading::unreadCountOf(*count);
            syncBrowsePage(now_ms, mono_ms);
            outbox_.needs_redraw = true;
        }
    } else if (path.find("/titles/") != std::string::npos &&
               path.find("/seasons/") == std::string::npos) {
        if (auto det = bridge_->decodeTitleDetail(body)) {
            detail_ = std::move(*det);
            syncTitlePage(now_ms, mono_ms);
            if (play_view_.has_value() && detail_->title.value == play_view_->title.value) {
                watch_detail_ = streams::reading::detailOf(*detail_, config_.screen_wide);
                watch_.setHasEpisodes(!watch_detail_.seasons.empty());
                watch_play_.name = detail_->name;
                watch_title_logo_ = streams::reading::logo(detail_->images);
                watch_backdrop_ = streams::reading::wide(detail_->images, config_.screen_wide);
                watch_.arrived(watch_play_);
            }
            outbox_.needs_redraw = true;
        }
    }
}

void App::onHttpDone(const std::string &id, int status,
                     const std::map<std::string, std::string> &headers, const std::string &body,
                     std::int64_t now_ms, std::int64_t mono_ms) {
    updateTodayFromNowMs(now_ms);
    const auto it = in_flight_http_.find(id);
    if (it == in_flight_http_.end()) return;
    const InFlightHttp info = it->second;
    const bool stale_screen = info.to_screen && !wantsScreenReply(id, info);

    const bool good = (status >= 200 && status <= 299);
    const bool to_screen = info.to_screen && good;
    if (to_screen && !stale_screen) {
        keepScreenBody(info.path, body, now_ms, mono_ms);
    }

    AskReply callback;
    const bool retry = !stale_screen && status == 401 && info.carried_token &&
                       retrying_.insert(id).second;
    if (retry) {
        // Core answers 401 on a token-carrying request by refreshing and re-emitting the same id.
    } else {
        retrying_.erase(id);
        if (auto wit = waiting_.find(id); wit != waiting_.end()) {
            callback = std::move(wit->second);
            waiting_.erase(wit);
        }
    }

    CoreEventMsg ev;
    ev.id = id;
    ev.kind = stale_screen ? CoreEventMsg::Kind::Cancelled : CoreEventMsg::Kind::HttpDone;
    ev.status = static_cast<std::uint32_t>(std::max(0, status));
    for (const auto &[k, v] : headers) {
        if (equalsIgnoreCase(k, "etag")) {
            ev.headers["etag"] = v;
        }
    }
    if (!to_screen && !body.empty()) {
        ev.body = body;
    }
    deliverOne(std::move(ev), now_ms, mono_ms);
    if (!retry) in_flight_http_.erase(id);

    if (callback) {
        callback(status, body, {now_ms, mono_ms});
    }
}

void App::onHttpFailed(const std::string &id, const std::string &reason, std::int64_t now_ms,
                       std::int64_t mono_ms) {
    const auto it = in_flight_http_.find(id);
    if (it == in_flight_http_.end()) return;
    const bool stale_screen = it->second.to_screen && !wantsScreenReply(id, it->second);
    in_flight_http_.erase(it);
    retrying_.erase(id);
    AskReply callback;
    if (auto wit = waiting_.find(id); wit != waiting_.end()) {
        callback = std::move(wit->second);
        waiting_.erase(wit);
    }

    CoreEventMsg ev;
    ev.id = id;
    ev.kind = stale_screen ? CoreEventMsg::Kind::Cancelled : CoreEventMsg::Kind::HttpFailed;
    ev.fail_reason = reason.empty() ? "offline" : reason;
    deliverOne(std::move(ev), now_ms, mono_ms);

    if (callback) {
        callback(0, std::string(), {now_ms, mono_ms});
    }
}

void App::onStoreDone(const std::string &id, const std::optional<std::string> &value,
                      const std::vector<std::string> &keys, bool cancelled, std::int64_t now_ms,
                      std::int64_t mono_ms) {
    CoreEventMsg ev;
    ev.id = id;
    if (cancelled) {
        ev.kind = CoreEventMsg::Kind::Cancelled;
    } else {
        ev.kind = CoreEventMsg::Kind::StoreDone;
        ev.bytes_value = value;
        ev.keys = keys;
    }
    deliverOne(std::move(ev), now_ms, mono_ms);
}

void App::onSecretDone(const std::string &id, const std::optional<std::string> &value,
                       bool unsupported, std::int64_t now_ms, std::int64_t mono_ms) {
    CoreEventMsg ev;
    ev.id = id;
    if (unsupported) {
        ev.kind = CoreEventMsg::Kind::Unsupported;
    } else {
        ev.kind = CoreEventMsg::Kind::SecretDone;
        ev.bytes_value = value;
    }
    deliverOne(std::move(ev), now_ms, mono_ms);
}

void App::onPlayerEvent(std::uint32_t generation, const PlayerEvent &event, std::int64_t now_ms,
                        std::int64_t mono_ms) {
    if (generation != watch_generation_ || activeScreen() != ActiveScreen::Watch) return;
    if (event.has_video_width) {
        watch_hdr_ = (event.video_width >= 3840);
    }
    if (event.kind == PlayerEvent::Kind::Position) {
        const std::int64_t pos = static_cast<std::int64_t>(event.time_ms);
        const std::int64_t dur =
            event.has_duration ? static_cast<std::int64_t>(event.duration_ms) : 0;
        watch_.tick(pos, dur);
        outbox_.needs_redraw = true;
    } else if (event.kind == PlayerEvent::Kind::Tracks) {
        watch_audio_ = event.audio;
        watch_text_ = event.text;
        watch_.tracks(watch_audio_, watch_text_, {}, language_);
        outbox_.needs_redraw = true;
    }

    CoreEventMsg ev;
    ev.kind = CoreEventMsg::Kind::Driver;
    ev.driver_generation = generation;
    ev.driver_event = event;
    deliverOne(std::move(ev), now_ms, mono_ms);
}

void App::onNetwork(bool online, std::int64_t now_ms, std::int64_t mono_ms) {
    CoreEventMsg ev;
    ev.kind = CoreEventMsg::Kind::Network;
    ev.flag = online;
    deliverOne(std::move(ev), now_ms, mono_ms);
}

void App::onVisibility(bool visible, std::int64_t now_ms, std::int64_t mono_ms) {
    std::vector<CoreEventMsg> batch;
    if (!visible && activeScreen() == ActiveScreen::Watch) {
        CoreEventMsg pause_ev;
        pause_ev.kind = CoreEventMsg::Kind::Action;
        pause_ev.action.kind = CoreActionMsg::Kind::Pause;
        batch.push_back(std::move(pause_ev));
    }
    CoreEventMsg vis;
    vis.kind = CoreEventMsg::Kind::Visibility;
    vis.flag = visible;
    batch.push_back(std::move(vis));
    deliver(std::move(batch), now_ms, mono_ms);
}

void App::onSuspend(std::int64_t now_ms, std::int64_t mono_ms) {
    // UWP suspend budget is ~5 seconds (`SuspendingDeferral`):
    // https://learn.microsoft.com/en-us/windows/uwp/launch-resume/handle-app-suspend
    // Immediately flush the current playback position, pause playback, stop active video output,
    // cancel transient UI timers, and tell the core the app is hidden.
    suspended_ = true;
    suspended_at_wall_ms_ = now_ms;
    cancelTimer(kTimerBrowseDetail);
    cancelTimer(kTimerWatchHide);
    cancelTimer(kTimerWatchSeekSettle);
    cancelTimer(kTimerSearchDebounce);

    std::vector<CoreEventMsg> batch;
    if (activeScreen() == ActiveScreen::Watch && !watch_.failed()) {
        if (watch_.positionMs() > 0 || watch_.lengthMs() > 0) {
            CoreEventMsg pos_ev;
            pos_ev.kind = CoreEventMsg::Kind::Driver;
            pos_ev.driver_generation = watch_generation_;
            pos_ev.driver_event.kind = PlayerEvent::Kind::Position;
            pos_ev.driver_event.time_ms =
                static_cast<std::uint64_t>(std::max<std::int64_t>(0, watch_.positionMs()));
            if (watch_.lengthMs() > 0) {
                pos_ev.driver_event.has_duration = true;
                pos_ev.driver_event.duration_ms = static_cast<std::uint64_t>(watch_.lengthMs());
            }
            batch.push_back(std::move(pos_ev));
        }
        CoreEventMsg pause_ev;
        pause_ev.kind = CoreEventMsg::Kind::Action;
        pause_ev.action.kind = CoreActionMsg::Kind::Pause;
        batch.push_back(std::move(pause_ev));

        PlayerOp pop;
        pop.kind = PlayerOp::Kind::Pause;
        outbox_.player.push_back(pop);
    }
    CoreEventMsg vis;
    vis.kind = CoreEventMsg::Kind::Visibility;
    vis.flag = false;
    batch.push_back(std::move(vis));
    deliver(std::move(batch), now_ms, mono_ms);
}

void App::onResume(std::int64_t now_ms, std::int64_t mono_ms) {
    // UWP Resume & Quick Resume:
    // https://learn.microsoft.com/en-us/windows/uwp/launch-resume/resume-an-app
    // Keep the viewer on the same page and focus, check session freshness with the core (so a
    // signed-out session routes cleanly to sign in), and refresh rows if they are stale.
    const std::int64_t away_ms =
        (suspended_at_wall_ms_ > 0 && now_ms > suspended_at_wall_ms_)
            ? (now_ms - suspended_at_wall_ms_)
            : 0;
    suspended_ = false;
    suspended_at_wall_ms_ = 0;
    updateTodayFromNowMs(now_ms);
    last_touch_mono_ms_ = mono_ms;

    std::vector<CoreEventMsg> batch;
    CoreEventMsg vis;
    vis.kind = CoreEventMsg::Kind::Visibility;
    vis.flag = true;
    batch.push_back(std::move(vis));
    CoreEventMsg act_ev;
    act_ev.kind = CoreEventMsg::Kind::Activity;
    batch.push_back(std::move(act_ev));
    deliver(std::move(batch), now_ms, mono_ms);

    // Determine staleness against the active screen's server TTL (bounded by `kResumeStaleMs`).
    std::int64_t stale_ms = kResumeStaleMs;
    if (screen_answer_ != nullptr && screen_answer_->page.ttl_s > 0) {
        stale_ms = std::min<std::int64_t>(kResumeStaleMs,
                                          static_cast<std::int64_t>(screen_answer_->page.ttl_s) * 1000LL);
    }
    const auto loaded_wall_ms = screen_answer_ ? screen_answer_->loaded_wall_ms : 0;
    const std::int64_t age_ms =
        (loaded_wall_ms > 0 && now_ms > loaded_wall_ms)
            ? (now_ms - loaded_wall_ms)
            : away_ms;

    const ActiveScreen scr = activeScreen();
    if (inside_ && (away_ms >= stale_ms || age_ms >= stale_ms)) {
        if (scr == ActiveScreen::Browse || scr == ActiveScreen::Empty ||
            scr == ActiveScreen::Title || scr == ActiveScreen::Episodes) {
            swap(here_, now_ms, mono_ms);
            refreshNotifications(now_ms, mono_ms);
        }
    }
    outbox_.needs_redraw = true;
}

bool App::keepScreenAwake() const {
    return !suspended_ && activeScreen() == ActiveScreen::Watch && !watch_.paused() &&
           !watch_.failed();
}

DisplayModeRequest App::desiredDisplayMode() const {
    DisplayModeRequest req;
    if (suspended_ || activeScreen() != ActiveScreen::Watch || watch_.failed()) {
        return req; // active=false -> host restores console HDMI mode and releases HDCP
    }
    req.active = true;
    req.hdcp_required = true;
    req.hdr = watch_hdr_;
    // Cinema films without episode structure benefit from 24 Hz cadence when TV supports it.
    if (!watch_.play().has_episode && !watch_.live()) {
        req.refresh_hz = 24.0;
    }
    return req;
}

MediaControlState App::mediaControlState() const {
    MediaControlState st;
    if (suspended_ || activeScreen() != ActiveScreen::Watch || watch_.failed()) {
        return st;
    }
    st.active = true;
    st.playing = !watch_.paused();
    st.can_seek = watch_.canSeek() && watch_.lengthMs() > 0;
    st.can_next = watch_.play().has_next_episode;
    st.title = watch_.play().name;
    if (st.title.empty() && detail_.has_value() && detail_->title.value == watch_.play().title) {
        st.title = detail_->name;
    }
    return st;
}

void App::onMediaControl(MediaControlCmd cmd, std::int64_t now_ms, std::int64_t mono_ms) {
    if (suspended_ || activeScreen() != ActiveScreen::Watch || watch_.failed()) {
        return;
    }
    updateTodayFromNowMs(now_ms);
    last_touch_mono_ms_ = mono_ms;
    switch (cmd) {
    case MediaControlCmd::Play:
        if (watch_.paused()) {
            CoreActionMsg a;
            a.kind = CoreActionMsg::Kind::Unpause;
            act(std::move(a), now_ms, mono_ms);
            PlayerOp pop;
            pop.kind = PlayerOp::Kind::Play;
            outbox_.player.push_back(pop);
            syncWatchControlsTimers(now_ms, mono_ms);
            outbox_.needs_redraw = true;
        }
        break;
    case MediaControlCmd::Pause:
        if (!watch_.paused()) {
            CoreActionMsg a;
            a.kind = CoreActionMsg::Kind::Pause;
            act(std::move(a), now_ms, mono_ms);
            PlayerOp pop;
            pop.kind = PlayerOp::Kind::Pause;
            outbox_.player.push_back(pop);
            syncWatchControlsTimers(now_ms, mono_ms);
            outbox_.needs_redraw = true;
        }
        break;
    case MediaControlCmd::PlayPause:
        onMediaControl(watch_.paused() ? MediaControlCmd::Play : MediaControlCmd::Pause, now_ms,
                       mono_ms);
        break;
    case MediaControlCmd::Stop:
        pressWatch(streams::remote::Word::Back, now_ms, mono_ms);
        break;
    case MediaControlCmd::SkipForward:
        pressWatch(streams::remote::Word::PageRight, now_ms, mono_ms);
        break;
    case MediaControlCmd::SkipBack:
        pressWatch(streams::remote::Word::PageLeft, now_ms, mono_ms);
        break;
    case MediaControlCmd::Next:
        if (watch_.play().has_next_episode) {
            const auto &ep = watch_.play().next_episode;
            const std::string path = titlePathFromKey(watch_.play().title);
            swap(std::string(contract::Address::watch) + path + "/" + std::to_string(ep.season) +
                     "/" + std::to_string(ep.episode),
                 now_ms, mono_ms);
        }
        break;
    case MediaControlCmd::Previous:
        if (watch_.canSeek()) {
            CoreActionMsg a;
            a.kind = CoreActionMsg::Kind::Seek;
            a.to_ms = 0;
            act(std::move(a), now_ms, mono_ms);
            PlayerOp pop;
            pop.kind = PlayerOp::Kind::Seek;
            pop.to_ms = 0;
            outbox_.player.push_back(pop);
            syncWatchControlsTimers(now_ms, mono_ms);
            outbox_.needs_redraw = true;
        }
        break;
    }
}

void App::onTimer(std::uint64_t timer_id, std::int64_t now_ms, std::int64_t mono_ms) {
    updateTodayFromNowMs(now_ms);
    if (timer_id == kTimerCoreWake) {
        deliver({}, now_ms, mono_ms);
        return;
    }
    if (timer_id == kTimerLost) {
        lost_timer_active_ = false;
        const bool still_waiting = !route_.has_value() || route_->target == "wait" ||
                                   (route_->target == "start" && words_.empty());
        if (still_waiting) {
            lost_ = true;
            outbox_.needs_redraw = true;
        }
        return;
    }
    if (timer_id == kTimerOffline) {
        offline_timer_active_ = false;
        const bool has_matching =
            screen_answer_ != nullptr &&
            streams::help::screenHere(route_ ? route_->target : "",
                                      route_ ? route_->screen : std::nullopt, screen_answer_->page.name.value);
        problem_.tick(kOfflineWaitMs, has_matching);
        outbox_.needs_redraw = true;
        return;
    }
    if (timer_id == kTimerBrowseDetail) {
        fetchBrowseDetailNow(now_ms, mono_ms);
        return;
    }
    if (timer_id == kTimerSearchDebounce) {
        runSearchFetch(now_ms, mono_ms);
        return;
    }
    if (timer_id == kTimerWatchHide) {
        watch_.hide();
        syncWatchControlsTimers(now_ms, mono_ms);
        outbox_.needs_redraw = true;
        return;
    }
    if (timer_id == kTimerWatchSeekSettle) {
        if (watch_seek_pending_) {
            watch_seek_pending_ = false;
            CoreActionMsg a;
            a.kind = CoreActionMsg::Kind::Seek;
            a.to_ms = watch_pending_seek_ms_;
            act(std::move(a), now_ms, mono_ms);
            setTimer(kTimerWatchSeekCatchUp, streams::watch::SeekCatchUpMs);
        }
        return;
    }
    if (timer_id == kTimerWatchSeekCatchUp) {
        watch_.settleSeek();
        outbox_.needs_redraw = true;
        return;
    }
    if (timer_id == kTimerWatchEnded) {
        if (activeScreen() == ActiveScreen::Watch &&
            watch_.play().state == streams::watch::State::Ended && !watch_.asking()) {
            back(now_ms, mono_ms);
        }
        return;
    }
    if (auto it = core_effect_timers_.find(timer_id); it != core_effect_timers_.end()) {
        CoreEventMsg ev;
        ev.id = std::move(it->second);
        ev.kind = CoreEventMsg::Kind::TimerFired;
        core_effect_timers_.erase(it);
        deliverOne(std::move(ev), now_ms, mono_ms);
    }
}

void App::go(const std::string &address, std::int64_t now_ms, std::int64_t mono_ms) {
    trail_.push_back(here_);
    here_ = address;
    CoreEventMsg ev;
    ev.kind = CoreEventMsg::Kind::Address;
    ev.address = address;
    deliverOne(std::move(ev), now_ms, mono_ms);
}

void App::swap(const std::string &address, std::int64_t now_ms, std::int64_t mono_ms) {
    here_ = address;
    CoreEventMsg ev;
    ev.kind = CoreEventMsg::Kind::Address;
    ev.address = address;
    deliverOne(std::move(ev), now_ms, mono_ms);
}

void App::back(std::int64_t now_ms, std::int64_t mono_ms) {
    if (!trail_.empty()) {
        here_ = std::move(trail_.back());
        trail_.pop_back();
    } else {
        here_ = std::string(contract::Address::start);
    }
    CoreEventMsg ev;
    ev.kind = CoreEventMsg::Kind::Address;
    ev.address = here_;
    deliverOne(std::move(ev), now_ms, mono_ms);
}

void App::act(CoreActionMsg action, std::int64_t now_ms, std::int64_t mono_ms) {
    CoreEventMsg ev;
    ev.kind = CoreEventMsg::Kind::Action;
    ev.action = std::move(action);
    deliverOne(std::move(ev), now_ms, mono_ms);
}

void App::ask(const std::string &path, AskReply reply, std::int64_t now_ms, std::int64_t mono_ms) {
    sendRequest("GET", path, std::nullopt, std::move(reply), now_ms, mono_ms);
}

App::AskReply App::whileCurrent(const std::uint64_t &generation, AskReply reply) {
    return [&generation, wanted = generation, reply = std::move(reply)](
               int status, const std::string &body, ReplyTime time) {
        if (generation == wanted) reply(status, body, time);
    };
}

void App::sendRequest(const std::string &method, const std::string &path,
                      const std::optional<std::string> &body, AskReply reply, std::int64_t now_ms,
                      std::int64_t mono_ms) {
    ask_seq_ += 1;
    std::string id = "ask-" + std::to_string(ask_seq_);
    if (reply) waiting_[id] = whileCurrent(session_generation_, std::move(reply));

    CoreEventMsg ev;
    ev.id = id;
    ev.kind = CoreEventMsg::Kind::Action;
    ev.action.kind = CoreActionMsg::Kind::Request;
    ev.action.req_method = method;
    ev.action.req_path = path;
    ev.action.req_body = body;
    deliverOne(std::move(ev), now_ms, mono_ms);
}

void App::fetchWords(const std::string &lang, const std::string &brand_name, std::int64_t now_ms,
                     std::int64_t mono_ms) {
    const std::string wanted = lang.empty() ? "en" : lang;
    ++language_generation_;
    ask("/v1/strings/" + wanted,
        whileCurrent(language_generation_,
        [this, wanted, brand_name](int status, const std::string &body, ReplyTime time) {
            if ((status < 200 || status > 299) && wanted != "en") {
                fetchWords("en", brand_name, time.wall, time.mono);
                return;
            }
            if (status >= 200 && status <= 299 && bridge_) {
                if (auto read = bridge_->decodeStrings(body)) {
                    applyStrings(*read, brand_name.empty() ? brand_ : brand_name);
                    if (lost_timer_active_ && route_.has_value() && route_->target != "wait") {
                        lost_timer_active_ = false;
                        lost_ = false;
                        cancelTimer(kTimerLost);
                    }
                    outbox_.needs_redraw = true;
                }
            }
        }),
        now_ms, mono_ms);
}

void App::applyStrings(const contract::Strings &strings, const std::string &brand_name) {
    language_ = strings.lang.empty() ? "en" : strings.lang;
    rtl_ = strings.dir.has_value() && strings.dir->value == contract::TextDirection::rtl;
    words_.clear();
    for (const auto &[k, v] : strings.texts) {
        words_.emplace(k, replaceAll(v, "{brand}", brand_name));
    }
    settings_.setUiLanguage(language_);
    gate_.setUiLanguage(language_);
    watch_.setCanReport(canReportNow());
}

void App::matchProfileLanguage(std::int64_t now_ms, std::int64_t mono_ms) {
    auto prof = currentProfileContract();
    if (!prof.has_value() || !prof->language.has_value() || prof->language->empty()) return;
    const std::string &wanted = *prof->language;
    if (wanted != language_ && wanted != matched_language_) {
        matched_language_ = wanted;
        fetchWords(wanted, brand_, now_ms, mono_ms);
    }
}

void App::refreshNotifications(std::int64_t now_ms, std::int64_t mono_ms) {
    if (!active_profile_.has_value()) return;
    ++notification_count_generation_;
    ask("/v1/notifications/count",
        whileCurrent(notification_count_generation_,
        [this](int status, const std::string &body, ReplyTime) {
            if (status >= 200 && status <= 299 && bridge_) {
                if (auto count = bridge_->decodeNotificationCount(body)) {
                    unread_notifications_ = streams::reading::unreadCountOf(*count);
                    syncBrowsePage(0, 0);
                    outbox_.needs_redraw = true;
                }
            }
        }),
        now_ms, mono_ms);
}

// ------------------------------------------------------------------------------- Active Screen

ActiveScreen App::activeScreen() const {
    if (asksWho()) return ActiveScreen::ProfileGate;
    if (!route_.has_value() || route_->target.empty() || route_->target == "wait") {
        return lost_ ? ActiveScreen::Lost : ActiveScreen::Waiting;
    }
    const std::string &t = route_->target;
    if (t == "start") {
        if (words_.empty()) {
            return lost_ ? ActiveScreen::Lost : ActiveScreen::Waiting;
        }
        return ActiveScreen::DoorLanding;
    }
    if (t == "sign_in") return ActiveScreen::DoorSignIn;
    if (t == "profiles") return ActiveScreen::ProfileGate;
    if (t == "title") {
        const TitlePageState *ts = activeTitleState();
        if (ts == nullptr || !detail_.has_value() || !route_->title.has_value() ||
            detail_->title.value != *route_->title) {
            return ActiveScreen::Waiting;
        }
        if (ts->in_reminder) return ActiveScreen::Reminder;
        if (ts->title.page() == streams::title::Page::Episodes) return ActiveScreen::Episodes;
        return ActiveScreen::Title;
    }
    if (t == "watch") return ActiveScreen::Watch;
    if (t == "not_found" || t == "upgrade") return ActiveScreen::Problem;
    if (t == "screen" && route_->screen.has_value()) {
        const std::string &s = *route_->screen;
        if (s == "search") return ActiveScreen::Search;
        if (s == "help") return ActiveScreen::Help;
        if (s == "settings") return ActiveScreen::Settings;
        if (s == "notifications") return ActiveScreen::Notifications;
    }
    if (t == "home" || t == "kids_home" || t == "screen") {
        if (problem_.kind() == streams::help::ProblemKind::Offline && problem_.visible(words_)) {
            return ActiveScreen::Problem;
        }
        const BrowsePageState *bs = activeBrowseState();
        if (bs == nullptr) {
            return ActiveScreen::Waiting;
        }
        if (bs->feed.rows.empty() && !bs->feed.has_hero) {
            return ActiveScreen::Empty;
        }
        return ActiveScreen::Browse;
    }
    return ActiveScreen::Waiting;
}

void App::onRouteChanged(std::int64_t now_ms, std::int64_t mono_ms) {
    ++gate_step_generation_;
    ++gate_edit_generation_;
    screen_answer_ = nullptr;
    if (auto answer = screen_answers_.find(currentBrowsePageKey()); answer != screen_answers_.end()) {
        screen_answer_ = &answer->second;
    }
    profile_menu_open_ = false;
    cancelTimer(kTimerBrowseDetail);
    cancelTimer(kTimerOffline);
    offline_timer_active_ = false;

    if (!route_.has_value()) return;
    const std::string &t = route_->target;

    if (t == "start") {
        if (!door_trending_loaded_) {
            door_trending_loaded_ = true;
            ask("/v1/public/trending",
                [this](int status, const std::string &body, ReplyTime) {
                    if (status >= 200 && status <= 299 && bridge_) {
                        if (auto pub = bridge_->decodePublicTitles(body)) {
                            std::vector<streams::door::Card> cards;
                            door_visuals_.clear();
                            cards.reserve(pub->titles.size());
                            door_visuals_.reserve(pub->titles.size());
                            for (const auto &td : pub->titles) {
                                cards.push_back({td.title.value, td.name});
                                streams::scene::DoorCardVisual vis;
                                vis.key = td.title.value;
                                vis.name = td.name;
                                vis.backdrop = streams::reading::wide(td.images, 1542);
                                vis.logo = streams::reading::logo(td.images);
                                vis.overview = td.overview.value_or(std::string());
                                if (td.genres.has_value() && !td.genres->empty()) {
                                    vis.genre = (*td.genres)[0];
                                }
                                vis.year = td.year.value_or(0);
                                vis.runtime_min = td.runtime_min.value_or(0);
                                if (td.seasons.has_value()) {
                                    vis.seasons = static_cast<std::int64_t>(td.seasons->size());
                                }
                                if (td.age.has_value()) {
                                    vis.age_label = td.age->label;
                                    vis.age_tone = td.age->tone.value;
                                }
                                door_visuals_.push_back(std::move(vis));
                            }
                            landing_.arrived(cards);
                            outbox_.needs_redraw = true;
                        }
                    }
                },
                now_ms, mono_ms);
        }
    } else if (t == "sign_in") {
        CoreActionMsg dev;
        dev.kind = CoreActionMsg::Kind::DeviceSignIn;
        dev.device_name = config_.device_name;
        act(std::move(dev), now_ms, mono_ms);
    } else if (t == "profiles") {
        syncGateState(now_ms, mono_ms);
    } else if (t == "not_found") {
        problem_ = streams::help::Problem(streams::help::ProblemKind::NotFound, notice_);
    } else if (t == "upgrade") {
        problem_ = streams::help::Problem(streams::help::ProblemKind::Upgrade, notice_);
    } else if (t == "title") {
        syncTitlePage(now_ms, mono_ms);
    } else if (t == "watch") {
        enterWatchScreen(now_ms, mono_ms);
    } else if (t == "screen" && route_->screen.has_value() && *route_->screen == "search") {
        enterSearchScreen(now_ms, mono_ms);
    } else if (t == "screen" && route_->screen.has_value() && *route_->screen == "notifications") {
        enterNotificationsScreen(now_ms, mono_ms);
    } else if (t == "screen" && route_->screen.has_value() && *route_->screen == "settings") {
        enterSettingsScreen(now_ms, mono_ms);
    } else if (t == "screen" && route_->screen.has_value() && *route_->screen == "help") {
        enterHelpScreen(now_ms, mono_ms);
    } else if (t == "home" || t == "kids_home" || t == "screen") {
        const bool matched = streams::help::screenHere(
            t, route_->screen,
            screen_answer_ ? std::optional<std::string>(screen_answer_->page.name.value) : std::nullopt);
        problem_ = streams::help::Problem(streams::help::ProblemKind::Offline);
        problem_.resetWait(matched);
        if (!matched) {
            offline_timer_active_ = true;
            offline_wait_start_mono_ms_ = mono_ms;
            setTimer(kTimerOffline, kOfflineWaitMs);
        }
        syncBrowsePage(now_ms, mono_ms);
    }
}

// ------------------------------------------------------------------------------- Browse

std::string App::currentBrowseScreenName() const {
    if (route_.has_value() && route_->screen.has_value() && !route_->screen->empty()) {
        return *route_->screen;
    }
    if (route_.has_value() && route_->target == "kids_home") {
        return "kids";
    }
    return "home";
}

std::string App::currentBrowsePageKey() const {
    return active_profile_.value_or(std::string()) + " " + currentBrowseScreenName() + " " +
           (route_.has_value() && route_->genre.has_value() ? *route_->genre : std::string());
}

App::BrowsePageState *App::activeBrowseState() { return active_browse_ptr_; }
const App::BrowsePageState *App::activeBrowseState() const { return active_browse_ptr_; }

const streams::place::Place *App::currentBrowsePlace() const {
    return active_browse_ptr_ ? &active_browse_ptr_->place : nullptr;
}

void App::syncBrowsePage(std::int64_t now_ms, std::int64_t mono_ms) {
    const std::string current = currentBrowseScreenName();
    const auto tabs = streams::reading::tabs(nav_);
    int active_tab = -1;
    for (int i = 0; i < static_cast<int>(tabs.size()); ++i) {
        if (tabs[static_cast<std::size_t>(i)].screen.value == current) {
            active_tab = i;
            break;
        }
    }
    const auto person = currentProfileContract();

    // Always keep `waiting_feed_` fresh so Waiting draws the right top bar.
    waiting_feed_ = streams::reading::feedOf(tabs, active_tab, person, server_, {}, std::nullopt,
                                             std::string(), unread_notifications_,
                                             config_.screen_wide);

    if (!route_.has_value() ||
        (route_->target != "home" && route_->target != "kids_home" &&
         route_->target != "screen")) {
        return;
    }
    if (route_->target == "screen" && route_->screen.has_value()) {
        const std::string &sn = *route_->screen;
        if (sn == "search" || sn == "help" || sn == "settings" || sn == "notifications") {
            return;
        }
    }
    if (!screen_answer_ && current != "games") {
        active_browse_ptr_ = nullptr;
        return;
    }

    const std::string key = currentBrowsePageKey();
    const bool created = (browse_pages_.find(key) == browse_pages_.end());
    BrowsePageState &st = browse_pages_[key];
    active_browse_key_ = key;
    active_browse_ptr_ = &st;
    st.current_screen = current;
    st.current_genre = route_->genre.value_or(std::string());

    const auto asked = route_->screen;
    const contract::Screen empty;
    const auto &answer = screen_answer_ ? screen_answer_->page : empty;
    const bool mine = streams::reading::answerIsThisPage(current, asked, answer.name.value);
    const std::string cursor = answer.cursor.value_or(std::string());
    if (mine && st.from_cursor != cursor) {
        ++st.pagination_generation;
        st.from_cursor = cursor;
        st.next_cursor = cursor;
        st.extra_sections.clear();
        st.page_busy = false;
        st.row_extra_tiles.clear();
        st.row_cursor.clear();
        st.row_busy.clear();
    }

    auto rows = streams::reading::rowsOn(current, asked, answer.name.value, answer.sections,
                                         st.extra_sections);
    if (!st.row_extra_tiles.empty()) {
        for (auto &sec : rows) {
            auto it = st.row_extra_tiles.find(sec.id);
            if (it != st.row_extra_tiles.end() && !it->second.empty()) {
                if (!sec.tiles.has_value()) sec.tiles.emplace();
                sec.tiles->insert(sec.tiles->end(), it->second.begin(), it->second.end());
            }
        }
    }
    const auto lead = streams::reading::heroOn(current, answer.sections);
    std::string empty_text;
    if (rows.empty() && !lead.has_value()) {
        const std::string empty_key = (current == "games") ? "games.soon" : "mine.empty";
        if (auto wit = words_.find(empty_key); wit != words_.end()) {
            empty_text = wit->second;
        }
    }

    st.feed = streams::reading::feedOf(tabs, active_tab < 0 ? 0 : active_tab, person, server_, rows,
                                       lead, empty_text, unread_notifications_,
                                       config_.screen_wide);
    st.feed.has_bell = active_profile_.has_value() || !profiles_.empty();
    if (created) {
        st.place = streams::place::Place(st.feed, active_tab < 0 ? 0 : active_tab);
    } else {
        st.place.arrived(st.feed);
    }
    empty_message_ = st.feed.empty;

    maybeFetchBrowsePagination(now_ms, mono_ms);
    scheduleBrowseDetail(now_ms, mono_ms);
}

void App::maybeFetchBrowsePagination(std::int64_t now_ms, std::int64_t mono_ms) {
    BrowsePageState *st = activeBrowseState();
    if (!st || screen_answer_ == nullptr) return;
    const std::string &current = st->current_screen;
    if (!streams::reading::answerIsThisPage(current, route_ ? route_->screen : std::nullopt,
                                            screen_answer_->page.name.value)) {
        return;
    }

    // Vertical page pagination (`Browse.kt:190-210`).
    if (!st->page_busy && !st->next_cursor.empty() && st->place.wantsMore()) {
        st->page_busy = true;
        const std::string page_key = active_browse_key_;
        const std::string cursor = st->next_cursor;
        ask("/v1/more/" + cursor,
            [this, page_key, generation = st->pagination_generation](int status, const std::string &body, ReplyTime time) {
                auto it = browse_pages_.find(page_key);
                if (it == browse_pages_.end() || it->second.pagination_generation != generation) return;
                it->second.page_busy = false;
                if (status < 200 || status > 299 || !bridge_) return;
                if (auto more = bridge_->decodeMore(body)) {
                    bool added = false;
                    if (more->sections.has_value()) {
                        for (const auto &sec : *more->sections) {
                            if (sec.tiles.has_value() && !sec.tiles->empty()) {
                                it->second.extra_sections.push_back(sec);
                                added = true;
                            }
                        }
                    }
                    it->second.next_cursor =
                        (more->cursor.has_value() && added) ? *more->cursor : std::string();
                    if (&it->second == activeBrowseState()) syncBrowsePage(time.wall, time.mono);
                    outbox_.needs_redraw = true;
                }
            },
            now_ms, mono_ms);
    }

    // Horizontal row pagination (`Browse.kt:211-233`).
    if (st->place.where() == streams::place::Place::Where::Row) {
        const auto *row = st->place.feed().row(st->place.row());
        if (row != nullptr && !row->id.empty() &&
            (!row->cursor.empty() || !st->row_cursor.empty())) {
            const int col = st->place.column();
            const bool near_end = col >= static_cast<int>(row->cards.size()) - 4;
            if (near_end && st->row_busy.find(row->id) == st->row_busy.end()) {
                std::string_view cursor = row->cursor;
                if (auto cit = st->row_cursor.find(row->id); cit != st->row_cursor.end()) {
                    cursor = cit->second;
                }
                if (!cursor.empty()) {
                    st->row_busy.insert(row->id);
                    const std::string row_id = row->id;
                    const std::string page_key = active_browse_key_;
                    ask("/v1/more/" + std::string(cursor),
                        [this, page_key, row_id, generation = st->pagination_generation](
                            int status, const std::string &body, ReplyTime time) {
                            auto it = browse_pages_.find(page_key);
                            if (it == browse_pages_.end() || it->second.pagination_generation != generation) return;
                            it->second.row_busy.erase(row_id);
                            if (status < 200 || status > 299 || !bridge_) return;
                            if (auto more = bridge_->decodeMore(body)) {
                                const bool has_tiles =
                                    more->tiles.has_value() && !more->tiles->empty();
                                it->second.row_cursor[row_id] =
                                    (more->cursor.has_value() && has_tiles) ? *more->cursor
                                                                            : std::string();
                                if (has_tiles) {
                                    auto &dst = it->second.row_extra_tiles[row_id];
                                    dst.insert(dst.end(), more->tiles->begin(), more->tiles->end());
                                    if (&it->second == activeBrowseState()) syncBrowsePage(time.wall, time.mono);
                                    outbox_.needs_redraw = true;
                                }
                            }
                        },
                        now_ms, mono_ms);
                }
            }
        }
    }
}

void App::buildBrowseStoryFromDetail(const contract::TitleDetail &detail,
                                     streams::scene::BrowseStory &out) const {
    out.logo = streams::reading::logo(detail.images);
    out.overview = detail.overview.value_or(std::string());
    out.genre =
        (detail.genres.has_value() && !detail.genres->empty()) ? (*detail.genres)[0] : std::string();
    out.year = detail.year.value_or(0);
    out.runtime_min = detail.runtime_min.value_or(0);
    out.seasons =
        detail.seasons.has_value() ? static_cast<std::int64_t>(detail.seasons->size()) : 0;
    if (detail.age.has_value()) {
        out.age_label = detail.age->label;
        out.age_tone = detail.age->tone.value;
    } else {
        out.age_label.clear();
        out.age_tone.clear();
    }
}

void App::scheduleBrowseDetail(std::int64_t /*now_ms*/, std::int64_t /*mono_ms*/) {
    const BrowsePageState *st = activeBrowseState();
    if (!st) return;
    const streams::place::Feed::Card *card = nullptr;
    if (st->place.where() == streams::place::Place::Where::Row) {
        card = st->place.open();
    } else if (st->feed.has_hero) {
        card = &st->feed.hero;
    } else if (const auto *r0 = st->feed.row(0)) {
        card = r0->at(st->place.columnOf(0));
    }
    if (card == nullptr || card->key.empty()) {
        active_browse_story_ = nullptr;
        cancelTimer(kTimerBrowseDetail);
        return;
    }
    if (card->key == active_story_key_ && active_browse_story_ != nullptr) {
        return;
    }
    if (auto it = browse_detail_cache_.find(card->key); it != browse_detail_cache_.end()) {
        active_browse_story_ = &it->second;
        active_story_key_.assign(card->key.data(), card->key.size());
        cancelTimer(kTimerBrowseDetail);
        return;
    }
    // Zero-alloc assign when capacity >= key length.
    pending_browse_detail_key_.assign(card->key.data(), card->key.size());
    active_browse_story_ = nullptr;
    setTimer(kTimerBrowseDetail, kBrowseDetailSettleMs);
}

void App::fetchBrowseDetailNow(std::int64_t now_ms, std::int64_t mono_ms) {
    if (pending_browse_detail_key_.empty()) return;
    const std::string key = pending_browse_detail_key_;
    if (auto it = browse_detail_cache_.find(key); it != browse_detail_cache_.end()) {
        active_browse_story_ = &it->second;
        active_story_key_.assign(key.data(), key.size());
        outbox_.needs_redraw = true;
        return;
    }
    ask("/v1/titles/" + titlePathFromKey(key),
        [this, key](int status, const std::string &body, ReplyTime) {
            if (status < 200 || status > 299 || !bridge_) return;
            if (auto det = bridge_->decodeTitleDetail(body)) {
                streams::scene::BrowseStory story;
                buildBrowseStoryFromDetail(*det, story);
                auto [it, _] = browse_detail_cache_.insert_or_assign(key, std::move(story));
                if (pending_browse_detail_key_ == key) {
                    active_browse_story_ = &it->second;
                    active_story_key_.assign(key.data(), key.size());
                    outbox_.needs_redraw = true;
                }
            }
        },
        now_ms, mono_ms);
}

// ------------------------------------------------------------------------------- Title & Episodes

App::TitlePageState *App::activeTitleState() { return active_title_ptr_; }
const App::TitlePageState *App::activeTitleState() const { return active_title_ptr_; }

const streams::title::Title *App::currentTitle() const {
    return active_title_ptr_ ? &active_title_ptr_->title : nullptr;
}

void App::syncTitlePage(std::int64_t now_ms, std::int64_t mono_ms) {
    if (!route_.has_value() || route_->target != "title" || !route_->title.has_value()) {
        return;
    }
    if (!detail_.has_value() || detail_->title.value != *route_->title) {
        active_title_ptr_ = nullptr;
        return;
    }
    const std::string key =
        active_profile_.value_or(std::string()) + " title " + detail_->title.value;
    const bool created = (title_pages_.find(key) == title_pages_.end());
    TitlePageState &st = title_pages_[key];
    active_title_key_ = key;
    active_title_ptr_ = &st;

    st.detail = streams::reading::detailOf(*detail_, config_.screen_wide);
    st.show_remind_line = detail_->available_from.has_value();
    st.reminded = detail_->reminder_set.value_or(false);
    st.available_from = detail_->available_from.has_value() ? detail_->available_from->value
                                                            : std::string();
    st.poster_url = streams::reading::tall(detail_->images, 342);
    if (created) {
        st.title = streams::title::Title(st.detail, paint::Grid::ACROSS);
    } else {
        st.title.arrived(st.detail);
    }
    if (st.title.page() == streams::title::Page::Episodes) {
        fetchSeasonIfNeeded(st, now_ms, mono_ms);
    }
}

void App::hideFromContinueWatching(const std::string &title_key) {
    // Drop the hidden title from every cached Continue Watching section for this profile so
    // returning to Home reflects the removal immediately before the next screen refresh.
    for (auto &[key, answer] : screen_answers_) {
        bool changed = false;
        auto &sections = answer.page.sections;
        for (auto &sec : sections) {
            if (sec.kind.value != contract::SectionKind::continue_ || !sec.tiles.has_value()) {
                continue;
            }
            auto &tiles = *sec.tiles;
            const auto prev = tiles.size();
            tiles.erase(std::remove_if(tiles.begin(), tiles.end(),
                                       [&](const contract::Tile &tile) {
                                           return tile.title.value == title_key;
                                       }),
                        tiles.end());
            if (tiles.size() != prev) changed = true;
        }
        if (changed) {
            sections.erase(std::remove_if(sections.begin(), sections.end(),
                                          [](const contract::Section &sec) {
                                              return sec.kind.value ==
                                                         contract::SectionKind::continue_ &&
                                                     (!sec.tiles.has_value() || sec.tiles->empty());
                                          }),
                           sections.end());
        }
    }
    for (auto &[key, page] : browse_pages_) {
        bool changed = false;
        for (auto &row : page.feed.rows) {
            if (!row.isContinue()) continue;
            const auto prev = row.cards.size();
            row.cards.erase(std::remove_if(row.cards.begin(), row.cards.end(),
                                           [&](const streams::place::Feed::Card &card) {
                                               return card.key == title_key;
                                           }),
                            row.cards.end());
            if (row.cards.size() != prev) changed = true;
        }
        if (changed) {
            page.feed.rows.erase(std::remove_if(page.feed.rows.begin(), page.feed.rows.end(),
                                                [](const streams::place::Feed::Row &row) {
                                                    return row.isContinue() && row.cards.empty();
                                                }),
                                 page.feed.rows.end());
            page.place.arrived(page.feed);
        }
    }
}

void App::fetchSeasonIfNeeded(TitlePageState &state, std::int64_t now_ms, std::int64_t mono_ms) {
    auto *eps = state.title.episodes();
    if (!eps) return;
    const std::int64_t season_num = eps->asking();
    if (season_num <= 0 || state.fetched_season == season_num || state.season_busy) return;
    state.season_busy = true;
    const std::string page_key = active_title_key_;
    const std::string path = titlePathFromKey(state.detail.key);
    ask("/v1/titles/" + path + "/seasons/" + std::to_string(season_num),
        [this, page_key, season_num](int status, const std::string &body, ReplyTime time) {
            auto it = title_pages_.find(page_key);
            if (it == title_pages_.end()) return;
            it->second.season_busy = false;
            auto *episodes = it->second.title.episodes();
            if (!episodes) return;
            if (episodes->asking() != season_num) {
                if (&it->second == activeTitleState() && activeScreen() == ActiveScreen::Episodes) {
                    fetchSeasonIfNeeded(it->second, time.wall, time.mono);
                }
                return;
            }
            if (status < 200 || status > 299 || !bridge_) return;
            if (auto s = bridge_->decodeSeason(body); s && s->number == season_num) {
                it->second.fetched_season = season_num;
                episodes->arrived(season_num, streams::reading::episodesOf(*s, config_.screen_wide));
                outbox_.needs_redraw = true;
            }
        },
        now_ms, mono_ms);
}

// ------------------------------------------------------------------------------- Profile Gate

void App::syncGateState(std::int64_t now_ms, std::int64_t mono_ms) {
    std::vector<streams::gate::Person> people;
    people.reserve(profiles_.size());
    for (const auto &p : profiles_) {
        people.push_back(streams::reading::personOf(p, server_));
    }
    if (gate_.people().empty() && !people.empty()) {
        gate_ = streams::gate::Gate(people, profiles_max_, pin_digits_, inside_ && !asksWho(),
                                    profile_name_max_, language_);
        if (!cached_languages_.empty()) {
            gate_.setLanguages(cached_languages_);
        }
    } else {
        gate_.arrived(people);
    }

    if (asksWho() || (route_.has_value() && route_->target == "profiles")) {
        if (const auto *focused = gate_.on()) {
            fetchGateFeature(focused->id, now_ms, mono_ms);
        }
        if (!gate_meta_loaded_) {
            gate_meta_loaded_ = true;
            ask("/v1/avatars",
                [this](int status, const std::string &body, ReplyTime) {
                    if (status >= 200 && status <= 299 && bridge_) {
                        if (auto sets = bridge_->decodeAvatarSets(body)) {
                            const std::string hist =
                                streams::settings::lookup(words_, "profile.history");
                            gate_.setAvatarSets(streams::reading::avatarSetsOf(*sets), hist);
                            outbox_.needs_redraw = true;
                        }
                    }
                },
                now_ms, mono_ms);
            ask("/v1/languages",
                [this](int status, const std::string &body, ReplyTime) {
                    if (status >= 200 && status <= 299 && bridge_) {
                        if (auto list = bridge_->decodeLanguageList(body)) {
                            cached_languages_ = streams::reading::languagesOf(list->languages);
                            gate_.setLanguages(cached_languages_);
                            settings_.setLanguages(cached_languages_);
                            outbox_.needs_redraw = true;
                        }
                    }
                },
                now_ms, mono_ms);
        }
    }
}

void App::fetchGateFeature(const std::string &profile_id, std::int64_t now_ms,
                           std::int64_t mono_ms) {
    if (profile_id.empty()) return;
    gate_feature_profile_ = profile_id;
    if (gate_features_.find(profile_id) != gate_features_.end()) return;
    if (!gate_feature_busy_.insert(profile_id).second) return;
    ask("/v1/profiles/gate",
        [this, profile_id](int status, const std::string &body, ReplyTime) {
            gate_feature_busy_.erase(profile_id);
            if (status >= 200 && status <= 299 && bridge_) {
                if (auto pg = bridge_->decodeProfileGate(body)) {
                    auto items = streams::reading::gateTitlesOf(*pg, config_.screen_wide);
                    if (!items.empty()) {
                        gate_features_[profile_id] = std::move(items[0]);
                        outbox_.needs_redraw = true;
                    }
                }
            }
        },
        now_ms, mono_ms);
}

// ------------------------------------------------------------------------------- Search

void App::enterSearchScreen(std::int64_t now_ms, std::int64_t mono_ms) {
    const auto tabs = streams::reading::tabs(nav_);
    std::vector<streams::place::Feed::Tab> tab_items;
    tab_items.reserve(tabs.size());
    for (const auto &t : tabs) {
        tab_items.push_back({t.label, t.screen.value});
    }
    const auto genres = streams::reading::genreItemsOf(nav_);
    const auto person = currentProfileContract();
    if (person.has_value()) {
        search_who_.name = person->name;
        search_who_.picture = streams::reading::face(*person, server_);
        search_who_.kids = person->kids;
        has_search_who_ = true;
    } else {
        has_search_who_ = false;
    }
    search_.setNav(tab_items, genres, has_search_who_ ? search_who_.name : std::string(),
                   active_profile_.has_value() || !profiles_.empty(), unread_notifications_);

    if (!search_offered_loaded_) {
        search_offered_loaded_ = true;
        ask("/v1/screens/search",
            [this](int status, const std::string &body, ReplyTime) {
                if (status >= 200 && status <= 299 && bridge_) {
                    if (auto scr = bridge_->decodeScreen(body)) {
                        auto rec = streams::reading::recommendedFromScreen(*scr, config_.screen_wide);
                        if (!rec.cards.empty()) {
                            search_.setRecommended(rec);
                            outbox_.needs_redraw = true;
                            return;
                        }
                    }
                }
                ask("/v1/screens/home",
                    [this](int st2, const std::string &body2, ReplyTime) {
                        if (st2 >= 200 && st2 <= 299 && bridge_) {
                            if (auto scr = bridge_->decodeScreen(body2)) {
                                std::vector<streams::place::Feed::Card> tiles;
                                std::set<std::string> seen_keys;
                                for (const auto &sec : scr->sections) {
                                    if (!sec.tiles.has_value()) continue;
                                    for (const auto &t : *sec.tiles) {
                                        if (seen_keys.insert(t.title.value).second) {
                                            tiles.push_back(
                                                streams::reading::cardOf(t, config_.screen_wide));
                                            if (tiles.size() >=
                                                static_cast<std::size_t>(
                                                    streams::search::OfferedLimit)) {
                                                break;
                                            }
                                        }
                                    }
                                    if (tiles.size() >=
                                        static_cast<std::size_t>(streams::search::OfferedLimit)) {
                                        break;
                                    }
                                }
                                search_.setOffered(tiles);
                                outbox_.needs_redraw = true;
                            }
                        }
                    },
                    0, 0);
            },
            now_ms, mono_ms);
    }

    if (!search_.initialSuggestStarted()) {
        search_.markInitialSuggestStarted();
        const int gen = search_.nextSuggestGeneration();
        ask("/v1/search/suggest?q=" + urlEncode(streams::search::trimQuery(search_.text())),
            [this, gen](int status, const std::string &body, ReplyTime) {
                if (status >= 200 && status <= 299 && bridge_) {
                    if (auto sug = bridge_->decodeSuggestions(body)) {
                        search_.landSuggestions(gen, streams::reading::suggestionsOf(*sug));
                        outbox_.needs_redraw = true;
                    }
                }
            },
            now_ms, mono_ms);
    }
}

void App::runSearchFetch(std::int64_t now_ms, std::int64_t mono_ms) {
    const std::string trimmed = streams::search::trimQuery(search_.text());
    const std::string q = urlEncode(trimmed);
    const int sgen = search_.nextSuggestGeneration();
    ask("/v1/search/suggest?q=" + q,
        [this, sgen](int status, const std::string &body, ReplyTime) {
            if (status >= 200 && status <= 299 && bridge_) {
                if (auto sug = bridge_->decodeSuggestions(body)) {
                    search_.landSuggestions(sgen, streams::reading::suggestionsOf(*sug));
                    outbox_.needs_redraw = true;
                }
            }
        },
        now_ms, mono_ms);

    if (trimmed.empty()) {
        search_.landResults(search_.nextSearchGeneration(), {});
        outbox_.needs_redraw = true;
        return;
    }

    const int rgen = search_.nextSearchGeneration();
    search_.beginLoading();
    ask("/v1/search?q=" + q,
        [this, rgen](int status, const std::string &body, ReplyTime) {
            if (status < 200 || status > 299 || !bridge_) {
                search_.landFailed(rgen);
                outbox_.needs_redraw = true;
                return;
            }
            if (auto scr = bridge_->decodeScreen(body)) {
                std::vector<streams::place::Feed::Card> cards;
                std::set<std::string> seen;
                for (const auto &sec : scr->sections) {
                    if (!sec.tiles.has_value()) continue;
                    for (const auto &t : *sec.tiles) {
                        if (seen.insert(t.title.value).second) {
                            cards.push_back(streams::reading::cardOf(t, config_.screen_wide));
                        }
                    }
                }
                search_.landResults(rgen, cards, false);
                outbox_.needs_redraw = true;
            } else {
                search_.landFailed(rgen);
                outbox_.needs_redraw = true;
            }
        },
        now_ms, mono_ms);
}

// ------------------------------------------------------------------------------- Notifications

void App::enterNotificationsScreen(std::int64_t now_ms, std::int64_t mono_ms) {
    const std::string prof = active_profile_.value_or(std::string());
    if (notifications_profile_ != prof) {
        notifications_profile_ = prof;
        notifications_ = streams::notifications::Spot();
    }
    notifications_busy_ = true;
    ++notification_feed_generation_;
    ask("/v1/notifications",
        whileCurrent(notification_feed_generation_,
        [this](int status, const std::string &body, ReplyTime) {
            notifications_busy_ = false;
            if (status >= 200 && status <= 299 && bridge_) {
                if (auto n = bridge_->decodeNotifications(body)) {
                    notifications_.arrived(streams::reading::notificationsOf(*n, config_.screen_wide));
                    outbox_.needs_redraw = true;
                }
            }
        }),
        now_ms, mono_ms);
}

// ------------------------------------------------------------------------------- Settings

void App::enterSettingsScreen(std::int64_t now_ms, std::int64_t mono_ms) {
    const std::string prof = active_profile_.value_or(std::string());
    if (settings_profile_ != prof) {
        settings_profile_ = prof;
        settings_ = streams::settings::Settings(language_);
        if (!cached_languages_.empty()) {
            settings_.setLanguages(cached_languages_);
        }
        settings_loaded_ = false;
    }
    settings_.setUiLanguage(language_);
    if (!settings_loaded_) {
        settings_loaded_ = true;
        ask("/v1/languages",
            [this](int status, const std::string &body, ReplyTime) {
                if (status >= 200 && status <= 299 && bridge_) {
                    if (auto l = bridge_->decodeLanguageList(body)) {
                        cached_languages_ = streams::reading::languagesOf(l->languages);
                        settings_.setLanguages(cached_languages_);
                        gate_.setLanguages(cached_languages_);
                        outbox_.needs_redraw = true;
                    }
                }
            },
            now_ms, mono_ms);
        ask("/v1/profiles/me/settings",
            [this](int status, const std::string &body, ReplyTime) {
                if (status >= 200 && status <= 299 && bridge_) {
                    if (auto ps = bridge_->decodeProfileSettings(body)) {
                        auto prefs = streams::reading::preferencesOf(*ps);
                        settings_.setPreferences(prefs);
                        watch_sub_style_ = streams::settings::subtitlePreviewOf(
                            prefs.sub_size, prefs.sub_color, prefs.sub_bg);
                        outbox_.needs_redraw = true;
                    }
                }
            },
            now_ms, mono_ms);
        ask("/v1/devices",
            [this](int status, const std::string &body, ReplyTime) {
                if (status >= 200 && status <= 299 && bridge_) {
                    if (auto dl = bridge_->decodeDeviceList(body)) {
                        settings_.setDevices(streams::reading::devicesOf(dl->devices));
                        outbox_.needs_redraw = true;
                    }
                }
            },
            now_ms, mono_ms);
        ask("/v1/account",
            [this](int status, const std::string &body, ReplyTime) {
                if (status >= 200 && status <= 299 && bridge_) {
                    if (auto acc = bridge_->decodeAccount(body)) {
                        settings_.setAccount(streams::reading::accountOf(*acc));
                        outbox_.needs_redraw = true;
                    }
                }
            },
            now_ms, mono_ms);
    }
}

// ------------------------------------------------------------------------------- Help

void App::enterHelpScreen(std::int64_t now_ms, std::int64_t mono_ms) {
    streams::help::GetHelpInfo info;
    const auto prof = currentProfileContract();
    info.signed_in = !profiles_.empty() || active_profile_.has_value();
    info.profile_name = prof.has_value() ? prof->name : std::string();
    info.kids = prof.has_value() && prof->kids;
    info.language_display = language_;
    info.server = server_;
    info.support_email = support_email_;
    info.app_version = config_.version;
    info.software_version = config_.software_version;
    info.device_model = config_.device_model;
    info.can_exit = config_.can_exit;
    help_.arrived(info);

    if (info.signed_in) {
        ask("/v1/account",
            [this](int status, const std::string &body, ReplyTime) {
                if (status >= 200 && status <= 299 && bridge_) {
                    if (auto acc = bridge_->decodeAccount(body)) {
                        auto cur = help_.info();
                        cur.account_email = acc->email;
                        help_.arrived(cur);
                        outbox_.needs_redraw = true;
                    }
                }
            },
            now_ms, mono_ms);
    }
    if (!help_loaded_) {
        help_loaded_ = true;
        ask("/v1/hello",
            [this](int status, const std::string &body, ReplyTime) {
                if (status >= 200 && status <= 299 && bridge_) {
                    if (auto h = bridge_->decodeHello(body)) {
                        if (!h->brand.support_email.empty()) {
                            support_email_ = h->brand.support_email;
                            auto cur = help_.info();
                            cur.support_email = support_email_;
                            help_.arrived(cur);
                            outbox_.needs_redraw = true;
                        }
                    }
                }
            },
            now_ms, mono_ms);
    }
}

// ------------------------------------------------------------------------------- Watch

void App::enterWatchScreen(std::int64_t now_ms, std::int64_t mono_ms) {
    watch_hdr_ = false;
    watch_.settleSeek();
    watch_.setHasEpisodes(false);
    watch_.setCanReport(canReportNow());
    watch_.report().close();
    watch_detail_ = {};
    watch_episodes_.reset();
    watch_episodes_seasons_.clear();
    watch_episodes_open_ = false;
    watch_episodes_resume_ = false;
    watch_report_resume_ = false;
    ++watch_episodes_generation_;
    ++watch_report_generation_;
    if (session_scope_.has_value()) {
        ask("/v1/profiles/me/settings",
            whileCurrent(route_generation_,
            [this](int status, const std::string &body, ReplyTime) {
                if (status >= 200 && status <= 299 && bridge_) {
                    if (auto ps = bridge_->decodeProfileSettings(body)) {
                        auto prefs = streams::reading::preferencesOf(*ps);
                        watch_sub_style_ = streams::settings::subtitlePreviewOf(
                            prefs.sub_size, prefs.sub_color, prefs.sub_bg);
                        PlayerOp look;
                        look.kind = PlayerOp::Kind::SetSubtitleLook;
                        look.subtitle_size =
                            prefs.sub_size == "0" ? 0 : (prefs.sub_size == "2" ? 2 : 1);
                        look.subtitle_color = prefs.sub_color;
                        look.subtitle_background = prefs.sub_bg;
                        outbox_.player.push_back(std::move(look));
                        outbox_.needs_redraw = true;
                    }
                }
            }),
            now_ms, mono_ms);
    }
    if (route_.has_value() && route_->title.has_value()) {
        const std::string &tkey = *route_->title;
        if (!detail_.has_value() || detail_->title.value != tkey) {
            ask("/v1/titles/" + titlePathFromKey(tkey),
                whileCurrent(route_generation_,
                [this, tkey](int status, const std::string &body, ReplyTime) {
                    if (status >= 200 && status <= 299 && bridge_) {
                        if (auto det = bridge_->decodeTitleDetail(body)) {
                            detail_ = *det;
                            watch_detail_ = streams::reading::detailOf(*det, config_.screen_wide);
                            watch_.setHasEpisodes(!watch_detail_.seasons.empty());
                            watch_play_.name = det->name;
                            watch_title_logo_ = streams::reading::logo(det->images);
                            watch_backdrop_ =
                                streams::reading::wide(det->images, config_.screen_wide);
                            if (det->rating.has_value()) {
                                auto r = det->rating->value == contract::Rating::down
                                             ? streams::watch::Rate::Down
                                             : (det->rating->value == contract::Rating::love
                                                    ? streams::watch::Rate::Love
                                                    : streams::watch::Rate::Up);
                                watch_.setRating(true, r);
                            }
                            watch_.arrived(watch_play_);
                            outbox_.needs_redraw = true;
                        }
                    }
                }),
                now_ms, mono_ms);
        } else {
            watch_detail_ = streams::reading::detailOf(*detail_, config_.screen_wide);
            watch_.setHasEpisodes(!watch_detail_.seasons.empty());
            watch_title_logo_ = streams::reading::logo(detail_->images);
            watch_backdrop_ = streams::reading::wide(detail_->images, config_.screen_wide);
            watch_play_.name = detail_->name;
            if (detail_->rating.has_value()) {
                auto r = detail_->rating->value == contract::Rating::down
                             ? streams::watch::Rate::Down
                             : (detail_->rating->value == contract::Rating::love
                                    ? streams::watch::Rate::Love
                                    : streams::watch::Rate::Up);
                watch_.setRating(true, r);
            }
            watch_.arrived(watch_play_);
        }
    }
    syncWatchControlsTimers(now_ms, mono_ms);
}

void App::fetchWatchSubtitlesIfNeeded(std::int64_t now_ms, std::int64_t mono_ms) {
    const std::string &active_file = watch_.play().active_subtitle_file;
    if (active_file == watch_loaded_subtitle_file_) return;
    watch_loaded_subtitle_file_ = active_file;
    ++subtitle_file_generation_;
    if (active_file.empty()) {
        watch_.setCues({});
        return;
    }
    ask("/v1/subtitles/" + active_file,
        whileCurrent(subtitle_file_generation_,
        [this](int status, const std::string &body, ReplyTime) {
            if (status >= 200 && status <= 299 && bridge_) {
                if (auto sb = bridge_->decodeSubtitleBody(body)) {
                    watch_.setCues(streams::reading::cuesOf(*sb));
                    outbox_.needs_redraw = true;
                }
            }
        }),
        now_ms, mono_ms);
}

void App::fetchWatchEpisodeSeasonIfNeeded(std::int64_t now_ms, std::int64_t mono_ms) {
    if (!watch_episodes_open_ || !watch_episodes_.has_value()) return;
    const std::int64_t season_num = watch_episodes_->asking();
    if (watch_episodes_->holding() == season_num) return;
    if (auto it = watch_episodes_seasons_.find(season_num); it != watch_episodes_seasons_.end()) {
        watch_episodes_->arrived(season_num, it->second);
        outbox_.needs_redraw = true;
        return;
    }
    const std::string tkey = !watch_.play().title.empty()
                                 ? watch_.play().title
                                 : (route_.has_value() && route_->title.has_value()
                                        ? *route_->title
                                        : std::string());
    if (tkey.empty()) return;
    ask("/v1/titles/" + titlePathFromKey(tkey) + "/seasons/" + std::to_string(season_num),
        whileCurrent(watch_episodes_generation_,
        [this, season_num](int status, const std::string &body, ReplyTime) {
            if (!watch_episodes_open_ || !watch_episodes_.has_value()) return;
            if (status >= 200 && status <= 299 && bridge_) {
                if (auto sd = bridge_->decodeSeason(body); sd && sd->number == season_num) {
                    auto eps = streams::reading::episodesOf(*sd, config_.screen_wide);
                    watch_episodes_seasons_[season_num] = eps;
                    if (watch_episodes_->asking() == season_num) {
                        watch_episodes_->arrived(season_num, eps);
                    }
                    outbox_.needs_redraw = true;
                }
            }
        }),
        now_ms, mono_ms);
}

void App::closeWatchEpisodes(bool resume_playback, std::int64_t now_ms, std::int64_t mono_ms) {
    const bool should_resume = resume_playback && watch_episodes_resume_;
    watch_episodes_open_ = false;
    watch_episodes_resume_ = false;
    ++watch_episodes_generation_;
    if (should_resume && watch_.paused()) {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::Unpause;
        act(std::move(a), now_ms, mono_ms);
    }
    syncWatchControlsTimers(now_ms, mono_ms);
    outbox_.needs_redraw = true;
}

bool App::canReportNow() const {
    return inside_ && words_.find("report.problem") != words_.end() &&
           words_.find("report.sent") != words_.end();
}

std::string App::watchReportDetail() const {
    const auto &play = watch_.play();
    const char *state = "resolving";
    switch (play.state) {
    case streams::watch::State::Resolving: state = "resolving"; break;
    case streams::watch::State::Starting: state = "starting"; break;
    case streams::watch::State::Playing: state = "playing"; break;
    case streams::watch::State::Paused: state = "paused"; break;
    case streams::watch::State::Stalled: state = "stalled"; break;
    case streams::watch::State::Switching: state = "switching"; break;
    case streams::watch::State::Ended: state = "ended"; break;
    case streams::watch::State::Failed: state = "failed"; break;
    }
    std::string out = "title=" + play.title;
    if (play.has_episode) {
        out += " episode=" + std::to_string(play.episode.season) + "x" +
               std::to_string(play.episode.episode);
    }
    out += " at_ms=" + std::to_string(std::max<std::int64_t>(0, watch_.positionMs()));
    out += " state=";
    out += state;
    return out;
}

void App::closeWatchReport(bool resume_playback, std::int64_t now_ms, std::int64_t mono_ms) {
    const bool should_resume = resume_playback && watch_report_resume_;
    watch_.report().close();
    watch_report_resume_ = false;
    ++watch_report_generation_;
    if (should_resume && watch_.paused()) {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::Unpause;
        act(std::move(a), now_ms, mono_ms);
    }
    syncWatchControlsTimers(now_ms, mono_ms);
    outbox_.needs_redraw = true;
}

void App::syncWatchControlsTimers(std::int64_t /*now_ms*/, std::int64_t /*mono_ms*/) {
    if (watch_.shown() != watch_last_shown_) {
        watch_last_shown_ = watch_.shown();
        PlayerOp lift;
        lift.kind = PlayerOp::Kind::SetSubtitleLift;
        lift.lift_share = watch_.wordsLift();
        outbox_.player.push_back(lift);
    }
    if (watch_.shown() && !watch_.paused() && !watchOverlayOpen()) {
        setTimer(kTimerWatchHide, streams::watch::ShownMs);
    } else {
        cancelTimer(kTimerWatchHide);
    }
}

// ------------------------------------------------------------------------------- Profile Menu

void App::openProfileMenu() {
    std::vector<streams::gate::Person> all;
    all.reserve(profiles_.size());
    for (const auto &p : profiles_) {
        all.push_back(streams::reading::personOf(p, server_));
    }
    profile_menu_person_ = currentGatePerson();
    profile_menu_ = streams::gate::ProfileMenu(profile_menu_person_, all, config_.can_exit);
    profile_menu_open_ = true;
    outbox_.needs_redraw = true;
}

void App::closeProfileMenu() {
    profile_menu_open_ = false;
    outbox_.needs_redraw = true;
}

// ------------------------------------------------------------------------------- Input Dispatch

void App::setInputSource(streams::remote::InputSource source) {
    if (input_source_ != source) {
        input_source_ = source;
        outbox_.needs_redraw = true;
    }
}

void App::press(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms,
                streams::remote::InputSource source) {
    setInputSource(source);
    press(word, now_ms, mono_ms);
}

void App::press(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    outbox_.back_unhandled = false;
    outbox_.sound = SoundCue::None;

    // Activity throttle (`Host.kt:238-243`): only send Activity every 10s so focus moves stay
    // zero-allocation and do not step the core on every key press.
    if (core_open_ && mono_ms - last_touch_mono_ms_ >= kTouchEveryMs) {
        last_touch_mono_ms_ = mono_ms;
        CoreEventMsg act_ev;
        act_ev.kind = CoreEventMsg::Kind::Activity;
        deliverOne(std::move(act_ev), now_ms, mono_ms);
    }

    const ActiveScreen scr = activeScreen();
    const bool prev_menu = profile_menu_open_;
    const bool had_redraw = outbox_.needs_redraw;
    const std::size_t prev_http_count = outbox_.http.size();
    outbox_.needs_redraw = false;

    // Mirror Left/Right (and PageLeft/PageRight) in RTL on every screen except Watch
    // (`Television.kt:57`, `Watch.kt:452`).
    const streams::remote::Word w =
        (rtl_ && scr != ActiveScreen::Watch) ? streams::remote::turn(word) : word;

    // Global Xbox Y shortcut: open Search from any signed-in page except Watch and keyboards
    // (https://help.netflix.com/en/node/23889, Microsoft Gamepad & Remote interactions).
    if (w == streams::remote::Word::Search) {
        const bool keyboard_open =
            (scr == ActiveScreen::DoorSignIn) || (scr == ActiveScreen::Search) ||
            (scr == ActiveScreen::Settings && settings_.askingStepUp()) ||
            (scr == ActiveScreen::ProfileGate);
        if (inside_ && scr != ActiveScreen::Watch && scr != ActiveScreen::Waiting &&
            scr != ActiveScreen::Lost && scr != ActiveScreen::Problem &&
            scr != ActiveScreen::DoorLanding && !keyboard_open) {
            if (profile_menu_open_) closeProfileMenu();
            go(std::string(contract::Address::search), now_ms, mono_ms);
        }
    } else if (profile_menu_open_ && (scr == ActiveScreen::Browse || scr == ActiveScreen::Empty ||
                                      scr == ActiveScreen::Search)) {
        if (w == streams::remote::Word::TopBar) {
            closeProfileMenu();
        } else {
            pressProfileMenu(w, now_ms, mono_ms);
        }
    } else {
        switch (scr) {
        case ActiveScreen::Lost:
            pressLost(w, now_ms, mono_ms);
            break;
        case ActiveScreen::Waiting:
            if (w == streams::remote::Word::Back) {
                if (!trail_.empty() || (route_.has_value() && route_->target == "title")) {
                    back(now_ms, mono_ms);
                } else {
                    outbox_.back_unhandled = true;
                }
            }
            break;
        case ActiveScreen::DoorLanding:
            pressDoorLanding(w, now_ms, mono_ms);
            break;
        case ActiveScreen::DoorSignIn:
            pressDoorSignIn(w, now_ms, mono_ms);
            break;
        case ActiveScreen::ProfileGate:
            pressProfileGate(w, now_ms, mono_ms);
            break;
        case ActiveScreen::Browse:
        case ActiveScreen::Empty:
            pressBrowse(w, now_ms, mono_ms);
            break;
        case ActiveScreen::Title:
        case ActiveScreen::Episodes:
            pressTitle(w, now_ms, mono_ms);
            break;
        case ActiveScreen::Reminder:
            pressReminder(w, now_ms, mono_ms);
            break;
        case ActiveScreen::Search:
            pressSearch(w, now_ms, mono_ms);
            break;
        case ActiveScreen::Notifications:
            pressNotifications(w, now_ms, mono_ms);
            break;
        case ActiveScreen::Settings:
            pressSettings(w, now_ms, mono_ms);
            break;
        case ActiveScreen::Help:
            pressHelp(w, now_ms, mono_ms);
            break;
        case ActiveScreen::Watch:
            pressWatch(w, now_ms, mono_ms);
            break;
        case ActiveScreen::Problem:
            pressProblem(w, now_ms, mono_ms);
            break;
        }
    }

    const bool changed = outbox_.needs_redraw;
    outbox_.needs_redraw = had_redraw || changed;

    // Navigation sound cues: strictly silent inside Watch and when console UI sounds are muted.
    const ActiveScreen after_scr = activeScreen();
    if (!sound_enabled_ || scr == ActiveScreen::Watch) {
        outbox_.sound = SoundCue::None;
    } else if (!prev_menu && profile_menu_open_) {
        outbox_.sound = SoundCue::Open;
    } else if (prev_menu && !profile_menu_open_) {
        outbox_.sound = SoundCue::Close;
    } else if (w == streams::remote::Word::Back) {
        if (!outbox_.back_unhandled && (after_scr != scr || changed)) {
            outbox_.sound = SoundCue::Back;
        }
    } else if (w == streams::remote::Word::Ok) {
        if (after_scr != scr || changed || outbox_.http.size() != prev_http_count) {
            outbox_.sound = SoundCue::Choose;
        }
    } else if (after_scr != scr) {
        outbox_.sound = SoundCue::Open;
    } else if (changed) {
        outbox_.sound = SoundCue::Move;
    }
}

void App::pressLost(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    if (word == streams::remote::Word::Ok) {
        retryCore(now_ms, mono_ms);
    } else if (word == streams::remote::Word::Back) {
        if (!trail_.empty()) {
            back(now_ms, mono_ms);
        } else {
            outbox_.back_unhandled = true;
        }
    }
}

void App::pressDoorLanding(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    const int prev_page = landing_.page();
    const auto did = landing_.press(word);
    if (landing_.page() != prev_page) {
        door_from_page_ = prev_page;
        door_move_start_mono_ms_ = mono_ms;
    }
    switch (did) {
    case streams::door::Did::Moved:
        outbox_.needs_redraw = true;
        break;
    case streams::door::Did::Opens:
        if (landing_.opening() == streams::door::Opening::Help) {
            go(std::string(contract::Address::help), now_ms, mono_ms);
        } else {
            go(std::string(contract::Address::sign_in), now_ms, mono_ms);
        }
        break;
    case streams::door::Did::Leaves:
        outbox_.back_unhandled = true;
        break;
    case streams::door::Did::Nothing:
        if (word == streams::remote::Word::Back && landing_.page() == 0) {
            outbox_.back_unhandled = true;
        }
        break;
    }
}

void App::pressDoorSignIn(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    const auto asked = sign_in_.press(word);
    switch (asked) {
    case streams::door::Asked::Moved:
        outbox_.needs_redraw = true;
        break;
    case streams::door::Asked::Went:
        back(now_ms, mono_ms);
        break;
    case streams::door::Asked::Asks: {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::SignIn;
        a.email = sign_in_.email();
        a.password = sign_in_.password();
        sign_in_.forget();
        act(std::move(a), now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::door::Asked::RetryCode: {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::DeviceSignIn;
        a.device_name = config_.device_name;
        act(std::move(a), now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::door::Asked::Nothing:
        break;
    }
}

void App::pressProfileGate(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    const auto previous = gate_.step();
    const auto *editor = gate_.editor();
    const auto edit_step = editor ? std::optional(editor->step()) : std::nullopt;
    const auto did = gate_.press(word);
    if (gate_.step() != previous) ++gate_step_generation_;
    editor = gate_.editor();
    if ((editor ? std::optional(editor->step()) : std::nullopt) != edit_step) ++gate_edit_generation_;
    switch (did) {
    case streams::gate::Did::Moved:
        if (gate_.step() == streams::gate::Step::Chooser) {
            if (const auto *p = gate_.on()) {
                fetchGateFeature(p->id, now_ms, mono_ms);
            }
        }
        outbox_.needs_redraw = true;
        break;
    case streams::gate::Did::Went:
        if (inside_) {
            back(now_ms, mono_ms);
        } else {
            // Initial profile chooser at startup: leave B to the system rather than trapping.
            outbox_.back_unhandled = true;
        }
        outbox_.needs_redraw = true;
        break;
    case streams::gate::Did::Enter: {
        const auto *who = gate_.entered();
        if (who != nullptr) {
            if (!who->language.empty() && who->language != language_) {
                fetchWords(who->language, brand_, now_ms, mono_ms);
            }
            CoreActionMsg a;
            a.kind = CoreActionMsg::Kind::EnterProfile;
            a.profile = who->id;
            if (!gate_.pin().empty()) {
                a.pin = gate_.pin();
            }
            gate_.forget();
            act(std::move(a), now_ms, mono_ms);
        }
        outbox_.needs_redraw = true;
        break;
    }
    case streams::gate::Did::Edit: {
        if (const auto *who = gate_.entered()) {
            const std::string pid = who->id;
            ask("/v1/profiles/" + pid + "/limits",
                whileCurrent(gate_step_generation_,
                [this](int status, const std::string &body, ReplyTime) {
                    if (status >= 200 && status <= 299 && bridge_) {
                        if (auto lim = bridge_->decodeProfileLimits(body)) {
                            gate_.setAgeRating(lim->age_rating);
                            outbox_.needs_redraw = true;
                        }
                    }
                }),
                now_ms, mono_ms);
        }
        outbox_.needs_redraw = true;
        break;
    }
    case streams::gate::Did::Add:
        outbox_.needs_redraw = true;
        break;
    case streams::gate::Did::Asks: {
        const auto *who = gate_.entered();
        if (who != nullptr && bridge_) {
            ++gate_step_generation_;
            const std::string pin_val = gate_.pin();
            const std::string body = bridge_->encodeProfileEnter(pin_val);
            sendRequest("POST", "/v1/profiles/" + who->id + "/enter", body,
                        whileCurrent(gate_step_generation_,
                        [this, pid = who->id, pin_val](int status, const std::string &, ReplyTime time) {
                            const auto *entered = gate_.entered();
                            if (!entered || entered->id != pid) return;
                            const auto res = gate_.answered(status);
                            if (res == streams::gate::Did::Enter) {
                                CoreActionMsg a;
                                a.kind = CoreActionMsg::Kind::EnterProfile;
                                a.profile = pid;
                                a.pin = pin_val;
                                gate_.forget();
                                act(std::move(a), time.wall, time.mono);
                            }
                            outbox_.needs_redraw = true;
                        }),
                        now_ms, mono_ms);
        }
        break;
    }
    case streams::gate::Did::CreateProfile: {
        if (const auto *adder = gate_.adder(); adder && bridge_) {
            const std::string body =
                bridge_->encodeProfileCreate(adder->pendingName(), adder->pendingKids());
            sendRequest("POST", "/v1/profiles", body,
                        [this, generation = gate_step_generation_](int status, const std::string &resp, ReplyTime time) {
                            const bool ok = (status >= 200 && status <= 299);
                            std::string made_id;
                            if (ok && bridge_) {
                                if (auto p = bridge_->decodeProfile(resp)) {
                                    made_id = p->id;
                                    profiles_.push_back(*p);
                                }
                            }
                            std::vector<streams::gate::Person> updated;
                            for (const auto &pr : profiles_) {
                                updated.push_back(streams::reading::personOf(pr, server_));
                            }
                            if (gate_step_generation_ != generation) {
                                if (ok) syncGateState(time.wall, time.mono);
                                return;
                            }
                            gate_.created(ok, made_id, updated);
                            outbox_.needs_redraw = true;
                        },
                        now_ms, mono_ms);
        }
        break;
    }
    case streams::gate::Did::SaveProfile: {
        if (const auto *ed = gate_.editor(); ed && bridge_) {
            const std::string pid = ed->person().id;
            const std::string body = bridge_->encodeProfileUpdate(ed->pendingPatch());
            sendRequest("PATCH", "/v1/profiles/" + pid, body,
                        [this, pid, generation = gate_edit_generation_](int status, const std::string &resp, ReplyTime time) {
                            const bool ok = (status >= 200 && status <= 299);
                            streams::gate::Person updated_person;
                            if (ok && bridge_) {
                                if (auto p = bridge_->decodeProfile(resp)) {
                                    for (auto &pr : profiles_) {
                                        if (pr.id == pid) pr = *p;
                                    }
                                    updated_person = streams::reading::personOf(*p, server_);
                                }
                            }
                            if (gate_edit_generation_ != generation) {
                                if (ok) syncGateState(time.wall, time.mono);
                                return;
                            }
                            gate_.savedEdit(ok, updated_person);
                            outbox_.needs_redraw = true;
                        },
                        now_ms, mono_ms);
        }
        break;
    }
    case streams::gate::Did::DeleteProfile: {
        if (const auto *ed = gate_.editor()) {
            const std::string pid = ed->person().id;
            sendRequest("DELETE", "/v1/profiles/" + pid, std::nullopt,
                        [this, pid, generation = gate_edit_generation_](int status, const std::string &, ReplyTime time) {
                            const bool ok = (status >= 200 && status <= 299);
                            if (ok) {
                                profiles_.erase(std::remove_if(profiles_.begin(), profiles_.end(),
                                                               [&](const auto &p) {
                                                                   return p.id == pid;
                                                               }),
                                                profiles_.end());
                            }
                            std::vector<streams::gate::Person> updated;
                            for (const auto &pr : profiles_) {
                                updated.push_back(streams::reading::personOf(pr, server_));
                            }
                            if (gate_edit_generation_ != generation) {
                                if (ok) syncGateState(time.wall, time.mono);
                                return;
                            }
                            gate_.deletedEdit(ok, updated);
                            outbox_.needs_redraw = true;
                        },
                        now_ms, mono_ms);
        }
        break;
    }
    case streams::gate::Did::ConfirmPassword: {
        if (auto *ed = gate_.editor(); ed && bridge_) {
            const std::string body = bridge_->encodeConfirm(ed->lockFlow().password());
            ed->lockFlow().forget();
            sendRequest("POST", "/v1/auth/confirm", body,
                        whileCurrent(gate_edit_generation_,
                        [this](int status, const std::string &, ReplyTime) {
                            gate_.passwordConfirmed(status >= 200 && status <= 299);
                            outbox_.needs_redraw = true;
                        }),
                        now_ms, mono_ms);
        }
        break;
    }
    case streams::gate::Did::SavePin: {
        if (auto *ed = gate_.editor(); ed && bridge_) {
            const std::string pid = ed->person().id;
            const std::optional<std::string> pin =
                ed->lockFlow().clearingPin() ? std::nullopt
                                             : std::optional<std::string>(ed->lockFlow().newPin());
            ed->lockFlow().forget();
            const std::string body = bridge_->encodePinSet(pin);
            sendRequest("PUT", "/v1/profiles/" + pid + "/pin", body,
                        [this, pid, has = pin.has_value(), generation = gate_edit_generation_](
                            int status, const std::string &, ReplyTime time) {
                            const bool ok = (status >= 200 && status <= 299);
                            if (ok) {
                                for (auto &pr : profiles_) {
                                    if (pr.id == pid) pr.has_pin = has;
                                }
                            }
                            if (gate_edit_generation_ != generation) {
                                if (ok) syncGateState(time.wall, time.mono);
                                return;
                            }
                            gate_.pinSaved(ok);
                            outbox_.needs_redraw = true;
                        },
                        now_ms, mono_ms);
        }
        break;
    }
    case streams::gate::Did::Nothing:
        break;
    }
}

void App::pressProfileMenu(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    using MD = streams::gate::ProfileMenu::MenuDid;
    const auto did = profile_menu_.press(word);
    switch (did) {
    case MD::Moved:
        outbox_.needs_redraw = true;
        break;
    case MD::Went:
        closeProfileMenu();
        break;
    case MD::SwitchProfiles:
        closeProfileMenu();
        go(std::string(contract::Address::profiles), now_ms, mono_ms);
        break;
    case MD::PickProfile:
        if (const auto *p = profile_menu_.picked()) {
            const auto picked = *p;
            closeProfileMenu();
            if (picked.has_pin) {
                go(std::string(contract::Address::profiles), now_ms, mono_ms);
            } else {
                if (!picked.language.empty() && picked.language != language_) {
                    fetchWords(picked.language, brand_, now_ms, mono_ms);
                }
                CoreActionMsg a;
                a.kind = CoreActionMsg::Kind::EnterProfile;
                a.profile = picked.id;
                act(std::move(a), now_ms, mono_ms);
            }
        }
        break;
    case MD::OpenSettings:
        closeProfileMenu();
        go(std::string(contract::Address::settings), now_ms, mono_ms);
        break;
    case MD::OpenHelp:
        closeProfileMenu();
        go(std::string(contract::Address::help), now_ms, mono_ms);
        break;
    case MD::ExitApp:
        closeProfileMenu();
        outbox_.exit_requested = true;
        break;
    case MD::Nothing:
        break;
    }
}

void App::pressBrowse(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    BrowsePageState *st = activeBrowseState();
    if (!st) {
        if (word == streams::remote::Word::Back) {
            if (!trail_.empty()) back(now_ms, mono_ms);
            else outbox_.back_unhandled = true;
        }
        return;
    }

    if (word == streams::remote::Word::Options) {
        // Xbox Menu button: open the focused title's page (Play, My List, rating, More Info).
        if (const auto *card = st->place.chosenCard()) {
            go(titleAddressFromKey(card->key), now_ms, mono_ms);
        }
        return;
    }

    if (word == streams::remote::Word::Ok) {
        using Chose = streams::place::Place::Chose;
        switch (st->place.choose()) {
        case Chose::Menu:
            openProfileMenu();
            break;
        case Chose::Search:
            go(std::string(contract::Address::search), now_ms, mono_ms);
            break;
        case Chose::Notifications:
            go(std::string(contract::Address::notifications), now_ms, mono_ms);
            break;
        case Chose::Tab:
            if (const auto *tab = st->place.chosenTab()) {
                go(std::string(contract::Address::of(tab->screen)), now_ms, mono_ms);
            }
            break;
        case Chose::Title:
            if (const auto *card = st->place.chosenCard()) {
                go(titleAddressFromKey(card->key), now_ms, mono_ms);
            }
            break;
        case Chose::Watch:
            if (const auto *card = st->place.chosenCard()) {
                go(watchAddressFromKey(card->key), now_ms, mono_ms);
            }
            break;
        case Chose::Nothing:
            break;
        }
        return;
    }

    const auto prev_where = st->place.where();
    const int prev_row = st->place.row();
    const bool moved = st->place.press(word);
    if (!moved) {
        // Unified B rule: at the top of any non-Home browse page, B goes Home; at the top of Home
        // on its own tab, B is left unhandled for the Xbox shell to leave the app.
        if (word == streams::remote::Word::Back) {
            if (st->current_screen != "home" && st->current_screen != "kids") {
                go(std::string(contract::Address::home), now_ms, mono_ms);
            } else {
                outbox_.back_unhandled = true;
            }
        }
        return;
    }

    if (st->place.where() == streams::place::Place::Where::Row &&
        (prev_where != streams::place::Place::Where::Row || st->place.row() != prev_row)) {
        browse_rise_dir_ =
            (prev_where != streams::place::Place::Where::Row || st->place.row() > prev_row) ? 1 : -1;
        browse_rise_start_mono_ms_ = mono_ms;
    } else if (st->place.where() != streams::place::Place::Where::Row &&
               prev_where == streams::place::Place::Where::Row) {
        browse_rise_dir_ = -1;
        browse_rise_start_mono_ms_ = mono_ms;
    }

    maybeFetchBrowsePagination(now_ms, mono_ms);
    scheduleBrowseDetail(now_ms, mono_ms);
    outbox_.needs_redraw = true;
}

void App::pressTitle(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    TitlePageState *st = activeTitleState();
    if (!st) {
        if (word == streams::remote::Word::Back) back(now_ms, mono_ms);
        return;
    }

    if (word == streams::remote::Word::PageUp || word == streams::remote::Word::PageDown) {
        // Xbox LT/RT: page episodes or More-Like-This rows by a screen step.
        const auto step = (word == streams::remote::Word::PageUp) ? streams::remote::Word::Up
                                                                  : streams::remote::Word::Down;
        const int count = (st->title.page() == streams::title::Page::Episodes) ? 3 : 2;
        bool moved_any = false;
        for (int i = 0; i < count; ++i) {
            if (st->title.press(step) == streams::title::Did::Moved) moved_any = true;
            else break;
        }
        if (moved_any) {
            if (st->title.page() == streams::title::Page::Episodes &&
                st->title.episodes() && st->title.episodes()->asking() != st->fetched_season) {
                fetchSeasonIfNeeded(*st, now_ms, mono_ms);
            }
            outbox_.needs_redraw = true;
        }
        return;
    }

    if (word == streams::remote::Word::Options &&
        st->title.page() == streams::title::Page::More && st->title.posters()) {
        if (const auto *card = st->title.posters()->open()) {
            go(titleAddressFromKey(card->key), now_ms, mono_ms);
        }
        return;
    }

    const auto prev_page = st->title.page();
    const auto did = st->title.press(word);
    if (st->title.page() != prev_page) ++first_episode_generation_;
    switch (did) {
    case streams::title::Did::Moved:
        if (st->title.page() == streams::title::Page::Episodes &&
            (prev_page != streams::title::Page::Episodes ||
             (st->title.episodes() && st->title.episodes()->asking() != st->fetched_season))) {
            fetchSeasonIfNeeded(*st, now_ms, mono_ms);
        }
        outbox_.needs_redraw = true;
        break;
    case streams::title::Did::Went:
        back(now_ms, mono_ms);
        break;
    case streams::title::Did::Rated: {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::Command;
        a.command.kind = CoreCommandMsg::Kind::Rate;
        a.command.title = st->detail.key;
        if (st->title.summary().hasRating()) {
            a.command.rating = ratingWordFromFace(st->title.summary().rating());
        }
        act(std::move(a), now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::title::Did::Listed: {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::Command;
        a.command.kind = CoreCommandMsg::Kind::List;
        a.command.title = st->detail.key;
        a.command.flag = st->title.summary().inList();
        act(std::move(a), now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::title::Did::Hidden: {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::Command;
        a.command.kind = CoreCommandMsg::Kind::Hide;
        a.command.title = st->detail.key;
        act(std::move(a), now_ms, mono_ms);
        st->detail.has_resume = false;
        st->detail.resume_episode = false;
        st->detail.resume_season = 0;
        st->detail.resume_number = 0;
        st->detail.resume_position_s = 0;
        if (detail_.has_value() && detail_->title.value == st->detail.key) {
            detail_->resume.reset();
        }
        hideFromContinueWatching(st->detail.key);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::title::Did::Watch: {
        ++first_episode_generation_;
        const auto &w = st->title.watching();
        const std::string path = titlePathFromKey(st->detail.key);
        if (!w.episode) {
            go(std::string(contract::Address::watch) + path, now_ms, mono_ms);
        } else if (w.known) {
            go(std::string(contract::Address::watch) + path + "/" + std::to_string(w.season) + "/" +
                   std::to_string(w.number),
               now_ms, mono_ms);
        } else {
            const std::int64_t season_num = w.season > 0 ? w.season : 1;
            ask("/v1/titles/" + path + "/seasons/" + std::to_string(season_num),
                whileCurrent(first_episode_generation_,
                    [this, path, season_num](int status, const std::string &body, ReplyTime time) {
                        if (status < 200 || status > 299 || !bridge_) return;
                        const auto season = bridge_->decodeSeason(body);
                        if (!season || season->number != season_num || season->episodes.empty()) return;
                        go(std::string(contract::Address::watch) + path + "/" +
                               std::to_string(season_num) + "/" +
                               std::to_string(season->episodes.front().number),
                           time.wall, time.mono);
                    }),
                now_ms, mono_ms);
        }
        break;
    }
    case streams::title::Did::Opened:
        if (const auto *card = st->title.opened()) {
            go(titleAddressFromKey(card->key), now_ms, mono_ms);
        }
        break;
    case streams::title::Did::Nothing:
        break;
    }
}

void App::pressReminder(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    TitlePageState *st = activeTitleState();
    if (!st) return;
    switch (word) {
    case streams::remote::Word::Up:
        if (st->reminder_focus > 0) {
            st->reminder_focus = 0;
            outbox_.needs_redraw = true;
        }
        break;
    case streams::remote::Word::Down:
        if (st->reminder_focus < 1) {
            st->reminder_focus = 1;
            outbox_.needs_redraw = true;
        }
        break;
    case streams::remote::Word::Back:
    case streams::remote::Word::Left:
        st->in_reminder = false;
        outbox_.needs_redraw = true;
        break;
    case streams::remote::Word::Ok:
        if (st->reminder_focus == 0) {
            st->reminded = !st->reminded;
            CoreActionMsg a;
            a.kind = CoreActionMsg::Kind::Command;
            a.command.kind = CoreCommandMsg::Kind::Remind;
            a.command.title = st->detail.key;
            a.command.flag = st->reminded;
            act(std::move(a), now_ms, mono_ms);
            outbox_.needs_redraw = true;
        } else {
            st->in_reminder = false;
            outbox_.needs_redraw = true;
        }
        break;
    case streams::remote::Word::Right:
    default:
        break;
    }
}

void App::pressSearch(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    if (word == streams::remote::Word::Options &&
        search_.zone() == streams::search::Zone::Results) {
        const auto &results = search_.results();
        const int at = search_.result();
        if (at >= 0 && static_cast<std::size_t>(at) < results.size()) {
            go(titleAddressFromKey(results[static_cast<std::size_t>(at)].key), now_ms, mono_ms);
        }
        return;
    }
    if ((word == streams::remote::Word::PageUp || word == streams::remote::Word::PageDown) &&
        search_.zone() == streams::search::Zone::Results) {
        const auto step = (word == streams::remote::Word::PageUp) ? streams::remote::Word::Up
                                                                  : streams::remote::Word::Down;
        bool moved_any = false;
        for (int i = 0; i < 2; ++i) {
            if (search_.press(step, words_, rtl_) == streams::search::Did::Moved) moved_any = true;
            else break;
        }
        if (moved_any) outbox_.needs_redraw = true;
        return;
    }
    const auto did = search_.press(word, words_, rtl_);
    switch (did) {
    case streams::search::Did::Moved:
        outbox_.needs_redraw = true;
        break;
    case streams::search::Did::TextChanged:
        search_.invalidateSuggestions();
        setTimer(kTimerSearchDebounce, kSearchSettleMs);
        outbox_.needs_redraw = true;
        break;
    case streams::search::Did::SearchNow: {
        cancelTimer(kTimerSearchDebounce);
        const std::string trimmed = streams::search::trimQuery(search_.submittedQuery());
        const int rgen = search_.nextSearchGeneration();
        search_.beginLoading();
        ask("/v1/search?q=" + urlEncode(trimmed),
            [this, rgen](int status, const std::string &body, ReplyTime) {
                if (status < 200 || status > 299 || !bridge_) {
                    search_.landFailed(rgen);
                    outbox_.needs_redraw = true;
                    return;
                }
                if (auto scr = bridge_->decodeScreen(body)) {
                    std::vector<streams::place::Feed::Card> cards;
                    std::set<std::string> seen;
                    for (const auto &sec : scr->sections) {
                        if (!sec.tiles.has_value()) continue;
                        for (const auto &t : *sec.tiles) {
                            if (seen.insert(t.title.value).second) {
                                cards.push_back(streams::reading::cardOf(t, config_.screen_wide));
                            }
                        }
                    }
                    search_.landResults(rgen, cards, true);
                    outbox_.needs_redraw = true;
                }
            },
            now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::search::Did::OpenMenu:
        openProfileMenu();
        break;
    case streams::search::Did::OpenNotifications:
        go(std::string(contract::Address::notifications), now_ms, mono_ms);
        break;
    case streams::search::Did::GoTab:
        go(std::string(contract::Address::of(search_.targetTabScreen())), now_ms, mono_ms);
        break;
    case streams::search::Did::GoGenre:
        go(std::string(contract::Address::genre) + search_.targetGenreId(), now_ms, mono_ms);
        break;
    case streams::search::Did::OpenTitle:
        go(titleAddressFromKey(search_.chosenTitleKey()), now_ms, mono_ms);
        break;
    case streams::search::Did::Went:
        back(now_ms, mono_ms);
        break;
    case streams::search::Did::Nothing:
        break;
    }
}

void App::pressNotifications(streams::remote::Word word, std::int64_t now_ms,
                             std::int64_t mono_ms) {
    if (notifications_.leaves(word)) {
        back(now_ms, mono_ms);
        return;
    }
    if (word == streams::remote::Word::Ok) {
        if (notifications_.choose() == streams::notifications::Spot::Chose::Notice) {
            if (const auto *n = notifications_.chosen()) {
                const std::string key = n->key;
                const std::string nid = n->id;
                if (n->unread && bridge_) {
                    notifications_.arrived(notifications_.feed().withRead(nid));
                    const std::string body = bridge_->encodeNotificationRead(nid);
                    sendRequest("POST", "/v1/notifications/read", body,
                                [this](int, const std::string &, ReplyTime) { refreshNotifications(0, 0); },
                                now_ms, mono_ms);
                }
                if (!key.empty()) {
                    go(titleAddressFromKey(key), now_ms, mono_ms);
                }
            }
        }
        return;
    }
    if (word == streams::remote::Word::PageUp || word == streams::remote::Word::PageDown) {
        const auto step = (word == streams::remote::Word::PageUp) ? streams::remote::Word::Up
                                                                  : streams::remote::Word::Down;
        bool moved_any = false;
        for (int i = 0; i < 3; ++i) {
            if (notifications_.press(step)) moved_any = true;
            else break;
        }
        if (moved_any) outbox_.needs_redraw = true;
        return;
    }
    if (notifications_.press(word)) {
        if (!notifications_busy_ && notifications_.wantsMore() &&
            notifications_.feed().more && !notifications_.feed().cursor.empty()) {
            notifications_busy_ = true;
            const std::string cursor = notifications_.feed().cursor;
            ask("/v1/notifications?cursor=" + urlEncode(cursor),
                whileCurrent(notification_feed_generation_,
                [this](int status, const std::string &body, ReplyTime) {
                    notifications_busy_ = false;
                    if (status >= 200 && status <= 299 && bridge_) {
                        if (auto n = bridge_->decodeNotifications(body)) {
                            auto next = streams::reading::notificationsOf(*n, config_.screen_wide);
                            auto merged = notifications_.feed();
                            merged.items.insert(merged.items.end(), next.items.begin(),
                                                next.items.end());
                            merged.cursor = next.cursor;
                            merged.more = next.more;
                            notifications_.arrived(merged);
                            outbox_.needs_redraw = true;
                        }
                    }
                }),
                now_ms, mono_ms);
        }
        outbox_.needs_redraw = true;
    }
}

void App::pressSettings(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    using SD = streams::settings::Settings::Did;
    if ((word == streams::remote::Word::PageUp || word == streams::remote::Word::PageDown) &&
        !settings_.askingStepUp() && !settings_.confirming()) {
        const auto step = (word == streams::remote::Word::PageUp) ? streams::remote::Word::Up
                                                                  : streams::remote::Word::Down;
        bool moved_any = false;
        for (int i = 0; i < 4; ++i) {
            if (settings_.press(step, words_) == SD::Moved) moved_any = true;
            else break;
        }
        if (moved_any) outbox_.needs_redraw = true;
        return;
    }
    const auto did = settings_.press(word, words_);
    switch (did) {
    case SD::Moved:
        outbox_.needs_redraw = true;
        break;
    case SD::Went:
        back(now_ms, mono_ms);
        break;
    case SD::SettingChanged: {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::Command;
        a.command.kind = CoreCommandMsg::Kind::Setting;
        a.command.setting_key = settings_.settingKey();
        a.command.setting_value = settings_.settingValue();
        if (a.command.setting_key == "subtitle_style") {
            const auto &p = settings_.preferences();
            a.command.setting_value = makeSubtitleStyleJson(p);
            watch_sub_style_ =
                streams::settings::subtitlePreviewOf(p.sub_size, p.sub_color, p.sub_bg);
        }
        act(std::move(a), now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case SD::ClearHistory: {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::Command;
        a.command.kind = CoreCommandMsg::Kind::ClearHistory;
        act(std::move(a), now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case SD::RemoveDevice: {
        const std::string dev_id = settings_.pendingDeviceId();
        sendRequest("DELETE", "/v1/devices?id=" + urlEncode(dev_id), std::nullopt,
                    [this](int status, const std::string &, ReplyTime) {
                        if (status == 403) {
                            settings_.requestStepUp();
                        } else if (status < 200 || status > 299) {
                            settings_.refused();
                        }
                        ask("/v1/devices",
                            [this](int st2, const std::string &body2, ReplyTime) {
                                if (st2 >= 200 && st2 <= 299 && bridge_) {
                                    if (auto dl = bridge_->decodeDeviceList(body2)) {
                                        settings_.setDevices(
                                            streams::reading::devicesOf(dl->devices));
                                    }
                                }
                                outbox_.needs_redraw = true;
                            },
                            0, 0);
                        outbox_.needs_redraw = true;
                    },
                    now_ms, mono_ms);
        break;
    }
    case SD::RemoveOtherDevices:
        sendRequest("DELETE", "/v1/devices", std::nullopt,
                    [this](int status, const std::string &, ReplyTime) {
                        if (status == 403) {
                            settings_.requestStepUp();
                        } else if (status < 200 || status > 299) {
                            settings_.refused();
                        }
                        ask("/v1/devices",
                            [this](int st2, const std::string &body2, ReplyTime) {
                                if (st2 >= 200 && st2 <= 299 && bridge_) {
                                    if (auto dl = bridge_->decodeDeviceList(body2)) {
                                        settings_.setDevices(
                                            streams::reading::devicesOf(dl->devices));
                                    }
                                }
                                outbox_.needs_redraw = true;
                            },
                            0, 0);
                        outbox_.needs_redraw = true;
                    },
                    now_ms, mono_ms);
        break;
    case SD::SignOutEverywhere: {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::SignOut;
        a.everywhere = true;
        act(std::move(a), now_ms, mono_ms);
        break;
    }
    case SD::DeleteAccount:
        sendRequest("DELETE", "/v1/account", std::nullopt,
                    [this](int status, const std::string &, ReplyTime) {
                        if (status == 403) {
                            settings_.requestStepUp();
                        } else if (status < 200 || status > 299) {
                            settings_.refused();
                        } else {
                            CoreActionMsg a;
                            a.kind = CoreActionMsg::Kind::SignOut;
                            a.everywhere = true;
                            act(std::move(a), 0, 0);
                        }
                        outbox_.needs_redraw = true;
                    },
                    now_ms, mono_ms);
        break;
    case SD::StepUpSubmitted:
        if (bridge_) {
            const std::string body = bridge_->encodeConfirm(settings_.stepUpPassword());
            settings_.forgetStepUpPassword();
            sendRequest("POST", "/v1/auth/confirm", body,
                        [this](int status, const std::string &, ReplyTime) {
                            if (status < 200 || status > 299) {
                                settings_.refused();
                            }
                            outbox_.needs_redraw = true;
                        },
                        now_ms, mono_ms);
        }
        break;
    case SD::Nothing:
        break;
    }
}

void App::pressHelp(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    const bool was_in_centre = help_.inCentre();
    const bool was_reading = help_.centre().reading();
    const auto did = help_.press(word, words_);
    if (was_reading != help_.centre().reading()) ++help_reading_generation_;
    if (!was_in_centre && help_.inCentre() && !help_.centre().loaded() && !help_.centre().asked()) {
        ask("/v1/help",
            [this](int status, const std::string &body, ReplyTime) {
                if (status >= 200 && status <= 299 && bridge_) {
                    if (auto hh = bridge_->decodeHelpHome(body)) {
                        help_.centre().arrived(streams::reading::helpHomeOf(*hh));
                        outbox_.needs_redraw = true;
                        return;
                    }
                }
                help_.centre().failed();
                outbox_.needs_redraw = true;
            },
            now_ms, mono_ms);
    }

    switch (did) {
    case streams::help::Did::Moved:
        outbox_.needs_redraw = true;
        break;
    case streams::help::Did::Went:
    case streams::help::Did::Leaves:
        back(now_ms, mono_ms);
        break;
    case streams::help::Did::Settings:
        go(std::string(contract::Address::settings), now_ms, mono_ms);
        break;
    case streams::help::Did::Check:
        ++help_check_generation_;
        help_check_start_mono_ms_ = mono_ms;
        ask("/v1/ready",
            whileCurrent(help_check_generation_,
            [this](int status, const std::string &, ReplyTime time) {
                const bool ok = (status >= 200 && status <= 299);
                const std::int64_t took =
                    std::max<std::int64_t>(0, time.mono - help_check_start_mono_ms_);
                help_.checked(ok, took);
                outbox_.needs_redraw = true;
            }),
            now_ms, mono_ms);
        break;
    case streams::help::Did::Reload:
        go(std::string(contract::Address::start), now_ms, mono_ms);
        break;
    case streams::help::Did::Exit:
        outbox_.exit_requested = true;
        break;
    case streams::help::Did::SignOut: {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::SignOut;
        a.everywhere = false;
        act(std::move(a), now_ms, mono_ms);
        break;
    }
    case streams::help::Did::OpenArticle: {
        const std::string slug = help_.centre().readingTarget();
        ask("/v1/help/articles/" + urlEncode(slug),
            whileCurrent(help_reading_generation_,
            [this](int status, const std::string &body, ReplyTime) {
                if (status >= 200 && status <= 299 && bridge_) {
                    if (auto art = bridge_->decodeHelpArticle(body)) {
                        help_.centre().openedDocument(streams::reading::helpArticleOf(*art));
                        outbox_.needs_redraw = true;
                    }
                }
            }),
            now_ms, mono_ms);
        break;
    }
    case streams::help::Did::OpenPolicy: {
        const std::string pid = help_.centre().readingTarget();
        ask("/v1/help/policies/" + urlEncode(pid),
            whileCurrent(help_reading_generation_,
            [this](int status, const std::string &body, ReplyTime) {
                if (status >= 200 && status <= 299 && bridge_) {
                    if (auto pol = bridge_->decodeHelpPolicy(body)) {
                        help_.centre().openedDocument(streams::reading::helpPolicyOf(*pol));
                        outbox_.needs_redraw = true;
                    }
                }
            }),
            now_ms, mono_ms);
        break;
    }
    case streams::help::Did::GoHome:
        go(std::string(contract::Address::home), now_ms, mono_ms);
        break;
    case streams::help::Did::Retry:
        retryCore(now_ms, mono_ms);
        break;
    case streams::help::Did::Nothing:
        if (word == streams::remote::Word::Back) {
            if (!trail_.empty()) {
                back(now_ms, mono_ms);
            } else if (inside_ && here_ != std::string(contract::Address::home)) {
                go(std::string(contract::Address::home), now_ms, mono_ms);
            } else {
                outbox_.back_unhandled = true;
            }
        }
        break;
    }
}

void App::pressWatch(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    if (watch_.report().open()) {
        using RD = streams::watch::ReportPanel::Did;
        switch (watch_.report().press(word)) {
        case RD::Moved:
            outbox_.needs_redraw = true;
            break;
        case RD::Closed:
            closeWatchReport(true, now_ms, mono_ms);
            break;
        case RD::Send:
            if (bridge_) {
                const std::string code = streams::watch::troubleCode(watch_.report().chosen());
                std::string build = "xbox " + config_.version;
                if (build.size() > 80) build.resize(80);
                const std::string body =
                    bridge_->encodeReport(code, build, watchReportDetail());
                ++watch_report_generation_;
                sendRequest("POST", "/v1/reports", body,
                            whileCurrent(watch_report_generation_,
                                         [this](int status, const std::string &, ReplyTime) {
                                             watch_.report().answered(status >= 200 &&
                                                                      status <= 299);
                                             outbox_.needs_redraw = true;
                                         }),
                            now_ms, mono_ms);
                outbox_.needs_redraw = true;
            }
            break;
        case RD::Nothing:
            break;
        }
        return;
    }

    if (watch_episodes_open_ && watch_episodes_.has_value()) {
        const auto ep_did = watch_episodes_->press(word);
        switch (ep_did) {
        case streams::title::Did::Moved:
            fetchWatchEpisodeSeasonIfNeeded(now_ms, mono_ms);
            outbox_.needs_redraw = true;
            break;
        case streams::title::Did::Went:
            closeWatchEpisodes(true, now_ms, mono_ms);
            break;
        case streams::title::Did::Watch: {
            const auto req = watch_episodes_->play();
            if (req.episode && req.known) {
                const std::string path = titlePathFromKey(watch_.play().title);
                closeWatchEpisodes(false, now_ms, mono_ms);
                watch_.resetFocus();
                swap(std::string(contract::Address::watch) + path + "/" +
                         std::to_string(req.season) + "/" + std::to_string(req.number),
                     now_ms, mono_ms);
            }
            break;
        }
        default:
            if (word == streams::remote::Word::Back) {
                closeWatchEpisodes(true, now_ms, mono_ms);
            }
            break;
        }
        return;
    }

    const auto did = watch_.press(word, words_);
    switch (did) {
    case streams::watch::Did::Moved:
        syncWatchControlsTimers(now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    case streams::watch::Did::Went: {
        cancelTimer(kTimerWatchHide);
        cancelTimer(kTimerWatchSeekSettle);
        cancelTimer(kTimerWatchSeekCatchUp);
        cancelTimer(kTimerWatchEnded);
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::Stop;
        act(std::move(a), now_ms, mono_ms);
        back(now_ms, mono_ms);
        break;
    }
    case streams::watch::Did::Toggle: {
        CoreActionMsg a;
        a.kind = watch_.paused() ? CoreActionMsg::Kind::Unpause : CoreActionMsg::Kind::Pause;
        act(std::move(a), now_ms, mono_ms);
        syncWatchControlsTimers(now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::watch::Did::Seek:
        watch_pending_seek_ms_ = static_cast<std::uint64_t>(std::max<std::int64_t>(0, watch_.seekToMs()));
        watch_seek_pending_ = true;
        setTimer(kTimerWatchSeekSettle, streams::watch::SeekSettleMs);
        syncWatchControlsTimers(now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    case streams::watch::Did::Next: {
        const auto &ep = watch_.nextEpisode();
        const std::string path = titlePathFromKey(watch_.play().title);
        swap(std::string(contract::Address::watch) + path + "/" + std::to_string(ep.season) + "/" +
                 std::to_string(ep.episode),
             now_ms, mono_ms);
        break;
    }
    case streams::watch::Did::Rated: {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::Command;
        a.command.kind = CoreCommandMsg::Kind::Rate;
        a.command.title = watch_.play().title;
        if (watch_.hasRating()) {
            a.command.rating = ratingWordFromWatch(watch_.rating());
        }
        act(std::move(a), now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::watch::Did::Track: {
        if (watch_.choseAudio()) {
            CoreActionMsg a;
            a.kind = CoreActionMsg::Kind::SelectAudio;
            a.track = watch_.chosenAudio().id;
            act(std::move(a), now_ms, mono_ms);
        }
        if (watch_.choseText()) {
            CoreActionMsg a;
            a.kind = CoreActionMsg::Kind::SelectText;
            if (watch_.hasChosenText()) {
                a.track = watch_.chosenText().id;
            }
            act(std::move(a), now_ms, mono_ms);
        }
        syncWatchControlsTimers(now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::watch::Did::Rate: {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::SetRate;
        a.rate_percent = static_cast<std::uint32_t>(watch_.chosenRatePercent());
        act(std::move(a), now_ms, mono_ms);
        syncWatchControlsTimers(now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::watch::Did::NextSubtitleFile: {
        CoreActionMsg a;
        a.kind = CoreActionMsg::Kind::NextSubtitleFile;
        act(std::move(a), now_ms, mono_ms);
        syncWatchControlsTimers(now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::watch::Did::Episodes: {
        if (watch_detail_.seasons.empty()) break;
        watch_episodes_resume_ = !watch_.paused();
        if (watch_episodes_resume_) {
            CoreActionMsg a;
            a.kind = CoreActionMsg::Kind::Pause;
            act(std::move(a), now_ms, mono_ms);
        }
        streams::title::Detail ep_detail = watch_detail_;
        if (watch_.play().has_episode) {
            ep_detail.has_resume = true;
            ep_detail.resume_episode = true;
            ep_detail.resume_season = watch_.play().episode.season;
            ep_detail.resume_number = watch_.play().episode.episode;
        }
        watch_episodes_.emplace(ep_detail);
        watch_episodes_open_ = true;
        ++watch_episodes_generation_;
        fetchWatchEpisodeSeasonIfNeeded(now_ms, mono_ms);
        syncWatchControlsTimers(now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::watch::Did::Report: {
        if (!canReportNow()) break;
        watch_report_resume_ = !watch_.paused() && !watch_.failed();
        if (watch_report_resume_) {
            CoreActionMsg a;
            a.kind = CoreActionMsg::Kind::Pause;
            act(std::move(a), now_ms, mono_ms);
        }
        watch_.report().show();
        ++watch_report_generation_;
        syncWatchControlsTimers(now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    }
    case streams::watch::Did::Nothing:
        break;
    }
}

void App::pressProblem(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms) {
    const auto did = problem_.press(word);
    switch (did) {
    case streams::help::Did::GoHome:
        go(std::string(contract::Address::home), now_ms, mono_ms);
        break;
    case streams::help::Did::Retry:
        offline_timer_active_ = true;
        offline_wait_start_mono_ms_ = mono_ms;
        setTimer(kTimerOffline, kOfflineWaitMs);
        swap(here_, now_ms, mono_ms);
        outbox_.needs_redraw = true;
        break;
    case streams::help::Did::Leaves:
        if (!trail_.empty()) {
            back(now_ms, mono_ms);
        } else if (inside_ && here_ != std::string(contract::Address::home)) {
            go(std::string(contract::Address::home), now_ms, mono_ms);
        } else {
            outbox_.back_unhandled = true;
        }
        break;
    default:
        if (word == streams::remote::Word::Back) {
            if (!trail_.empty()) {
                back(now_ms, mono_ms);
            } else if (inside_ && here_ != std::string(contract::Address::home)) {
                go(std::string(contract::Address::home), now_ms, mono_ms);
            } else {
                outbox_.back_unhandled = true;
            }
        }
        break;
    }
}

// ------------------------------------------------------------------------------- Rendering

bool App::animating(std::int64_t mono_ms) const {
    const auto screen = activeScreen();
    if (screen == ActiveScreen::DoorLanding) {
        return door_from_page_ != landing_.page() && mono_ms - door_move_start_mono_ms_ < 320;
    }
    return screen == ActiveScreen::Browse && browse_rise_dir_ != 0 &&
           mono_ms - browse_rise_start_mono_ms_ < paint::Glide::RISE_MS;
}

const streams::scene::Frame &App::render(std::int64_t /*now_ms*/, std::int64_t mono_ms) {
    frame_.reset();
    const ActiveScreen scr = activeScreen();
    ctx_.words = &words_;
    ctx_.server = server_;
    ctx_.language = language_;
    ctx_.brand = brand_;
    ctx_.today = today_;
    ctx_.rtl = (scr == ActiveScreen::Watch) ? false : rtl_;
    ctx_.time_ms = mono_ms;
    ctx_.show_controller_hints = (input_source_ == streams::remote::InputSource::Controller);

    switch (scr) {
    case ActiveScreen::Waiting:
        streams::scene::buildWaitingScene(frame_, waiting_feed_, ctx_);
        break;
    case ActiveScreen::Lost:
        streams::scene::buildLostScene(frame_, server_, words_, &offline_words_, ctx_);
        break;
    case ActiveScreen::DoorLanding: {
        const int elapsed = static_cast<int>(
            std::clamp<std::int64_t>(mono_ms - door_move_start_mono_ms_, 0, 320));
        streams::scene::buildDoorLanding(
            frame_, {&landing_, &door_visuals_, door_from_page_, elapsed, {}}, ctx_);
        break;
    }
    case ActiveScreen::DoorSignIn: {
        std::string_view qr = device_sign_in_.has_value()
                                  ? std::string_view(device_sign_in_->verification_uri_complete)
                                  : std::string_view();
        streams::scene::buildSignInScene(frame_, {&sign_in_, notice_, qr}, ctx_);
        break;
    }
    case ActiveScreen::ProfileGate: {
        const streams::gate::FeatureItem *feat = nullptr;
        if (!gate_feature_profile_.empty()) {
            if (auto it = gate_features_.find(gate_feature_profile_); it != gate_features_.end()) {
                feat = &it->second;
            }
        }
        streams::scene::buildGateScene(frame_, {&gate_, feat, {}}, ctx_);
        break;
    }
    case ActiveScreen::Browse: {
        const BrowsePageState *st = activeBrowseState();
        const int rise_elapsed = static_cast<int>(std::clamp<std::int64_t>(
            mono_ms - browse_rise_start_mono_ms_, 0, paint::Glide::RISE_MS));
        streams::scene::BrowseView bv;
        bv.place = st ? &st->place : nullptr;
        bv.story = active_browse_story_;
        bv.rise_elapsed_ms = rise_elapsed;
        bv.rise_direction = browse_rise_dir_;
        bv.profile_menu = profile_menu_open_ ? &profile_menu_ : nullptr;
        bv.menu_person = profile_menu_open_ ? &profile_menu_person_ : nullptr;
        streams::scene::buildBrowseScene(frame_, bv, ctx_);
        break;
    }
    case ActiveScreen::Empty: {
        const BrowsePageState *st = activeBrowseState();
        const int bar_focus =
            (st && st->place.where() == streams::place::Place::Where::Top) ? st->place.tab() : -1;
        streams::scene::buildEmptyScene(frame_, st ? &st->feed : &waiting_feed_, bar_focus,
                                        empty_message_, ctx_);
        break;
    }
    case ActiveScreen::Title: {
        const TitlePageState *st = activeTitleState();
        if (st) {
            streams::scene::buildTitleScene(
                frame_, {&st->title, st->show_remind_line, st->reminded}, ctx_);
        }
        break;
    }
    case ActiveScreen::Episodes: {
        const TitlePageState *st = activeTitleState();
        if (st) {
            streams::scene::buildEpisodesScene(
                frame_, {&st->detail, const_cast<streams::title::Title &>(st->title).episodes()},
                ctx_);
        }
        break;
    }
    case ActiveScreen::Reminder: {
        const TitlePageState *st = activeTitleState();
        if (st) {
            reminder_coming_words_ =
                streams::days::comingDayWords(st->available_from, language_, {}, today_);
            streams::scene::buildReminderScene(
                frame_,
                {st->detail.name, reminder_coming_words_, st->poster_url, st->reminded,
                 st->reminder_focus},
                ctx_);
        }
        break;
    }
    case ActiveScreen::Search:
        streams::scene::buildSearchScene(frame_, {&search_, has_search_who_ ? &search_who_ : nullptr},
                                         ctx_);
        break;
    case ActiveScreen::Notifications:
        streams::scene::buildNotificationsScene(frame_, {&notifications_}, ctx_);
        break;
    case ActiveScreen::Settings:
        streams::scene::buildSettingsScene(frame_, {&settings_}, ctx_);
        break;
    case ActiveScreen::Help:
        streams::scene::buildHelpScene(frame_, {&help_}, ctx_);
        break;
    case ActiveScreen::Watch:
        streams::scene::buildWatchScene(
            frame_,
            {&watch_, &watch_audio_, &watch_text_, watch_title_logo_, watch_backdrop_,
             watch_sub_style_,
             (watch_episodes_open_ && watch_episodes_.has_value()) ? &watch_detail_ : nullptr,
             (watch_episodes_open_ && watch_episodes_.has_value()) ? &*watch_episodes_ : nullptr},
            ctx_);
        break;
    case ActiveScreen::Problem:
        streams::scene::buildProblemScene(frame_, problem_, words_, ctx_);
        break;
    }
    return frame_;
}

// ------------------------------------------------------------------------------- Helpers

std::optional<contract::Profile> App::currentProfileContract() const {
    if (active_profile_.has_value()) {
        for (const auto &p : profiles_) {
            if (p.id == *active_profile_) return p;
        }
    }
    if (!profiles_.empty()) return profiles_.front();
    return std::nullopt;
}

streams::gate::Person App::currentGatePerson() const {
    if (auto p = currentProfileContract()) {
        return streams::reading::personOf(*p, server_);
    }
    return streams::gate::Person{};
}

std::string App::titlePathFromKey(std::string_view key) const {
    std::string out(key);
    std::replace(out.begin(), out.end(), ':', '/');
    return out;
}

std::string App::titleAddressFromKey(std::string_view key) const {
    std::string slug(key);
    std::replace(slug.begin(), slug.end(), ':', '-');
    return std::string(contract::Address::title) + slug;
}

std::string App::watchAddressFromKey(std::string_view key) const {
    return std::string(contract::Address::watch) + titlePathFromKey(key);
}

std::string App::urlEncode(std::string_view raw) {
    static constexpr char kHex[] = "0123456789ABCDEF";
    std::string out;
    out.reserve(raw.size() * 3);
    for (unsigned char c : raw) {
        const bool safe = (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') ||
                          (c >= '0' && c <= '9') || c == '-' || c == '_' || c == '.' || c == '~';
        if (safe) {
            out.push_back(static_cast<char>(c));
        } else {
            out.push_back('%');
            out.push_back(kHex[(c >> 4) & 0x0F]);
            out.push_back(kHex[c & 0x0F]);
        }
    }
    return out;
}

void App::updateTodayFromNowMs(std::int64_t now_ms) {
    if (now_ms <= 0) return;
    const std::time_t secs = static_cast<std::time_t>(now_ms / 1000);
    std::tm tm_utc{};
#if defined(_WIN32)
    gmtime_s(&tm_utc, &secs);
#else
    gmtime_r(&secs, &tm_utc);
#endif
    char buf[16];
    const int n = std::snprintf(buf, sizeof(buf), "%04d-%02d-%02d", tm_utc.tm_year + 1900,
                                tm_utc.tm_mon + 1, tm_utc.tm_mday);
    if (n > 0) {
        today_.assign(buf, static_cast<std::size_t>(n));
    }
}

} // namespace streams::app
