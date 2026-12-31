//! Pure server domain types, value rules, and port traits.
//!
//! Zero I/O, database, network, ambient clock, OS randomness, or password-hashing dependencies live here.

pub mod catalog;
pub mod clock;
pub mod epochs;
pub mod error;
pub mod holdings;
pub mod limits;
pub mod meter;
pub mod pin;
pub mod profile;
pub mod session;
pub mod store;
pub mod token;
pub mod words;

pub use catalog::{
    ADULT, CatalogItem, FAMILY, FLAG_BACKDROP, FLAG_CHRISTMAS, FLAG_HALLOWEEN, FLAG_NONSCRIPTED,
    FLAG_OVERVIEW, FLAG_POSTER, FLAG_SUGGESTIVE, FLAG_WRESTLING_EVENT, FLAGS_RULES, KIDS,
    KidsChannels, Lgbtq, TEEN, TitleLookup, TitleProfile, TitleProfiles, cert_label, compute_flags,
    gb_label, us_label,
};
pub use clock::{Clock, ManualClock};
pub use error::{DoorError, StoreError};
pub use holdings::{Asked, Export, HELD, Held, Keyed, Lives, Removal};
pub use limits::{AccountLimits, DEFAULT_LIMITS};
pub use meter::{Meter, MeterKey};
pub use pin::{PinCheck, PinOutcome, PinRow};
pub use profile::{
    AccountId, NewAccount, Profile, ProfileId, ProfileKind, ProfileLimitsRow, ProfilePatch,
    SessionId, main_profile_name, starting_profiles,
};
pub use session::{Consent, DeviceSession, IssuedTokens, RefreshOutcome};
pub use store::{AccountNames, AccountStore, DeviceCard, DeviceCodeRow, StoreResult};
pub use token::{TokenHash, derive_next, hash_token};
pub use words::{Said, Word, Words};
