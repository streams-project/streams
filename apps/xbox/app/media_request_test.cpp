#include "media_request.h"

#include <cassert>
#include <cstdio>

int main() {
    using namespace streams::app;
    const MediaOrigin source{"https", "video.example", 443};
    const std::map<std::string, std::string> supplied{
        {"Referer", "https://video.example/title"}, {"Authorization", "test"},
        {"Range", "bytes=42-"}, {"Accept-Encoding", "gzip"}, {"HOST", "other.example"}};
    const auto sent = mediaHeaders(source, source, supplied);
    assert(sent.size() == 2 && sent.at("Referer") == supplied.at("Referer") &&
           sent.at("Authorization") == supplied.at("Authorization"));
    assert(mediaHeaders(source, {"https", "other.example", 443}, supplied).empty());
    assert(mediaHeaders(source, {"http", "video.example", 80}, supplied).empty());
    assert(mediaHeaders(source, {"https", "video.example", 8443}, supplied).empty());
    assert(isAdaptiveMedia("application/vnd.apple.mpegurl", "/watch"));
    assert(isAdaptiveMedia("application/octet-stream", "/video.mpd"));
    assert(!isAdaptiveMedia("video/mp4", "/video.mp4"));
    assert(mediaReadSize(100, 98, 10) == 2 && mediaReadSize(100, 100, 10) == 0);
    std::puts("media request headers, origin, adaptive dispatch and range bounds held");
}
