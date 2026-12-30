package streams.phone

import streams.ports.titleKey
import contract.v1.AccountStep
import contract.v1.AccountStepState
import contract.v1.AccountStepView
import contract.v1.AgeMark
import contract.v1.AgeTone
import contract.v1.Badge
import contract.v1.BadgeKind
import contract.v1.CalendarDay
import contract.v1.Episode
import contract.v1.EpisodeRef
import contract.v1.NavItem
import contract.v1.NoticeItem
import contract.v1.NoticeKind
import contract.v1.Notifications
import contract.v1.PlayState
import contract.v1.PlayView
import contract.v1.Profile
import contract.v1.RouteTarget
import contract.v1.Screen
import contract.v1.ScreenName
import contract.v1.Season
import contract.v1.SeasonSummary
import contract.v1.Section
import contract.v1.SectionKind
import contract.v1.Target
import contract.v1.Tile
import contract.v1.TitleDetail
import contract.v1.TitleKey
import streams.ports.Seen

/**
 * What a screen is handed so that it draws the thing it is for.
 *
 * A screen reading test measures what a viewer can hear. A screen handed nothing draws its waiting
 * state, and a sweep over waiting states measures the waiting states -- which is how `SweepTest`
 * came to report "Title: 0 heard" and read it as a fact about the title page rather than about the
 * fixture: `Title.kt:113` returns before it draws anything when the answer in hand is not the
 * answer for the route. Every screen here is given the answer it would have on a device with the
 * page loaded.
 *
 * The words are the real ones, read from `strings/en.json` as `WordsTest` reads them, so a label a
 * test asserts is a label a viewer hears rather than one written twice. The brand in them is a
 * made-up word for `HomeHeardTest`'s reason: a screen that drew a hardcoded name would pass a test
 * written with the real name and fail this one.
 */
internal const val BRAND = "Bramble"

/** The server a fixture names. No request leaves: `Showing` holds every ask unanswered. */
internal const val SERVER = "https://example.test"

/** Every word of the interface, from the one file that holds them, with the brand filled in. */
internal val words: Map<String, String> by lazy {
    readWords("en")
        .mapValues { (_, value) -> value.replace("{brand}", BRAND) }
}

/** The menu, as the server builds it: the pages the chips offer and the ones the bar does. */
internal val menu: List<NavItem> = listOf(
    NavItem.newBuilder()
        .setId("n-home")
        .setLabel(words.getValue("nav.home"))
        .setScreen(ScreenName.SCREEN_NAME_HOME)
        .build(),
    NavItem.newBuilder()
        .setId("n-series")
        .setLabel(words.getValue("nav.series"))
        .setScreen(ScreenName.SCREEN_NAME_SERIES)
        .build(),
    NavItem.newBuilder()
        .setId("n-films")
        .setLabel(words.getValue("nav.films"))
        .setScreen(ScreenName.SCREEN_NAME_FILMS)
        .build(),
    NavItem.newBuilder()
        .setId("n-games")
        .setLabel(words.getValue("nav.games"))
        .setScreen(ScreenName.SCREEN_NAME_GAMES)
        .build(),
    NavItem.newBuilder()
        .setId("n-new")
        .setLabel(words.getValue("nav.new"))
        .setScreen(ScreenName.SCREEN_NAME_NEW)
        .build(),
    NavItem.newBuilder()
        .setId("n-mine")
        .setLabel(words.getValue("nav.mine"))
        .setScreen(ScreenName.SCREEN_NAME_MINE)
        .build(),
    NavItem.newBuilder()
        .setId("g-drama")
        .setLabel("Drama")
        .setScreen(ScreenName.SCREEN_NAME_GENRE)
        .setGenre("drama")
        .build(),
    NavItem.newBuilder()
        .setId("g-comedy")
        .setLabel("Comedy")
        .setScreen(ScreenName.SCREEN_NAME_GENRE)
        .setGenre("comedy")
        .build(),
)

/** The people on this account. Two, so the gate draws a grid rather than one face. */
internal val people: List<Profile> = listOf(
    Profile.newBuilder().setHasPin(false).setId("1").setKids(false).setMain(true).setName("Ada").build(),
    Profile.newBuilder().setHasPin(false).setId("2").setKids(true).setMain(false).setName("Grace").build(),
)

/**
 * A title in a row. No pictures on purpose: `Showing` plugs [streams.ports.NoPictures] in, a tile
 * with no art falls back to the words it is named by, and those words are what is being read.
 */
internal fun tile(number: Int, name: String, percent: Long? = null, badge: BadgeKind? = null) = Tile.newBuilder()
    .setName(name)
    .setTitle(requireNotNull(titleKey("movie:$number")))
    .apply { percent?.toInt()?.let(::setPercent) }
    .addAllTags(listOf("Thriller", "Mystery"))
    .apply { badge?.let { listOf(Badge.newBuilder().setKind(it).build()) }?.let(::addAllBadges) }
    .build()

/** The billboard's title, which the hero section carries one of. */
internal val lead = tile(101, "Lantern Hill")

/** A row of titles, named, with more behind a cursor, so its name is a control that opens it. */
internal fun row(id: String, title: String, kind: SectionKind, from: Int) = Section.newBuilder()
    .setId(id)
    .setKind(kind)
    .setTitle(title)
    .setCursor("page-$id-15")
    .addAllTiles((0 until 6).map {
        tile(
            from + it,
            "$title ${it + 1}",
            percent = if (kind == SectionKind.SECTION_KIND_CONTINUE) 40L else null,
        )
    })
    .build()

/**
 * A built Home page: the hero the billboard draws, and one row of each kind this surface draws
 * differently, because a sweep that saw only the plain row would read neither the ranked numeral
 * nor the continue strip.
 */
internal val homeScreen = Screen.newBuilder()
    .setName(ScreenName.SCREEN_NAME_HOME)
    .setTtlS(60)
    .setCursor("page-home-12")
    .addAllSections(listOf(
        Section.newBuilder().setId("hero").setKind(SectionKind.SECTION_KIND_HERO).addAllTiles(listOf(lead)).build(),
        row("continue", "Continue Watching", SectionKind.SECTION_KIND_CONTINUE, 200),
        row("top10", "Top 10 Films Today", SectionKind.SECTION_KIND_RANKED, 300),
        row("trending", "Trending Now", SectionKind.SECTION_KIND_ROW, 400),
    ))
    .build()

/** A Home a viewer would meet with the page in hand: words, menu, people and the page itself. */
internal fun homeSeen(): Seen = Seen(
    brand = BRAND,
    server = SERVER,
    words = words,
    language = "en",
    route = RouteTarget.newBuilder().setTarget(Target.TARGET_HOME).setScreen(ScreenName.SCREEN_NAME_HOME).build(),
    nav = menu,
    profiles = people,
    active = "1",
    screen = homeScreen,
    unreadNotifications = 3,
)

/** The facts of one film, as the title page is handed them. */
internal val filmDetail = TitleDetail.newBuilder()
    .setTitle(requireNotNull(titleKey("movie:101")))
    .setName("Lantern Hill")
    .setOverview("A keeper of a failing light decides who is told the truth about the rocks.")
    .setYear(2024)
    .setRuntimeMin(104)
    .addAllGenres(listOf("Drama", "Mystery"))
    .setAge(AgeMark.newBuilder().setLabel("12").setTone(AgeTone.AGE_TONE_YELLOW).build())
    .setInList(false)
    .setReminderSet(false)
    .addAllMoreLikeThis((0 until 4).map { tile(500 + it, "More like this ${it + 1}") })
    .build()

/** The same for a series, which draws the season picker and the episode list. */
internal val seriesDetail = filmDetail.toBuilder()
    .setTitle(requireNotNull(titleKey("tv:102")))
    .setName("The Long Quiet")
    .addAllSeasons(listOf(SeasonSummary.newBuilder().setNumber(1).setEpisodeCount(2).build()))
    .build()

/** The episodes of that series' first season, as `/v1/titles/tv/102/seasons/1` answers. */
internal val firstSeason = Season.newBuilder()
    .setNumber(1)
    .setName("Season 1")
    .addAllEpisodes(listOf(
        Episode.newBuilder().setNumber(1).setName("The Arrival").setOverview("She arrives.").setRuntimeMin(48).build(),
        Episode.newBuilder().setNumber(2).setName("The Letter").setOverview("A letter arrives.").setRuntimeMin(51).build(),
    ))
    .build()

/** That season as the body of an answer, for a test that answers the ask the page makes. */
internal fun seasonBody(): ByteArray = firstSeason.toByteArray()

/** A title page whose answer is for the title the route names, so it draws rather than returns. */
internal fun titleSeen(of: TitleDetail = filmDetail): Seen = homeSeen().copy(
    route = RouteTarget.newBuilder().setTarget(Target.TARGET_TITLE).setTitle(of.title).build(),
    detail = of,
    screen = null,
)

/** A player with a film playing, so the controls draw and the clock says a real time. */
internal fun watchSeen(): Seen = homeSeen().copy(
    route = RouteTarget.newBuilder().setTarget(Target.TARGET_WATCH).setTitle(filmDetail.title).build(),
    screen = null,
    detail = filmDetail,
    play = PlayView.newBuilder().setTitle(filmDetail.title).setState(PlayState.PLAY_STATE_PLAYING).build(),
    positionMs = 1_800_000,
    lengthMs = 6_240_000,
)

/** The core's word that the mail with a sign-in code has gone out. */
internal fun codeSent(resendIn: Int, expiresIn: Int = 600): AccountStepView = AccountStepView.newBuilder()
    .setStep(AccountStep.ACCOUNT_STEP_SEND_CODE)
    .setState(AccountStepState.ACCOUNT_STEP_STATE_DONE)
    .setResendIn(resendIn)
    .setExpiresIn(expiresIn)
    .build()

/** The notifications page's route. The feed itself arrives as an answer, below. */
internal fun noticesSeen(): Seen = homeSeen().copy(
    route = RouteTarget.newBuilder().setTarget(Target.TARGET_SCREEN).setScreen(ScreenName.SCREEN_NAME_NOTIFICATIONS).build(),
    screen = null,
)

/** The feed as `/v1/notifications` answers it: two notices, one unread. */
internal fun noticesBody(): ByteArray = Notifications.newBuilder()
        .setHasMore(false)
        .addAllItems(listOf(
            NoticeItem.newBuilder()
                .setDate(CalendarDay.newBuilder().setYmd(20261112).build())
                .setId("notice-1")
                .setKind(NoticeKind.NOTICE_KIND_NEW_EPISODE)
                .setTile(tile(102, "The Long Quiet"))
                .setUnread(true)
                .build(),
            NoticeItem.newBuilder()
                .setDate(CalendarDay.newBuilder().setYmd(20261110).build())
                .setId("notice-2")
                .setKind(NoticeKind.NOTICE_KIND_NEW_ARRIVAL)
                .setTile(lead)
                .setUnread(false)
                .build(),
        ))
        .build().toByteArray()

/** An episode of that series, for a screen that takes one. */
internal val episodeRef = EpisodeRef.newBuilder().setSeason(1).setEpisode(1).build()
