// UWP Gamepad, media remote, and SystemNavigationManager::BackRequested bridge.
#include "input.h"

#include <algorithm>
#include <cmath>

namespace streams::xbox {

using winrt::Windows::Gaming::Input::Gamepad;
using winrt::Windows::Gaming::Input::GamepadButtons;
using winrt::Windows::Gaming::Input::GamepadReading;
using winrt::Windows::System::VirtualKey;
using winrt::Windows::UI::Core::BackRequestedEventArgs;
using winrt::Windows::UI::Core::CoreWindow;
using winrt::Windows::UI::Core::KeyEventArgs;
using winrt::Windows::UI::Core::SystemNavigationManager;

void InputBridge::attach(const CoreWindow &window, BackHandler on_back) {
    detach();
    window_ = window;
    on_back_ = std::move(on_back);
    attached_ = true;

    // Xbox media remote and keyboard arrive as VirtualKey events per Microsoft's mapping table:
    // arrows -> D-pad, Enter/Space -> Select/A, Escape -> Back/B.
    //
    // Two critical Xbox UWP deduplication rules:
    //  1. When a physical gamepad is connected (`Gamepad::Gamepads().Size() > 0`), `poll()` reads
    //     every gamepad button/stick/trigger through `streams::remote::Pad` (with our dead zone,
    //     rebound guard, trigger threshold, and repeat clock). `KeyDown` must NOT push
    //     `VirtualKey::Gamepad*` a second time, or Y/LB/RB/LT/RT/View/Menu would double-fire.
    //  2. `GamepadB`, `NavigationCancel`, and `GoBack` are left unhandled in `KeyDown` so UWP's
    //     `SystemNavigationManager::BackRequested` fires ONCE as the single owner of Back (and
    //     hands off to the Xbox shell when `on_back_()` returns false at the top of Home).
    key_down_token_ = window.KeyDown([this](const CoreWindow &, const KeyEventArgs &args) {
        using streams::remote::InputSource;
        using streams::remote::Word;
        const bool have_polled_pad = (Gamepad::Gamepads().Size() > 0);
        auto queueGamepadKey = [&](Word w) {
            last_source_ = InputSource::Controller;
            if (!have_polled_pad) {
                queued_.push_back(w);
            }
            args.Handled(true);
        };

        switch (args.VirtualKey()) {
        case VirtualKey::Up:
        case VirtualKey::NavigationUp:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::Up);
            args.Handled(true);
            break;
        case VirtualKey::Down:
        case VirtualKey::NavigationDown:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::Down);
            args.Handled(true);
            break;
        case VirtualKey::Left:
        case VirtualKey::NavigationLeft:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::Left);
            args.Handled(true);
            break;
        case VirtualKey::Right:
        case VirtualKey::NavigationRight:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::Right);
            args.Handled(true);
            break;
        case VirtualKey::Enter:
        case VirtualKey::Space:
        case VirtualKey::NavigationAccept:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::Ok);
            args.Handled(true);
            break;
        case VirtualKey::Escape:
            // Desktop PC keyboard Escape (does not trigger `BackRequested`).
            last_source_ = InputSource::Remote;
            if (on_back_) {
                (void)on_back_();
            } else {
                queued_.push_back(Word::Back);
            }
            args.Handled(true);
            break;
        case VirtualKey::NavigationCancel:
        case VirtualKey::GoBack:
            // Leave unhandled in KeyDown so `SystemNavigationManager::BackRequested` fires once.
            last_source_ = InputSource::Remote;
            break;
        case VirtualKey::GamepadB:
            // Record controller source and leave unhandled so `BackRequested` fires once.
            last_source_ = InputSource::Controller;
            break;
        case VirtualKey::GamepadA:
            queueGamepadKey(Word::Ok);
            break;
        case VirtualKey::GamepadDPadUp:
        case VirtualKey::GamepadLeftThumbstickUp:
            queueGamepadKey(Word::Up);
            break;
        case VirtualKey::GamepadDPadDown:
        case VirtualKey::GamepadLeftThumbstickDown:
            queueGamepadKey(Word::Down);
            break;
        case VirtualKey::GamepadDPadLeft:
        case VirtualKey::GamepadLeftThumbstickLeft:
            queueGamepadKey(Word::Left);
            break;
        case VirtualKey::GamepadDPadRight:
        case VirtualKey::GamepadLeftThumbstickRight:
            queueGamepadKey(Word::Right);
            break;
        case VirtualKey::NavigationView:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::TopBar);
            args.Handled(true);
            break;
        case VirtualKey::GamepadView:
            queueGamepadKey(Word::TopBar);
            break;
        case VirtualKey::NavigationMenu:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::Options);
            args.Handled(true);
            break;
        case VirtualKey::GamepadMenu:
            queueGamepadKey(Word::Options);
            break;
        case VirtualKey::GamepadY:
            queueGamepadKey(Word::Search);
            break;
        case VirtualKey::GamepadLeftShoulder:
            queueGamepadKey(Word::PageLeft);
            break;
        case VirtualKey::GamepadRightShoulder:
            queueGamepadKey(Word::PageRight);
            break;
        case VirtualKey::GamepadLeftTrigger:
            queueGamepadKey(Word::PageUp);
            break;
        case VirtualKey::PageUp:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::PageUp);
            args.Handled(true);
            break;
        case VirtualKey::GamepadRightTrigger:
            queueGamepadKey(Word::PageDown);
            break;
        case VirtualKey::PageDown:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::PageDown);
            args.Handled(true);
            break;
        default:
            break;
        }
    });

    // Microsoft UWP navigation guidance: handle `BackRequested` while the app can close an overlay,
    // step back, or return to the top bar, and leave `args.Handled(false)` at the top of Home so
    // the console shell leaves the app cleanly.
    // https://learn.microsoft.com/en-us/windows/uwp/design/basics/navigation-history-and-backwards-navigation
    auto nav = SystemNavigationManager::GetForCurrentView();
    back_token_ = nav.BackRequested([this](const winrt::Windows::Foundation::IInspectable &,
                                           const BackRequestedEventArgs &args) {
        if (on_back_) {
            args.Handled(on_back_());
        } else {
            args.Handled(true);
            queued_.push_back(streams::remote::Word::Back);
        }
    });
}

void InputBridge::detach() {
    if (!attached_) return;
    attached_ = false;
    try {
        if (window_) {
            window_.KeyDown(key_down_token_);
        }
        SystemNavigationManager::GetForCurrentView().BackRequested(back_token_);
    } catch (...) {
    }
    window_ = nullptr;
    on_back_ = {};
}

std::uint16_t InputBridge::toPadMask(GamepadButtons buttons) {
    namespace pad = streams::remote::pad;
    auto has = [&](GamepadButtons flag) {
        return (buttons & flag) == flag;
    };
    std::uint16_t mask = 0;
    if (has(GamepadButtons::DPadUp)) mask |= pad::DPadUp;
    if (has(GamepadButtons::DPadDown)) mask |= pad::DPadDown;
    if (has(GamepadButtons::DPadLeft)) mask |= pad::DPadLeft;
    if (has(GamepadButtons::DPadRight)) mask |= pad::DPadRight;
    if (has(GamepadButtons::A)) mask |= pad::A;
    if (has(GamepadButtons::B)) mask |= pad::B;
    if (has(GamepadButtons::X)) mask |= pad::X;
    if (has(GamepadButtons::Y)) mask |= pad::Y;
    if (has(GamepadButtons::View)) mask |= pad::View;
    if (has(GamepadButtons::Menu)) mask |= pad::Menu;
    if (has(GamepadButtons::LeftShoulder)) mask |= pad::LeftShoulder;
    if (has(GamepadButtons::RightShoulder)) mask |= pad::RightShoulder;
    if (has(GamepadButtons::LeftThumbstick)) mask |= pad::LeftThumb;
    if (has(GamepadButtons::RightThumbstick)) mask |= pad::RightThumb;
    return mask;
}

void InputBridge::poll(std::int64_t now_ms, std::vector<streams::remote::Word> &out_words) {
    out_words.clear();

    // 1. Drain key / remote / BackRequested events first.
    if (!queued_.empty()) {
        out_words.insert(out_words.end(), queued_.begin(), queued_.end());
        queued_.clear();
    }

    // 2. Poll the primary connected gamepad through `streams::remote::Pad`.
    auto pads = Gamepad::Gamepads();
    if (pads.Size() == 0) {
        pad_.frame(0, 0, 0, now_ms);
        return;
    }

    const GamepadReading reading = pads.GetAt(0).GetCurrentReading();
    std::uint16_t mask = toPadMask(reading.Buttons);
    if ((mask & streams::remote::pad::B) != 0) {
        last_source_ = streams::remote::InputSource::Controller;
        // When `on_back_` is bound to `SystemNavigationManager::BackRequested`, BackRequested owns
        // Gamepad B so one B press never steps back twice.
        if (on_back_) {
            mask = static_cast<std::uint16_t>(mask & ~streams::remote::pad::B);
        }
    }
    const auto toAxis = [](double v) -> std::int16_t {
        const double clamped = std::clamp(v, -1.0, 1.0);
        return static_cast<std::int16_t>(std::lround(clamped * 32767.0));
    };
    const auto toTrigger = [](double v) -> std::uint8_t {
        return static_cast<std::uint8_t>(std::lround(std::clamp(v, 0.0, 1.0) * 255.0));
    };
    const streams::remote::Heard heard =
        pad_.frame(mask, toAxis(reading.LeftThumbstickX), toAxis(reading.LeftThumbstickY),
                   toTrigger(reading.LeftTrigger), toTrigger(reading.RightTrigger), now_ms);
    if (heard.count() > 0) {
        last_source_ = streams::remote::InputSource::Controller;
    }
    for (int i = 0; i < heard.count(); ++i) {
        out_words.push_back(heard.at(i));
    }
}

} // namespace streams::xbox
