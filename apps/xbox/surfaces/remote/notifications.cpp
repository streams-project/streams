#include "notifications.h"

#include <algorithm>

#include "days.h"

namespace streams::notifications {
namespace {

std::string sayBoth(const std::string &first, const std::string &second) {
    if (first.empty()) {
        return second;
    }
    if (second.empty()) {
        return first;
    }
    return first + "\n" + second;
}

} // namespace

Notice Notice::markRead() const {
    if (!unread) {
        return *this;
    }
    Notice copy = *this;
    copy.unread = false;
    return copy;
}

std::string Notice::dayWords(const std::string &language, const std::string &digits) const {
    return streams::days::dayWords(day, language, digits);
}

const Notice *Notices::at(int index) const {
    if (index < 0 || static_cast<std::size_t>(index) >= items.size()) {
        return nullptr;
    }
    return &items[static_cast<std::size_t>(index)];
}

int Notices::placeOf(const std::string &id) const {
    if (id.empty()) {
        return -1;
    }
    for (std::size_t i = 0; i < items.size(); ++i) {
        if (items[i].id == id) {
            return static_cast<int>(i);
        }
    }
    return -1;
}

Notices Notices::withRead(const std::string &id) const {
    Notices updated = *this;
    if (id.empty()) {
        return updated;
    }
    for (Notice &item : updated.items) {
        if (item.id == id) {
            item = item.markRead();
        }
    }
    return updated;
}

Spot::Spot(const Notices &feed) : feed_(feed), at_(0), kept_(idAt(0)) {}

void Spot::arrived(const Notices &feed) {
    feed_ = feed;
    const int found = feed_.placeOf(kept_);
    if (found >= 0) {
        at_ = found;
    } else if (at_ > feed_.last()) {
        at_ = std::max(0, feed_.last());
    }
    kept_ = idAt(at_);
}

int Spot::scrolled() const { return std::max(0, at_ - (Visible - 1)); }

bool Spot::press(Word word) {
    switch (word) {
        case Word::Up:
            if (at_ > 0) {
                at_ -= 1;
                kept_ = idAt(at_);
                return true;
            }
            return false;
        case Word::Down:
            if (at_ < feed_.last()) {
                at_ += 1;
                kept_ = idAt(at_);
                return true;
            }
            return false;
        case Word::Left:
        case Word::Right:
        case Word::Ok:
        case Word::Back:
        default:
            return false;
    }
}

bool Spot::leaves(Word word) const { return word == Word::Left || word == Word::Back; }

Spot::Chose Spot::choose() const { return chosen() == nullptr ? Chose::Nothing : Chose::Notice; }

const Notice *Spot::chosen() const { return feed_.at(at_); }

bool Spot::wantsMore() const {
    if (feed_.items.empty()) {
        return true;
    }
    return feed_.more && at_ >= feed_.last() - Reach;
}

std::string Spot::says(const Words &words, const std::string &language) const {
    const Notice *notice = feed_.at(at_);
    if (notice == nullptr) {
        return sayBoth(streams::settings::lookup(words, "notifications.title"),
                       streams::settings::lookup(words, "notifications.empty"));
    }
    const std::string what = sayBoth(streams::settings::lookup(words, notice->kind), notice->name);
    const std::string day_text =
        notice->dayWords(language, streams::settings::lookup(words, "language.digits"));
    const std::string when =
        sayBoth(day_text, notice->unread ? streams::settings::lookup(words, "say.unread")
                                         : std::string());
    return sayBoth(what, when);
}

std::string Spot::idAt(int index) const {
    const Notice *notice = feed_.at(index);
    return notice == nullptr ? std::string() : notice->id;
}

} // namespace streams::notifications
