//! Account and profile rows, and the rules that need no store.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::DoorError;
use crate::limits::AccountLimits;

macro_rules! id_type {
    ($name:ident, $about:literal) => {
        #[doc = $about]
        #[derive(
            Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        pub struct $name(pub Uuid);

        impl $name {
            /// A new random id.
            #[must_use]
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }

            /// Wrap an existing UUID.
            #[must_use]
            pub const fn from_uuid(id: Uuid) -> Self {
                Self(id)
            }

            /// Read an id from text.
            ///
            /// # Errors
            /// Text that is not a UUID, answered as not found so a guess learns nothing.
            pub fn parse(text: &str) -> Result<Self, DoorError> {
                Uuid::try_parse(text)
                    .map(Self)
                    .map_err(|_| DoorError::NotFound)
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

id_type!(AccountId, "An account.");
id_type!(ProfileId, "A profile of an account.");
id_type!(SessionId, "One device session.");

/// The two kinds of profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileKind {
    Adult,
    Kids,
}

impl ProfileKind {
    /// The word stored in the row.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Adult => "adult",
            Self::Kids => "kids",
        }
    }

    /// The kind for a stored word. Anything else reads as kids, the narrower kind.
    #[must_use]
    pub fn from_word(word: &str) -> Self {
        if word == "adult" {
            Self::Adult
        } else {
            Self::Kids
        }
    }
}

/// One profile row. The age limit and the blocked names are opaque text here: the rules crate
/// reads them, and this crate stays free of what they mean.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub id: ProfileId,
    pub account: AccountId,
    pub name: String,
    pub avatar: String,
    pub kind: ProfileKind,
    pub is_main: bool,
    pub auto_kids: bool,
    pub has_pin: bool,
    pub sort_order: i16,
    /// The age limit word as saved. Empty when the row has none.
    pub age_limit: String,
    /// The older coarse level, kept for rows with no saved limit.
    pub maturity: String,
    /// Names this profile never sees, as typed.
    pub blocked_names: Vec<String>,
}

/// The limits row, written only by the step up command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileLimitsRow {
    pub age_limit: String,
    pub blocked_names: Vec<String>,
}

/// A change to a profile. Age limit and blocked names are absent on purpose.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfilePatch {
    pub name: Option<String>,
    pub avatar: Option<String>,
    pub kind: Option<ProfileKind>,
}

/// What sign up knows about a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewAccount {
    pub id: AccountId,
    pub email: String,
    pub first_name: String,
    pub last_name: String,
}

/// True for a name without control characters, bidirectional overrides/isolates, or zero-width
/// space/BOM (Decision 37). Keeps U+200C (ZWNJ) and U+200D (ZWJ) so ligatures and emoji stay intact.
#[must_use]
pub fn name_chars_ok(name: &str) -> bool {
    !name.chars().any(|c| {
        c.is_control()
            || matches!(
                c,
                '\u{061C}'
                    | '\u{200B}'
                    | '\u{200E}'..='\u{200F}'
                    | '\u{202A}'..='\u{202E}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{FEFF}'
            )
    })
}

/// A trimmed profile name within limits.
///
/// # Errors
/// `BadValue` outside 1 to the limit after trim, or with forbidden control/bidi characters.
pub fn clean_profile_name(name: &str, limits: &AccountLimits) -> Result<String, DoorError> {
    let name = name.trim();
    let length = u32::try_from(name.chars().count()).unwrap_or(u32::MAX);
    if length == 0 || length > limits.profile_name_max || !name_chars_ok(name) {
        return Err(DoorError::BadValue("profile_name"));
    }
    Ok(name.to_owned())
}

/// The pictures the server writes itself, before anyone picks one from a published set. They
/// belong to no set, so a profile may always keep the one it started with.
pub const STARTING_AVATARS: [&str; 2] = ["default", "kids"];

/// Most letters a picture name may carry. The column counts characters
/// (`0001_accounts.sql:26`, `char_length(avatar) <= 64`), so this counts characters too: counting
/// bytes refused a name of 64 letters the column would have taken, and the sibling rule on the
/// device key (`routes/devices.rs`) already counts the same unit as its column. A name the column
/// would refuse is refused where the change is read; left to the store it comes back as "busy,
/// try again" and never stops being busy.
pub const AVATAR_MAX_CHARS: usize = 64;

/// True for a picture name the server keeps: short, and one line of plain text, as a published set
/// names its pictures.
#[must_use]
pub fn avatar_ok(avatar: &str) -> bool {
    !avatar.is_empty()
        && avatar.chars().count() <= AVATAR_MAX_CHARS
        && !avatar.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// The key two names clash on: trimmed, lower case.
#[must_use]
pub fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The first profile's name: first name, else the mail's local part, else Me, cut to the
/// limit. The word kids is left to the Kids profile.
#[must_use]
pub fn main_profile_name(first_name: &str, email: &str, limits: &AccountLimits) -> String {
    let first = first_name.trim();
    let local = email.split('@').next().unwrap_or("").trim();
    let base = [first, local, "Me"]
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or("Me");
    let cut: String = base
        .chars()
        .take(limits.profile_name_max as usize)
        .collect();
    if name_key(&cut) == "kids" {
        String::from("Me")
    } else {
        cut
    }
}

/// The two profiles of a new account: main named from the person, then Kids.
#[must_use]
pub fn starting_profiles(
    account: &NewAccount,
    ids: [ProfileId; 2],
    limits: &AccountLimits,
) -> [Profile; 2] {
    let [main_id, kids_id] = ids;
    [
        Profile {
            id: main_id,
            account: account.id,
            name: main_profile_name(&account.first_name, &account.email, limits),
            avatar: String::from(STARTING_AVATARS[0]),
            kind: ProfileKind::Adult,
            is_main: true,
            auto_kids: false,
            has_pin: false,
            sort_order: 0,
            age_limit: String::from("18"),
            maturity: String::from("adult"),
            blocked_names: Vec::new(),
        },
        Profile {
            id: kids_id,
            account: account.id,
            name: String::from("Kids"),
            avatar: String::from(STARTING_AVATARS[1]),
            kind: ProfileKind::Kids,
            is_main: false,
            auto_kids: true,
            has_pin: false,
            sort_order: 1,
            age_limit: String::from("PG"),
            maturity: String::from("older_kids"),
            blocked_names: Vec::new(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::DEFAULT_LIMITS;

    #[test]
    fn s37_main_name_falls_back_in_order_and_kids_becomes_me() {
        let l = &DEFAULT_LIMITS;
        assert_eq!(main_profile_name(" Ada ", "x@y.test", l), "Ada");
        assert_eq!(main_profile_name("", "grace@y.test", l), "grace");
        assert_eq!(main_profile_name("", "", l), "Me");
        assert_eq!(main_profile_name("KIDS", "x@y.test", l), "Me");
        assert_eq!(
            main_profile_name(&"a".repeat(40), "", l).chars().count(),
            30
        );
    }

    #[test]
    fn s39_a_picture_name_is_short_and_one_line() {
        assert!(avatar_ok("/avatars/orange.webp"));
        assert!(avatar_ok(STARTING_AVATARS[0]));
        assert!(!avatar_ok(""));
        assert!(!avatar_ok(&"a".repeat(AVATAR_MAX_CHARS + 1)));
        // 64 letters the column takes, which counting bytes refused.
        let multibyte = "/avatars/".to_owned() + &"é".repeat(AVATAR_MAX_CHARS - "/avatars/".len());
        assert_eq!(multibyte.chars().count(), AVATAR_MAX_CHARS);
        assert!(multibyte.len() > AVATAR_MAX_CHARS);
        assert!(avatar_ok(&multibyte));
        assert!(!avatar_ok("two words"));
        assert!(!avatar_ok("line\nbreak"));
    }

    #[test]
    fn s39_names_are_trimmed_and_limited() {
        let l = &DEFAULT_LIMITS;
        assert_eq!(clean_profile_name("  Ann ", l).unwrap(), "Ann");
        assert!(clean_profile_name("   ", l).is_err());
        assert!(clean_profile_name(&"a".repeat(31), l).is_err());
        assert_eq!(name_key(" ANN "), name_key("ann"));
    }

    #[test]
    fn d37_names_refuse_control_bidi_and_zwsp_but_keep_joiners() {
        let l = &DEFAULT_LIMITS;
        for bad in [
            "Ada\0",
            "Ada\nBob",
            "Ada\tBob",
            "Ada\u{202E}Bob",
            "Ada\u{2066}Bob",
            "Ada\u{200B}Bob",
            "\u{FEFF}Ada",
        ] {
            assert!(!name_chars_ok(bad), "{bad:?} must be refused");
            assert!(clean_profile_name(bad, l).is_err(), "{bad:?}");
        }
        // ZWNJ (U+200C) and ZWJ (U+200D) stay allowed for scripts and emoji.
        assert!(name_chars_ok("می\u{200C}خواهم"));
        assert!(clean_profile_name("Ada\u{200D}Family", l).is_ok());
    }

    #[test]
    fn s123_a_new_account_gets_main_and_kids() {
        let account = NewAccount {
            id: AccountId::from_uuid(Uuid::from_u128(1)),
            email: "a@b.test".into(),
            first_name: "Ada".into(),
            last_name: "L".into(),
        };
        let main_id = ProfileId::from_uuid(Uuid::from_u128(2));
        let kids_id = ProfileId::from_uuid(Uuid::from_u128(3));
        let [main, kids] = starting_profiles(&account, [main_id, kids_id], &DEFAULT_LIMITS);
        assert_eq!(main.id, main_id);
        assert_eq!(kids.id, kids_id);
        assert!(main.is_main && !main.auto_kids && main.kind == ProfileKind::Adult);
        assert!(kids.auto_kids && !kids.is_main && kids.kind == ProfileKind::Kids);
        assert_eq!(
            (kids.name.as_str(), kids.age_limit.as_str()),
            ("Kids", "PG")
        );
    }
}
