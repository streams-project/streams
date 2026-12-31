#pragma once

#include <algorithm>
#include <cstdint>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <utility>

namespace streams::app {

inline std::string artworkUrl(std::string_view url, std::string_view server) {
    if (url.starts_with("http://") || url.starts_with("https://")) return std::string(url);
    if (url.starts_with('/') && !server.empty()) return std::string(server) + std::string(url);
    return {};
}

template <typename Bitmap>
class ArtworkCache {
public:
    explicit ArtworkCache(std::size_t capacity) : capacity_(capacity) {}

    bool contains(const std::string &url) const { return entries_.contains(url); }

    const Bitmap *use(const std::string &url) {
        const auto found = entries_.find(url);
        if (found == entries_.end()) return nullptr;
        found->second.used = ++clock_;
        return &found->second.bitmap;
    }

    void put(const std::string &url, Bitmap bitmap) {
        if (!entries_.contains(url) && entries_.size() == capacity_) {
            const auto oldest = std::min_element(entries_.begin(), entries_.end(),
                [](const auto &a, const auto &b) { return a.second.used < b.second.used; });
            entries_.erase(oldest);
        }
        entries_.insert_or_assign(url, Entry{std::move(bitmap), ++clock_});
    }

    void clear() { entries_.clear(); }

private:
    struct Entry {
        Bitmap bitmap;
        std::uint64_t used;
    };
    std::size_t capacity_;
    std::uint64_t clock_ = 0;
    std::map<std::string, Entry> entries_;
};

class ArtworkRequests {
public:
    bool request(const std::string &url, bool resident, std::int64_t now) {
        const auto retry = retries_.find(url);
        if (url.empty() || resident || (retry != retries_.end() && now < retry->second)) {
            return false;
        }
        return loading_.insert(url).second;
    }

    std::optional<std::int64_t> retryAt(const std::string &url) const {
        const auto retry = retries_.find(url);
        if (retry == retries_.end() || loading_.contains(url)) return std::nullopt;
        return retry->second;
    }

    void complete(const std::string &url, bool resident, std::int64_t now) {
        loading_.erase(url);
        if (resident) {
            retries_.erase(url);
            return;
        }
        if (!retries_.contains(url) && retries_.size() >= RetryLimit) {
            const auto oldest = std::min_element(retries_.begin(), retries_.end(),
                [](const auto &a, const auto &b) { return a.second < b.second; });
            retries_.erase(oldest);
        }
        retries_[url] = now + RetryDelayMs;
    }

private:
    static constexpr std::int64_t RetryDelayMs = 5000;
    static constexpr std::size_t RetryLimit = 192;
    std::set<std::string> loading_;
    std::map<std::string, std::int64_t> retries_;
};

} // namespace streams::app
