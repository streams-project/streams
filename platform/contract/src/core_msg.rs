//! Messages in and out of the core. UTF-8 JSON with a contract date and a type tag.
//!
//! In: `{now_ms, mono_ms, events}`. Out: `{effects, view, next_wake_ms}`. The host performs each
//! effect and returns its result as a later event with the same id.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::account::ProfileList;
use crate::body::Body;
use crate::client::{CapabilityCard, CoreMode, DeviceClass, Form};
use crate::command::Command;
use crate::driver::{DriverCommand, DriverEvent};
use crate::error::Notice;
use crate::hello::Hello;
use crate::play::TimeWindow;
use crate::screen::ScreenName;
use crate::title::{EpisodeRef, TitleKey};
use crate::version::WireDate;

macro_rules! message_tag {
    ($(#[$meta:meta])* $name:ident, $word:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            #[default]
            $word,
        }
    };
}

message_tag!(
    /// Type tag of `CoreConfig`.
    CoreConfigTag,
    CoreConfig
);
message_tag!(
    /// Type tag of `CoreIn`.
    CoreInTag,
    CoreIn
);
message_tag!(
    /// Type tag of `CoreOut`.
    CoreOutTag,
    CoreOut
);

words! {
    /// Why an http effect got no answer. Any status at all is an answer.
    pub enum NoAnswerReason {
        Offline,
        Timeout,
        Tls,
        ClockWrong,
        Cancelled,
    }
}

words! {
    /// Methods of an http effect.
    pub enum HttpMethod as "UPPERCASE" {
        Get,
        Post,
        Put,
        Patch,
        Delete,
    }
}

words! {
    /// How an http effect may be handled.
    pub enum HttpClass {
        /// Must reach the server. The offline layer keeps it when one is present.
        Command,
        /// May be answered from a kept copy.
        Cacheable,
        /// The host performs it as it arrives.
        Plain,
    }
}

words! {
    /// Where the body of an answer goes. An answer outside 200 to 299 always comes to the core,
    /// because the core reads its error code.
    pub enum BodyTarget {
        Core,
        Screen,
    }
}

words! {
    /// Store operations. Only the offline layer uses store.
    pub enum StoreOp {
        Get,
        Put,
        Delete,
        List,
    }
}

words! {
    /// Secret operations.
    pub enum SecretOp {
        Get,
        Put,
        Delete,
    }
}

words! {
    /// Timer operations. A clear uses the id of the timer it clears.
    pub enum TimerOp {
        Set,
        Clear,
    }
}

words! {
    /// What a viewer asks of a download. An add asks again after it failed or ran out.
    pub enum DownloadOp {
        Add,
        Pause,
        Resume,
        Remove,
    }
}

words! {
    /// Where a download stands, as a screen draws it.
    pub enum DownloadState {
        Queued,
        Running,
        Paused,
        WaitingWifi,
        WaitingConnection,
        /// The device has no room for it.
        NoRoom,
        Failed,
        Done,
        Expired,
    }
}

words! {
    /// Transfer operations for the host. Files are fetched one after another, in the order their
    /// starts came. A start for a file that is whole takes its new end date and answers done. A
    /// pause keeps what has arrived.
    pub enum TransferOp {
        Start,
        Pause,
        Remove,
    }
}

words! {
    /// What the host says of one transfer.
    pub enum TransferState {
        Running,
        WaitingWifi,
        WaitingConnection,
        Done,
        /// The grant ran out before the file was whole. The core asks for another.
        Stale,
        NoRoom,
        Failed,
        /// The host holds no such file.
        Gone,
    }
}

words! {
    /// Log levels.
    pub enum LogLevel {
        Debug,
        Info,
        Warn,
        Error,
    }
}

words! {
    /// Where sign in stands.
    pub enum SessionState {
        Starting,
        SignedOut,
        SignedIn,
    }
}

words! {
    /// Where a device sign in stands.
    pub enum DeviceSignInState {
        /// Nothing is running: it was stopped, or a session opened.
        Idle,
        /// The core polls. With no `user_code` yet, a code is on its way.
        Waiting,
        /// The viewer said no on the approving screen. `Action::DeviceSignIn` starts again.
        Denied,
        /// The code ran out and a new one follows with no press.
        Expired,
        /// This server cannot do device sign in. `Action::DeviceSignIn` asks it again.
        Off,
    }
}

words! {
    /// Which account action `View.account` speaks of. Each word is an `Action` of the same name.
    pub enum AccountStep {
        SignIn,
        SendCode,
        SignInCode,
        SignUp,
        StartRecovery,
        FinishRecovery,
        Confirm,
        ApproveDevice,
        DenyDevice,
    }
}

words! {
    /// Where that action stands.
    pub enum AccountStepState {
        /// Nothing is running, and what the last one said no longer applies.
        Idle,
        Sending,
        Done,
        /// It did not go through. The reason arrives beside it as the notice of a `View` effect.
        Failed,
    }
}

words! {
    /// Why a session ended.
    pub enum EndReason {
        SignedOut,
        Everywhere,
        Refused,
        Elsewhere,
    }
}

words! {
    /// A semantic target. Each device maps it to one of its own screens.
    pub enum Target {
        Start,
        SignIn,
        Profiles,
        Home,
        KidsHome,
        Screen,
        Title,
        Watch,
        NotFound,
        Wait,
        Upgrade,
        /// Approve or refuse a device that shows a code. It needs an account, even where visitors
        /// may browse, and no profile.
        Activate,
    }
}

words! {
    /// Where the play session stands.
    pub enum PlayState {
        Resolving,
        Starting,
        Playing,
        Paused,
        Stalled,
        Switching,
        Ended,
        Failed,
    }
}

wire! {
    /// Given to `core_open`, once. The seed is the only random input the core ever gets.
    pub struct CoreConfig {
        pub contract: WireDate,
        #[serde(rename = "type")]
        pub tag: CoreConfigTag,
        pub class: DeviceClass,
        pub form: Form,
        pub mode: CoreMode,
        pub app: String,
        pub version: String,
        pub os: String,
        /// Hex digits, at least 32.
        pub seed: String,
        /// What this device can do. The core sends its hash after sign in.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub card: Option<CapabilityCard>,
        /// Asks for the offline layer. Absent, the core runs alone. The core itself never reads
        /// it; the bridge's machine does.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub layer: Option<LayerConfig>,
    }

    /// Asks `core_open` for the offline layer, as `CoreConfig.layer`.
    pub struct LayerConfig {
        /// Names this boot. It changes when monotonic time restarts.
        pub boot_id: String,
        /// The byte cap from the capability card. 0 means nothing is kept across a restart.
        pub storage_bytes: u64,
        /// True keeps the list of downloads and nothing else: pages and commands go through as
        /// they would with no layer.
        #[serde(default, skip_serializing_if = "core::ops::Not::not")]
        pub downloads_only: bool,
    }

    /// What a screen asks for.
    #[serde(tag = "action", rename_all = "snake_case")]
    #[non_exhaustive]
    pub enum Action {
        SignIn { email: String, password: String },
        SendCode { email: String },
        /// The code as it was typed. The core drops spaces and hyphens, here and in every other
        /// action that carries one.
        SignInCode { email: String, code: String },
        /// Make an account and sign in to it. `name` is the whole name in one field.
        SignUp { email: String, password: String, name: String },
        /// Ask for a code that sets a new password.
        StartRecovery { email: String },
        /// Set the new password with that code, and sign in with it.
        FinishRecovery {
            email: String,
            code: String,
            new_password: String,
        },
        /// Prove it is the account holder, with either one, before a change that asks for it.
        Confirm {
            #[serde(default, skip_serializing_if = "Option::is_none")]
            password: Option<String>,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            code: Option<String>,
        },
        /// Let the device that shows this code sign in to this account.
        ApproveDevice { user_code: String },
        DenyDevice { user_code: String },
        /// Start device sign in. The core asks for a code, polls and renews it, and the screen
        /// draws `View.device_sign_in`. While a code is live this changes nothing.
        DeviceSignIn { device_name: String },
        DeviceSignInStop,
        SignOut { everywhere: bool },
        EnterProfile {
            profile: String,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pin: Option<String>,
        },
        Play {
            title: TitleKey,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            episode: Option<EpisodeRef>,
        },
        Pause,
        Unpause,
        Seek { to_ms: u64 },
        SelectAudio { track: String },
        SelectText {
            #[serde(default, skip_serializing_if = "Option::is_none")]
            track: Option<String>,
        },
        NextSubtitleFile,
        /// Set playback speed as a percentage of normal speed (e.g. 100 = 1.0x, 150 = 1.5x).
        SetRate { percent: u32 },
        Stop,
        Command { command: Command },
        /// Send a prepared request with this session's token. The http effect takes the id of
        /// this event and its class is always plain, so whoever prepared it gets the answer
        /// under that id. Tokens stay in the core.
        Request {
            method: HttpMethod,
            path: String,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            body: Option<Body>,
        },
        /// Something asked of one download. `card` comes with an `add`.
        Download {
            op: DownloadOp,
            title: TitleKey,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            episode: Option<EpisodeRef>,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            card: Option<DownloadCard>,
        },
        /// Whether downloads move over Wi-Fi alone. True until the viewer says otherwise.
        DownloadsWifiOnly { on: bool },
        #[serde(other)]
        #[cfg_attr(feature = "schema", schemars(skip))]
        Unknown,
    }

    /// Body of an event, tagged by `type`.
    #[serde(tag = "type", rename_all = "snake_case")]
    #[non_exhaustive]
    pub enum EventBody {
        /// An http effect got an answer. Every status is data.
        HttpDone {
            status: u32,
            #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
            headers: BTreeMap<String, String>,
            /// Absent when the body went to the screen.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            body: Option<Body>,
        },
        /// An http effect got no answer at all.
        HttpFailed { reason: NoAnswerReason },
        StoreDone {
            #[serde(default, skip_serializing_if = "Option::is_none")]
            value: Option<Body>,
            #[serde(default, skip_serializing_if = "Vec::is_empty")]
            keys: Vec<String>,
        },
        SecretDone {
            #[serde(default, skip_serializing_if = "Option::is_none")]
            value: Option<Body>,
        },
        TimerFired,
        /// The host cannot perform this effect.
        Unsupported,
        /// The effect with this id was dropped.
        Cancelled,
        Suspend,
        Resume,
        Visibility { visible: bool },
        Network { online: bool },
        /// Touch, key, wheel or playing video in view.
        Activity,
        /// Another tab of this browser ended the session. The server has heard already.
        EndedElsewhere,
        /// An address or deep link to open.
        Address { address: String },
        Action { action: Action },
        /// A driver event, stamped with the generation of the open that made it.
        Driver { generation: u32, event: DriverEvent },
        /// How a file of `EffectBody::Transfer` is doing. About one a second while bytes move, and
        /// one for each file the host holds when it starts.
        Transfer {
            key: String,
            state: TransferState,
            /// Bytes on the device.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            bytes: Option<u64>,
        },
        #[serde(other)]
        #[cfg_attr(feature = "schema", schemars(skip))]
        Unknown,
    }

    /// One event. `id` is the id of the effect it answers, when it answers one.
    pub struct Event {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub id: Option<String>,
        #[serde(flatten)]
        pub body: EventBody,
    }

    /// One step of input. Every input carries wall time and monotonic time.
    pub struct CoreIn {
        pub contract: WireDate,
        #[serde(rename = "type")]
        pub tag: CoreInTag,
        /// Wall time, ms since 1970.
        pub now_ms: u64,
        /// Monotonic time, ms. Restarts at boot.
        pub mono_ms: u64,
        pub events: Vec<Event>,
    }

    /// Body of an effect, tagged by `kind`. Exactly nine kinds. Any may come back unsupported.
    #[serde(tag = "kind", rename_all = "snake_case")]
    #[non_exhaustive]
    pub enum EffectBody {
        /// A path, never an address. The host holds the base address.
        Http {
            method: HttpMethod,
            path: String,
            #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
            headers: BTreeMap<String, String>,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            body: Option<Body>,
            deadline_ms: u32,
            class: HttpClass,
            to: BodyTarget,
            /// Opaque scope of an account and profile, for kept copies.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            scope: Option<String>,
        },
        Store {
            op: StoreOp,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            key: Option<String>,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            value: Option<Body>,
        },
        Secret {
            op: SecretOp,
            name: String,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            value: Option<Body>,
        },
        Timer {
            op: TimerOp,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            after_ms: Option<u64>,
        },
        Player { command: DriverCommand },
        /// A one time notice or a kept page. Lasting state travels in `view`.
        View {
            #[serde(default, skip_serializing_if = "Option::is_none")]
            notice: Option<Notice>,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            body: Option<ScreenBody>,
        },
        Open { target: RouteTarget },
        Log {
            level: LogLevel,
            code: String,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            detail: Option<String>,
        },
        /// Move a file to this device. The host checks the size and the digest before it says
        /// done, and keeps the file until it is told to remove it.
        Transfer {
            op: TransferOp,
            key: String,
            /// With a start.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            file: Option<TransferFile>,
        },
        #[serde(other)]
        #[cfg_attr(feature = "schema", schemars(skip))]
        Unknown,
    }

    /// A page body handed to a screen. It stands in for the answer to an http effect whose
    /// body was going to the screen.
    pub struct ScreenBody {
        /// Id of the http effect this answers.
        pub request: String,
        pub body: Body,
        /// True when this copy is past its ttl and was kept for when the network is gone.
        #[serde(default)]
        pub stale: bool,
    }

    /// A file to fetch, from its grant.
    pub struct TransferFile {
        pub url: String,
        pub total_bytes: u64,
        /// SHA-256 digest as 64 lowercase hexadecimal characters.
        pub sha256: String,
        /// Wall time, ms since 1970, after which the file may not be played.
        pub expires_at_ms: u64,
        #[serde(default)]
        pub wifi_only: bool,
    }

    /// What a page already shows of a title, kept with its download so the list can be drawn with
    /// no connection.
    pub struct DownloadCard {
        pub name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub episode_name: Option<String>,
        /// A picture's address on the server.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub image: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub runtime_min: Option<u32>,
    }

    /// One download of the profile in use.
    pub struct DownloadView {
        /// Names its file at the host, and nothing else.
        pub key: String,
        pub title: TitleKey,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub episode: Option<EpisodeRef>,
        pub card: DownloadCard,
        pub state: DownloadState,
        #[serde(default)]
        pub bytes: u64,
        /// Absent until the server has said how large it is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub total_bytes: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub expires_at_ms: Option<u64>,
    }

    /// The downloads of the profile in use, in the order they were asked for.
    pub struct DownloadsView {
        #[serde(default)]
        pub items: Vec<DownloadView>,
        #[serde(default)]
        pub wifi_only: bool,
    }

    /// One effect. The result comes back as an event with this id.
    pub struct Effect {
        pub id: String,
        #[serde(flatten)]
        pub body: EffectBody,
    }

    /// What an address opens.
    pub struct RouteTarget {
        pub target: Target,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub screen: Option<ScreenName>,
        /// The genre, for the genre screen.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub genre: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub title: Option<TitleKey>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub episode: Option<EpisodeRef>,
        /// A safe address to return to after sign in.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub next: Option<String>,
        /// The code an approve address carried, as it stood in the address.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub code: Option<String>,
    }

    /// Sign in state for screens. Tokens never appear here.
    pub struct SessionView {
        pub state: SessionState,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub user_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub email: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub expires_at_ms: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub profile: Option<String>,
        /// Opaque scope of this account and profile, the same value http effects carry.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub scope: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub ended: Option<EndReason>,
    }

    /// Device sign in state for screens. A dead code is left out, so no screen can show one, and
    /// the device code has no field here.
    pub struct DeviceSignInView {
        pub state: DeviceSignInState,
        /// The screen shows this even when it shows a QR code.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub user_code: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub verification_uri: Option<String>,
        /// The same address with the code in it, for a QR code.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub verification_uri_complete: Option<String>,
        /// Seconds this code lives, counted from when it reached this view.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub expires_in: Option<u32>,
    }

    /// Where the last account action stands, so a screen can show that it is working and move on
    /// when it is done.
    pub struct AccountStepView {
        pub step: AccountStep,
        pub state: AccountStepState,
        /// Seconds until another code may be asked for, counted from when it reached this view.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub resend_in: Option<u32>,
        /// Seconds the code that was sent lives, or the proof that was given holds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub expires_in: Option<u32>,
    }

    /// True while the who is watching prompt should show.
    pub struct GateView {
        pub ask: bool,
    }

    /// Play session state for screens.
    pub struct PlayView {
        pub state: PlayState,
        pub title: TitleKey,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub episode: Option<EpisodeRef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub attempt: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub windows: Vec<TimeWindow>,
        /// Absent on the last episode, so no screen offers one that does not exist.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub next_episode: Option<EpisodeRef>,
        /// Several episodes started by themselves with nobody touching anything, so the next
        /// one waits until the viewer says they are still there.
        #[serde(default, skip_serializing_if = "core::ops::Not::not")]
        pub still_asking: bool,
        /// Server play id for direct downloads when the active attempt needs no request headers.
        #[cfg(not(target_arch = "wasm32"))]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub download_play_id: Option<String>,
        /// Playback speed as a percentage of normal speed; absent when 100 (1.0x).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub rate_percent: Option<u32>,
        /// Sidecar subtitle files discovered from `/v1/subtitles` for this title/episode.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub subtitles: Option<crate::play::SubtitleList>,
        /// Currently selected sidecar subtitle file id (from `subtitles`), cycled by `NextSubtitleFile`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub active_subtitle_file: Option<String>,
    }

    /// Changed screen state. A part that is absent did not change.
    #[derive(Default)]
    pub struct View {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub session: Option<SessionView>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub device_sign_in: Option<DeviceSignInView>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub route: Option<RouteTarget>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub gate: Option<GateView>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub play: Option<PlayView>,
        /// The account's profiles, for the picker. No PIN is ever held here.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub profiles: Option<ProfileList>,
        /// The last hello read, so a screen takes limits and features from one place.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub hello: Option<Hello>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub account: Option<AccountStepView>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub downloads: Option<DownloadsView>,
    }

    /// One step of output.
    pub struct CoreOut {
        pub contract: WireDate,
        #[serde(rename = "type")]
        pub tag: CoreOutTag,
        pub effects: Vec<Effect>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub view: Option<View>,
        /// Monotonic time at which the host steps the core again. Absent means no wake.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub next_wake_ms: Option<u64>,
        /// Ids of in events of a type this core does not know.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub unsupported: Vec<String>,
    }

    /// `POST /v1/core/step`. `config` is sent on the first step of a hosted session.
    pub struct HostedStep {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub config: Option<CoreConfig>,
        pub input: CoreIn,
    }
}
