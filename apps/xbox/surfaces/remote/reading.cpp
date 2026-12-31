#include "reading.h"

#include <algorithm>

#include "paint.h"

namespace streams::reading {
namespace {

// The tab that has nothing to show yet. The server builds no rows for it. `Page.kt:21`.
const char *const Games = "games";

// The item of the bar that is not a tab of it. `TopBar.kt:42`.
const char *const Genre = "genre";

// How many tabs the bar holds. `TopBar.kt:42`.
constexpr std::size_t Tabs = 6;

// The section kinds this surface draws as a row of tiles. Anything else is not a row.
// `Page.kt:24`.
bool isRow(const contract::SectionKind &kind) {
    return kind.value == contract::SectionKind::row || kind.value == contract::SectionKind::ranked ||
           kind.value == contract::SectionKind::continue_ ||
           kind.value == contract::SectionKind::grid;
}

// A section with no tiles is not drawn: a row with no titles in it is an empty line under a name.
// `Page.kt:59`.
bool filled(const contract::Section &section) {
    return section.tiles.has_value() && !section.tiles->empty();
}

void addFilledRows(std::vector<contract::Section> &into,
                   const std::vector<contract::Section> &from) {
    for (const contract::Section &section : from) {
        if (filled(section) && isRow(section.kind)) {
            into.push_back(section);
        }
    }
}

// Scales a 1920x1080 reference width into rendered pixels for `screen_wide`.
constexpr int refPx(int ref, int screen_wide) {
    return screen_wide > 0 ? (ref * screen_wide + 960) / 1920 : ref;
}

// Narrowest picture with this role whose width is at least `width_px` (or widest if none is wide
// enough; first of the role when no widths are given or `width_px <= 0`).
std::string roled(const std::optional<std::vector<contract::Image>> &images,
                  std::string_view role, int width_px = 0) {
    if (!images.has_value()) {
        return std::string();
    }
    const contract::Image *first = nullptr;
    const contract::Image *best_fit = nullptr;
    const contract::Image *widest = nullptr;
    for (const contract::Image &image : *images) {
        if (image.role.value != role || image.url.empty()) {
            continue;
        }
        if (first == nullptr) {
            first = &image;
        }
        if (image.width.has_value() && *image.width > 0) {
            const std::int64_t w = *image.width;
            if (widest == nullptr || w > *widest->width) {
                widest = &image;
            }
            if (width_px > 0 && w >= width_px &&
                (best_fit == nullptr || w < *best_fit->width)) {
                best_fit = &image;
            }
        }
    }
    if (first == nullptr) {
        return std::string();
    }
    if (width_px <= 0 || widest == nullptr) {
        return first->url;
    }
    return best_fit != nullptr ? best_fit->url : widest->url;
}

} // namespace

bool answerIsThisPage(const std::string &current, const std::optional<std::string> &asked,
                      const std::string &answerName) {
    return current != Games && (!asked.has_value() || *asked == answerName);
}

std::vector<contract::Section> rowsOn(const std::string &current,
                                      const std::optional<std::string> &asked,
                                      const std::string &answerName,
                                      const std::vector<contract::Section> &answer,
                                      const std::vector<contract::Section> &extra) {
    std::vector<contract::Section> out;
    const bool includeAnswer = current != Games;
    const bool includeExtra = answerIsThisPage(current, asked, answerName);
    out.reserve((includeAnswer ? answer.size() : 0) + (includeExtra ? extra.size() : 0));
    if (includeAnswer) {
        addFilledRows(out, answer);
    }
    if (includeExtra) {
        addFilledRows(out, extra);
    }
    return out;
}

std::optional<contract::Tile> heroOn(const std::string &current,
                                     const std::vector<contract::Section> &answer) {
    if (current == Games) {
        return std::nullopt;
    }
    for (const contract::Section &section : answer) {
        if (!filled(section)) {
            continue;
        }
        if (section.kind.value == contract::SectionKind::hero) {
            return (*section.tiles)[0];
        }
    }
    return std::nullopt;
}

std::string wide(const std::optional<std::vector<contract::Image>> &images, int width_px) {
    std::string found = roled(images, contract::ImageRole::backdrop, width_px);
    if (!found.empty()) {
        return found;
    }
    found = roled(images, contract::ImageRole::still, width_px);
    if (!found.empty()) {
        return found;
    }
    return roled(images, contract::ImageRole::poster, width_px);
}

std::string tall(const std::optional<std::vector<contract::Image>> &images, int width_px) {
    const std::string found = roled(images, contract::ImageRole::poster, width_px);
    return found.empty() ? wide(images, width_px) : found;
}

std::string logo(const std::optional<std::vector<contract::Image>> &images) {
    return roled(images, contract::ImageRole::logo);
}

std::string face(const contract::Profile &person, const std::string &server) {
    if (!person.avatar.has_value()) {
        return std::string();
    }
    const std::string &avatar = *person.avatar;
    if (avatar.rfind('/', 0) == 0) {
        return server + avatar;
    }
    if (avatar.rfind("http", 0) == 0) {
        return avatar;
    }
    return std::string();
}

std::vector<contract::NavItem> tabs(const std::vector<contract::NavItem> &nav) {
    std::vector<contract::NavItem> out;
    for (const contract::NavItem &item : nav) {
        if (item.screen.value == Genre) {
            continue;
        }
        out.push_back(item);
        if (out.size() == Tabs) {
            break;
        }
    }
    return out;
}

place::Feed::Card cardOf(const contract::Tile &tile, int screen_wide) {
    place::Feed::Card card;
    card.key = tile.title.value;
    card.name = tile.name;
    card.tall = tall(tile.images, refPx(paint::Row::TILE_WIDE, screen_wide));
    card.wide = wide(tile.images, refPx(paint::Row::CARD_WIDE, screen_wide));
    card.logo = logo(tile.images);
    if (tile.percent.has_value()) {
        card.has_percent = true;
        card.percent = static_cast<int>(
            std::min<std::int64_t>(std::max<std::int64_t>(*tile.percent, 0), 100));
    }
    if (tile.episode.has_value()) {
        card.has_episode = true;
        card.season = tile.episode->season;
        card.episode = tile.episode->episode;
    }
    if (tile.badges.has_value()) {
        card.badges.reserve(tile.badges->size());
        for (const contract::Badge &badge : *tile.badges) {
            place::Feed::Card::Mark mark;
            mark.kind = badge.kind.value;
            mark.has_rank = badge.rank.has_value();
            mark.rank = badge.rank.value_or(0);
            card.badges.push_back(std::move(mark));
        }
    }
    return card;
}

place::Feed feedOf(const std::vector<contract::NavItem> &bar, int active,
                   const std::optional<contract::Profile> &person, const std::string &server,
                   const std::vector<contract::Section> &rows,
                   const std::optional<contract::Tile> &lead, const std::string &empty,
                   int unread, int screen_wide) {
    place::Feed feed;
    feed.tabs.reserve(bar.size());
    for (const contract::NavItem &item : bar) {
        place::Feed::Tab tab;
        tab.label = item.label;
        tab.screen = item.screen.value;
        feed.tabs.push_back(std::move(tab));
    }
    feed.active = active;
    if (person.has_value()) {
        feed.has_who = true;
        feed.has_bell = true;
        feed.unread = std::max(0, unread);
        feed.who.name = person->name;
        feed.who.picture = face(*person, server);
        feed.who.kids = person->kids;
    }
    feed.server = server;
    feed.rows.reserve(rows.size());
    for (const contract::Section &section : rows) {
        place::Feed::Row row;
        row.id = section.id;
        row.title = section.title.value_or(std::string());
        row.kind = section.kind.value;
        row.cursor = section.cursor.value_or(std::string());
        if (section.tiles.has_value()) {
            row.cards.reserve(section.tiles->size());
            for (const contract::Tile &tile : *section.tiles) {
                row.cards.push_back(cardOf(tile, screen_wide));
            }
        }
        feed.rows.push_back(std::move(row));
    }
    if (lead.has_value()) {
        feed.has_hero = true;
        feed.hero = cardOf(*lead, screen_wide);
        feed.hero.wide = wide(lead->images, refPx(paint::Hero::WIDE, screen_wide));
    }
    feed.empty = empty;
    return feed;
}

watch::Window windowOf(const contract::TimeWindow &window) {
    watch::Window out;
    out.kind = window.kind.value;
    out.start_ms = window.start_ms;
    out.end_ms = window.end_ms;
    out.has_seek_to = window.seek_to_ms.has_value();
    out.seek_to_ms = window.seek_to_ms.value_or(0);
    out.text = window.text.value_or(std::string());
    return out;
}

std::vector<watch::Window> windowsOf(const std::vector<contract::TimeWindow> &windows) {
    std::vector<watch::Window> out;
    out.reserve(windows.size());
    for (const contract::TimeWindow &window : windows) {
        out.push_back(windowOf(window));
    }
    return out;
}

std::vector<watch::SubtitleLanguage> subtitlesOf(const contract::SubtitleList &list) {
    std::vector<watch::SubtitleLanguage> out;
    out.reserve(list.languages.size());
    for (const contract::SubtitleLanguage &lang : list.languages) {
        watch::SubtitleLanguage mapped;
        mapped.lang = lang.lang;
        mapped.label = lang.label;
        mapped.files.reserve(lang.files.size());
        for (const contract::SubtitleFile &file : lang.files) {
            mapped.files.push_back(
                watch::SubtitleFile{file.id, file.hearing_impaired.value_or(false)});
        }
        out.push_back(std::move(mapped));
    }
    return out;
}

std::vector<watch::Cue> cuesOf(const contract::SubtitleBody &body) {
    std::vector<watch::Cue> out;
    out.reserve(body.cues.size());
    for (const contract::Cue &cue : body.cues) {
        out.push_back(watch::Cue{cue.start_ms, cue.end_ms, cue.text});
    }
    return out;
}

watch::Play playOf(const contract::PlayView &view) {
    watch::Play out;
    out.title = view.title.value;
    if (view.state.value == contract::PlayState::resolving) {
        out.state = watch::State::Resolving;
    } else if (view.state.value == contract::PlayState::starting) {
        out.state = watch::State::Starting;
    } else if (view.state.value == contract::PlayState::playing) {
        out.state = watch::State::Playing;
    } else if (view.state.value == contract::PlayState::paused) {
        out.state = watch::State::Paused;
    } else if (view.state.value == contract::PlayState::stalled) {
        out.state = watch::State::Stalled;
    } else if (view.state.value == contract::PlayState::switching) {
        out.state = watch::State::Switching;
    } else if (view.state.value == contract::PlayState::ended) {
        out.state = watch::State::Ended;
    } else if (view.state.value == contract::PlayState::failed) {
        out.state = watch::State::Failed;
    }
    if (view.episode.has_value()) {
        out.has_episode = true;
        out.episode.season = view.episode->season;
        out.episode.episode = view.episode->episode;
    }
    if (view.next_episode.has_value()) {
        out.has_next_episode = true;
        out.next_episode.season = view.next_episode->season;
        out.next_episode.episode = view.next_episode->episode;
    }
    out.still_asking = view.still_asking.value_or(false);
    const std::int64_t raw_rate = view.rate_percent.value_or(100);
    out.rate_percent = raw_rate > 0 ? static_cast<int>(raw_rate) : 100;
    out.active_subtitle_file = view.active_subtitle_file.value_or(std::string());
    if (view.subtitles.has_value()) {
        out.subtitles = subtitlesOf(*view.subtitles);
    }
    if (view.windows.has_value()) {
        out.windows = windowsOf(*view.windows);
    }
    return out;
}

namespace {

help::BlockKind blockKindOf(const contract::HelpBlockKind &kind) {
    if (kind.value == contract::HelpBlockKind::paragraph) {
        return help::BlockKind::Paragraph;
    }
    if (kind.value == contract::HelpBlockKind::heading) {
        return help::BlockKind::Heading;
    }
    if (kind.value == contract::HelpBlockKind::steps) {
        return help::BlockKind::Steps;
    }
    if (kind.value == contract::HelpBlockKind::list) {
        return help::BlockKind::List;
    }
    if (kind.value == contract::HelpBlockKind::note) {
        return help::BlockKind::Note;
    }
    if (kind.value == contract::HelpBlockKind::tool) {
        return help::BlockKind::Tool;
    }
    return help::BlockKind::Unknown;
}

help::ArticleLink articleLinkOf(const contract::HelpLink &link) {
    help::ArticleLink out;
    out.slug = link.slug;
    out.title = link.title;
    out.summary = link.summary.value_or(std::string());
    return out;
}

} // namespace

std::vector<help::Section> helpSectionsOf(const std::vector<contract::HelpSection> &sections) {
    std::vector<help::Section> out;
    out.reserve(sections.size());
    for (const contract::HelpSection &section : sections) {
        help::Section mapped;
        mapped.title = section.title.value_or(std::string());
        mapped.folded = section.folded.value_or(false);
        for (const contract::HelpBlock &block : section.blocks) {
            help::Block b;
            b.kind = blockKindOf(block.kind);
            b.tool = block.tool.value_or(std::string());
            if (block.lines.has_value()) {
                for (const contract::HelpLine &line : *block.lines) {
                    help::Line l;
                    for (const contract::HelpRun &run : line.runs) {
                        help::Run r;
                        r.text = run.text;
                        r.bold = run.bold.value_or(false);
                        r.link = run.link.value_or(std::string());
                        l.runs.push_back(r);
                    }
                    b.lines.push_back(l);
                }
            }
            mapped.blocks.push_back(b);
        }
        out.push_back(mapped);
    }
    return out;
}

help::Home helpHomeOf(const contract::HelpHome &home) {
    help::Home out;
    for (const contract::HelpTopic &topic : home.topics) {
        help::Topic t;
        t.id = topic.id;
        t.title = topic.title;
        for (const contract::HelpGroup &group : topic.groups) {
            help::Group g;
            g.id = group.id;
            g.title = group.title;
            for (const contract::HelpLink &article : group.articles) {
                g.articles.push_back(articleLinkOf(article));
            }
            t.groups.push_back(g);
        }
        out.topics.push_back(t);
    }
    for (const contract::HelpPolicyLink &policy : home.policies) {
        out.policies.push_back(help::PolicyLink{policy.id, policy.title});
    }
    for (const contract::HelpLink &pop : home.popular) {
        out.popular.push_back(articleLinkOf(pop));
    }
    return out;
}

help::Document helpArticleOf(const contract::HelpArticle &article) {
    help::Document out;
    out.id = article.slug;
    out.title = article.title;
    out.sections = helpSectionsOf(article.sections);
    return out;
}

help::Document helpPolicyOf(const contract::HelpPolicy &policy) {
    help::Document out;
    out.id = policy.id;
    out.title = policy.title;
    out.updated = policy.updated.value_or(std::string());
    out.sections = helpSectionsOf(policy.sections);
    return out;
}

settings::Language languageOf(const contract::Language &lang) {
    settings::Language out;
    out.code = lang.code;
    out.name = lang.name;
    out.rtl = lang.dir.has_value() && lang.dir->value == contract::TextDirection::rtl;
    return out;
}

std::vector<settings::Language> languagesOf(const std::vector<contract::Language> &list) {
    std::vector<settings::Language> out;
    out.reserve(list.size());
    for (const contract::Language &lang : list) {
        out.push_back(languageOf(lang));
    }
    return out;
}

settings::Device deviceOf(const contract::DeviceSession &device) {
    settings::Device out;
    out.id = device.id;
    out.name = device.name;
    out.device_class = device.class_.value;
    out.last_seen_ms = device.last_seen_ms;
    out.current = device.current;
    return out;
}

std::vector<settings::Device> devicesOf(const std::vector<contract::DeviceSession> &list) {
    std::vector<settings::Device> out;
    out.reserve(list.size());
    for (const contract::DeviceSession &device : list) {
        out.push_back(deviceOf(device));
    }
    return out;
}

settings::AccountInfo accountOf(const contract::Account &account) {
    settings::AccountInfo out;
    out.email = account.email;
    out.first_name = account.first_name;
    out.last_name = account.last_name;
    return out;
}

settings::Preferences preferencesOf(const contract::ProfileSettings &settings) {
    settings::Preferences out;
    out.autoplay_next = settings.autoplay_next;
    out.autoplay_previews = settings.autoplay_previews;
    out.audio_language = settings.audio_language.value_or(std::string());
    out.subtitle_language = settings.subtitle_language.value_or(std::string());
    if (settings.subtitle_style.has_value()) {
        const auto &style = *settings.subtitle_style;
        if (const auto s = style.find("size"); s != style.end()) {
            out.sub_size = s->second;
        }
        if (const auto c = style.find("color"); c != style.end()) {
            out.sub_color = c->second;
        }
        if (const auto b = style.find("background"); b != style.end()) {
            out.sub_bg = b->second;
        }
    }
    return out;
}

std::vector<gate::AvatarRow> avatarSetsOf(const contract::AvatarSets &sets) {
    std::vector<gate::AvatarRow> out;
    out.reserve(sets.sets.size());
    for (const contract::AvatarSet &set : sets.sets) {
        gate::AvatarRow row;
        row.label = set.name;
        for (const contract::AvatarPicture &pic : set.pictures) {
            row.pictures.push_back(pic.path);
        }
        out.push_back(row);
    }
    return out;
}

gate::Person personOf(const contract::Profile &profile, const std::string &server) {
    gate::Person out;
    out.id = profile.id;
    out.name = profile.name;
    out.picture = face(profile, server);
    out.kids = profile.kids;
    out.has_pin = profile.has_pin;
    out.language = profile.language.value_or(std::string());
    out.main = profile.main;
    out.avatar = profile.avatar.value_or(std::string());
    return out;
}

std::vector<gate::FeatureItem> gateTitlesOf(const contract::ProfileGate &gate, int screen_wide) {
    std::vector<gate::FeatureItem> out;
    out.reserve(gate.titles.size());
    const int backdrop_px = refPx(1440, screen_wide);
    for (const contract::GateTitle &entry : gate.titles) {
        gate::FeatureItem item;
        item.key = entry.tile.title.value;
        item.name = entry.tile.name;
        item.backdrop = wide(entry.tile.images, backdrop_px);
        item.logo = logo(entry.tile.images);
        item.line_kind = entry.line.kind.value;
        if (entry.line.media.has_value()) {
            item.media = entry.line.media->value;
        }
        item.has_rank = entry.line.rank.has_value();
        item.rank = entry.line.rank.value_or(0);
        if (entry.line.date.has_value()) {
            item.date = entry.line.date->value;
        }
        out.push_back(std::move(item));
    }
    return out;
}

std::string noticeKindKey(const contract::NoticeKind &kind) {
    if (kind.value == contract::NoticeKind::coming) {
        return "notification.coming";
    }
    if (kind.value == contract::NoticeKind::reminder_live) {
        return "notification.reminder_live";
    }
    if (kind.value == contract::NoticeKind::new_arrival) {
        return "notification.new_arrival";
    }
    if (kind.value == contract::NoticeKind::new_season) {
        return "notification.new_season";
    }
    if (kind.value == contract::NoticeKind::new_episode) {
        return "notification.new_episode";
    }
    return std::string();
}

notifications::Notices notificationsOf(const contract::Notifications &answer, int screen_wide) {
    notifications::Notices out;
    out.cursor = answer.cursor.value_or(std::string());
    out.more = answer.has_more;
    out.items.reserve(answer.items.size());
    const int still_px = refPx(paint::Notifications::STILL_WIDE, screen_wide);
    for (const contract::NoticeItem &item : answer.items) {
        notifications::Notice row;
        row.id = item.id;
        row.key = item.tile.title.value;
        row.name = item.tile.name;
        row.still = wide(item.tile.images, still_px);
        row.kind = noticeKindKey(item.kind);
        row.day = item.date.value;
        row.unread = item.unread;
        out.items.push_back(std::move(row));
    }
    return out;
}

int unreadCountOf(const contract::NotificationCount &count) {
    return static_cast<int>(std::max<std::int64_t>(0, count.unread));
}

std::vector<std::string> suggestionsOf(const contract::Suggestions &answer) {
    std::vector<std::string> out;
    for (const std::string &item : answer.items) {
        if (!search::trimQuery(item).empty()) {
            out.push_back(item);
        }
    }
    return out;
}

std::vector<search::GenreItem> genreItemsOf(const std::vector<contract::NavItem> &nav) {
    std::vector<search::GenreItem> out;
    for (const contract::NavItem &item : nav) {
        if (item.screen.value != Genre || !item.genre.has_value() || item.genre->empty()) {
            continue;
        }
        out.push_back(search::GenreItem{item.label, *item.genre});
        if (out.size() >= static_cast<std::size_t>(search::GenresLimit)) {
            break;
        }
    }
    return out;
}

title::Detail detailOf(const contract::TitleDetail &detail, int screen_wide) {
    title::Detail out;
    out.key = detail.title.value;
    out.name = detail.name;
    out.logo = logo(detail.images);
    out.backdrop = wide(detail.images, refPx(paint::Ref::W, screen_wide));
    out.overview = detail.overview.value_or(std::string());
    out.year = detail.year.value_or(0);
    out.runtime_min = detail.runtime_min.value_or(0);
    if (detail.genres.has_value()) {
        out.genres = *detail.genres;
    }
    if (detail.cast.has_value()) {
        out.cast = *detail.cast;
    }
    if (detail.made_by.has_value()) {
        out.made_by = *detail.made_by;
    }
    if (detail.age.has_value()) {
        out.age_label = detail.age->label;
        out.age_tone = detail.age->tone.value;
    }
    if (detail.seasons.has_value()) {
        for (const contract::SeasonSummary &season : *detail.seasons) {
            out.seasons.push_back(title::Season{season.number, season.episode_count});
        }
    }
    if (detail.more_like_this.has_value()) {
        for (const contract::Tile &tile : *detail.more_like_this) {
            out.more.push_back(cardOf(tile, screen_wide));
        }
    }
    out.in_list = detail.in_list.value_or(false);
    if (detail.rating.has_value()) {
        out.has_rating = true;
        if (detail.rating->value == contract::Rating::down) {
            out.rating = title::Face::Down;
        } else if (detail.rating->value == contract::Rating::love) {
            out.rating = title::Face::Love;
        } else {
            out.rating = title::Face::Up;
        }
    }
    if (detail.resume.has_value()) {
        out.has_resume = true;
        out.resume_position_s = detail.resume->position_s;
        if (detail.resume->episode.has_value()) {
            out.resume_episode = true;
            out.resume_season = detail.resume->episode->season;
            out.resume_number = detail.resume->episode->episode;
        }
    }
    return out;
}

std::vector<title::Episode> episodesOf(const contract::Season &season, int screen_wide) {
    std::vector<title::Episode> out;
    out.reserve(season.episodes.size());
    const int still_px = refPx(paint::Episodes::STILL_WIDE, screen_wide);
    for (const contract::Episode &ep : season.episodes) {
        title::Episode item;
        item.number = ep.number;
        item.name = ep.name;
        item.still = wide(ep.images, still_px);
        item.overview = ep.overview.value_or(std::string());
        if (ep.percent.has_value()) {
            item.has_percent = true;
            item.percent = static_cast<int>(
                std::min<std::int64_t>(std::max<std::int64_t>(*ep.percent, 0), 100));
        }
        item.runtime_min = ep.runtime_min.value_or(0);
        out.push_back(std::move(item));
    }
    return out;
}

search::Recommended recommendedFromScreen(const contract::Screen &screen, int screen_wide) {
    search::Recommended out;
    for (const contract::Section &section : screen.sections) {
        if (section.id != "recommended" || section.kind.value != contract::SectionKind::grid ||
            !filled(section)) {
            continue;
        }
        out.title = section.title.value_or(std::string());
        for (const contract::Tile &tile : *section.tiles) {
            out.cards.push_back(cardOf(tile, screen_wide));
            if (out.cards.size() >= static_cast<std::size_t>(search::OfferedLimit)) {
                break;
            }
        }
        break;
    }
    return out;
}

} // namespace streams::reading
