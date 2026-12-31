//! Shared scalars, wrappers, and enum conversions.

use alloc::format;
use alloc::string::String;

use contract::account::DevicePoll;
use contract::client::{CoreMode, DeviceClass, Form, InputKind};
use contract::command::{FeedbackEvent, Outcome, SettingKey};
use contract::core_msg::{
    AccountStep, AccountStepState, BodyTarget, DeviceSignInState, DownloadOp, DownloadState,
    EndReason, HttpClass, HttpMethod, LogLevel, NoAnswerReason, PlayState, SecretOp, SessionState,
    StoreOp, Target, TimerOp, TransferOp, TransferState,
};
use contract::driver::{ErrorClass, KeySystem};
use contract::error::{ErrorCode, Notice};
use contract::finder::{CacheScope, FindOutcome};
use contract::hello::{ServiceState, TextDirection};
use contract::help::HelpBlockKind;
use contract::notification::NoticeKind;
use contract::play::{AttemptKind, PlayEventName, WindowKind};
use contract::screen::{
    AgeTone, BadgeKind, CalendarDay, GateLineKind, ImageRole, RefreshTrigger, ScreenName,
    SectionKind,
};
use contract::version::{VersionRange, WireDate};
use contract::{EpisodeRef, Rating, TitleKey, TitleKind};

use crate::contract as p;
use crate::convert::{ConvertError, ProtoWire, req};
use crate::validate as v;

// ---------------------------------------------------------------------------
// Open enum bidirectional macros
// ---------------------------------------------------------------------------

macro_rules! open_enum {
    ($in_fn:ident, $opt_in_fn:ident, $out_fn:ident, $proto:ident, $domain:ident, $($variant:ident),+ $(,)?) => {
        pub(crate) fn $in_fn(value: i32) -> Result<$domain, ConvertError> {
            match p::$proto::try_from(value) {
                $(Ok(p::$proto::$variant) => Ok($domain::$variant),)+
                Ok(p::$proto::Unspecified) => Err(ConvertError::InvalidField(stringify!($proto))),
                Err(_) => Ok($domain::Unknown),
            }
        }

        #[allow(dead_code)]
        pub(crate) fn $opt_in_fn(value: Option<i32>) -> Result<Option<$domain>, ConvertError> {
            value.map($in_fn).transpose()
        }

        pub(crate) fn $out_fn(value: $domain) -> Result<i32, ConvertError> {
            match value {
                $($domain::$variant => Ok(p::$proto::$variant as i32),)+
                _ => Err(ConvertError::UnknownEnum(stringify!($domain))),
            }
        }
    };
}

open_enum!(
    rating_in,
    opt_rating_in,
    rating_out,
    Rating,
    Rating,
    Down,
    Up,
    Love
);
open_enum!(
    screen_name_in,
    opt_screen_name_in,
    screen_name_out,
    ScreenName,
    ScreenName,
    Home,
    Films,
    Series,
    Genre,
    New,
    MyList,
    Mine,
    Kids,
    Search,
    Notifications,
    Activity,
    Games,
    Clips,
    Language,
    Help,
    Settings
);
open_enum!(
    section_kind_in,
    opt_section_kind_in,
    section_kind_out,
    SectionKind,
    SectionKind,
    Hero,
    Row,
    Ranked,
    Continue,
    Grid,
    Notice
);
open_enum!(
    image_role_in,
    opt_image_role_in,
    image_role_out,
    ImageRole,
    ImageRole,
    Poster,
    Backdrop,
    Logo,
    Still,
    Avatar,
    Art,
    Card
);
open_enum!(
    gate_line_kind_in,
    opt_gate_line_kind_in,
    gate_line_kind_out,
    GateLineKind,
    GateLineKind,
    Coming,
    SeasonsComing,
    Ranked,
    None
);
open_enum!(
    age_tone_in,
    opt_age_tone_in,
    age_tone_out,
    AgeTone,
    AgeTone,
    Green,
    Yellow,
    Orange,
    Pink,
    Red,
    DarkRed,
    Blue,
    Grey
);
open_enum!(
    badge_kind_in,
    opt_badge_kind_in,
    badge_kind_out,
    BadgeKind,
    BadgeKind,
    Ranked,
    New
);
open_enum!(
    refresh_trigger_in,
    opt_refresh_trigger_in,
    refresh_trigger_out,
    RefreshTrigger,
    RefreshTrigger,
    Focus,
    SignIn,
    ProfileChange,
    ListChange,
    HistoryChange
);
open_enum!(
    attempt_kind_in,
    opt_attempt_kind_in,
    attempt_kind_out,
    AttemptKind,
    AttemptKind,
    Hls,
    Dash,
    File,
    Embed
);
open_enum!(
    window_kind_in,
    opt_window_kind_in,
    window_kind_out,
    WindowKind,
    WindowKind,
    Recap,
    Intro,
    Credits,
    AgeCard,
    Cue
);
open_enum!(
    play_event_name_in,
    opt_play_event_name_in,
    play_event_name_out,
    PlayEventName,
    PlayEventName,
    FirstFrame,
    Rebuffer,
    Failure,
    Ended
);
open_enum!(
    no_answer_reason_in,
    opt_no_answer_reason_in,
    no_answer_reason_out,
    NoAnswerReason,
    NoAnswerReason,
    Offline,
    Timeout,
    Tls,
    ClockWrong,
    Cancelled
);
open_enum!(
    http_method_in,
    opt_http_method_in,
    http_method_out,
    HttpMethod,
    HttpMethod,
    Get,
    Post,
    Put,
    Patch,
    Delete
);
open_enum!(
    http_class_in,
    opt_http_class_in,
    http_class_out,
    HttpClass,
    HttpClass,
    Command,
    Cacheable,
    Plain
);
open_enum!(
    body_target_in,
    opt_body_target_in,
    body_target_out,
    BodyTarget,
    BodyTarget,
    Core,
    Screen
);
open_enum!(
    store_op_in,
    opt_store_op_in,
    store_op_out,
    StoreOp,
    StoreOp,
    Get,
    Put,
    Delete,
    List
);
open_enum!(
    secret_op_in,
    opt_secret_op_in,
    secret_op_out,
    SecretOp,
    SecretOp,
    Get,
    Put,
    Delete
);
open_enum!(
    timer_op_in,
    opt_timer_op_in,
    timer_op_out,
    TimerOp,
    TimerOp,
    Set,
    Clear
);
open_enum!(
    download_op_in,
    opt_download_op_in,
    download_op_out,
    DownloadOp,
    DownloadOp,
    Add,
    Pause,
    Resume,
    Remove
);
open_enum!(
    download_state_in,
    opt_download_state_in,
    download_state_out,
    DownloadState,
    DownloadState,
    Queued,
    Running,
    Paused,
    WaitingWifi,
    WaitingConnection,
    NoRoom,
    Failed,
    Done,
    Expired
);
open_enum!(
    transfer_op_in,
    opt_transfer_op_in,
    transfer_op_out,
    TransferOp,
    TransferOp,
    Start,
    Pause,
    Remove
);
open_enum!(
    transfer_state_in,
    opt_transfer_state_in,
    transfer_state_out,
    TransferState,
    TransferState,
    Running,
    WaitingWifi,
    WaitingConnection,
    Done,
    Stale,
    NoRoom,
    Failed,
    Gone
);
open_enum!(
    log_level_in,
    opt_log_level_in,
    log_level_out,
    LogLevel,
    LogLevel,
    Debug,
    Info,
    Warn,
    Error
);
open_enum!(
    session_state_in,
    opt_session_state_in,
    session_state_out,
    SessionState,
    SessionState,
    Starting,
    SignedOut,
    SignedIn
);
open_enum!(
    device_sign_in_state_in,
    opt_device_sign_in_state_in,
    device_sign_in_state_out,
    DeviceSignInState,
    DeviceSignInState,
    Idle,
    Waiting,
    Denied,
    Expired,
    Off
);
open_enum!(
    account_step_in,
    opt_account_step_in,
    account_step_out,
    AccountStep,
    AccountStep,
    SignIn,
    SendCode,
    SignInCode,
    SignUp,
    StartRecovery,
    FinishRecovery,
    Confirm,
    ApproveDevice,
    DenyDevice
);
open_enum!(
    account_step_state_in,
    opt_account_step_state_in,
    account_step_state_out,
    AccountStepState,
    AccountStepState,
    Idle,
    Sending,
    Done,
    Failed
);
open_enum!(
    end_reason_in,
    opt_end_reason_in,
    end_reason_out,
    EndReason,
    EndReason,
    SignedOut,
    Everywhere,
    Refused,
    Elsewhere
);
open_enum!(
    target_in,
    opt_target_in,
    target_out,
    Target,
    Target,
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
    Activate
);
open_enum!(
    play_state_in,
    opt_play_state_in,
    play_state_out,
    PlayState,
    PlayState,
    Resolving,
    Starting,
    Playing,
    Paused,
    Stalled,
    Switching,
    Ended,
    Failed
);
open_enum!(
    device_class_in,
    opt_device_class_in,
    device_class_out,
    DeviceClass,
    DeviceClass,
    Web,
    Phone,
    Tablet,
    Desktop,
    Tv,
    Box,
    Car
);
open_enum!(
    form_in,
    opt_form_in,
    form_out,
    Form,
    Form,
    Phone,
    Tablet,
    Desktop,
    Tv
);
open_enum!(
    core_mode_in,
    opt_core_mode_in,
    core_mode_out,
    CoreMode,
    CoreMode,
    Local,
    Hosted
);
open_enum!(
    input_kind_in,
    opt_input_kind_in,
    input_kind_out,
    InputKind,
    InputKind,
    Touch,
    Pointer,
    Keyboard,
    Remote,
    Gamepad,
    Rotary
);
open_enum!(
    outcome_in,
    opt_outcome_in,
    outcome_out,
    Outcome,
    Outcome,
    Applied,
    Superseded,
    Rejected
);
open_enum!(
    feedback_event_in,
    opt_feedback_event_in,
    feedback_event_out,
    FeedbackEvent,
    FeedbackEvent,
    Click,
    Start,
    Complete,
    Like,
    Skip
);
open_enum!(
    setting_key_in,
    opt_setting_key_in,
    setting_key_out,
    SettingKey,
    SettingKey,
    AutoplayNext,
    AutoplayPreviews,
    AudioLanguage,
    SubtitleLanguage,
    SubtitleStyle,
    UiLanguage,
    Handle,
    Gender
);
open_enum!(
    service_state_in,
    opt_service_state_in,
    service_state_out,
    ServiceState,
    ServiceState,
    Ready,
    Degraded,
    Down
);
open_enum!(
    text_direction_in,
    opt_text_direction_in,
    text_direction_out,
    TextDirection,
    TextDirection,
    Ltr,
    Rtl
);
open_enum!(
    key_system_in,
    opt_key_system_in,
    key_system_out,
    KeySystem,
    KeySystem,
    Widevine,
    PlayReady,
    FairPlay,
    ClearKey
);
open_enum!(
    error_class_in,
    opt_error_class_in,
    error_class_out,
    ErrorClass,
    ErrorClass,
    Network,
    Manifest,
    Segment,
    Decode,
    Key,
    Format,
    Refused
);
open_enum!(
    error_code_in,
    opt_error_code_in,
    error_code_out,
    ErrorCode,
    ErrorCode,
    BadRequest,
    Unauthorized,
    SessionEnded,
    ProfileRequired,
    PinRequired,
    StepUpRequired,
    Refused,
    NotFound,
    NoLongerAvailable,
    Conflict,
    RateLimited,
    Overloaded,
    DeadlineExceeded,
    UpgradeRequired,
    Unsupported,
    NoSource,
    ClockWrong,
    Internal
);
open_enum!(
    find_outcome_in,
    opt_find_outcome_in,
    find_outcome_out,
    FindOutcome,
    FindOutcome,
    Found,
    Partial,
    NotFound,
    Pending
);
open_enum!(
    cache_scope_in,
    opt_cache_scope_in,
    cache_scope_out,
    CacheScope,
    CacheScope,
    Private,
    Shared
);
open_enum!(
    help_block_kind_in,
    opt_help_block_kind_in,
    help_block_kind_out,
    HelpBlockKind,
    HelpBlockKind,
    Paragraph,
    Heading,
    Steps,
    List,
    Note,
    Tool
);
open_enum!(
    notice_kind_in,
    opt_notice_kind_in,
    notice_kind_out,
    NoticeKind,
    NoticeKind,
    NewArrival,
    Coming,
    ReminderLive,
    NewSeason,
    NewEpisode
);
open_enum!(
    device_poll_in,
    opt_device_poll_in,
    device_poll_out,
    DevicePoll,
    DevicePoll,
    AuthorizationPending,
    SlowDown,
    AccessDenied,
    ExpiredToken
);

// Closed enum: TitleKind.
pub(crate) fn title_kind_in(value: i32) -> Result<TitleKind, ConvertError> {
    match p::TitleKind::try_from(value) {
        Ok(p::TitleKind::Movie) => Ok(TitleKind::Movie),
        Ok(p::TitleKind::Tv) => Ok(TitleKind::Tv),
        _ => Err(ConvertError::InvalidField("TitleKind")),
    }
}

pub(crate) fn title_kind_out(value: TitleKind) -> Result<i32, ConvertError> {
    match value {
        TitleKind::Movie => Ok(p::TitleKind::Movie as i32),
        TitleKind::Tv => Ok(p::TitleKind::Tv as i32),
        _ => Err(ConvertError::UnknownEnum("TitleKind")),
    }
}

// ---------------------------------------------------------------------------
// Core scalar/wrapper message conversions
// ---------------------------------------------------------------------------

impl ProtoWire for TitleKey {
    type Proto = p::TitleKey;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::TitleKey {
            kind: title_kind_out(self.kind())?,
            id: u64::from(self.id()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::title_key(&wire)?;
        let kind = title_kind_in(wire.kind)?;
        let id = u32::try_from(wire.id).map_err(|_| ConvertError::InvalidField("TitleKey.id"))?;
        Self::new(kind, id).map_err(|_| ConvertError::InvalidField("TitleKey"))
    }
}

impl ProtoWire for EpisodeRef {
    type Proto = p::EpisodeRef;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::EpisodeRef {
            season: Some(self.season),
            episode: Some(self.episode),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::episode_ref(&wire)?;
        Ok(Self {
            season: req(wire.season, "EpisodeRef.season")?,
            episode: req(wire.episode, "EpisodeRef.episode")?,
        })
    }
}

fn pack_ymd(text: &str, field: &'static str) -> Result<u64, ConvertError> {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits
        .parse::<u64>()
        .map_err(|_| ConvertError::InvalidField(field))
}

fn unpack_ymd(ymd: u64) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        ymd / 10_000,
        (ymd / 100) % 100,
        ymd % 100
    )
}

impl ProtoWire for CalendarDay {
    type Proto = p::CalendarDay;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::CalendarDay {
            ymd: Some(pack_ymd(self.as_str(), "CalendarDay.ymd")?),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::calendar_day(&wire)?;
        let ymd = req(wire.ymd, "CalendarDay.ymd")?;
        Self::parse(&unpack_ymd(ymd)).map_err(|_| ConvertError::InvalidField("CalendarDay.ymd"))
    }
}

impl ProtoWire for WireDate {
    type Proto = p::ContractDate;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::ContractDate {
            ymd: Some(pack_ymd(self.as_str(), "ContractDate.ymd")?),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::contract_date(&wire)?;
        let ymd = req(wire.ymd, "ContractDate.ymd")?;
        Self::parse(&unpack_ymd(ymd)).map_err(|_| ConvertError::InvalidField("ContractDate.ymd"))
    }
}

impl ProtoWire for VersionRange {
    type Proto = p::VersionRange;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::VersionRange {
            min: Some(self.min.to_proto()?),
            max: Some(self.max.to_proto()?),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::version_range(&wire)?;
        Ok(Self {
            min: WireDate::from_proto(req(wire.min, "VersionRange.min")?)?,
            max: WireDate::from_proto(req(wire.max, "VersionRange.max")?)?,
        })
    }
}

impl ProtoWire for Notice {
    type Proto = p::Notice;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::Notice {
            label: Some(self.label.clone()),
            text: Some(self.text.clone()),
            action_label: self.action_label.clone(),
            action_address: self.action_address.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::notice(&wire)?;
        Ok(Self {
            label: req(wire.label, "Notice.label")?,
            text: req(wire.text, "Notice.text")?,
            action_label: wire.action_label,
            action_address: wire.action_address,
        })
    }
}
