//! Report a problem with a title or with what is playing: `POST /v1/reports`.
//!
//! The flag on a title's own page and the one in the player open a card with the four kinds of
//! trouble. The report carries a code for the kind, the build and the title, and from the player
//! the episode, the moment and the state as well. It names no profile and no account, and the server
//! keeps it without either, so it is a record of a fault and not of a person's viewing. The words,
//! the codes and the card are the website's (`apps/web/src/surfaces/report.rs`).

use contract::TitleKey;
use contract::core_msg::HttpMethod;
use contract::play::Report;

use super::scene::{Corner, Ink, Part, Rect, Scene, Touch};
use super::settings::{End, Row, card, lines};
use super::{Ask, LocalMove, Surface, gate};
use crate::host::{Reply, WIRE};

const ID: &str = "surface.report:";
const HEADING: &str = "report.problem";
const SENT: &str = "report.sent";

/// What went wrong, as the viewer says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Playback,
    Sound,
    Subtitles,
    Other,
}

impl Trouble {
    pub(super) const ALL: [Self; 4] = [Self::Playback, Self::Sound, Self::Subtitles, Self::Other];

    const fn label(self) -> &'static str {
        match self {
            Self::Playback => "settings.playback",
            Self::Sound => "player.audio",
            Self::Subtitles => "player.subtitles",
            Self::Other => "player.other",
        }
    }

    /// The code the server keeps, at most 80 characters.
    const fn code(self) -> &'static str {
        match self {
            Self::Playback => "viewer_playback",
            Self::Sound => "viewer_audio",
            Self::Subtitles => "viewer_subtitles",
            Self::Other => "viewer_other",
        }
    }
}

/// What the report is about: a title's own page, or what is playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    Title(TitleKey),
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportMove {
    Open(About),
    Pick(Trouble),
    Send,
    Shut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stands {
    Asking,
    Sending,
    Failed,
    Sent,
}

/// The card that is open: what it is about, and how far it has come.
#[derive(Clone, Copy, Debug)]
pub(super) struct Open {
    about: About,
    trouble: Trouble,
    stands: Stands,
}

impl Surface {
    /// The server keeps reports from members only, and the flag waits for its own words.
    pub(super) fn may_report(&self) -> bool {
        self.signed_in()
            && [HEADING, SENT]
                .into_iter()
                .all(|label| self.maybe_text(label).is_some())
    }

    pub(super) fn report_does(&mut self, what: ReportMove) -> Vec<Ask> {
        self.focus = None;
        match what {
            ReportMove::Open(about) => {
                self.tracks_panel_open = false;
                self.speed_panel_open = false;
                self.report = self.may_report().then_some(Open {
                    about,
                    trouble: Trouble::Playback,
                    stands: Stands::Asking,
                });
            }
            ReportMove::Pick(trouble) => {
                if let Some(open) = &mut self.report {
                    open.trouble = trouble;
                }
            }
            ReportMove::Shut => self.report = None,
            ReportMove::Send => {
                let Some(open) = self
                    .report
                    .as_mut()
                    .filter(|open| open.stands != Stands::Sending)
                else {
                    return Vec::new();
                };
                open.stands = Stands::Sending;
                let open = *open;
                return vec![Ask::Request {
                    id: format!("{ID}{}", named(open.about)),
                    method: HttpMethod::Post,
                    path: "/v1/reports".to_owned(),
                    body: WIRE.write(&Report {
                        code: open.trouble.code().to_owned(),
                        build: format!("desktop {}", env!("CARGO_PKG_VERSION")),
                        detail: self.moment(open.about),
                    }),
                }];
            }
        }
        Vec::new()
    }

    /// What the report says it is about, in the website's own words for it.
    fn moment(&self, about: About) -> Option<String> {
        let title = match about {
            About::Title(title) => return Some(format!("title={title} surface=title")),
            About::Play => self.play.as_ref()?,
        };
        let state = serde_json::to_value(title.state).ok()?;
        let episode = title.episode.as_ref().map_or_else(String::new, |at| {
            format!(" episode={}x{}", at.season, at.episode)
        });
        Some(format!(
            "title={}{episode} at_ms={} state={}",
            title.title,
            self.position_ms,
            state.as_str().unwrap_or_default()
        ))
    }

    /// Take an answer to a report. None when it is some other answer.
    pub(super) fn report_answered(&mut self, reply: &Reply) -> Option<Vec<Ask>> {
        let about = reply.request.strip_prefix(ID)?;
        // The card can be shut before the server answers.
        if let Some(open) = &mut self.report
            && open.stands == Stands::Sending
            && named(open.about) == about
        {
            open.stands = if (200..300).contains(&reply.status) {
                Stands::Sent
            } else {
                Stands::Failed
            };
            self.focus = None;
        }
        Some(Vec::new())
    }
}

fn named(about: About) -> String {
    match about {
        About::Title(title) => title.to_string(),
        About::Play => "play".to_owned(),
    }
}

/// The card over what it is about.
pub(super) fn draw(surface: &Surface, scene: &mut Scene, about: About) {
    let Some(open) = surface.report.filter(|open| open.about == about) else {
        return;
    };
    let window = scene.window;
    let shut = Ask::Local(LocalMove::Report(ReportMove::Shut));
    scene.trap_modal();
    scene.add(
        Part::plate(
            Rect::new(0.0, 0.0, window.wide, window.high),
            Ink::Background,
            Corner::Square,
        )
        .opacity(0.72)
        .touched(Touch::Does(shut.clone()))
        .saying(surface.text("common.cancel")),
    );
    let gap = 16.0;
    let inside = gate::card_wide(scene, 480.0) - 2.0 * gate::CARD_PAD;
    let heading = surface.text(HEADING);
    let head_high = 36.0 * lines(&heading, 24.0, 600, inside);
    let head = |scene: &mut Scene, at: Rect| {
        scene.add(
            Part::words(
                Rect::new(at.x, at.y, at.wide, head_high),
                Ink::Text,
                heading.clone(),
                24.0,
                600,
            )
            .leading(36.0),
        );
    };
    if open.stands == Stands::Sent {
        let thanks = surface.text(SENT);
        let said = 24.0 * lines(&thanks, 16.0, 400, inside);
        let high = 2.0 * gate::CARD_PAD + head_high + said + 48.0 + 2.0 * gap;
        let mut at = gate::middle_card(scene, 480.0, high);
        head(scene, at);
        at.y += head_high + gap;
        scene.add(
            Part::words(
                Rect::new(at.x, at.y, at.wide, said),
                Ink::Text,
                thanks,
                16.0,
                400,
            )
            .opacity(0.70)
            .leading(24.0),
        );
        at.y += said + gap;
        gate::answer(
            surface,
            scene,
            Rect::new(at.x, at.y, at.wide, 48.0),
            true,
            shut,
        );
        return;
    }
    let wrong = (open.stands == Stands::Failed).then(|| surface.text(super::FAILED));
    let wrong_high = wrong
        .as_deref()
        .map_or(0.0, |words| gate::wrong_high(words, inside));
    let more = if wrong.is_some() {
        wrong_high + gap
    } else {
        0.0
    };
    let kinds = 60.0 * Trouble::ALL.len() as f64;
    let high = 2.0 * gate::CARD_PAD + head_high + kinds + more + 48.0 + 2.0 * gap;
    let mut at = gate::middle_card(scene, 480.0, high);
    head(scene, at);
    at.y += head_high + gap;
    let rows = Trouble::ALL
        .into_iter()
        .map(|kind| {
            let end = if kind == open.trouble {
                End::Chosen
            } else {
                End::Nothing
            };
            let ask = Ask::Local(LocalMove::Report(ReportMove::Pick(kind)));
            Row::new(surface.text(kind.label()), end, Some(ask))
                .pick()
                .into()
        })
        .collect();
    card(surface, scene, at.x, at.wide, &mut at.y, rows);
    at.y += gap;
    if let Some(words) = wrong {
        gate::say_wrong(scene, Rect::new(at.x, at.y, at.wide, wrong_high), words);
        at.y += more;
    }
    let send = Ask::Local(LocalMove::Report(ReportMove::Send));
    gate::answers(surface, scene, at, send, shut);
}

#[cfg(test)]
mod tests {
    use super::super::reading::{english, source};
    use super::super::{Ask, LocalMove, Surface};
    use super::{About, ReportMove, Trouble};
    use crate::host::{Reply, Turn, WIRE};
    use contract::core_msg::{SessionState, SessionView, View};
    use contract::play::Report;
    use contract::{TitleKey, TitleKind};

    /// The four kinds are named and numbered as the website names and numbers them.
    #[test]
    fn the_kinds_are_the_website_s() {
        let web = source("apps/web/src/surfaces/report.rs");
        let book = english();
        for kind in Trouble::ALL {
            assert!(book.contains_key(kind.label()), "{}", kind.label());
            assert!(web.contains(&format!("\"{}\"", kind.label())));
            assert!(web.contains(&format!("\"{}\"", kind.code())));
        }
        assert!(book.contains_key(super::HEADING) && book.contains_key(super::SENT));
    }

    fn turned(surface: &mut Surface, state: SessionState) {
        let mut turn = Turn::default();
        turn.views.push(View {
            session: Some(SessionView {
                state,
                user_id: None,
                email: None,
                expires_at_ms: None,
                profile: None,
                scope: None,
                ended: None,
            }),
            ..View::default()
        });
        surface.apply(&turn);
    }

    /// The report names the title and the kind and nobody, goes once, and says what came of it.
    #[test]
    fn a_report_names_the_title_and_nobody_and_goes_once() {
        let title = TitleKey::new(TitleKind::Tv, 102).expect("a title key");
        let does = |surface: &mut Surface, what| surface.does(Ask::Local(LocalMove::Report(what)));
        let mut surface = Surface::new();
        turned(&mut surface, SessionState::SignedOut);
        does(&mut surface, ReportMove::Open(About::Title(title)));
        assert!(surface.report.is_none(), "a visitor was asked");

        turned(&mut surface, SessionState::SignedIn);
        does(&mut surface, ReportMove::Open(About::Title(title)));
        does(&mut surface, ReportMove::Pick(Trouble::Sound));
        let asks = does(&mut surface, ReportMove::Send);
        let [Ask::Request { id, path, body, .. }] = asks.as_slice() else {
            panic!("one report: {asks:?}");
        };
        assert_eq!(path, "/v1/reports");
        let sent: Report = WIRE
            .read(&body.as_ref().expect("a body").0)
            .expect("a report");
        assert_eq!(sent.code, "viewer_audio");
        assert_eq!(sent.detail, Some(format!("title={title} surface=title")));
        assert!(sent.build.starts_with("desktop ") && sent.build.len() <= 80);
        assert!(
            does(&mut surface, ReportMove::Send).is_empty(),
            "sent twice"
        );

        for (status, stands) in [(500, super::Stands::Failed), (204, super::Stands::Sent)] {
            does(&mut surface, ReportMove::Send);
            let mut turn = Turn::default();
            turn.replies.push(Reply {
                request: id.clone(),
                status,
                elapsed_ms: 5,
                body: Vec::new(),
            });
            surface.apply(&turn);
            assert_eq!(surface.report.map(|open| open.stands), Some(stands));
        }
        does(&mut surface, ReportMove::Shut);
        assert!(surface.report.is_none());
    }
}
