// UWP Xbox entry point wiring `streams::Core`, the screen state machines (`surfaces/remote/`),
// the platform-free scene builders (`scene/`), and the Direct2D/DirectWrite painter (`windows/`).
//
// Platform rules followed from Microsoft's UWP Xbox documentation:
//  - `ApplicationView::SetDesiredBoundsMode(UseCoreWindow)`: fills the full 1920x1080 panel;
//    our scene builders enforce television safe margins (`paint::Safe`).
//  - Pure `IFrameworkView` + Direct2D never activates XAML mouse mode (if embedded in XAML, set
//    `Application::Current().RequiresPointerMode(ApplicationRequiresPointerMode::WhenRequested)`).
//  - `SystemNavigationManager::BackRequested` is claimed by `InputBridge` so the app owns Back.
//  - One reusable `streams::scene::Frame` is pre-allocated at start-up so focus movement runs
//    with zero heap allocations.
//
// NOTE: Written against Microsoft's UWP C++/WinRT docs. Not compiled on macOS (no Windows SDK).
#include <cstdint>
#include <map>
#include <string>
#include <vector>

#include <winrt/Windows.ApplicationModel.Core.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.UI.Core.h>
#include <winrt/Windows.UI.ViewManagement.h>

#include "../host/core_host.h"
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
#include "../surfaces/remote/remote.h"
#include "../surfaces/remote/search.h"
#include "../surfaces/remote/settings.h"
#include "../surfaces/remote/title.h"
#include "../surfaces/remote/watch.h"
#include "d2d_painter.h"
#include "input.h"
#include "ports.h"

namespace streams::xbox {

using winrt::Windows::ApplicationModel::Core::CoreApplication;
using winrt::Windows::ApplicationModel::Core::CoreApplicationView;
using winrt::Windows::ApplicationModel::Core::IFrameworkView;
using winrt::Windows::ApplicationModel::Core::IFrameworkViewSource;
using winrt::Windows::UI::Core::CoreProcessEventsOption;
using winrt::Windows::UI::Core::CoreWindow;
using winrt::Windows::UI::Core::WindowSizeChangedEventArgs;
using winrt::Windows::UI::ViewManagement::ApplicationView;
using winrt::Windows::UI::ViewManagement::ApplicationViewBoundsMode;

enum class ActiveScreen : std::uint8_t {
    Waiting,
    DoorLanding,
    DoorSignIn,
    ProfileGate,
    Browse,
    Title,
    Episodes,
    Search,
    Notifications,
    Settings,
    Help,
    Watch,
    Empty,
    Problem,
    Lost,
};

struct StreamsView : winrt::implements<StreamsView, IFrameworkView> {
    void Initialize(const CoreApplicationView &) {
        // Reserve the single reusable scene buffer once so interaction redraws allocate nothing.
        frame_.reserve(512, 128, 32768);
        words_["error.no_server"] = "Cannot connect right now. Check your internet connection.";
        words_["problem.retry"] = "Try Again";
    }

    void SetWindow(const CoreWindow &window) {
        window_ = window;
        // Full 1920x1080 panel on Xbox; `scene/` handles TV-safe bounds itself.
        ApplicationView::GetForCurrentView().SetDesiredBoundsMode(
            ApplicationViewBoundsMode::UseCoreWindow);

        const auto bounds = window.Bounds();
        const auto w = static_cast<std::uint32_t>(bounds.Width > 0 ? bounds.Width : 1920);
        const auto h = static_cast<std::uint32_t>(bounds.Height > 0 ? bounds.Height : 1080);

        painter_.initialize(winrt::get_unknown(window), w, h);
        video_.initialize(painter_.d3dDevice(), 1920, 1080);
        input_.attach(window);

        window.SizeChanged([this](const CoreWindow &, const WindowSizeChangedEventArgs &args) {
            painter_.resize(static_cast<std::uint32_t>(args.Size().Width),
                            static_cast<std::uint32_t>(args.Size().Height));
        });
        window.Closed([this](const CoreWindow &, const auto &) { closed_ = true; });
    }

    void Load(const winrt::hstring &) {
        // Verify Core ABI before opening once CoreConfig is read from storage / defaults.
        (void)streams::Core::abi();
    }

    void Run() {
        window_.Activate();
        std::vector<streams::remote::Word> words_this_frame;
        std::vector<std::uint64_t> due_timers;

        while (!closed_) {
            window_.Dispatcher().ProcessEvents(CoreProcessEventsOption::ProcessAllIfPresent);
            const std::int64_t now_ms = TimerPort::nowMs();

            input_.poll(now_ms, words_this_frame);
            for (streams::remote::Word w : words_this_frame) {
                dispatchWord(ctx_.rtl && screen_ != ActiveScreen::Watch ? streams::remote::turn(w)
                                                                        : w);
            }

            timers_.drainDue(now_ms, due_timers);
            ctx_.words = &words_;
            ctx_.server = server_;
            ctx_.brand = brand_;
            ctx_.time_ms = now_ms;

            if (screen_ == ActiveScreen::Watch && video_.active()) {
                watch_.tick(video_.positionMs(), video_.durationMs());
            }

            buildActiveScene();
            painter_.paint(frame_,
                           screen_ == ActiveScreen::Watch ? video_.currentFrameSurface() : nullptr);
        }
    }

    void Uninitialize() {
        video_.stop();
        core_.close();
    }

private:
    void dispatchWord(streams::remote::Word w) {
        switch (screen_) {
        case ActiveScreen::DoorLanding:
            landing_.press(w);
            break;
        case ActiveScreen::DoorSignIn:
            sign_in_.press(w);
            break;
        case ActiveScreen::ProfileGate:
            gate_.press(w);
            break;
        case ActiveScreen::Browse:
            place_.press(w);
            break;
        case ActiveScreen::Title:
        case ActiveScreen::Episodes:
            title_.press(w);
            break;
        case ActiveScreen::Search:
            search_.press(w, words_, ctx_.rtl);
            break;
        case ActiveScreen::Notifications:
            notifications_.press(w);
            break;
        case ActiveScreen::Settings:
            settings_.press(w, words_);
            break;
        case ActiveScreen::Help:
            help_.press(w, words_);
            break;
        case ActiveScreen::Watch:
            watch_.press(w, words_);
            break;
        case ActiveScreen::Problem:
            problem_.press(w);
            break;
        case ActiveScreen::Waiting:
        case ActiveScreen::Empty:
        case ActiveScreen::Lost:
            break;
        }
    }

    void buildActiveScene() {
        frame_.reset();
        switch (screen_) {
        case ActiveScreen::Waiting:
            streams::scene::buildWaitingScene(frame_, feed_, ctx_);
            break;
        case ActiveScreen::DoorLanding:
            streams::scene::buildDoorLanding(frame_, {&landing_, nullptr, 0, 320, {}}, ctx_);
            break;
        case ActiveScreen::DoorSignIn:
            streams::scene::buildSignInScene(frame_, {&sign_in_, {}, {}}, ctx_);
            break;
        case ActiveScreen::ProfileGate:
            streams::scene::buildGateScene(frame_, {&gate_, nullptr, {}}, ctx_);
            break;
        case ActiveScreen::Browse:
            streams::scene::buildBrowseScene(frame_, {&place_, nullptr, 320, 0, nullptr, nullptr},
                                             ctx_);
            break;
        case ActiveScreen::Title:
            streams::scene::buildTitleScene(frame_, {&title_, false, false}, ctx_);
            break;
        case ActiveScreen::Episodes:
            streams::scene::buildEpisodesScene(frame_, {&title_.detail(), title_.episodes()}, ctx_);
            break;
        case ActiveScreen::Search:
            streams::scene::buildSearchScene(frame_, {&search_, nullptr}, ctx_);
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
            streams::scene::buildWatchScene(frame_, {&watch_, nullptr, nullptr, {}, {}, {}}, ctx_);
            break;
        case ActiveScreen::Empty:
            streams::scene::buildEmptyScene(frame_, &feed_, feed_.active, empty_message_, ctx_);
            break;
        case ActiveScreen::Problem:
            streams::scene::buildProblemScene(frame_, problem_, words_, ctx_);
            break;
        case ActiveScreen::Lost:
            streams::scene::buildLostScene(frame_, server_, words_, &words_, ctx_);
            break;
        }
    }

    CoreWindow window_{nullptr};
    bool closed_ = false;

    D2DPainter painter_;
    InputBridge input_;
    HttpPort http_;
    FileStore store_;
    SecretStore secrets_;
    TimerPort timers_;
    VideoPort video_;
    streams::Core core_;

    streams::scene::Frame frame_;
    streams::scene::Context ctx_;
    std::map<std::string, std::string> words_;
    std::string server_;
    std::string brand_ = "Streams";
    std::string empty_message_;

    ActiveScreen screen_ = ActiveScreen::Waiting;
    streams::place::Feed feed_;
    streams::door::Landing landing_;
    streams::door::SignIn sign_in_;
    streams::gate::Gate gate_{{}, 5, 4, false};
    streams::place::Place place_{feed_, 0};
    streams::title::Detail title_detail_;
    streams::title::Title title_{title_detail_, 4};
    streams::search::Search search_;
    streams::notifications::Spot notifications_;
    streams::settings::Settings settings_{"en"};
    streams::help::GetHelp help_;
    streams::watch::Play play_;
    streams::watch::Watch watch_{play_};
    streams::help::Problem problem_{streams::help::ProblemKind::Offline};
};

struct StreamsViewSource : winrt::implements<StreamsViewSource, IFrameworkViewSource> {
    IFrameworkView CreateView() { return winrt::make<StreamsView>(); }
};

} // namespace streams::xbox

int __stdcall wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
    winrt::init_apartment();
    winrt::Windows::ApplicationModel::Core::CoreApplication::Run(
        winrt::make<streams::xbox::StreamsViewSource>());
    return 0;
}
