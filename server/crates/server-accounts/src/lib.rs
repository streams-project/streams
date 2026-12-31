//! The door and the accounts: who is calling, on which device session, with which profile.

pub mod auth;
mod built_in;
mod clock;
mod door;
pub mod flows;
pub mod hybrid_token;
mod kept;
pub mod mail;
mod memory;
mod pin;
mod postgres;
pub mod telemetry;
mod token;
pub mod webauthn;

pub use auth::{AuthError, AuthService, Identity, MemoryAuth};
pub use built_in::{BuiltInAuth, CODE_DIGITS, CodePost, MailPost};
pub use clock::SystemClock;
pub use door::{Door, Member, ProfileScope, StepUpMethod};
pub use flows::{
    AccountView, DevicePollState, DeviceStart, Origin, SignUpAsk, SignedIn, email_shape_ok,
};
pub use hybrid_token::{
    AccessDecision, DEFAULT_ACCESS_TTL_MS, DEFAULT_MAX_STALENESS_MS, HybridClaims,
    HybridTokenError, KeyRing, MemoryRevocationSyncSource, PgRevocationSyncSource, RevocationCache,
    RevocationSignal, RevocationState, RevocationSyncSource,
};
pub use kept::{KeptAccounts, ticks};
pub use memory::MemoryStore;
pub use pin::{
    BcryptError, BcryptLimiter, DEFAULT_BCRYPT_PERMITS, configure_bcrypt, shared_bcrypt_limiter,
};
pub use postgres::PgStore;
pub use telemetry::{
    AppClass, CoarseDeviceTelemetry, OsFamily, ScreenTier, bucket_app_class,
    bucket_device_telemetry, bucket_os, bucket_screen, subnet_prefix,
};
pub use token::{new_account_id, new_profile_id, new_session_id, new_token};
pub use webauthn::{
    MemoryWebAuthnStore, NewWebAuthnChallenge, NewWebAuthnCredential, PgWebAuthnStore,
    WebAuthnChallenge, WebAuthnCredential, WebAuthnError, WebAuthnPurpose, WebAuthnStore,
};
