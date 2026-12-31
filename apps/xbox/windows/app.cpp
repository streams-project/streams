// Thin UWP Xbox host handing window, gamepad, HTTP, async file store, vault, clock, video,
// and Direct2D painter to `streams::app::App`.
//
// Holds no screen logic, no English words, no server address, and zero blocking `.get()` calls on
// the STA window thread.
//
// NOTE: Written against Microsoft's UWP C++/WinRT docs. Not compiled on macOS (no Windows SDK).
#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <deque>
#include <map>
#include <memory>
#include <mutex>
#include <optional>
#include <string>
#include <thread>
#include <utility>
#include <vector>

#include <winrt/Windows.ApplicationModel.h>
#include <winrt/Windows.ApplicationModel.Core.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Globalization.h>
#include <winrt/Windows.UI.Core.h>
#include <winrt/Windows.UI.ViewManagement.h>

#include "brand_shape.h"
#include "../app/app.h"
#include "../app/core_wire_bridge.h"
#include "../app/frame_schedule.h"
#include "d2d_painter.h"
#include "input.h"
#include "ports.h"
#include "sound_xaudio.h"

#ifndef XBOX_BOUND_SERVER
#define XBOX_BOUND_SERVER ""
#endif

namespace streams::xbox {

using winrt::Windows::ApplicationModel::SuspendingEventArgs;
using winrt::Windows::ApplicationModel::Core::CoreApplication;
using winrt::Windows::ApplicationModel::Core::CoreApplicationView;
using winrt::Windows::ApplicationModel::Core::IFrameworkView;
using winrt::Windows::ApplicationModel::Core::IFrameworkViewSource;
using winrt::Windows::UI::Core::CoreProcessEventsOption;
using winrt::Windows::UI::Core::CoreWindow;
using winrt::Windows::UI::Core::VisibilityChangedEventArgs;
using winrt::Windows::UI::Core::WindowSizeChangedEventArgs;
using winrt::Windows::UI::ViewManagement::ApplicationView;
using winrt::Windows::UI::ViewManagement::ApplicationViewBoundsMode;

struct TelevisionView : winrt::implements<TelevisionView, IFrameworkView> {
    void Initialize(const CoreApplicationView &) {
        app_ = std::make_unique<streams::app::App>(std::make_unique<streams::app::CoreWireBridge>());

        // Xbox Home / Quick Resume lifecycle:
        // https://learn.microsoft.com/en-us/windows/uwp/launch-resume/handle-app-suspend
        // https://learn.microsoft.com/en-us/windows/uwp/launch-resume/resume-an-app
        suspending_token_ = CoreApplication::Suspending(
            [this](const winrt::Windows::Foundation::IInspectable &,
                   const SuspendingEventArgs &args) { onSuspendingAsync(args); });
        resuming_token_ = CoreApplication::Resuming(
            [this](const winrt::Windows::Foundation::IInspectable &,
                   const winrt::Windows::Foundation::IInspectable &) {
                {
                    std::lock_guard<std::mutex> lock(mu_);
                    pending_resume_ = true;
                }
                suspended_.store(false, std::memory_order_release);
                if (window_) {
                    // Wake `ProcessOneAndAllPending` immediately so `onResume()` runs without
                    // waiting for the next key or pointer message.
                    (void)window_.Dispatcher().RunAsync(
                        winrt::Windows::UI::Core::CoreDispatcherPriority::Normal, [] {});
                }
            });
    }

    void SetWindow(const CoreWindow &window) {
        window_ = window;
        ApplicationView::GetForCurrentView().SetDesiredBoundsMode(
            ApplicationViewBoundsMode::UseCoreWindow);

        const auto bounds = window.Bounds();
        const auto w = static_cast<std::uint32_t>(bounds.Width > 0 ? bounds.Width : 1920);
        const auto h = static_cast<std::uint32_t>(bounds.Height > 0 ? bounds.Height : 1080);

        painter_.initialize(winrt::get_unknown(window), w, h);
        sound_.initialize();
        video_.initialize(painter_.d3dDevice(), 1920, 1080);
        video_.setCallbacks({
            [this](std::uint32_t gen) {
                streams::app::PlayerEvent ev;
                ev.kind = streams::app::PlayerEvent::Kind::FirstFrame;
                enqueuePlayerEvent(gen, std::move(ev));
            },
            [this](std::uint32_t gen) {
                streams::app::PlayerEvent ev;
                ev.kind = streams::app::PlayerEvent::Kind::Ended;
                enqueuePlayerEvent(gen, std::move(ev));
            },
            [this](std::uint32_t gen, std::string err) {
                streams::app::PlayerEvent ev;
                ev.kind = streams::app::PlayerEvent::Kind::Error;
                ev.error_class = std::move(err);
                enqueuePlayerEvent(gen, std::move(ev));
            },
            [this](streams::app::MediaControlCmd cmd) {
                std::lock_guard<std::mutex> lock(mu_);
                pending_media_cmds_.push_back(cmd);
            },
        });
        input_.attach(window, [this]() -> bool {
            if (!app_) return false;
            const std::int64_t now_ms = TimerPort::wallMs();
            const std::int64_t mono_ms = TimerPort::nowMs();
            app_->setInputSource(input_.lastSource());
            app_->press(streams::remote::Word::Back, now_ms, mono_ms);
            const bool handled = !app_->outbox().back_unhandled;
            // Clear `back_unhandled` before draining outbox so `BackRequested` itself returns
            // `Handled(false)` to the Xbox shell rather than calling `CoreApplication::Exit()`.
            app_->outbox().back_unhandled = false;
            drainOutbox();
            return handled;
        });

        size_token_ = window.SizeChanged(
            [this](const CoreWindow &, const WindowSizeChangedEventArgs &args) {
                painter_.resize(static_cast<std::uint32_t>(args.Size().Width),
                                static_cast<std::uint32_t>(args.Size().Height));
                frame_schedule_.invalidate();
            });
        visibility_token_ = window.VisibilityChanged(
            [this](const CoreWindow &, const VisibilityChangedEventArgs &args) {
                visible_ = args.Visible();
                frame_schedule_.invalidate();
                if (app_) {
                    app_->onVisibility(args.Visible(), TimerPort::wallMs(), TimerPort::nowMs());
                    drainOutbox();
                }
            });
        closed_token_ = window.Closed([this](const CoreWindow &, const auto &) { closed_ = true; });
    }

    void Load(const winrt::hstring &) { startAsync(); }

    void Run() {
        window_.Activate();
        visible_ = window_.Visible();
        std::vector<streams::remote::Word> words_this_frame;
        std::vector<std::uint64_t> due_timers;
        std::int64_t last_position_report_ms = 0;

        while (!closed_) {
            if (suspended_.load(std::memory_order_acquire)) {
                // While suspended, do not submit GPU/DXGI work or poll input; wait for Resuming.
                window_.Dispatcher().ProcessEvents(CoreProcessEventsOption::ProcessOneAndAllPending);
                continue;
            }
            window_.Dispatcher().ProcessEvents(CoreProcessEventsOption::ProcessAllIfPresent);
            if (closed_ || suspended_.load(std::memory_order_acquire)) continue;
            const std::int64_t now_ms = TimerPort::wallMs();
            const std::int64_t mono_ms = TimerPort::nowMs();

            input_.poll(mono_ms, words_this_frame);
            if (!words_this_frame.empty()) {
                app_->setInputSource(input_.lastSource());
            }
            for (streams::remote::Word w : words_this_frame) {
                app_->press(w, now_ms, mono_ms);
            }

            video_.serviceOpen();
            drainCompletedAsync(now_ms, mono_ms);

            timers_.drainDue(mono_ms, due_timers);
            for (std::uint64_t tid : due_timers) {
                app_->onTimer(tid, now_ms, mono_ms);
            }

            if (video_.active() && mono_ms - last_position_report_ms >= 250) {
                last_position_report_ms = mono_ms;
                streams::app::PlayerEvent pos;
                pos.kind = streams::app::PlayerEvent::Kind::Position;
                pos.time_ms = static_cast<std::uint64_t>(std::max<std::int64_t>(0, video_.positionMs()));
                const std::int64_t dur = video_.durationMs();
                if (dur > 0) {
                    pos.has_duration = true;
                    pos.duration_ms = static_cast<std::uint64_t>(dur);
                }
                app_->onPlayerEvent(video_.generation(), pos, now_ms, mono_ms);
            }

            if (auto tracks = video_.pollTracks()) {
                app_->onPlayerEvent(video_.generation(), *tracks, now_ms, mono_ms);
            }
            drainOutbox();
            if (closed_) break;

            if (native_state_dirty_) {
                native_state_dirty_ = false;
                display_.setKeepAwake(app_->keepScreenAwake());
                display_.applyMode(app_->desiredDisplayMode());
                video_.syncMediaControls(app_->mediaControlState());
            }

            const bool watch = app_->videoActive();
            const bool show_subtitles = watch && !app_->watch().panel().open();
            const bool new_picture = video_.takeFrameUpdate(show_subtitles);
            const bool artwork_due = next_artwork_retry_ && mono_ms >= *next_artwork_retry_;
            if (frame_schedule_.shouldDraw(visible_, app_->animating(mono_ms),
                                           watch && new_picture, artwork_due)) {
                const auto &frame = app_->render(now_ms, mono_ms);
                requestMissingPictures(frame, mono_ms);
                const auto painted = painter_.paint(frame, watch ? video_.currentFrameSurface() : nullptr,
                                                     video_.subtitleSurface(show_subtitles));
                if (painted == S_OK) continue;
                frame_schedule_.invalidate();
            }
            // Gamepads are polled; the next timer can shorten the idle wait.
            const auto delay = timers_.delayUntilNext(TimerPort::nowMs(), 12);
            if (delay > 0) std::this_thread::sleep_for(std::chrono::milliseconds(delay));
        }
    }

    void Uninitialize() {
        CoreApplication::Suspending(suspending_token_);
        CoreApplication::Resuming(resuming_token_);
        if (window_) {
            window_.SizeChanged(size_token_);
            window_.VisibilityChanged(visibility_token_);
            window_.Closed(closed_token_);
        }
        input_.detach();
        display_.releaseAll();
        sound_.shutdown();
        video_.shutdown();
        if (app_) app_->stop();
    }

private:
    winrt::fire_and_forget onSuspendingAsync(SuspendingEventArgs args) {
        auto strong = get_strong();
        auto deferral = args.SuspendingOperation().GetDeferral();
        try {
            if (window_) {
                co_await winrt::resume_foreground(window_.Dispatcher());
            }
            suspended_.store(true, std::memory_order_release);
            std::vector<streams::app::HttpRequest> http_ops;
            std::vector<streams::app::StoreOp> store_ops;
            if (app_) {
                app_->onSuspend(TimerPort::wallMs(), TimerPort::nowMs());
                display_.releaseAll();
                sound_.onSuspend();
                video_.syncMediaControls(app_->mediaControlState());
                video_.pause();
                auto &out = app_->outbox();
                http_ops = out.http;
                store_ops = out.store;
                out.clear();
            }
            // Mandatory UWP/Xbox DirectX certification requirement: trim DXGI device memory
            // during suspend before completing the deferral.
            painter_.trim();

            for (const auto &st : store_ops) {
                if (st.kind == streams::app::StoreOp::Kind::Put) {
                    co_await store_.writeAsync(st.key, st.value);
                } else if (st.kind == streams::app::StoreOp::Kind::Delete) {
                    co_await store_.removeAsync(st.key);
                }
            }
            for (const auto &req : http_ops) {
                const std::string url = (req.path.rfind("http://", 0) == 0 ||
                                         req.path.rfind("https://", 0) == 0)
                                            ? req.path
                                            : (app_->server() + req.path);
                (void)co_await http_.requestAsync(req.method, url, req.headers, req.body,
                                                  kMaxApiDecodedBytes);
            }
        } catch (...) {
        }
        deferral.Complete();
    }
    struct DoneHttp {
        std::string id;
        HttpResponse resp;
    };
    struct DoneStore {
        std::string id;
        StoreResult res;
    };
    struct DoneImage {
        std::string url;
        std::string bytes;
    };
    struct DonePlayer {
        std::uint32_t generation = 0;
        streams::app::PlayerEvent event;
    };

    winrt::fire_and_forget startAsync() {
        auto strong = get_strong();
        streams::app::AppConfig cfg;
        cfg.server = XBOX_BOUND_SERVER;
        if (cfg.server.empty()) {
            const auto stored = co_await store_.readAsync("server_url");
            if (stored.ok && stored.value.has_value()) {
                cfg.server = *stored.value;
            }
        }
        cfg.brand_name = std::string(streams::paint::brand::name);
        cfg.seed = TimerPort::randomSeedHex();
        auto langs = winrt::Windows::Globalization::ApplicationLanguages::Languages();
        if (langs.Size() > 0) {
            cfg.initial_language = winrt::to_string(langs.GetAt(0));
        }

        std::lock_guard<std::mutex> lock(mu_);
        pending_start_ = std::move(cfg);
    }

    void enqueuePlayerEvent(std::uint32_t generation, streams::app::PlayerEvent ev) {
        std::lock_guard<std::mutex> lock(mu_);
        done_player_.push_back({generation, std::move(ev)});
    }

    winrt::fire_and_forget dispatchHttpAsync(streams::app::HttpRequest req) {
        auto strong = get_strong();
        const std::string url = (req.path.rfind("http://", 0) == 0 ||
                                 req.path.rfind("https://", 0) == 0)
                                    ? req.path
                                    : (app_->server() + req.path);
        HttpResponse resp = co_await http_.requestAsync(req.method, url, req.headers, req.body,
                                                        kMaxApiDecodedBytes);
        std::lock_guard<std::mutex> lock(mu_);
        done_http_.push_back({std::move(req.id), std::move(resp)});
    }

    winrt::fire_and_forget dispatchStoreAsync(streams::app::StoreOp op) {
        auto strong = get_strong();
        StoreResult res;
        switch (op.kind) {
        case streams::app::StoreOp::Kind::Get:
            res = co_await store_.readAsync(op.key);
            break;
        case streams::app::StoreOp::Kind::Put:
            res = co_await store_.writeAsync(op.key, op.value);
            break;
        case streams::app::StoreOp::Kind::Delete:
            res = co_await store_.removeAsync(op.key);
            break;
        case streams::app::StoreOp::Kind::List:
            res = co_await store_.listAsync(op.key);
            break;
        }
        std::lock_guard<std::mutex> lock(mu_);
        done_store_.push_back({std::move(op.id), std::move(res)});
    }

    winrt::fire_and_forget fetchImageAsync(std::string url) {
        auto strong = get_strong();
        HttpResponse resp = co_await http_.requestAsync("GET", url, {}, {}, kMaxImageDecodedBytes);
        std::lock_guard<std::mutex> lock(mu_);
        done_images_.push_back({std::move(url),
                                (resp.status >= 200 && resp.status <= 299 && !resp.truncated_over_cap)
                                    ? std::move(resp.body)
                                    : std::string()});
    }

    void requestMissingPictures(const streams::scene::Frame &frame, std::int64_t mono_ms) {
        next_artwork_retry_.reset();
        for (const auto &cmd : frame.commands()) {
            if (cmd.kind != streams::scene::Kind::Picture) continue;
            auto url = streams::app::artworkUrl(frame.view(cmd.span), app_->server());
            if (artwork_requests_.request(url, painter_.hasBitmap(url), mono_ms)) {
                fetchImageAsync(std::move(url));
            } else if (const auto retry = artwork_requests_.retryAt(url)) {
                if (!next_artwork_retry_ || *retry < *next_artwork_retry_) next_artwork_retry_ = retry;
            }
        }
    }

    void drainCompletedAsync(std::int64_t now_ms, std::int64_t mono_ms) {
        std::optional<streams::app::AppConfig> start_cfg;
        bool do_resume = false;
        std::deque<DoneHttp> http_batch;
        std::deque<DoneStore> store_batch;
        std::deque<DoneImage> img_batch;
        std::deque<DonePlayer> player_batch;
        std::deque<streams::app::MediaControlCmd> media_batch;
        {
            std::lock_guard<std::mutex> lock(mu_);
            if (pending_resume_) {
                do_resume = true;
                pending_resume_ = false;
            }
            if (pending_start_.has_value()) {
                start_cfg = std::move(pending_start_);
                pending_start_.reset();
            }
            http_batch.swap(done_http_);
            store_batch.swap(done_store_);
            img_batch.swap(done_images_);
            player_batch.swap(done_player_);
            media_batch.swap(pending_media_cmds_);
        }

        if (start_cfg.has_value()) {
            app_->start(*start_cfg, now_ms, mono_ms);
            painter_.setArtworkOrigin(app_->server());
        }
        if (do_resume && app_) {
            sound_.onResume();
            app_->onResume(now_ms, mono_ms);
        }
        for (streams::app::MediaControlCmd cmd : media_batch) {
            app_->onMediaControl(cmd, now_ms, mono_ms);
        }
        for (auto &h : http_batch) {
            if (!h.resp.error.empty() || h.resp.status <= 0) {
                app_->onHttpFailed(h.id, h.resp.fail_reason, now_ms, mono_ms);
            } else {
                std::map<std::string, std::string> hdrs;
                if (!h.resp.etag.empty()) hdrs["etag"] = h.resp.etag;
                app_->onHttpDone(h.id, h.resp.status, hdrs, h.resp.body, now_ms, mono_ms);
            }
        }
        for (auto &s : store_batch) {
            app_->onStoreDone(s.id, s.res.value, s.res.keys, !s.res.ok, now_ms, mono_ms);
        }
        for (auto &img : img_batch) {
            const bool resident = !img.bytes.empty() && SUCCEEDED(
                painter_.uploadBitmap(img.url,
                    reinterpret_cast<const std::uint8_t *>(img.bytes.data()), img.bytes.size()));
            artwork_requests_.complete(img.url, resident, mono_ms);
            frame_schedule_.invalidate();
        }
        for (auto &p : player_batch) {
            app_->onPlayerEvent(p.generation, p.event, now_ms, mono_ms);
        }
    }

    void drainOutbox() {
        auto &out = app_->outbox();
        if (out.needs_redraw || !out.player.empty()) {
            frame_schedule_.invalidate();
            native_state_dirty_ = true;
        }
        if (out.sound != streams::app::SoundCue::None) {
            sound_.play(out.sound);
        }
        if (out.exit_requested || out.back_unhandled) {
            closed_ = true;
            CoreApplication::Exit();
            out.clear();
            return;
        }

        // Fast path for focus moves that only emit timer ops and redraws: preserve outbox vector
        // capacities so subsequent focus moves allocate zero heap memory.
        if (out.http.empty() && out.store.empty() && out.secret.empty() && out.player.empty()) {
            for (const auto &t : out.timers) {
                if (t.kind == streams::app::TimerOp::Kind::Set) {
                    timers_.schedule(t.id, t.delay_ms);
                } else {
                    timers_.cancel(t.id);
                }
            }
            out.clear();
            return;
        }

        auto http_ops = out.http;
        auto store_ops = out.store;
        auto secret_ops = out.secret;
        auto timer_ops = out.timers;
        auto player_ops = out.player;
        out.clear();

        for (auto &t : timer_ops) {
            if (t.kind == streams::app::TimerOp::Kind::Set) {
                timers_.schedule(t.id, t.delay_ms);
            } else {
                timers_.cancel(t.id);
            }
        }
        for (auto &p : player_ops) {
            switch (p.kind) {
            case streams::app::PlayerOp::Kind::Open:
                video_.open(p);
                break;
            case streams::app::PlayerOp::Kind::Play:
                video_.play();
                break;
            case streams::app::PlayerOp::Kind::Pause:
                video_.pause();
                break;
            case streams::app::PlayerOp::Kind::Seek:
                video_.seekMs(static_cast<std::int64_t>(p.to_ms));
                break;
            case streams::app::PlayerOp::Kind::Rate:
                video_.setRate(static_cast<double>(p.percent) / 100.0);
                break;
            case streams::app::PlayerOp::Kind::Volume:
                video_.setVolume(static_cast<double>(p.percent) / 100.0);
                break;
            case streams::app::PlayerOp::Kind::Close:
                video_.stop();
                break;
            case streams::app::PlayerOp::Kind::SelectAudio:
                video_.selectAudio(p.track);
                break;
            case streams::app::PlayerOp::Kind::SelectText:
                video_.selectText(p.track);
                break;
            case streams::app::PlayerOp::Kind::SetSubtitleLift:
                video_.setSubtitleLift(p.lift_share);
                break;
            case streams::app::PlayerOp::Kind::SetSubtitleLook:
                break;
            }
        }
        for (auto &sec : secret_ops) {
            const std::int64_t now_ms = TimerPort::wallMs();
            const std::int64_t mono_ms = TimerPort::nowMs();
            switch (sec.kind) {
            case streams::app::SecretOp::Kind::Get:
                app_->onSecretDone(sec.id, secrets_.read(sec.name), false, now_ms, mono_ms);
                break;
            case streams::app::SecretOp::Kind::Put: {
                const bool wrote = secrets_.write(sec.name, sec.value);
                app_->onSecretDone(sec.id, std::nullopt, !wrote, now_ms, mono_ms);
                break;
            }
            case streams::app::SecretOp::Kind::Delete:
                secrets_.remove(sec.name);
                app_->onSecretDone(sec.id, std::nullopt, false, now_ms, mono_ms);
                break;
            }
        }
        for (auto &s : store_ops) {
            dispatchStoreAsync(std::move(s));
        }
        for (auto &h : http_ops) {
            dispatchHttpAsync(std::move(h));
        }
        // Any synchronous `Secret` completion may have queued further outbox work.
        if (!app_->outbox().http.empty() || !app_->outbox().store.empty() ||
            !app_->outbox().secret.empty() || !app_->outbox().timers.empty() ||
            !app_->outbox().player.empty()) {
            drainOutbox();
        }
    }

    CoreWindow window_{nullptr};
    bool closed_ = false;
    std::atomic<bool> suspended_{false};

    D2DPainter painter_;
    InputBridge input_;
    HttpPort http_;
    FileStore store_;
    SecretStore secrets_;
    TimerPort timers_;
    VideoPort video_;
    DisplayController display_;
    SoundPlayer sound_;
    std::unique_ptr<streams::app::App> app_;

    std::mutex mu_;
    std::optional<streams::app::AppConfig> pending_start_;
    bool pending_resume_ = false;
    winrt::event_token suspending_token_{};
    winrt::event_token resuming_token_{};
    winrt::event_token size_token_{};
    winrt::event_token visibility_token_{};
    winrt::event_token closed_token_{};
    std::deque<DoneHttp> done_http_;
    std::deque<DoneStore> done_store_;
    std::deque<DoneImage> done_images_;
    std::deque<DonePlayer> done_player_;
    std::deque<streams::app::MediaControlCmd> pending_media_cmds_;

    streams::app::ArtworkRequests artwork_requests_;
    std::optional<std::int64_t> next_artwork_retry_;
    streams::app::FrameSchedule frame_schedule_;
    bool native_state_dirty_ = true;
    bool visible_ = false;
};

struct TelevisionViewSource : winrt::implements<TelevisionViewSource, IFrameworkViewSource> {
    IFrameworkView CreateView() { return winrt::make<TelevisionView>(); }
};

} // namespace streams::xbox

int __stdcall wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
    winrt::init_apartment();
    winrt::Windows::ApplicationModel::Core::CoreApplication::Run(
        winrt::make<streams::xbox::TelevisionViewSource>());
    return 0;
}
