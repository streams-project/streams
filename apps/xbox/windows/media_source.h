#pragma once

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Media.Core.h>

#include "../app/protocol.h"

namespace streams::xbox {

winrt::Windows::Foundation::IAsyncOperation<winrt::Windows::Media::Core::MediaSource>
openHttpMedia(streams::app::PlayerOp op);

} // namespace streams::xbox
