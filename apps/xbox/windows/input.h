// Gamepad, Xbox media remote, and SystemNavigationManager::BackRequested input bridge.
//
// Translates WinRT `Windows::Gaming::Input::Gamepad` state and `CoreWindow::KeyDown` events into
// the six words defined in `surfaces/remote/remote.h` (`Up`, `Down`, `Left`, `Right`, `Ok`,
// `Back`). Dead-zone, hysteresis, button filtering, and repeat timing stay in `remote.h`.
//
// NOTE: Written against Microsoft's UWP Xbox input docs. Not compiled on macOS.
#ifndef STREAMS_XBOX_WINDOWS_INPUT_H
#define STREAMS_XBOX_WINDOWS_INPUT_H

#include <cstdint>
#include <functional>
#include <vector>

#include <winrt/Windows.Gaming.Input.h>
#include <winrt/Windows.System.h>
#include <winrt/Windows.UI.Core.h>

#include "../surfaces/remote/remote.h"

namespace streams::xbox {

class InputBridge {
public:
    using BackHandler = std::function<bool()>;

    InputBridge() = default;
    ~InputBridge() { detach(); }

    InputBridge(const InputBridge &) = delete;
    InputBridge &operator=(const InputBridge &) = delete;

    // Binds `CoreWindow::KeyDown` (for Xbox media remote / keyboard) and
    // `SystemNavigationManager::BackRequested` (delegating to `on_back`, which returns true when
    // the app consumed Back and false at the top of Home so the Xbox shell leaves the app).
    // https://learn.microsoft.com/en-us/windows/uwp/design/basics/navigation-history-and-backwards-navigation
    void attach(const winrt::Windows::UI::Core::CoreWindow &window, BackHandler on_back = {});
    void detach();

    // Polls connected gamepads via `Windows::Gaming::Input::Gamepad::Gamepads()` and drains any
    // queued key/back events into `out_words` for this frame (`now_ms` monotonic milliseconds).
    void poll(std::int64_t now_ms, std::vector<streams::remote::Word> &out_words);

    // Most recent input device (`Controller` vs `Remote`), driving the subtle `Y` search hint.
    streams::remote::InputSource lastSource() const { return last_source_; }

    // Converts WinRT `GamepadButtons` into `streams::remote::pad::*` bits.
    static std::uint16_t toPadMask(winrt::Windows::Gaming::Input::GamepadButtons buttons);

private:
    winrt::Windows::UI::Core::CoreWindow window_{nullptr};
    streams::remote::Pad pad_;
    std::vector<streams::remote::Word> queued_;
    streams::remote::InputSource last_source_ = streams::remote::InputSource::Remote;
    BackHandler on_back_;
    bool attached_ = false;
    winrt::event_token key_down_token_{};
    winrt::event_token back_token_{};
};

} // namespace streams::xbox

#endif // STREAMS_XBOX_WINDOWS_INPUT_H
