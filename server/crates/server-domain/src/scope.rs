//! Proof that a request acts for one profile of one account.

use crate::error::DoorError;
use crate::profile::{AccountId, Profile, ProfileId, ProfileKind, SessionId};
use crate::session::{Consent, DeviceSession};

/// Proof that this request acts for one profile of one account. The fields are private and no
/// function outside the door builds one, so a query that takes a scope can only be reached
/// through the session row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileScope {
    account: AccountId,
    session: SessionId,
    profile: ProfileId,
    kind: ProfileKind,
    age_limit: String,
    maturity: String,
    blocked_names: Vec<String>,
    consent: Consent,
}

impl ProfileScope {
    /// Mint a scope from a verified session row and its active profile row.
    ///
    /// Only the door calls this after verifying the bearer token and session row.
    ///
    /// # Errors
    /// `DoorError::ProfileRequired` when the session has no matching active profile or the
    /// profile belongs to another account.
    #[doc(hidden)]
    pub fn mint_for_door(session: &DeviceSession, profile: Profile) -> Result<Self, DoorError> {
        if session.active_profile != Some(profile.id) || profile.account != session.account {
            return Err(DoorError::ProfileRequired);
        }
        Ok(Self {
            account: session.account,
            session: session.id,
            profile: profile.id,
            kind: profile.kind,
            age_limit: profile.age_limit,
            maturity: profile.maturity,
            blocked_names: profile.blocked_names,
            consent: session.consent,
        })
    }

    /// The account.
    #[must_use]
    pub const fn account(&self) -> AccountId {
        self.account
    }

    /// The session.
    #[must_use]
    pub const fn session(&self) -> SessionId {
        self.session
    }

    /// The profile.
    #[must_use]
    pub const fn profile(&self) -> ProfileId {
        self.profile
    }

    /// The kind of profile.
    #[must_use]
    pub const fn kind(&self) -> ProfileKind {
        self.kind
    }

    /// The age limit word as saved.
    #[must_use]
    pub fn age_limit(&self) -> &str {
        &self.age_limit
    }

    /// The older coarse level.
    #[must_use]
    pub fn maturity(&self) -> &str {
        &self.maturity
    }

    /// Names this profile never sees, as typed.
    #[must_use]
    pub fn blocked_names(&self) -> &[String] {
        &self.blocked_names
    }

    /// Consent of this session.
    #[must_use]
    pub const fn consent(&self) -> Consent {
        self.consent
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::token::TokenHash;

    fn sample_session(account: AccountId, active_profile: Option<ProfileId>) -> DeviceSession {
        DeviceSession {
            id: SessionId::from_uuid(Uuid::from_u128(10)),
            account,
            device_name: String::from("Living Room"),
            access_hash: TokenHash([1; 32]),
            access_expires_ms: 900_000,
            refresh_current: TokenHash([2; 32]),
            refresh_next: TokenHash([3; 32]),
            refresh_salt: String::from("salt"),
            refresh_first_used_ms: None,
            active_profile,
            entered_at_ms: active_profile.map(|_| 1_000),
            step_up_at_ms: None,
            step_up_method: None,
            consent: Consent { personal: true },
            last_seen_ms: 1_000,
            created_ms: 0,
        }
    }

    fn sample_profile(account: AccountId, id: ProfileId) -> Profile {
        Profile {
            id,
            account,
            name: String::from("Kids"),
            avatar: String::from("kids"),
            kind: ProfileKind::Kids,
            is_main: false,
            auto_kids: true,
            has_pin: false,
            sort_order: 1,
            age_limit: String::from("PG"),
            maturity: String::from("older_kids"),
            blocked_names: vec![String::from("Spooky")],
        }
    }

    #[test]
    fn mint_for_door_succeeds_for_matching_active_profile_and_account() {
        let account = AccountId::from_uuid(Uuid::from_u128(1));
        let profile_id = ProfileId::from_uuid(Uuid::from_u128(2));
        let session = sample_session(account, Some(profile_id));
        let profile = sample_profile(account, profile_id);

        let scope = ProfileScope::mint_for_door(&session, profile).expect("valid scope");
        assert_eq!(scope.account(), account);
        assert_eq!(scope.session(), session.id);
        assert_eq!(scope.profile(), profile_id);
        assert_eq!(scope.kind(), ProfileKind::Kids);
        assert_eq!(scope.age_limit(), "PG");
        assert_eq!(scope.maturity(), "older_kids");
        assert_eq!(scope.blocked_names(), &[String::from("Spooky")]);
        assert_eq!(scope.consent(), Consent { personal: true });
    }

    #[test]
    fn mint_for_door_rejects_missing_or_mismatched_active_profile() {
        let account = AccountId::from_uuid(Uuid::from_u128(1));
        let profile_id = ProfileId::from_uuid(Uuid::from_u128(2));
        let other_profile = ProfileId::from_uuid(Uuid::from_u128(3));

        let none_session = sample_session(account, None);
        assert_eq!(
            ProfileScope::mint_for_door(&none_session, sample_profile(account, profile_id)),
            Err(DoorError::ProfileRequired)
        );

        let mismatch_session = sample_session(account, Some(other_profile));
        assert_eq!(
            ProfileScope::mint_for_door(&mismatch_session, sample_profile(account, profile_id)),
            Err(DoorError::ProfileRequired)
        );
    }

    #[test]
    fn mint_for_door_rejects_profile_from_another_account() {
        let account = AccountId::from_uuid(Uuid::from_u128(1));
        let other_account = AccountId::from_uuid(Uuid::from_u128(99));
        let profile_id = ProfileId::from_uuid(Uuid::from_u128(2));
        let session = sample_session(account, Some(profile_id));
        let profile = sample_profile(other_account, profile_id);

        assert_eq!(
            ProfileScope::mint_for_door(&session, profile),
            Err(DoorError::ProfileRequired)
        );
    }
}
