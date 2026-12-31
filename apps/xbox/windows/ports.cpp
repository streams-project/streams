// WinRT platform port implementations for Xbox UWP.
// All `FileStore` and `HttpPort` operations are asynchronous coroutines (`co_await`), never
// blocking the STA window thread with `.get()`.
#include "ports.h"

#include "media_source.h"
#include "../app/media_tracks.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <utility>

#include <windows.graphics.directx.direct3d11.interop.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.Media.Core.h>
#include <winrt/Windows.Security.Cryptography.h>
#include <winrt/Windows.Web.Http.Headers.h>

namespace streams::xbox {
namespace {

using winrt::hstring;
using winrt::Windows::Foundation::IAsyncOperation;
using winrt::Windows::Foundation::Uri;
using winrt::Windows::Media::Core::MediaSource;
using winrt::Windows::Media::Playback::MediaPlayer;
using winrt::Windows::Security::Credentials::PasswordCredential;
using winrt::Windows::Security::Cryptography::CryptographicBuffer;
using winrt::Windows::Storage::ApplicationData;
using winrt::Windows::Storage::CreationCollisionOption;
using winrt::Windows::Storage::FileIO;
using winrt::Windows::Storage::StorageFile;
using winrt::Windows::Web::Http::HttpBufferContent;
using winrt::Windows::Web::Http::HttpClient;
using winrt::Windows::Web::Http::HttpCompletionOption;
using winrt::Windows::Web::Http::HttpMethod;
using winrt::Windows::Web::Http::HttpRequestMessage;
using winrt::Windows::Web::Http::HttpResponseMessage;

hstring toHString(std::string_view utf8) { return winrt::to_hstring(utf8); }
std::string toUtf8(const hstring &hs) { return winrt::to_string(hs); }

// Restricts storage keys to safe file names inside `LocalFolder`.
std::string safeStem(std::string_view key) {
    std::string clean;
    clean.reserve(key.size());
    for (unsigned char c : key) {
        if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') ||
            c == '-' || c == '_' || c == '.') {
            clean.push_back(static_cast<char>(c));
        } else {
            clean.push_back('_');
        }
    }
    if (clean.empty()) clean = "state";
    return clean;
}

hstring safeFileName(std::string_view key) { return toHString(safeStem(key) + ".dat"); }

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
    std::string body, std::size_t max_decoded_bytes) {
    HttpResponse result;
    try {
        HttpRequestMessage req(HttpMethod(toHString(method)), Uri(toHString(url)));
        for (const auto &[k, v] : headers) {
            if (k == "Accept-Encoding" || k == "accept-encoding") continue;
            req.Headers().TryAppendWithoutValidation(toHString(k), toHString(v));
        }
        if (!body.empty()) {
            const auto *raw = reinterpret_cast<const std::uint8_t *>(body.data());
            auto buf = CryptographicBuffer::CreateFromByteArray(
                winrt::array_view<const std::uint8_t>(raw, raw + body.size()));
            HttpBufferContent content(buf);
            if (auto it = headers.find("Content-Type"); it != headers.end()) {
                content.Headers().TryAppendWithoutValidation(L"Content-Type", toHString(it->second));
            }
            req.Content(content);
        }

        // Read headers first so known oversized responses are refused before buffering, then
        // enforce `max_decoded_bytes` after `HttpBaseProtocolFilter` inflates gzip payloads.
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
            const auto content_len = resp.Content().Headers().ContentLength();
            if (content_len && content_len.Value() > max_decoded_bytes) {
                result.truncated_over_cap = true;
                result.error = "response_exceeds_decoded_cap";
                result.fail_reason = "offline";
            } else {
                auto buf = co_await resp.Content().ReadAsBufferAsync();
                winrt::com_array<std::uint8_t> decoded;
                CryptographicBuffer::CopyToByteArray(buf, decoded);
                if (decoded.size() > max_decoded_bytes) {
                    result.truncated_over_cap = true;
                    result.error = "response_exceeds_decoded_cap";
                    result.fail_reason = "offline";
                } else if (!decoded.empty()) {
                    result.body.assign(reinterpret_cast<const char *>(decoded.data()),
                                       decoded.size());
                }
            }
        }
    } catch (const winrt::hresult_error &e) {
        result.error = toUtf8(e.message());
        result.fail_reason = "offline";
    }
    co_return result;
}

// ------------------------------------------------------------------------------------ FileStore

FileStore::FileStore() : folder_(ApplicationData::Current().LocalFolder()) {}

IAsyncOperation<StoreResult> FileStore::readAsync(std::string key) const {
    StoreResult res;
    try {
        auto item = co_await folder_.TryGetItemAsync(safeFileName(key));
        if (!item) {
            res.ok = true;
            co_return res;
        }
        auto file = item.as<StorageFile>();
        auto buf = co_await FileIO::ReadBufferAsync(file);
        winrt::com_array<std::uint8_t> raw;
        CryptographicBuffer::CopyToByteArray(buf, raw);
        std::string out(reinterpret_cast<const char *>(raw.data()), raw.size());
        res.ok = true;
        res.value = std::move(out);
    } catch (...) {
        res.ok = false;
    }
    co_return res;
}

IAsyncOperation<StoreResult> FileStore::writeAsync(std::string key, std::string bytes) const {
    StoreResult res;
    try {
        auto file = co_await folder_.CreateFileAsync(safeFileName(key),
                                                     CreationCollisionOption::ReplaceExisting);
        const auto *raw = reinterpret_cast<const std::uint8_t *>(bytes.data());
        co_await FileIO::WriteBytesAsync(
            file, winrt::array_view<const std::uint8_t>(raw, raw + bytes.size()));
        res.ok = true;
    } catch (...) {
        res.ok = false;
    }
    co_return res;
}

IAsyncOperation<StoreResult> FileStore::removeAsync(std::string key) const {
    StoreResult res;
    try {
        auto item = co_await folder_.TryGetItemAsync(safeFileName(key));
        if (item) {
            co_await item.DeleteAsync();
        }
        res.ok = true;
    } catch (...) {
        res.ok = false;
    }
    co_return res;
}

IAsyncOperation<StoreResult> FileStore::listAsync(std::string prefix) const {
    StoreResult res;
    try {
        const std::string clean_prefix = prefix.empty() ? std::string() : safeStem(prefix);
        auto files = co_await folder_.GetFilesAsync();
        for (const auto &file : files) {
            std::string name = toUtf8(file.Name());
            if (name.size() > 4 && name.compare(name.size() - 4, 4, ".dat") == 0) {
                name.resize(name.size() - 4);
                if (clean_prefix.empty() || name.rfind(clean_prefix, 0) == 0) {
                    res.keys.push_back(std::move(name));
                }
            }
        }
        res.ok = true;
    } catch (...) {
        res.ok = false;
    }
    co_return res;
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

std::int64_t TimerPort::wallMs() {
    const auto now = std::chrono::system_clock::now().time_since_epoch();
    return std::chrono::duration_cast<std::chrono::milliseconds>(now).count();
}

std::string TimerPort::randomSeedHex() {
    auto buf = CryptographicBuffer::GenerateRandom(16);
    winrt::com_array<std::uint8_t> raw;
    CryptographicBuffer::CopyToByteArray(buf, raw);
    std::string hex;
    hex.reserve(raw.size() * 2);
    char pair[3];
    for (std::uint8_t b : raw) {
        std::snprintf(pair, sizeof(pair), "%02x", static_cast<unsigned int>(b));
        hex.append(pair, 2);
    }
    return hex;
}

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

std::int64_t TimerPort::delayUntilNext(std::int64_t now_ms, std::int64_t maximum_ms) const {
    for (const auto &timer : timers_) {
        maximum_ms = std::min(maximum_ms, std::max<std::int64_t>(0, timer.fire_at_ms - now_ms));
    }
    return maximum_ms;
}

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

    hr = d3d_device->CreateTexture2D(&desc, nullptr, &subtitle_texture_);
    if (FAILED(hr)) return hr;
    hr = d3d_device->CreateRenderTargetView(subtitle_texture_.Get(), nullptr, &subtitle_target_);
    if (FAILED(hr)) return hr;
    d3d_device->GetImmediateContext(&video_context_);
    hr = subtitle_texture_.As(&dxgi_surface);
    if (FAILED(hr)) return hr;
    inspectable = nullptr;
    hr = CreateDirect3D11SurfaceFromDXGISurface(dxgi_surface.Get(), inspectable.put());
    if (FAILED(hr)) return hr;
    subtitle_surface_ =
        inspectable.as<winrt::Windows::Graphics::DirectX::Direct3D11::IDirect3DSurface>();

    player_ = MediaPlayer();
    player_.IsVideoFrameServerEnabled(true);
    // Disable MediaPlayer's auto command manager so SMTC buttons from the Xbox media remote and
    // console Guide route through our app controller without racing the core's playback state:
    // https://learn.microsoft.com/en-us/windows/uwp/audio-video-camera/system-media-transport-controls
    player_.CommandManager().IsEnabled(false);
    smtc_ = player_.SystemMediaTransportControls();
    smtc_.IsEnabled(false);
    smtc_token_ = smtc_.ButtonPressed(
        [this](const winrt::Windows::Media::SystemMediaTransportControls &,
               const winrt::Windows::Media::SystemMediaTransportControlsButtonPressedEventArgs &args) {
            if (!callbacks_.on_media_control) return;
            using Btn = winrt::Windows::Media::SystemMediaTransportControlsButton;
            using Cmd = streams::app::MediaControlCmd;
            switch (args.Button()) {
            case Btn::Play:
                callbacks_.on_media_control(Cmd::Play);
                break;
            case Btn::Pause:
                callbacks_.on_media_control(Cmd::Pause);
                break;
            case Btn::Stop:
                callbacks_.on_media_control(Cmd::Stop);
                break;
            case Btn::FastForward:
                callbacks_.on_media_control(Cmd::SkipForward);
                break;
            case Btn::Rewind:
                callbacks_.on_media_control(Cmd::SkipBack);
                break;
            case Btn::Next:
                callbacks_.on_media_control(Cmd::Next);
                break;
            case Btn::Previous:
                callbacks_.on_media_control(Cmd::Previous);
                break;
            default:
                break;
            }
        });
    frame_token_ = player_.VideoFrameAvailable(
        [this](const MediaPlayer &sender, const winrt::Windows::Foundation::IInspectable &) {
            if (frame_surface_) {
                sender.CopyFrameToVideoSurface(frame_surface_);
            }
            frame_dirty_.store(true);
            if (!saw_first_frame_.exchange(true)) {
                if (callbacks_.on_first_frame) callbacks_.on_first_frame(generation_);
            }
        });
    subtitle_token_ = player_.SubtitleFrameChanged(
        [this](const auto &, const auto &) { subtitles_dirty_.store(true); });
    opened_token_ = player_.MediaOpened(
        [this](const MediaPlayer &sender, const winrt::Windows::Foundation::IInspectable &) {
            tracks_dirty_.store(true);
            if (const auto start = pending_start_at_ms_.exchange(0); start > 0) {
                sender.PlaybackSession().Position(std::chrono::milliseconds(start));
            }
        });
    ended_token_ = player_.MediaEnded(
        [this](const MediaPlayer &, const winrt::Windows::Foundation::IInspectable &) {
            if (callbacks_.on_ended) callbacks_.on_ended(generation_);
        });
    failed_token_ = player_.MediaFailed(
        [this](const MediaPlayer &, const winrt::Windows::Media::Playback::MediaPlayerFailedEventArgs &) {
            if (callbacks_.on_error) callbacks_.on_error(generation_, "media");
        });
    return S_OK;
}

void VideoPort::shutdown() {
    stop();
    try {
        if (smtc_) {
            smtc_.ButtonPressed(smtc_token_);
            smtc_.IsEnabled(false);
        }
        if (player_) {
            player_.VideoFrameAvailable(frame_token_);
            player_.MediaOpened(opened_token_);
            player_.SubtitleFrameChanged(subtitle_token_);
            player_.MediaEnded(ended_token_);
            player_.MediaFailed(failed_token_);
            player_.Close();
        }
    } catch (...) {
    }
    smtc_ = nullptr;
    player_ = nullptr;
    frame_surface_ = nullptr;
    frame_texture_.Reset();
    subtitle_surface_ = nullptr;
    subtitle_target_.Reset();
    subtitle_texture_.Reset();
    video_context_.Reset();
}

void VideoPort::open(const streams::app::PlayerOp &op) {
    stop();
    if (!player_ || op.url.empty()) return;
    generation_ = op.generation;
    pending_start_at_ms_ = op.start_at_ms;
    try {
        if (op.headers.empty()) {
            setSource(MediaSource::CreateFromUri(Uri(toHString(op.url))));
        } else {
            pending_source_ = openHttpMedia(op);
        }
    } catch (const winrt::hresult_error &) {
        if (callbacks_.on_error) callbacks_.on_error(generation_, "media");
    }
}

void VideoPort::serviceOpen() {
    using winrt::Windows::Foundation::AsyncStatus;
    if (!pending_source_ || pending_source_.Status() == AsyncStatus::Started) return;
    const auto complete = std::exchange(pending_source_, nullptr);
    try {
        setSource(complete.GetResults());
        if (play_when_ready_) player_.Play();
    } catch (const winrt::hresult_error &) {
        if (callbacks_.on_error) callbacks_.on_error(generation_, "network");
    }
}

void VideoPort::setSource(const MediaSource &source) {
    item_ = winrt::Windows::Media::Playback::MediaPlaybackItem(source);
    audio_tracks_token_ = item_.AudioTracksChanged(
        [this](const auto &, const auto &) { tracks_dirty_.store(true); });
    text_tracks_token_ = item_.TimedMetadataTracksChanged(
        [this](const auto &, const auto &) { tracks_dirty_.store(true); });
    player_.Source(item_);
    active_ = true;
    tracks_dirty_.store(true);
}

namespace {
bool subtitleTrack(const winrt::Windows::Media::Core::TimedMetadataTrack &track) {
    using Kind = winrt::Windows::Media::Core::TimedMetadataKind;
    return track.TimedMetadataKind() == Kind::Subtitle || track.TimedMetadataKind() == Kind::Caption;
}
}

std::optional<streams::app::PlayerEvent> VideoPort::pollTracks() {
    using Mode = winrt::Windows::Media::Playback::TimedMetadataTrackPresentationMode;
    if (!item_ || !tracks_dirty_.exchange(false)) return std::nullopt;
    streams::app::PlayerEvent out;
    out.kind = streams::app::PlayerEvent::Kind::Tracks;
    const auto audio = item_.AudioTracks();
    for (std::uint32_t i = 0; i < audio.Size(); ++i) {
        const auto track = audio.GetAt(i);
        streams::app::addMediaTrack(out.audio, i, toUtf8(track.Label()), toUtf8(track.Language()),
                                    audio.SelectedIndex() == static_cast<int>(i));
    }
    const auto text = item_.TimedMetadataTracks();
    embedded_text_ = false;
    for (std::uint32_t i = 0; i < text.Size(); ++i) {
        const auto track = text.GetAt(i);
        if (!subtitleTrack(track)) continue;
        const auto mode = text.GetPresentationMode(i);
        const bool playing = mode == Mode::PlatformPresented;
        embedded_text_ |= playing;
        streams::app::addMediaTrack(out.text, i, toUtf8(track.Label()), toUtf8(track.Language()), playing);
    }
    return out;
}

void VideoPort::selectAudio(const std::optional<std::string> &id) {
    if (!item_) return;
    const auto audio = item_.AudioTracks();
    if (const auto selected = streams::app::mediaTrackIndex(id, audio.Size())) {
        audio.SelectedIndex(static_cast<int>(*selected));
        tracks_dirty_.store(true);
    }
}

void VideoPort::selectText(const std::optional<std::string> &id) {
    using Mode = winrt::Windows::Media::Playback::TimedMetadataTrackPresentationMode;
    if (!item_) return;
    const auto tracks = item_.TimedMetadataTracks();
    const auto selected = streams::app::mediaTrackIndex(id, tracks.Size());
    if (id && (!selected || !subtitleTrack(tracks.GetAt(*selected)))) return;
    for (std::uint32_t i = 0; i < tracks.Size(); ++i) {
        if (!subtitleTrack(tracks.GetAt(i))) continue;
        const auto desired = selected && *selected == i ? Mode::PlatformPresented : Mode::Disabled;
        if (tracks.GetPresentationMode(i) != desired) tracks.SetPresentationMode(i, desired);
    }
    embedded_text_ = selected.has_value();
    subtitles_dirty_.store(true);
    tracks_dirty_.store(true);
}

void VideoPort::setSubtitleLift(float share) {
    subtitle_lift_ = std::clamp(share, 0.0f, 0.5f);
    subtitles_dirty_.store(true);
}

ID3D11Texture2D *VideoPort::subtitleSurface(bool show) {
    if (!show || !embedded_text_ || !subtitle_surface_) return nullptr;
    if (subtitles_dirty_.exchange(false)) {
        constexpr float clear[4]{};
        video_context_->ClearRenderTargetView(subtitle_target_.Get(), clear);
        D3D11_TEXTURE2D_DESC size{};
        subtitle_texture_->GetDesc(&size);
        player_.RenderSubtitlesToSurface(subtitle_surface_, {0.0f, 0.0f,
            static_cast<float>(size.Width), static_cast<float>(size.Height) * (1.0f - subtitle_lift_)});
    }
    return subtitle_texture_.Get();
}

void VideoPort::play() {
    play_when_ready_ = true;
    if (active_) player_.Play();
}

void VideoPort::pause() {
    play_when_ready_ = false;
    if (active_) player_.Pause();
}

void VideoPort::seekMs(std::int64_t position_ms) {
    if (!player_) return;
    const auto clamped = std::max<std::int64_t>(0, position_ms);
    player_.PlaybackSession().Position(std::chrono::milliseconds(clamped));
}

void VideoPort::setRate(double rate) {
    if (player_) player_.PlaybackSession().PlaybackRate(rate);
}

void VideoPort::setVolume(double volume) {
    if (player_) player_.Volume(std::clamp(volume, 0.0, 1.0));
}

void VideoPort::stop() {
    if (pending_source_) {
        pending_source_.Cancel();
        pending_source_ = nullptr;
    }
    play_when_ready_ = false;
    pending_start_at_ms_ = 0;
    if (item_) {
        item_.AudioTracksChanged(audio_tracks_token_);
        item_.TimedMetadataTracksChanged(text_tracks_token_);
        item_ = nullptr;
    }
    embedded_text_ = false;
    subtitles_dirty_.store(true);
    if (player_) {
        player_.Pause();
        player_.Source(nullptr);
    }
    active_ = false;
    saw_first_frame_ = false;
    frame_dirty_.store(false);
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

void VideoPort::syncMediaControls(const streams::app::MediaControlState &state) {
    if (!smtc_ || state == last_smtc_) return;
    last_smtc_ = state;
    smtc_.IsEnabled(state.active);
    smtc_.IsPlayEnabled(state.active);
    smtc_.IsPauseEnabled(state.active);
    smtc_.IsStopEnabled(state.active);
    smtc_.IsFastForwardEnabled(state.active && state.can_seek);
    smtc_.IsRewindEnabled(state.active && state.can_seek);
    smtc_.IsNextEnabled(state.active && state.can_next);
    smtc_.IsPreviousEnabled(state.active && state.can_seek);
    if (!state.active) {
        smtc_.PlaybackStatus(winrt::Windows::Media::MediaPlaybackStatus::Stopped);
        return;
    }
    smtc_.PlaybackStatus(state.playing ? winrt::Windows::Media::MediaPlaybackStatus::Playing
                                       : winrt::Windows::Media::MediaPlaybackStatus::Paused);
    auto updater = smtc_.DisplayUpdater();
    updater.Type(winrt::Windows::Media::MediaPlaybackType::Video);
    updater.VideoProperties().Title(toHString(state.title));
    updater.Update();
}

// --------------------------------------------------------------------------- DisplayController

void DisplayController::setKeepAwake(bool keep_awake) {
    if (keep_awake == awake_held_) return;
    try {
        if (!display_request_) {
            display_request_ = winrt::Windows::System::Display::DisplayRequest();
        }
        if (keep_awake) {
            display_request_.RequestActive();
            awake_held_ = true;
        } else {
            display_request_.RequestRelease();
            awake_held_ = false;
        }
    } catch (...) {
    }
}

void DisplayController::applyMode(const streams::app::DisplayModeRequest &req) {
    if (req == last_mode_) return;
    last_mode_ = req;
    if (req.active) {
        if (req.hdr || req.refresh_hz > 0.0) {
            switchHdmiAsync(req);
        }
        setHdcpAsync(req.hdcp_required);
    } else {
        if (hdmi_switched_) {
            restoreHdmiAsync();
        }
        if (hdcp_held_) {
            setHdcpAsync(false);
        }
    }
}

void DisplayController::releaseAll() {
    setKeepAwake(false);
    applyMode(streams::app::DisplayModeRequest{});
}

winrt::fire_and_forget DisplayController::switchHdmiAsync(streams::app::DisplayModeRequest req) {
    auto alive = alive_;
    try {
        using namespace winrt::Windows::Graphics::Display::Core;
        auto info = HdmiDisplayInformation::GetForCurrentView();
        if (!info) co_return;
        auto current = info.GetCurrentDisplayMode();
        if (!hdmi_switched_ && current) {
            saved_hdmi_mode_ = current;
        }
        HdmiDisplayMode best{nullptr};
        for (const auto &mode : info.GetSupportedDisplayModes()) {
            const bool hdr_ok = !req.hdr || mode.IsSmpte2084Supported();
            if (!hdr_ok) continue;
            if (current &&
                (mode.ResolutionWidthInRawPixels() != current.ResolutionWidthInRawPixels() ||
                 mode.ResolutionHeightInRawPixels() != current.ResolutionHeightInRawPixels())) {
                continue;
            }
            if (req.refresh_hz > 0.0) {
                const double diff = std::abs(mode.RefreshRate() - req.refresh_hz);
                if (diff <= 0.25) {
                    best = mode;
                    break;
                }
            } else if (req.hdr) {
                best = mode;
                break;
            }
        }
        if (best) {
            const auto hdr_opt =
                req.hdr ? HdmiDisplayHdrOption::Eotf2084 : HdmiDisplayHdrOption::EotfSdr;
            const bool ok = co_await info.RequestSetCurrentDisplayModeAsync(best, hdr_opt);
            if (!alive->load()) co_return;
            if (ok) hdmi_switched_ = true;
        }
    } catch (...) {
    }
}

winrt::fire_and_forget DisplayController::restoreHdmiAsync() {
    auto alive = alive_;
    try {
        using namespace winrt::Windows::Graphics::Display::Core;
        auto info = HdmiDisplayInformation::GetForCurrentView();
        auto saved = saved_hdmi_mode_;
        if (info && saved) {
            (void)co_await info.RequestSetCurrentDisplayModeAsync(saved,
                                                                  HdmiDisplayHdrOption::None);
        }
    } catch (...) {
    }
    if (!alive->load()) co_return;
    hdmi_switched_ = false;
    saved_hdmi_mode_ = nullptr;
}

winrt::fire_and_forget DisplayController::setHdcpAsync(bool required) {
    if (required == hdcp_held_) co_return;
    auto alive = alive_;
    try {
        using namespace winrt::Windows::Media::Protection;
        if (!hdcp_session_) {
            hdcp_session_ = HdcpSession();
        }
        auto session = hdcp_session_;
        const auto target =
            required ? HdcpProtection::OnWithTypeEnforcement : HdcpProtection::Off;
        (void)co_await session.SetDesiredMinProtectionAsync(target);
        if (!alive->load()) co_return;
        hdcp_held_ = required;
    } catch (...) {
    }
}

} // namespace streams::xbox
