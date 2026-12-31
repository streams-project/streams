//! The page of rows: the top bar, the hero and the rows under it.
//!
//! Every number this file lays out with comes from [`super::sizes`], which is a reading of
//! `reference/netflix-on-the-web.md`. Nothing is measured here and nothing is rounded here: a tile
//! is where the rule puts it at this window's width, at 160 px and at 1920.
//!
//! The web app and the Mac app draw this page part for part the same: `apps/web/style.css` and
//! `MacBrowse.swift` carry the same measures, and the tests of [`super::sizes`] hold them together.

use std::time::{Duration, Instant};

use contract::account::Profile;
use contract::address;
use contract::core_msg::Action;
use contract::screen::{BadgeKind, ImageRole, NavItem, ScreenName, Section, SectionKind, Tile};

use super::letters::{lines_of, wide_of, wide_of_ticket};
use super::scene::{Corner, Glyph, Ink, Mark, Part, Rect, Scene, ScrimDir, Spot, Ticket, Touch};
use super::settings::SettingsMove;
use super::{
    Ask, LocalMove, Surface, downloads, gate, help, here, notifications, settings, sizes, title,
};

/// The rows a page draws. A kind this build does not know is drawn as a plain row, which is what
/// `SectionKind::drawn_as` is for.
const ROWS: [SectionKind; 4] = [
    SectionKind::Row,
    SectionKind::Ranked,
    SectionKind::Continue,
    SectionKind::Grid,
];

/// Space reserved under tiles that show a progress bar: 8 px gap + 3 px bar.
const CONTINUE_BAR_EXTRA: f64 = 11.0;

fn row_has_progress(section: &Section) -> bool {
    section
        .tiles
        .iter()
        .any(|tile| tile.percent.is_some_and(|percent| percent > 0))
}

/// Pick the best image URL and matched role for a drawn width in physical pixels (`target_px` =
/// layout width * display scale factor).
///
/// Chooses the first preferred role present in `images`. Within that role, returns the narrowest
/// image whose `width >= target_px`; if none is wide enough, returns the widest; if none carries
/// a `width`, returns the first.
#[must_use]
pub(super) fn image_for_width(
    images: &[contract::screen::Image],
    roles: &[ImageRole],
    target_px: u32,
) -> Option<(String, ImageRole)> {
    roles.iter().find_map(|role| {
        let mut first: Option<&str> = None;
        let mut narrowest_enough: Option<(u32, &str)> = None;
        let mut widest: Option<(u32, &str)> = None;
        for image in images.iter().filter(|image| image.role == *role) {
            if first.is_none() {
                first = Some(image.url.as_str());
            }
            if let Some(w) = image.width.filter(|&w| w > 0) {
                if w >= target_px && narrowest_enough.is_none_or(|(best, _)| w < best) {
                    narrowest_enough = Some((w, image.url.as_str()));
                }
                if widest.is_none_or(|(best, _)| w > best) {
                    widest = Some((w, image.url.as_str()));
                }
            }
        }
        let chosen = narrowest_enough.or(widest).map(|(_, url)| url).or(first)?;
        Some((chosen.to_owned(), *role))
    })
}

/// The widest image (or first when widths are absent) of the first role that has one. Used for
/// large surfaces (hero, title header, player) that always keep full resolution.
pub(super) fn image_with_role(
    images: &[contract::screen::Image],
    roles: &[ImageRole],
) -> Option<(String, ImageRole)> {
    image_for_width(images, roles, u32::MAX)
}

pub(super) fn image(tile: &Tile, roles: &[ImageRole]) -> Option<String> {
    image_with_role(&tile.images, roles).map(|(url, _)| url)
}

/// How tall the hero is in this window: the reference's own ratio wherever it fits. A window too
/// short for it gives up only what the first row needs to announce itself.
/// `head` is the strip over it, which a tall window has room for.
fn hero_high(window: super::Window, head: f64) -> f64 {
    let raw = sizes::hero(window.wide).1;
    if window.wide < sizes::WIDE_STEP {
        raw
    } else {
        raw.min((sizes::hero_most(window) - head).max(sizes::HERO_LEAST))
    }
}

/// The title a page opens with, whose facts the hero draws.
pub(super) fn hero_title(screen: &contract::screen::Screen) -> Option<contract::TitleKey> {
    screen
        .sections
        .iter()
        .find(|section| section.kind.drawn_as() == SectionKind::Hero)
        .and_then(|section| section.tiles.first())
        .map(|tile| tile.title)
}

/// How many lines these words take in a box this wide, up to `most`.
pub(super) fn lines(text: &str, size: f64, wide: f64, most: f64) -> f64 {
    let most = usize::try_from(most.max(1.0) as u64).unwrap_or(1);
    lines_of(text, size, 400, wide, most) as f64
}

/// How long something runs, as `1h 52m`, or `47m` for less than an hour.
pub(super) fn length(surface: &Surface, minutes: u32) -> String {
    let (hours, rest) = (minutes / 60, minutes % 60);
    let key = if hours == 0 {
        "title.length.minutes"
    } else {
        "title.length.hours"
    };
    surface
        .text(key)
        .replace("{h}", &surface.in_digits(&hours.to_string()))
        .replace("{m}", &surface.in_digits(&rest.to_string()))
}

/// How wide these words are at the weight most of a page is written in.
pub(super) fn about_wide(words: &str, size: f64) -> f64 {
    wide_of(words, size, 500)
}

/// How far into a button this wide a glyph and the words after it start, so the two sit in its
/// middle together. The two take this much `beside` the words: the glyph, and the gap after it.
pub(super) fn beside_glyph(words: &str, size: f64, beside: f64, wide: f64) -> f64 {
    ((wide - beside - about_wide(words, size)) / 2.0).max(10.0)
}

fn active_sheet(surface: &Surface) -> bool {
    surface.downloads_open
        || matches!(
            surface.page_behind().and_then(|r| r.screen),
            Some(ScreenName::Settings | ScreenName::Notifications | ScreenName::Help)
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
    scene.add(Part::glass(rect, Corner::Button));
    scene.add(
        Part::plate(rect, Ink::Text, Corner::Button)
            .opacity(if active { 0.10 } else { 0.0 })
            .touched(Touch::Does(ask))
            .saying(says),
    );
    scene.add(Part::glyph(
        Rect::new(
            rect.x + (rect.wide - BAR_GLYPH) / 2.0,
            rect.y + (rect.high - BAR_GLYPH) / 2.0,
            BAR_GLYPH,
            BAR_GLYPH,
        ),
        Ink::Text,
        glyph,
    ));
}

/// Clean Netflix-style profile dropdown menu anchored below the top-right avatar chip.
fn profile_dropdown(surface: &Surface, scene: &mut Scene, right_edge: f64) {
    let wide = scene.window.wide;
    let (signed_in, adult) = (surface.signed_in(), surface.active_profile_is_adult());
    let ours = |what: SettingsMove| Ask::Local(LocalMove::Settings(what));

    // The other profiles come first, each with its face. A child changes profile on the page of
    // faces, and a visitor has none.
    let active = surface.session.as_ref().and_then(|s| s.profile.as_deref());
    let others: Vec<(usize, &Profile)> = surface
        .profiles
        .iter()
        .enumerate()
        .filter(|(_, one)| signed_in && adult && active.is_some_and(|id| id != one.id))
        .collect();

    let mut items: Vec<(Glyph, &str, Ask)> = Vec::new();
    if signed_in {
        items.push((
            Glyph::Download,
            "downloads.title",
            Ask::Local(LocalMove::OpenDownloads),
        ));
    }
    if signed_in && adult {
        items.push((
            Glyph::Edit,
            "profiles.manage",
            ours(SettingsMove::ManageProfiles),
        ));
        if !settings::transferable(&surface.profiles).is_empty() {
            items.push((
                Glyph::Transfer,
                "settings.transfer",
                ours(SettingsMove::OpenTransfer),
            ));
        }
    } else if signed_in {
        items.push((
            Glyph::Person,
            "menu.switch",
            Ask::Go(address::PROFILES.to_owned()),
        ));
    }
    if adult || !signed_in {
        items.push((
            Glyph::Settings,
            "menu.settings",
            Ask::Go(address::SETTINGS.to_owned()),
        ));
    }
    items.push((Glyph::Help, "menu.help", Ask::Go(address::HELP.to_owned())));

    // The web's own menu (`.top-menu`): 250 wide, lines of 48 with 4 between two of a kind, and the
    // way out under a line of its own.
    let (row, pad, between, apart) = (48.0, 5.0, 4.0, 8.0);
    let part =
        |count: usize| (row + between) * count as f64 - if count > 0 { between } else { 0.0 };
    let menu_wide = 250.0_f64.min((wide - 32.0).max(160.0));
    let out = if signed_in { apart + row } else { 0.0 };
    let menu = Rect::new(
        (right_edge - menu_wide).max(sizes::margin(wide)),
        (sizes::BAR_HIGH + CHIP.1) / 2.0 + 8.0,
        menu_wide,
        2.0 * pad + part(others.len()) + part(items.len()) + out,
    );
    scene.trap_modal();
    scene.add(Part::plate(menu, Ink::Raised, Corner::Card));

    let line = |scene: &mut Scene, y: f64, says: String, ask: Ask| {
        let at = Rect::new(menu.x + pad, y, menu.wide - 2.0 * pad, row);
        scene.add(
            Part::plate(at, Ink::Text, Corner::Field)
                .opacity(0.0)
                .touched(Touch::Does(ask))
                .saying(says),
        );
        at
    };
    let words = |scene: &mut Scene, at: Rect, from: f64, words: String| {
        let at = Rect::new(at.x + from, at.y, at.wide - from - 12.0, at.high);
        scene.add(Part::words(at, Ink::Text, words, 16.0, 400));
    };
    let mut y = menu.y + pad;
    for (place, one) in others {
        let says = if one.has_pin {
            surface
                .filled("say.profile_locked", "name", &one.name)
                .unwrap_or_else(|| one.name.clone())
        } else {
            one.name.clone()
        };
        let at = line(scene, y, says, ours(SettingsMove::Enter(one.id.clone())));
        let face = Rect::new(at.x + 12.0, at.y + 8.0, 32.0, 32.0);
        scene.add(Part::plate(face, Ink::Accent, Corner::Face));
        scene.add(Part::picture(face, Corner::Face, gate::wears(place, one)));
        words(scene, at, 56.0, one.name.clone());
        y += row + between;
    }
    if y > menu.y + pad {
        y -= between;
    }
    for (glyph, label, ask) in items {
        let label = surface.text(label);
        let at = line(scene, y, label.clone(), ask);
        let mark = Rect::new(at.x + 12.0, at.y + 12.0, 24.0, 24.0);
        scene.add(Part::glyph(mark, Ink::Muted, glyph));
        words(scene, at, 48.0, label);
        let kept = surface.saved_downloads.len();
        if glyph == Glyph::Download && kept > 0 {
            let badge = Rect::new(at.right() - 34.0, at.y + 14.0, 22.0, 20.0);
            let count = surface.in_digits(&kept.to_string());
            scene.add(Part::plate(badge, Ink::Accent, Corner::Chip));
            scene.add(Part::words(badge, Ink::AccentText, count, 11.0, 700).middle());
        }
        y += row + between;
    }
    if signed_in {
        let over = Rect::new(menu.x, y, menu.wide, 1.0);
        scene.add(Part::plate(over, Ink::Text, Corner::Square).opacity(0.16));
        let label = surface.text("menu.sign_out");
        let out = Ask::Act(Action::SignOut { everywhere: false });
        let at = line(scene, y - between + apart, label.clone(), out);
        words(scene, at, 12.0, label);
    }
}

/// The capsule in the bar: its height, the air at its two ends, and the words in it.
const CAPSULE_HIGH: f64 = 58.0;
const CAPSULE_BESIDE: f64 = 6.0;
const NAV_HIGH: f64 = 46.0;
/// The type of a place to go and the air at each end of it, and both in a window too narrow for them.
const NAV_TYPE: (f64, f64) = (17.0, 20.0);
const NAV_TYPE_CLOSE: (f64, f64) = (15.0, 10.0);
/// A round control of the bar, and the drawing in it.
const BAR_DISC: f64 = 52.0;
const BAR_GLYPH: f64 = 22.0;
const NAV_GAP: f64 = 2.0;

/// The viewer's picture and its caret, as one control: how large it is, the picture, and the caret.
const CHIP: (f64, f64) = (78.0, BAR_DISC);
const CHIP_FACE: f64 = 38.0;
const CHIP_CARET: f64 = 18.0;

/// How much of the page's own colour stands behind the bar once the page is under it, and how far
/// down the bar that holds before it goes.
const SHADE: f64 = 0.97;
const SHADE_FIRM: f64 = 0.7;

/// The top bar, which is the Mac's (`MacBar.swift`): the lockup on the page margin, the places to go in
/// one glass capsule in the middle, and at the end a cluster of glass (`Search`, `Bell` for adult members, `Profile Avatar + Caret`
/// dropdown holding Downloads, Switch Profiles, Settings, Help, and Sign Out).
fn bar(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let solid_bar = surface.down > 8.0 || active_sheet(surface);
    let ground = Rect::new(0.0, 0.0, wide, sizes::BAR_HIGH);
    if solid_bar {
        // The page goes on under the bar's glass. Behind the brand it is all but gone.
        let firm = sizes::BAR_HIGH * SHADE_FIRM;
        scene.add(
            Part::plate(
                Rect::new(0.0, 0.0, wide, firm),
                Ink::Background,
                Corner::Square,
            )
            .opacity(SHADE),
        );
        scene.add(Part::scrim(
            Rect::new(0.0, firm, wide, sizes::BAR_HIGH * 1.4 - firm),
            Ink::Background,
            Corner::Square,
            ScrimDir::TopToBottom,
            SHADE,
            0.0,
        ));
    } else {
        scene.add(Part::scrim(
            ground,
            Ink::Background,
            Corner::Square,
            ScrimDir::TopToBottom,
            0.70,
            0.0,
        ));
    }

    let screen_now = surface.page_behind().and_then(|r| r.screen);
    // Settings has a list of its own down the side, Help its own search, and Search is what is typed
    // in it. Over them the bar keeps the way back, the way home and who is watching.
    let bare = !surface.downloads_open
        && matches!(
            screen_now,
            Some(ScreenName::Settings | ScreenName::Help | ScreenName::Search)
        );
    let icon_s = BAR_DISC;
    let icon_y = (sizes::BAR_HIGH - icon_s) / 2.0;
    let mut brand_x = margin;
    // The account pages and Help have a way back of their own, over the menu.
    if bare && screen_now == Some(ScreenName::Search) {
        bar_icon_button(
            scene,
            Rect::new(margin, icon_y, icon_s, icon_s),
            Glyph::Back,
            false,
            surface.text("common.back"),
            Ask::Local(LocalMove::LeavePage),
        );
        brand_x += icon_s + 12.0;
    }

    let (logo_wide, logo_high) = sizes::LOGO;
    scene.add(Part {
        rect: Rect::new(
            brand_x,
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
        turn: 0.0,
        keeps: 0.5,
        fit: false,
        straight: false,
        past: false,
        tip: false,
        fallback: None,
    });

    let signed_in = surface.signed_in();
    let adult_member = surface.active_profile_is_adult();

    // Clean Netflix desktop right cluster (`01-desktop-home.md`): Search, Bell (adult), Avatar+Caret.
    let mut right_cursor = wide - margin;
    let util_gap = 8.0;

    if signed_in || surface.hello.is_some() {
        let (chip_w, chip_h) = CHIP;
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
            .map(|(idx, prof)| gate::wears(idx, prof))
            .unwrap_or_else(|| gate::default_avatar_uri(0, !adult_member));
        // As round as the picture in it and the air around that.
        scene.add(Part::glass(chip_rect, Corner::Card));
        scene.add(
            Part::plate(chip_rect, Ink::Text, Corner::Card)
                .opacity(if surface.profile_menu_open { 0.10 } else { 0.0 })
                .touched(Touch::Does(Ask::Local(LocalMove::ToggleProfileMenu)))
                .saying(surface.text("say.more_options")),
        );
        let av_rect = Rect::new(
            chip_rect.x + (chip_h - CHIP_FACE) / 2.0,
            chip_rect.y + (chip_h - CHIP_FACE) / 2.0,
            CHIP_FACE,
            CHIP_FACE,
        );
        scene.add(Part::plate(av_rect, Ink::Accent, Corner::Face));
        if signed_in {
            scene.add(Part::picture(av_rect, Corner::Face, avatar_url));
        } else {
            // A visitor, where accounts are off: a plain figure, as on the web.
            scene.add(Part::glyph(
                Rect::new(av_rect.x + 6.0, av_rect.y + 6.0, 26.0, 26.0),
                Ink::AccentText,
                Glyph::Person,
            ));
        }
        scene.add(Part::glyph(
            Rect::new(
                av_rect.right() + 6.0,
                chip_rect.y + (chip_h - CHIP_CARET) / 2.0,
                CHIP_CARET,
                CHIP_CARET,
            ),
            Ink::Text,
            if surface.profile_menu_open {
                Glyph::CaretUp
            } else {
                Glyph::Caret
            },
        ));
        right_cursor = chip_x - util_gap;
    }

    if bare {
        if screen_now == Some(ScreenName::Search) {
            super::search::field(surface, scene, right_cursor, brand_x + logo_wide + 12.0);
        }
        if surface.profile_menu_open {
            profile_dropdown(surface, scene, wide - margin);
        }
        return;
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
            let dot = Rect::new(
                bell_rect.right() + 2.0 - 17.0,
                bell_rect.y - 1.0,
                17.0,
                17.0,
            );
            scene.add(Part::plate(dot, Ink::Accent, Corner::ChipEnd));
            scene.add(Part::words(dot, Ink::AccentText, badge, 10.0, 700).middle());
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
        right_cursor = search_x - 12.0;
    }

    // The places to go: one capsule in the middle of the window, or as near it as the two ends leave.
    // Genre pages come from `/v1/nav` alongside the primary tabs (thirty or more on a real
    // catalogue); keep only primary destinations in the bar, matching Web, Mac, Vision, and TV.
    let tabs: Vec<&NavItem> = surface
        .nav
        .iter()
        .filter(|item| item.screen != ScreenName::Genre)
        .collect();
    let (nav_type, beside) = if wide <= 1140.0 {
        NAV_TYPE_CLOSE
    } else {
        NAV_TYPE
    };
    let on_it = |item: &NavItem| {
        !surface.downloads_open
            && match surface.page_behind() {
                Some(route) => here(Some(route), item),
                None if surface.on_a_title()
                    && surface
                        .screen
                        .as_ref()
                        .is_some_and(|s| s.name == ScreenName::Home) =>
                {
                    item.screen == ScreenName::Home && item.genre.is_none()
                }
                None => false,
            }
    };
    let weight_of = |item: &NavItem| if on_it(item) { 600 } else { 500 };
    let from = margin + logo_wide + 12.0;
    let room = (right_cursor - from).max(0.0);
    let gaps = tabs.len().saturating_sub(1) as f64 * NAV_GAP;
    let wides: Vec<f64> = tabs
        .iter()
        .map(|item| wide_of(&item.label, nav_type, weight_of(item)) + 2.0 * beside)
        .collect();
    let edges = gaps + 2.0 * CAPSULE_BESIDE;
    if !wides.is_empty() && room > edges {
        let words: f64 = wides.iter().sum();
        let squeeze = ((room - edges) / words).min(1.0);
        let capsule_wide = words * squeeze + edges;
        let left =
            ((wide - capsule_wide) / 2.0).clamp(from, (right_cursor - capsule_wide).max(from));
        let capsule = Rect::new(
            left,
            (sizes::BAR_HIGH - CAPSULE_HIGH) / 2.0,
            capsule_wide,
            CAPSULE_HIGH,
        );
        scene.add(Part::glass(capsule, Corner::Button));
        let mut x = left + CAPSULE_BESIDE;
        for (item, own) in tabs.iter().zip(wides) {
            let w = own * squeeze;
            let rect = Rect::new(x, (sizes::BAR_HIGH - NAV_HIGH) / 2.0, w, NAV_HIGH);
            let on = on_it(item);
            if on {
                scene.add(Part::plate(rect, Ink::Text, Corner::Button).opacity(0.22));
            }
            let ask = Ask::Go(address::of_screen(item.screen, item.genre.as_deref()));
            scene.add(
                Part::words(
                    rect,
                    Ink::Text,
                    item.label.clone(),
                    nav_type,
                    weight_of(item),
                )
                .middle()
                .opacity(if on { 1.0 } else { 0.86 })
                .touched(Touch::Does(ask)),
            );
            x += w + NAV_GAP;
        }
    }

    if surface.profile_menu_open {
        profile_dropdown(surface, scene, wide - margin);
    }
}

/// The hero card, from the page's own hero section. Full-bleed cinema scrim over artwork,
/// Netflix-proportioned display title, and crisp white Play + glass More Info pills.
fn hero(surface: &Surface, scene: &mut Scene, section: &Section, y: f64) -> f64 {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let card_wide = sizes::hero(wide).0;
    let head = head_high(surface);
    let card_high = hero_high(scene.window, head);
    let top = y + sizes::hero_top(wide);
    let rect = Rect::new(margin, top, card_wide, card_high);
    let art = section.tiles.first().and_then(|tile| {
        image_with_role(
            &tile.images,
            &[ImageRole::Backdrop, ImageRole::Still, ImageRole::Poster],
        )
    });
    if let Some((url, _)) = &art {
        // From the window's top edge, behind the bar, to a fifth above the card's foot. It is a
        // part of the page, so it leaves with the card.
        let from = y - head - sizes::BAR_HIGH;
        let lit = Rect::new(0.0, from, wide, top + card_high * 0.8 - from);
        scene.add(Part::glow(lit, url.clone()));
    }
    scene.add(Part::plate(rect, Ink::Surface, Corner::Panel));
    let Some(tile) = section.tiles.first() else {
        scene.add(
            Part::plate(rect, Ink::Surface, Corner::Panel)
                .opacity(0.0)
                .border(Ink::Text, 0.06, 1.5),
        );
        return sizes::hero_top(wide) + card_high + sizes::hero_foot(wide);
    };
    if let Some((url, role)) = art {
        // A fifth of the way down: faces are up there. A poster-only title fits whole (`contain`)
        // matching Web & Mac so heads and titles are never cut off.
        scene.add(
            Part::picture(rect, Corner::Panel, url)
                .keeping(0.2)
                .fitted(role == ImageRole::Poster)
                .saying(tile.name.clone()),
        );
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

    // Two reading scrims, over the words and no further, so the picture keeps its own light. The
    // painter eases them to nothing, so neither has an edge, and the card has no outline that
    // reads as one: at 4% it only keeps the corners of a picture as dark as the page behind it.
    let (under, beside) = (rect.high * 0.60, rect.wide * 0.66);
    scene.add(Part::scrim(
        rect_foot(rect, under),
        Ink::Background,
        Corner::Panel,
        ScrimDir::BottomToTop,
        0.55,
        0.0,
    ));
    scene.add(Part::scrim(
        Rect::new(rect.x, rect.y, beside, rect.high),
        Ink::Background,
        Corner::Panel,
        ScrimDir::LeftToRight,
        0.68,
        0.0,
    ));
    scene.add(
        Part::plate(rect, Ink::Surface, Corner::Panel)
            .opacity(0.0)
            .border(Ink::Text, 0.04, 1.0),
    );

    let inset = sizes::hero_inset(wide);
    let stacked = wide < 600.0;
    let inside = (rect.wide - 2.0 * inset).max(0.0);
    let from = rect.x + inset;
    // Laid out from the foot up, as a page that ends its words there does.
    let mut foot = rect.bottom() - inset;

    foot -= hero_buttons(
        surface,
        scene,
        tile,
        Rect::new(from, foot, inside, 0.0),
        stacked,
    );
    foot -= if stacked { 20.0 } else { 32.0 };

    let facts = surface.facts_of(tile.title);
    let story = facts
        .and_then(|detail| detail.overview.as_deref())
        .map(str::trim)
        .filter(|words| !words.is_empty() && !stacked);
    if let Some(words) = story {
        let (size, line) = sizes::story(wide);
        let column = (rect.wide * sizes::STORY_WIDE).min(inside);
        let high = lines(words, size, column, 3.0) * line;
        foot -= high;
        scene.add(
            Part::words(
                Rect::new(from, foot, column, high),
                Ink::Text,
                words,
                size,
                400,
            )
            .leading(line),
        );
        foot -= 8.0;
    }

    foot -= HERO_FACTS_HIGH;
    hero_facts(
        surface,
        scene,
        tile,
        Rect::new(from, foot, inside, HERO_FACTS_HIGH),
    );
    foot -= 16.0;

    if let Some(url) = image(tile, &[ImageRole::Logo]) {
        // The title's own lettering, up to a third of the card across.
        let most = (0.22 * sizes::hero_most(scene.window)).min(143.0);
        scene.add(Part::lettering(
            Rect::new(from, foot - most, inside * 0.33, most),
            url,
            tile.name.clone(),
        ));
    } else {
        let (size, high) = if stacked { (24.0, 30.0) } else { (56.0, 66.0) };
        scene.add(
            Part::words(
                Rect::new(from, foot - high, inside, high),
                Ink::Text,
                tile.name.clone(),
                size,
                800,
            )
            .displayed(),
        );
    }
    sizes::hero_top(wide) + card_high + sizes::hero_foot(wide)
}

/// The entry of the menu whose name stands over the page in view, once the page is here.
fn over(surface: &Surface) -> Option<&NavItem> {
    let route = surface.page_behind()?;
    let item = NavItem::over(&surface.nav, route.screen?, route.genre.as_deref())?;
    let here = surface
        .screen
        .as_ref()
        .is_some_and(|screen| screen.name == item.screen);
    (here && !surface.downloads_open && !drawn(surface).is_empty()).then_some(item)
}

fn head_high(surface: &Surface) -> f64 {
    over(surface).map_or(0.0, |_| sizes::HEAD_HIGH)
}

/// The genres listed under the page in view: Films and Series each have their own.
fn genres(surface: &Surface) -> Vec<&NavItem> {
    over(surface).map_or_else(Vec::new, |page| {
        surface
            .nav
            .iter()
            .filter(|item| item.is_genre_of(page.screen))
            .collect()
    })
}

/// The web's `.page-head`: the page's name, and the button of its genres where it has any. Gives
/// back the button, which the list hangs from.
fn head(surface: &Surface, scene: &mut Scene) -> Option<Rect> {
    let page = over(surface)?;
    let y = sizes::BAR_HIGH - surface.down;
    let x = sizes::margin(scene.window.wide);
    let name_wide = wide_of(&page.label, 24.0, 700);
    scene.add(Part::words(
        Rect::new(x, y + 11.0, name_wide + 2.0, 30.0),
        Ink::Text,
        page.label.clone(),
        24.0,
        700,
    ));
    if genres(surface).is_empty() {
        return None;
    }
    let word = surface.text("title.genres");
    let word_wide = wide_of(&word, 15.0, 500);
    let pill = Rect::new(
        x + name_wide + 14.0,
        y + 8.0,
        14.0 + word_wide + 8.0 + 18.0 + 14.0,
        36.0,
    );
    let open = surface.genres_from.is_some();
    scene.add(
        Part::plate(pill, Ink::Text, Corner::Button)
            .opacity(if open { 0.20 } else { 0.12 })
            .touched(Touch::Does(Ask::Local(LocalMove::ToggleGenres)))
            .saying(word.clone()),
    );
    scene.add(Part::words(
        Rect::new(pill.x + 14.0, pill.y, word_wide + 2.0, pill.high),
        Ink::Text,
        word,
        15.0,
        500,
    ));
    scene.add(Part::glyph(
        Rect::new(pill.right() - 32.0, pill.y + 9.0, 18.0, 18.0),
        Ink::Text,
        if open { Glyph::CaretUp } else { Glyph::Caret },
    ));
    Some(pill)
}

/// A line of the list of genres, the air round them all, and the tallest the list is.
const GENRE_LINE: f64 = 48.0;
const GENRE_PAD: f64 = 5.0;
const GENRES_HIGH: f64 = 560.0;

/// How many genres the open list shows at once: whole lines, as many as the window has room for.
fn genres_in_view(window: super::Window, many: usize) -> usize {
    let room = GENRES_HIGH.min(window.high - 170.0) - 2.0 * GENRE_PAD;
    usize::try_from((room / GENRE_LINE).max(1.0) as u64)
        .unwrap_or(1)
        .min(many)
}

/// Move the open list by this turn of the wheel, a line at the least. Says whether it moved.
pub(super) fn turn_genres(surface: &mut Surface, window: super::Window, by: f64) -> bool {
    let Some(from) = surface.genres_from else {
        return false;
    };
    let many = genres(surface).len();
    let last = many - genres_in_view(window, many);
    let lines = usize::try_from((by.abs() / GENRE_LINE).max(1.0) as u64).unwrap_or(1);
    let to = if by < 0.0 {
        from.saturating_sub(lines)
    } else {
        (from + lines).min(last)
    };
    surface.genres_from = Some(to);
    to != from
}

/// The open list of genres (`.genres-list`), hung from its button. A press anywhere else shuts it.
fn genre_list(surface: &Surface, scene: &mut Scene, pill: Rect) {
    let Some(from) = surface.genres_from else {
        return;
    };
    let every = genres(surface);
    let shown = genres_in_view(scene.window, every.len());
    let from = from.min(every.len() - shown);
    scene.trap_modal();
    let whole = Rect::new(0.0, 0.0, scene.window.wide, scene.window.high);
    scene.add(
        Part::plate(whole, Ink::Background, Corner::Square)
            .opacity(0.0)
            .touched(Touch::Does(Ask::Local(LocalMove::ToggleGenres)))
            .saying(surface.text("say.close")),
    );
    let menu = Rect::new(
        pill.x,
        pill.bottom() + 6.0,
        280.0_f64.min(scene.window.wide - pill.x - 16.0),
        2.0 * GENRE_PAD + GENRE_LINE * shown as f64,
    );
    scene.add(Part::plate(menu, Ink::Raised, Corner::Card));
    for (line, item) in every.iter().skip(from).take(shown).enumerate() {
        let at = Rect::new(
            menu.x + GENRE_PAD,
            menu.y + GENRE_PAD + GENRE_LINE * line as f64,
            menu.wide - 2.0 * GENRE_PAD,
            GENRE_LINE,
        );
        // The last line in view goes dim while there are more below it.
        let more = line + 1 == shown && from + shown < every.len();
        scene.add(
            Part::plate(at, Ink::Text, Corner::Field)
                .opacity(0.0)
                .touched(Touch::Does(Ask::Go(address::of_screen(
                    item.screen,
                    item.genre.as_deref(),
                ))))
                .saying(item.label.clone()),
        );
        scene.add(
            Part::words(
                Rect::new(at.x + 12.0, at.y, at.wide - 24.0, at.high),
                Ink::Text,
                item.label.clone(),
                16.0,
                400,
            )
            .opacity(if more { 0.4 } else { 1.0 }),
        );
    }
}

/// The lowest part of this box, this tall.
fn rect_foot(rect: Rect, high: f64) -> Rect {
    Rect::new(rect.x, rect.bottom() - high, rect.wide, high)
}

/// The box the facts under a hero's name stand in.
const HERO_FACTS_HIGH: f64 = 24.0;

/// A hero's facts in one line, told apart by dots that stay behind the words: its kind, one genre,
/// its year, how much of it there is, and its age mark. A tile knows only the first two, and the
/// rest arrive with the title's page.
fn hero_facts(surface: &Surface, scene: &mut Scene, tile: &Tile, at: Rect) {
    const BESIDE: f64 = 8.0;
    let (size, weight) = (16.0, 500);
    let detail = surface.facts_of(tile.title);
    let series = tile.title.kind() == contract::TitleKind::Tv;
    let mut said = vec![surface.text(if series {
        "title.kind.series"
    } else {
        "title.kind.film"
    })];
    said.extend(
        tile.tags
            .first()
            .or_else(|| detail.and_then(|detail| detail.genres.first()))
            .cloned(),
    );
    if let Some(detail) = detail {
        said.extend(detail.year.map(|year| surface.in_digits(&year.to_string())));
        if !detail.seasons.is_empty() {
            let many = detail.seasons.len();
            let key = if many == 1 {
                "title.season.one"
            } else {
                "title.season.many"
            };
            said.extend(surface.filled(key, "n", &surface.in_digits(&many.to_string())));
        } else if let Some(minutes) = detail.runtime_min {
            said.push(length(surface, minutes));
        }
    }
    said.retain(|fact| !fact.is_empty());

    let mut x = at.x;
    let dot = |scene: &mut Scene, x: f64| {
        let wide = wide_of("\u{2022}", size, weight);
        scene.add(
            Part::words(
                Rect::new(x + BESIDE, at.y, wide + 2.0, at.high),
                Ink::Text,
                "\u{2022}",
                size,
                weight,
            )
            .opacity(0.40),
        );
        x + wide + 2.0 * BESIDE
    };
    for (place, fact) in said.iter().enumerate() {
        let long = wide_of(fact, size, weight);
        let from = if place == 0 {
            x
        } else {
            x + wide_of("\u{2022}", size, weight) + 2.0 * BESIDE
        };
        if from + long > at.right() {
            break;
        }
        if place > 0 {
            x = dot(scene, x);
        }
        scene.add(Part::words(
            Rect::new(x, at.y, long + 2.0, at.high),
            Ink::Text,
            fact.clone(),
            size,
            weight,
        ));
        x += long;
    }
    if let Some(mark) = detail.and_then(|detail| detail.age.as_ref()) {
        let ticket = Ticket::new(mark, 14.0);
        let long = wide_of_ticket(&ticket);
        if x + long + 24.0 <= at.right() {
            if !said.is_empty() {
                x = dot(scene, x);
            }
            scene.add(Part::ticket(Rect::new(x, at.y, long, at.high), ticket));
        }
    }
}

/// The hero's two buttons, standing on the foot of `at`: a white Play with its mark, and a flat
/// grey More Info with words alone, as the reference has them. Returns how tall they are.
fn hero_buttons(surface: &Surface, scene: &mut Scene, tile: &Tile, at: Rect, stacked: bool) -> f64 {
    let more_words = surface.text("common.more_info");
    let play_words = surface.text("common.play");
    let play_ask = Ask::Act(Action::Play {
        title: tile.title,
        episode: tile.episode.clone(),
    });
    let more_ask = Ask::Go(title_address(tile));
    if stacked {
        let (pill, size) = (42.0, 16.0);
        let wide = at.wide.min(sizes::READING);
        let more = Rect::new(at.x, at.y - pill, wide, pill);
        let play = Rect::new(at.x, more.y - sizes::GUTTER - pill, wide, pill);
        scene.add(
            Part::plate(play, Ink::Text, Corner::Button)
                .touched(Touch::Does(play_ask))
                .saying(play_words.clone()),
        );
        scene.add(Part::words(play, Ink::Background, play_words, size, 600).middle());
        scene.add(
            Part::plate(more, Ink::Quiet, Corner::Button)
                .opacity(0.40)
                .touched(Touch::Does(more_ask))
                .saying(more_words.clone()),
        );
        scene.add(Part::words(more, Ink::Text, more_words, size, 600).middle());
        return pill * 2.0 + sizes::GUTTER;
    }
    // 28 at each end, less the 4 a mark has round it inside its own box.
    let (pill, ends, icon, beside, size) = (48.0, 28.0, 24.0, 8.0, 17.0);
    let y = at.y - pill;
    let words_from = ends - 4.0 + icon + beside;
    let long = wide_of(&play_words, size, 600);
    let play = Rect::new(at.x, y, words_from + long + ends, pill);
    scene.add(
        Part::plate(play, Ink::Text, Corner::Button)
            .touched(Touch::Does(play_ask))
            .saying(play_words.clone()),
    );
    scene.add(Part::glyph(
        Rect::new(play.x + ends - 4.0, y + (pill - icon) / 2.0, icon, icon),
        Ink::Background,
        Glyph::Play,
    ));
    scene.add(Part::words(
        Rect::new(play.x + words_from, y, long + 4.0, pill),
        Ink::Background,
        play_words,
        size,
        600,
    ));
    let more = Rect::new(
        play.right() + 12.0,
        y,
        wide_of(&more_words, size, 600) + 2.0 * ends,
        pill,
    );
    if !more_words.is_empty() && more.right() <= at.right() {
        scene.add(
            Part::plate(more, Ink::Quiet, Corner::Button)
                .opacity(0.40)
                .touched(Touch::Does(more_ask))
                .saying(more_words.clone()),
        );
        scene.add(Part::words(more, Ink::Text, more_words, size, 600).middle());
    }
    pill
}

/// The page of the title on this tile.
pub(super) fn title_address(tile: &Tile) -> String {
    format!(
        "{}{}-{}",
        address::TITLE,
        tile.title.kind().word(),
        tile.title.id()
    )
}

/// The pictures a wide card at rest may show, best first: the one with the title's name on it.
/// Matches `CARD_ROLES` in `apps/web/src/surfaces/mod.rs`.
pub(super) const CARD_ROLES: [ImageRole; 4] = [
    ImageRole::Card,
    ImageRole::Backdrop,
    ImageRole::Still,
    ImageRole::Poster,
];

/// Whether a picture of this role already carries the title's name on it.
/// Matches `says_its_name` in `apps/web/src/surfaces/mod.rs`.
#[must_use]
pub(super) const fn says_its_name(role: ImageRole) -> bool {
    matches!(role, ImageRole::Card | ImageRole::Poster)
}

/// Geometry and typography for `.card-told` on wide cards at rest, number for number with
/// `apps/web/style.css`.
const CARD_TOLD_PAD_SHARE: f64 = 0.05;
const CARD_TOLD_BADGE_PAD: f64 = 36.0;
const CARD_LOGO_MAX_WIDE_SHARE: f64 = 0.60;
const CARD_LOGO_MAX_HIGH_SHARE: f64 = 0.34;
const CARD_TITLE_VW: f64 = 0.011;
const CARD_TITLE_MIN: f64 = 13.0;
const CARD_TITLE_MAX: f64 = 18.0;
const CARD_TITLE_LINE_RATIO: f64 = 1.2;
const CARD_TITLE_SHADE: f64 = 0.80;

/// What a wide card at rest draws over its artwork when the artwork itself does not say its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum WideCardOverlay {
    /// Step 2: bottom shade + title logo (falls back to `tile.name` if the logo fails to load).
    Logo(String),
    /// Step 3: bottom shade + `tile.name` text (at most two lines, then truncated).
    Name,
}

/// Choose the overlay for a wide card whose chosen artwork does not carry its name.
#[must_use]
pub(super) fn wide_card_overlay(tile: &Tile, logo_px: u32) -> WideCardOverlay {
    if let Some((url, _)) = image_for_width(&tile.images, &[ImageRole::Logo], logo_px) {
        WideCardOverlay::Logo(url)
    } else {
        WideCardOverlay::Name
    }
}

/// Draw the `.card-told` bottom shade (`Ink::Background`, 80%->0% over lower 50%) and either the
/// title's `Logo` (up to 60% wide x 34% high of the padded box) or `tile.name` (at most two lines,
/// then cut) in the bottom-leading corner of a wide card at rest.
pub(super) fn draw_wide_card_overlay(scene: &mut Scene, rect: Rect, tile: &Tile, has_badge: bool) {
    let half = rect.high / 2.0;
    scene.add(Part::scrim(
        Rect::new(rect.x, rect.y + half, rect.wide, half),
        Ink::Background,
        Corner::Card,
        ScrimDir::BottomToTop,
        CARD_TITLE_SHADE,
        0.0,
    ));
    let pad_x = rect.wide * CARD_TOLD_PAD_SHARE;
    let pad_bottom = if has_badge {
        CARD_TOLD_BADGE_PAD
    } else {
        pad_x
    };
    let avail_w = (rect.wide - 2.0 * pad_x).max(20.0);
    let avail_h = (rect.high - pad_bottom).max(16.0);
    let size = (scene.window.wide * CARD_TITLE_VW).clamp(CARD_TITLE_MIN, CARD_TITLE_MAX);
    let line = size * CARD_TITLE_LINE_RATIO;
    let logo_w = avail_w * CARD_LOGO_MAX_WIDE_SHARE;
    let logo_h = avail_h * CARD_LOGO_MAX_HIGH_SHARE;
    match wide_card_overlay(tile, scene.window.drawn_px(logo_w)) {
        WideCardOverlay::Logo(url) => {
            let logo_rect = Rect::new(
                rect.x + pad_x,
                rect.bottom() - pad_bottom - logo_h,
                logo_w,
                logo_h,
            );
            scene.add(Part::lettering(logo_rect, url, tile.name.clone()).named_as(size, 700, line));
        }
        WideCardOverlay::Name => {
            let rows = lines_of(&tile.name, size, 700, avail_w, 2).clamp(1, 2);
            let high = rows as f64 * line;
            let text_rect = Rect::new(
                rect.x + pad_x,
                rect.bottom() - pad_bottom - high,
                avail_w,
                high,
            );
            scene
                .add(Part::words(text_rect, Ink::Text, tile.name.clone(), size, 700).leading(line));
        }
    }
}

/// The pictures a clean backdrop surface (hover card, search grid, hero) may wear, best first.
pub(super) const TILE_ART: [ImageRole; 3] =
    [ImageRole::Backdrop, ImageRole::Still, ImageRole::Poster];

/// The pictures a place in a Top 10 row may wear, best first.
const POSTER_ART: [ImageRole; 2] = [ImageRole::Poster, ImageRole::Art];

/// The numeral of a place in a Top 10 row, beside this poster.
fn rank_place(surface: &Surface, scene: &mut Scene, poster: Rect, tile: &Tile) {
    let Some(rank) = tile.badges.iter().find_map(|badge| badge.rank) else {
        return;
    };
    let (size, foot, start) = sizes::rank_place(rank);
    let half = poster.wide;
    let (from, to) = sizes::rank_fade(rank);
    scene.add(
        Part::numeral(
            Rect::new(
                poster.x - half + half * start,
                poster.y,
                half * 1.5,
                half * foot,
            ),
            surface.in_digits(&rank.to_string()),
            half * size,
            half * sizes::RANK_LINE,
            (half * (from - start), half * (to - start)),
        )
        .opacity(sizes::rank_ink(rank))
        .running_past(),
    );
}

/// What says a title has just come: in the middle of its picture, near the foot.
fn new_mark(surface: &Surface, scene: &mut Scene, picture: Rect, tile: &Tile) {
    if !tile.badges.iter().any(|badge| badge.kind == BadgeKind::New) {
        return;
    }
    let words = surface.text("badge.new");
    let (size, high, beside, up) = NEW_MARK;
    let wide = wide_of(&words, size, 700) + 2.0 * beside;
    let mark = Rect::new(
        picture.x + (picture.wide - wide) / 2.0,
        picture.bottom() - up - high,
        wide,
        high,
    );
    scene.add(Part::plate(mark, Ink::Join, Corner::Chip));
    scene.add(Part::words(mark, Ink::JoinText, words, size, 700).middle());
}

/// Its type, its height, the air beside its words, and how far over the picture's foot it is.
const NEW_MARK: (f64, f64, f64, f64) = (13.0, 22.0, 9.0, 8.0);

/// One tile of a row, with what it is marked with.
fn tile_at(surface: &Surface, scene: &mut Scene, rect: Rect, tile: &Tile, kind: SectionKind) {
    let spot = |scene: &mut Scene| {
        scene.spots.push(Spot {
            part: scene.parts.len(),
            rect,
            tile: tile.clone(),
            kind,
        });
    };
    let ask = Ask::Go(title_address(tile));
    if kind == SectionKind::Ranked {
        // The rank in the left half and a portrait poster in the right, which is the one place a
        // portrait poster appears on a page of rows.
        let half = rect.wide / 2.0;
        let poster = Rect::new(rect.x + half, rect.y, half, half * sizes::RANKED_HIGH);
        // Its end goes under the poster, so it is drawn first.
        rank_place(surface, scene, poster, tile);
        spot(scene);
        scene.add(
            Part::plate(poster, Ink::Raised, Corner::CardEnd)
                .touched(Touch::Does(ask.clone()))
                .saying(tile.name.clone()),
        );
        if let Some((url, _)) = image_for_width(
            &tile.images,
            &POSTER_ART,
            scene.window.drawn_px(poster.wide),
        ) {
            scene.add(Part::picture(poster, Corner::CardEnd, url).saying(tile.name.clone()));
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
        new_mark(surface, scene, poster, tile);
        return;
    }
    spot(scene);
    scene.add(
        Part::plate(rect, Ink::Raised, Corner::Card)
            .touched(Touch::Does(ask))
            .saying(tile.name.clone()),
    );
    if let Some((url, role)) =
        image_for_width(&tile.images, &CARD_ROLES, scene.window.drawn_px(rect.wide))
    {
        scene.add(
            Part::picture(rect, Corner::Card, url)
                .fitted(role == ImageRole::Poster)
                .saying(tile.name.clone()),
        );
        if !says_its_name(role) {
            let has_badge = scene.window.wide >= sizes::WIDE_STEP
                && tile.badges.iter().any(|badge| badge.kind == BadgeKind::New);
            draw_wide_card_overlay(scene, rect, tile, has_badge);
        }
    } else {
        // A title without a picture says its name in the middle of its tile.
        let size = (scene.window.wide * 0.0135).clamp(12.0, 15.0);
        let room = (rect.wide - 16.0).max(0.0);
        let line = size * 1.25;
        let high = lines_of(&tile.name, size, 600, room, 4) as f64 * line;
        scene.add(
            Part::words(
                Rect::new(rect.x + 8.0, rect.y + (rect.high - high) / 2.0, room, high),
                Ink::Text,
                tile.name.clone(),
                size,
                600,
            )
            .leading(line)
            .middle(),
        );
    }
    new_mark(surface, scene, rect, tile);
    // Netflix desktop Continue Watching progress bar: thin 3 px bar centered cleanly underneath
    // the card (~68% of card width, 8 px gap below the artwork) rather than floating over art.
    if let Some(raw_percent) = tile.percent.filter(|&percent| percent > 0) {
        let bar_w = (rect.wide * 0.68).clamp(40.0, rect.wide);
        let bar_x = rect.x + (rect.wide - bar_w) / 2.0;
        let bar_h = 3.0;
        let bar = Rect::new(bar_x, rect.bottom() + 8.0, bar_w, bar_h);
        scene.add(Part::plate(bar, Ink::Text, Corner::ChipEnd).opacity(0.24));
        let percent = f64::from(raw_percent.min(100)) / 100.0;
        scene.add(
            Part::plate(
                Rect::new(
                    bar.x,
                    bar.y,
                    (bar.wide * percent).clamp(0.0, bar.wide),
                    bar.high,
                ),
                Ink::Accent,
                Corner::ChipEnd,
            )
            .saying(
                surface
                    .filled("say.watched_percent", "percent", &raw_percent.to_string())
                    .unwrap_or_default(),
            ),
        );
    }
}

/// One row: its title, the page of tiles the viewer is on, and the controls that move it.
/// The arrow in the strip that pages a row: 28 on a line of 56, as the reference's is.
pub(super) fn row_arrow(strip: Rect, arrow: &str) -> Part {
    Part::words(
        Rect::new(
            strip.x,
            strip.y + (strip.high - 56.0) / 2.0,
            strip.wide,
            56.0,
        ),
        Ink::Text,
        arrow,
        28.0,
        400,
    )
    .middle()
}

const ROW_PAGE_TIME: Duration = Duration::from_millis(750);

/// A rail's scroll offset and target, in tiles from the leading edge.
#[derive(Default)]
pub(super) struct RowPaging {
    offset: f64,
    target: usize,
    started: Option<(Instant, f64)>,
}

impl RowPaging {
    pub(super) fn step(&mut self, on: bool, across: usize, last: usize, still: bool) {
        let now = Instant::now();
        self.advance(now);
        self.target = self.target.min(last);
        self.target = if on {
            (self.target + across).min(last)
        } else {
            self.target.saturating_sub(across)
        };
        if still {
            self.finish();
        } else {
            self.started = Some((now, self.offset));
        }
    }

    pub(super) fn advance(&mut self, now: Instant) {
        if let Some((start, from)) = self.started {
            let time =
                now.saturating_duration_since(start).as_secs_f64() / ROW_PAGE_TIME.as_secs_f64();
            if time >= 1.0 {
                self.finish();
            } else {
                self.offset = from + (self.target as f64 - from) * paging_progress(time);
            }
        }
    }

    pub(super) fn finish(&mut self) {
        self.offset = self.target as f64;
        self.started = None;
    }

    pub(super) fn moving(&self) -> bool {
        self.started.is_some()
    }

    /// The first tile in view once this row stands still.
    pub(super) const fn goes_to(&self) -> usize {
        self.target
    }
}

/// Solve the time coordinate of the paging curve before reading its distance coordinate.
fn paging_progress(time: f64) -> f64 {
    if time <= 0.0 {
        return 0.0;
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..18 {
        let t = (lo + hi) / 2.0;
        let rest = 1.0 - t;
        let x = (1.2 * rest * rest + 0.6 * rest * t + t * t) * t;
        if x < time {
            lo = t;
        } else {
            hi = t;
        }
    }
    let t = (lo + hi) / 2.0;
    t * t * (3.0 - 2.0 * t)
}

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
    let ranked = kind == SectionKind::Ranked;
    let top = y + box_high + sizes::TITLE_GAP + sizes::SCROLLER_INSET;
    let across = sizes::across(wide);
    let count = across as usize;
    let last = section.tiles.len().saturating_sub(count);
    // The last page ends on the last tile, so it is full too.
    let offset = surface
        .paged
        .get(&section.id)
        .map_or(0.0, |page| page.offset)
        .min(last as f64);
    let from = offset.floor() as usize;
    let rect_of = |at: f64| {
        Rect::new(
            margin + at * sizes::pitch(wide),
            top,
            sizes::tile(wide),
            sizes::row_tile_high(wide, ranked),
        )
    };
    // The next tile and the last one show in the margins, so a row says it goes on. They are only
    // pictures there: the strip over them is what is pressed.
    let beside = [
        (from.checked_sub(1), rect_of(-1.0)),
        (Some(from + count), rect_of(across)),
    ];
    for (place, rect) in beside.into_iter().filter(|_| offset.fract() == 0.0) {
        let (roles, rect) = if ranked {
            let half = rect.wide / 2.0;
            let poster = Rect::new(rect.x + half, rect.y, half, rect.high);
            if let Some(tile) = place.and_then(|place| section.tiles.get(place)) {
                rank_place(surface, scene, poster, tile);
            }
            (&POSTER_ART[..], poster)
        } else {
            (&CARD_ROLES[..], rect)
        };
        let target_px = scene.window.drawn_px(rect.wide);
        if let Some((url, _)) = place
            .and_then(|place| section.tiles.get(place))
            .and_then(|tile| image_for_width(&tile.images, roles, target_px))
        {
            scene.add(Part::picture(rect, Corner::Card, url).running_past());
        }
    }
    let start = from.saturating_sub(1);
    for (place, tile) in section.tiles.iter().enumerate().skip(start).take(count + 3) {
        let rect = rect_of(place as f64 - offset);
        if offset.fract() == 0.0 && !(from..from + count).contains(&place) {
            continue;
        }
        if rect.right() <= 0.0 || rect.x >= wide {
            continue;
        }
        let first_part = scene.parts.len();
        let first_spot = scene.spots.len();
        tile_at(surface, scene, rect, tile, kind);
        if rect.right() <= margin || rect.x >= wide - margin {
            scene.spots.truncate(first_spot);
            for part in &mut scene.parts[first_part..] {
                part.touch = None;
            }
        }
        if rect.x < 0.0 || rect.right() > wide {
            for part in &mut scene.parts[first_part..] {
                part.past = true;
            }
        }
    }
    // The controls that page the row, each in a translucent scrim as wide as the page margin.
    let scrim = sizes::scrim(wide);
    let scroller = sizes::row_tile_high(wide, ranked) + 2.0 * sizes::SCROLLER_INSET;
    if offset < last as f64 {
        let next_rect = Rect::new(wide - scrim, top - sizes::SCROLLER_INSET, scrim, scroller);
        scene.add(
            Part::plate(next_rect, Ink::Background, Corner::Square)
                .opacity(0.50)
                .touched(Touch::Does(Ask::Page {
                    section: section.id.clone(),
                    on: true,
                }))
                .saying(surface.text("common.next")),
        );
        scene.add(row_arrow(next_rect, "\u{203A}"));
    }
    if offset > 0.0 {
        let prev_rect = Rect::new(0.0, top - sizes::SCROLLER_INSET, scrim, scroller);
        scene.add(
            Part::plate(prev_rect, Ink::Background, Corner::Square)
                .opacity(0.50)
                .touched(Touch::Does(Ask::Page {
                    section: section.id.clone(),
                    on: false,
                }))
                .saying(surface.text("common.back")),
        );
        scene.add(row_arrow(prev_rect, "\u{2039}"));
    }
    let extra = if row_has_progress(section) {
        CONTINUE_BAR_EXTRA
    } else {
        0.0
    };
    sizes::row_pitch_of(wide, ranked) + extra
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

fn my_streams(surface: &Surface) -> Option<ScreenName> {
    surface
        .page_behind()
        .and_then(|route| route.screen)
        .filter(|name| matches!(name, ScreenName::Mine | ScreenName::MyList))
}

fn my_streams_waiting(surface: &Surface) -> bool {
    let wanted = surface
        .page_behind()
        .and_then(|route| route.screen)
        .filter(|name| {
            matches!(
                name,
                ScreenName::Mine | ScreenName::MyList | ScreenName::Games
            )
        });
    wanted.is_some_and(|name| {
        !surface
            .screen
            .as_ref()
            .is_some_and(|screen| screen.name == name)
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
        super::cards::button(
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

/// True where the page in view is one the server built out of rows, and it is here.
pub(super) fn shows_rows(surface: &Surface) -> bool {
    let own = matches!(
        surface.page_behind().and_then(|route| route.screen),
        Some(
            ScreenName::Settings
                | ScreenName::Notifications
                | ScreenName::Help
                | ScreenName::Search
        )
    );
    surface.face() == super::Face::Browse
        && !surface.downloads_open
        && !surface.on_a_title()
        && !own
        && !my_streams_waiting(surface)
}

/// How tall the whole page is, which is what a window may be scrolled over.
pub(super) fn page_high(surface: &Surface, window: super::Window) -> f64 {
    if surface.downloads_open {
        return downloads::page_high(surface, window);
    }
    match surface.page_behind().and_then(|r| r.screen) {
        Some(ScreenName::Settings) => return settings::page_high(surface, window),
        Some(ScreenName::Notifications) => return notifications::page_high(surface, window),
        Some(ScreenName::Help) => return help::page_high(surface, window),
        Some(ScreenName::Search) => return super::search::page_high(surface, window),
        _ => {}
    }
    if my_streams_waiting(surface) {
        return window.high;
    }
    let wide = window.wide;
    let sections = drawn(surface);
    let head = head_high(surface);
    let mut high = page_top(&sections) + head;
    for section in sections {
        if section.kind.drawn_as() == SectionKind::Hero {
            high += sizes::hero_top(wide) + hero_high(window, head) + sizes::hero_foot(wide);
        } else if section.kind.drawn_as() == SectionKind::Notice {
            high += notice_pitch(wide);
        } else if ROWS.contains(&section.kind.drawn_as()) {
            let ranked = section.kind.drawn_as() == SectionKind::Ranked;
            let extra = if row_has_progress(section) {
                CONTINUE_BAR_EXTRA
            } else {
                0.0
            };
            high += sizes::row_pitch_of(wide, ranked) + extra;
        }
    }
    high
}

/// Where a page's first section starts: under the bar for a billboard, which carries its own gap,
/// and one row's gap further down for a page that opens on rows.
fn page_top(sections: &[&Section]) -> f64 {
    match sections.first() {
        Some(first) if first.kind.drawn_as() != SectionKind::Hero => {
            sizes::BAR_HIGH + sizes::ROW_GAP
        }
        _ => sizes::BAR_HIGH,
    }
}

/// Cache key for the laid-out browse page behind an open title pop-up so opening, scrolling,
/// replacing, or closing the pop-up never re-runs row layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BehindKey {
    rev: u64,
    wide: u64,
    high: u64,
    scale: u64,
    down: u64,
    rtl: bool,
    lang: String,
    peek_active: bool,
}

#[derive(Clone, Debug)]
pub(super) struct CachedBehind {
    key: BehindKey,
    parts: Vec<Part>,
    spots: Vec<Spot>,
}

/// Draw the page (reusing the cached layout when nothing behind a title pop-up changed), and draw
/// any open title pop-up over it.
pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let key = BehindKey {
        rev: surface.behind_rev.get(),
        wide: scene.window.wide.to_bits(),
        high: scene.window.high.to_bits(),
        scale: scene.window.scale.to_bits(),
        down: surface.down.to_bits(),
        rtl: surface.rtl,
        lang: surface.lang.clone(),
        peek_active: surface.peek.title().is_some(),
    };
    let want_cached = surface.title_page_open() || surface.just_closed_title.replace(false);
    let reused = if want_cached {
        let cache = surface.behind_cache.borrow();
        if let Some(cached) = cache.as_ref().filter(|c| c.key == key) {
            scene.parts.extend(cached.parts.iter().cloned());
            scene.spots.extend(cached.spots.iter().cloned());
            true
        } else {
            false
        }
    } else {
        false
    };
    if !reused {
        let from_parts = scene.parts.len();
        let from_spots = scene.spots.len();
        page(surface, scene);
        surface.browse_layouts.set(surface.browse_layouts.get() + 1);
        // Only cache clean page layouts (without transient hover-card overlays, which have their
        // own `scene.overs`).
        if !key.peek_active && scene.overs.is_empty() {
            *surface.behind_cache.borrow_mut() = Some(CachedBehind {
                key,
                parts: scene.parts[from_parts..].to_vec(),
                spots: scene.spots[from_spots..].to_vec(),
            });
        }
    }
    if let Some(detail) = &surface.detail
        && surface.title_page_open()
    {
        title::draw(surface, scene, detail);
    }
}

/// The page, every section of it.
fn page(surface: &Surface, scene: &mut Scene) {
    if surface.downloads_open {
        downloads::draw(surface, scene);
        bar(surface, scene);
        return;
    }
    let screen_name = surface.page_behind().and_then(|r| r.screen);
    if screen_name == Some(ScreenName::Settings) {
        settings::draw(surface, scene);
        bar(surface, scene);
        settings::draw_over(surface, scene);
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
    if screen_name == Some(ScreenName::Search) {
        super::search::draw(surface, scene);
        bar(surface, scene);
        super::peek::draw(surface, scene);
        return;
    }
    let waiting_for_mine = my_streams_waiting(surface);
    let sections = if waiting_for_mine {
        Vec::new()
    } else {
        drawn(surface)
    };
    if !waiting_for_mine && my_streams(surface).is_some() && sections.is_empty() {
        let wide = sizes::content(scene.window.wide).min(437.0);
        let words = surface.text("mine.empty");
        let height = 20.0 * lines(&words, 16.0, wide, f64::from(u16::MAX));
        scene.add(
            Part::words(
                Rect::new((scene.window.wide - wide) / 2.0, 96.0, wide, height),
                Ink::Text,
                words,
                16.0,
                400,
            )
            .leading(20.0)
            .middle(),
        );
    } else if surface.screen.is_some() && !waiting_for_mine && sections.is_empty() {
        let wide = sizes::content(scene.window.wide).min(437.0);
        let words = surface.text("error.page_refused");
        let height = 20.0 * lines(&words, 16.0, wide, f64::from(u16::MAX));
        scene.add(
            Part::words(
                Rect::new((scene.window.wide - wide) / 2.0, 208.0, wide, height),
                Ink::Muted,
                words,
                16.0,
                400,
            )
            .leading(20.0)
            .middle(),
        );
        let btn_label = surface.text("problem.retry");
        let btn_w = (wide_of(&btn_label, 15.0, 500) + 40.0).max(180.0);
        let btn = Rect::new(
            (scene.window.wide - btn_w) / 2.0,
            208.0 + height + 16.0,
            btn_w,
            42.0,
        );
        scene.add(
            Part::plate(btn, Ink::Raised, Corner::Button)
                .touched(Touch::Does(Ask::Go(surface.place().0)))
                .saying(btn_label.clone()),
        );
        scene.add(
            Part::words(
                Rect::new(btn.x + 12.0, btn.y + 11.0, btn.wide - 24.0, 20.0),
                Ink::Text,
                btn_label,
                15.0,
                500,
            )
            .middle(),
        );
    }
    let mut y = page_top(&sections) + head_high(surface) - surface.down;
    for section in sections {
        let kind = section.kind.drawn_as();
        if kind == SectionKind::Hero {
            y += hero(surface, scene, section, y);
        } else if kind == SectionKind::Notice {
            y += notice_card(surface, scene, section, y);
        } else if ROWS.contains(&kind) {
            y += row(surface, scene, section, y);
        }
    }
    if surface.screen.is_none() || waiting_for_mine {
        waiting(surface, scene);
    }
    let pill = head(surface, scene);
    bar(surface, scene);
    super::peek::draw(surface, scene);
    if let Some(pill) = pill {
        genre_list(surface, scene, pill);
    }
}

/// What a page draws while it is waiting: the shape of the page that is coming, in plates with
/// nothing in them, on the same grid the real rows arrive on.
pub(super) fn waiting(surface: &Surface, scene: &mut Scene) {
    let wide = scene.window.wide;
    let margin = sizes::margin(wide);
    let mut y = if my_streams_waiting(surface) {
        sizes::BAR_HIGH + sizes::ROW_GAP
    } else {
        let card_wide = sizes::hero(wide).0;
        let card_high = hero_high(scene.window, 0.0);
        let top = sizes::BAR_HIGH + sizes::hero_top(wide);
        scene.add(Part::plate(
            Rect::new(margin, top, card_wide, card_high),
            Ink::Surface,
            Corner::Panel,
        ));
        top + card_high + sizes::hero_foot(wide)
    };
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
    use crate::surfaces::reading::{flat, source};
    use contract::core_msg::{Action, Target};
    use contract::screen::{Nav, Screen, ScreenName};
    use std::time::{Duration, Instant};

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
            assert_eq!(weight("Home"), 600, "at {wide}");
            assert_eq!(weight("Films"), 500, "at {wide}");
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

    /// The reference's own figures at 1920: the hero fills the content box at its measured height.
    /// A window too short for that keeps the top of the first row in view instead.
    #[test]
    fn at_1920_the_hero_is_its_measured_size_wherever_it_fits() {
        let surface = browsing();
        let window = Window::new(1920.0, 1080.0);
        let scene = surface.draw(window);
        let hero = scene
            .parts
            .iter()
            .find(|part| (part.rect.wide - 1800.0).abs() < 0.01)
            .expect("the hero card");
        assert!((hero.rect.high - 825.7).abs() < 1.0, "{:?}", hero.rect);
        assert!(hero.rect.x == 60.0, "the hero starts on the page margin");
        let short = Window::new(1920.0, 899.0);
        let row = sizes::BAR_HIGH + 12.0 + super::hero_high(short, 0.0) + 32.0;
        let art = row + 30.5 + sizes::TITLE_GAP + sizes::SCROLLER_INSET;
        assert!((short.high - art - sizes::ROW_PEEK).abs() < 0.01);
    }

    /// A wheel moves the page under the bar, and never past the ends of it.
    #[test]
    fn the_page_scrolls_under_a_bar_that_stays() {
        let mut surface = browsing();
        let window = Window::new(1920.0, 899.0);
        let before = surface.draw(window);
        surface.wheel(window, 200.0);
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
            (title_at(&before) - title_at(&after) - 200.0).abs() < 0.01,
            "the page did not move by what the wheel said"
        );
        let bar = |scene: &super::super::scene::Scene| -> Vec<super::Rect> {
            scene
                .parts
                .iter()
                .filter(|part| matches!(part.mark, Mark::Glass | Mark::Lockup))
                .map(|part| part.rect)
                .collect()
        };
        assert!(bar(&before).len() > 2);
        assert_eq!(bar(&before), bar(&after), "the bar moved with the page");
        // And it stops at the ends.
        surface.wheel(window, -10_000.0);
        assert!((title_at(&surface.draw(window)) - title_at(&before)).abs() < 0.01);
        surface.wheel(window, 1_000_000.0);
        let far = surface.draw(window);
        assert!(title_at(&far) > -super::page_high(&surface, window));
    }

    /// The bar is the Mac's: one capsule of glass in the middle of the window with every place to go
    /// inside it, and a page that goes on underneath once it is scrolled.
    #[test]
    fn the_places_to_go_are_one_capsule_in_the_middle() {
        for (wide, high) in WINDOWS.into_iter().filter(|(wide, _)| *wide >= 960.0) {
            let scene = browsing().draw(Window::new(wide, high));
            let capsule = scene
                .parts
                .iter()
                .filter(|part| part.mark == Mark::Glass)
                .map(|part| part.rect)
                .max_by(|a, b| a.wide.total_cmp(&b.wide))
                .expect("a capsule");
            assert!(
                (capsule.x + capsule.wide / 2.0 - wide / 2.0).abs() < 0.01,
                "at {wide}"
            );
            assert!((capsule.y + capsule.high / 2.0 - sizes::BAR_HIGH / 2.0).abs() < 0.01);
            for word in ["Home", "Films"] {
                let at = scene
                    .parts
                    .iter()
                    .find(|part| part.text() == Some(word))
                    .expect("a place to go")
                    .rect;
                assert!(
                    at.x > capsule.x && at.right() < capsule.right(),
                    "{word} at {wide}"
                );
            }
        }
    }

    #[test]
    fn genre_pages_do_not_squeeze_the_capsule_tabs() {
        let mut surface = browsing();
        for n in 0..30 {
            surface.nav.push(contract::screen::NavItem {
                id: format!("film.g{n}"),
                label: format!("Genre {n}"),
                screen: ScreenName::Genre,
                genre: Some(format!("film.g{n}")),
            });
        }
        let scene = surface.draw(Window::new(1440.0, 900.0));
        assert!(
            scene
                .parts
                .iter()
                .all(|part| part.text() != Some("Genre 0")),
            "genre items must not appear inside the top-bar capsule"
        );
        let home = scene
            .parts
            .iter()
            .find(|part| part.text() == Some("Home"))
            .expect("Home tab");
        assert!(
            home.rect.wide >= 60.0,
            "Home tab must not be squeezed: got {}",
            home.rect.wide
        );
    }

    /// Films carries its name and the list of its own genres, and a page of one genre its name.
    #[test]
    fn films_lists_its_genres_and_every_one_of_them_can_be_reached() {
        let window = Window::new(1440.0, 900.0);
        let mut surface = Surface::new();
        for (screen, id, label) in [
            (ScreenName::Films, None, "Films".to_owned()),
            (
                ScreenName::Genre,
                Some("series.action".to_owned()),
                "Series only".to_owned(),
            ),
        ]
        .into_iter()
        .chain((0..20).map(|n| {
            (
                ScreenName::Genre,
                Some(format!("film.g{n}")),
                format!("Genre {n}"),
            )
        })) {
            surface.nav.push(contract::screen::NavItem {
                id: id.clone().unwrap_or_else(|| "films".to_owned()),
                label,
                screen,
                genre: id,
            });
        }
        let go = |surface: &mut Surface, name: &str, genre: Option<&str>| {
            route(surface, Target::Screen);
            let at = surface.route.as_mut().expect("a route");
            at.screen = Some(if genre.is_some() {
                ScreenName::Genre
            } else {
                ScreenName::Films
            });
            at.genre = genre.map(str::to_owned);
            surface.screen = serde_json::from_str(&a_page().replacen(
                r#""name":"home""#,
                &format!(r#""name":"{name}""#),
                1,
            ))
            .ok();
            assert!(surface.screen.is_some());
        };
        go(&mut surface, "films", None);
        assert!((super::head_high(&surface) - sizes::HEAD_HIGH).abs() < f64::EPSILON);
        assert!(!surface.draw(window).says("Genre 0"));
        let word = surface.text("title.genres");
        surface.press(window, &word);
        let seen = |surface: &Surface| -> Vec<String> {
            surface
                .draw(window)
                .words()
                .into_iter()
                .filter(|word| word.starts_with("Genre "))
                .map(str::to_owned)
                .collect()
        };
        let first = seen(&surface);
        assert!(first.contains(&"Genre 0".to_owned()) && !first.contains(&"Genre 19".to_owned()));
        assert!(!surface.draw(window).says("Series only"));
        let down = surface.down;
        surface.wheel(window, 5_000.0);
        assert!(seen(&surface).contains(&"Genre 19".to_owned()));
        assert!((surface.down - down).abs() < f64::EPSILON, "the page stays");
        let asked = surface.press(window, "Genre 19");
        assert_eq!(
            asked,
            [Ask::Go(contract::address::of_screen(
                ScreenName::Genre,
                Some("film.g19")
            ))]
        );
        go(&mut surface, "genre", Some("film.g19"));
        let scene = surface.draw(window);
        assert!(scene.says("Genre 19") && !scene.says(&word));
        assert!(scene.outside().is_empty());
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
        assert_eq!(
            page(&surface),
            first,
            "paging must move from the current tiles"
        );
        let started = Instant::now();
        surface.tick(started + Duration::from_millis(375));
        let moving = surface.draw(window);
        assert!(
            moving.parts.iter().any(|part| {
                part.touch.is_some()
                    && part.says.starts_with("New ")
                    && part.rect.x > tile.x
                    && part.rect.x < tile.x + sizes::pitch(window.wide)
            }),
            "the rail should pass through fractional tile positions"
        );
        surface.tick(started + Duration::from_millis(750));
        let second = page(&surface);
        assert_eq!(first.len(), 7, "seven across at 1920: {first:?}");
        assert_eq!(first.first().map(String::as_str), Some("New 1"));
        assert_eq!(
            second.first().map(String::as_str),
            Some("New 8"),
            "a page of seven tiles did not start at the eighth: {second:?}"
        );
    }

    #[test]
    fn rtl_row_arrows_respect_reduce_motion_and_stop_at_the_last_full_page() {
        let mut surface = browsing();
        surface.rtl = true;
        surface.set_reduce_motion(true);
        let window = Window::new(1920.0, 899.0);
        let row_top = surface
            .draw(window)
            .parts
            .iter()
            .find(|part| part.says == "New 1")
            .unwrap()
            .rect
            .y;
        let press = |surface: &mut Surface, label: &str, left: bool| {
            let arrow = surface
                .draw(window)
                .parts
                .iter()
                .find(|part| part.says == english()[label] && (part.rect.y - row_top).abs() < 20.0)
                .unwrap()
                .rect;
            assert_eq!(arrow.x < window.wide / 2.0, left);
            assert!(
                surface
                    .click(window, arrow.x + 1.0, arrow.y + 1.0)
                    .is_empty()
            );
        };
        press(&mut surface, "common.next", true);
        press(&mut surface, "common.next", true);
        assert!(!surface.paged["new"].moving());
        assert_eq!(surface.paged["new"].offset, 13.0);
        press(&mut surface, "common.back", false);
        assert_eq!(surface.paged["new"].offset, 6.0);
    }

    /// A press on a tile opens the page of the title the server named, as it does on the web and the Mac.
    #[test]
    fn a_press_on_a_tile_opens_that_title() {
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
            vec![Ask::Go(format!("{}movie-11", contract::address::TITLE))]
        );
    }

    #[test]
    fn my_streams_identifies_an_empty_answer_without_showing_previous_rows() {
        let mut surface = browsing();
        let window = Window::new(1440.0, 900.0);
        route(&mut surface, Target::Screen);
        surface.route.as_mut().unwrap().screen = Some(ScreenName::Mine);
        let waiting = surface.draw(window);
        assert!(!waiting.says("New Releases"));
        assert!(!waiting.says(&english()["mine.empty"]));

        let mut empty = Turn::default();
        empty.pages.push(contract::core_msg::ScreenBody {
            request: "page".into(),
            body: on_the_wire::<Screen>(r#"{"name":"mine","ttl_s":60,"sections":[]}"#).into(),
            stale: false,
        });
        surface.apply(&empty);
        assert!(surface.draw(window).says(&english()["mine.empty"]));
    }

    /// A page with nothing in it yet draws the shape of the page that is coming, and nothing of it
    /// is outside the window.
    #[test]
    fn continue_watching_reserves_bar_height_and_skips_zero_progress() {
        let mut surface = Surface::new();
        route(&mut surface, Target::Home);
        let body = r#"{"name":"home","ttl_s":60,"sections":[
            {"id":"keep","kind":"continue","title":"Continue Watching","tiles":[
                {"title":"movie:1","name":"Watched","images":[],"percent":40},
                {"title":"movie:2","name":"Unstarted","images":[],"percent":0}
            ]},
            {"id":"after","kind":"row","title":"Next Row","tiles":[
                {"title":"movie:3","name":"Other","images":[]}
            ]}
        ]}"#;
        let mut turn = Turn::default();
        turn.pages.push(contract::core_msg::ScreenBody {
            request: "page".into(),
            body: on_the_wire::<Screen>(body).into(),
            stale: false,
        });
        surface.apply(&turn);
        let window = Window::new(1440.0, 900.0);
        let scene = surface.draw(window);
        let first_y = scene
            .parts
            .iter()
            .find(|p| p.text() == Some("Continue Watching"))
            .unwrap()
            .rect
            .y;
        let second_y = scene
            .parts
            .iter()
            .find(|p| p.text() == Some("Next Row"))
            .unwrap()
            .rect
            .y;
        let expected = sizes::row_pitch_of(window.wide, false) + super::CONTINUE_BAR_EXTRA;
        assert!(
            ((second_y - first_y) - expected).abs() < 0.01,
            "row pitch should include 11 px bar allowance: got {} want {}",
            second_y - first_y,
            expected
        );
        let bars: Vec<_> = scene
            .parts
            .iter()
            .filter(|p| p.says.contains('%'))
            .collect();
        assert_eq!(bars.len(), 1, "only non-zero percent tiles draw a bar");
    }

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
            "downloads.title",
            "error.page_refused",
            "list.add",
            "list.added",
            "menu.help",
            "menu.settings",
            "menu.sign_out",
            "menu.switch",
            "mine.empty",
            "nav.home",
            "nav.search",
            "notifications.title",
            "player.open_download",
            "problem.retry",
            "profiles.manage",
            "say.close",
            "say.more_options",
            "say.profile_locked",
            "say.watched_percent",
            "settings.transfer",
            "title.episodes_more",
            "title.kind.film",
            "title.kind.series",
            "title.length.hours",
            "title.length.minutes",
            "title.resume",
            "title.season.many",
            "title.season.number",
            "title.season.one",
        ] {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    /// Where accounts are off a visitor browses signed out. The bar offers neither a sign in nor a
    /// gear of its own: Settings and Help are behind the picture, as they are for everybody else.
    #[test]
    fn a_visitor_s_bar_keeps_settings_in_the_menu_and_asks_nobody_to_sign_in() {
        let mut surface = browsing();
        surface.hello = Some(crate::surfaces::door::tests::hello(4));
        assert!(!surface.signed_in());
        let asks = |surface: &Surface, ask: &str| {
            let scene = surface.draw(Window::new(1440.0, 900.0));
            scene.parts.iter().any(
                |part| matches!(&part.touch, Some(super::Touch::Does(Ask::Go(to))) if to == ask),
            )
        };
        let (settings, sign_in) = (contract::address::SETTINGS, contract::address::SIGN_IN);
        assert!(!asks(&surface, settings) && !asks(&surface, sign_in));
        surface.profile_menu_open = true;
        assert!(asks(&surface, settings) && asks(&surface, contract::address::HELP));
        assert!(!asks(&surface, sign_in) && !asks(&surface, contract::address::PROFILES));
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
    fn navigating_to_games_fetches_and_renders_games_screen() {
        let mut surface = browsing();
        let mut nav_turn = Turn::default();
        nav_turn.views.push(contract::core_msg::View {
            route: Some(contract::core_msg::RouteTarget {
                target: Target::Screen,
                screen: Some(ScreenName::Games),
                genre: None,
                title: None,
                episode: None,
                code: None,
                next: None,
            }),
            ..contract::core_msg::View::default()
        });
        let asks = surface.apply(&nav_turn);
        assert!(
            asks.iter()
                .any(|a| matches!(a, Ask::Read { path, .. } if path == "/v1/screens/games")),
            "expected /v1/screens/games fetch, got {asks:?}"
        );
        // Stale Home rows must not bleed onto Games while the request is in flight.
        let loading_scene = surface.draw(Window::new(1440.0, 900.0));
        assert!(!loading_scene.says("New Releases"));

        let req_id = asks
            .into_iter()
            .find_map(|a| match a {
                Ask::Read { id, path } if path == "/v1/screens/games" => Some(id),
                _ => None,
            })
            .expect("games read id");
        let paddle = format!("{}/paddle", contract::address::GAMES);
        let mut reply_turn = Turn::default();
        reply_turn.replies.push(crate::host::Reply {
            request: req_id,
            status: 200,
            elapsed_ms: 0,
            body: on_the_wire::<Screen>(&format!(
                r#"{{
                    "name":"games",
                    "ttl_s":30,
                    "sections":[
                        {{"id":"game.paddle","kind":"notice","notice":{{"label":"games.paddle","text":"Paddle","action_label":"Play","action_address":"{paddle}"}}}}
                    ]
                }}"#,
            )),
        });
        surface.apply(&reply_turn);
        let loaded = surface.draw(Window::new(1440.0, 900.0));
        assert!(loaded.says("Paddle"));
        assert!(loaded.says("Play"));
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

    fn answered(surface: &mut Surface, request: &str, body: Vec<u8>) -> Vec<Ask> {
        let mut turn = Turn::default();
        turn.replies.push(crate::host::Reply {
            request: request.to_owned(),
            status: 200,
            elapsed_ms: 5,
            body,
        });
        surface.apply(&turn)
    }

    const FACTS: &str = r#"{"title":"TITLE","name":"Opening 1","year":2031,
        "overview":"A lamp keeper answers a call nobody sent.",
        "age":{"label":"PG-13","tone":"orange"},"in_list":false}"#;

    fn facts(title: &str) -> Vec<u8> {
        on_the_wire::<contract::screen::TitleDetail>(&FACTS.replace("TITLE", title))
    }

    /// The hero's own request, and the title it is about.
    fn hero_request(asks: &[Ask]) -> Option<(String, String)> {
        asks.iter().find_map(|ask| match ask {
            Ask::Read { id, path } if id.starts_with(super::super::FACTS_PREFIX) => {
                Some((id.clone(), path.clone()))
            }
            _ => None,
        })
    }

    /// The hero's light is behind everything, starts at the window's top edge, stops above the
    /// card's foot, and is the hero's own picture.
    #[test]
    fn the_hero_lights_the_page_with_its_own_picture() {
        for (wide, high) in WINDOWS {
            let scene = browsing().draw(Window::new(wide, high));
            let glows: Vec<_> = scene
                .parts
                .iter()
                .enumerate()
                .filter_map(|(at, part)| match &part.mark {
                    Mark::Glow { url } => Some((at, part.rect, url.clone())),
                    _ => None,
                })
                .collect();
            let [(at, lit, url)] = glows.as_slice() else {
                panic!("{} lights at {wide}", glows.len());
            };
            let card = scene
                .parts
                .iter()
                .enumerate()
                .find(
                    |(_, part)| matches!(&part.mark, Mark::Picture { url: drawn } if drawn == url),
                )
                .expect("the hero's picture");
            assert!(*at < card.0, "the light is over the picture at {wide}");
            assert!((lit.x, lit.y, lit.wide) == (0.0, 0.0, wide), "{lit:?}");
            assert!(lit.bottom() > card.1.rect.y && lit.bottom() < card.1.rect.bottom());
        }
    }

    /// The hero keeps the reference's ratio at a laptop's size, and the row under it shows its
    /// title and the top of its tiles without a scroll.
    #[test]
    fn at_1280_the_hero_keeps_its_ratio_and_the_first_row_announces_itself() {
        let window = Window::new(1280.0, 800.0);
        let high = super::hero_high(window, 0.0);
        let ratio = sizes::hero(1280.0).0 / high;
        assert!((2.1..=2.25).contains(&ratio), "the hero is {ratio:.2} to 1");
        let row = sizes::BAR_HIGH + sizes::hero_top(1280.0) + high + sizes::hero_foot(1280.0);
        let tiles = row + sizes::row_title(1280.0).1 + sizes::TITLE_GAP;
        assert!(tiles + 48.0 < window.high, "no tile of the first row shows");
    }

    /// The synopsis, the year and the ticket arrive once, for the title that asked, and an answer
    /// for another title or for the viewer who was here before is not drawn.
    #[test]
    fn the_hero_draws_the_facts_of_its_own_title_and_nobody_else_s() {
        let window = Window::new(1280.0, 800.0);
        let story = "A lamp keeper answers a call nobody sent.";
        let mut surface = Surface::new();
        route(&mut surface, Target::Home);
        let mut turn = Turn::default();
        turn.pages.push(contract::core_msg::ScreenBody {
            request: "page".to_owned(),
            body: on_the_wire::<Screen>(&a_page()).into(),
            stale: false,
        });
        let (id, path) = hero_request(&surface.apply(&turn)).expect("the hero asks for its facts");
        let title = id.splitn(3, ':').nth(2).expect("a title").to_owned();
        assert_eq!(path, format!("/v1/titles/{}", title.replace(':', "/")));
        assert!(
            hero_request(&surface.apply(&Turn::default())).is_none(),
            "the same facts were asked for twice"
        );

        answered(&mut surface, &id, facts("movie:999"));
        assert!(!surface.draw(window).says(story), "another title's facts");
        let stale = id.replacen(":0:", ":7:", 1);
        assert_ne!(stale, id);
        answered(&mut surface, &stale, facts(&title));
        assert!(!surface.draw(window).says(story), "another viewer's facts");

        answered(&mut surface, &id, facts(&title));
        let scene = surface.draw(window);
        assert!(scene.says(story));
        assert!(scene.says("PG-13"), "the ticket is not on the hero");
        let tickets = scene.parts.iter().filter(|part| part.age().is_some());
        assert_eq!(tickets.count(), 1, "the hero wears its ticket once");
        assert!(scene.outside().is_empty());
    }

    /// A long season is reached by the wheel and by the keyboard, the rows behind stay where they
    /// are, a shorter season cannot leave the page scrolled past its end, and a press on the page
    /// itself does not close it.
    #[test]
    fn the_title_page_scrolls_by_itself_and_a_press_on_it_does_not_close_it() {
        let window = Window::new(1280.0, 800.0);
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
        surface.apply(&turn);
        answered(
            &mut surface,
            "surface.detail:tv:101",
            on_the_wire::<contract::screen::TitleDetail>(
                r#"{"title":"tv:101","name":"Midnight Meridian","overview":"A signal.",
                "seasons":[{"number":1,"episode_count":20},{"number":2,"episode_count":1}],
                "in_list":true}"#,
            ),
        );
        let season = |number: u32, count: u32| {
            let episodes: Vec<String> = (1..=count)
                .map(|n| format!(r#"{{"number":{n},"name":"Part {number}-{n}"}}"#))
                .collect();
            on_the_wire::<contract::screen::Season>(&format!(
                r#"{{"number":{number},"episodes":[{}]}}"#,
                episodes.join(",")
            ))
        };
        answered(&mut surface, "surface.season:tv:101:1", season(1, 20));
        let last = |surface: &Surface| {
            let scene = surface.draw(window);
            let part = (scene.parts.iter()).find(|part| part.text() == Some("Part 1-20"));
            part.expect("the last episode is laid out").rect
        };
        assert!(last(&surface).y > window.high);

        surface.wheel(window, 300.0);
        assert!((surface.detail_down - 300.0).abs() < 0.01);
        assert!(surface.down.abs() < 0.01, "the rows behind moved");
        surface.key("End");
        assert!(last(&surface).bottom() < window.high, "End stops short");
        surface.key("PageUp");
        let up = surface.detail_down;
        surface.key("ArrowDown");
        assert!(surface.detail_down > up);

        // Beside the synopsis, where there is nothing to press.
        surface.key("Home");
        assert_eq!(surface.click(window, 1030.0, 610.0), Vec::new());

        surface.key("End");
        let second = surface
            .filled("title.season.number", "n", "2")
            .expect("label");
        let first = surface
            .filled("title.season.number", "n", "1")
            .expect("label");
        surface.key("Home");
        surface.press(window, &first);
        surface.press(window, &second);
        surface.key("End");
        answered(&mut surface, "surface.season:tv:101:2", season(2, 1));
        surface.wheel(window, 0.0);
        let travel = crate::surfaces::title::travel(&surface, window);
        assert!(
            surface.detail_down <= travel + 0.01,
            "scrolled past the end"
        );
        assert!(surface.draw(window).says("Part 2-1"));
    }

    #[test]
    fn a_length_is_hours_and_minutes_once_there_is_an_hour() {
        let surface = Surface::new();
        assert_eq!(super::length(&surface, 47), "47m");
        assert_eq!(super::length(&surface, 112), "1h 52m");
    }

    /// A place in a Top 10 row is drawn from one set of numbers by the web, the Mac and this window:
    /// a digit as tall as its poster, and two digits smaller and never squeezed.
    #[test]
    fn the_web_and_the_mac_draw_the_same_place_in_a_top_ten() {
        let css = flat(&source("apps/web/style.css"));
        let mac = flat(&source("apps/apple/Sources/SurfacesMac/MacBrowse.swift"));
        let hundred = |n: f64| {
            let n = (n * 1000.0).round() / 10.0;
            format!("{n}px")
        };
        for (rank, case) in [(1, "case 1"), (9, "case ..<10"), (10, "default")] {
            let (size, foot, start) = sizes::rank_place(rank);
            for says in [
                format!("font-size: {}", hundred(size)),
                format!("translate(var(--at), {})", hundred(foot)),
            ] {
                assert!(css.contains(&says), "{says}");
            }
            let says = format!("{case}: ({size}, {foot}, {start})");
            assert!(mac.contains(&says), "{says}");
        }
        assert!(css.contains(&format!(
            "stroke-width: {}; paint-order: stroke",
            hundred(sizes::RANK_LINE * 2.0)
        )));
        let painter = source("apps/desktop/src/main.rs");
        assert!(painter.contains("ctx.setFillColor(ground.cgColor)"));
        assert!(css.contains("fill: var(--background); stroke-width:"));
        // How loud each place is, and where its line is gone.
        let web = flat(&source("apps/web/src/surfaces/browse.rs"));
        for rank in 1..=5 {
            let last = rank == 5;
            let ink = sizes::rank_ink(rank);
            let (theirs, ours) = if last {
                (format!("_ => {ink}"), format!("default: {ink}"))
            } else {
                (format!("{rank} => {ink}"), format!("case {rank}: {ink}"))
            };
            assert!(web.contains(&theirs), "{theirs}");
            assert!(mac.contains(&ours), "{ours}");
        }
        for rank in [9, 10] {
            let (from, to) = sizes::rank_fade(rank);
            let says = format!("({:.1}, {:.1})", from * 100.0, to * 100.0);
            assert!(web.contains(&says), "{says}");
            assert!(mac.contains(&format!("({from}, {to})")), "{from} {to}");
        }
        assert!(css.contains("aspect-ratio: 250.2 / 178.8"));
        assert!((sizes::RANKED_HIGH / 2.0 - 178.8 / 250.2).abs() < 1e-9);

        // The digit and the line round it are as tall as the poster, to a hundredth of its width.
        let (size, foot, _) = sizes::rank_place(8);
        let (over, under) = (0.737 * size, 0.01 * size);
        assert!((foot - over - sizes::RANK_LINE).abs() < 0.01);
        assert!((foot + under + sizes::RANK_LINE - sizes::RANKED_HIGH).abs() < 0.01);
    }

    /// The pointer rests on a tile and its card comes; what is said on it shows at once; it goes when
    /// the pointer leaves it, on a wheel, on Escape and when the page changes.
    #[test]
    fn a_card_comes_up_under_a_pointer_that_rests_and_goes_when_it_leaves() {
        let window = Window::new(1440.0, 900.0);
        let mut surface = browsing();
        let spot = surface.draw(window).spots[1].clone();
        let middle = (
            spot.rect.x + spot.rect.wide / 2.0,
            spot.rect.y + spot.rect.high / 2.0,
        );
        let up = |surface: &Surface, key: &str| {
            let scene = surface.draw(window);
            scene.overs.iter().any(|over| over.key.starts_with(key))
        };
        let open = |surface: &mut Surface| {
            surface.point(window, None);
            surface.point(window, Some(middle));
            assert!(!up(surface, "card"), "it waits for the pointer to rest");
            surface.tick(Instant::now() + Duration::from_millis(390));
            assert!(!up(surface, "card"));
            surface.tick(Instant::now() + Duration::from_millis(401))
        };
        let asks = open(&mut surface);
        assert!(up(&surface, "card"));
        assert!(!asks.is_empty(), "the card asks for its title's facts");
        // Over the card nothing changes, and a wheel, Escape or leaving takes it down.
        surface.point(window, Some((middle.0 + 4.0, middle.1)));
        assert!(up(&surface, "card"));
        surface.wheel(window, 4.0);
        assert!(!up(&surface, "card"));
        surface.wheel(window, -4.0);
        open(&mut surface);
        surface.key("Escape");
        assert!(!up(&surface, "card"));
        open(&mut surface);
        surface.point(window, Some((2.0, 898.0)));
        assert!(!up(&surface, "card"));

        // What a viewer thinks: three over the one disc, which then wears what was said.
        let title = spot.tile.title;
        let detail = format!(
            r#"{{"title":"{title}","name":"New 1","images":[],"seasons":[],"in_list":false,"reminder_set":false,"genres":[],"more_like_this":[],"playable":true}}"#
        );
        let detail = serde_json::from_str::<contract::screen::TitleDetail>(&detail)
            .expect("the facts of a title");
        surface.facts.insert(title, detail);
        open(&mut surface);
        let disc = surface
            .draw(window)
            .thumb
            .expect("the thumb is on the card");
        let on_it = (disc.x + 20.0, disc.y + 20.0);
        surface.point(window, Some(on_it));
        surface.tick(Instant::now() + Duration::from_millis(301));
        assert!(up(&surface, "rate"));
        // The way between the disc and the three keeps them up.
        surface.point(window, Some((on_it.0, disc.y - 4.0)));
        assert!(up(&surface, "rate"));
        let like = (on_it.0, disc.y - 30.0);
        surface.point(window, Some(like));
        assert!(up(&surface, "tip"), "a disc says what it does");
        let asks = surface.click(window, like.0, like.1);
        assert!(!asks.is_empty());
        assert_eq!(surface.facts[&title].rating, Some(contract::Rating::Up));
        assert!(up(&surface, "card") && up(&surface, "rate"));
        surface.key("Escape");
        assert!(up(&surface, "card") && !up(&surface, "rate"));
        // A card is for a pointer in a wide window.
        surface.shut_peek();
        let narrow = Window::new(900.0, 900.0);
        let spot = surface.draw(narrow).spots[0].clone();
        surface.point(narrow, Some((spot.rect.x + 9.0, spot.rect.y + 9.0)));
        surface.tick(Instant::now() + Duration::from_secs(1));
        assert!(surface.draw(narrow).overs.is_empty());
    }

    #[test]
    fn the_bell_unread_count_uses_the_accent_color() {
        use super::super::scene::Ink;
        use contract::account::Profile;
        use contract::core_msg::{SessionState, SessionView};

        let mut surface = browsing();
        surface.session = Some(SessionView {
            state: SessionState::SignedIn,
            user_id: None,
            email: Some("viewer@streams.test".into()),
            expires_at_ms: None,
            profile: Some("p1".into()),
            scope: None,
            ended: None,
        });
        surface.profiles = vec![Profile {
            id: "p1".into(),
            name: "Nora".into(),
            avatar: None,
            kids: false,
            has_pin: false,
            main: true,
            language: None,
        }];
        surface.unread_notifications = 12;

        let scene = surface.draw(Window::new(1440.0, 900.0));
        let label_part = scene
            .parts
            .iter()
            .find(|p| matches!(&p.mark, Mark::Words { text, .. } if text == "9+"))
            .expect("bell badge 9+ should be drawn");
        assert_eq!(label_part.ink, Ink::AccentText);
        let plate_part = scene
            .parts
            .iter()
            .find(|p| {
                matches!(p.mark, Mark::Plate)
                    && (p.rect.x - label_part.rect.x).abs() < 0.01
                    && (p.rect.y - label_part.rect.y).abs() < 0.01
                    && (p.rect.wide - 17.0).abs() < 0.01
            })
            .expect("bell badge plate should be drawn behind 9+");
        assert_eq!(plate_part.ink, Ink::Accent);
    }

    #[test]
    fn poster_only_titles_fit_whole_in_wide_hero_and_tiles_while_backdrops_and_ranked_cover() {
        use contract::core_msg::{RouteTarget, View};
        use contract::screen::{Image, ImageRole, SectionKind, Tile};
        use contract::{TitleKey, TitleKind};

        let mut surface = Surface::new();
        let mut turn = Turn::default();
        turn.views.push(View {
            route: Some(RouteTarget {
                target: Target::Home,
                screen: Some(ScreenName::Home),
                genre: None,
                title: None,
                episode: None,
                next: None,
                code: None,
            }),
            ..View::default()
        });
        surface.apply(&turn);

        let poster_only = Image {
            role: ImageRole::Poster,
            url: "/img/poster-only.jpg".into(),
            width: None,
        };
        let backdrop = Image {
            role: ImageRole::Backdrop,
            url: "/img/wide.jpg".into(),
            width: None,
        };
        let make_tile = |id: u32, images: Vec<Image>| -> Tile {
            serde_json::from_value(serde_json::json!({
                "title": TitleKey::new(TitleKind::Movie, id).expect("title"),
                "name": format!("Title {id}"),
                "images": images,
            }))
            .expect("tile")
        };

        let screen: Screen = serde_json::from_value(serde_json::json!({
            "name": ScreenName::Home,
            "sections": [
                {
                    "id": "hero",
                    "kind": SectionKind::Hero,
                    "tiles": [make_tile(1, vec![poster_only.clone()])],
                },
                {
                    "id": "row",
                    "kind": SectionKind::Row,
                    "title": "Row",
                    "tiles": [
                        make_tile(2, vec![poster_only.clone()]),
                        make_tile(3, vec![backdrop.clone(), poster_only.clone()]),
                    ],
                },
                {
                    "id": "top10",
                    "kind": SectionKind::Ranked,
                    "title": "Top 10",
                    "tiles": [make_tile(4, vec![poster_only])],
                },
            ],
            "ttl_s": 60,
            "refresh_on": [],
        }))
        .expect("screen");
        surface.turn_page(screen);

        let scene = surface.draw(Window::new(1440.0, 900.0));
        let pictures: Vec<(&str, bool)> = scene
            .parts
            .iter()
            .filter_map(|p| match &p.mark {
                Mark::Picture { url } => Some((url.as_str(), p.fit)),
                _ => None,
            })
            .collect();
        // Hero poster-only: fit == true; Row poster-only: fit == true; Row with backdrop: fit == false;
        // Ranked Top 10 poster (vertical box): fit == false.
        assert_eq!(
            pictures,
            vec![
                ("/img/poster-only.jpg", true),
                ("/img/poster-only.jpg", true),
                ("/img/wide.jpg", false),
                ("/img/poster-only.jpg", false),
            ]
        );
    }

    #[test]
    fn image_for_width_picks_narrowest_covering_target_else_widest_else_first() {
        use super::{TILE_ART, image_for_width, image_with_role};
        use contract::screen::{Image, ImageRole};

        let img = |role: ImageRole, url: &str, width: Option<u32>| Image {
            role,
            url: url.to_owned(),
            width,
        };
        let multi = vec![
            img(ImageRole::Backdrop, "/w1280/b.jpg", Some(1280)),
            img(ImageRole::Backdrop, "/w500/b.jpg", Some(500)),
            img(ImageRole::Backdrop, "/w780/b.jpg", Some(780)),
            img(ImageRole::Poster, "/w342/p.jpg", Some(342)),
        ];
        // Narrowest >= target_px regardless of list order
        assert_eq!(
            image_for_width(&multi, &TILE_ART, 263),
            Some((String::from("/w500/b.jpg"), ImageRole::Backdrop))
        );
        assert_eq!(
            image_for_width(&multi, &TILE_ART, 500),
            Some((String::from("/w500/b.jpg"), ImageRole::Backdrop))
        );
        assert_eq!(
            image_for_width(&multi, &TILE_ART, 525),
            Some((String::from("/w780/b.jpg"), ImageRole::Backdrop))
        );
        assert_eq!(
            image_for_width(&multi, &TILE_ART, 781),
            Some((String::from("/w1280/b.jpg"), ImageRole::Backdrop))
        );
        // None wide enough -> widest
        assert_eq!(
            image_for_width(&multi, &TILE_ART, 2560),
            Some((String::from("/w1280/b.jpg"), ImageRole::Backdrop))
        );
        // Large surfaces (`image_with_role`) always keep widest
        assert_eq!(
            image_with_role(&multi, &TILE_ART),
            Some((String::from("/w1280/b.jpg"), ImageRole::Backdrop))
        );
        // No widths -> first
        let no_width = vec![
            img(ImageRole::Backdrop, "/first.jpg", None),
            img(ImageRole::Backdrop, "/second.jpg", None),
        ];
        assert_eq!(
            image_for_width(&no_width, &TILE_ART, 300),
            Some((String::from("/first.jpg"), ImageRole::Backdrop))
        );
        // Scale factor changes drawn_px on 1440px tile (262.4pt): 1x -> 263 (500), 2x -> 525 (780)
        let tile_w = sizes::tile(1440.0);
        assert_eq!(
            Window::new(1440.0, 900.0).with_scale(1.0).drawn_px(tile_w),
            263
        );
        assert_eq!(
            Window::new(1440.0, 900.0).with_scale(2.0).drawn_px(tile_w),
            525
        );
    }

    #[test]
    fn wide_cards_draw_card_alone_else_logo_or_two_line_name_matching_web_sheet() {
        use super::{
            CARD_LOGO_MAX_HIGH_SHARE, CARD_LOGO_MAX_WIDE_SHARE, CARD_ROLES, CARD_TITLE_LINE_RATIO,
            CARD_TITLE_MAX, CARD_TITLE_MIN, CARD_TITLE_SHADE, CARD_TITLE_VW, CARD_TOLD_BADGE_PAD,
            CARD_TOLD_PAD_SHARE, WideCardOverlay, image_for_width, says_its_name,
            wide_card_overlay,
        };
        use crate::surfaces::scene::{Ink, Mark, Rect, Scene, ScrimDir};
        use contract::screen::{BadgeKind, ImageRole, SectionKind, Tile};

        // Step 1: tile with ImageRole::Card (500 & 780) + Backdrop + Logo draws Card alone.
        let tile_with_card = Tile {
            title: contract::TitleKey::parse("movie:9").unwrap(),
            name: String::from("Named Artwork"),
            images: vec![
                contract::screen::Image {
                    role: ImageRole::Backdrop,
                    url: String::from("https://img.example/w780/b9.jpg"),
                    width: Some(780),
                },
                contract::screen::Image {
                    role: ImageRole::Card,
                    url: String::from("https://img.example/w500/c9.jpg"),
                    width: Some(500),
                },
                contract::screen::Image {
                    role: ImageRole::Card,
                    url: String::from("https://img.example/w780/c9.jpg"),
                    width: Some(780),
                },
                contract::screen::Image {
                    role: ImageRole::Logo,
                    url: String::from("https://img.example/logo/9.png"),
                    width: Some(320),
                },
            ],
            tags: Vec::new(),
            badges: Vec::new(),
            percent: None,
            episode: None,
        };
        let tile_with_logo = Tile {
            title: contract::TitleKey::parse("movie:10").unwrap(),
            name: String::from("Harbor Signal"),
            images: vec![
                contract::screen::Image {
                    role: ImageRole::Backdrop,
                    url: String::from("https://img.example/w500/10.jpg"),
                    width: Some(500),
                },
                contract::screen::Image {
                    role: ImageRole::Logo,
                    url: String::from("https://img.example/logo/10.png"),
                    width: Some(320),
                },
            ],
            tags: Vec::new(),
            badges: vec![contract::screen::Badge {
                kind: BadgeKind::New,
                rank: None,
            }],
            percent: None,
            episode: None,
        };
        let tile_without_logo = Tile {
            title: contract::TitleKey::parse("movie:11").unwrap(),
            name: String::from(
                "A Very Long Cinema Title That Wraps Across Two Lines And Cuts Cleanly",
            ),
            images: vec![contract::screen::Image {
                role: ImageRole::Backdrop,
                url: String::from("https://img.example/w500/11.jpg"),
                width: Some(500),
            }],
            tags: Vec::new(),
            badges: Vec::new(),
            percent: None,
            episode: None,
        };
        let poster_only_tile = Tile {
            title: contract::TitleKey::parse("movie:13").unwrap(),
            name: String::from("Poster Title"),
            images: vec![contract::screen::Image {
                role: ImageRole::Poster,
                url: String::from("https://img.example/w342/p13.jpg"),
                width: Some(342),
            }],
            tags: Vec::new(),
            badges: Vec::new(),
            percent: None,
            episode: None,
        };
        let ranked_tile = Tile {
            title: contract::TitleKey::parse("movie:12").unwrap(),
            name: String::from("Top One"),
            images: vec![
                contract::screen::Image {
                    role: ImageRole::Poster,
                    url: String::from("https://img.example/poster/12.jpg"),
                    width: Some(342),
                },
                contract::screen::Image {
                    role: ImageRole::Logo,
                    url: String::from("https://img.example/logo/12.png"),
                    width: Some(320),
                },
            ],
            tags: Vec::new(),
            badges: vec![contract::screen::Badge {
                kind: BadgeKind::Ranked,
                rank: Some(1),
            }],
            percent: None,
            episode: None,
        };

        // Pure role selection checks (all 3 steps + right-sized Card widths).
        assert_eq!(
            image_for_width(&tile_with_card.images, &CARD_ROLES, 263),
            Some((
                String::from("https://img.example/w500/c9.jpg"),
                ImageRole::Card
            ))
        );
        assert_eq!(
            image_for_width(&tile_with_card.images, &CARD_ROLES, 525),
            Some((
                String::from("https://img.example/w780/c9.jpg"),
                ImageRole::Card
            ))
        );
        assert!(says_its_name(ImageRole::Card));
        assert!(says_its_name(ImageRole::Poster));
        assert!(!says_its_name(ImageRole::Backdrop));
        assert!(!says_its_name(ImageRole::Still));
        assert_eq!(
            wide_card_overlay(&tile_with_logo, 320),
            WideCardOverlay::Logo(String::from("https://img.example/logo/10.png"))
        );
        assert_eq!(
            wide_card_overlay(&tile_without_logo, 320),
            WideCardOverlay::Name
        );

        let window = Window::new(1440.0, 900.0);
        let surface = Surface::new();
        let rect = Rect::new(48.0, 200.0, 262.0, 147.0);
        let pad_x = rect.wide * CARD_TOLD_PAD_SHARE;
        let expected_size = (window.wide * CARD_TITLE_VW).clamp(CARD_TITLE_MIN, CARD_TITLE_MAX);
        let expected_line = expected_size * CARD_TITLE_LINE_RATIO;

        // Step 1: ImageRole::Card draws artwork alone with NO shade, NO logo, NO text overlay.
        let mut s_card = Scene::new(crate::surfaces::Face::Browse, window);
        super::tile_at(
            &surface,
            &mut s_card,
            rect,
            &tile_with_card,
            SectionKind::Row,
        );
        assert!(s_card.parts.iter().any(|p| matches!(
            &p.mark,
            Mark::Picture { url } if url == "https://img.example/w780/c9.jpg"
        )));
        assert!(
            !s_card.parts.iter().any(|p| matches!(
                p.mark,
                Mark::Scrim { .. } | Mark::Lettering { .. } | Mark::Words { .. }
            )),
            "Card artwork already carries the title and must not draw shade, logo, or text"
        );

        // Poster-only tile also says its name and gets no overlay.
        let mut s_poster = Scene::new(crate::surfaces::Face::Browse, window);
        super::tile_at(
            &surface,
            &mut s_poster,
            rect,
            &poster_only_tile,
            SectionKind::Row,
        );
        assert!(!s_poster.parts.iter().any(|p| matches!(
            p.mark,
            Mark::Scrim { .. } | Mark::Lettering { .. } | Mark::Words { .. }
        )));

        // Step 2: backdrop + bottom Ink::Background shade + logo box <= 60% x 34% of padded box;
        // New badge lifts bottom padding to 36 px.
        let mut s_logo = Scene::new(crate::surfaces::Face::Browse, window);
        super::tile_at(
            &surface,
            &mut s_logo,
            rect,
            &tile_with_logo,
            SectionKind::Row,
        );
        assert!(s_logo.parts.iter().any(|p| p.ink == Ink::Background
            && matches!(
                p.mark,
                Mark::Scrim { dir: ScrimDir::BottomToTop, from_alpha, .. } if (from_alpha - CARD_TITLE_SHADE).abs() < 0.01
            )));
        let logo_part = s_logo
            .parts
            .iter()
            .find(|p| matches!(p.mark, Mark::Lettering { .. }))
            .expect("logo lettering part");
        assert!(
            logo_part.says.is_empty(),
            "logo must be decorative (no spoken name)"
        );
        assert!(logo_part.rect.wide <= (rect.wide - 2.0 * pad_x) * CARD_LOGO_MAX_WIDE_SHARE + 0.01);
        assert!(
            logo_part.rect.high
                <= (rect.high - CARD_TOLD_BADGE_PAD) * CARD_LOGO_MAX_HIGH_SHARE + 0.01
        );
        assert!((logo_part.rect.x - (rect.x + pad_x)).abs() < 0.01);
        assert!((logo_part.rect.bottom() - (rect.bottom() - CARD_TOLD_BADGE_PAD)).abs() < 0.01);
        if let Mark::Lettering { name, else_as, .. } = &logo_part.mark {
            assert_eq!(name, "Harbor Signal");
            assert_eq!(else_as, &(expected_size, 700, expected_line));
        }

        // Step 3: backdrop + bottom shade + 2-line title text at clamp(13, 1.1vw, 18), 5% inset.
        let mut s_text = Scene::new(crate::surfaces::Face::Browse, window);
        super::tile_at(
            &surface,
            &mut s_text,
            rect,
            &tile_without_logo,
            SectionKind::Continue,
        );
        let words_part = s_text
            .parts
            .iter()
            .find(|p| matches!(p.mark, Mark::Words { .. }))
            .expect("title text fallback part");
        assert!((words_part.rect.x - (rect.x + pad_x)).abs() < 0.01);
        assert!((words_part.rect.bottom() - (rect.bottom() - pad_x)).abs() < 0.01);
        assert!(words_part.rect.high <= expected_line * 2.0 + 0.01);

        // Top 10 stays unchanged: numeral + poster, NO lettering or bottom shade.
        let mut s_ranked = Scene::new(crate::surfaces::Face::Browse, window);
        super::tile_at(
            &surface,
            &mut s_ranked,
            rect,
            &ranked_tile,
            SectionKind::Ranked,
        );
        assert!(
            !s_ranked
                .parts
                .iter()
                .any(|p| matches!(p.mark, Mark::Lettering { .. } | Mark::Scrim { .. })),
            "Top 10 tile must keep numeral + poster without card title overlay"
        );

        // Lock Desktop's numbers to Website's `.card-told` stylesheet rules.
        let css = flat(&source("apps/web/style.css"));
        for needle in [
            format!(
                "padding: 0 {}% {}%;",
                (CARD_TOLD_PAD_SHARE * 100.0).round() as u32,
                (CARD_TOLD_PAD_SHARE * 100.0).round() as u32
            ),
            format!(
                "font-size: clamp({CARD_TITLE_MIN}px, {:.1}vw, {CARD_TITLE_MAX}px); font-weight: 700; line-height: {CARD_TITLE_LINE_RATIO};",
                CARD_TITLE_VW * 100.0
            ),
            format!(
                "max-width: {}%; max-height: {}%;",
                (CARD_LOGO_MAX_WIDE_SHARE * 100.0).round() as u32,
                (CARD_LOGO_MAX_HIGH_SHARE * 100.0).round() as u32
            ),
            format!("padding-bottom: {CARD_TOLD_BADGE_PAD}px;"),
        ] {
            assert!(
                css.contains(&needle),
                "apps/web/style.css missing .card-told rule: {needle}"
            );
        }
    }
}
