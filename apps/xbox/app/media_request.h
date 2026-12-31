#pragma once

#include <algorithm>
#include <cstdint>
#include <map>
#include <string>
#include <string_view>

namespace streams::app {

inline bool isHttpMedia(std::string_view scheme) {
    return scheme == "https" || scheme == "http";
}

class MediaRequestRoute {
public:
    MediaRequestRoute(const std::map<std::string, std::string> &headers, bool secureSource)
        : headers_(headers), secure_(secureSource) {}

    const std::map<std::string, std::string> *headersFor(std::string_view scheme) {
        if (requests_ >= 8 || !isHttpMedia(scheme) || (secure_ && scheme != "https")) return nullptr;
        ++requests_;
        secure_ = scheme == "https";
        return &headers_;
    }

private:
    const std::map<std::string, std::string> &headers_;
    unsigned requests_ = 0;
    bool secure_;
};

inline std::map<std::string, std::string> mediaHeaders(
    const std::map<std::string, std::string> &headers) {
    std::map<std::string, std::string> allowed;
    for (const auto &[key, value] : headers) {
        std::string name = key;
        for (auto &ch : name) {
            if (ch >= 'A' && ch <= 'Z') ch += 'a' - 'A';
        }
        if (value.find_first_of("\r\n") != std::string::npos) continue;
        if (name == "referer") allowed["Referer"] = value;
        if (name == "origin") allowed["Origin"] = value;
        if (name == "user-agent") allowed["User-Agent"] = value;
    }
    return allowed;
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
