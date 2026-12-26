#if canImport(Contract)
import Contract

// Test fixtures: the memberwise spellings the JSON types had, over the protobuf messages, so a
// fixture says what is set and leaves the rest absent (decision 82, D3). Parameters are in the
// alphabetical order the old types used.

extension Contract.TitleDetail {
    public init(
        age: Contract.AgeMark? = nil,
        availableFrom: Contract.CalendarDay? = nil,
        genres: [String]? = nil,
        images: [Contract.Image]? = nil,
        inList: Bool? = nil,
        moreLikeThis: [Contract.Tile]? = nil,
        name: String? = nil,
        overview: String? = nil,
        rating: Contract.Rating? = nil,
        reminderSet: Bool? = nil,
        resume: Contract.Resume? = nil,
        runtimeMin: Int? = nil,
        seasons: [Contract.SeasonSummary]? = nil,
        title: Contract.TitleKey? = nil,
        year: Int? = nil
    ) {
        self = .with {
            if let age { $0.age = age }
            if let availableFrom { $0.availableFrom = availableFrom }
            if let genres { $0.genres = genres }
            if let images { $0.images = images }
            if let inList { $0.inList = inList }
            if let moreLikeThis { $0.moreLikeThis = moreLikeThis }
            if let name { $0.name = name }
            if let overview { $0.overview = overview }
            if let rating { $0.rating = rating }
            if let reminderSet { $0.reminderSet = reminderSet }
            if let resume { $0.resume = resume }
            if let runtimeMin { $0.runtimeMin = UInt32(runtimeMin) }
            if let seasons { $0.seasons = seasons }
            if let title { $0.title = title }
            if let year { $0.year = UInt32(year) }
        }
    }
}

extension Contract.Tile {
    public init(
        badges: [Contract.Badge]? = nil,
        episode: Contract.EpisodeRef? = nil,
        images: [Contract.Image]? = nil,
        name: String? = nil,
        percent: Int? = nil,
        tags: [String]? = nil,
        title: Contract.TitleKey? = nil
    ) {
        self = .with {
            if let badges { $0.badges = badges }
            if let episode { $0.episode = episode }
            if let images { $0.images = images }
            if let name { $0.name = name }
            if let percent { $0.percent = UInt32(percent) }
            if let tags { $0.tags = tags }
            if let title { $0.title = title }
        }
    }
}

extension Contract.Screen {
    public init(
        cursor: String? = nil,
        name: Contract.ScreenName? = nil,
        refreshOn: [Contract.RefreshTrigger]? = nil,
        sections: [Contract.Section]? = nil,
        ttlS: Int? = nil
    ) {
        self = .with {
            if let cursor { $0.cursor = cursor }
            if let name { $0.name = name }
            if let refreshOn { $0.refreshOn = refreshOn }
            if let sections { $0.sections = sections }
            if let ttlS { $0.ttlS = UInt32(ttlS) }
        }
    }
}

extension Contract.PlayView {
    public init(
        activeSubtitleFile: String? = nil,
        attempt: String? = nil,
        episode: Contract.EpisodeRef? = nil,
        nextEpisode: Contract.EpisodeRef? = nil,
        ratePercent: Int? = nil,
        state: Contract.PlayState? = nil,
        stillAsking: Bool? = nil,
        subtitles: Contract.SubtitleList? = nil,
        title: Contract.TitleKey? = nil,
        windows: [Contract.TimeWindow]? = nil
    ) {
        self = .with {
            if let activeSubtitleFile { $0.activeSubtitleFile = activeSubtitleFile }
            if let attempt { $0.attempt = attempt }
            if let episode { $0.episode = episode }
            if let nextEpisode { $0.nextEpisode = nextEpisode }
            if let ratePercent { $0.ratePercent = UInt32(ratePercent) }
            if let state { $0.state = state }
            if let stillAsking { $0.stillAsking = stillAsking }
            if let subtitles { $0.subtitles = subtitles }
            if let title { $0.title = title }
            if let windows { $0.windows = windows }
        }
    }
}

extension Contract.SeasonSummary {
    public init(
        episodeCount: Int? = nil,
        number: Int? = nil
    ) {
        self = .with {
            if let episodeCount { $0.episodeCount = UInt32(episodeCount) }
            if let number { $0.number = UInt32(number) }
        }
    }
}

extension Contract.Track {
    public init(
        id: String? = nil,
        label: String? = nil,
        lang: String? = nil,
        selected: Bool? = nil
    ) {
        self = .with {
            if let id { $0.id = id }
            if let label { $0.label = label }
            if let lang { $0.lang = lang }
            if let selected { $0.selected = selected }
        }
    }
}

extension Contract.Suggestions {
    public init(
        items: [String]? = nil
    ) {
        self = .with {
            if let items { $0.items = items }
        }
    }
}

extension Contract.Section {
    public init(
        cursor: String? = nil,
        id: String? = nil,
        kind: Contract.SectionKind? = nil,
        notice: Contract.Notice? = nil,
        tiles: [Contract.Tile]? = nil,
        title: String? = nil
    ) {
        self = .with {
            if let cursor { $0.cursor = cursor }
            if let id { $0.id = id }
            if let kind { $0.kind = kind }
            if let notice { $0.notice = notice }
            if let tiles { $0.tiles = tiles }
            if let title { $0.title = title }
        }
    }
}

extension Contract.Episode {
    public init(
        images: [Contract.Image]? = nil,
        name: String? = nil,
        number: Int? = nil,
        overview: String? = nil,
        percent: Int? = nil,
        runtimeMin: Int? = nil
    ) {
        self = .with {
            if let images { $0.images = images }
            if let name { $0.name = name }
            if let number { $0.number = UInt32(number) }
            if let overview { $0.overview = overview }
            if let percent { $0.percent = UInt32(percent) }
            if let runtimeMin { $0.runtimeMin = UInt32(runtimeMin) }
        }
    }
}

extension Contract.Badge {
    public init(
        kind: Contract.BadgeKind? = nil,
        rank: Int? = nil
    ) {
        self = .with {
            if let kind { $0.kind = kind }
            if let rank { $0.rank = UInt32(rank) }
        }
    }
}

extension Contract.TimeWindow {
    public init(
        endMs: Int? = nil,
        kind: Contract.WindowKind? = nil,
        seekToMs: Int? = nil,
        startMs: Int? = nil,
        text: String? = nil
    ) {
        self = .with {
            if let endMs { $0.endMs = UInt64(endMs) }
            if let kind { $0.kind = kind }
            if let seekToMs { $0.seekToMs = UInt64(seekToMs) }
            if let startMs { $0.startMs = UInt64(startMs) }
            if let text { $0.text = text }
        }
    }
}

extension Contract.Season {
    public init(
        episodes: [Contract.Episode]? = nil,
        name: String? = nil,
        number: Int? = nil
    ) {
        self = .with {
            if let episodes { $0.episodes = episodes }
            if let name { $0.name = name }
            if let number { $0.number = UInt32(number) }
        }
    }
}

extension Contract.PublicTitles {
    public init(
        titles: [Contract.TitleDetail]? = nil
    ) {
        self = .with {
            if let titles { $0.titles = titles }
        }
    }
}

extension Contract.Notifications {
    public init(
        cursor: String? = nil,
        hasMore: Bool? = nil,
        items: [Contract.NoticeItem]? = nil
    ) {
        self = .with {
            if let cursor { $0.cursor = cursor }
            if let hasMore { $0.hasMore_p = hasMore }
            if let items { $0.items = items }
        }
    }
}

extension Contract.NoticeItem {
    public init(
        date: Contract.CalendarDay? = nil,
        id: String? = nil,
        kind: Contract.NoticeKind? = nil,
        tile: Contract.Tile? = nil,
        unread: Bool? = nil
    ) {
        self = .with {
            if let date { $0.date = date }
            if let id { $0.id = id }
            if let kind { $0.kind = kind }
            if let tile { $0.tile = tile }
            if let unread { $0.unread = unread }
        }
    }
}

extension Contract.EpisodeRef {
    public init(
        episode: Int? = nil,
        season: Int? = nil
    ) {
        self = .with {
            if let episode { $0.episode = UInt32(episode) }
            if let season { $0.season = UInt32(season) }
        }
    }
}

extension Contract.GateView {
    public init(
        ask: Bool? = nil
    ) {
        self = .with {
            if let ask { $0.ask = ask }
        }
    }
}

#endif

import Foundation
import SwiftProtobuf

/// A message as the core's protobuf wire carries it, for a test's canned answer.
public func wire<M: SwiftProtobuf.Message>(_ message: M) -> Data {
    try! message.serializedData()
}
