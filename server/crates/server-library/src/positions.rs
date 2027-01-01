//! Where a viewer is in a title: what one report changes. The rule reads facts and answers with
//! writes, so it is the same whether a store holds one report or a hundred in a transaction.

use contract::command::{Outcome, PositionIntent};
use contract::{EpisodeRef, TitleKey, TitleKind, is_completed};
use server_domain::ProfileId;

use crate::model::{EpisodeProgress, EpisodeWatchSession, names_episode};

const WATCH_SESSION_MAX: usize = 64;

/// One report of a position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PositionAsk {
    pub profile: ProfileId,
    pub op_id: String,
    pub title: TitleKey,
    pub episode: Option<EpisodeRef>,
    pub position_s: u32,
    pub duration_s: u32,
    pub watch_session_id: Option<String>,
    pub intent: Option<PositionIntent>,
    pub base_version: Option<u64>,
    /// When it was true, by the server's clock.
    pub at: u64,
    /// The device said how old the report is.
    pub age_known: bool,
}

/// What a watch session said last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionFact {
    pub changed_ms: u64,
    pub restart_epoch: u64,
    pub age_known: bool,
}

impl From<&EpisodeWatchSession> for SessionFact {
    fn from(row: &EpisodeWatchSession) -> Self {
        Self {
            changed_ms: row.changed_ms,
            restart_epoch: row.restart_epoch,
            age_known: row.age_known,
        }
    }
}

/// The saved point of a title or episode, as far as the rule reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedPoint {
    pub position_s: u32,
    pub version: u64,
    pub changed_ms: u64,
    pub active_session_id: Option<String>,
    pub restart_epoch: u64,
}

impl From<EpisodeProgress> for SavedPoint {
    fn from(row: EpisodeProgress) -> Self {
        Self {
            position_s: row.position_s,
            version: row.version,
            changed_ms: row.changed_ms,
            active_session_id: row.active_session_id,
            restart_epoch: row.restart_epoch,
        }
    }
}

/// The facts a report is judged by.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PositionFacts {
    /// When history was last cleared.
    pub cleared_ms: Option<u64>,
    /// When the title was hidden.
    pub hidden_ms: Option<u64>,
    pub saved: Option<SavedPoint>,
    /// The report's own watch session.
    pub own: Option<SessionFact>,
    /// The session the saved point belongs to.
    pub active: Option<SessionFact>,
}

/// What a report changes. The saved point has no change number yet: the store gives it one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PositionWrites {
    pub outcome: Outcome,
    pub session: Option<EpisodeWatchSession>,
    /// A hidden title comes back as a new viewing of it.
    pub unhide: bool,
    pub progress: Option<EpisodeProgress>,
}

impl PositionWrites {
    const fn none(outcome: Outcome) -> Self {
        Self {
            outcome,
            session: None,
            unhide: false,
            progress: None,
        }
    }
}

/// What became of a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reported {
    pub outcome: Outcome,
    /// The saved point as a read gives it now. Only when this report moved it, and that is all that
    /// changed in the history: a title that was hidden brings its other episodes back with it.
    pub point: Option<EpisodeProgress>,
}

impl From<Outcome> for Reported {
    fn from(outcome: Outcome) -> Self {
        Self {
            outcome,
            point: None,
        }
    }
}

/// Where an accepted report puts the saved point.
struct Accepted {
    restart_epoch: u64,
    changed_ms: u64,
    active_session_id: Option<String>,
}

impl PositionAsk {
    /// True when its ids and duration are ones the server keeps. A series is only ever watched by
    /// its episodes: a place without one would hide the place the viewer has.
    #[must_use]
    pub fn is_sound(&self) -> bool {
        let fits = match self.title.kind() {
            TitleKind::Tv => names_episode(self.episode.as_ref()),
            _ => self.episode.is_none(),
        };
        let session = self.watch_session_id.as_deref();
        self.duration_s > 0
            && fits
            && !session.is_some_and(|id| id.is_empty() || id.len() > WATCH_SESSION_MAX)
            && !matches!(self.intent, Some(PositionIntent::Unknown))
    }

    fn accepted(&self, facts: &PositionFacts, position_s: u32) -> Option<Accepted> {
        let session = || self.watch_session_id.clone();
        let restart = self.intent == Some(PositionIntent::Restart);
        let Some(saved) = facts.saved.as_ref() else {
            return Some(Accepted {
                restart_epoch: u64::from(restart),
                changed_ms: self.at,
                active_session_id: session(),
            });
        };
        let to = |restart_epoch, active_session_id| Accepted {
            restart_epoch,
            changed_ms: self.at.max(saved.changed_ms),
            active_session_id,
        };
        let same_active =
            self.watch_session_id.is_some() && saved.active_session_id == self.watch_session_id;
        let since = || facts.own.map_or(saved.changed_ms, |own| own.changed_ms);
        let base_is_old = self.base_version.is_some_and(|base| base < saved.version);
        let base_is_new = self.base_version.is_some_and(|base| base >= saved.version);

        if restart {
            if same_active {
                let late = self.age_known && self.at < since();
                let epoch = saved.restart_epoch.max(1);
                return (!late).then(|| to(epoch, saved.active_session_id.clone()));
            }
            if saved.restart_epoch == 0 {
                return Some(to(1, session()));
            }
            let accepts = if base_is_new {
                true
            } else if self.age_known {
                self.at >= saved.changed_ms
            } else {
                facts.active.is_some_and(|active| !active.age_known)
                    && position_s < saved.position_s
            };
            return accepts.then(|| to(saved.restart_epoch + 1, session()));
        }

        if facts
            .own
            .is_some_and(|own| own.restart_epoch < saved.restart_epoch)
        {
            return None;
        }
        let accepts = if same_active {
            if self.age_known {
                self.at >= since()
            } else {
                !base_is_old
            }
        } else if saved.restart_epoch > 0 {
            if self.age_known {
                self.at >= saved.changed_ms && !base_is_old
            } else {
                base_is_new
            }
        } else if self.age_known {
            self.at >= saved.changed_ms
        } else {
            !base_is_old
        };
        accepts.then(|| to(saved.restart_epoch, session()))
    }

    /// Judge a report. A write from before history was cleared stays cleared, delayed updates from
    /// superseded sessions still preserve per-session history without overwriting the canonical
    /// point, and a later applied position brings a hidden title back as a new viewing of it.
    #[must_use]
    pub fn decide(&self, facts: &PositionFacts) -> PositionWrites {
        if !self.is_sound() {
            return PositionWrites::none(Outcome::Rejected);
        }
        let before = |ms: Option<u64>| ms.is_some_and(|ms| self.at < ms);
        if before(facts.cleared_ms) || before(facts.hidden_ms) {
            return PositionWrites::none(Outcome::Superseded);
        }
        let position_s = self.position_s.min(self.duration_s);
        let completed = is_completed(position_s.into(), self.duration_s.into());
        let accepted = self.accepted(facts, position_s);

        let newer = facts
            .own
            .is_none_or(|own| !self.age_known || self.at >= own.changed_ms);
        let session = self.watch_session_id.as_ref().filter(|_| newer);
        let session = session.map(|id| EpisodeWatchSession {
            title: self.title,
            episode: self.episode.clone(),
            watch_session_id: id.clone(),
            position_s,
            duration_s: self.duration_s,
            completed,
            restart_epoch: accepted.as_ref().map_or_else(
                || facts.own.map_or(0, |own| own.restart_epoch),
                |to| to.restart_epoch,
            ),
            age_known: self.age_known,
            changed_ms: self.at,
        });
        let Some(to) = accepted else {
            return PositionWrites {
                session,
                ..PositionWrites::none(Outcome::Superseded)
            };
        };
        PositionWrites {
            outcome: Outcome::Applied,
            session,
            unhide: facts.hidden_ms.is_some(),
            progress: Some(EpisodeProgress {
                title: self.title,
                episode: self.episode.clone(),
                position_s,
                duration_s: self.duration_s,
                completed,
                version: facts.saved.as_ref().map_or(0, |saved| saved.version) + 1,
                changed_ms: to.changed_ms,
                seq: 0,
                active_session_id: to.active_session_id,
                restart_epoch: to.restart_epoch,
            }),
        }
    }
}
