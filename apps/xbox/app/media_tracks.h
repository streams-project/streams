#pragma once

#include <charconv>
#include <optional>
#include <string>
#include <vector>

#include "protocol.h"

namespace streams::app {

inline std::optional<std::uint32_t> mediaTrackIndex(const std::optional<std::string> &id,
                                                    std::uint32_t count) {
    if (!id || id->empty()) return std::nullopt;
    std::uint32_t value = 0;
    const auto end = id->data() + id->size();
    const auto parsed = std::from_chars(id->data(), end, value);
    if (parsed.ec != std::errc() || parsed.ptr != end || value >= count) return std::nullopt;
    return value;
}

inline void addMediaTrack(std::vector<streams::watch::Track> &tracks, std::uint32_t index,
                          std::string label, std::string language, bool selected) {
    tracks.push_back({std::to_string(index), std::move(label), std::move(language), selected, false});
}

} // namespace streams::app
