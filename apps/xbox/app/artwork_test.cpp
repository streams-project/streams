#include "artwork.h"

#include <cstdio>
#include <cstdlib>

using namespace streams::app;

int main() {
    int failures = 0;
    auto check = [&](bool holds, const char *description) {
        if (!holds) {
            std::printf("FAIL %s\n", description);
            ++failures;
        } else {
            std::printf("ok   %s\n", description);
        }
    };

    ArtworkCache<int> cache(2);
    ArtworkRequests requests;
    const auto a = artworkUrl("/art/a", "https://example.org");
    const auto b = artworkUrl("https://example.org/art/b", "https://example.org");
    const auto c = artworkUrl("/art/c", "https://example.org");
    check(a == "https://example.org/art/a" &&
              artworkUrl("local-art", "https://example.org").empty(),
          "picture drawing and requests use the same resolved URL");
    check(requests.request(a, cache.contains(a), 0) &&
              !requests.request(a, cache.contains(a), 0),
          "in-flight artwork fetch is deduplicated");
    cache.put(a, 1);
    requests.complete(a, true, 0);
    cache.put(b, 2);
    cache.put(c, 3);
    check(cache.contains(b) && cache.contains(c) && !cache.contains(a),
          "uploading over capacity evicts one older bitmap");
    check(requests.request(a, cache.contains(a), 1),
          "evicted artwork can be fetched again");
    cache.put(a, 1);
    requests.complete(a, true, 1);
    cache.clear();
    check(requests.request(a, cache.contains(a), 2),
          "device recreation makes previously loaded artwork fetchable");
    requests.complete(a, false, 2);
    check(requests.retryAt(a) == std::optional<std::int64_t>(5002),
          "failed artwork reports its next retry deadline");
    check(!requests.request(a, cache.contains(a), 2),
          "failed artwork waits before retrying");
    check(requests.request(a, cache.contains(a), 10002),
          "a failed download or decode can be retried after backoff");
    check(!requests.retryAt(a).has_value(),
          "in-flight artwork retry clears pending retry deadline");
    return failures ? EXIT_FAILURE : EXIT_SUCCESS;
}
