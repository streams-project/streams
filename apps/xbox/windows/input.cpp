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
    on_back_ = std::move(on_back);
    // Xbox media remote and keyboard arrive as VirtualKey events per Microsoft's mapping table:
    // arrows -> D-pad, Enter/Space -> Select/A, Escape -> Back/B.
    key_down_token_ = window.KeyDown([this](const CoreWindow &, const KeyEventArgs &args) {
        using streams::remote::InputSource;
        using streams::remote::Word;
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
        case VirtualKey::NavigationCancel:
        case VirtualKey::GoBack:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::Back);
            args.Handled(true);
            break;
        case VirtualKey::NavigationView:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::TopBar);
            args.Handled(true);
            break;
        case VirtualKey::GamepadView:
            last_source_ = InputSource::Controller;
            queued_.push_back(Word::TopBar);
            args.Handled(true);
            break;
        case VirtualKey::NavigationMenu:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::Options);
            args.Handled(true);
            break;
        case VirtualKey::GamepadMenu:
            last_source_ = InputSource::Controller;
            queued_.push_back(Word::Options);
            args.Handled(true);
            break;
        case VirtualKey::GamepadY:
            last_source_ = InputSource::Controller;
            queued_.push_back(Word::Search);
            args.Handled(true);
            break;
        case VirtualKey::GamepadLeftShoulder:
            last_source_ = InputSource::Controller;
            queued_.push_back(Word::PageLeft);
            args.Handled(true);
            break;
        case VirtualKey::GamepadRightShoulder:
            last_source_ = InputSource::Controller;
            queued_.push_back(Word::PageRight);
            args.Handled(true);
            break;
        case VirtualKey::GamepadLeftTrigger:
            last_source_ = InputSource::Controller;
            queued_.push_back(Word::PageUp);
            args.Handled(true);
            break;
        case VirtualKey::PageUp:
            last_source_ = InputSource::Remote;
            queued_.push_back(Word::PageUp);
            args.Handled(true);
            break;
        case VirtualKey::GamepadRightTrigger:
            last_source_ = InputSource::Controller;
            queued_.push_back(Word::PageDown);
            args.Handled(true);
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
    const std::uint16_t mask = toPadMask(reading.Buttons);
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
