#pragma once

#include <algorithm>
#include <cstdint>
#include <map>
#include <string>
#include <string_view>

namespace streams::app {

struct MediaOrigin {
    std::string scheme;
    std::string host;
    int port;

    bool operator==(const MediaOrigin &) const = default;
    bool isHttp() const { return scheme == "https" || scheme == "http"; }
};

inline std::map<std::string, std::string> mediaHeaders(
    const MediaOrigin &source, const MediaOrigin &resource,
    const std::map<std::string, std::string> &headers) {
    if (!source.isHttp() || source != resource) return {};
    auto copy = headers;
    std::erase_if(copy, [](const auto &field) {
        std::string name = field.first;
        for (auto &ch : name) {
            if (ch >= 'A' && ch <= 'Z') ch += 'a' - 'A';
        }
        // The transport owns URL routing, byte offsets and transfer encoding.
        return name == "host" || name == "range" || name == "accept-encoding" ||
               name == "content-length" || name == "transfer-encoding" || name == "connection";
    });
    return copy;
}

inline bool isAdaptiveMedia(std::string_view type, std::string_view path) {
    return type == "application/vnd.apple.mpegurl" || type == "application/x-mpegurl" ||
           type == "audio/mpegurl" || type == "audio/x-mpegurl" || type == "application/dash+xml" ||
           path.ends_with(".m3u8") || path.ends_with(".mpd");
}

inline std::uint32_t mediaReadSize(std::uint64_t size, std::uint64_t offset, std::uint32_t count) {
    return offset >= size ? 0 : static_cast<std::uint32_t>(std::min(size - offset, std::uint64_t(count)));
}

} // namespace streams::app
