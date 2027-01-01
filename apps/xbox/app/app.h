// The complete Xbox app controller in plain C++20 (no Windows or macOS headers).
//
// Owns the core bridge, all screen state machines, per-page focus memory, back stack, timers,
// interface words (with `{brand}` substitution and RTL flag), and a single reusable `scene::Frame`.
// Mirrors `apps/android/core/.../Host.kt` and `apps/android/surfaces/tv/.../app/Television.kt` +
// each screen's host: same screen order, same refusals, same back behaviour, same focus kept on
// return, and right-to-left mirroring everywhere except Watch.
#ifndef STREAMS_XBOX_APP_H
#define STREAMS_XBOX_APP_H

#include <cstdint>
#include <deque>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <vector>

#include "../scene/browse_scene.h"
#include "../scene/door_scene.h"
#include "../scene/episodes_scene.h"
#include "../scene/gate_scene.h"
#include "../scene/help_scene.h"
#include "../scene/notifications_scene.h"
#include "../scene/scene.h"
#include "../scene/search_scene.h"
#include "../scene/settings_scene.h"
#include "../scene/status_scene.h"
#include "../scene/title_scene.h"
#include "../scene/watch_scene.h"
#include "../surfaces/remote/door.h"
#include "../surfaces/remote/gate.h"
#include "../surfaces/remote/help.h"
#include "../surfaces/remote/notifications.h"
#include "../surfaces/remote/place.h"
#include "../surfaces/remote/reading.h"
#include "../surfaces/remote/remote.h"
#include "../surfaces/remote/search.h"
#include "../surfaces/remote/settings.h"
#include "../surfaces/remote/title.h"
#include "../surfaces/remote/watch.h"
#include "protocol.h"

namespace streams::app {

enum class ActiveScreen : std::uint8_t {
    Waiting,
    Lost,
    DoorLanding,
    DoorSignIn,
    ProfileGate,
    Browse,
    Empty,
    Title,
    Episodes,
    Reminder,
    Search,
    Notifications,
    Settings,
    Help,
    Watch,
    Problem,
};

class App {
public:
    explicit App(std::unique_ptr<ICoreBridge> bridge);
    ~App();

    App(const App &) = delete;
    App &operator=(const App &) = delete;

    // Starts the app with the host's configuration and current clocks.
    bool start(const AppConfig &config, std::int64_t now_ms, std::int64_t mono_ms);

    // Shuts down cleanly and closes the core handle.
    void stop();

    // Inputs from the host.
    void press(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void press(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms,
               streams::remote::InputSource source);
    void setInputSource(streams::remote::InputSource source);
    streams::remote::InputSource inputSource() const { return input_source_; }
    bool controllerHintsVisible() const {
        return input_source_ == streams::remote::InputSource::Controller;
    }
    void onTimer(std::uint64_t timer_id, std::int64_t now_ms, std::int64_t mono_ms);
    void onHttpDone(const std::string &id, int status,
                    const std::map<std::string, std::string> &headers, const std::string &body,
                    std::int64_t now_ms, std::int64_t mono_ms);
    void onHttpFailed(const std::string &id, const std::string &reason, std::int64_t now_ms,
                      std::int64_t mono_ms);
    void onStoreDone(const std::string &id, const std::optional<std::string> &value,
                     const std::vector<std::string> &keys, bool cancelled, std::int64_t now_ms,
                     std::int64_t mono_ms);
    void onSecretDone(const std::string &id, const std::optional<std::string> &value,
                      bool unsupported, std::int64_t now_ms, std::int64_t mono_ms);
    void onPlayerEvent(std::uint32_t generation, const PlayerEvent &event, std::int64_t now_ms,
                       std::int64_t mono_ms);
    void onNetwork(bool online, std::int64_t now_ms, std::int64_t mono_ms);
    void onVisibility(bool visible, std::int64_t now_ms, std::int64_t mono_ms);
    // Console lifecycle (Xbox Home / Quick Resume):
    // https://learn.microsoft.com/en-us/windows/uwp/launch-resume/handle-app-suspend
    // https://learn.microsoft.com/en-us/windows/uwp/launch-resume/resume-an-app
    void onSuspend(std::int64_t now_ms, std::int64_t mono_ms);
    void onResume(std::int64_t now_ms, std::int64_t mono_ms);

    // System Media Transport Controls commands (Xbox media remote & Guide overlay):
    // https://learn.microsoft.com/en-us/windows/uwp/audio-video-camera/system-media-transport-controls
    void onMediaControl(MediaControlCmd cmd, std::int64_t now_ms, std::int64_t mono_ms);

    // Console navigation sound preference (off when console UI sounds are muted).
    void setSoundEnabled(bool enabled) { sound_enabled_ = enabled; }
    bool soundEnabled() const { return sound_enabled_; }

    static constexpr std::int64_t kResumeStaleMs = 5 * 60 * 1000; // 5 minutes fallback TTL

    // Builds and returns the current frame into the single reusable `scene::Frame` buffer.
    // Focus movement on Browse performs zero heap allocations.
    const streams::scene::Frame &render(std::int64_t now_ms, std::int64_t mono_ms);

    // Outgoing host work produced since the last `takeOutbox()` / `clearOutbox()`.
    const Outbox &outbox() const { return outbox_; }
    Outbox &outbox() { return outbox_; }
    void clearOutbox() { outbox_.clear(); }

    // Inspection accessors for tests, hosts, and diagnostics.
    ActiveScreen activeScreen() const;
    bool animating(std::int64_t mono_ms) const;
    bool isRtl() const { return rtl_; }
    const std::string &language() const { return language_; }
    const std::string &brand() const { return brand_; }
    const std::string &server() const { return server_; }
    const std::string &here() const { return here_; }
    const std::string &notice() const { return notice_; }
    const std::map<std::string, std::string> &words() const { return words_; }
    const std::optional<CoreRoute> &route() const { return route_; }
    const std::optional<std::string> &activeProfile() const { return active_profile_; }
    const streams::place::Place *currentBrowsePlace() const;
    const streams::title::Title *currentTitle() const;
    const streams::watch::Watch &watch() const { return watch_; }
    const streams::search::Search &search() const { return search_; }
    const streams::door::Landing &landing() const { return landing_; }
    const streams::door::SignIn &signIn() const { return sign_in_; }
    const streams::gate::Gate &gate() const { return gate_; }
    /// True while the profile picker stands in place of every page: after time away, until answered.
    bool asksWho() const { return gate_asks_ && !profiles_.empty(); }
    const streams::settings::Settings &settings() const { return settings_; }
    const streams::help::GetHelp &help() const { return help_; }
    const streams::notifications::Spot &notifications() const { return notifications_; }
    bool profileMenuOpen() const { return profile_menu_open_; }
    const streams::gate::ProfileMenu &profileMenu() const { return profile_menu_; }
    bool videoActive() const { return activeScreen() == ActiveScreen::Watch; }
    bool watchOverlayOpen() const {
        return watch_.panel().open() || watch_episodes_open_ || watch_.report().open();
    }

    // Media manners (plain C++20 policy queried by the thin host):
    //  * `keepScreenAwake()` is true ONLY while Watch is actively playing (never while paused,
    //    failed, suspended, or on menus).
    //  * `desiredDisplayMode()` requests HDMI HDR/refresh & HDCP during active Watch and resets
    //    to `active = false` on exit or suspend so the host restores the console's mode.
    //  * `mediaControlState()` mirrors playback state and title metadata to SMTC.
    bool keepScreenAwake() const;
    DisplayModeRequest desiredDisplayMode() const;
    MediaControlState mediaControlState() const;

private:
    struct ReplyTime {
        std::int64_t wall;
        std::int64_t mono;
    };
    using AskReply = std::function<void(int status, const std::string &body, ReplyTime time)>;
    static AskReply whileCurrent(const std::uint64_t &generation, AskReply reply);

    struct InFlightHttp {
        std::string path;
        bool to_screen = false;
        bool carried_token = false;
        std::uint64_t session = 0;
        std::uint64_t route = 0;
    };

    struct ScreenAnswer {
        contract::Screen page;
        std::int64_t loaded_wall_ms = 0;
    };

    struct BrowsePageState {
        streams::place::Feed feed;
        streams::place::Place place;
        std::string from_cursor;
        std::string next_cursor;
        bool page_busy = false;
        std::uint64_t pagination_generation = 0;
        std::vector<contract::Section> extra_sections;
        std::map<std::string, std::vector<contract::Tile>> row_extra_tiles;
        std::map<std::string, std::string> row_cursor;
        std::set<std::string> row_busy;
        std::string current_screen;
        std::string current_genre;

        BrowsePageState() : place(feed, 0) {}
    };

    struct TitlePageState {
        streams::title::Detail detail;
        streams::title::Title title;
        bool show_remind_line = false;
        bool reminded = false;
        bool in_reminder = false;
        int reminder_focus = 0;
        std::string available_from;
        std::string poster_url;
        std::int64_t fetched_season = 0;
        bool season_busy = false;

        TitlePageState() : title(detail, paint::Grid::ACROSS) {}
    };

    // Core stepping & effect execution (`Host.kt`).
    bool openCore(std::int64_t now_ms, std::int64_t mono_ms);
    void retryCore(std::int64_t now_ms, std::int64_t mono_ms);
    void deliver(std::vector<CoreEventMsg> events, std::int64_t now_ms, std::int64_t mono_ms);
    void deliverOne(CoreEventMsg event, std::int64_t now_ms, std::int64_t mono_ms);
    void applyOut(const CoreOutMsg &out, std::int64_t now_ms, std::int64_t mono_ms);
    void applyView(const CoreView &view, std::int64_t now_ms, std::int64_t mono_ms);
    void performEffect(const CoreEffect &effect, std::int64_t now_ms, std::int64_t mono_ms);
    bool wantsScreenReply(const std::string &id, const InFlightHttp &info) const;
    void clearProfileData();
    void keepScreenBody(const std::string &path, const std::string &body, std::int64_t now_ms,
                        std::int64_t mono_ms);

    // Navigation & shell helpers.
    void go(const std::string &address, std::int64_t now_ms, std::int64_t mono_ms);
    void swap(const std::string &address, std::int64_t now_ms, std::int64_t mono_ms);
    void back(std::int64_t now_ms, std::int64_t mono_ms);
    void act(CoreActionMsg action, std::int64_t now_ms, std::int64_t mono_ms);
    void ask(const std::string &path, AskReply reply, std::int64_t now_ms, std::int64_t mono_ms);
    void sendRequest(const std::string &method, const std::string &path,
                     const std::optional<std::string> &body, AskReply reply, std::int64_t now_ms,
                     std::int64_t mono_ms);

    // Timers.
    void setTimer(std::uint64_t id, std::int64_t delay_ms);
    void cancelTimer(std::uint64_t id);

    // Words & language.
    void fetchWords(const std::string &lang, const std::string &brand_name, std::int64_t now_ms,
                    std::int64_t mono_ms);
    void applyStrings(const contract::Strings &strings, const std::string &brand_name);
    void matchProfileLanguage(std::int64_t now_ms, std::int64_t mono_ms);
    void refreshNotifications(std::int64_t now_ms, std::int64_t mono_ms);

    // Route transitions & per-screen loaders.
    void onRouteChanged(std::int64_t now_ms, std::int64_t mono_ms);
    void syncBrowsePage(std::int64_t now_ms, std::int64_t mono_ms);
    void maybeFetchBrowsePagination(std::int64_t now_ms, std::int64_t mono_ms);
    void scheduleBrowseDetail(std::int64_t now_ms, std::int64_t mono_ms);
    void fetchBrowseDetailNow(std::int64_t now_ms, std::int64_t mono_ms);
    void syncTitlePage(std::int64_t now_ms, std::int64_t mono_ms);
    void hideFromContinueWatching(const std::string &title_key);
    void fetchSeasonIfNeeded(TitlePageState &state, std::int64_t now_ms, std::int64_t mono_ms);
    void syncGateState(std::int64_t now_ms, std::int64_t mono_ms);
    void fetchGateFeature(const std::string &profile_id, std::int64_t now_ms, std::int64_t mono_ms);
    void enterSearchScreen(std::int64_t now_ms, std::int64_t mono_ms);
    void runSearchFetch(std::int64_t now_ms, std::int64_t mono_ms);
    void enterNotificationsScreen(std::int64_t now_ms, std::int64_t mono_ms);
    void enterSettingsScreen(std::int64_t now_ms, std::int64_t mono_ms);
    void enterHelpScreen(std::int64_t now_ms, std::int64_t mono_ms);
    void enterWatchScreen(std::int64_t now_ms, std::int64_t mono_ms);
    void fetchWatchSubtitlesIfNeeded(std::int64_t now_ms, std::int64_t mono_ms);
    void fetchWatchEpisodeSeasonIfNeeded(std::int64_t now_ms, std::int64_t mono_ms);
    void closeWatchEpisodes(bool resume_playback, std::int64_t now_ms, std::int64_t mono_ms);
    bool canReportNow() const;
    std::string watchReportDetail() const;
    void closeWatchReport(bool resume_playback, std::int64_t now_ms, std::int64_t mono_ms);
    void syncWatchControlsTimers(std::int64_t now_ms, std::int64_t mono_ms);
    void openProfileMenu();
    void closeProfileMenu();
    void updateTodayFromNowMs(std::int64_t now_ms);

    // Input dispatchers per screen.
    void pressLost(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressDoorLanding(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressDoorSignIn(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressProfileGate(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressProfileMenu(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressBrowse(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressTitle(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressReminder(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressSearch(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressNotifications(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressSettings(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressHelp(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressWatch(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);
    void pressProblem(streams::remote::Word word, std::int64_t now_ms, std::int64_t mono_ms);

    // Helpers.
    std::string currentBrowseScreenName() const;
    std::string currentBrowsePageKey() const;
    BrowsePageState *activeBrowseState();
    const BrowsePageState *activeBrowseState() const;
    TitlePageState *activeTitleState();
    const TitlePageState *activeTitleState() const;
    std::optional<contract::Profile> currentProfileContract() const;
    streams::gate::Person currentGatePerson() const;
    std::string titlePathFromKey(std::string_view key) const;
    std::string titleAddressFromKey(std::string_view key) const;
    std::string watchAddressFromKey(std::string_view key) const;
    static std::string urlEncode(std::string_view raw);
    void buildBrowseStoryFromDetail(const contract::TitleDetail &detail,
                                    streams::scene::BrowseStory &out) const;

    std::unique_ptr<ICoreBridge> bridge_;
    AppConfig config_;
    bool started_ = false;
    bool core_open_ = false;
    bool suspended_ = false;
    bool watch_hdr_ = false;
    bool sound_enabled_ = true;
    streams::remote::InputSource input_source_ = streams::remote::InputSource::Remote;
    std::int64_t suspended_at_wall_ms_ = 0;

    // Core session & view state (`Seen`).
    std::string server_;
    std::string brand_;
    std::string language_ = "en";
    std::string matched_language_;
    std::string support_email_;
    std::string today_;
    bool rtl_ = false;
    bool accounts_required_ = true;
    int profiles_max_ = streams::gate::DefaultProfilesMax;
    int profile_name_max_ = streams::gate::DefaultNameMax;
    int pin_digits_ = streams::gate::DefaultPinDigits;

    std::optional<CoreRoute> route_;
    std::optional<CoreDeviceSignIn> device_sign_in_;
    std::optional<contract::PlayView> play_view_;
    std::map<std::string, ScreenAnswer> screen_answers_;
    const ScreenAnswer *screen_answer_ = nullptr;
    std::optional<contract::TitleDetail> detail_;
    std::vector<contract::NavItem> nav_;
    std::vector<contract::Profile> profiles_;
    std::optional<std::string> active_profile_;
    std::optional<std::string> session_scope_;
    std::string session_user_;
    std::uint64_t session_generation_ = 0;
    std::uint64_t route_generation_ = 0;
    std::uint64_t language_generation_ = 0;
    std::uint64_t notification_count_generation_ = 0;
    std::uint64_t notification_feed_generation_ = 0;
    std::uint64_t help_reading_generation_ = 0;
    std::uint64_t help_check_generation_ = 0;
    std::uint64_t subtitle_file_generation_ = 0;
    std::uint64_t first_episode_generation_ = 0;
    std::uint64_t watch_episodes_generation_ = 0;
    std::uint64_t watch_report_generation_ = 0;
    std::map<std::string, std::string> words_;
    std::map<std::string, std::string> offline_words_;
    std::string notice_;
    std::uint64_t notices_count_ = 0;
    int unread_notifications_ = 0;

    // Navigation trail (`Host.kt:trail` + `here`).
    std::vector<std::string> trail_;
    std::string here_ = "/";
    bool inside_ = false;
    /// The core's own word that who is watching is asked again (`View.gate`).
    bool gate_asks_ = false;

    // Core step queue, pending requests, timers.
    std::deque<CoreEventMsg> queue_;
    bool delivering_ = false;
    std::uint64_t ask_seq_ = 0;
    std::map<std::string, AskReply> waiting_;
    std::map<std::string, InFlightHttp> in_flight_http_;
    std::map<std::string, std::string> latest_screen_request_;
    std::set<std::string> retrying_;
    std::map<std::uint64_t, std::string> core_effect_timers_;
    std::uint64_t next_core_timer_id_ = kTimerCoreEffectBase;
    std::int64_t last_touch_mono_ms_ = -kTouchEveryMs;
    bool lost_ = false;
    bool lost_timer_active_ = false;
    bool offline_timer_active_ = false;
    std::int64_t offline_wait_start_mono_ms_ = 0;

    // Screen state machines & per-page focus memory (`LocalPages`).
    streams::door::Landing landing_;
    std::vector<streams::scene::DoorCardVisual> door_visuals_;
    int door_from_page_ = 0;
    std::int64_t door_move_start_mono_ms_ = 0;
    bool door_trending_loaded_ = false;
    streams::door::SignIn sign_in_;

    streams::gate::Gate gate_{{}, streams::gate::DefaultProfilesMax, streams::gate::DefaultPinDigits,
                              false};
    std::map<std::string, streams::gate::FeatureItem> gate_features_;
    std::string gate_feature_profile_;
    std::set<std::string> gate_feature_busy_;
    bool gate_meta_loaded_ = false;
    std::uint64_t gate_step_generation_ = 0;
    std::uint64_t gate_edit_generation_ = 0;

    std::map<std::string, BrowsePageState> browse_pages_;
    std::string active_browse_key_;
    BrowsePageState *active_browse_ptr_ = nullptr; // Cached for zero-alloc focus moves.
    int browse_rise_dir_ = 0;
    std::int64_t browse_rise_start_mono_ms_ = 0;
    std::map<std::string, streams::scene::BrowseStory> browse_detail_cache_;
    std::string pending_browse_detail_key_;
    std::string active_story_key_;
    const streams::scene::BrowseStory *active_browse_story_ = nullptr;
    streams::place::Feed waiting_feed_;

    bool profile_menu_open_ = false;
    streams::gate::ProfileMenu profile_menu_{streams::gate::Person{}, {}, true};
    streams::gate::Person profile_menu_person_;

    std::map<std::string, TitlePageState> title_pages_;
    std::string active_title_key_;
    TitlePageState *active_title_ptr_ = nullptr;

    streams::search::Search search_;
    bool search_offered_loaded_ = false;
    streams::place::Feed::Who search_who_;
    bool has_search_who_ = false;

    streams::notifications::Spot notifications_;
    std::string notifications_profile_;
    bool notifications_busy_ = false;

    streams::settings::Settings settings_{"en"};
    std::string settings_profile_;
    std::vector<streams::settings::Language> cached_languages_;
    bool settings_loaded_ = false;

    streams::help::GetHelp help_;
    bool help_loaded_ = false;
    std::int64_t help_check_start_mono_ms_ = 0;

    streams::watch::Play watch_play_;
    streams::watch::Watch watch_{watch_play_};
    std::vector<streams::watch::Track> watch_audio_;
    std::vector<streams::watch::Track> watch_text_;
    std::string watch_title_logo_;
    std::string watch_backdrop_;
    std::string watch_loaded_subtitle_file_;
    streams::settings::SubtitlePreviewSpec watch_sub_style_{};
    std::uint64_t watch_pending_seek_ms_ = 0;
    bool watch_seek_pending_ = false;
    bool watch_last_shown_ = true;
    std::uint32_t watch_generation_ = 0;
    streams::title::Detail watch_detail_;
    std::optional<streams::title::Episodes> watch_episodes_;
    std::map<std::int64_t, std::vector<streams::title::Episode>> watch_episodes_seasons_;
    bool watch_episodes_open_ = false;
    bool watch_episodes_resume_ = false;
    bool watch_report_resume_ = false;

    streams::help::Problem problem_{streams::help::ProblemKind::Offline};

    // Reusable scene buffer & outbox (zero heap allocations during focus moves).
    streams::scene::Frame frame_;
    streams::scene::Context ctx_;
    Outbox outbox_;
    std::string empty_message_;
    std::string reminder_coming_words_;
};

} // namespace streams::app

#endif // STREAMS_XBOX_APP_H
