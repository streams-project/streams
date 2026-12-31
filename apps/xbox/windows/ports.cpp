// WinRT platform port implementations for Xbox UWP.
#include "ports.h"

#include <algorithm>
#include <cstring>

#include <windows.graphics.directx.direct3d11.interop.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.Media.Core.h>
#include <winrt/Windows.Storage.Streams.h>
#include <winrt/Windows.Web.Http.Headers.h>

namespace streams::xbox {
namespace {

using winrt::hstring;
using winrt::Windows::Foundation::IAsyncOperation;
using winrt::Windows::Foundation::Uri;
using winrt::Windows::Media::Core::MediaSource;
using winrt::Windows::Media::Playback::MediaPlayer;
using winrt::Windows::Security::Credentials::PasswordCredential;
using winrt::Windows::Storage::ApplicationData;
using winrt::Windows::Storage::CreationCollisionOption;
using winrt::Windows::Storage::FileIO;
using winrt::Windows::Storage::Streams::Buffer;
using winrt::Windows::Storage::Streams::DataReader;
using winrt::Windows::Storage::Streams::IBuffer;
using winrt::Windows::Storage::Streams::IInputStream;
using winrt::Windows::Storage::Streams::InputStreamOptions;
using winrt::Windows::Web::Http::HttpBufferContent;
using winrt::Windows::Web::Http::HttpClient;
using winrt::Windows::Web::Http::HttpCompletionOption;
using winrt::Windows::Web::Http::HttpMethod;
using winrt::Windows::Web::Http::HttpRequestMessage;
using winrt::Windows::Web::Http::HttpResponseMessage;

hstring toHString(std::string_view utf8) { return winrt::to_hstring(utf8); }
std::string toUtf8(const hstring &hs) { return winrt::to_string(hs); }

// Restricts storage keys to safe file names inside `LocalFolder`.
hstring safeFileName(std::string_view key) {
    std::string clean;
    clean.reserve(key.size() + 4);
    for (unsigned char c : key) {
        if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') ||
            c == '-' || c == '_' || c == '.') {
            clean.push_back(static_cast<char>(c));
        } else {
            clean.push_back('_');
        }
    }
    if (clean.empty()) clean = "state";
    clean += ".dat";
    return toHString(clean);
}

} // namespace

// ------------------------------------------------------------------------------------ HttpPort

HttpPort::HttpPort() {
    // Explicitly enable automatic gzip/deflate negotiation and transparent decompression on
    // every request (`Accept-Encoding: gzip, deflate`). Do not set Accept-Encoding manually.
    filter_.AutomaticDecompression(true);
    client_ = HttpClient(filter_);
}

IAsyncOperation<HttpResponse> HttpPort::requestAsync(
    std::string method, std::string url, std::map<std::string, std::string> headers,
    std::vector<std::uint8_t> body, std::size_t max_decoded_bytes) {
    HttpResponse result;
    try {
        HttpRequestMessage req(HttpMethod(toHString(method)), Uri(toHString(url)));
        for (const auto &[k, v] : headers) {
            // Never override Accept-Encoding manually so `AutomaticDecompression` stays active.
            if (k == "Accept-Encoding" || k == "accept-encoding") continue;
            req.Headers().TryAppendWithoutValidation(toHString(k), toHString(v));
        }
        if (!body.empty()) {
            Buffer buf(static_cast<std::uint32_t>(body.size()));
            buf.Length(static_cast<std::uint32_t>(body.size()));
            std::memcpy(buf.data(), body.data(), body.size());
            HttpBufferContent content(buf);
            if (auto it = headers.find("Content-Type"); it != headers.end()) {
                content.Headers().TryAppendWithoutValidation(L"Content-Type", toHString(it->second));
            }
            req.Content(content);
        }

        // Stream response headers first so we can enforce `max_decoded_bytes` incrementally as
        // `HttpBaseProtocolFilter` inflates gzip payloads.
        HttpResponseMessage resp =
            co_await client_.SendRequestAsync(req, HttpCompletionOption::ResponseHeadersRead);
        result.status = static_cast<int>(resp.StatusCode());
        if (resp.Headers().HasKey(L"ETag")) {
            result.etag = toUtf8(resp.Headers().Lookup(L"ETag"));
        }
        if (resp.Content() != nullptr) {
            if (resp.Content().Headers().ContentType() != nullptr) {
                result.content_type = toUtf8(resp.Content().Headers().ContentType().MediaType());
            }
            IInputStream stream = co_await resp.Content().ReadAsInputStreamAsync();
            constexpr std::uint32_t kChunk = 64u * 1024u;
            Buffer chunk(kChunk);
            while (true) {
                IBuffer read = co_await stream.ReadAsync(chunk, kChunk, InputStreamOptions::Partial);
                const std::uint32_t n = read.Length();
                if (n == 0) break;
                if (result.body.size() + n > max_decoded_bytes) {
                    result.body.clear();
                    result.truncated_over_cap = true;
                    result.error = "response_exceeds_decoded_cap";
                    break;
                }
                const std::size_t off = result.body.size();
                result.body.resize(off + n);
                std::memcpy(result.body.data() + off, read.data(), n);
            }
        }
    } catch (const winrt::hresult_error &e) {
        result.error = toUtf8(e.message());
    }
    co_return result;
}

// ------------------------------------------------------------------------------------ FileStore

FileStore::FileStore() : folder_(ApplicationData::Current().LocalFolder()) {}

std::optional<std::string> FileStore::read(std::string_view key) const {
    try {
        auto item = folder_.TryGetItemAsync(safeFileName(key)).get();
        if (!item) return std::nullopt;
        auto file = item.as<winrt::Windows::Storage::StorageFile>();
        IBuffer buf = FileIO::ReadBufferAsync(file).get();
        std::string out(buf.Length(), '\0');
        if (buf.Length() > 0) {
            std::memcpy(out.data(), buf.data(), buf.Length());
        }
        return out;
    } catch (...) {
        return std::nullopt;
    }
}

bool FileStore::write(std::string_view key, std::string_view bytes) const {
    try {
        auto file = folder_.CreateFileAsync(safeFileName(key), CreationCollisionOption::ReplaceExisting)
                        .get();
        Buffer buf(static_cast<std::uint32_t>(bytes.size()));
        buf.Length(static_cast<std::uint32_t>(bytes.size()));
        if (!bytes.empty()) {
            std::memcpy(buf.data(), bytes.data(), bytes.size());
        }
        FileIO::WriteBufferAsync(file, buf).get();
        return true;
    } catch (...) {
        return false;
    }
}

void FileStore::remove(std::string_view key) const {
    try {
        auto item = folder_.TryGetItemAsync(safeFileName(key)).get();
        if (item) {
            item.DeleteAsync().get();
        }
    } catch (...) {
    }
}

// ------------------------------------------------------------------------------------ SecretStore

std::optional<std::string> SecretStore::read(std::string_view key) const {
    try {
        auto cred = vault_.Retrieve(kResource, toHString(key));
        cred.RetrievePassword();
        return toUtf8(cred.Password());
    } catch (...) {
        return std::nullopt;
    }
}

bool SecretStore::write(std::string_view key, std::string_view value) const {
    try {
        remove(key);
        vault_.Add(PasswordCredential(kResource, toHString(key), toHString(value)));
        return true;
    } catch (...) {
        return false;
    }
}

void SecretStore::remove(std::string_view key) const {
    try {
        auto cred = vault_.Retrieve(kResource, toHString(key));
        vault_.Remove(cred);
    } catch (...) {
    }
}

// ------------------------------------------------------------------------------------ TimerPort

std::int64_t TimerPort::nowMs() { return static_cast<std::int64_t>(GetTickCount64()); }

void TimerPort::schedule(std::uint64_t id, std::int64_t delay_ms) {
    cancel(id);
    const std::int64_t clamped = std::max<std::int64_t>(0, delay_ms);
    timers_.push_back({id, nowMs() + clamped});
}

void TimerPort::cancel(std::uint64_t id) {
    timers_.erase(std::remove_if(timers_.begin(), timers_.end(),
                                 [id](const Pending &p) { return p.id == id; }),
                  timers_.end());
}

void TimerPort::drainDue(std::int64_t now_ms, std::vector<std::uint64_t> &due_ids) {
    due_ids.clear();
    auto it = timers_.begin();
    while (it != timers_.end()) {
        if (it->fire_at_ms <= now_ms) {
            due_ids.push_back(it->id);
            it = timers_.erase(it);
        } else {
            ++it;
        }
    }
}

// ------------------------------------------------------------------------------------ VideoPort

HRESULT VideoPort::initialize(ID3D11Device *d3d_device, std::uint32_t width,
                              std::uint32_t height) {
    if (!d3d_device) return E_INVALIDARG;

    D3D11_TEXTURE2D_DESC desc{};
    desc.Width = width;
    desc.Height = height;
    desc.MipLevels = 1;
    desc.ArraySize = 1;
    desc.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
    desc.SampleDesc.Count = 1;
    desc.Usage = D3D11_USAGE_DEFAULT;
    desc.BindFlags = D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET;

    HRESULT hr = d3d_device->CreateTexture2D(&desc, nullptr, &frame_texture_);
    if (FAILED(hr)) return hr;

    Microsoft::WRL::ComPtr<IDXGISurface> dxgi_surface;
    hr = frame_texture_.As(&dxgi_surface);
    if (FAILED(hr)) return hr;

    Microsoft::WRL::ComPtr<IInspectable> inspectable;
    hr = CreateDirect3D11SurfaceFromDXGISurface(dxgi_surface.Get(), &inspectable);
    if (FAILED(hr)) return hr;
    frame_surface_ =
        inspectable.as<winrt::Windows::Graphics::DirectX::Direct3D11::IDirect3DSurface>();

    player_ = MediaPlayer();
    player_.IsVideoFrameServerEnabled(true);
    frame_token_ = player_.VideoFrameAvailable(
        [this](const MediaPlayer &sender, const winrt::Windows::Foundation::IInspectable &) {
            if (frame_surface_) {
                sender.CopyFrameToVideoSurface(frame_surface_);
            }
        });
    return S_OK;
}

void VideoPort::open(std::string_view url) {
    if (!player_ || url.empty()) return;
    player_.Source(MediaSource::CreateFromUri(Uri(toHString(url))));
    active_ = true;
}

void VideoPort::play() {
    if (player_) player_.Play();
}

void VideoPort::pause() {
    if (player_) player_.Pause();
}

void VideoPort::seekMs(std::int64_t position_ms) {
    if (!player_) return;
    const auto clamped = std::max<std::int64_t>(0, position_ms);
    player_.PlaybackSession().Position(std::chrono::milliseconds(clamped));
}

void VideoPort::stop() {
    if (player_) {
        player_.Pause();
        player_.Source(nullptr);
    }
    active_ = false;
}

std::int64_t VideoPort::positionMs() const {
    if (!player_) return 0;
    return std::chrono::duration_cast<std::chrono::milliseconds>(
               player_.PlaybackSession().Position())
        .count();
}

std::int64_t VideoPort::durationMs() const {
    if (!player_) return 0;
    return std::chrono::duration_cast<std::chrono::milliseconds>(
               player_.PlaybackSession().NaturalDuration())
        .count();
}

} // namespace streams::xbox
