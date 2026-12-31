#include "media_request.h"

#include <cassert>
#include <cstdio>

int main() {
    using namespace streams::app;
    const std::map<std::string, std::string> supplied{
        {"Referer", "https://video.example/title"}, {"oRiGiN", "https://video.example"},
        {"User-Agent", "Player test"}, {"Authorization", "test"}, {"Cookie", "test=1"},
        {"Range", "bytes=42-"}, {"Accept-Encoding", "gzip"}, {"HOST", "other.example"},
        {"X-Source-Token", "test"}};

    const std::map<std::string, std::string> expected{
        {"Referer", supplied.at("Referer")}, {"Origin", supplied.at("oRiGiN")},
        {"User-Agent", supplied.at("User-Agent")}};
    const auto headers = mediaHeaders(supplied);
    const auto request = [&](MediaRequestRoute &route, std::string_view url) {
        const auto *sent = route.headersFor(url.substr(0, url.find(':')));
        assert(sent && *sent == expected);
    };
    MediaRequestRoute playlist(headers, true);
    request(playlist, "https://video.example/master.m3u8");
    MediaRequestRoute segment(headers, true);
    request(segment, "https://cdn.example:8443/part.ts");
    request(segment, "https://edge.example/part.ts");
    MediaRequestRoute key(headers, true);
    request(key, "https://cdn.example:8443/key.bin");
    assert(!key.headersFor("file"));
    assert(!key.headersFor("http"));
    MediaRequestRoute clearResource(headers, true);
    assert(!clearResource.headersFor("http"));

    MediaRequestRoute redirectChain(headers, false);
    assert(redirectChain.headersFor("http"));
    assert(redirectChain.headersFor("https"));
    assert(!redirectChain.headersFor("http"));
    for (int i = 0; i < 6; ++i) assert(redirectChain.headersFor("https"));
    assert(!redirectChain.headersFor("https"));
    const auto otherHeaders = mediaHeaders({});
    MediaRequestRoute otherAttempt(otherHeaders, true);
    assert(otherAttempt.headersFor("https")->empty());
    assert(mediaHeaders({{"Referer", "https://video.example/\r\nCookie: test"}}).empty());
    assert(isAdaptiveMedia("application/vnd.apple.mpegurl", "/watch"));
    assert(isAdaptiveMedia("application/octet-stream", "/video.mpd"));
    assert(!isAdaptiveMedia("video/mp4", "/video.mp4"));
    assert(mediaReadSize(100, 98, 10) == 2 && mediaReadSize(100, 100, 10) == 0);
    std::puts("attempt headers, redirect bounds, adaptive dispatch and range bounds held");
}
