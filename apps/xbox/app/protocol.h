// Platform-free protocol types for the Xbox app controller (`apps/xbox/app/`).
//
// Plain C++20, zero Windows or macOS headers. Defines the structured inputs, outputs, and core
// boundary interface so the whole app can be driven identically by the Windows UWP host, the macOS
// preview host, and deterministic unit tests.
#ifndef STREAMS_XBOX_APP_PROTOCOL_H
#define STREAMS_XBOX_APP_PROTOCOL_H

#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "Contract.hpp"
#include "../surfaces/remote/gate.h"
#include "../surfaces/remote/watch.h"
#include "sound.h"

namespace streams::app {

// Fixed timer identifiers owned by the app controller (never heap-allocated).
inline constexpr std::uint64_t kTimerCoreWake = 1;
inline constexpr std::uint64_t kTimerLost = 2;
inline constexpr std::uint64_t kTimerOffline = 3;
inline constexpr std::uint64_t kTimerBrowseDetail = 4;
inline constexpr std::uint64_t kTimerSearchDebounce = 5;
inline constexpr std::uint64_t kTimerWatchHide = 6;
inline constexpr std::uint64_t kTimerWatchSeekSettle = 7;
inline constexpr std::uint64_t kTimerWatchSeekCatchUp = 8;
inline constexpr std::uint64_t kTimerWatchEnded = 9;
// Core-emitted `Effect::Timer` ids start here so they never collide with app timers.
inline constexpr std::uint64_t kTimerCoreEffectBase = 1000;

// Timing constants mirroring Android TV (`Host.kt`, `Lost.kt`, `Problem.kt`, `Browse.kt`, `Search.kt`, `Watch.kt`).
inline constexpr std::int64_t kWakeCapMs = 60000;
inline constexpr std::int64_t kTouchEveryMs = 10000;
inline constexpr std::int64_t kLostAfterMs = 16000;
inline constexpr std::int64_t kOfflineWaitMs = 8000;
inline constexpr std::int64_t kBrowseDetailSettleMs = 240;
inline constexpr std::int64_t kSearchSettleMs = 350;

// Configuration provided once by the host at startup.
struct AppConfig {
    std::string server;
    std::string app = "xbox";
    std::string version = "0.1.0";
    std::string os = "xbox";
    std::string device_class = "tv";
    std::string form = "tv";
    std::string device_name = "Xbox";
    std::string device_model = "Xbox";
    std::string software_version = "Xbox OS";
    std::string seed;
    std::string initial_language = "en";
    std::string brand_name;
    std::map<std::string, std::string> offline_words;
    int screen_wide = 1920;
    bool can_exit = true;
};

// ------------------------------------------------------------------------------- Host Output Ops

struct HttpRequest {
    std::string id;
    std::string method;
    std::string path;
    std::map<std::string, std::string> headers;
    std::string body;
    std::uint32_t deadline_ms = 15000;
    bool to_screen = false;
};

struct StoreOp {
    enum class Kind : std::uint8_t { Get, Put, Delete, List };

    Kind kind = Kind::Get;
    std::string id;
    std::string key;
    std::string value;
};

struct SecretOp {
    enum class Kind : std::uint8_t { Get, Put, Delete };

    Kind kind = Kind::Get;
    std::string id;
    std::string name;
    std::string value;
};

struct TimerOp {
    enum class Kind : std::uint8_t { Set, Cancel };

    Kind kind = Kind::Set;
    std::uint64_t id = 0;
    std::int64_t delay_ms = 0;
};

struct PlayerOp {
    enum class Kind : std::uint8_t {
        Open,
        Play,
        Pause,
        Seek,
        Rate,
        Volume,
        SelectAudio,
        SelectText,
        Close,
        SetSubtitleLift,
        SetSubtitleLook,
    };

    Kind kind = Kind::Close;
    std::string url;
    std::map<std::string, std::string> headers;
    std::uint64_t start_at_ms = 0;
    std::uint32_t generation = 0;
    std::uint32_t max_height = 0;
    std::uint32_t max_bitrate = 0;
    std::uint64_t to_ms = 0;
    std::uint32_t percent = 100;
    std::optional<std::string> track;
    float lift_share = 0.0f;
    int subtitle_size = 1;
    std::string subtitle_color = "#ffffff";
    std::string subtitle_background = "none";
};

// Outgoing commands produced by one or more inputs. `clear()` preserves capacities for zero-alloc
// focus movement.
struct Outbox {
    std::vector<HttpRequest> http;
    std::vector<StoreOp> store;
    std::vector<SecretOp> secret;
    std::vector<TimerOp> timers;
    std::vector<PlayerOp> player;
    bool exit_requested = false;
    bool back_unhandled = false;
    bool needs_redraw = false;
    SoundCue sound = SoundCue::None;

    void clear() {
        http.clear();
        store.clear();
        secret.clear();
        timers.clear();
        player.clear();
        exit_requested = false;
        back_unhandled = false;
        needs_redraw = false;
        sound = SoundCue::None;
    }

    void reserveTypical() {
        http.reserve(16);
        store.reserve(16);
        secret.reserve(8);
        timers.reserve(16);
        player.reserve(8);
    }
};

// ------------------------------------------------------------------------------- Host Input Events

// System Media Transport Controls commands from the Xbox media remote or console Guide:
// https://learn.microsoft.com/en-us/windows/uwp/audio-video-camera/system-media-transport-controls
enum class MediaControlCmd : std::uint8_t {
    Play,
    Pause,
    PlayPause,
    Stop,
    SkipForward,
    SkipBack,
    Next,
    Previous,
};

// Desired HDMI display & HDCP content-protection state driven purely by active playback.
// Restored (`active = false`) on Watch exit and console suspend:
// https://learn.microsoft.com/en-us/uwp/api/windows.graphics.display.core.hdmidisplayinformation
// https://learn.microsoft.com/en-us/uwp/api/windows.media.protection.hdcpsession
struct DisplayModeRequest {
    bool active = false;
    bool hdr = false;
    double refresh_hz = 0.0; // 0.0 = keep console default; e.g. 24.0 / 50.0 / 60.0
    bool hdcp_required = false;

    bool operator==(const DisplayModeRequest &o) const {
        return active == o.active && hdr == o.hdr && refresh_hz == o.refresh_hz &&
               hdcp_required == o.hdcp_required;
    }
    bool operator!=(const DisplayModeRequest &o) const { return !(*this == o); }
};

// Playback metadata & transport status mirrored to SystemMediaTransportControls.
struct MediaControlState {
    bool active = false;
    bool playing = false;
    bool can_seek = false;
    bool can_next = false;
    std::string title;

    bool operator==(const MediaControlState &o) const {
        return active == o.active && playing == o.playing && can_seek == o.can_seek &&
               can_next == o.can_next && title == o.title;
    }
    bool operator!=(const MediaControlState &o) const { return !(*this == o); }
};

struct PlayerEvent {
    enum class Kind : std::uint8_t { FirstFrame, Position, Stalled, Ended, Tracks, Error };

    Kind kind = Kind::FirstFrame;
    std::uint64_t time_ms = 0;
    bool has_duration = false;
    std::uint64_t duration_ms = 0;
    bool has_video_width = false;
    std::uint32_t video_width = 0;
    bool has_picture = false;
    bool picture = true;
    std::vector<streams::watch::Track> audio;
    std::vector<streams::watch::Track> text;
    std::string error_class; // "network", "media", "drm", "unknown"
};

// ------------------------------------------------------------------------------- Core Boundary Messages

struct CoreConfigMsg {
    std::string contract_date; // YYYY-MM-DD (wire_version)
    std::string device_class = "tv";
    std::string form = "tv";
    std::string mode = "local";
    std::string app = "xbox";
    std::string version = "0.1.0";
    std::string os = "xbox";
    std::string seed;
};

struct CoreCommandMsg {
    enum class Kind : std::uint8_t { List, Rate, Hide, ClearHistory, Setting, Remind };

    Kind kind = Kind::List;
    std::string title;
    bool flag = false; // in_list or remind on
    std::optional<std::string> rating; // "down", "up", "love"
    std::string setting_key;
    std::string setting_value;
};

struct CoreActionMsg {
    enum class Kind : std::uint8_t {
        SignIn,
        DeviceSignIn,
        DeviceSignInStop,
        SignOut,
        EnterProfile,
        Play,
        Pause,
        Unpause,
        Seek,
        SelectAudio,
        SelectText,
        NextSubtitleFile,
        SetRate,
        Stop,
        Command,
        Request,
    };

    Kind kind = Kind::Pause;
    std::string email;
    std::string password;
    std::string device_name;
    bool everywhere = false;
    std::string profile;
    std::optional<std::string> pin;
    std::string title;
    bool has_episode = false;
    std::int64_t season = 0;
    std::int64_t episode = 0;
    std::uint64_t to_ms = 0;
    std::optional<std::string> track;
    std::uint32_t rate_percent = 100;
    CoreCommandMsg command;
    std::string req_method;
    std::string req_path;
    std::optional<std::string> req_body;
};

struct CoreEventMsg {
    enum class Kind : std::uint8_t {
        HttpDone,
        HttpFailed,
        StoreDone,
        SecretDone,
        TimerFired,
        Unsupported,
        Cancelled,
        Visibility,
        Network,
        Activity,
        Address,
        Action,
        Driver,
    };

    std::string id;
    Kind kind = Kind::Activity;

    // HttpDone
    std::uint32_t status = 0;
    std::map<std::string, std::string> headers;
    std::optional<std::string> body;

    // HttpFailed
    std::string fail_reason; // "offline", "timeout", "refused", "tls", "other"

    // StoreDone / SecretDone
    std::optional<std::string> bytes_value;
    std::vector<std::string> keys;

    // Visibility / Network
    bool flag = false;

    // Address
    std::string address;

    // Action
    CoreActionMsg action;

    // Driver
    std::uint32_t driver_generation = 0;
    PlayerEvent driver_event;
};

struct CoreInMsg {
    std::string contract_date;
    std::uint64_t now_ms = 0;
    std::uint64_t mono_ms = 0;
    std::vector<CoreEventMsg> events;
};

struct CoreRoute {
    std::string target; // "wait", "start", "sign_in", "profiles", "home", "kids_home", "screen", "title", "watch", "not_found", "upgrade"
    std::optional<std::string> screen;
    std::optional<std::string> genre;
    std::optional<std::string> title;
    bool has_episode = false;
    std::int64_t season = 0;
    std::int64_t episode = 0;
    std::optional<std::string> next;
    std::optional<std::string> code;

    bool operator==(const CoreRoute &other) const {
        return target == other.target && screen == other.screen && genre == other.genre &&
               title == other.title && has_episode == other.has_episode && season == other.season &&
               episode == other.episode;
    }
    bool operator!=(const CoreRoute &other) const { return !(*this == other); }
};

struct CoreSession {
    std::string state; // "signed_out", "signed_in", "ending"
    std::string user_id;
    std::string email;
    std::uint64_t expires_at_ms = 0;
    std::optional<std::string> profile;
    std::optional<std::string> scope;
    std::optional<std::string> ended;
};

struct CoreDeviceSignIn {
    std::string state; // "waiting", "ready", "denied", "expired", "off"
    std::string user_code;
    std::string verification_uri;
    std::string verification_uri_complete;
    std::uint32_t expires_in = 0;
};

struct CoreView {
    std::optional<CoreSession> session;
    std::optional<CoreDeviceSignIn> device_sign_in;
    std::optional<CoreRoute> route;
    std::optional<bool> gate_ask;
    std::optional<contract::PlayView> play;
    std::optional<std::vector<contract::Profile>> profiles;
    std::optional<contract::Hello> hello;
};

struct CoreEffect {
    enum class Kind : std::uint8_t {
        Http,
        Store,
        Secret,
        Timer,
        Player,
        ViewNotice,
        ViewBody,
        Open,
        Log,
        Transfer,
        Unknown,
    };

    std::string id;
    Kind kind = Kind::Unknown;

    HttpRequest http;
    StoreOp store;
    SecretOp secret;
    bool timer_cancel = false;
    std::uint64_t timer_after_ms = 0;
    PlayerOp player;
    std::string notice_label;
    std::string notice_text;
    std::string body_request_id;
    std::string body_bytes;
    bool body_stale = false;
};

struct CoreOutMsg {
    std::vector<CoreEffect> effects;
    std::optional<CoreView> view;
    std::optional<std::uint64_t> next_wake_ms;
};

// Abstract bridge between `App` and the native core + contract wire format.
// Step 2 provides the protobuf-backed implementation over `streams::Core` and `apps/xbox/wire/`.
class ICoreBridge {
public:
    virtual ~ICoreBridge() = default;

    virtual bool open(const CoreConfigMsg &config) = 0;
    virtual std::optional<CoreOutMsg> step(const CoreInMsg &in) = 0;
    virtual void close() = 0;

    // REST write encoders (protobuf bytes on the real bridge).
    virtual std::string encodeNotificationRead(const std::string &up_to) = 0;
    virtual std::string encodeProfileCreate(const std::string &name, bool kids) = 0;
    virtual std::string encodeProfileUpdate(const streams::gate::EditProfile::ProfilePatch &patch) = 0;
    virtual std::string encodePinSet(const std::optional<std::string> &pin) = 0;
    virtual std::string encodeProfileEnter(const std::string &pin) = 0;
    virtual std::string encodeConfirm(const std::string &password) = 0;
    virtual std::string encodeReport(const std::string &code, const std::string &build,
                                     const std::optional<std::string> &detail) = 0;

    // REST response decoders (protobuf bytes -> contract structs on the real bridge).
    virtual std::optional<contract::Screen> decodeScreen(const std::string &bytes) = 0;
    virtual std::optional<contract::Nav> decodeNav(const std::string &bytes) = 0;
    virtual std::optional<contract::TitleDetail> decodeTitleDetail(const std::string &bytes) = 0;
    virtual std::optional<contract::Season> decodeSeason(const std::string &bytes) = 0;
    virtual std::optional<contract::More> decodeMore(const std::string &bytes) = 0;
    virtual std::optional<contract::Strings> decodeStrings(const std::string &bytes) = 0;
    virtual std::optional<contract::Hello> decodeHello(const std::string &bytes) = 0;
    virtual std::optional<contract::ProfileList> decodeProfileList(const std::string &bytes) = 0;
    virtual std::optional<contract::Profile> decodeProfile(const std::string &bytes) = 0;
    virtual std::optional<contract::ProfileGate> decodeProfileGate(const std::string &bytes) = 0;
    virtual std::optional<contract::ProfileSettings> decodeProfileSettings(const std::string &bytes) = 0;
    virtual std::optional<contract::ProfileLimits> decodeProfileLimits(const std::string &bytes) = 0;
    virtual std::optional<contract::AvatarSets> decodeAvatarSets(const std::string &bytes) = 0;
    virtual std::optional<contract::LanguageList> decodeLanguageList(const std::string &bytes) = 0;
    virtual std::optional<contract::DeviceList> decodeDeviceList(const std::string &bytes) = 0;
    virtual std::optional<contract::Account> decodeAccount(const std::string &bytes) = 0;
    virtual std::optional<contract::Notifications> decodeNotifications(const std::string &bytes) = 0;
    virtual std::optional<contract::NotificationCount> decodeNotificationCount(const std::string &bytes) = 0;
    virtual std::optional<contract::Suggestions> decodeSuggestions(const std::string &bytes) = 0;
    virtual std::optional<contract::PublicTitles> decodePublicTitles(const std::string &bytes) = 0;
    virtual std::optional<contract::HelpHome> decodeHelpHome(const std::string &bytes) = 0;
    virtual std::optional<contract::HelpArticle> decodeHelpArticle(const std::string &bytes) = 0;
    virtual std::optional<contract::HelpPolicy> decodeHelpPolicy(const std::string &bytes) = 0;
    virtual std::optional<contract::SubtitleBody> decodeSubtitleBody(const std::string &bytes) = 0;
};

} // namespace streams::app

#endif // STREAMS_XBOX_APP_PROTOCOL_H
