use server_accounts::ProfileScope;
use server_domain::{AccountId, Consent, ProfileId, ProfileKind, SessionId};
use uuid::Uuid;

fn main() {
    let _ = ProfileScope {
        account: AccountId::from_uuid(Uuid::from_u128(1)),
        session: SessionId::from_uuid(Uuid::from_u128(2)),
        profile: ProfileId::from_uuid(Uuid::from_u128(3)),
        kind: ProfileKind::Adult,
        age_limit: String::from("18"),
        maturity: String::from("adult"),
        blocked_names: Vec::new(),
        consent: Consent { personal: false },
    };
}
