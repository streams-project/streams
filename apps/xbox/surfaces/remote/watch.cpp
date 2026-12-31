#include "watch.h"

#include <algorithm>
#include <cctype>
#include <cstdio>
#include <limits>

namespace streams::watch {
namespace {

const char *const KindRecap = "recap";
const char *const KindIntro = "intro";
const char *const KindCredits = "credits";
const char *const KindAgeCard = "age_card";
const char *const FileMark = "file:";

int clampInt(int value, int least, int most) {
    return std::min(std::max(value, least), most);
}

std::int64_t clampMs(std::int64_t value, std::int64_t least, std::int64_t most) {
    return std::min(std::max(value, least), most);
}

int playingIndex(const std::vector<Track> &tracks) {
    for (std::size_t at = 0; at < tracks.size(); ++at) {
        if (tracks[at].playing()) {
            return static_cast<int>(at);
        }
    }
    return -1;
}

bool sameLangIgnoreCase(const std::string &a, const std::string &b) {
    if (a.empty() || a.size() != b.size()) {
        return false;
    }
    for (std::size_t i = 0; i < a.size(); ++i) {
        if (std::tolower(static_cast<unsigned char>(a[i])) !=
            std::tolower(static_cast<unsigned char>(b[i]))) {
            return false;
        }
    }
    return true;
}

int rateIndexOf(int rate_percent) {
    for (int i = 0; i < PlaybackRateCount; ++i) {
        if (PlaybackRates[i] == rate_percent) {
            return i;
        }
    }
    return 2; // 100%
}

} // namespace

std::string Moment::word(const Words &words) const {
    return key.empty() ? std::string() : lookup(words, key);
}

bool Track::isFile() const { return sidecar || id.rfind(FileMark, 0) == 0; }

const Window *windowNow(const std::vector<Window> &windows, std::int64_t position_ms,
                        const std::vector<std::string_view> &kinds) {
    for (const Window &window : windows) {
        if (!window.holds(position_ms)) {
            continue;
        }
        for (std::string_view wanted : kinds) {
            if (window.kind == wanted) {
                return &window;
            }
        }
    }
    return nullptr;
}

Moment momentAt(const Play &play, std::int64_t position_ms, bool shown) {
    Moment offered;
    offered.on = !shown;
    offered.raised = shown;
    if (play.state == State::Failed) {
        return offered;
    }
    // `Watch.kt:257-258, 488-493`, `Watch.swift:209-210, 400-403`: an intro or recap window takes
    // precedence over credits, and credits are offered only when a next episode exists.
    const Window *part = windowNow(play.windows, position_ms, {KindIntro, KindRecap});
    if (part != nullptr) {
        if (part->kind == KindIntro) {
            offered.kind = MomentKind::SkipIntro;
            offered.key = "player.skip_intro";
        } else {
            offered.kind = MomentKind::SkipRecap;
            offered.key = "player.skip_recap";
        }
        offered.seek_to_ms = part->targetMs();
        return offered;
    }
    if (!play.has_next_episode) {
        return offered;
    }
    const Window *closing = windowNow(play.windows, position_ms, {KindCredits});
    if (closing != nullptr) {
        offered.kind = MomentKind::NextEpisode;
        offered.key = "player.next";
        offered.next_episode = play.next_episode;
    }
    return offered;
}

std::string ageAt(const Play &play, std::int64_t position_ms) {
    if (play.state == State::Failed) {
        return std::string();
    }
    const Window *card = windowNow(play.windows, position_ms, {KindAgeCard});
    return card == nullptr ? std::string() : card->text;
}

const char *controlKey(Control control) {
    switch (control) {
        case Control::Back: return "player.back";
        case Control::Restart: return "player.restart";
        case Control::Next: return "player.next";
        case Control::Episodes: return "title.episodes";
        case Control::Report: return "report.problem";
    }
    return "player.back";
}

const char *troubleKey(Trouble trouble) {
    switch (trouble) {
        case Trouble::Playback: return "settings.playback";
        case Trouble::Sound: return "player.audio";
        case Trouble::Subtitles: return "player.subtitles";
        case Trouble::Other: return "player.other";
    }
    return "settings.playback";
}

const char *troubleCode(Trouble trouble) {
    switch (trouble) {
        case Trouble::Playback: return "viewer_playback";
        case Trouble::Sound: return "viewer_audio";
        case Trouble::Subtitles: return "viewer_subtitles";
        case Trouble::Other: return "viewer_other";
    }
    return "viewer_playback";
}

const char *rateKey(Rate rate) {
    switch (rate) {
        case Rate::Down: return "player.down";
        case Rate::Up: return "player.up";
        case Rate::Love: return "player.love";
    }
    return "player.up";
}

const char *transportKey(bool playing) { return playing ? "say.pause" : "common.play"; }

const char *stillKey(int stay) { return stay == 0 ? "player.still.yes" : "player.still.no"; }

std::string lookup(const Words &words, std::string_view key) {
    const auto found = words.find(std::string(key));
    return found == words.end() ? std::string() : found->second;
}

std::string fill(const std::string &pattern, std::string_view hole, const std::string &value) {
    const std::string token = "{" + std::string(hole) + "}";
    std::string out = pattern;
    std::size_t at = 0;
    while ((at = out.find(token, at)) != std::string::npos) {
        out.replace(at, token.size(), value);
        at += value.size();
    }
    return out;
}

std::string clock(std::int64_t ms) {
    const std::int64_t clamped = std::max<std::int64_t>(0, ms);
    const std::int64_t total_seconds = clamped / 1000;
    const long long hours = static_cast<long long>(total_seconds / 3600);
    const long long minutes = static_cast<long long>((total_seconds / 60) % 60);
    const long long seconds = static_cast<long long>(total_seconds % 60);
    char buffer[64];
    if (hours > 0) {
        std::snprintf(buffer, sizeof buffer, "%lld:%02lld:%02lld", hours, minutes, seconds);
    } else {
        std::snprintf(buffer, sizeof buffer, "%lld:%02lld", minutes, seconds);
    }
    return std::string(buffer);
}

int activeRatePercent(const Play &play) {
    return play.rate_percent > 0 ? play.rate_percent : 100;
}

std::string formatRate(int percent) {
    const int safe = percent > 0 ? percent : 100;
    const int whole = safe / 100;
    const int frac = safe % 100;
    char buffer[32];
    if (frac == 0) {
        std::snprintf(buffer, sizeof buffer, "%d.0x", whole);
    } else if (frac % 10 == 0) {
        std::snprintf(buffer, sizeof buffer, "%d.%dx", whole, frac / 10);
    } else {
        std::snprintf(buffer, sizeof buffer, "%d.%02dx", whole, frac);
    }
    return std::string(buffer);
}

bool canCycleSubtitleFile(const Play &play) {
    if (play.active_subtitle_file.empty()) {
        return false;
    }
    for (const SubtitleLanguage &lang : play.subtitles) {
        if (lang.files.size() <= 1) {
            continue;
        }
        for (const SubtitleFile &file : lang.files) {
            if (file.id == play.active_subtitle_file) {
                return true;
            }
        }
    }
    return false;
}

std::vector<Track> sidecarTracksOf(const Play &play) {
    std::vector<Track> out;
    for (const SubtitleLanguage &lang : play.subtitles) {
        if (lang.files.empty()) {
            continue;
        }
        const SubtitleFile *active = nullptr;
        if (!play.active_subtitle_file.empty()) {
            for (const SubtitleFile &file : lang.files) {
                if (file.id == play.active_subtitle_file) {
                    active = &file;
                    break;
                }
            }
        }
        const SubtitleFile &chosen = active != nullptr ? *active : lang.files[0];
        Track track;
        track.id = chosen.id;
        track.label = lang.label;
        track.lang = lang.lang;
        track.selected = (active != nullptr);
        track.sidecar = true;
        out.push_back(std::move(track));
    }
    return out;
}

std::string cueAt(const std::vector<Cue> &cues, std::int64_t position_ms) {
    std::string out;
    for (const Cue &cue : cues) {
        if (!cue.holds(position_ms) || cue.text.empty()) {
            continue;
        }
        if (!out.empty()) {
            out += '\n';
        }
        out += cue.text;
    }
    return out;
}

std::string nameOf(const Track &track) {
    if (!track.label.empty()) {
        return track.label;
    }
    if (!track.lang.empty()) {
        return track.lang;
    }
    return track.id;
}

std::vector<Track> oneOfEach(const std::vector<Track> &tracks) {
    std::vector<std::string> order;
    std::map<std::string, std::vector<Track>> groups;
    for (const Track &track : tracks) {
        const std::string &key = track.lang.empty() ? track.id : track.lang;
        if (groups.find(key) == groups.end()) {
            order.push_back(key);
        }
        groups[key].push_back(track);
    }
    std::vector<Track> out;
    out.reserve(order.size());
    for (const std::string &key : order) {
        const std::vector<Track> &same = groups[key];
        const int active = playingIndex(same);
        out.push_back(same[static_cast<std::size_t>(active >= 0 ? active : 0)]);
    }
    return out;
}

std::vector<Track> linesOf(const std::vector<Track> &text, const std::vector<Track> &files) {
    const std::vector<Track> own = oneOfEach(text);
    const int active_file_index = playingIndex(files);
    const Track *active_sidecar =
        active_file_index >= 0 ? &files[static_cast<std::size_t>(active_file_index)] : nullptr;

    std::vector<Track> kept;
    kept.reserve(own.size());
    for (Track emb : own) {
        if (active_sidecar != nullptr &&
            sameLangIgnoreCase(emb.lang, active_sidecar->lang)) {
            continue;
        }
        if (active_sidecar != nullptr) {
            emb.selected = false;
        }
        kept.push_back(std::move(emb));
    }

    std::vector<Track> out = kept;
    for (const Track &file : files) {
        bool already = false;
        if (!file.playing()) {
            for (const Track &stream_line : kept) {
                if (sameLangIgnoreCase(stream_line.lang, file.lang)) {
                    already = true;
                    break;
                }
            }
        }
        if (!already) {
            out.push_back(file);
        }
    }
    return out;
}

std::vector<Choice> choicesOf(const std::vector<Track> &audio, const std::vector<Track> &text,
                              const std::vector<Track> &files, const std::string &language,
                              const Words &words, int rate_percent, bool can_cycle_subtitle) {
    const std::vector<Track> sounds = oneOfEach(audio);
    const std::vector<Track> lines = linesOf(text, files);
    const int rate = rate_percent > 0 ? rate_percent : 100;
    const std::string speed_word = lookup(words, "player.speed");
    const std::string speed_label =
        !speed_word.empty() ? (speed_word + " " + formatRate(rate)) : formatRate(rate);

    std::vector<Choice> out;
    if (!sounds.empty() && (sounds.size() >= 2 || !lines.empty())) {
        const int sound_index = playingIndex(sounds);
        const Track &sound = sounds[static_cast<std::size_t>(sound_index >= 0 ? sound_index : 0)];
        const int reading_index = playingIndex(lines);
        const Track *reading =
            reading_index >= 0 ? &lines[static_cast<std::size_t>(reading_index)] : nullptr;
        const std::string name = nameOf(sound);

        const Track *same = nullptr;
        for (const Track &line : lines) {
            if (!sound.lang.empty() && sameLangIgnoreCase(line.lang, sound.lang)) {
                same = &line;
                break;
            }
        }
        if (same == nullptr) {
            for (const Track &line : lines) {
                if (!language.empty() && sameLangIgnoreCase(line.lang, language)) {
                    same = &line;
                    break;
                }
            }
        }

        Choice bare;
        bare.word = name;
        bare.has_audio = true;
        bare.audio = sound;
        bare.ticked = (reading == nullptr);
        out.push_back(bare);

        if (same != nullptr) {
            Choice paired;
            paired.word = fill(lookup(words, "player.with_subtitles"), "audio", name);
            paired.has_audio = true;
            paired.audio = sound;
            paired.has_text = true;
            paired.text = *same;
            paired.ticked = (reading != nullptr && reading->id == same->id);
            out.push_back(paired);
        }

        const bool elsewhere = reading != nullptr && (same == nullptr || reading->id != same->id);
        if (sounds.size() > 1 || lines.size() > 1) {
            Choice other;
            other.word = lookup(words, "player.other");
            other.ticked = elsewhere;
            other.other = true;
            out.push_back(other);
        }
    } else if (!lines.empty()) {
        Choice sub;
        sub.word = lookup(words, "player.subtitles");
        sub.ticked = (playingIndex(lines) >= 0);
        sub.other = true;
        out.push_back(sub);
    }

    if (can_cycle_subtitle) {
        Choice next_sub;
        next_sub.word = lookup(words, "player.next_subtitle");
        next_sub.next_subtitle = true;
        out.push_back(next_sub);
    }

    Choice speed;
    speed.word = speed_label;
    speed.ticked = (rate != 100);
    speed.speed = true;
    out.push_back(speed);
    return out;
}

// ------------------------------------------------------------------------------- the track panel

void TrackPanel::show(const std::vector<Track> &audio, const std::vector<Track> &text,
                      const std::vector<Track> &files) {
    open_ = true;
    const std::vector<Track> sounds = oneOfEach(audio);
    if (!sounds.empty()) {
        column_ = 0;
        line_ = std::max(0, playingIndex(sounds));
    } else {
        column_ = 1;
        line_ = playingIndex(linesOf(text, files)) + 1;
    }
}

void TrackPanel::showSpeed(int rate_percent) {
    open_ = true;
    column_ = 2;
    line_ = rateIndexOf(rate_percent > 0 ? rate_percent : 100);
}

Did TrackPanel::press(Word word, const std::vector<Track> &audio, const std::vector<Track> &text,
                      const std::vector<Track> &files, int rate_percent, bool can_cycle_subtitle,
                      Track &chosen_audio, bool &chose_audio, Track &chosen_text, bool &has_text,
                      bool &chose_text, int &chosen_rate) {
    const std::vector<Track> sounds = oneOfEach(audio);
    const std::vector<Track> lines = linesOf(text, files);
    const int last_col1 = static_cast<int>(lines.size()) + (can_cycle_subtitle ? 1 : 0);
    if (column_ == 0 && sounds.empty()) {
        column_ = 1;
        line_ = clampInt(playingIndex(lines) + 1, 0, last_col1);
    }
    const int last = column_ == 0   ? static_cast<int>(sounds.size()) - 1
                     : column_ == 1 ? last_col1
                                    : PlaybackRateCount - 1;
    switch (word) {
        case Word::Back:
            open_ = false;
            return Did::Moved;
        case Word::Up:
            if (line_ > 0) {
                line_ -= 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Down:
            if (line_ < last) {
                line_ += 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Left:
            // From Speed (2) -> Subtitles (1); from Subtitles (1) -> Audio (0) when audio exists;
            // from the leftmost populated column Left closes the panel (`TrackPanel.swift`).
            if (column_ == 2) {
                column_ = 1;
                line_ = clampInt(playingIndex(lines) + 1, 0, last_col1);
                return Did::Moved;
            }
            if (column_ == 1 && !sounds.empty()) {
                column_ = 0;
                line_ = std::max(0, playingIndex(sounds));
                return Did::Moved;
            }
            open_ = false;
            return Did::Moved;
        case Word::Right:
            if (column_ == 0) {
                column_ = 1;
                line_ = clampInt(playingIndex(lines) + 1, 0, last_col1);
                return Did::Moved;
            }
            if (column_ == 1) {
                column_ = 2;
                line_ = rateIndexOf(rate_percent > 0 ? rate_percent : 100);
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Ok:
            if (column_ == 0) {
                if (line_ < 0 || static_cast<std::size_t>(line_) >= sounds.size()) {
                    return Did::Nothing;
                }
                chosen_audio = sounds[static_cast<std::size_t>(line_)];
                chose_audio = true;
                return Did::Track;
            }
            if (column_ == 1) {
                if (line_ == 0) {
                    chose_text = true;
                    has_text = false;
                    chosen_text = Track();
                    return Did::Track;
                }
                if (line_ > 0 && static_cast<std::size_t>(line_ - 1) < lines.size()) {
                    chose_text = true;
                    has_text = true;
                    chosen_text = lines[static_cast<std::size_t>(line_ - 1)];
                    return Did::Track;
                }
                if (can_cycle_subtitle) {
                    return Did::NextSubtitleFile;
                }
                return Did::Nothing;
            }
            if (line_ >= 0 && line_ < PlaybackRateCount) {
                chosen_rate = PlaybackRates[line_];
                return Did::Rate;
            }
            return Did::Nothing;
        default:
            return Did::Nothing;
    }
}

std::string TrackPanel::saying(const std::vector<Track> &audio, const std::vector<Track> &text,
                               const std::vector<Track> &files, bool can_cycle_subtitle,
                               const Words &words) const {
    if (column_ == 0) {
        const std::vector<Track> sounds = oneOfEach(audio);
        if (line_ >= 0 && static_cast<std::size_t>(line_) < sounds.size()) {
            return nameOf(sounds[static_cast<std::size_t>(line_)]);
        }
        return std::string();
    }
    if (column_ == 1) {
        if (line_ == 0) {
            return lookup(words, "player.subtitles_off");
        }
        const std::vector<Track> lines = linesOf(text, files);
        if (line_ > 0 && static_cast<std::size_t>(line_ - 1) < lines.size()) {
            return nameOf(lines[static_cast<std::size_t>(line_ - 1)]);
        }
        if (can_cycle_subtitle) {
            return lookup(words, "player.next_subtitle");
        }
        return std::string();
    }
    if (line_ >= 0 && line_ < PlaybackRateCount) {
        return formatRate(PlaybackRates[line_]);
    }
    return std::string();
}

// ------------------------------------------------------------------------------- the report panel

ReportPanel::Did ReportPanel::press(Word word) {
    if (!open_) return Did::Nothing;
    if (word == Word::Back) {
        close();
        return Did::Closed;
    }
    if (stands_ == Stands::Sent) {
        if (word == Word::Ok) {
            close();
            return Did::Closed;
        }
        return Did::Nothing;
    }
    if (stands_ == Stands::Sending) {
        return Did::Nothing;
    }
    switch (word) {
        case Word::Up:
            if (line_ > 0) {
                line_ -= 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Down:
            if (line_ < TroubleCount) {
                line_ += 1;
                return Did::Moved;
            }
            return Did::Nothing;
        case Word::Ok:
            if (line_ >= TroubleCount) {
                close();
                return Did::Closed;
            }
            chosen_ = static_cast<Trouble>(line_);
            stands_ = Stands::Sending;
            return Did::Send;
        default:
            return Did::Nothing;
    }
}

// ------------------------------------------------------------------------------- the player

Watch::Watch(const Play &play) : play_(play) {}

void Watch::arrived(const Play &play) {
    const bool same = play.title == play_.title && play.episode == play_.episode;
    const bool was_paused = paused();
    play_ = play;
    if (!same) {
        has_clock_ = false;
        position_ms_ = 0;
        length_ms_ = 0;
        has_aim_ = false;
        panel_.close();
    }
    if (paused() != was_paused) {
        shown_ = true;
        if (!paused() && zone_ == Reach::Rate) {
            zone_ = Reach::Bar;
        }
    }
}

void Watch::tick(std::int64_t position_ms, std::int64_t length_ms) {
    has_clock_ = true;
    position_ms_ = position_ms;
    length_ms_ = length_ms;
    if (live()) {
        has_aim_ = false;
        if (panel_.open() && panel_.column() == 2) {
            panel_.close();
        }
        if (!panel_.open() && zone_ == Reach::Tracks && audio_.empty() && text_.empty() &&
            effectiveFiles().empty()) {
            zone_ = Reach::Bar;
        }
    }
}

std::string Watch::liveLabel(const Words &words) const {
    if (!live()) {
        return std::string();
    }
    const std::string localized = lookup(words, "player.live");
    return localized.empty() ? std::string("LIVE") : localized;
}

Moment Watch::moment() const {
    if (live()) {
        return Moment();
    }
    return momentAt(play_, position_ms_, shown_);
}

void Watch::tracks(const std::vector<Track> &audio, const std::vector<Track> &text,
                   const std::vector<Track> &files, const std::string &language) {
    audio_ = audio;
    text_ = text;
    files_ = files;
    language_ = language;
}

void Watch::setCues(const std::vector<Cue> &cues) { cues_ = cues; }

std::string Watch::cue() const {
    return failed() ? std::string() : cueAt(cues_, position_ms_);
}

std::vector<Track> Watch::effectiveFiles() const {
    return !files_.empty() ? files_ : sidecarTracksOf(play_);
}

void Watch::hide() {
    // `Watch.kt:268-272`, `Watch.swift:413-417`: a paused player keeps its controls up; a playing
    // one drops them after `ShownMs` and resets the zone to the bar so the next press starts on
    // the transport (or on a `TimeWindow` moment pill when one is active).
    if (!paused()) {
        shown_ = false;
        zone_ = Reach::Bar;
    }
}

std::vector<Control> Watch::controls() const {
    std::vector<Control> out = {Control::Back};
    if (!live()) {
        out.push_back(Control::Restart);
        if (play_.has_next_episode) {
            out.push_back(Control::Next);
        }
        if (has_episodes_) {
            out.push_back(Control::Episodes);
        }
    }
    if (can_report_) {
        out.push_back(Control::Report);
    }
    return out;
}

int Watch::top() const {
    const std::vector<Control> row = controls();
    return clampInt(top_, 0, static_cast<int>(row.size()) - 1);
}

void Watch::setRating(bool has_rating, Rate rating) {
    has_rating_ = has_rating;
    rating_ = rating;
}

void Watch::seekBy(std::int64_t delta_ms) {
    const std::int64_t end =
        length_ms_ > 0 ? length_ms_ : std::numeric_limits<std::int64_t>::max();
    const std::int64_t base = has_aim_ ? aim_ms_ : position_ms_;
    aim_ms_ = clampMs(base + delta_ms, 0, end);
    has_aim_ = true;
    seek_to_ms_ = aim_ms_;
}

Did Watch::press(Word word, const Words &words) {
    chose_audio_ = false;
    chose_text_ = false;
    has_chosen_text_ = false;

    const std::vector<Track> files = effectiveFiles();
    const int rate = activeRatePercent(play_);
    const bool can_cycle = canCycleSubtitleFile(play_);

    if (panel_.open()) {
        if (live() && word == Word::Right && panel_.column() == 1) {
            return Did::Nothing;
        }
        return panel_.press(word, audio_, text_, files, rate, can_cycle, chosen_audio_,
                            chose_audio_, chosen_text_, has_chosen_text_, chose_text_,
                            chosen_rate_percent_);
    }

    if (word == Word::Back) {
        // `Watch.kt:432-440`: with the remote up among the controls of a playing film, Back puts
        // them away first. A paused player's controls never go, so there Back leaves.
        if (!failed() && !asking() && !paused() && shown_ && zone_ != Reach::Bar) {
            hide();
            return Did::Moved;
        }
        return Did::Went;
    }

    if (asking()) {
        switch (word) {
            case Word::Left:
                if (stay_ == 0) {
                    return Did::Nothing;
                }
                stay_ = 0;
                return Did::Moved;
            case Word::Right:
                if (stay_ == 1) {
                    return Did::Nothing;
                }
                stay_ = 1;
                return Did::Moved;
            case Word::Ok:
                if (stay_ == 0 && play_.has_next_episode) {
                    next_episode_ = play_.next_episode;
                    return Did::Next;
                }
                return Did::Went;
            default:
                return Did::Nothing;
        }
    }

    const bool was_hidden = !shown_;
    shown_ = true;
    if (failed()) {
        if (can_report_) {
            if (word == Word::Right && failed_at_ == 0) {
                failed_at_ = 1;
                return Did::Moved;
            }
            if (word == Word::Left && failed_at_ == 1) {
                failed_at_ = 0;
                return Did::Moved;
            }
            if (word == Word::Ok && failed_at_ == 1) {
                return Did::Report;
            }
        }
        return was_hidden ? Did::Moved : Did::Nothing;
    }

    // Xbox LB / RB skip back and forward by the family's own `SeekMs` (10 s) from any band.
    if (word == Word::PageLeft || word == Word::PageRight) {
        if (live()) {
            return was_hidden ? Did::Moved : Did::Nothing;
        }
        seekBy(word == Word::PageLeft ? -SeekMs : SeekMs);
        return Did::Seek;
    }

    // `Watch.kt:372-379`, `Watch.swift:276-279`: when the controls were hidden and the remote is
    // on the bar, OK activates the active `TimeWindow` moment pill (`SkipIntro` / `SkipRecap` ->
    // `ActionSeek`, `NextEpisode` -> `goNext()`) before falling back to play/pause.
    if (word == Word::Ok && zone_ == Reach::Bar && was_hidden) {
        const Moment active = moment();
        if (active.kind == MomentKind::SkipIntro || active.kind == MomentKind::SkipRecap) {
            seek_to_ms_ = active.seek_to_ms;
            return Did::Seek;
        }
        if (active.kind == MomentKind::NextEpisode) {
            next_episode_ = active.next_episode;
            return Did::Next;
        }
        return Did::Toggle;
    }

    std::vector<Choice> choices =
        choicesOf(audio_, text_, files, language_, words, rate, can_cycle);
    if (live()) {
        choices.erase(
            std::remove_if(choices.begin(), choices.end(),
                           [](const Choice &choice) { return choice.speed; }),
            choices.end());
    }
    switch (zone_) {
        case Reach::Bar:
            switch (word) {
                case Word::Ok:
                    return Did::Toggle;
                case Word::Left:
                    if (live()) {
                        return was_hidden ? Did::Moved : Did::Nothing;
                    }
                    seekBy(-SeekMs);
                    return Did::Seek;
                case Word::Right:
                    if (live()) {
                        return was_hidden ? Did::Moved : Did::Nothing;
                    }
                    seekBy(SeekMs);
                    return Did::Seek;
                case Word::Up:
                    if (!was_hidden) {
                        zone_ = paused() ? Reach::Rate : Reach::Top;
                        return Did::Moved;
                    }
                    return Did::Moved;
                case Word::Down:
                    if (!was_hidden && !choices.empty()) {
                        zone_ = Reach::Tracks;
                        track_ = 0;
                        for (std::size_t at = 0; at < choices.size(); ++at) {
                            if (choices[at].ticked) {
                                track_ = static_cast<int>(at);
                                break;
                            }
                        }
                        return Did::Moved;
                    }
                    return was_hidden ? Did::Moved : Did::Nothing;
                default:
                    return Did::Nothing;
            }
        case Reach::Tracks:
            switch (word) {
                case Word::Left:
                    if (track_ > 0) {
                        track_ -= 1;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Right:
                    if (track_ + 1 < static_cast<int>(choices.size())) {
                        track_ += 1;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Up:
                    zone_ = Reach::Bar;
                    return Did::Moved;
                case Word::Ok: {
                    if (track_ < 0 || static_cast<std::size_t>(track_) >= choices.size()) {
                        return Did::Nothing;
                    }
                    const Choice &choice = choices[static_cast<std::size_t>(track_)];
                    if (choice.speed) {
                        panel_.showSpeed(rate);
                        return Did::Moved;
                    }
                    if (choice.next_subtitle) {
                        return Did::NextSubtitleFile;
                    }
                    if (choice.other) {
                        panel_.show(audio_, text_, files);
                        return Did::Moved;
                    }
                    if (choice.has_audio && !choice.audio.playing()) {
                        chose_audio_ = true;
                        chosen_audio_ = choice.audio;
                    }
                    chose_text_ = true;
                    has_chosen_text_ = choice.has_text;
                    chosen_text_ = choice.has_text ? choice.text : Track();
                    return Did::Track;
                }
                default:
                    return Did::Nothing;
            }
        case Reach::Rate:
            switch (word) {
                case Word::Left:
                    if (rate_ > 0) {
                        rate_ -= 1;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Right:
                    if (rate_ < Rates - 1) {
                        rate_ += 1;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Up:
                    zone_ = Reach::Top;
                    return Did::Moved;
                case Word::Down:
                    zone_ = Reach::Bar;
                    return Did::Moved;
                case Word::Ok: {
                    const Rate asked = static_cast<Rate>(rate_);
                    if (has_rating_ && rating_ == asked) {
                        has_rating_ = false;
                    } else {
                        has_rating_ = true;
                        rating_ = asked;
                    }
                    return Did::Rated;
                }
                default:
                    return Did::Nothing;
            }
        case Reach::Top: {
            const std::vector<Control> row = controls();
            const int at = top();
            switch (word) {
                case Word::Left:
                    if (at > 0) {
                        top_ = at - 1;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Right:
                    if (at + 1 < static_cast<int>(row.size())) {
                        top_ = at + 1;
                        return Did::Moved;
                    }
                    return Did::Nothing;
                case Word::Down:
                    zone_ = paused() ? Reach::Rate : Reach::Bar;
                    return Did::Moved;
                case Word::Ok:
                    switch (row[static_cast<std::size_t>(at)]) {
                        case Control::Back:
                            return Did::Went;
                        case Control::Restart:
                            if (live()) {
                                return Did::Nothing;
                            }
                            seek_to_ms_ = 0;
                            return Did::Seek;
                        case Control::Next:
                            next_episode_ = play_.next_episode;
                            return Did::Next;
                        case Control::Episodes:
                            return has_episodes_ ? Did::Episodes : Did::Nothing;
                        case Control::Report:
                            return can_report_ ? Did::Report : Did::Nothing;
                    }
                    return Did::Nothing;
                default:
                    return Did::Nothing;
            }
        }
    }
    return Did::Nothing;
}

std::string Watch::saying(const Words &words) const {
    const std::vector<Track> files = effectiveFiles();
    const bool can_cycle = canCycleSubtitleFile(play_);
    if (panel_.open()) {
        return panel_.saying(audio_, text_, files, can_cycle, words);
    }
    if (asking()) {
        return lookup(words, stillKey(stay_));
    }
    if (failed()) {
        return !play_.notice.empty() ? play_.notice : lookup(words, "error.no_source");
    }
    if (!shown_) {
        const Moment active = moment();
        if (active.active()) {
            return active.word(words);
        }
        return play_.name;
    }
    const std::vector<Control> row = controls();
    switch (zone_) {
        case Reach::Top:
            return lookup(words, controlKey(row[static_cast<std::size_t>(top())]));
        case Reach::Rate:
            return lookup(words, rateKey(static_cast<Rate>(rate_)));
        case Reach::Tracks: {
            std::vector<Choice> choices =
                choicesOf(audio_, text_, files, language_, words, activeRatePercent(play_), can_cycle);
            if (live()) {
                choices.erase(
                    std::remove_if(choices.begin(), choices.end(),
                                   [](const Choice &choice) { return choice.speed; }),
                    choices.end());
            }
            if (track_ >= 0 && static_cast<std::size_t>(track_) < choices.size()) {
                return choices[static_cast<std::size_t>(track_)].word;
            }
            return std::string();
        }
        case Reach::Bar:
            return lookup(words, transportKey(!paused()));
    }
    return std::string();
}

} // namespace streams::watch
