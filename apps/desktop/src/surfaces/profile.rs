//! One profile's own settings.
//!
//! The pencils of "Manage Profiles" choose a profile and change nothing: a press opens this page
//! in the place of the faces, as the reference does (`/settings/<profile>`, "Manage profile and
//! preferences"). The page lists what the profile has, and each line opens the one page that
//! changes it. The arrow goes up one page at a time and ends at the pencils.
//!
//! Only what the server keeps for a profile that is not watching is here. How a profile plays and
//! how its subtitles look belong to the profile that is watching, and stay on the settings page.

use contract::Body;
use contract::account::{
    AvatarSet, AvatarSets, Confirm, PinSet, Profile, ProfileLimits, ProfileUpdate,
};
use contract::core_msg::HttpMethod;
use contract::hello::{Language, LanguageList};

use super::scene::{Corner, Field, Glyph, Ink, Part, Rect, Scene, Touch};
use super::settings::{End, Row, group};
use super::{
    Ask, FAILED, LocalMove, Notice, Surface, door, gate, refusal_notice, sizes, url_encode,
};
use crate::host::{Reply, WIRE};

const AVATARS_PREFIX: &str = "surface.profile.avatars:";
const LIMITS_PREFIX: &str = "surface.profile.limits:";
const SAVE_PREFIX: &str = "surface.profile.save:";
const CONFIRM_PREFIX: &str = "surface.profile.confirm:";
const PIN_PREFIX: &str = "surface.profile.pin:";
pub(super) const LANGUAGES_ID: &str = "surface.languages";

/// The reference's own column, and where the arrow stands clear of it.
const COLUMN: f64 = 690.0;
const BESIDE: f64 = 920.0;
const FORM: f64 = 440.0;
const PILL: f64 = 56.0;

/// The pages of one profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// What the profile has.
    All,
    /// Its name and its picture.
    Edit,
    Icon,
    Language,
    /// Its lock: who is asking, then the PIN, then the same PIN again.
    Password,
    Pin,
    PinAgain,
}

impl Page {
    /// The page the arrow goes to. None leaves the profile.
    const fn up(self) -> Option<Self> {
        match self {
            Self::All => None,
            Self::Icon => Some(Self::Edit),
            Self::Edit | Self::Language | Self::Password | Self::Pin | Self::PinAgain => {
                Some(Self::All)
            }
        }
    }
}

/// The profile whose page is open.
#[derive(Clone, Debug)]
pub(super) struct Open {
    id: String,
    pub(super) page: Page,
    /// The page is asking whether to delete the profile.
    pub(super) asking: bool,
    /// The picture chosen and not yet saved.
    avatar: Option<String>,
    /// The PIN as it was typed the first time.
    first: String,
    /// An answer is on its way.
    busy: bool,
    sets: Vec<AvatarSet>,
    languages: Vec<Language>,
    limit: Option<String>,
}

impl Surface {
    /// The profile whose page is open, for as long as the account still has it.
    pub(super) fn opened_profile(&self) -> Option<(&Open, usize, &Profile)> {
        let open = self.opened.as_ref()?;
        self.profiles
            .iter()
            .enumerate()
            .find(|(_, profile)| profile.id == open.id)
            .map(|(place, profile)| (open, place, profile))
    }

    pub(super) fn pin_digits(&self) -> usize {
        self.hello
            .as_ref()
            .map_or(4, |hello| hello.limits.pin_digits)
            .max(1) as usize
    }

    /// Open one profile's page, and read what it needs to draw.
    pub(super) fn open_profile(&mut self, id: String) -> Vec<Ask> {
        if !self.may_manage_profiles() || !self.profiles.iter().any(|p| p.id == id) {
            return Vec::new();
        }
        let of = url_encode(&id);
        let read = |id: String, path: String| Ask::Read { id, path };
        let asks = vec![
            read(
                format!("{AVATARS_PREFIX}{id}"),
                format!("/v1/profiles/{of}/avatars"),
            ),
            read(
                format!("{LIMITS_PREFIX}{id}"),
                format!("/v1/profiles/{of}/limits"),
            ),
            read(LANGUAGES_ID.to_owned(), "/v1/languages".to_owned()),
        ];
        self.opened = Some(Open {
            id,
            page: Page::All,
            asking: false,
            avatar: None,
            first: String::new(),
            busy: false,
            sets: Vec::new(),
            languages: Vec::new(),
            limit: None,
        });
        self.turn_profile(Page::All);
        asks
    }

    /// Turn to another page of the open profile. No password and no PIN goes along.
    pub(super) fn turn_profile(&mut self, page: Page) {
        self.forget_secrets();
        self.notice = None;
        self.focus = None;
        self.down = 0.0;
        self.caret = match page {
            Page::Password => Some(Field::StepUpPassword),
            Page::Pin | Page::PinAgain => Some(Field::Pin),
            _ => None,
        };
        let named = self.opened_profile().map(|(open, _, profile)| {
            let from_icon = open.page == Page::Icon;
            (from_icon, profile.name.clone(), profile.avatar.clone())
        });
        if let Some((from_icon, name, avatar)) = named
            && let Some(open) = &mut self.opened
        {
            // The picture was chosen for this edit, so coming back with it keeps the edit.
            if page == Page::Edit && !from_icon {
                self.typed.insert(Field::ProfileName, name);
                open.avatar = avatar;
            }
            if page != Page::PinAgain {
                open.first.clear();
            }
            open.page = page;
            open.asking = false;
            open.busy = false;
        }
    }

    /// The arrow, and Escape: up one page, and from the first back to the pencils.
    pub(super) fn profile_up(&mut self) {
        let Some(open) = &mut self.opened else {
            return;
        };
        if open.asking {
            open.asking = false;
            self.focus = None;
        } else if let Some(page) = open.page.up() {
            self.turn_profile(page);
        } else {
            self.close_profile();
        }
    }

    pub(super) fn wear_picture(&mut self, picture: String) {
        if let Some(open) = &mut self.opened {
            open.avatar = Some(picture);
            self.turn_profile(Page::Edit);
        }
    }

    pub(super) fn speak_profile(&mut self, code: String) -> Vec<Ask> {
        let Some((_, _, profile)) = self.opened_profile() else {
            return Vec::new();
        };
        if profile.language.as_ref() == Some(&code) {
            self.turn_profile(Page::All);
            return Vec::new();
        }
        // The words on the screen follow only the profile that is watching.
        let watching =
            self.session.as_ref().and_then(|s| s.profile.as_deref()) == Some(profile.id.as_str());
        let words = watching.then(|| Self::speak(&code));
        let mut asks = self.change_profile(&ProfileUpdate {
            name: None,
            kids: None,
            avatar: None,
            language: Some(code),
        });
        asks.extend(words.filter(|_| !asks.is_empty()));
        asks
    }

    /// Save the name and the picture: only what the viewer changed, and nothing at all when that
    /// is nothing.
    pub(super) fn save_profile(&mut self) -> Vec<Ask> {
        let name = self.text_in(Field::ProfileName).trim().to_owned();
        if name.is_empty() {
            self.profile_trouble("error.name");
            self.caret = Some(Field::ProfileName);
            return Vec::new();
        }
        let Some((open, _, profile)) = self.opened_profile() else {
            return Vec::new();
        };
        let name = Some(name).filter(|name| *name != profile.name);
        let avatar = open
            .avatar
            .clone()
            .filter(|next| profile.avatar.as_ref() != Some(next));
        if name.is_none() && avatar.is_none() {
            self.turn_profile(Page::All);
            return Vec::new();
        }
        self.change_profile(&ProfileUpdate {
            name,
            kids: None,
            avatar,
            language: None,
        })
    }

    fn change_profile(&mut self, change: &ProfileUpdate) -> Vec<Ask> {
        self.send_profile(SAVE_PREFIX, HttpMethod::Patch, "", WIRE.write(change))
    }

    /// One request about the open profile, and none while another is unanswered. The profile is in
    /// the request's own name, so an answer can only ever land on the page it was sent from.
    fn send_profile(
        &mut self,
        prefix: &str,
        method: HttpMethod,
        rest: &str,
        body: Option<Body>,
    ) -> Vec<Ask> {
        self.notice = None;
        let Some(open) = self.opened.as_mut().filter(|open| !open.busy) else {
            return Vec::new();
        };
        open.busy = true;
        let path = if prefix == CONFIRM_PREFIX {
            "/v1/auth/confirm".to_owned()
        } else {
            format!("/v1/profiles/{}{rest}", url_encode(&open.id))
        };
        vec![Ask::Request {
            id: format!("{prefix}{}", open.id),
            method,
            path,
            body,
        }]
    }

    fn profile_trouble(&mut self, label: &str) {
        self.notice = Some(Notice {
            label: label.to_owned(),
            text: String::new(),
            action_label: None,
            action_address: None,
        });
    }

    /// The one button of each page of the lock.
    pub(super) fn lock_next(&mut self) -> Vec<Ask> {
        let Some(open) = self.opened.as_ref().filter(|open| !open.busy) else {
            return Vec::new();
        };
        let (page, first) = (open.page, open.first.clone());
        if page == Page::Password {
            let password = self.text_in(Field::StepUpPassword).to_owned();
            if password.is_empty() {
                self.caret = Some(Field::StepUpPassword);
                return Vec::new();
            }
            self.forget_secrets();
            let body = WIRE.write(&Confirm {
                password: Some(password),
                code: None,
            });
            return self.send_profile(CONFIRM_PREFIX, HttpMethod::Post, "", body);
        }
        let pin = self.text_in(Field::Pin).to_owned();
        if pin.chars().count() < self.pin_digits() {
            self.caret = Some(Field::Pin);
            return Vec::new();
        }
        if page == Page::Pin {
            if let Some(open) = &mut self.opened {
                open.first = pin;
            }
            self.turn_profile(Page::PinAgain);
            return Vec::new();
        }
        if pin != first {
            self.turn_profile(Page::Pin);
            self.profile_trouble("profile.lock.mismatch");
            return Vec::new();
        }
        self.keep_pin(Some(pin))
    }

    fn keep_pin(&mut self, pin: Option<String>) -> Vec<Ask> {
        self.forget_secrets();
        let body = WIRE.write(&PinSet { pin });
        self.send_profile(PIN_PREFIX, HttpMethod::Put, "/pin", body)
    }

    /// Take an answer that belongs to a profile's page. None when it is some other answer.
    pub(super) fn profile_answered(&mut self, reply: &Reply) -> Option<Vec<Ask>> {
        let ok = (200..300).contains(&reply.status);
        if reply.request == LANGUAGES_ID {
            if let Some(list) = WIRE.read::<LanguageList>(&reply.body).filter(|_| ok) {
                self.held.languages.clone_from(&list.languages);
                if let Some(open) = &mut self.opened {
                    open.languages = list.languages;
                }
            }
            return Some(Vec::new());
        }
        let (prefix, id) = [
            AVATARS_PREFIX,
            LIMITS_PREFIX,
            SAVE_PREFIX,
            CONFIRM_PREFIX,
            PIN_PREFIX,
        ]
        .into_iter()
        .find_map(|prefix| Some((prefix, reply.request.strip_prefix(prefix)?)))?;
        let here = self.opened.as_ref().is_some_and(|open| open.id == id);
        // What was saved is saved, whether or not its page is still open.
        if ok && prefix == SAVE_PREFIX {
            if let Some(kept) = WIRE.read::<Profile>(&reply.body)
                && let Some(old) = self.profiles.iter_mut().find(|old| old.id == kept.id)
            {
                *old = kept;
            }
        } else if ok && prefix == PIN_PREFIX {
            let has_pin = self
                .opened_profile()
                .is_some_and(|(_, _, profile)| !profile.has_pin);
            if let Some(profile) = self.profiles.iter_mut().find(|p| here && p.id == id) {
                profile.has_pin = has_pin;
            }
        }
        if !here {
            return Some(Vec::new());
        }
        let locked = self
            .opened_profile()
            .is_some_and(|(_, _, profile)| profile.has_pin);
        let open = self.opened.as_mut()?;
        match prefix {
            AVATARS_PREFIX => {
                if let Some(found) = WIRE.read::<AvatarSets>(&reply.body).filter(|_| ok) {
                    open.sets = found.sets;
                }
                return Some(Vec::new());
            }
            LIMITS_PREFIX => {
                open.limit = WIRE
                    .read::<ProfileLimits>(&reply.body)
                    .filter(|_| ok)
                    .map(|limits| limits.age_rating);
                return Some(Vec::new());
            }
            _ => open.busy = false,
        }
        if ok && prefix == CONFIRM_PREFIX {
            if locked {
                return Some(self.keep_pin(None));
            }
            self.turn_profile(Page::Pin);
        } else if ok {
            self.turn_profile(Page::All);
        } else if prefix == CONFIRM_PREFIX {
            self.caret = Some(Field::StepUpPassword);
            self.profile_trouble("error.sign_in");
        } else if reply.status != 401 {
            self.notice = Some(refusal_notice(reply.status, &reply.body, FAILED));
        }
        Some(Vec::new())
    }

    /// What this profile may watch, in words. The server holds the rule, and this only says it.
    fn age_words(&self, kids: bool, limit: &str) -> Option<(String, String)> {
        let key = if kids { "kids" } else { limit };
        let name = self
            .maybe_text(&format!("profile.age.{key}"))
            .or_else(|| self.filled("profile.age.limit", "age", limit))?;
        let help = self
            .maybe_text(&format!("profile.age.{key}.help"))
            .or_else(|| self.maybe_text("profile.age.limit.help"))?;
        Some((name, help))
    }
}

/// How far the page can be scrolled: what drawing it comes to, so no second sum can disagree.
pub(super) fn travel(surface: &Surface, window: super::Window) -> f64 {
    let mut scene = Scene::new(surface.face(), window);
    let end = page(surface, &mut scene, 0.0);
    (end + 48.0 - window.high).max(0.0)
}

pub(super) fn draw(surface: &Surface, scene: &mut Scene) {
    let down = surface.down.min(travel(surface, scene.window));
    page(surface, scene, down);
    // The bar stays where it is while the page moves under it.
    scene.add(Part::plate(
        Rect::new(0.0, 0.0, scene.window.wide, sizes::BAR_HIGH),
        Ink::Background,
        Corner::Square,
    ));
    door::bar(surface, scene, None);
}

/// Draws the page that is up, `down` pixels along, and says where it ended.
fn page(surface: &Surface, scene: &mut Scene, down: f64) -> f64 {
    let Some((open, place, profile)) = surface.opened_profile() else {
        return 0.0;
    };
    let window = scene.window;
    let margin = sizes::margin(window.wide);
    let wide = sizes::content(window.wide).min(COLUMN);
    let beside = window.wide >= BESIDE;
    let x = if beside {
        (window.wide - wide) / 2.0
    } else {
        margin
    };
    let mut y = sizes::BAR_HIGH + 28.0 - down;
    let arrow = Rect::new(margin - if beside { 0.0 } else { 12.0 }, y, 48.0, 48.0);
    scene.add(
        Part::plate(arrow, Ink::Text, Corner::Button)
            .opacity(0.01)
            .touched(Touch::Does(Ask::Local(LocalMove::ProfileUp)))
            .saying(surface.text("common.back")),
    );
    scene.add(Part::glyph(
        Rect::new(arrow.x + 12.0, arrow.y + 12.0, 24.0, 24.0),
        Ink::Text,
        Glyph::Back,
    ));
    if !beside {
        y += 60.0;
    }
    let (size, high) = if beside { (40.0, 48.0) } else { (30.0, 38.0) };
    let locked = profile.has_pin;
    let (title, help) = match open.page {
        Page::All => ("profile.settings", None),
        Page::Edit => ("profile.edit", None),
        Page::Icon => ("profile.icon", Some("profile.icon.help")),
        Page::Language => ("profile.language", Some("profile.language.help")),
        Page::Password => (
            if locked {
                "profile.lock.remove"
            } else {
                "profile.lock"
            },
            Some("profile.lock.password.help"),
        ),
        Page::Pin => ("profile.lock", Some("profile.lock.pin.help")),
        Page::PinAgain => ("profile.lock", Some("profile.lock.confirm.help")),
    };
    scene.add(
        Part::words(
            Rect::new(x, y, wide, high),
            Ink::Text,
            surface.text(title),
            size,
            700,
        )
        .displayed(),
    );
    y += high;
    if let Some(help) = help {
        let words = surface.text(help);
        let high = 24.0 * door::lines(&words, 17.0, wide);
        scene.add(
            Part::words(
                Rect::new(x, y + 8.0, wide, high),
                Ink::Muted,
                words,
                17.0,
                400,
            )
            .leading(24.0),
        );
        y += 8.0 + high;
    }
    y += 32.0;
    let form = wide.min(FORM);
    match open.page {
        Page::All => all(
            surface,
            scene,
            (open, place, profile),
            Rect::new(x, y, wide, 0.0),
        ),
        Page::Edit => edit(
            surface,
            scene,
            (open, place, profile),
            Rect::new(x, y, form, 0.0),
        ),
        Page::Icon => icons(surface, scene, open, Rect::new(x, y, wide, 0.0)),
        Page::Language => {
            y = trouble(surface, scene, Rect::new(x, y, wide, 0.0));
            let rows = open
                .languages
                .iter()
                .map(|language| {
                    let end = if profile.language.as_ref() == Some(&language.code) {
                        End::Chosen
                    } else {
                        End::Nothing
                    };
                    let ask = LocalMove::SpeakProfile(language.code.clone());
                    Row::new(language.name.clone(), end, Some(Ask::Local(ask))).pick()
                })
                .collect();
            group(surface, scene, x, wide, &mut y, rows);
            y
        }
        Page::Password | Page::Pin | Page::PinAgain => {
            lock(surface, scene, (open, locked), Rect::new(x, y, form, 0.0))
        }
    }
}

fn all(
    surface: &Surface,
    scene: &mut Scene,
    (open, place, profile): (&Open, usize, &Profile),
    at: Rect,
) -> f64 {
    let (x, wide) = (at.x, at.wide);
    let to = |page| Some(Ask::Local(LocalMove::ProfilePage(page)));
    let mut y = trouble(surface, scene, at);
    let locked = profile.has_pin;
    let lock = Row::new(
        surface.text(if locked {
            "profile.lock.remove"
        } else {
            "profile.lock"
        }),
        End::Onward,
        to(Page::Password),
    )
    .glyph(Glyph::Lock);
    group(
        surface,
        scene,
        x,
        wide,
        &mut y,
        vec![
            Row::new(profile.name.clone(), End::Onward, to(Page::Edit))
                .under(surface.text("profile.settings.edit"))
                .face(gate::letter(&profile.name), gate::wears(place, profile)),
            if locked {
                lock
            } else {
                lock.under(surface.text("profile.settings.lock"))
            },
        ],
    );
    let spoken = profile.language.as_ref().and_then(|code| {
        open.languages
            .iter()
            .find(|language| language.code == *code)
            .map(|language| language.name.clone())
    });
    let mut rows = vec![
        Row::new(
            surface.text("profile.language"),
            End::Onward,
            to(Page::Language),
        )
        .under(spoken.unwrap_or_else(|| surface.text("profile.language.help")))
        .glyph(Glyph::Globe),
    ];
    if let Some((name, help)) = open
        .limit
        .as_deref()
        .and_then(|limit| surface.age_words(profile.kids, limit))
    {
        rows.push(
            Row::new(name, End::Nothing, None)
                .under(help)
                .glyph(Glyph::Person),
        );
    }
    group(surface, scene, x, wide, &mut y, rows);
    // The first profile of an account stays with it, so it has no such button.
    if surface.can_delete(profile) {
        let words = surface.text("profile.delete");
        if open.asking {
            let narrow = wide < 520.0;
            let card = Rect::new(x, y, wide, if narrow { 200.0 } else { 132.0 });
            scene.add(Part::plate(card, Ink::Surface, Corner::Card).border(Ink::Text, 0.08, 1.0));
            scene.add(Part::words(
                Rect::new(card.x + 20.0, card.y + 18.0, wide - 40.0, 24.0),
                Ink::Text,
                surface.text("profile.delete.ask"),
                17.0,
                500,
            ));
            let half = if narrow { wide - 40.0 } else { 180.0 };
            let yes = Rect::new(card.x + 20.0, card.y + 62.0, half, 50.0);
            pill(
                scene,
                yes,
                Ink::Join,
                1.0,
                &words,
                open.busy,
                LocalMove::DeleteProfile,
            );
            let no = if narrow {
                Rect::new(yes.x, yes.bottom() + 12.0, half, 50.0)
            } else {
                Rect::new(yes.right() + 12.0, yes.y, 140.0, 50.0)
            };
            let cancel = surface.text("common.cancel");
            pill(
                scene,
                no,
                Ink::Text,
                0.14,
                &cancel,
                false,
                LocalMove::KeepProfile,
            );
            y = card.bottom();
        } else {
            let button = Rect::new(
                x,
                y,
                (super::browse::about_wide(&words, 16.0) + 52.0).min(wide),
                52.0,
            );
            scene.add(
                Part::plate(button, Ink::Background, Corner::Button)
                    .border(Ink::Text, 0.34, 1.0)
                    .touched(Touch::Does(Ask::Local(LocalMove::AskDeleteProfile)))
                    .saying(words.clone()),
            );
            scene.add(Part::words(button, Ink::Text, words, 16.0, 600).middle());
            y = button.bottom();
        }
    }
    y
}

fn edit(
    surface: &Surface,
    scene: &mut Scene,
    (open, place, profile): (&Open, usize, &Profile),
    at: Rect,
) -> f64 {
    let mut worn = profile.clone();
    worn.avatar.clone_from(&open.avatar);
    let face = Rect::new(at.x, at.y, 120.0, 120.0);
    let mut plate = Part::plate(face, Ink::Accent, Corner::Field);
    if !open.sets.is_empty() {
        plate = plate
            .touched(Touch::Does(Ask::Local(LocalMove::ProfilePage(Page::Icon))))
            .saying(surface.text("say.avatar_pick"));
    }
    scene.add(plate);
    let letter = Part::words(
        face,
        Ink::AccentText,
        gate::letter(&profile.name),
        44.0,
        600,
    );
    scene.add(letter.middle().displayed());
    scene.add(Part::picture(
        face,
        Corner::Field,
        gate::wears(place, &worn),
    ));
    if !open.sets.is_empty() {
        let disc = Rect::new(face.right() - 44.0, face.bottom() - 44.0, 36.0, 36.0);
        scene.add(Part::plate(disc, Ink::Background, Corner::Button).opacity(0.80));
        scene.add(Part::glyph(
            Rect::new(disc.x + 9.0, disc.y + 9.0, 18.0, 18.0),
            Ink::Text,
            Glyph::Edit,
        ));
    }
    let field = Rect::new(at.x, face.bottom() + 24.0, at.wide, door::FIELD_HIGH);
    door::entry(surface, scene, field, Field::ProfileName, "profile.name");
    let y = trouble(
        surface,
        scene,
        Rect::new(at.x, field.bottom() + 24.0, at.wide, 0.0),
    );
    pair(
        surface,
        scene,
        Rect::new(at.x, y, at.wide, PILL),
        "common.save",
        open.busy,
        LocalMove::SaveProfile,
    )
}

fn icons(surface: &Surface, scene: &mut Scene, open: &Open, at: Rect) -> f64 {
    let gap = 12.0;
    let across = ((at.wide + gap) / (84.0 + gap)).floor().max(1.0);
    let side = (at.wide - (across - 1.0) * gap) / across;
    let mut y = at.y;
    for set in &open.sets {
        scene.add(Part::words(
            Rect::new(at.x, y, at.wide, 24.0),
            Ink::Text,
            set.name.clone(),
            18.0,
            500,
        ));
        y += 36.0;
        let mut rows = 0.0_f64;
        for (place, picture) in set.pictures.iter().enumerate() {
            let place = f64::from(u32::try_from(place).unwrap_or(u32::MAX));
            let row = (place / across).floor();
            rows = rows.max(row + 1.0);
            let tile = Rect::new(
                at.x + (place % across) * (side + gap),
                y + row * (side + gap),
                side,
                side,
            );
            let number = surface.in_digits(&(place + 1.0).to_string());
            let says = surface
                .filled("say.avatar_in_set", "n", &number)
                .map_or_else(
                    || picture.name.clone(),
                    |said| said.replace("{set}", &set.name),
                );
            let chosen = open.avatar.as_ref() == Some(&picture.path);
            let ask = Ask::Local(LocalMove::WearPicture(picture.path.clone()));
            scene.add(Part::plate(tile, Ink::Raised, Corner::Card));
            scene.add(
                Part::picture(tile, Corner::Card, picture.path.clone())
                    .border(
                        Ink::Text,
                        if chosen { 1.0 } else { 0.10 },
                        if chosen { 3.0 } else { 1.0 },
                    )
                    .touched(Touch::Does(ask))
                    .saying(says),
            );
        }
        y += rows * (side + gap) + 20.0;
    }
    y
}

fn lock(surface: &Surface, scene: &mut Scene, (open, locked): (&Open, bool), at: Rect) -> f64 {
    let mut y = at.y;
    if open.page == Page::Password {
        let field = Rect::new(at.x, y, at.wide, door::FIELD_HIGH);
        door::entry(
            surface,
            scene,
            field,
            Field::StepUpPassword,
            "signin.password",
        );
        y = field.bottom();
    } else {
        let boxes = Rect::new(at.x, y, at.wide, door::BOX_HIGH);
        door::digit_boxes(
            surface,
            scene,
            boxes,
            Field::Pin,
            surface.pin_digits(),
            "say.pin",
        );
        y = boxes.bottom();
    }
    y = trouble(surface, scene, Rect::new(at.x, y + 24.0, at.wide, 0.0));
    let label = match open.page {
        Page::Password if locked => "profile.lock.remove",
        Page::PinAgain => "common.save",
        _ => "common.next",
    };
    pair(
        surface,
        scene,
        Rect::new(at.x, y, at.wide, PILL),
        label,
        open.busy,
        LocalMove::LockNext,
    )
}

/// What went wrong, in the page and beside what it is about. Returns where the page goes on.
fn trouble(surface: &Surface, scene: &mut Scene, at: Rect) -> f64 {
    let Some(words) = surface.trouble() else {
        return at.y;
    };
    let high = 22.0 * door::lines(&words, 15.0, at.wide - 23.0);
    scene.add(Part::glyph(
        Rect::new(at.x, at.y + 3.5, 15.0, 15.0),
        Ink::Join,
        Glyph::Alert,
    ));
    scene.add(
        Part::words(
            Rect::new(at.x + 23.0, at.y, at.wide - 23.0, high),
            Ink::Text,
            words,
            15.0,
            500,
        )
        .leading(22.0),
    );
    at.y + high + 24.0
}

fn pill(
    scene: &mut Scene,
    at: Rect,
    ink: Ink,
    alpha: f64,
    words: &str,
    busy: bool,
    ask: LocalMove,
) {
    let mut plate = Part::plate(at, ink, Corner::Button)
        .opacity(if busy { alpha * 0.55 } else { alpha })
        .saying(words);
    if !busy {
        plate = plate.touched(Touch::Does(Ask::Local(ask)));
    }
    scene.add(plate);
    scene.add(Part::words(at, Ink::Text, words, 17.0, 600).middle());
}

/// The one thing a page is for, and the way out of it, side by side.
fn pair(
    surface: &Surface,
    scene: &mut Scene,
    at: Rect,
    label: &str,
    busy: bool,
    ask: LocalMove,
) -> f64 {
    let half = (at.wide - 12.0) / 2.0;
    let yes = Rect::new(at.x, at.y, half, at.high);
    pill(
        scene,
        yes,
        Ink::Accent,
        1.0,
        &surface.text(label),
        busy,
        ask,
    );
    let no = Rect::new(yes.right() + 12.0, at.y, half, at.high);
    let cancel = surface.text("common.cancel");
    let away = LocalMove::ProfilePage(Page::All);
    pill(scene, no, Ink::Text, 0.14, &cancel, false, away);
    at.bottom()
}

#[cfg(test)]
mod tests {
    use super::super::reading::english;
    use super::Page;

    #[test]
    fn every_label_this_page_names_is_in_the_strings_file() {
        let page = include_str!("profile.rs");
        let page = page.split("#[cfg(test)]").next().expect("the page");
        let book = english();
        let named: Vec<&str> = page
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|word| {
                ["common.", "error.", "profile.", "say.", "signin."]
                    .iter()
                    .any(|family| word.starts_with(family))
                    && !word.contains('{')
            })
            .collect();
        assert!(named.len() > 20, "read only {} labels", named.len());
        for label in named {
            assert!(book.contains_key(label), "strings/en.json has no {label}");
        }
    }

    /// The arrow climbs one page at a time, and only the first page leaves the profile.
    #[test]
    fn the_arrow_goes_up_one_page_and_leaves_only_from_the_first() {
        assert_eq!(Page::All.up(), None);
        assert_eq!(Page::Icon.up(), Some(Page::Edit));
        for page in [
            Page::Edit,
            Page::Language,
            Page::Password,
            Page::Pin,
            Page::PinAgain,
        ] {
            assert_eq!(page.up(), Some(Page::All), "{page:?}");
        }
    }
}
