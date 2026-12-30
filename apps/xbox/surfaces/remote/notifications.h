// Where the viewer is on the notifications list, and what the remote does from there.
//
// The ninth screen/surface state machine on Xbox that needs no Windows. A twin of
// `apps/android/surfaces/tv/src/main/java/streams/tv/notifications/Spot.java` and `Notices.java`
// (and `apps/apple/Sources/SurfacesTV/notifications/`): one focus column, focus retained across
// arriving updates by notice `id` rather than slot index, polite live-region speech built from
// `strings/*.json`, and Left/Back returning to the browse tab behind it.
//
// No Win2D, no WinRT, no swap chain, no controller: every line rule, scroll rule, read-ahead
// boundary, and `NoticeKind` fallback lives here and is verified against `strings/en.json` and
// `Notifications.basic.json`.
#ifndef STREAMS_XBOX_NOTIFICATIONS_H
#define STREAMS_XBOX_NOTIFICATIONS_H

#include <cstdint>
#include <map>
#include <string>
#include <string_view>
#include <vector>

#include "remote.h"
#include "settings.h"

namespace streams::notifications {

using streams::remote::Word;
using streams::settings::Words;

// Measured and derived geometry in 1080p reference pixels (`Spot.java:61-108`).
constexpr int StillWide = 459;
constexpr int StillHigh = 261;
constexpr int Gap = 25;
constexpr int Head = 178;
constexpr int First = Head + Gap;
constexpr int Step = StillHigh + Gap;
constexpr int Visible = (1080 - First) / Step;
constexpr int Reach = Visible;

// One row in the notifications feed (`Notices.java:40-81`).
struct Notice {
    std::string id;
    std::string key;
    std::string name;
    std::string still;
    // Key in `strings/*.json`, never an English label; empty when unknown (`Words.of` rule).
    std::string kind;
    std::string day;
    bool unread = false;

    Notice markRead() const;
    std::string dayWords(const std::string &language = "en",
                         const std::string &digits = "") const;
};

// One page of the feed (`Notices.java:34-121`).
struct Notices {
    std::vector<Notice> items;
    std::string cursor;
    bool more = false;

    int size() const { return static_cast<int>(items.size()); }
    int last() const { return static_cast<int>(items.size()) - 1; }
    const Notice *at(int index) const;
    int placeOf(const std::string &id) const;
    Notices withRead(const std::string &id) const;
};

// Where focus sits on the notifications feed (`Spot.java:52-268`).
class Spot {
public:
    enum class Chose : std::uint8_t { Nothing, Notice };

    Spot() = default;
    explicit Spot(const Notices &feed);

    void arrived(const Notices &feed);

    const Notices &feed() const { return feed_; }
    int at() const { return at_; }
    int scrolled() const;

    // True when `at_` moved; Left, Back, Right, and OK answer false (`Spot.java:179-202`).
    bool press(Word word);
    bool leaves(Word word) const;

    Chose choose() const;
    const Notice *chosen() const;
    bool wantsMore() const;

    std::string says(const Words &words, const std::string &language = "en") const;

private:
    std::string idAt(int index) const;

    Notices feed_;
    int at_ = 0;
    std::string kept_;
};

} // namespace streams::notifications

#endif // STREAMS_XBOX_NOTIFICATIONS_H
