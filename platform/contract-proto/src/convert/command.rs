//! `contract.v1` command and change conversions.

use contract::command::{
    Change, Changes, Command, CommandAnswer, CommandBatch, CommandOp, ListState, OpAnswer,
    PositionIntent, ProgressState, RatingState,
};
use contract::screen::Cursor;
use contract::{EpisodeRef, TitleKey};

use crate::contract as p;
use crate::convert::common::{
    feedback_event_in, feedback_event_out, opt_rating_in, outcome_in, outcome_out, rating_out,
    setting_key_in, setting_key_out,
};
use crate::convert::{ConvertError, ProtoWire, map_opt, map_opt_ref, map_slice, map_vec, req};
use crate::validate as v;

fn position_intent_out(intent: PositionIntent) -> Result<i32, ConvertError> {
    Ok(match intent {
        PositionIntent::Progress => p::PositionIntent::Progress as i32,
        PositionIntent::Seek => p::PositionIntent::Seek as i32,
        PositionIntent::Restart => p::PositionIntent::Restart as i32,
        _ => return Err(ConvertError::UnknownEnum("PositionIntent")),
    })
}

fn opt_position_intent_in(raw: Option<i32>) -> Result<Option<PositionIntent>, ConvertError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    Ok(match p::PositionIntent::try_from(raw) {
        Ok(p::PositionIntent::Progress) => Some(PositionIntent::Progress),
        Ok(p::PositionIntent::Seek) => Some(PositionIntent::Seek),
        Ok(p::PositionIntent::Restart) => Some(PositionIntent::Restart),
        _ => Some(PositionIntent::Unknown),
    })
}

impl ProtoWire for Command {
    type Proto = p::Command;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        use p::command as pc;
        let arm = match self {
            Self::List { title, in_list } => pc::Command::List(pc::List {
                title: Some(title.to_proto()?),
                in_list: Some(*in_list),
            }),
            Self::Rate { title, rating } => pc::Command::Rate(pc::Rate {
                title: Some(title.to_proto()?),
                rating: rating.map(rating_out).transpose()?,
            }),
            Self::Hide { title } => pc::Command::Hide(pc::Hide {
                title: Some(title.to_proto()?),
            }),
            Self::ClearHistory => pc::Command::ClearHistory(pc::ClearHistory {}),
            Self::Position {
                title,
                episode,
                position_s,
                duration_s,
                watch_session_id,
                intent,
                base_version,
            } => pc::Command::Position(pc::Position {
                title: Some(title.to_proto()?),
                episode: map_opt_ref(episode.as_ref(), EpisodeRef::to_proto)?,
                position_s: Some(*position_s),
                duration_s: Some(*duration_s),
                watch_session_id: watch_session_id.clone(),
                intent: intent.map(position_intent_out).transpose()?,
                base_version: *base_version,
            }),
            Self::Setting { key, value } => pc::Command::Setting(pc::Setting {
                key: Some(setting_key_out(*key)?),
                value: Some(value.clone()),
            }),
            Self::Feedback { title, event } => pc::Command::Feedback(pc::Feedback {
                title: Some(title.to_proto()?),
                event: Some(feedback_event_out(*event)?),
            }),
            Self::TrailerRefused { title } => pc::Command::TrailerRefused(pc::TrailerRefused {
                title: Some(title.to_proto()?),
            }),
            Self::Remind { title, on } => pc::Command::Remind(pc::Remind {
                title: Some(title.to_proto()?),
                on: Some(*on),
            }),
            _ => return Err(ConvertError::UnknownEnum("Command")),
        };
        Ok(p::Command { command: Some(arm) })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        use p::command as pc;
        v::command(&wire)?;
        let Some(arm) = wire.command else {
            return Ok(Self::Unknown);
        };
        Ok(match arm {
            pc::Command::List(m) => Self::List {
                title: TitleKey::from_proto(req(m.title, "Command.List.title")?)?,
                in_list: req(m.in_list, "Command.List.in_list")?,
            },
            pc::Command::Rate(m) => Self::Rate {
                title: TitleKey::from_proto(req(m.title, "Command.Rate.title")?)?,
                rating: opt_rating_in(m.rating)?,
            },
            pc::Command::Hide(m) => Self::Hide {
                title: TitleKey::from_proto(req(m.title, "Command.Hide.title")?)?,
            },
            pc::Command::ClearHistory(_) => Self::ClearHistory,
            pc::Command::Position(m) => Self::Position {
                title: TitleKey::from_proto(req(m.title, "Command.Position.title")?)?,
                episode: map_opt(m.episode, EpisodeRef::from_proto)?,
                position_s: req(m.position_s, "Command.Position.position_s")?,
                duration_s: req(m.duration_s, "Command.Position.duration_s")?,
                watch_session_id: m.watch_session_id,
                intent: opt_position_intent_in(m.intent)?,
                base_version: m.base_version,
            },
            pc::Command::Setting(m) => Self::Setting {
                key: setting_key_in(req(m.key, "Command.Setting.key")?)?,
                value: req(m.value, "Command.Setting.value")?,
            },
            pc::Command::Feedback(m) => Self::Feedback {
                title: TitleKey::from_proto(req(m.title, "Command.Feedback.title")?)?,
                event: feedback_event_in(req(m.event, "Command.Feedback.event")?)?,
            },
            pc::Command::TrailerRefused(m) => Self::TrailerRefused {
                title: TitleKey::from_proto(req(m.title, "Command.TrailerRefused.title")?)?,
            },
            pc::Command::Remind(m) => Self::Remind {
                title: TitleKey::from_proto(req(m.title, "Command.Remind.title")?)?,
                on: req(m.on, "Command.Remind.on")?,
            },
        })
    }
}

impl ProtoWire for CommandOp {
    type Proto = p::CommandOp;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::CommandOp {
            op_id: Some(self.op_id.clone()),
            age_ms: self.age_ms,
            command: Some(self.command.to_proto()?),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::command_op(&wire)?;
        Ok(Self {
            op_id: req(wire.op_id, "CommandOp.op_id")?,
            age_ms: wire.age_ms,
            command: Command::from_proto(req(wire.command, "CommandOp.command")?)?,
        })
    }
}

impl ProtoWire for CommandBatch {
    type Proto = p::CommandBatch;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::CommandBatch {
            ops: map_slice(&self.ops, CommandOp::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::command_batch(&wire)?;
        Ok(Self {
            ops: map_vec(wire.ops, CommandOp::from_proto)?,
        })
    }
}

impl ProtoWire for OpAnswer {
    type Proto = p::OpAnswer;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::OpAnswer {
            op_id: Some(self.op_id.clone()),
            outcome: Some(outcome_out(self.outcome)?),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::op_answer(&wire)?;
        Ok(Self {
            op_id: req(wire.op_id, "OpAnswer.op_id")?,
            outcome: outcome_in(req(wire.outcome, "OpAnswer.outcome")?)?,
        })
    }
}

impl ProtoWire for CommandAnswer {
    type Proto = p::CommandAnswer;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::CommandAnswer {
            answers: map_slice(&self.answers, OpAnswer::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::command_answer(&wire)?;
        Ok(Self {
            answers: map_vec(wire.answers, OpAnswer::from_proto)?,
        })
    }
}

impl ProtoWire for ListState {
    type Proto = p::ListState;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ListState {
            in_list: Some(self.in_list),
            version: Some(self.version),
            changed_at_ms: Some(self.changed_at_ms),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::list_state(&wire)?;
        Ok(Self {
            in_list: req(wire.in_list, "ListState.in_list")?,
            version: req(wire.version, "ListState.version")?,
            changed_at_ms: req(wire.changed_at_ms, "ListState.changed_at_ms")?,
        })
    }
}

impl ProtoWire for RatingState {
    type Proto = p::RatingState;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::RatingState {
            rating: self.rating.map(rating_out).transpose()?,
            version: Some(self.version),
            changed_at_ms: Some(self.changed_at_ms),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::rating_state(&wire)?;
        Ok(Self {
            rating: opt_rating_in(wire.rating)?,
            version: req(wire.version, "RatingState.version")?,
            changed_at_ms: req(wire.changed_at_ms, "RatingState.changed_at_ms")?,
        })
    }
}

impl ProtoWire for ProgressState {
    type Proto = p::ProgressState;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ProgressState {
            title: Some(self.title.to_proto()?),
            episode: map_opt_ref(self.episode.as_ref(), EpisodeRef::to_proto)?,
            position_s: Some(self.position_s),
            duration_s: Some(self.duration_s),
            completed: Some(self.completed),
            hidden: Some(self.hidden),
            version: Some(self.version),
            changed_at_ms: Some(self.changed_at_ms),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::progress_state(&wire)?;
        Ok(Self {
            title: TitleKey::from_proto(req(wire.title, "ProgressState.title")?)?,
            episode: map_opt(wire.episode, EpisodeRef::from_proto)?,
            position_s: req(wire.position_s, "ProgressState.position_s")?,
            duration_s: req(wire.duration_s, "ProgressState.duration_s")?,
            completed: req(wire.completed, "ProgressState.completed")?,
            hidden: req(wire.hidden, "ProgressState.hidden")?,
            version: req(wire.version, "ProgressState.version")?,
            changed_at_ms: req(wire.changed_at_ms, "ProgressState.changed_at_ms")?,
        })
    }
}

impl ProtoWire for Change {
    type Proto = p::Change;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        use p::change as pc;
        let arm = match self {
            Self::Title {
                title,
                list,
                rating,
            } => pc::Change::Title(pc::Title {
                title: Some(title.to_proto()?),
                list: Some(list.to_proto()?),
                rating: Some(rating.to_proto()?),
            }),
            Self::Progress { state } => pc::Change::Progress(pc::Progress {
                state: Some(state.to_proto()?),
            }),
            Self::Hidden { title } => pc::Change::Hidden(pc::Hidden {
                title: Some(title.to_proto()?),
            }),
            Self::HistoryCleared { changed_at_ms } => {
                pc::Change::HistoryCleared(pc::HistoryCleared {
                    changed_at_ms: Some(*changed_at_ms),
                })
            }
            Self::Setting { key, value } => pc::Change::Setting(pc::Setting {
                key: Some(setting_key_out(*key)?),
                value: Some(value.clone()),
            }),
            Self::Remind { title, on } => pc::Change::Remind(pc::Remind {
                title: Some(title.to_proto()?),
                on: Some(*on),
            }),
            _ => return Err(ConvertError::UnknownEnum("Change")),
        };
        Ok(p::Change { change: Some(arm) })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        use p::change as pc;
        v::change(&wire)?;
        let Some(arm) = wire.change else {
            return Ok(Self::Unknown);
        };
        Ok(match arm {
            pc::Change::Title(m) => Self::Title {
                title: TitleKey::from_proto(req(m.title, "Change.Title.title")?)?,
                list: ListState::from_proto(req(m.list, "Change.Title.list")?)?,
                rating: RatingState::from_proto(req(m.rating, "Change.Title.rating")?)?,
            },
            pc::Change::Progress(m) => Self::Progress {
                state: ProgressState::from_proto(req(m.state, "Change.Progress.state")?)?,
            },
            pc::Change::Hidden(m) => Self::Hidden {
                title: TitleKey::from_proto(req(m.title, "Change.Hidden.title")?)?,
            },
            pc::Change::HistoryCleared(m) => Self::HistoryCleared {
                changed_at_ms: req(m.changed_at_ms, "Change.HistoryCleared.changed_at_ms")?,
            },
            pc::Change::Setting(m) => Self::Setting {
                key: setting_key_in(req(m.key, "Change.Setting.key")?)?,
                value: req(m.value, "Change.Setting.value")?,
            },
            pc::Change::Remind(m) => Self::Remind {
                title: TitleKey::from_proto(req(m.title, "Change.Remind.title")?)?,
                on: req(m.on, "Change.Remind.on")?,
            },
        })
    }
}

impl ProtoWire for Changes {
    type Proto = p::Changes;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Changes {
            changes: map_slice(&self.changes, Change::to_proto)?,
            cursor: Some(self.cursor.0.clone()),
            has_more: Some(self.has_more),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::changes(&wire)?;
        Ok(Self {
            changes: map_vec(wire.changes, Change::from_proto)?,
            cursor: Cursor(req(wire.cursor, "Changes.cursor")?),
            has_more: req(wire.has_more, "Changes.has_more")?,
        })
    }
}
