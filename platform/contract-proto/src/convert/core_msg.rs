//! `contract.v1` core boundary conversions (`CoreConfig`, `CoreIn`, `CoreOut`, `HostedStep`).

use contract::account::ProfileList;
use contract::client::CapabilityCard;
use contract::command::Command;
use contract::core_msg::{
    AccountStepView, Action, CoreConfig, CoreConfigTag, CoreIn, CoreInTag, CoreOut, CoreOutTag,
    DeviceSignInView, DownloadCard, DownloadView, DownloadsView, Effect, EffectBody, Event,
    EventBody, GateView, HostedStep, LayerConfig, PlayView, RouteTarget, ScreenBody, SessionView,
    TransferFile, View,
};
use contract::driver::{DriverCommand, DriverEvent};
use contract::error::Notice;
use contract::hello::Hello;
use contract::play::TimeWindow;
use contract::version::WireDate;
use contract::{Body, EpisodeRef, TitleKey};

use crate::contract as p;
use crate::convert::common::{
    account_step_in, account_step_out, account_step_state_in, account_step_state_out,
    body_target_in, body_target_out, core_mode_in, core_mode_out, device_class_in,
    device_class_out, device_sign_in_state_in, device_sign_in_state_out, download_op_in,
    download_op_out, download_state_in, download_state_out, end_reason_out, form_in, form_out,
    http_class_in, http_class_out, http_method_in, http_method_out, log_level_in, log_level_out,
    no_answer_reason_in, no_answer_reason_out, opt_end_reason_in, opt_screen_name_in,
    play_state_in, play_state_out, screen_name_out, secret_op_in, secret_op_out, session_state_in,
    session_state_out, store_op_in, store_op_out, target_in, target_out, timer_op_in, timer_op_out,
    transfer_op_in, transfer_op_out, transfer_state_in, transfer_state_out,
};
use crate::convert::{ConvertError, ProtoWire, map_opt, map_opt_ref, map_slice, map_vec, req};
use crate::validate as v;

impl ProtoWire for CoreConfig {
    type Proto = p::CoreConfig;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::CoreConfig {
            contract: Some(self.contract.to_proto()?),
            class: Some(device_class_out(self.class)?),
            form: Some(form_out(self.form)?),
            mode: Some(core_mode_out(self.mode)?),
            app: Some(self.app.clone()),
            version: Some(self.version.clone()),
            os: Some(self.os.clone()),
            seed: Some(self.seed.clone()),
            card: map_opt_ref(self.card.as_ref(), CapabilityCard::to_proto)?,
            layer: map_opt_ref(self.layer.as_ref(), LayerConfig::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::core_config(&wire)?;
        Ok(Self {
            contract: WireDate::from_proto(req(wire.contract, "CoreConfig.contract")?)?,
            tag: CoreConfigTag::CoreConfig,
            class: device_class_in(req(wire.class, "CoreConfig.class")?)?,
            form: form_in(req(wire.form, "CoreConfig.form")?)?,
            mode: core_mode_in(req(wire.mode, "CoreConfig.mode")?)?,
            app: req(wire.app, "CoreConfig.app")?,
            version: req(wire.version, "CoreConfig.version")?,
            os: req(wire.os, "CoreConfig.os")?,
            seed: req(wire.seed, "CoreConfig.seed")?,
            card: map_opt(wire.card, CapabilityCard::from_proto)?,
            layer: map_opt(wire.layer, LayerConfig::from_proto)?,
        })
    }
}

impl ProtoWire for LayerConfig {
    type Proto = p::LayerConfig;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::LayerConfig {
            boot_id: Some(self.boot_id.clone()),
            storage_bytes: Some(self.storage_bytes),
            downloads_only: self.downloads_only,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::layer_config(&wire)?;
        Ok(Self {
            boot_id: req(wire.boot_id, "LayerConfig.boot_id")?,
            storage_bytes: req(wire.storage_bytes, "LayerConfig.storage_bytes")?,
            downloads_only: wire.downloads_only,
        })
    }
}

impl ProtoWire for Action {
    type Proto = p::Action;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        use p::action as pa;
        let action = match self {
            Self::SignIn { email, password } => pa::Action::SignIn(pa::SignIn {
                email: Some(email.clone()),
                password: Some(password.clone()),
            }),
            Self::SendCode { email } => pa::Action::SendCode(pa::SendCode {
                email: Some(email.clone()),
            }),
            Self::SignInCode { email, code } => pa::Action::SignInCode(pa::SignInCode {
                email: Some(email.clone()),
                code: Some(code.clone()),
            }),
            Self::DeviceSignIn { device_name } => pa::Action::DeviceSignIn(pa::DeviceSignIn {
                device_name: Some(device_name.clone()),
            }),
            Self::DeviceSignInStop => pa::Action::DeviceSignInStop(pa::DeviceSignInStop {}),
            Self::SignOut { everywhere } => pa::Action::SignOut(pa::SignOut {
                everywhere: Some(*everywhere),
            }),
            Self::EnterProfile { profile, pin } => pa::Action::EnterProfile(pa::EnterProfile {
                profile: Some(profile.clone()),
                pin: pin.clone(),
            }),
            Self::Play { title, episode } => pa::Action::Play(pa::Play {
                title: Some(title.to_proto()?),
                episode: map_opt_ref(episode.as_ref(), EpisodeRef::to_proto)?,
            }),
            Self::Pause => pa::Action::Pause(pa::Pause {}),
            Self::Unpause => pa::Action::Unpause(pa::Unpause {}),
            Self::Seek { to_ms } => pa::Action::Seek(pa::Seek {
                to_ms: Some(*to_ms),
            }),
            Self::SelectAudio { track } => pa::Action::SelectAudio(pa::SelectAudio {
                track: Some(track.clone()),
            }),
            Self::SelectText { track } => pa::Action::SelectText(pa::SelectText {
                track: track.clone(),
            }),
            Self::NextSubtitleFile => pa::Action::NextSubtitleFile(pa::NextSubtitleFile {}),
            Self::SetRate { percent } => pa::Action::SetRate(pa::SetRate {
                percent: Some(*percent),
            }),
            Self::SignUp {
                email,
                password,
                name,
            } => pa::Action::SignUp(pa::SignUp {
                email: Some(email.clone()),
                password: Some(password.clone()),
                name: Some(name.clone()),
            }),
            Self::StartRecovery { email } => pa::Action::StartRecovery(pa::StartRecovery {
                email: Some(email.clone()),
            }),
            Self::FinishRecovery {
                email,
                code,
                new_password,
            } => pa::Action::FinishRecovery(pa::FinishRecovery {
                email: Some(email.clone()),
                code: Some(code.clone()),
                new_password: Some(new_password.clone()),
            }),
            Self::Confirm { password, code } => pa::Action::Confirm(pa::Confirm {
                password: password.clone(),
                code: code.clone(),
            }),
            Self::ApproveDevice { user_code } => pa::Action::ApproveDevice(pa::ApproveDevice {
                user_code: Some(user_code.clone()),
            }),
            Self::DenyDevice { user_code } => pa::Action::DenyDevice(pa::DenyDevice {
                user_code: Some(user_code.clone()),
            }),
            Self::Stop => pa::Action::Stop(pa::Stop {}),
            Self::Command { command } => pa::Action::Command(pa::CommandAction {
                command: Some(command.to_proto()?),
            }),
            Self::Request { method, path, body } => pa::Action::Request(pa::Request {
                method: Some(http_method_out(*method)?),
                path: Some(path.clone()),
                body: body.as_ref().map(|b| b.0.clone()),
            }),
            Self::Download {
                op,
                title,
                episode,
                card,
            } => pa::Action::Download(pa::Download {
                op: Some(download_op_out(*op)?),
                title: Some(title.to_proto()?),
                episode: map_opt_ref(episode.as_ref(), EpisodeRef::to_proto)?,
                card: map_opt_ref(card.as_ref(), DownloadCard::to_proto)?,
            }),
            Self::DownloadsWifiOnly { on } => {
                pa::Action::DownloadsWifiOnly(pa::DownloadsWifiOnly { on: Some(*on) })
            }
            _ => return Err(ConvertError::UnknownEnum("Action")),
        };
        Ok(p::Action {
            action: Some(action),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        use p::action as pa;
        v::action(&wire)?;
        let Some(action) = wire.action else {
            return Ok(Self::Unknown);
        };
        Ok(match action {
            pa::Action::SignIn(m) => Self::SignIn {
                email: req(m.email, "Action.SignIn.email")?,
                password: req(m.password, "Action.SignIn.password")?,
            },
            pa::Action::SendCode(m) => Self::SendCode {
                email: req(m.email, "Action.SendCode.email")?,
            },
            pa::Action::SignInCode(m) => Self::SignInCode {
                email: req(m.email, "Action.SignInCode.email")?,
                code: req(m.code, "Action.SignInCode.code")?,
            },
            pa::Action::DeviceSignIn(m) => Self::DeviceSignIn {
                device_name: req(m.device_name, "Action.DeviceSignIn.device_name")?,
            },
            pa::Action::DeviceSignInStop(_) => Self::DeviceSignInStop,
            pa::Action::SignOut(m) => Self::SignOut {
                everywhere: req(m.everywhere, "Action.SignOut.everywhere")?,
            },
            pa::Action::EnterProfile(m) => Self::EnterProfile {
                profile: req(m.profile, "Action.EnterProfile.profile")?,
                pin: m.pin,
            },
            pa::Action::Play(m) => Self::Play {
                title: TitleKey::from_proto(req(m.title, "Action.Play.title")?)?,
                episode: map_opt(m.episode, EpisodeRef::from_proto)?,
            },
            pa::Action::Pause(_) => Self::Pause,
            pa::Action::Unpause(_) => Self::Unpause,
            pa::Action::Seek(m) => Self::Seek {
                to_ms: req(m.to_ms, "Action.Seek.to_ms")?,
            },
            pa::Action::SelectAudio(m) => Self::SelectAudio {
                track: req(m.track, "Action.SelectAudio.track")?,
            },
            pa::Action::SelectText(m) => Self::SelectText { track: m.track },
            pa::Action::NextSubtitleFile(_) => Self::NextSubtitleFile,
            pa::Action::SetRate(m) => Self::SetRate {
                percent: req(m.percent, "Action.SetRate.percent")?,
            },
            pa::Action::SignUp(m) => Self::SignUp {
                email: req(m.email, "Action.SignUp.email")?,
                password: req(m.password, "Action.SignUp.password")?,
                name: req(m.name, "Action.SignUp.name")?,
            },
            pa::Action::StartRecovery(m) => Self::StartRecovery {
                email: req(m.email, "Action.StartRecovery.email")?,
            },
            pa::Action::FinishRecovery(m) => Self::FinishRecovery {
                email: req(m.email, "Action.FinishRecovery.email")?,
                code: req(m.code, "Action.FinishRecovery.code")?,
                new_password: req(m.new_password, "Action.FinishRecovery.new_password")?,
            },
            pa::Action::Confirm(m) => Self::Confirm {
                password: m.password,
                code: m.code,
            },
            pa::Action::ApproveDevice(m) => Self::ApproveDevice {
                user_code: req(m.user_code, "Action.ApproveDevice.user_code")?,
            },
            pa::Action::DenyDevice(m) => Self::DenyDevice {
                user_code: req(m.user_code, "Action.DenyDevice.user_code")?,
            },
            pa::Action::Stop(_) => Self::Stop,
            pa::Action::Command(m) => Self::Command {
                command: Command::from_proto(req(m.command, "Action.Command.command")?)?,
            },
            pa::Action::Request(m) => Self::Request {
                method: http_method_in(req(m.method, "Action.Request.method")?)?,
                path: req(m.path, "Action.Request.path")?,
                body: m.body.map(Body),
            },
            pa::Action::Download(m) => Self::Download {
                op: download_op_in(req(m.op, "Action.Download.op")?)?,
                title: TitleKey::from_proto(req(m.title, "Action.Download.title")?)?,
                episode: map_opt(m.episode, EpisodeRef::from_proto)?,
                card: map_opt(m.card, DownloadCard::from_proto)?,
            },
            pa::Action::DownloadsWifiOnly(m) => Self::DownloadsWifiOnly {
                on: req(m.on, "Action.DownloadsWifiOnly.on")?,
            },
        })
    }
}

impl ProtoWire for Event {
    type Proto = p::Event;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        use p::event as pe;
        let body = match &self.body {
            EventBody::HttpDone {
                status,
                headers,
                body,
            } => pe::Body::HttpDone(pe::HttpDone {
                status: Some(*status),
                headers: headers.clone(),
                body: body.as_ref().map(|b| b.0.clone()),
            }),
            EventBody::HttpFailed { reason } => pe::Body::HttpFailed(pe::HttpFailed {
                reason: Some(no_answer_reason_out(*reason)?),
            }),
            EventBody::StoreDone { value, keys } => pe::Body::StoreDone(pe::StoreDone {
                value: value.as_ref().map(|v| v.0.clone()),
                keys: keys.clone(),
            }),
            EventBody::SecretDone { value } => pe::Body::SecretDone(pe::SecretDone {
                value: value.as_ref().map(|v| v.0.clone()),
            }),
            EventBody::TimerFired => pe::Body::TimerFired(pe::TimerFired {}),
            EventBody::Unsupported => pe::Body::Unsupported(pe::Unsupported {}),
            EventBody::Cancelled => pe::Body::Cancelled(pe::Cancelled {}),
            EventBody::Suspend => pe::Body::Suspend(pe::Suspend {}),
            EventBody::Resume => pe::Body::Resume(pe::Resume {}),
            EventBody::Visibility { visible } => pe::Body::Visibility(pe::Visibility {
                visible: Some(*visible),
            }),
            EventBody::Network { online } => pe::Body::Network(pe::Network {
                online: Some(*online),
            }),
            EventBody::Activity => pe::Body::Activity(pe::Activity {}),
            EventBody::EndedElsewhere => pe::Body::EndedElsewhere(pe::EndedElsewhere {}),
            EventBody::Address { address } => pe::Body::Address(pe::Address {
                address: Some(address.clone()),
            }),
            EventBody::Action { action } => pe::Body::Action(pe::ActionEvent {
                action: Some(action.to_proto()?),
            }),
            EventBody::Driver { generation, event } => pe::Body::Driver(pe::Driver {
                generation: Some(*generation),
                event: Some(event.to_proto()?),
            }),
            EventBody::Transfer { key, state, bytes } => pe::Body::Transfer(pe::Transfer {
                key: Some(key.clone()),
                state: Some(transfer_state_out(*state)?),
                bytes: *bytes,
            }),
            _ => return Err(ConvertError::UnknownEnum("EventBody")),
        };
        Ok(p::Event {
            id: self.id.clone(),
            body: Some(body),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        use p::event as pe;
        v::event(&wire)?;
        let body = match wire.body {
            None => EventBody::Unknown,
            Some(pe::Body::HttpDone(m)) => EventBody::HttpDone {
                status: req(m.status, "Event.HttpDone.status")?,
                headers: m.headers,
                body: m.body.map(Body),
            },
            Some(pe::Body::HttpFailed(m)) => EventBody::HttpFailed {
                reason: no_answer_reason_in(req(m.reason, "Event.HttpFailed.reason")?)?,
            },
            Some(pe::Body::StoreDone(m)) => EventBody::StoreDone {
                value: m.value.map(Body),
                keys: m.keys,
            },
            Some(pe::Body::SecretDone(m)) => EventBody::SecretDone {
                value: m.value.map(Body),
            },
            Some(pe::Body::TimerFired(_)) => EventBody::TimerFired,
            Some(pe::Body::Unsupported(_)) => EventBody::Unsupported,
            Some(pe::Body::Cancelled(_)) => EventBody::Cancelled,
            Some(pe::Body::Suspend(_)) => EventBody::Suspend,
            Some(pe::Body::Resume(_)) => EventBody::Resume,
            Some(pe::Body::Visibility(m)) => EventBody::Visibility {
                visible: req(m.visible, "Event.Visibility.visible")?,
            },
            Some(pe::Body::Network(m)) => EventBody::Network {
                online: req(m.online, "Event.Network.online")?,
            },
            Some(pe::Body::Activity(_)) => EventBody::Activity,
            Some(pe::Body::EndedElsewhere(_)) => EventBody::EndedElsewhere,
            Some(pe::Body::Address(m)) => EventBody::Address {
                address: req(m.address, "Event.Address.address")?,
            },
            Some(pe::Body::Action(m)) => EventBody::Action {
                action: Action::from_proto(req(m.action, "Event.Action.action")?)?,
            },
            Some(pe::Body::Driver(m)) => EventBody::Driver {
                generation: req(m.generation, "Event.Driver.generation")?,
                event: DriverEvent::from_proto(req(m.event, "Event.Driver.event")?)?,
            },
            Some(pe::Body::Transfer(m)) => EventBody::Transfer {
                key: req(m.key, "Event.Transfer.key")?,
                state: transfer_state_in(req(m.state, "Event.Transfer.state")?)?,
                bytes: m.bytes,
            },
        };
        Ok(Self { id: wire.id, body })
    }
}

impl ProtoWire for CoreIn {
    type Proto = p::CoreIn;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::CoreIn {
            contract: Some(self.contract.to_proto()?),
            now_ms: Some(self.now_ms),
            mono_ms: Some(self.mono_ms),
            events: map_slice(&self.events, Event::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::core_in(&wire)?;
        Ok(Self {
            contract: WireDate::from_proto(req(wire.contract, "CoreIn.contract")?)?,
            tag: CoreInTag::CoreIn,
            now_ms: req(wire.now_ms, "CoreIn.now_ms")?,
            mono_ms: req(wire.mono_ms, "CoreIn.mono_ms")?,
            events: map_vec(wire.events, Event::from_proto)?,
        })
    }
}

impl ProtoWire for ScreenBody {
    type Proto = p::ScreenBody;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ScreenBody {
            request: Some(self.request.clone()),
            body: Some(self.body.0.clone()),
            stale: self.stale,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::screen_body(&wire)?;
        Ok(Self {
            request: req(wire.request, "ScreenBody.request")?,
            body: Body(req(wire.body, "ScreenBody.body")?),
            stale: wire.stale,
        })
    }
}

impl ProtoWire for RouteTarget {
    type Proto = p::RouteTarget;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::RouteTarget {
            target: Some(target_out(self.target)?),
            screen: self.screen.map(screen_name_out).transpose()?,
            genre: self.genre.clone(),
            title: map_opt_ref(self.title.as_ref(), TitleKey::to_proto)?,
            episode: map_opt_ref(self.episode.as_ref(), EpisodeRef::to_proto)?,
            next: self.next.clone(),
            code: self.code.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::route_target(&wire)?;
        Ok(Self {
            target: target_in(req(wire.target, "RouteTarget.target")?)?,
            screen: opt_screen_name_in(wire.screen)?,
            genre: wire.genre,
            title: map_opt(wire.title, TitleKey::from_proto)?,
            episode: map_opt(wire.episode, EpisodeRef::from_proto)?,
            next: wire.next,
            code: wire.code,
        })
    }
}

impl ProtoWire for Effect {
    type Proto = p::Effect;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        use p::effect as pe;
        let body = match &self.body {
            EffectBody::Http {
                method,
                path,
                headers,
                body,
                deadline_ms,
                class,
                to,
                scope,
            } => pe::Body::Http(pe::Http {
                method: Some(http_method_out(*method)?),
                path: Some(path.clone()),
                headers: headers.clone(),
                body: body.as_ref().map(|b| b.0.clone()),
                deadline_ms: Some(*deadline_ms),
                class: Some(http_class_out(*class)?),
                to: Some(body_target_out(*to)?),
                scope: scope.clone(),
            }),
            EffectBody::Store { op, key, value } => pe::Body::Store(pe::Store {
                op: Some(store_op_out(*op)?),
                key: key.clone(),
                value: value.as_ref().map(|v| v.0.clone()),
            }),
            EffectBody::Secret { op, name, value } => pe::Body::Secret(pe::Secret {
                op: Some(secret_op_out(*op)?),
                name: Some(name.clone()),
                value: value.as_ref().map(|v| v.0.clone()),
            }),
            EffectBody::Timer { op, after_ms } => pe::Body::Timer(pe::Timer {
                op: Some(timer_op_out(*op)?),
                after_ms: *after_ms,
            }),
            EffectBody::Player { command } => pe::Body::Player(pe::Player {
                command: Some(command.to_proto()?),
            }),
            EffectBody::View { notice, body } => pe::Body::View(pe::ViewEffect {
                notice: map_opt_ref(notice.as_ref(), Notice::to_proto)?,
                body: map_opt_ref(body.as_ref(), ScreenBody::to_proto)?,
            }),
            EffectBody::Open { target } => pe::Body::Open(pe::Open {
                target: Some(target.to_proto()?),
            }),
            EffectBody::Log {
                level,
                code,
                detail,
            } => pe::Body::Log(pe::Log {
                level: Some(log_level_out(*level)?),
                code: Some(code.clone()),
                detail: detail.clone(),
            }),
            EffectBody::Transfer { op, key, file } => pe::Body::Transfer(pe::Transfer {
                op: Some(transfer_op_out(*op)?),
                key: Some(key.clone()),
                file: map_opt_ref(file.as_ref(), TransferFile::to_proto)?,
            }),
            _ => return Err(ConvertError::UnknownEnum("EffectBody")),
        };
        Ok(p::Effect {
            id: Some(self.id.clone()),
            body: Some(body),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        use p::effect as pe;
        v::effect(&wire)?;
        let id = req(wire.id, "Effect.id")?;
        let body = match wire.body {
            None => EffectBody::Unknown,
            Some(pe::Body::Http(m)) => EffectBody::Http {
                method: http_method_in(req(m.method, "Effect.Http.method")?)?,
                path: req(m.path, "Effect.Http.path")?,
                headers: m.headers,
                body: m.body.map(Body),
                deadline_ms: req(m.deadline_ms, "Effect.Http.deadline_ms")?,
                class: http_class_in(req(m.class, "Effect.Http.class")?)?,
                to: body_target_in(req(m.to, "Effect.Http.to")?)?,
                scope: m.scope,
            },
            Some(pe::Body::Store(m)) => EffectBody::Store {
                op: store_op_in(req(m.op, "Effect.Store.op")?)?,
                key: m.key,
                value: m.value.map(Body),
            },
            Some(pe::Body::Secret(m)) => EffectBody::Secret {
                op: secret_op_in(req(m.op, "Effect.Secret.op")?)?,
                name: req(m.name, "Effect.Secret.name")?,
                value: m.value.map(Body),
            },
            Some(pe::Body::Timer(m)) => EffectBody::Timer {
                op: timer_op_in(req(m.op, "Effect.Timer.op")?)?,
                after_ms: m.after_ms,
            },
            Some(pe::Body::Player(m)) => EffectBody::Player {
                command: DriverCommand::from_proto(req(m.command, "Effect.Player.command")?)?,
            },
            Some(pe::Body::View(m)) => EffectBody::View {
                notice: map_opt(m.notice, Notice::from_proto)?,
                body: map_opt(m.body, ScreenBody::from_proto)?,
            },
            Some(pe::Body::Open(m)) => EffectBody::Open {
                target: RouteTarget::from_proto(req(m.target, "Effect.Open.target")?)?,
            },
            Some(pe::Body::Log(m)) => EffectBody::Log {
                level: log_level_in(req(m.level, "Effect.Log.level")?)?,
                code: req(m.code, "Effect.Log.code")?,
                detail: m.detail,
            },
            Some(pe::Body::Transfer(m)) => EffectBody::Transfer {
                op: transfer_op_in(req(m.op, "Effect.Transfer.op")?)?,
                key: req(m.key, "Effect.Transfer.key")?,
                file: map_opt(m.file, TransferFile::from_proto)?,
            },
        };
        Ok(Self { id, body })
    }
}

impl ProtoWire for SessionView {
    type Proto = p::SessionView;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::SessionView {
            state: Some(session_state_out(self.state)?),
            user_id: self.user_id.clone(),
            email: self.email.clone(),
            expires_at_ms: self.expires_at_ms,
            profile: self.profile.clone(),
            scope: self.scope.clone(),
            ended: self.ended.map(end_reason_out).transpose()?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::session_view(&wire)?;
        Ok(Self {
            state: session_state_in(req(wire.state, "SessionView.state")?)?,
            user_id: wire.user_id,
            email: wire.email,
            expires_at_ms: wire.expires_at_ms,
            profile: wire.profile,
            scope: wire.scope,
            ended: opt_end_reason_in(wire.ended)?,
        })
    }
}

impl ProtoWire for DeviceSignInView {
    type Proto = p::DeviceSignInView;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DeviceSignInView {
            state: Some(device_sign_in_state_out(self.state)?),
            user_code: self.user_code.clone(),
            verification_uri: self.verification_uri.clone(),
            verification_uri_complete: self.verification_uri_complete.clone(),
            expires_in: self.expires_in,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::device_sign_in_view(&wire)?;
        Ok(Self {
            state: device_sign_in_state_in(req(wire.state, "DeviceSignInView.state")?)?,
            user_code: wire.user_code,
            verification_uri: wire.verification_uri,
            verification_uri_complete: wire.verification_uri_complete,
            expires_in: wire.expires_in,
        })
    }
}

impl ProtoWire for AccountStepView {
    type Proto = p::AccountStepView;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::AccountStepView {
            step: Some(account_step_out(self.step)?),
            state: Some(account_step_state_out(self.state)?),
            resend_in: self.resend_in,
            expires_in: self.expires_in,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::account_step_view(&wire)?;
        Ok(Self {
            step: account_step_in(req(wire.step, "AccountStepView.step")?)?,
            state: account_step_state_in(req(wire.state, "AccountStepView.state")?)?,
            resend_in: wire.resend_in,
            expires_in: wire.expires_in,
        })
    }
}

impl ProtoWire for GateView {
    type Proto = p::GateView;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::GateView {
            ask: Some(self.ask),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::gate_view(&wire)?;
        Ok(Self {
            ask: req(wire.ask, "GateView.ask")?,
        })
    }
}

impl ProtoWire for PlayView {
    type Proto = p::PlayView;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::PlayView {
            state: Some(play_state_out(self.state)?),
            title: Some(self.title.to_proto()?),
            episode: map_opt_ref(self.episode.as_ref(), EpisodeRef::to_proto)?,
            attempt: self.attempt.clone(),
            windows: map_slice(&self.windows, TimeWindow::to_proto)?,
            next_episode: map_opt_ref(self.next_episode.as_ref(), EpisodeRef::to_proto)?,
            still_asking: self.still_asking,
            #[cfg(not(target_arch = "wasm32"))]
            download_play_id: self.download_play_id.clone(),
            #[cfg(target_arch = "wasm32")]
            download_play_id: None,
            rate_percent: self.rate_percent,
            subtitles: map_opt_ref(
                self.subtitles.as_ref(),
                contract::play::SubtitleList::to_proto,
            )?,
            active_subtitle_file: self.active_subtitle_file.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::play_view(&wire)?;
        Ok(Self {
            state: play_state_in(req(wire.state, "PlayView.state")?)?,
            title: TitleKey::from_proto(req(wire.title, "PlayView.title")?)?,
            episode: map_opt(wire.episode, EpisodeRef::from_proto)?,
            attempt: wire.attempt,
            windows: map_vec(wire.windows, TimeWindow::from_proto)?,
            next_episode: map_opt(wire.next_episode, EpisodeRef::from_proto)?,
            still_asking: wire.still_asking,
            #[cfg(not(target_arch = "wasm32"))]
            download_play_id: wire.download_play_id,
            rate_percent: wire.rate_percent,
            subtitles: map_opt(wire.subtitles, contract::play::SubtitleList::from_proto)?,
            active_subtitle_file: wire.active_subtitle_file,
        })
    }
}

impl ProtoWire for TransferFile {
    type Proto = p::TransferFile;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::TransferFile {
            url: Some(self.url.clone()),
            total_bytes: Some(self.total_bytes),
            sha256: Some(self.sha256.clone()),
            expires_at_ms: Some(self.expires_at_ms),
            wifi_only: self.wifi_only,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::transfer_file(&wire)?;
        Ok(Self {
            url: req(wire.url, "TransferFile.url")?,
            total_bytes: req(wire.total_bytes, "TransferFile.total_bytes")?,
            sha256: req(wire.sha256, "TransferFile.sha256")?,
            expires_at_ms: req(wire.expires_at_ms, "TransferFile.expires_at_ms")?,
            wifi_only: wire.wifi_only,
        })
    }
}

impl ProtoWire for DownloadCard {
    type Proto = p::DownloadCard;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DownloadCard {
            name: Some(self.name.clone()),
            episode_name: self.episode_name.clone(),
            image: self.image.clone(),
            runtime_min: self.runtime_min,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::download_card(&wire)?;
        Ok(Self {
            name: req(wire.name, "DownloadCard.name")?,
            episode_name: wire.episode_name,
            image: wire.image,
            runtime_min: wire.runtime_min,
        })
    }
}

impl ProtoWire for DownloadView {
    type Proto = p::DownloadView;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DownloadView {
            key: Some(self.key.clone()),
            title: Some(self.title.to_proto()?),
            episode: map_opt_ref(self.episode.as_ref(), EpisodeRef::to_proto)?,
            card: Some(self.card.to_proto()?),
            state: Some(download_state_out(self.state)?),
            bytes: self.bytes,
            total_bytes: self.total_bytes,
            expires_at_ms: self.expires_at_ms,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::download_view(&wire)?;
        Ok(Self {
            key: req(wire.key, "DownloadView.key")?,
            title: TitleKey::from_proto(req(wire.title, "DownloadView.title")?)?,
            episode: map_opt(wire.episode, EpisodeRef::from_proto)?,
            card: DownloadCard::from_proto(req(wire.card, "DownloadView.card")?)?,
            state: download_state_in(req(wire.state, "DownloadView.state")?)?,
            bytes: wire.bytes,
            total_bytes: wire.total_bytes,
            expires_at_ms: wire.expires_at_ms,
        })
    }
}

impl ProtoWire for DownloadsView {
    type Proto = p::DownloadsView;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::DownloadsView {
            items: map_slice(&self.items, DownloadView::to_proto)?,
            wifi_only: self.wifi_only,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::downloads_view(&wire)?;
        Ok(Self {
            items: map_vec(wire.items, DownloadView::from_proto)?,
            wifi_only: wire.wifi_only,
        })
    }
}

impl ProtoWire for View {
    type Proto = p::View;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::View {
            session: map_opt_ref(self.session.as_ref(), SessionView::to_proto)?,
            device_sign_in: map_opt_ref(self.device_sign_in.as_ref(), DeviceSignInView::to_proto)?,
            route: map_opt_ref(self.route.as_ref(), RouteTarget::to_proto)?,
            gate: map_opt_ref(self.gate.as_ref(), GateView::to_proto)?,
            play: map_opt_ref(self.play.as_ref(), PlayView::to_proto)?,
            profiles: map_opt_ref(self.profiles.as_ref(), ProfileList::to_proto)?,
            hello: map_opt_ref(self.hello.as_ref(), Hello::to_proto)?,
            account: map_opt_ref(self.account.as_ref(), AccountStepView::to_proto)?,
            downloads: map_opt_ref(self.downloads.as_ref(), DownloadsView::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::view(&wire)?;
        Ok(Self {
            session: map_opt(wire.session, SessionView::from_proto)?,
            device_sign_in: map_opt(wire.device_sign_in, DeviceSignInView::from_proto)?,
            route: map_opt(wire.route, RouteTarget::from_proto)?,
            gate: map_opt(wire.gate, GateView::from_proto)?,
            play: map_opt(wire.play, PlayView::from_proto)?,
            profiles: map_opt(wire.profiles, ProfileList::from_proto)?,
            hello: map_opt(wire.hello, Hello::from_proto)?,
            account: map_opt(wire.account, AccountStepView::from_proto)?,
            downloads: map_opt(wire.downloads, DownloadsView::from_proto)?,
        })
    }
}

impl ProtoWire for CoreOut {
    type Proto = p::CoreOut;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::CoreOut {
            contract: Some(self.contract.to_proto()?),
            effects: map_slice(&self.effects, Effect::to_proto)?,
            view: map_opt_ref(self.view.as_ref(), View::to_proto)?,
            next_wake_ms: self.next_wake_ms,
            unsupported: self.unsupported.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::core_out(&wire)?;
        Ok(Self {
            contract: WireDate::from_proto(req(wire.contract, "CoreOut.contract")?)?,
            tag: CoreOutTag::CoreOut,
            effects: map_vec(wire.effects, Effect::from_proto)?,
            view: map_opt(wire.view, View::from_proto)?,
            next_wake_ms: wire.next_wake_ms,
            unsupported: wire.unsupported,
        })
    }
}

impl ProtoWire for HostedStep {
    type Proto = p::HostedStep;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HostedStep {
            config: map_opt_ref(self.config.as_ref(), CoreConfig::to_proto)?,
            input: Some(self.input.to_proto()?),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::hosted_step(&wire)?;
        Ok(Self {
            config: map_opt(wire.config, CoreConfig::from_proto)?,
            input: CoreIn::from_proto(req(wire.input, "HostedStep.input")?)?,
        })
    }
}
