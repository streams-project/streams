// WinRT platform ports for the Xbox UWP host: HTTP (gzip + unpacked size cap + ETag),
// local file store, PasswordVault secrets, monotonic timer queue, and MediaPlayer frame-server.
//
// NOTE: Written against Microsoft's UWP C++/WinRT documentation. Not compiled on macOS.
#ifndef STREAMS_XBOX_WINDOWS_PORTS_H
#define STREAMS_XBOX_WINDOWS_PORTS_H

#include <cstdint>
#include <functional>
#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include <d3d11_1.h>
#include <wrl/client.h>

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Graphics.DirectX.Direct3D11.h>
#include <winrt/Windows.Media.Playback.h>
#include <winrt/Windows.Security.Credentials.h>
#include <winrt/Windows.Storage.h>
#include <winrt/Windows.Web.Http.Filters.h>
#include <winrt/Windows.Web.Http.h>

namespace streams::xbox {

// Hard caps on unpacked response sizes so a malformed gzip stream cannot exhaust the 1 GB
// Xbox foreground app memory budget.
inline constexpr std::size_t kMaxApiDecodedBytes = 16u * 1024u * 1024u;
inline constexpr std::size_t kMaxImageDecodedBytes = 8u * 1024u * 1024u;

struct HttpResponse {
    int status = 0;
    std::string etag;
    std::string content_type;
    std::vector<std::uint8_t> body;
    bool truncated_over_cap = false;
    std::string error;
};

// HTTP client backed by `Windows::Web::Http::HttpClient` + `HttpBaseProtocolFilter`
// (`AutomaticDecompression = true`, preserving ETag / If-None-Match and enforcing a decoded cap).
class HttpPort {
public:
    HttpPort();

    winrt::Windows::Foundation::IAsyncOperation<HttpResponse> requestAsync(
        std::string method, std::string url, std::map<std::string, std::string> headers,
        std::vector<std::uint8_t> body, std::size_t max_decoded_bytes = kMaxApiDecodedBytes);

private:
    winrt::Windows::Web::Http::Filters::HttpBaseProtocolFilter filter_{};
    winrt::Windows::Web::Http::HttpClient client_{nullptr};
};

// Persistent key-value file store under `ApplicationData::Current().LocalFolder()`.
class FileStore {
public:
    FileStore();

    std::optional<std::string> read(std::string_view key) const;
    bool write(std::string_view key, std::string_view bytes) const;
    void remove(std::string_view key) const;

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

// Monotonic clock (`GetTickCount64`) and scheduled one-shot timers for Core steps.
class TimerPort {
public:
    struct Pending {
        std::uint64_t id = 0;
        std::int64_t fire_at_ms = 0;
    };

    static std::int64_t nowMs();

    void schedule(std::uint64_t id, std::int64_t delay_ms);
    void cancel(std::uint64_t id);
    void drainDue(std::int64_t now_ms, std::vector<std::uint64_t> &due_ids);

private:
    std::vector<Pending> timers_;
};

// Video playback backed by `Windows::Media::Playback::MediaPlayer` in frame-server mode
// (`IsVideoFrameServerEnabled = true`, copying each frame into an `ID3D11Texture2D` surface so
// `D2DPainter` can composite the player UI overlay on top).
class VideoPort {
public:
    VideoPort() = default;

    HRESULT initialize(ID3D11Device *d3d_device, std::uint32_t width = 1920,
                       std::uint32_t height = 1080);
    void open(std::string_view url);
    void play();
    void pause();
    void seekMs(std::int64_t position_ms);
    void stop();

    bool active() const { return active_; }
    std::int64_t positionMs() const;
    std::int64_t durationMs() const;
    ID3D11Texture2D *currentFrameSurface() const { return active_ ? frame_texture_.Get() : nullptr; }

private:
    winrt::Windows::Media::Playback::MediaPlayer player_{nullptr};
    Microsoft::WRL::ComPtr<ID3D11Texture2D> frame_texture_;
    winrt::Windows::Graphics::DirectX::Direct3D11::IDirect3DSurface frame_surface_{nullptr};
    winrt::event_token frame_token_{};
    bool active_ = false;
};

} // namespace streams::xbox

#endif // STREAMS_XBOX_WINDOWS_PORTS_H
