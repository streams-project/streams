//! The door and the accounts: who is calling, on which device session, with which profile.

pub mod auth;
mod built_in;
mod clock;
mod door;
pub mod flows;
pub mod mail;
mod memory;
pub mod pin;
mod postgres;
mod token;

pub use auth::{AuthError, AuthService, Identity, MemoryAuth};
pub use built_in::{BuiltInAuth, CODE_DIGITS, CodePost, MailPost};
pub use clock::SystemClock;
pub use door::{Door, Member, ProfileScope, StepUpMethod};
pub use flows::{
    AccountView, DevicePollState, DeviceStart, Origin, SignUpAsk, SignedIn, email_shape_ok,
};
pub use memory::MemoryStore;
pub use postgres::PgStore;
pub use token::{new_account_id, new_profile_id, new_session_id, new_token};
