// WinRT platform ports for the Xbox UWP host: HTTP (gzip + unpacked size cap + ETag),
// asynchronous local file store (no `.get()` blocking on the STA window thread), PasswordVault
// secrets, monotonic/wall clocks + timer queue, cryptographic seed, and MediaPlayer frame-server.
//
// NOTE: Written against Microsoft's UWP C++/WinRT documentation. Not compiled on macOS.
#ifndef STREAMS_XBOX_WINDOWS_PORTS_H
#define STREAMS_XBOX_WINDOWS_PORTS_H

#include <atomic>
#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include <d3d11_1.h>
#include <wrl/client.h>

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Graphics.DirectX.Direct3D11.h>
#include <winrt/Windows.Graphics.Display.Core.h>
#include <winrt/Windows.Media.Core.h>
#include <winrt/Windows.Media.Playback.h>
#include <winrt/Windows.Media.Protection.h>
#include <winrt/Windows.Media.h>
#include <winrt/Windows.Security.Credentials.h>
#include <winrt/Windows.Storage.h>
#include <winrt/Windows.System.Display.h>
#include <winrt/Windows.Web.Http.Filters.h>
#include <winrt/Windows.Web.Http.h>

#include "../app/protocol.h"

namespace streams::xbox {

// Hard caps on unpacked response sizes so a malformed gzip stream cannot exhaust the 1 GB
// Xbox foreground app memory budget.
inline constexpr std::size_t kMaxApiDecodedBytes = 16u * 1024u * 1024u;
inline constexpr std::size_t kMaxImageDecodedBytes = 8u * 1024u * 1024u;

struct HttpResponse {
    int status = 0;
    std::string etag;
    std::string content_type;
    std::string body;
    bool truncated_over_cap = false;
    std::string error;
    std::string fail_reason; // "offline", "timeout", "tls", "cancelled"
};

struct StoreResult {
    bool ok = false;
    std::optional<std::string> value;
    std::vector<std::string> keys;
};

// HTTP client backed by `Windows::Web::Http::HttpClient` + `HttpBaseProtocolFilter`
// (`AutomaticDecompression = true`, preserving ETag / If-None-Match and enforcing a decoded cap).
class HttpPort {
public:
    HttpPort();

    winrt::Windows::Foundation::IAsyncOperation<HttpResponse> requestAsync(
        std::string method, std::string url, std::map<std::string, std::string> headers,
        std::string body, std::size_t max_decoded_bytes = kMaxApiDecodedBytes);

private:
    winrt::Windows::Web::Http::Filters::HttpBaseProtocolFilter filter_{};
    winrt::Windows::Web::Http::HttpClient client_{nullptr};
};

// Asynchronous persistent key-value file store under `ApplicationData::Current().LocalFolder()`.
// Every operation uses `co_await` and never blocks the UWP STA window thread with `.get()`.
class FileStore {
public:
    FileStore();

    winrt::Windows::Foundation::IAsyncOperation<StoreResult> readAsync(std::string key) const;
    winrt::Windows::Foundation::IAsyncOperation<StoreResult> writeAsync(std::string key,
                                                                        std::string bytes) const;
    winrt::Windows::Foundation::IAsyncOperation<StoreResult> removeAsync(std::string key) const;
    winrt::Windows::Foundation::IAsyncOperation<StoreResult> listAsync(std::string prefix) const;

private:
    winrt::Windows::Storage::StorageFolder folder_{nullptr};
};

// Credential store backed by `Windows::Security::Credentials::PasswordVault`.
class SecretStore {
public:
    std::optional<std::string> read(std::string_view key) const;
    bool write(std::string_view key, std::string_view value) const;
    void remove(std::string_view key) const;

private:
    static constexpr const wchar_t *kResource = L"streams.xbox";
    winrt::Windows::Security::Credentials::PasswordVault vault_{};
};

// Monotonic (`GetTickCount64`) and wall clocks, cryptographic seed, and one-shot timer queue.
class TimerPort {
public:
    struct Pending {
        std::uint64_t id = 0;
        std::int64_t fire_at_ms = 0;
    };

    static std::int64_t nowMs();
    static std::int64_t wallMs();
    static std::string randomSeedHex();

    void schedule(std::uint64_t id, std::int64_t delay_ms);
    void cancel(std::uint64_t id);
    void drainDue(std::int64_t now_ms, std::vector<std::uint64_t> &due_ids);
    std::int64_t delayUntilNext(std::int64_t now_ms, std::int64_t maximum_ms) const;

private:
    std::vector<Pending> timers_;
};

// Video playback backed by `Windows::Media::Playback::MediaPlayer` in frame-server mode
// (`IsVideoFrameServerEnabled = true`, copying each frame into an `ID3D11Texture2D` surface so
// `D2DPainter` can composite the player UI overlay on top), plus SystemMediaTransportControls:
// https://learn.microsoft.com/en-us/windows/uwp/audio-video-camera/system-media-transport-controls
class VideoPort {
public:
    struct Callbacks {
        std::function<void(std::uint32_t generation)> on_first_frame;
        std::function<void(std::uint32_t generation)> on_ended;
        std::function<void(std::uint32_t generation, std::string error_class)> on_error;
        std::function<void(streams::app::MediaControlCmd cmd)> on_media_control;
    };

    VideoPort() = default;
    ~VideoPort() { shutdown(); }

    VideoPort(const VideoPort &) = delete;
    VideoPort &operator=(const VideoPort &) = delete;

    HRESULT initialize(ID3D11Device *d3d_device, std::uint32_t width = 1920,
                       std::uint32_t height = 1080);
    void shutdown();
    void setCallbacks(Callbacks callbacks) { callbacks_ = std::move(callbacks); }

    void open(const streams::app::PlayerOp &op);
    void serviceOpen();
    std::optional<streams::app::PlayerEvent> pollTracks();
    void selectAudio(const std::optional<std::string> &id);
    void selectText(const std::optional<std::string> &id);
    void setSubtitleLift(float share);
    ID3D11Texture2D *subtitleSurface(bool show);
    void play();
    void pause();
    void seekMs(std::int64_t position_ms);
    void setRate(double rate);
    void setVolume(double volume);
    void stop();
    void syncMediaControls(const streams::app::MediaControlState &state);

    bool active() const { return active_; }
    std::uint32_t generation() const { return generation_; }
    std::int64_t positionMs() const;
    std::int64_t durationMs() const;
    bool takeFrameUpdate(bool show_subtitles) {
        return frame_dirty_.exchange(false) ||
               (show_subtitles && embedded_text_ && subtitles_dirty_.load());
    }
    ID3D11Texture2D *currentFrameSurface() const {
        return active_ && saw_first_frame_.load() ? frame_texture_.Get() : nullptr;
    }

private:
    void setSource(const winrt::Windows::Media::Core::MediaSource &source);

    winrt::Windows::Foundation::IAsyncOperation<winrt::Windows::Media::Core::MediaSource>
        pending_source_{nullptr};
    bool play_when_ready_ = false;
    winrt::Windows::Media::Playback::MediaPlayer player_{nullptr};
    winrt::Windows::Media::Playback::MediaPlaybackItem item_{nullptr};
    winrt::event_token audio_tracks_token_{};
    winrt::event_token text_tracks_token_{};
    winrt::event_token subtitle_token_{};
    std::atomic<bool> tracks_dirty_{false};
    std::atomic<bool> subtitles_dirty_{false};
    float subtitle_lift_ = 0.0f;
    bool embedded_text_ = false;
    Microsoft::WRL::ComPtr<ID3D11Texture2D> subtitle_texture_;
    Microsoft::WRL::ComPtr<ID3D11RenderTargetView> subtitle_target_;
    Microsoft::WRL::ComPtr<ID3D11DeviceContext> video_context_;
    winrt::Windows::Graphics::DirectX::Direct3D11::IDirect3DSurface subtitle_surface_{nullptr};
    winrt::Windows::Media::SystemMediaTransportControls smtc_{nullptr};
    Microsoft::WRL::ComPtr<ID3D11Texture2D> frame_texture_;
    winrt::Windows::Graphics::DirectX::Direct3D11::IDirect3DSurface frame_surface_{nullptr};
    winrt::event_token frame_token_{};
    winrt::event_token opened_token_{};
    winrt::event_token ended_token_{};
    winrt::event_token failed_token_{};
    winrt::event_token smtc_token_{};
    Callbacks callbacks_;
    streams::app::MediaControlState last_smtc_{};
    std::atomic<std::uint32_t> generation_{0};
    std::atomic<std::uint64_t> pending_start_at_ms_{0};
    bool active_ = false;
    std::atomic<bool> saw_first_frame_{false};
    std::atomic<bool> frame_dirty_{false};
};

// Console display & content-protection manners:
//  * `DisplayRequest` keeps the screen awake strictly while playing (balanced 1:1 RequestActive /
//    RequestRelease): https://learn.microsoft.com/en-us/uwp/api/windows.system.display.displayrequest
//  * `HdmiDisplayInformation` switches HDR/refresh rate for active playback and restores the
//    saved mode on exit/suspend:
//    https://learn.microsoft.com/en-us/uwp/api/windows.graphics.display.core.hdmidisplayinformation
//  * `HdcpSession` requests HDCP during active playback and releases it on exit/suspend:
//    https://learn.microsoft.com/en-us/uwp/api/windows.media.protection.hdcpsession
class DisplayController {
public:
    DisplayController() = default;
    ~DisplayController() {
        if (alive_) alive_->store(false);
        releaseAll();
    }

    DisplayController(const DisplayController &) = delete;
    DisplayController &operator=(const DisplayController &) = delete;

    void setKeepAwake(bool keep_awake);
    void applyMode(const streams::app::DisplayModeRequest &req);
    void releaseAll();

private:
    winrt::fire_and_forget switchHdmiAsync(streams::app::DisplayModeRequest req);
    winrt::fire_and_forget restoreHdmiAsync();
    winrt::fire_and_forget setHdcpAsync(bool required);

    std::shared_ptr<std::atomic<bool>> alive_ = std::make_shared<std::atomic<bool>>(true);
    winrt::Windows::System::Display::DisplayRequest display_request_{nullptr};
    bool awake_held_ = false;

    winrt::Windows::Graphics::Display::Core::HdmiDisplayMode saved_hdmi_mode_{nullptr};
    bool hdmi_switched_ = false;
    streams::app::DisplayModeRequest last_mode_{};

    winrt::Windows::Media::Protection::HdcpSession hdcp_session_{nullptr};
    bool hdcp_held_ = false;
};

} // namespace streams::xbox

#endif // STREAMS_XBOX_WINDOWS_PORTS_H
