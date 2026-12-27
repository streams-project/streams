//! The page of rows: the top bar, the hero and the rows under it.
//!
//! Every number this file lays out with comes from [`super::sizes`], which is a reading of
//! `reference/netflix-on-the-web.md`. Nothing is measured here and nothing is rounded here: a tile
//! is where the rule puts it at this window's width, at 160 px and at 1920.
//!
//! Two departures from the reference, both deliberate and both named here rather than found later:
//!
//! * **A press on a tile plays it.** The reference opens a title page over the rows. This family
//!   has no title page yet, and a press that visibly did nothing would be worse than a press that
//!   does the thing a viewer came for. The title page is what closes it.
//! * **The bar gives each navigation label an equal share of the space.** The reference measured
//!   seven labels in boxes of their own widths, 6 px apart, which needs the width of a line of
//!   text in a font - and this surface has no font: a painter has one. The 6 px gap and the
//!   16 px / 400 type are the reference's; the equal share is this file's, and it goes the day a
//!   painter can be asked how wide a word is.

use contract::EpisodeRef;
use contract::address;
use contract::command::Command;
use contract::core_msg::{Action, Target};
use contract::screen::{ImageRole, ScreenName, Section, SectionKind, Tile, TitleDetail};

use super::scene::{Corner, Field, Glyph, Ink, Mark, Part, Rect, Scene, ScrimDir, Touch};
use super::{Ask, LocalMove, Surface, downloads, gate, help, here, notifications, settings, sizes};

/// The rows a page draws. A kind this build does not know is drawn as a plain row, which is what
/// `SectionKind::drawn_as` is for.
const ROWS: [SectionKind; 4] = [
    SectionKind::Row,
    SectionKind::Ranked,
    SectionKind::Continue,
    SectionKind::Grid,
];

/// The first image of the first role that has one.
fn image(tile: &Tile, roles: &[ImageRole]) -> Option<String> {
    roles.iter().find_map(|role| {
        tile.images
            .iter()
            .find(|image| image.role == *role)
            .map(|image| image.url.clone())
    })
}

/// Effective hero card height for `window`: preserves the reference's exact ratios at `1920`,
/// caps ultrawide (`> 1920`) displays so action buttons stay inside the viewport, and frames
/// standard laptop viewports (`1024..1920`, `high <= 900`) so the full first row and Continue
/// Watching progress bars breathe cleanly above the bottom edge.
fn hero_high(window: super::Window) -> f64 {
    let raw = sizes::hero(window.wide).1;
    if window.wide > 1920.0 {
        raw.min(
            (window.high - sizes::BAR_HIGH - sizes::hero_top(window.wide) - sizes::HERO_GAP)
                .max(320.0),
        )
    } else if window.wide >= 1024.0 && window.wide < 1920.0 && window.high <= 900.0 {
        raw.min((window.high - sizes::BAR_HIGH - 252.0).max(360.0))
    } else {
        raw
    }
}

fn active_sheet(surface: &Surface) -> bool {
    surface.downloads_open
        || matches!(
            surface.route.as_ref().and_then(|r| r.screen),
            Some(
                ScreenName::Settings
                    | ScreenName::Notifications
                    | ScreenName::Help
                    | ScreenName::Search
            )
        )
}

fn bar_icon_button(
    scene: &mut Scene,
    rect: Rect,
    glyph: Glyph,
    active: bool,
    says: String,
    ask: Ask,
) {
    let mut plate = Part::plate(
        rect,
        if active { Ink::Text } else { Ink::Raised },
        Corner::Button,
    )
    .opacity(if active { 0.20 } else { 0.01 })
    .touched(Touch::Does(ask))
    .saying(says);
    if active {
        plate = plate.border(Ink::Text, 0.24, 1.0);
    }
    scene.add(plate);
    scene.add(Part::glyph(
        Rect::new(
            rect.x + 10.0,
            rect.y + 10.0,
            rect.wide - 20.0,
            rect.high - 20.0,
        ),
        Ink::Text,
        glyph,
    ));
}

/// Clean Netflix-style profile dropdown menu anchored below the top-right avatar chip.
fn profile_dropdown(surface: &Surface, scene: &mut Scene, right_edge: f64) {
    let wide = scene.window.wide;
    let adult = surface.active_profile_is_adult();
    let mut items: Vec<(Glyph, String, Option<String>, Ask)> = Vec::new();
    let dl_badge = (!surface.saved_downloads.is_empty())
        .then(|| surface.in_digits(&surface.saved_downloads.len().to_string()));
    items.push((
        Glyph::Download,
        surface.text("downloads.title"),
        dl_badge,
        Ask::Local(LocalMove::OpenDownloads),
    ));
    items.push((
        Glyph::ChevronRight,
        surface.text("menu.switch"),
        None,
        Ask::Go(address::PROFILES.to_owned()),
    ));
    if adult {
        items.push((
            Glyph::Settings,
            surface.text("menu.settings"),
            None,
            Ask::Go(address::SETTINGS.to_owned()),
        ));
    }
    items.push((
        Glyph::Help,
        surface.text("menu.help"),
        None,
        Ask::Go(address::HELP.to_owned()),
    ));
    items.push((
        Glyph::Back,
        surface.text("menu.sign_out"),
        None,
        Ask::Act(Action::SignOut { everywhere: false }),
    ));

    let menu_w = 224.0_f64.min((wide - 32.0).max(160.0));
    let row_h = 40.0;
    let pad = 8.0;
    let menu_h = pad * 2.0 + (items.len() as f64) * row_h + 10.0;
    let menu_x = (right_edge - menu_w).max(sizes::margin(wide));
    let menu_y = sizes::BAR_HIGH - 6.0;
    let menu = Rect::new(menu_x, menu_y, menu_w, menu_h);
    scene.trap_modal();

    scene.add(
        Part::plate(menu, Ink::Surface, Corner::Card)
            .opacity(0.97)
            .border(Ink::Text, 0.14, 1.0),
    );
    let mut y = menu.y + pad;
    let last_idx = items.len().saturating_sub(1);
    for (idx, (glyph, label, badge, ask)) in items.into_iter().enumerate() {
        if idx == last_idx {
            scene.add(
                Part::plate(
                    Rect::new(menu.x + 12.0, y + 3.0, menu.wide - 24.0, 1.0),
                    Ink::Text,
                    Corner::Square,
                )
                .opacity(0.10),
            );
            y += 10.0;
        }
        let r = Rect::new(menu.x + 6.0, y, menu.wide - 12.0, row_h);
        scene.add(
            Part::plate(r, Ink::Raised, Corner::Field)
                .opacity(0.01)
                .touched(Touch::Does(ask))
                .saying(label.clone()),
        );
        scene.add(Part::glyph(
            Rect::new(r.x + 10.0, r.y + (r.high - 16.0) / 2.0, 16.0, 16.0),
            Ink::Muted,
            glyph,
        ));
        scene.add(Part::words(
            Rect::new(r.x + 36.0, r.y, (r.wide - 70.0).max(40.0), r.high),
            Ink::Text,
            label,
            14.0,
            500,
        ));
        if let Some(b) = badge {
            let br = Rect::new(r.right() - 30.0, r.y + 10.0, 22.0, 20.0);
            scene.add(Part::plate(br, Ink::Accent, Corner::Chip));
            scene.add(Part::words(br, Ink::AccentText, b, 11.0, 700).middle());
        }
        y += row_h;
    }
}

/// The top bar: lockup on the page margin, Netflix-proportioned navigation pills beside it,
/// and a clean right cluster (`Search`, `Bell` for adult members, `Profile Avatar + Caret`
/// dropdown holding Downloads, Switch Profiles, Settings, Help, and Sign Out).
fn bar(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let solid_bar = surface.down > 16.0 || active_sheet(surface);
    if solid_bar {
        scene.add(
            Part::plate(
                Rect::new(0.0, 0.0, wide, sizes::BAR_HIGH),
                Ink::Background,
                Corner::Square,
            )
            .opacity(0.96),
        );
        scene.add(
            Part::plate(
                Rect::new(0.0, sizes::BAR_HIGH - 1.0, wide, 1.0),
                Ink::Text,
                Corner::Square,
            )
            .opacity(0.08),
        );
    } else {
        scene.add(Part::scrim(
            Rect::new(0.0, 0.0, wide, sizes::BAR_HIGH),
            Ink::Background,
            Corner::Square,
            ScrimDir::TopToBottom,
            0.88,
            0.0,
        ));
    }

    let (logo_wide, logo_high) = (122.0, 24.0);
    scene.add(Part {
        rect: Rect::new(
            margin,
            (sizes::BAR_HIGH - logo_high) / 2.0,
            logo_wide,
            logo_high,
        ),
        ink: Ink::Text,
        corner: Corner::Square,
        mark: Mark::Lockup,
        touch: Some(Touch::Does(Ask::Go(address::HOME.to_owned()))),
        says: surface.text("nav.home"),
        focused: false,
        alpha: 1.0,
        border: None,
    });

    let screen_now = surface.route.as_ref().and_then(|r| r.screen);
    let signed_in = surface.signed_in();
    let adult_member = surface.active_profile_is_adult();

    // Clean Netflix desktop right cluster (`01-desktop-home.md`): Search, Bell (adult), Avatar+Caret.
    let mut right_cursor = wide - margin;
    let icon_s = 40.0;
    let icon_y = (sizes::BAR_HIGH - icon_s) / 2.0;
    let util_gap = 10.0;

    if signed_in {
        // Profile Avatar + Caret chip (`62 x 36`) opening the clean Profile menu dropdown.
        let chip_w = 56.0;
        let chip_h = 36.0;
        let chip_x = right_cursor - chip_w;
        let chip_rect = Rect::new(chip_x, (sizes::BAR_HIGH - chip_h) / 2.0, chip_w, chip_h);
        let active_profile = surface
            .session
            .as_ref()
            .and_then(|s| s.profile.as_deref())
            .and_then(|id| {
                surface
                    .profiles
                    .iter()
                    .enumerate()
                    .find(|(_, p)| p.id == id)
            });
        let avatar_url = active_profile
            .map(|(idx, prof)| {
                prof.avatar
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| gate::default_avatar_uri(idx, prof.kids))
            })
            .unwrap_or_else(|| gate::default_avatar_uri(0, !adult_member));
        scene.add(
            Part::plate(chip_rect, Ink::Raised, Corner::Field)
                .opacity(if surface.profile_menu_open {
                    0.72
                } else {
                    0.01
                })
                .touched(Touch::Does(Ask::Local(LocalMove::ToggleProfileMenu)))
                .saying(surface.text("menu.settings")),
        );
        let av_rect = Rect::new(chip_rect.x + 2.0, chip_rect.y + 2.0, 32.0, 32.0);
        scene.add(Part::plate(av_rect, Ink::Accent, Corner::CompactCard));
        scene.add(
            Part::picture(av_rect, Corner::CompactCard, avatar_url).border(Ink::Text, 0.18, 1.0),
        );
        scene.add(Part::glyph(
            Rect::new(av_rect.right() + 6.0, chip_rect.y + 11.0, 14.0, 14.0),
            Ink::Text,
            Glyph::ChevronDown,
        ));
        right_cursor = chip_x - util_gap;
    } else if surface.hello.is_some() {
        let sign_in_label = surface.text("door.sign_in");
        let btn_w = ((sign_in_label.chars().count() as f64) * 8.4 + 28.0).clamp(84.0, 132.0);
        let btn_x = right_cursor - btn_w;
        let btn_rect = Rect::new(btn_x, (sizes::BAR_HIGH - 36.0) / 2.0, btn_w, 36.0);
        scene.add(
            Part::plate(btn_rect, Ink::Accent, Corner::Button)
                .touched(Touch::Does(Ask::Go(address::SIGN_IN.to_owned())))
                .saying(sign_in_label.clone()),
        );
        scene.add(Part::words(btn_rect, Ink::AccentText, sign_in_label, 14.0, 600).middle());
        right_cursor = btn_x - util_gap;

        if wide >= 700.0 {
            let sx = right_cursor - icon_s;
            bar_icon_button(
                scene,
                Rect::new(sx, icon_y, icon_s, icon_s),
                Glyph::Settings,
                screen_now == Some(ScreenName::Settings),
                surface.text("menu.settings"),
                Ask::Go(address::SETTINGS.to_owned()),
            );
            right_cursor = sx - util_gap;
        }
    }

    // Notifications bell (fail-closed: signed-in adult profiles only).
    if adult_member && wide >= 560.0 {
        let bx = right_cursor - icon_s;
        let bell_rect = Rect::new(bx, icon_y, icon_s, icon_s);
        bar_icon_button(
            scene,
            bell_rect,
            Glyph::Bell,
            !surface.downloads_open && screen_now == Some(ScreenName::Notifications),
            notifications::bell_says(surface),
            Ask::Go(address::NOTIFICATIONS.to_owned()),
        );
        if let Some(badge) = notifications::badge_text(surface) {
            let dot = Rect::new(bell_rect.x + 21.0, bell_rect.y + 3.0, 17.0, 17.0);
            scene.add(Part::plate(dot, Ink::Join, Corner::ChipEnd));
            scene.add(Part::words(dot, Ink::JoinText, badge, 10.0, 700).middle());
        }
        right_cursor = bx - util_gap;
    }

    // Search icon button (borderless clean magnifier).
    let search_x = (right_cursor - icon_s).max(margin + logo_wide + sizes::NAV_FROM_LOGO);
    if search_x + icon_s <= right_cursor + 0.01 {
        bar_icon_button(
            scene,
            Rect::new(search_x, icon_y, icon_s, icon_s),
            Glyph::Search,
            !surface.downloads_open && screen_now == Some(ScreenName::Search),
            surface.text("nav.search"),
            Ask::Go(address::SEARCH.to_owned()),
        );
        right_cursor = search_x - 16.0;
    }

    // Navigation items beside lockup (`00-design-tokens.md`: 16px, active pill white 20%, idle 70% white).
    let (size, box_high) = (sizes::NAV_TYPE, 36.0);
    let from = margin + logo_wide + sizes::NAV_FROM_LOGO;
    let room = (right_cursor - from).max(0.0);
    let items = surface.nav.len();
    if items > 0 && room > 0.0 {
        let desired: Vec<f64> = surface
            .nav
            .iter()
            .map(|item| ((item.label.chars().count() as f64) * 9.0 + 34.0).clamp(72.0, 196.0))
            .collect();
        let sum_desired: f64 =
            desired.iter().sum::<f64>() + (items.saturating_sub(1) as f64) * sizes::NAV_GAP;
        let scale = if sum_desired > room {
            ((room - (items.saturating_sub(1) as f64) * sizes::NAV_GAP)
                / desired.iter().sum::<f64>())
            .max(0.0)
        } else {
            1.0
        };
        let mut x = from;
        for (item, pref_w) in surface.nav.iter().zip(desired) {
            let w = (pref_w * scale).max(0.0);
            let rect = Rect::new(x, (sizes::BAR_HIGH - box_high) / 2.0, w, box_high);
            let active = !surface.downloads_open && here(surface.route.as_ref(), item);
            let ask = Ask::Go(address::of_screen(item.screen, item.genre.as_deref()));
            if active {
                scene.add(Part::plate(rect, Ink::Text, Corner::Button).opacity(0.18));
            }
            let weight = if active { 500 } else { 400 };
            let mut label_part = Part::words(rect, Ink::Text, item.label.clone(), size, weight)
                .middle()
                .touched(Touch::Does(ask));
            if !active {
                label_part = label_part.opacity(0.72);
            }
            scene.add(label_part);
            x += w + sizes::NAV_GAP;
        }
    }

    if signed_in && surface.profile_menu_open {
        profile_dropdown(surface, scene, wide - margin);
    }
}

/// The hero card, from the page's own hero section. Full-bleed cinema scrim over artwork,
/// Netflix-proportioned display title, and crisp white Play + glass More Info pills.
fn hero(surface: &Surface, scene: &mut Scene, section: &Section, y: f64) -> f64 {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let card_wide = sizes::hero(wide).0;
    let card_high = hero_high(scene.window);
    let top = y + sizes::hero_top(wide);
    let rect = Rect::new(margin, top, card_wide, card_high);
    scene.add(Part::plate(rect, Ink::Surface, Corner::Panel));
    let Some(tile) = section.tiles.first() else {
        scene.add(
            Part::plate(rect, Ink::Surface, Corner::Panel)
                .opacity(0.0)
                .border(Ink::Text, 0.06, 1.5),
        );
        return sizes::hero_top(wide) + card_high + sizes::HERO_GAP;
    };
    if let Some(url) = image(
        tile,
        &[ImageRole::Backdrop, ImageRole::Still, ImageRole::Art],
    ) {
        scene.add(Part::picture(rect, Corner::Panel, url).saying(tile.name.clone()));
    } else {
        scene.add(Part::scrim(
            rect,
            Ink::Accent,
            Corner::Panel,
            ScrimDir::TopToBottom,
            0.24,
            0.04,
        ));
    }

    // Full-bleed cinema gradients (bottom vignette + left reading scrim) — zero opaque grey box.
    let bottom_h = (rect.high * 0.65).max(160.0);
    scene.add(Part::scrim(
        Rect::new(rect.x, rect.bottom() - bottom_h, rect.wide, bottom_h),
        Ink::Background,
        Corner::Panel,
        ScrimDir::BottomToTop,
        0.92,
        0.0,
    ));
    let left_w = (rect.wide * 0.58).min(780.0);
    scene.add(Part::scrim(
        Rect::new(rect.x, rect.y, left_w, rect.high),
        Ink::Background,
        Corner::Panel,
        ScrimDir::LeftToRight,
        0.74,
        0.0,
    ));

    // Subtle Netflix billboard outline (`00-design-tokens.md`: hairline white 10% inset border).
    scene.add(
        Part::plate(rect, Ink::Background, Corner::Panel)
            .opacity(0.0)
            .border(Ink::Text, 0.10, 1.0),
    );

    let inset = sizes::hero_inset(wide);
    let pill = sizes::pill(wide);
    let inside = (rect.wide - 2.0 * inset).max(0.0);
    let more_words = surface.text("common.more_info");
    let play_words = surface.text("common.play");
    let stacked = wide < 600.0;
    let buttons_high = if stacked && !more_words.is_empty() {
        pill * 2.0 + sizes::GUTTER
    } else {
        pill
    };
    let title_size = if wide < 600.0 { 24.0 } else { 38.0 };
    let title_high = if wide < 600.0 { 30.0 } else { 46.0 };
    let tags_line = if !tile.tags.is_empty() {
        Some(
            tile.tags
                .iter()
                .take(4)
                .cloned()
                .collect::<Vec<_>>()
                .join("  •  "),
        )
    } else {
        None
    };
    let tags_h = if tags_line.is_some() { 26.0 } else { 0.0 };

    let text_top = (rect.bottom() - inset - buttons_high - 20.0 - tags_h - title_high)
        .max(rect.y + sizes::GUTTER);

    scene.add(
        Part::words(
            Rect::new(rect.x + inset, text_top, inside.min(620.0), title_high),
            Ink::Text,
            tile.name.clone(),
            title_size,
            700,
        )
        .displayed(),
    );

    if let Some(tags) = tags_line {
        scene.add(
            Part::words(
                Rect::new(
                    rect.x + inset,
                    text_top + title_high + 4.0,
                    inside.min(560.0),
                    22.0,
                ),
                Ink::Text,
                tags,
                14.5,
                500,
            )
            .opacity(0.82),
        );
    }

    let details_addr = format!(
        "{}{}-{}",
        address::TITLE,
        tile.title.kind().word(),
        tile.title.id()
    );
    let row_y = text_top + title_high + tags_h + 18.0;
    let play_ask = Ask::Act(Action::Play {
        title: tile.title,
        episode: tile.episode.clone(),
    });

    if stacked {
        let btn_w = inside.min(sizes::READING);
        let play = Rect::new(rect.x + inset, row_y, btn_w, pill);
        scene.add(
            Part::plate(play, Ink::Text, Corner::Button)
                .touched(Touch::Does(play_ask))
                .saying(play_words.clone()),
        );
        scene.add(Part::words(play, Ink::Background, play_words, 16.0, 600).middle());
        if !more_words.is_empty() {
            let more = Rect::new(rect.x + inset, row_y + pill + sizes::GUTTER, btn_w, pill);
            scene.add(
                Part::plate(more, Ink::Muted, Corner::Button)
                    .opacity(0.36)
                    .border(Ink::Text, 0.14, 1.0)
                    .touched(Touch::Does(Ask::Go(details_addr)))
                    .saying(more_words.clone()),
            );
            scene.add(Part::words(more, Ink::Text, more_words, 16.0, 600).middle());
        }
    } else {
        // Compact Netflix billboard buttons (`01-desktop-home.md`: white Play ~128px, glass More Info ~160px).
        let play_w = ((play_words.chars().count() as f64) * 10.0 + 64.0).clamp(116.0, 172.0);
        let play = Rect::new(rect.x + inset, row_y, play_w, pill);
        scene.add(
            Part::plate(play, Ink::Text, Corner::Button)
                .touched(Touch::Does(play_ask))
                .saying(play_words.clone()),
        );
        scene.add(Part::glyph(
            Rect::new(play.x + 22.0, play.y + (pill - 18.0) / 2.0, 18.0, 18.0),
            Ink::Background,
            Glyph::Play,
        ));
        scene.add(Part::words(
            Rect::new(
                play.x + 46.0,
                play.y + (pill - 22.0) / 2.0,
                play_w - 60.0,
                22.0,
            ),
            Ink::Background,
            play_words,
            17.0,
            600,
        ));

        if !more_words.is_empty() {
            let more_w = ((more_words.chars().count() as f64) * 9.5 + 66.0).clamp(144.0, 210.0);
            let more_x = play.right() + 12.0;
            if more_x + more_w <= rect.right() {
                let more = Rect::new(more_x, row_y, more_w, pill);
                scene.add(
                    Part::plate(more, Ink::Muted, Corner::Button)
                        .opacity(0.38)
                        .border(Ink::Text, 0.14, 1.0)
                        .touched(Touch::Does(Ask::Go(details_addr)))
                        .saying(more_words.clone()),
                );
                scene.add(Part::glyph(
                    Rect::new(more.x + 20.0, more.y + (pill - 18.0) / 2.0, 18.0, 18.0),
                    Ink::Text,
                    Glyph::Info,
                ));
                scene.add(Part::words(
                    Rect::new(
                        more.x + 44.0,
                        more.y + (pill - 22.0) / 2.0,
                        more_w - 58.0,
                        22.0,
                    ),
                    Ink::Text,
                    more_words,
                    17.0,
                    600,
                ));
            }
        }
    }
    sizes::hero_top(wide) + card_high + sizes::HERO_GAP
}

/// One tile of a row, with what it is marked with.
fn tile_at(surface: &Surface, scene: &mut Scene, rect: Rect, tile: &Tile, kind: SectionKind) {
    let ask = Ask::Act(Action::Play {
        title: tile.title,
        episode: tile.episode.clone(),
    });
    if kind == SectionKind::Ranked {
        // The rank in the left half and a portrait poster in the right, which is the one place a
        // portrait poster appears on a page of rows.
        let half = rect.wide / 2.0;
        let poster = Rect::new(rect.x + half, rect.y, half, half * sizes::RANKED_HIGH);
        scene.add(
            Part::plate(poster, Ink::Raised, Corner::Card)
                .touched(Touch::Does(ask.clone()))
                .saying(tile.name.clone()),
        );
        if let Some(url) = image(tile, &[ImageRole::Poster, ImageRole::Art]) {
            scene.add(Part::picture(poster, Corner::Card, url).saying(tile.name.clone()));
        } else {
            let pad = sizes::GUTTER;
            scene.add(
                Part::words(
                    Rect::new(
                        poster.x + pad,
                        poster.y + (poster.high - 20.0).max(0.0) / 2.0,
                        (poster.wide - 2.0 * pad).max(0.0),
                        20.0,
                    ),
                    Ink::Text,
                    tile.name.clone(),
                    13.0,
                    500,
                )
                .middle(),
            );
        }
        if let Some(rank) = tile.badges.first().and_then(|badge| badge.rank) {
            let words = surface
                .filled(
                    "badge.ranked",
                    "rank",
                    &surface.in_digits(&rank.to_string()),
                )
                .unwrap_or_default();
            scene.add(
                Part::words(
                    Rect::new(rect.x, rect.y, half, poster.high),
                    Ink::Text,
                    words,
                    poster.high / 2.0,
                    500,
                )
                .middle()
                .displayed(),
            );
        }
        return;
    }
    scene.add(
        Part::plate(rect, Ink::Surface, Corner::Card)
            .border(Ink::Text, 0.05, 1.0)
            .touched(Touch::Does(ask))
            .saying(tile.name.clone()),
    );
    if let Some(url) = image(
        tile,
        &[
            ImageRole::Still,
            ImageRole::Backdrop,
            ImageRole::Art,
            ImageRole::Poster,
        ],
    ) {
        scene.add(
            Part::picture(rect, Corner::Card, url)
                .border(Ink::Text, 0.06, 1.0)
                .saying(tile.name.clone()),
        );
    } else {
        // Cinema missing-art card: subtle gradient sheen + crisp bottom-left title.
        scene.add(Part::scrim(
            rect,
            Ink::Accent,
            Corner::Card,
            ScrimDir::TopToBottom,
            0.22,
            0.03,
        ));
        scene.add(Part::scrim(
            rect,
            Ink::Background,
            Corner::Card,
            ScrimDir::BottomToTop,
            0.78,
            0.0,
        ));
        let pad = 12.0;
        scene.add(Part::words(
            Rect::new(
                rect.x + pad,
                rect.bottom() - 32.0,
                (rect.wide - 2.0 * pad).max(0.0),
                22.0,
            ),
            Ink::Text,
            tile.name.clone(),
            14.0,
            600,
        ));
    }
    // Netflix desktop Continue Watching progress bar: thin 3 px bar centered cleanly underneath
    // the card (~68% of card width, 8 px gap below the artwork) rather than floating over art.
    if kind == SectionKind::Continue {
        let bar_w = (rect.wide * 0.68).clamp(40.0, rect.wide);
        let bar_x = rect.x + (rect.wide - bar_w) / 2.0;
        let bar_h = 3.0;
        let bar = Rect::new(bar_x, rect.bottom() + 8.0, bar_w, bar_h);
        scene.add(Part::plate(bar, Ink::Text, Corner::ChipEnd).opacity(0.24));
        let percent = f64::from(tile.percent.unwrap_or(0).min(100)) / 100.0;
        if percent > 0.0 {
            scene.add(
                Part::plate(
                    Rect::new(bar.x, bar.y, (bar.wide * percent).max(bar_h), bar.high),
                    Ink::Join,
                    Corner::ChipEnd,
                )
                .saying(
                    surface
                        .filled(
                            "say.watched_percent",
                            "percent",
                            &tile.percent.unwrap_or(0).to_string(),
                        )
                        .unwrap_or_default(),
                ),
            );
        }
    }
}

/// One row: its title, the page of tiles the viewer is on, and the controls that move it.
fn row(surface: &Surface, scene: &mut Scene, section: &Section, y: f64) -> f64 {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let (size, box_high) = sizes::row_title(wide);
    if let Some(title) = &section.title {
        scene.add(
            Part::words(
                Rect::new(margin, y, sizes::content(wide), box_high),
                Ink::Text,
                title.clone(),
                size,
                500,
            )
            .displayed(),
        );
    }
    let kind = section.kind.drawn_as();
    let top = y + box_high + sizes::TITLE_GAP + sizes::SCROLLER_INSET;
    let across = sizes::across(wide);
    let count = usize::try_from(across.max(0.0) as u64).unwrap_or(0);
    let page = usize::try_from(*surface.paged.get(&section.id).unwrap_or(&0)).unwrap_or(0);
    let from = page * count;
    for (place, tile) in section.tiles.iter().skip(from).take(count).enumerate() {
        let at = f64::from(u32::try_from(place).unwrap_or(u32::MAX));
        let rect = Rect::new(
            margin + at * sizes::pitch(wide),
            top,
            sizes::tile(wide),
            sizes::tile(wide) * sizes::TILE_HIGH,
        );
        tile_at(surface, scene, rect, tile, kind);
    }
    // The controls that page the row, each in a translucent scrim as wide as the page margin.
    let scrim = sizes::scrim(wide);
    let scroller = sizes::scroller(wide);
    if from + count < section.tiles.len() {
        let next_rect = Rect::new(wide - scrim, top - sizes::SCROLLER_INSET, scrim, scroller);
        scene.add(
            Part::plate(next_rect, Ink::Background, Corner::Square)
                .opacity(0.62)
                .touched(Touch::Does(Ask::Page {
                    section: section.id.clone(),
                    on: true,
                }))
                .saying(surface.text("common.next")),
        );
        scene.add(Part::glyph(
            Rect::new(
                next_rect.x + (scrim - 20.0).max(0.0) / 2.0,
                next_rect.y + (scroller - 20.0).max(0.0) / 2.0,
                20.0_f64.min(scrim),
                20.0,
            ),
            Ink::Text,
            Glyph::ChevronRight,
        ));
    }
    if page > 0 {
        let prev_rect = Rect::new(0.0, top - sizes::SCROLLER_INSET, scrim, scroller);
        scene.add(
            Part::plate(prev_rect, Ink::Background, Corner::Square)
                .opacity(0.62)
                .touched(Touch::Does(Ask::Page {
                    section: section.id.clone(),
                    on: false,
                }))
                .saying(surface.text("common.back")),
        );
        scene.add(Part::glyph(
            Rect::new(
                prev_rect.x + (scrim - 20.0).max(0.0) / 2.0,
                prev_rect.y + (scroller - 20.0).max(0.0) / 2.0,
                20.0_f64.min(scrim),
                20.0,
            ),
            Ink::Text,
            Glyph::ChevronLeft,
        ));
    }
    sizes::row_pitch(wide)
}

/// Which sections a page draws, in the order it draws them.
fn drawn(surface: &Surface) -> Vec<&Section> {
    surface.screen.as_ref().map_or_else(Vec::new, |screen| {
        screen
            .sections
            .iter()
            .filter(|section| {
                !section.tiles.is_empty()
                    || (section.kind.drawn_as() == SectionKind::Notice && section.notice.is_some())
            })
            .collect()
    })
}

/// Height occupied by one notice card section (including vertical spacing).
fn notice_pitch(wide: f64) -> f64 {
    let (_, box_high) = sizes::row_title(wide);
    let pill = sizes::pill(wide);
    let inset = sizes::hero_inset(wide);
    inset * 2.0 + box_high + sizes::GUTTER + pill + sizes::GUTTER * 2.0
}

/// Draw one notice card (e.g. a built-in game entry on `ScreenName::Games`) with an optional
/// interactive action pill.
fn notice_card(surface: &Surface, scene: &mut Scene, section: &Section, y: f64) -> f64 {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let pitch = notice_pitch(wide);
    let Some(notice) = section.notice.as_ref() else {
        return 0.0;
    };
    let card_high = (pitch - sizes::GUTTER * 2.0).max(0.0);
    let rect = Rect::new(margin, y + sizes::GUTTER, sizes::content(wide), card_high);
    scene.add(Part::plate(rect, Ink::Surface, Corner::Panel));

    let inset = sizes::hero_inset(wide);
    let (title_size, box_high) = sizes::row_title(wide);
    let inside = (rect.wide - 2.0 * inset).max(0.0);
    scene.add(
        Part::words(
            Rect::new(rect.x + inset, rect.y + inset, inside, box_high),
            Ink::Text,
            notice.text.clone(),
            title_size,
            500,
        )
        .displayed(),
    );

    if let Some(addr) = notice.action_address.as_ref() {
        let pill = sizes::pill(wide);
        let label = notice
            .action_label
            .clone()
            .unwrap_or_else(|| surface.text("common.play"));
        let button_rect = Rect::new(
            rect.x + inset,
            rect.bottom() - inset - pill,
            inside.min(sizes::READING),
            pill,
        );
        super::door::button(
            scene,
            button_rect,
            Ink::Accent,
            Ink::AccentText,
            &label,
            Ask::Go(addr.clone()),
        );
    }

    pitch
}

/// How tall the whole page is, which is what a window may be scrolled over.
pub(super) fn page_high(surface: &Surface, window: super::Window) -> f64 {
    if surface.downloads_open {
        return downloads::page_high(surface, window);
    }
    match surface.route.as_ref().and_then(|r| r.screen) {
        Some(ScreenName::Settings) => return settings::page_high(surface, window),
        Some(ScreenName::Notifications) => return notifications::page_high(surface, window),
        Some(ScreenName::Help) => return help::page_high(surface, window),
        _ => {}
    }
    let wide = window.wide;
    let mut high = sizes::BAR_HIGH;
    if surface
        .route
        .as_ref()
        .is_some_and(|r| r.screen == Some(ScreenName::Search))
    {
        high += sizes::body_type(wide).1 + sizes::pill(wide) + sizes::HERO_GAP;
    }
    for section in drawn(surface) {
        if section.kind.drawn_as() == SectionKind::Hero {
            high += sizes::hero_top(wide) + hero_high(window) + sizes::HERO_GAP;
        } else if section.kind.drawn_as() == SectionKind::Notice {
            high += notice_pitch(wide);
        } else if ROWS.contains(&section.kind.drawn_as()) {
            high += sizes::row_pitch(wide);
        }
    }
    high
}

fn search_bar(surface: &Surface, scene: &mut Scene, y: f64) -> f64 {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let content = sizes::content(wide);
    let pill = sizes::pill(wide);
    let (_, line_high) = sizes::body_type(wide);
    let btn_wide = (content * 0.22).clamp(84.0, 160.0);
    let field_wide = (content - btn_wide - sizes::GUTTER).max(80.0);
    let field_rect = Rect::new(margin, y + sizes::GUTTER, field_wide, 0.0);
    let used = super::door::field(surface, scene, field_rect, Field::Search, "nav.search");
    let btn_rect = Rect::new(
        margin + field_wide + sizes::GUTTER,
        y + sizes::GUTTER + line_high,
        btn_wide,
        pill,
    );
    super::door::button(
        scene,
        btn_rect,
        Ink::Accent,
        Ink::AccentText,
        &surface.text("nav.search"),
        surface.search_submit_ask(),
    );
    used + sizes::HERO_GAP
}

fn title_modal(surface: &Surface, scene: &mut Scene, detail: &TitleDetail) {
    let wide = scene.window.wide;
    let high = scene.window.high;
    // Trap clicks, Tab focus, and VoiceOver strictly inside the modal.
    scene.trap_modal();
    // Cinema dimmed scrim behind modal (`07-desktop-detail-modal.md`).
    scene.add(
        Part::plate(
            Rect::new(0.0, 0.0, wide, high),
            Ink::Background,
            Corner::Square,
        )
        .opacity(0.76)
        .touched(Touch::Does(Ask::Go(address::HOME.to_owned())))
        .saying(surface.text("say.close")),
    );
    let modal_w = sizes::content(wide).min(850.0);
    let modal_x = ((wide - modal_w) / 2.0).max(sizes::margin(wide));
    let has_seasons = !detail.seasons.is_empty();
    let art_high = if has_seasons {
        (modal_w * 0.28).clamp(170.0, 236.0)
    } else {
        (modal_w * 0.40).clamp(180.0, 300.0)
    };
    let info_pad = if wide < 600.0 { 20.0 } else { 36.0 };
    let max_modal_h = (high - sizes::BAR_HIGH - 24.0).max(360.0);
    let modal_h = if has_seasons {
        max_modal_h.min(690.0)
    } else {
        (art_high + 156.0).min(max_modal_h)
    };
    let modal_y = (sizes::BAR_HIGH + ((high - sizes::BAR_HIGH - modal_h) / 2.0).max(8.0))
        .min((high - modal_h).max(sizes::BAR_HIGH));
    let card = Rect::new(modal_x, modal_y, modal_w, modal_h);
    scene.add(Part::plate(card, Ink::Surface, Corner::Panel).border(Ink::Text, 0.12, 1.0));

    let header_rect = Rect::new(card.x, card.y, card.wide, art_high);
    scene.add(Part::plate(header_rect, Ink::Raised, Corner::Panel));
    if let Some(wide_art) = detail.images.iter().find(|i| {
        matches!(
            i.role,
            ImageRole::Backdrop | ImageRole::Still | ImageRole::Art
        )
    }) {
        scene.add(
            Part::picture(header_rect, Corner::Panel, wide_art.url.clone())
                .saying(detail.name.clone()),
        );
    } else if let Some(poster) = detail.images.iter().find(|i| i.role == ImageRole::Poster) {
        let pw = (art_high * (2.0 / 3.0)).min(card.wide);
        let poster_rect = Rect::new(
            card.x + (card.wide - pw) / 2.0,
            card.y + 8.0,
            pw,
            (art_high - 16.0).max(0.0),
        );
        scene.add(
            Part::picture(poster_rect, Corner::Card, poster.url.clone())
                .saying(detail.name.clone()),
        );
    } else {
        scene.add(Part::scrim(
            header_rect,
            Ink::Accent,
            Corner::Panel,
            ScrimDir::TopToBottom,
            0.26,
            0.04,
        ));
    }
    // Bottom gradient blending hero artwork seamlessly into `#16161d` modal info surface.
    scene.add(Part::scrim(
        Rect::new(
            header_rect.x,
            header_rect.y + header_rect.high * 0.35,
            header_rect.wide,
            header_rect.high * 0.65,
        ),
        Ink::Surface,
        Corner::Square,
        ScrimDir::BottomToTop,
        1.0,
        0.0,
    ));

    // Top-right 36x36 circular close button (`07-desktop-detail-modal.md`).
    let close_rect = Rect::new(card.right() - 52.0, card.y + 16.0, 36.0, 36.0);
    scene.add(
        Part::plate(close_rect, Ink::Background, Corner::Button)
            .opacity(0.82)
            .border(Ink::Text, 0.20, 1.0)
            .touched(Touch::Does(Ask::Go(address::HOME.to_owned())))
            .saying(surface.text("say.close")),
    );
    scene.add(Part::glyph(
        Rect::new(close_rect.x + 10.0, close_rect.y + 10.0, 16.0, 16.0),
        Ink::Text,
        Glyph::Close,
    ));

    // Title + primary controls overlaid cleanly at bottom of modal artwork.
    let controls_y = header_rect.bottom() - 54.0;
    let title_y = (controls_y - 44.0).max(card.y + 18.0);
    scene.add(
        Part::words(
            Rect::new(
                card.x + info_pad,
                title_y,
                (card.wide - 2.0 * info_pad).max(80.0),
                38.0,
            ),
            Ink::Text,
            detail.name.clone(),
            30.0,
            700,
        )
        .displayed(),
    );

    let resuming = detail.resume.as_ref().is_some_and(|r| r.position_s > 0);
    let episode = detail.resume.as_ref().and_then(|r| r.episode.clone());
    let play_word = surface.text(if resuming {
        "title.resume"
    } else {
        "common.play"
    });
    let play_w = ((play_word.chars().count() as f64) * 9.6 + 64.0).clamp(124.0, 188.0);
    let play_rect = Rect::new(card.x + info_pad, controls_y, play_w, 42.0);
    scene.add(
        Part::plate(play_rect, Ink::Text, Corner::Button)
            .touched(Touch::Does(Ask::Act(Action::Play {
                title: detail.title,
                episode: episode.clone(),
            })))
            .saying(play_word.clone()),
    );
    scene.add(Part::glyph(
        Rect::new(play_rect.x + 22.0, play_rect.y + 12.0, 18.0, 18.0),
        Ink::Background,
        Glyph::Play,
    ));
    scene.add(Part::words(
        Rect::new(play_rect.x + 46.0, play_rect.y + 10.0, play_w - 58.0, 22.0),
        Ink::Background,
        play_word,
        15.5,
        600,
    ));

    // Circular My List toggle button (`07-desktop-detail-modal.md`: aligned with 42px Play button).
    let list_label = surface.text(if detail.in_list {
        "list.added"
    } else {
        "list.add"
    });
    let list_rect = Rect::new(play_rect.right() + 10.0, controls_y, 42.0, 42.0);
    scene.add(
        Part::plate(list_rect, Ink::Raised, Corner::Button)
            .opacity(0.85)
            .border(Ink::Text, 0.45, 1.5)
            .touched(Touch::Does(Ask::Act(Action::Command {
                command: Command::List {
                    title: detail.title,
                    in_list: !detail.in_list,
                },
            })))
            .saying(list_label),
    );
    scene.add(Part::glyph(
        Rect::new(list_rect.x + 12.0, list_rect.y + 12.0, 18.0, 18.0),
        Ink::Text,
        if detail.in_list {
            Glyph::Check
        } else {
            Glyph::Plus
        },
    ));

    // If this title has a verified offline download for the active profile, offer a restrained
    // dark-glass Play download pill so white Resume/Play remains the unmistakable primary CTA.
    if let Some(scope) = surface.active_download_scope()
        && surface.is_downloaded(detail.title, episode.as_ref())
    {
        let dl_word = surface.text("player.open_download");
        let dl_w = ((dl_word.chars().count() as f64) * 8.0 + 58.0).clamp(146.0, 214.0);
        let dl_rect = Rect::new(list_rect.right() + 10.0, controls_y, dl_w, 42.0);
        if dl_rect.right() <= card.right() - info_pad {
            scene.add(
                Part::plate(dl_rect, Ink::Raised, Corner::Button)
                    .opacity(0.76)
                    .border(Ink::Text, 0.24, 1.0)
                    .touched(Touch::Does(Ask::PlayDownload {
                        scope,
                        title: detail.title,
                        episode,
                    }))
                    .saying(dl_word.clone()),
            );
            scene.add(Part::glyph(
                Rect::new(dl_rect.x + 18.0, dl_rect.y + 13.0, 16.0, 16.0),
                Ink::Text,
                Glyph::Download,
            ));
            scene.add(Part::words(
                Rect::new(dl_rect.x + 42.0, dl_rect.y + 10.0, dl_w - 56.0, 22.0),
                Ink::Text,
                dl_word,
                14.0,
                500,
            ));
        }
    }

    // Two-column info area (`07-desktop-detail-modal.md`).
    let info_y = header_rect.bottom() + 12.0;
    let info_w = (card.wide - 2.0 * info_pad).max(80.0);
    let two_col = info_w >= 520.0;
    let left_w = if two_col { info_w * 0.62 } else { info_w };
    let mut ly = info_y;

    // Metadata line: year + runtime/seasons + compact age rating badge (`never truncates`).
    let mut meta_x = card.x + info_pad;
    let mut meta_parts = Vec::new();
    if let Some(year) = detail.year {
        meta_parts.push(surface.in_digits(&year.to_string()));
    }
    if let Some(min) = detail.runtime_min {
        meta_parts.push(format!("{}m", surface.in_digits(&min.to_string())));
    } else if !detail.seasons.is_empty() {
        let count = surface.in_digits(&detail.seasons.len().to_string());
        let season_text = surface
            .filled(
                if detail.seasons.len() == 1 {
                    "title.season.one"
                } else {
                    "title.season.many"
                },
                "n",
                &count,
            )
            .unwrap_or(count);
        meta_parts.push(season_text);
    }
    if !meta_parts.is_empty() {
        let joined = meta_parts.join("  ·  ");
        let mw: f64 = (joined
            .chars()
            .filter(|c| !matches!(*c, '\u{2068}' | '\u{2069}'))
            .map(|c| {
                if c.is_whitespace() || c == '·' {
                    5.0
                } else {
                    9.4
                }
            })
            .sum::<f64>()
            + 12.0)
            .min((left_w - 72.0).max(60.0));
        scene.add(Part::words(
            Rect::new(meta_x, ly + 1.0, mw, 22.0),
            Ink::Muted,
            joined,
            14.5,
            500,
        ));
        meta_x += mw + 8.0;
    }
    if let Some(age) = &detail.age {
        let aw = ((age.label.chars().count() as f64) * 8.2 + 16.0).clamp(38.0, 84.0);
        let badge = Rect::new(meta_x, ly + 1.0, aw, 22.0);
        scene.add(Part::plate(badge, Ink::Raised, Corner::Chip).border(Ink::Text, 0.25, 1.0));
        scene.add(Part::words(badge, Ink::Text, age.label.clone(), 12.0, 600).middle());
    }
    ly += 30.0;

    if let Some(overview) = detail.overview.as_deref().filter(|s| !s.is_empty()) {
        let synopsis_h = if has_seasons {
            46.0_f64.min((card.bottom() - ly - 16.0).max(22.0))
        } else {
            (card.bottom() - ly - 16.0).clamp(44.0, 110.0)
        };
        scene.add(Part::words(
            Rect::new(card.x + info_pad, ly, left_w, synopsis_h),
            Ink::Text,
            overview.to_owned(),
            14.0,
            400,
        ));
        ly += synopsis_h + 12.0;
    }

    if two_col {
        let rx = card.x + info_pad + left_w + 26.0;
        let rw = (card.right() - info_pad - rx).max(80.0);
        let mut ry = info_y + 1.0;
        if !detail.genres.is_empty() {
            let label_w = 54.0;
            let genres_text = detail.genres.join(", ");
            let val_w = (rw - label_w).max(40.0);
            let wraps = (genres_text.chars().count() as f64) * 7.2 > val_w;
            let val_h = if wraps { 38.0 } else { 20.0 };
            scene.add(Part::words(
                Rect::new(rx, ry, label_w, 20.0),
                Ink::Muted,
                "Genres:",
                13.0,
                500,
            ));
            scene.add(
                Part::words(
                    Rect::new(rx + label_w, ry, val_w, val_h),
                    Ink::Text,
                    genres_text,
                    13.0,
                    400,
                )
                .opacity(0.90),
            );
            ry += val_h + 10.0;
        }
        if let Some(age) = &detail.age {
            let label_w = 62.0;
            scene.add(Part::words(
                Rect::new(rx, ry, label_w, 20.0),
                Ink::Muted,
                "Maturity:",
                13.0,
                500,
            ));
            scene.add(
                Part::words(
                    Rect::new(rx + label_w, ry, (rw - label_w).max(32.0), 20.0),
                    Ink::Text,
                    age.label.clone(),
                    13.0,
                    500,
                )
                .opacity(0.90),
            );
        }
    }

    // Series Episodes & More section: borderless Netflix-style rows with 1px horizontal dividers
    // and a single crisp Season dropdown trigger aligned right.
    if has_seasons && ly + 84.0 < card.bottom() {
        scene.add(
            Part::plate(
                Rect::new(card.x + info_pad, ly, info_w, 1.0),
                Ink::Text,
                Corner::Square,
            )
            .opacity(0.10),
        );
        ly += 14.0;

        let active_season_num = surface
            .detail_season_num
            .filter(|n| detail.seasons.iter().any(|s| s.number == *n))
            .or_else(|| detail.seasons.first().map(|s| s.number))
            .unwrap_or(1);

        let ep_heading = surface.text("title.episodes_more");
        scene.add(
            Part::words(
                Rect::new(
                    card.x + info_pad,
                    ly + 4.0,
                    (info_w * 0.55).max(120.0),
                    26.0,
                ),
                Ink::Text,
                ep_heading,
                19.0,
                600,
            )
            .displayed(),
        );

        // Single crisp Season dropdown trigger aligned right (`Season 1 ▾`).
        let active_season_label = surface
            .filled(
                "title.season.number",
                "n",
                &surface.in_digits(&active_season_num.to_string()),
            )
            .unwrap_or_else(|| active_season_num.to_string());
        let has_multi_seasons = detail.seasons.len() > 1;
        let dd_w = ((active_season_label.chars().count() as f64) * 8.4
            + if has_multi_seasons { 52.0 } else { 32.0 })
        .clamp(108.0, 176.0);
        let dd_rect = Rect::new(card.right() - info_pad - dd_w, ly, dd_w, 34.0);
        let mut dd_plate = Part::plate(dd_rect, Ink::Raised, Corner::Field)
            .opacity(if surface.detail_season_menu_open {
                0.95
            } else {
                0.72
            })
            .border(
                Ink::Text,
                if surface.detail_season_menu_open {
                    0.38
                } else {
                    0.22
                },
                1.0,
            );
        if has_multi_seasons {
            dd_plate = dd_plate
                .touched(Touch::Does(Ask::Local(LocalMove::ToggleSeasonMenu)))
                .saying(active_season_label.clone());
        }
        scene.add(dd_plate);
        scene.add(Part::words(
            Rect::new(
                dd_rect.x + 14.0,
                dd_rect.y,
                (dd_rect.wide - if has_multi_seasons { 38.0 } else { 28.0 }).max(40.0),
                dd_rect.high,
            ),
            Ink::Text,
            active_season_label,
            13.5,
            600,
        ));
        if has_multi_seasons {
            scene.add(Part::glyph(
                Rect::new(dd_rect.right() - 24.0, dd_rect.y + 11.0, 12.0, 12.0),
                Ink::Text,
                Glyph::ChevronDown,
            ));
        }

        ly += 44.0;

        let row_h = 84.0;
        if let Some(season) = surface
            .detail_season
            .as_ref()
            .filter(|s| s.number == active_season_num)
        {
            for (idx, ep) in season.episodes.iter().enumerate() {
                if ly + row_h > card.bottom() - 10.0 {
                    break;
                }
                if idx > 0 {
                    scene.add(
                        Part::plate(
                            Rect::new(card.x + info_pad, ly, info_w, 1.0),
                            Ink::Text,
                            Corner::Square,
                        )
                        .opacity(0.09),
                    );
                }
                let row_rect = Rect::new(card.x + info_pad, ly + 1.0, info_w, row_h - 1.0);
                let ep_ref = EpisodeRef {
                    season: season.number,
                    episode: ep.number,
                };
                let is_current = detail.resume.as_ref().and_then(|r| r.episode.as_ref())
                    == Some(&ep_ref)
                    || (detail.resume.is_none() && idx == 0);
                scene.add(
                    Part::plate(row_rect, Ink::Raised, Corner::CompactCard)
                        .opacity(if is_current { 0.42 } else { 0.01 })
                        .touched(Touch::Does(Ask::Act(Action::Play {
                            title: detail.title,
                            episode: Some(ep_ref),
                        })))
                        .saying(ep.name.clone()),
                );

                // Episode index numeral on left.
                let num_w = 28.0;
                scene.add(
                    Part::words(
                        Rect::new(row_rect.x + 8.0, row_rect.y, num_w, row_rect.high),
                        Ink::Muted,
                        surface.in_digits(&ep.number.to_string()),
                        15.0,
                        600,
                    )
                    .middle(),
                );

                // 16:9 decoded episode thumbnail with subtle border, play disc, and thin 2px flush edge progress.
                let thumb_w = if wide < 560.0 { 92.0 } else { 120.0 };
                let thumb_h = 68.0;
                let thumb = Rect::new(
                    row_rect.x + 12.0 + num_w,
                    row_rect.y + (row_rect.high - thumb_h) / 2.0,
                    thumb_w,
                    thumb_h,
                );
                scene.add(Part::plate(thumb, Ink::Raised, Corner::CompactCard).border(
                    Ink::Text,
                    0.06,
                    1.0,
                ));
                if let Some(url) = [
                    ImageRole::Still,
                    ImageRole::Backdrop,
                    ImageRole::Art,
                    ImageRole::Poster,
                ]
                .iter()
                .find_map(|role| {
                    ep.images
                        .iter()
                        .find(|img| img.role == *role)
                        .map(|img| img.url.clone())
                }) {
                    scene.add(Part::picture(thumb, Corner::CompactCard, url).border(
                        Ink::Text,
                        0.08,
                        1.0,
                    ));
                }
                let play_c = Rect::new(
                    thumb.x + (thumb.wide - 26.0) / 2.0,
                    thumb.y + (thumb.high - 26.0) / 2.0,
                    26.0,
                    26.0,
                );
                scene.add(
                    Part::plate(play_c, Ink::Background, Corner::Button)
                        .opacity(0.64)
                        .border(Ink::Text, 0.60, 1.0),
                );
                scene.add(Part::glyph(
                    Rect::new(play_c.x + 8.0, play_c.y + 7.0, 12.0, 12.0),
                    Ink::Text,
                    Glyph::Play,
                ));
                if let Some(pct) = ep.percent.filter(|&p| p > 0) {
                    let frac = f64::from(pct.min(100)) / 100.0;
                    let pb = Rect::new(thumb.x, thumb.bottom() - 2.0, thumb.wide, 2.0);
                    scene.add(Part::plate(pb, Ink::Text, Corner::Square).opacity(0.28));
                    scene.add(Part::plate(
                        Rect::new(pb.x, pb.y, (pb.wide * frac).max(2.0), pb.high),
                        Ink::Join,
                        Corner::Square,
                    ));
                }

                // Episode title, duration, and synopsis.
                let tx = thumb.right() + 16.0;
                let dur_w = if ep.runtime_min.is_some() { 52.0 } else { 0.0 };
                let title_w = (row_rect.right() - 12.0 - dur_w - tx).max(60.0);
                scene.add(Part::words(
                    Rect::new(tx, row_rect.y + 12.0, title_w, 22.0),
                    Ink::Text,
                    ep.name.clone(),
                    14.5,
                    600,
                ));
                if let Some(min) = ep.runtime_min {
                    let dur_text = surface
                        .filled(
                            "title.length.minutes",
                            "m",
                            &surface.in_digits(&min.to_string()),
                        )
                        .unwrap_or_else(|| format!("{}m", surface.in_digits(&min.to_string())));
                    scene.add(
                        Part::words(
                            Rect::new(
                                row_rect.right() - 12.0 - dur_w,
                                row_rect.y + 12.0,
                                dur_w,
                                22.0,
                            ),
                            Ink::Muted,
                            dur_text,
                            13.0,
                            500,
                        )
                        .middle(),
                    );
                }
                if let Some(desc) = ep.overview.as_deref().filter(|s| !s.is_empty()) {
                    scene.add(Part::words(
                        Rect::new(
                            tx,
                            row_rect.y + 36.0,
                            (row_rect.right() - 14.0 - tx).max(60.0),
                            38.0,
                        ),
                        Ink::Muted,
                        desc.to_owned(),
                        12.5,
                        400,
                    ));
                }

                ly += row_h;
            }
        } else {
            for idx in 0..3 {
                if ly + row_h > card.bottom() - 10.0 {
                    break;
                }
                if idx > 0 {
                    scene.add(
                        Part::plate(
                            Rect::new(card.x + info_pad, ly, info_w, 1.0),
                            Ink::Text,
                            Corner::Square,
                        )
                        .opacity(0.08),
                    );
                }
                scene.add(
                    Part::plate(
                        Rect::new(card.x + info_pad, ly + 8.0, info_w, row_h - 16.0),
                        Ink::Raised,
                        Corner::CompactCard,
                    )
                    .opacity(0.24),
                );
                ly += row_h;
            }
        }

        // Floating Season dropdown menu when toggled open.
        if has_multi_seasons && surface.detail_season_menu_open {
            let item_h = 36.0;
            let pad = 6.0;
            let visible = detail.seasons.len().min(6);
            let menu_w = 186.0_f64.max(dd_rect.wide);
            let menu_h = pad * 2.0 + (visible as f64) * item_h;
            let menu = Rect::new(
                dd_rect.right() - menu_w,
                dd_rect.bottom() + 6.0,
                menu_w,
                menu_h,
            );
            scene.add(
                Part::plate(menu, Ink::Surface, Corner::Card)
                    .opacity(0.98)
                    .border(Ink::Text, 0.18, 1.0),
            );
            let mut my = menu.y + pad;
            for summary in detail.seasons.iter().take(visible) {
                let label = surface
                    .filled(
                        "title.season.number",
                        "n",
                        &surface.in_digits(&summary.number.to_string()),
                    )
                    .unwrap_or_else(|| summary.number.to_string());
                let selected = summary.number == active_season_num;
                let r = Rect::new(menu.x + 6.0, my, menu.wide - 12.0, item_h);
                scene.add(
                    Part::plate(r, Ink::Raised, Corner::Field)
                        .opacity(if selected { 0.80 } else { 0.01 })
                        .touched(Touch::Does(Ask::Local(LocalMove::SelectSeason(
                            summary.number,
                        ))))
                        .saying(label.clone()),
                );
                scene.add(Part::words(
                    Rect::new(r.x + 12.0, r.y, (r.wide - 38.0).max(40.0), r.high),
                    Ink::Text,
                    label,
                    13.5,
                    if selected { 600 } else { 400 },
                ));
                if selected {
                    scene.add(Part::glyph(
                        Rect::new(r.right() - 24.0, r.y + (r.high - 14.0) / 2.0, 14.0, 14.0),
                        Ink::Accent,
                        Glyph::Check,
                    ));
                }
                my += item_h;
            }
        }
    }
}

/// The page, every section of it.
pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    if surface.downloads_open {
        downloads::draw(surface, scene);
        bar(surface, scene);
        return;
    }
    let screen_name = surface.route.as_ref().and_then(|r| r.screen);
    if screen_name == Some(ScreenName::Settings) {
        settings::draw(surface, scene);
        if !surface.step_up_open {
            bar(surface, scene);
        }
        return;
    }
    if screen_name == Some(ScreenName::Notifications) {
        notifications::draw(surface, scene);
        bar(surface, scene);
        return;
    }
    if screen_name == Some(ScreenName::Help) {
        help::draw(surface, scene);
        bar(surface, scene);
        return;
    }
    let mut y = sizes::BAR_HIGH - surface.down;
    if screen_name == Some(ScreenName::Search) {
        y += search_bar(surface, scene, y);
    }
    for section in drawn(surface) {
        let kind = section.kind.drawn_as();
        if kind == SectionKind::Hero {
            y += hero(surface, scene, section, y);
        } else if kind == SectionKind::Notice {
            y += notice_card(surface, scene, section, y);
        } else if ROWS.contains(&kind) {
            y += row(surface, scene, section, y);
        }
    }
    if surface.screen.is_none() && screen_name != Some(ScreenName::Search) {
        waiting(surface, scene);
    }
    if surface
        .route
        .as_ref()
        .is_some_and(|r| r.target == Target::Title)
        && let Some(detail) = &surface.detail
    {
        bar(surface, scene);
        title_modal(surface, scene, detail);
        return;
    }
    bar(surface, scene);
}

/// What a page draws while it is waiting: the shape of the page that is coming, in plates with
/// nothing in them, on the same grid the real rows arrive on.
pub(super) fn waiting(_surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let card_wide = sizes::hero(wide).0;
    let card_high = hero_high(scene.window);
    let top = sizes::BAR_HIGH + sizes::hero_top(wide);
    scene.add(Part::plate(
        Rect::new(margin, top, card_wide, card_high),
        Ink::Surface,
        Corner::Panel,
    ));
    let mut y = top + card_high + sizes::HERO_GAP;
    let (_, box_high) = sizes::row_title(wide);
    let across = usize::try_from(sizes::across(wide).max(0.0) as u64).unwrap_or(0);
    while y < scene.window.high {
        scene.add(Part::plate(
            Rect::new(margin, y, sizes::tile(wide) * 2.0, box_high),
            Ink::Surface,
            Corner::Chip,
        ));
        for place in 0..across {
            let at = f64::from(u32::try_from(place).unwrap_or(u32::MAX));
            scene.add(Part::plate(
                Rect::new(
                    margin + at * sizes::pitch(wide),
                    y + box_high + sizes::TITLE_GAP + sizes::SCROLLER_INSET,
                    sizes::tile(wide),
                    sizes::tile(wide) * sizes::TILE_HIGH,
                ),
                Ink::Raised,
                Corner::Card,
            ));
        }
        y += sizes::row_pitch(wide);
    }
}

#[cfg(test)]
mod tests {
    use super::super::reading::english;
    use super::super::scene::Mark;
    use super::super::tests::route;
    use super::super::{Ask, Face, Surface, Window, sizes};
    use crate::host::Turn;
    use crate::surfaces::reading::on_the_wire;
    use contract::core_msg::{Action, Target};
    use contract::screen::{Nav, Screen};

    const WINDOWS: [(f64, f64); 5] = [
        (390.0, 844.0),
        (768.0, 899.0),
        (1280.0, 899.0),
        (1440.0, 900.0),
        (1920.0, 899.0),
    ];

    /// A page of rows as the server really sends one: a hero, a plain row of twenty, a Top 10 and
    /// a Continue Watching row. The names are distinct per row so a test can say which row it is
    /// looking at.
    pub fn a_page() -> String {
        let row = |word: &str, from: u32, many: u32, role: &str, extra: &str| {
            (0..many)
                .map(|at| {
                    format!(
                        r#"{{"title":"movie:{}","name":"{word} {}","images":[{{"role":"{role}","url":"https://pictures.example/{}.jpg"}}]{}}}"#,
                        from + at,
                        at + 1,
                        from + at,
                        extra.replace("{rank}", &(at + 1).to_string())
                    )
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        format!(
            r#"{{"name":"home","ttl_s":60,"sections":[
              {{"id":"hero","kind":"hero","tiles":[{}]}},
              {{"id":"new","kind":"row","title":"New Releases","tiles":[{}]}},
              {{"id":"top","kind":"ranked","title":"Top 10","tiles":[{}]}},
              {{"id":"keep","kind":"continue","title":"Continue Watching","tiles":[{}]}}
            ]}}"#,
            row("Opening", 1, 1, "backdrop", ""),
            row("New", 10, 20, "still", ""),
            row(
                "Top",
                100,
                10,
                "poster",
                r#","badges":[{"kind":"ranked","rank":{rank}}]"#
            ),
            row("Keep", 200, 3, "still", r#","percent":40"#),
        )
    }

    fn browsing() -> Surface {
        let mut surface = Surface::new();
        route(&mut surface, Target::Home);
        let mut turn = Turn::default();
        turn.pages.push(contract::core_msg::ScreenBody {
            request: "page".to_owned(),
            body: on_the_wire::<Screen>(&a_page()).into(),
            stale: false,
        });
        turn.pages.push(contract::core_msg::ScreenBody {
            request: "nav".to_owned(),
            body: on_the_wire::<Nav>(
                r#"{"ttl_s":60,"items":[
                {"id":"home","label":"Home","screen":"home"},
                {"id":"films","label":"Films","screen":"films"}
            ]}"#,
            )
            .into(),
            stale: false,
        });
        surface.apply(&turn);
        assert_eq!(surface.face(), Face::Browse);
        assert!(
            surface.screen.is_some(),
            "the page the server sent was not read"
        );
        assert_eq!(
            surface.nav.len(),
            2,
            "the menu the server sent was not read"
        );
        surface
    }

    /// The rows are drawn, each tile where the reference's one rule puts it, at every width.
    #[test]
    fn a_row_puts_its_tiles_where_the_reference_s_rule_puts_them() {
        let surface = browsing();
        for (wide, high) in WINDOWS {
            let scene = surface.draw(Window::new(wide, high));
            let tiles: Vec<_> = scene
                .parts
                .iter()
                .filter(|part| part.says.starts_with("New ") && part.touch.is_some())
                .collect();
            assert_eq!(
                tiles.len(),
                sizes::across(wide) as usize,
                "a row draws one page of tiles, and drew {} at {wide}",
                tiles.len()
            );
            for (place, part) in tiles.iter().enumerate() {
                let at = place as f64;
                let want_x = sizes::margin(wide) + at * sizes::pitch(wide);
                assert!(
                    (part.rect.x - want_x).abs() < 0.01,
                    "tile {place} is at {} and the rule says {want_x} at {wide}",
                    part.rect.x
                );
                assert!(
                    (part.rect.wide - sizes::tile(wide)).abs() < 0.01,
                    "tile {place} is {} wide and the rule says {} at {wide}",
                    part.rect.wide,
                    sizes::tile(wide)
                );
            }
            // Every tile is inside the page's margins.
            let last = tiles.last().expect("a tile");
            assert!(
                last.rect.right() <= wide - sizes::margin(wide) + 0.01,
                "a tile crosses the page margin at {wide}"
            );
        }
    }

    /// The row's title and the bar are drawn, and the title the server sent is the words used.
    #[test]
    fn a_page_draws_the_bar_the_hero_and_the_server_s_own_row_titles() {
        let surface = browsing();
        for (wide, high) in WINDOWS {
            let scene = surface.draw(Window::new(wide, high));
            assert!(
                scene.says("New Releases"),
                "a row title is missing at {wide}"
            );
            assert!(scene.says("Top 10"), "at {wide}");
            // The menu, by the labels the server sent, and not by the lockup beside it: the
            // lockup says `nav.home` to a reader, so asserting those words alone passed with the
            // whole menu deleted. Proved on 2026-11-13 by deleting it.
            let labels: Vec<&str> = scene.words().into_iter().collect();
            for label in ["Home", "Films"] {
                assert!(
                    labels.contains(&label),
                    "the menu item {label} is not drawn at {wide}: {labels:?}"
                );
            }
            // The item the viewer is on is the heavier one. The route is Home here.
            let weight = |words: &str| {
                scene
                    .parts
                    .iter()
                    .find_map(|part| match &part.mark {
                        Mark::Words { text, weight, .. } if text == words => Some(*weight),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("no {words} at {wide}"))
            };
            assert_eq!(weight("Home"), 500, "at {wide}");
            assert_eq!(weight("Films"), 400, "at {wide}");
            assert!(
                scene.says(&english()["common.play"]),
                "the hero has no way to play at {wide}"
            );
            // The bar is the measured height and it is drawn over the rows, so it is last.
            let bar = scene
                .parts
                .iter()
                .rev()
                .find(|part| part.rect.y == 0.0 && part.rect.wide == wide)
                .expect("a bar");
            assert!((bar.rect.high - sizes::BAR_HIGH).abs() < 0.01, "at {wide}");
        }
    }

    /// The reference's own figures at 1920: the hero fills the content box and 0 rows are visible
    /// before the page is scrolled.
    #[test]
    fn at_1920_the_hero_is_taller_than_the_window_and_no_row_is_visible() {
        let surface = browsing();
        let window = Window::new(1920.0, 899.0);
        let scene = surface.draw(window);
        let hero = scene
            .parts
            .iter()
            .find(|part| (part.rect.wide - 1800.0).abs() < 0.01)
            .expect("the hero card");
        assert!((hero.rect.high - 825.7).abs() < 1.0, "{:?}", hero.rect);
        assert!(hero.rect.x == 60.0, "the hero starts on the page margin");
        assert!(
            hero.rect.bottom() > window.high,
            "the reference sees no row at 1920 before scrolling, and this window does"
        );
    }

    /// A wheel moves the page under the bar, and never past the ends of it.
    #[test]
    fn the_page_scrolls_under_a_bar_that_stays() {
        let mut surface = browsing();
        let window = Window::new(1920.0, 899.0);
        let before = surface.draw(window);
        surface.wheel(window, 600.0);
        let after = surface.draw(window);
        let title_at = |scene: &super::super::scene::Scene| {
            scene
                .parts
                .iter()
                .find(|part| part.text() == Some("New Releases"))
                .expect("the row title")
                .rect
                .y
        };
        assert!(
            (title_at(&before) - title_at(&after) - 600.0).abs() < 0.01,
            "the page did not move by what the wheel said"
        );
        let bar_before = before.parts.iter().rev().find(|p| p.rect.y == 0.0);
        let bar_after = after.parts.iter().rev().find(|p| p.rect.y == 0.0);
        assert_eq!(
            bar_before.map(|part| part.rect),
            bar_after.map(|part| part.rect),
            "the bar moved with the page"
        );
        // And it stops at the ends.
        surface.wheel(window, -10_000.0);
        assert!((title_at(&surface.draw(window)) - title_at(&before)).abs() < 0.01);
        surface.wheel(window, 1_000_000.0);
        let far = surface.draw(window);
        assert!(title_at(&far) > -super::page_high(&surface, window));
    }

    /// A row pages by a full page of tiles, which is the content box and one gutter.
    #[test]
    fn a_row_pages_by_a_full_page_of_tiles() {
        let mut surface = browsing();
        let window = Window::new(1920.0, 899.0);
        let page = |surface: &Surface| {
            surface
                .draw(window)
                .parts
                .iter()
                .filter(|part| part.says.starts_with("New ") && part.touch.is_some())
                .map(|part| part.says.clone())
                .collect::<Vec<_>>()
        };
        let first = page(&surface);
        // The control on this row and not on another: every row has one, so it is found by the
        // row it sits beside rather than by its words.
        let tile = surface
            .draw(window)
            .parts
            .iter()
            .find(|part| part.says == "New 1")
            .expect("the first tile of the row")
            .rect;
        let on = surface
            .draw(window)
            .parts
            .iter()
            .find(|part| {
                part.says == english()["common.next"] && (part.rect.y - tile.y).abs() < 20.0
            })
            .expect("the control that pages this row")
            .rect;
        let asks = surface.click(window, on.x + 1.0, on.y + 1.0);
        assert!(asks.is_empty(), "paging a row asks the shell for nothing");
        let second = page(&surface);
        assert_eq!(first.len(), 7, "seven across at 1920: {first:?}");
        assert_eq!(first.first().map(String::as_str), Some("New 1"));
        assert_eq!(
            second.first().map(String::as_str),
            Some("New 8"),
            "a page of seven tiles did not start at the eighth: {second:?}"
        );
    }

    /// A press on a tile plays it, with the title the server named.
    #[test]
    fn a_press_on_a_tile_plays_that_title() {
        let mut surface = browsing();
        let window = Window::new(1440.0, 900.0);
        let scene = surface.draw(window);
        let tile = scene
            .parts
            .iter()
            .find(|part| part.says == "New 2" && part.touch.is_some())
            .expect("a tile")
            .rect;
        let asks = surface.click(window, tile.x + 1.0, tile.y + 1.0);
        assert_eq!(
            asks,
            vec![Ask::Act(Action::Play {
                title: contract::TitleKey::parse("movie:11").expect("a title key"),
                episode: None,
            })]
        );
    }

    /// A page with nothing in it yet draws the shape of the page that is coming, and nothing of it
    /// is outside the window.
    #[test]
    fn a_page_that_has_not_arrived_draws_the_shape_of_the_one_that_will() {
        let mut surface = Surface::new();
        route(&mut surface, Target::Wait);
        for (wide, high) in WINDOWS {
            let scene = surface.draw(Window::new(wide, high));
            assert_eq!(scene.face, Face::Waiting, "at {wide}");
            // The hero's own plate at least, and a row of tiles wherever the window has room
            // under it. At 768 the hero is 838.5 tall under an 80 px bar, so there is none.
            assert!(
                scene.parts.len() >= 2,
                "the waiting page drew nothing at {wide}"
            );
            assert!(scene.words().is_empty(), "it invented words at {wide}");
            assert!(scene.outside().is_empty(), "a part is outside at {wide}");
        }
    }

    #[test]
    fn every_label_this_page_names_is_in_the_strings_file() {
        let book = english();
        for label in [
            "badge.ranked",
            "common.back",
            "common.more_info",
            "common.next",
            "common.play",
            "door.sign_in",
            "downloads.title",
            "list.add",
            "list.added",
            "menu.help",
            "menu.settings",
            "menu.sign_out",
            "menu.switch",
            "nav.home",
            "nav.search",
            "notifications.title",
            "player.open_download",
            "say.close",
            "say.watched_percent",
            "title.episodes_more",
            "title.length.minutes",
            "title.resume",
            "title.season.many",
            "title.season.number",
            "title.season.one",
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    #[test]
    fn ultrawide_hero_keeps_controls_inside_viewport_and_absent_artwork_draws_title_words() {
        let mut surface = Surface::new();
        route(&mut surface, Target::Home);
        let mut turn = Turn::default();
        turn.pages.push(contract::core_msg::ScreenBody {
            request: "page".to_owned(),
            body: on_the_wire::<Screen>(
                r#"{"name":"home","ttl_s":60,"sections":[
                    {"id":"hero","kind":"hero","tiles":[{"title":"movie:1","name":"Big Buck Bunny","images":[]}]},
                    {"id":"row1","kind":"row","title":"Open Films","tiles":[{"title":"movie:2","name":"Sintel","images":[]}]}
                ]}"#,
            )
            .into(),
            stale: false,
        });
        surface.apply(&turn);

        // Ultrawide 2560x1080 and 3440x1440 keep Play and More Info buttons inside viewport height.
        for (wide, high) in [(2560.0, 1080.0), (3440.0, 1440.0)] {
            let win = Window::new(wide, high);
            let scene = surface.draw(win);
            assert!(scene.outside().is_empty(), "outside at {wide}x{high}");
            let play_btn = scene
                .parts
                .iter()
                .find(|p| p.touch.is_some() && p.says == english()["common.play"])
                .expect("hero Play button");
            assert!(
                play_btn.rect.bottom() <= high,
                "hero Play button clipped offscreen at {wide}x{high}: {:?}",
                play_btn.rect
            );
            // Tile without artwork draws its title name visibly instead of a blank grey rectangle.
            assert!(
                scene.words().contains(&"Sintel"),
                "tile without artwork must draw fallback title text"
            );
        }
    }

    #[test]
    fn games_notice_sections_draw_playable_cards_and_emit_game_routes() {
        let paddle_addr = format!("{}/paddle", contract::address::GAMES);
        let plasma_addr = format!("{}/plasma", contract::address::GAMES);
        let mut surface = Surface::new();
        route(&mut surface, Target::Screen);
        let mut turn = Turn::default();
        turn.pages.push(contract::core_msg::ScreenBody {
            request: "games".to_owned(),
            body: on_the_wire::<Screen>(&format!(
                r#"{{
                "name":"games",
                "ttl_s":30,
                "sections":[
                    {{"id":"game.paddle","kind":"notice","notice":{{"label":"games.paddle","text":"Paddle","action_label":"Play Paddle","action_address":"{paddle_addr}"}}}},
                    {{"id":"game.plasma","kind":"notice","notice":{{"label":"games.plasma","text":"Plasma","action_label":"Play Plasma","action_address":"{plasma_addr}"}}}}
                ]
            }}"#
            ))
            .into(),
            stale: false,
        });
        surface.apply(&turn);

        for (wide, high) in WINDOWS {
            let win = Window::new(wide, high);
            let scene = surface.draw(win);
            assert!(scene.says("Paddle"), "at {wide}");
            assert!(scene.says("Plasma"), "at {wide}");
            assert!(scene.outside().is_empty(), "a part is outside at {wide}");
        }

        let asks = surface.press(Window::new(1440.0, 900.0), "Play Paddle");
        assert_eq!(asks, vec![Ask::Go(paddle_addr)]);
    }

    #[test]
    fn series_detail_modal_fetches_and_renders_episodes_and_switches_seasons() {
        let mut surface = Surface::new();
        let mut turn = Turn::default();
        turn.views.push(contract::core_msg::View {
            route: Some(contract::core_msg::RouteTarget {
                target: Target::Title,
                screen: None,
                genre: None,
                title: Some(contract::TitleKey::parse("tv:101").expect("title key")),
                episode: None,
                code: None,
                next: None,
            }),
            ..contract::core_msg::View::default()
        });
        let asks = surface.apply(&turn);
        assert!(
            asks.iter()
                .any(|a| matches!(a, Ask::Read { path, .. } if path == "/v1/titles/tv/101")),
            "expected title detail fetch: {asks:?}"
        );

        let mut detail_turn = Turn::default();
        detail_turn.replies.push(crate::host::Reply {
            request: "surface.detail:tv:101".to_owned(),
            status: 200,
            elapsed_ms: 8,
            body: on_the_wire::<contract::screen::TitleDetail>(
                r#"{
                    "title":"tv:101",
                    "name":"Midnight Meridian",
                    "year":2026,
                    "overview":"A signal from twelve hours ahead.",
                    "seasons":[{"number":1,"episode_count":2},{"number":2,"episode_count":1}],
                    "in_list":true
                }"#,
            ),
        });
        let season_asks = surface.apply(&detail_turn);
        assert!(
            season_asks.iter().any(
                |a| matches!(a, Ask::Read { path, .. } if path == "/v1/titles/tv/101/seasons/1")
            ),
            "expected season 1 fetch: {season_asks:?}"
        );

        let mut s1_turn = Turn::default();
        s1_turn.replies.push(crate::host::Reply {
            request: "surface.season:tv:101:1".to_owned(),
            status: 200,
            elapsed_ms: 6,
            body: on_the_wire::<contract::screen::Season>(
                r#"{
                    "number":1,
                    "episodes":[
                        {"number":1,"name":"Deep Water Relay","overview":"Station Three goes dark.","runtime_min":46,"percent":100},
                        {"number":2,"name":"Twelve Hours Ahead","overview":"Nadia traces the echo.","runtime_min":48,"percent":42}
                    ]
                }"#,
            ),
        });
        let _ = surface.apply(&s1_turn);

        let win = Window::new(1280.0, 800.0);
        let scene = surface.draw(win);
        assert!(scene.says(&english()["title.episodes_more"]));
        assert!(scene.says("Deep Water Relay"));
        assert!(scene.says("Twelve Hours Ahead"));
        assert!(scene.outside().is_empty());

        let play_ep = surface.press(win, "Twelve Hours Ahead");
        assert_eq!(
            play_ep,
            vec![Ask::Act(Action::Play {
                title: contract::TitleKey::parse("tv:101").expect("title key"),
                episode: Some(contract::EpisodeRef {
                    season: 1,
                    episode: 2
                }),
            })]
        );

        let s1_label = surface
            .filled("title.season.number", "n", "1")
            .expect("season 1 label");
        // Click the Season dropdown trigger to open the season selector menu, then pick Season 2.
        assert_eq!(surface.press(win, &s1_label), Vec::new());
        let s2_label = surface
            .filled("title.season.number", "n", "2")
            .expect("season label");
        let s2_asks = surface.press(win, &s2_label);
        assert!(
            s2_asks.iter().any(
                |a| matches!(a, Ask::Read { path, .. } if path == "/v1/titles/tv/101/seasons/2")
            ),
            "expected season 2 fetch on press: {s2_asks:?}"
        );
    }
}
