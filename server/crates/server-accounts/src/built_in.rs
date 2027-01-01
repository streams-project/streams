//! Sign in inside the server, so a deployment needs no separate auth service. Passwords are bcrypt
//! hashes in `auth.users`, the same table and hash the outside service kept, so accounts carry over.
//! Codes are random, hashed and single use. Their length and life are in `AccountLimits`, five wrong
//! tries end one, and the holder of the address is then told by e-mail.

use std::sync::Arc;

use async_trait::async_trait;
use rand::Rng;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use server_domain::AccountId;
use server_domain::limits::DEFAULT_LIMITS;

use crate::auth::{AuthError, AuthService, Identity, PASSWORD_MAX_BYTES};
use crate::mail::render::{Brand, Kind, Request, render};
use crate::mail::{Letter, MailSender};
use crate::pin::{BcryptError, BcryptLimiter, shared_bcrypt_limiter};

/// Digits in a code, the same number `/v1/hello` tells every screen.
pub const CODE_DIGITS: u32 = DEFAULT_LIMITS.code_digits;
const CODE_MINUTES: u32 = DEFAULT_LIMITS.code_valid_s / 60;
/// Wrong tries that end a code.
const CODE_TRIES: i32 = 5;
const PASSWORD_MIN: usize = 8;
const SIGN_IN: &str = "sign_in";
const RECOVERY: &str = "recovery";

/// A hash to check when the address is unknown, so a wrong address takes as long as a wrong password.
const DECOY_HASH: &str = "$2b$12$C6UzMDM.H6dfI/f/IKcEeO7ZjfnSJIxbJqfTvRCzNgKqHmOqK6c8C";

/// How a code reaches a person.
#[async_trait]
pub trait CodePost: Send + Sync {
    /// Send this code. `recovery` picks the wording.
    async fn deliver(&self, email: &str, code: &str, recovery: bool) -> Result<(), AuthError>;

    /// True when a letter has any way out of this deployment. It is answered before an address is
    /// read, so a server with no mail answers every address alike.
    fn ready(&self) -> bool {
        true
    }

    /// Tell the holder of an address that someone tried to use it for an account. A post that
    /// carries only codes sends nothing.
    async fn warn_taken(&self, _email: &str) -> Result<(), AuthError> {
        Ok(())
    }

    /// Tell the holder of an address that wrong codes were typed for it and the code was ended.
    async fn warn_tried(&self, _email: &str) -> Result<(), AuthError> {
        Ok(())
    }
}

/// Codes by the deployment's mail service. With mail off a code has no way out, so asking for one
/// answers unavailable and people sign in with their password.
pub struct MailPost {
    pub mail: Option<Arc<dyn MailSender>>,
    pub name: String,
    pub help_email: String,
    pub site_url: String,
    pub help_url: String,
}

impl MailPost {
    /// One letter, written and sent. Every letter this post sends goes through here.
    async fn post(&self, email: &str, kind: Kind, code: Option<&str>) -> Result<(), AuthError> {
        let Some(mail) = &self.mail else {
            return Err(AuthError::Unavailable);
        };
        let brand = Brand {
            name: &self.name,
            help_email: &self.help_email,
            site_url: &self.site_url,
            help_url: &self.help_url,
        };
        let page = render(
            &brand,
            &Request {
                kind,
                lang: "en".to_owned(),
                to: email.to_owned(),
                name: None,
                profile: None,
                link: None,
                code: code.map(str::to_owned),
                minutes: CODE_MINUTES,
                new_email: None,
                device: None,
            },
        );
        let letter = Letter {
            to: email.to_owned(),
            subject: page.subject,
            html: page.html,
            text: page.text,
        };
        mail.send(&letter).await.map_err(|_| AuthError::Unavailable)
    }
}

#[async_trait]
impl CodePost for MailPost {
    async fn deliver(&self, email: &str, code: &str, recovery: bool) -> Result<(), AuthError> {
        let kind = if recovery { Kind::Recovery } else { Kind::Code };
        self.post(email, kind, Some(code)).await
    }

    fn ready(&self) -> bool {
        self.mail.is_some()
    }

    async fn warn_taken(&self, email: &str) -> Result<(), AuthError> {
        self.post(email, Kind::Taken, None).await
    }

    async fn warn_tried(&self, email: &str) -> Result<(), AuthError> {
        self.post(email, Kind::Tried, None).await
    }
}

/// Sign in over the server's own database.
pub struct BuiltInAuth {
    pool: PgPool,
    post: Arc<dyn CodePost>,
    bcrypt: BcryptLimiter,
}

impl BuiltInAuth {
    /// Sign in on this database, sending codes through `post` with the process-wide bcrypt budget.
    #[must_use]
    pub fn new(pool: PgPool, post: Arc<dyn CodePost>) -> Self {
        Self {
            pool,
            post,
            bcrypt: shared_bcrypt_limiter().clone(),
        }
    }

    /// Sign in on this database with an independent bcrypt permit limit.
    #[must_use]
    pub fn with_bcrypt_permits(pool: PgPool, post: Arc<dyn CodePost>, permits: usize) -> Self {
        Self {
            pool,
            post,
            bcrypt: BcryptLimiter::new(permits),
        }
    }

    async fn issue(&self, email: &str, purpose: &str) -> Result<(), AuthError> {
        // Whether a letter can leave at all is a fact about the deployment, not about the address,
        // so it is settled before the address is read. With no mail every address hears the same
        // refusal, and people sign in with their password.
        if !self.post.ready() {
            return Err(AuthError::Unavailable);
        }
        let email = address(email);
        // Sent or not, the answer is the same. Nothing is written for an address with no account:
        // keeping a row for every address a stranger types would be a record of strangers.
        let Some(owner) = self.find_email(&email).await? else {
            return Ok(());
        };
        let code = new_code();
        // Written only while the account still holds the address, and its row is held until this
        // ends, so an account that leaves the address finds this code and ends it.
        let written = sqlx::query(
            "insert into auth.login_codes (email, purpose, code_hash, expires_at) \
             select $1, $2, $3, now() + make_interval(secs => $4) from auth.users \
             where id = $5 and lower(email) = $1 for share \
             on conflict (email, purpose) do update \
             set code_hash = excluded.code_hash, expires_at = excluded.expires_at, tries = 0",
        )
        .bind(&email)
        .bind(purpose)
        .bind(code_hash(owner, &email, &code))
        .bind(f64::from(DEFAULT_LIMITS.code_valid_s))
        .bind(owner.0)
        .execute(&self.pool)
        .await
        .map_err(gone)?;
        if written.rows_affected() == 0 {
            return Ok(());
        }
        // A provider that refuses must not be the one thing that tells a stranger this address has
        // an account, so the answer never carries the delivery's result; the server logs it.
        if let Err(error) = self.post.deliver(&email, &code, purpose == RECOVERY).await {
            tracing::warn!("a sign in code did not leave: {error}");
        }
        Ok(())
    }

    /// Whose code this is, once for a right one. A wrong one spends a try, and the last try ends
    /// the code.
    ///
    /// Taking the code is the one statement that decides it: the row is deleted only if it still
    /// holds this code, is not past its life, has tries left, and was made for the account that
    /// holds the address, which it names. So of two submissions of one right code only the one
    /// that deleted the row is told yes, and it never opens an account the code was not made for.
    async fn spend(&self, email: &str, purpose: &str, code: &str) -> Result<Identity, AuthError> {
        let email = &address(email);
        // An address with no account asks the same questions, so the time tells nobody.
        let owner = self.find_email(email).await?;
        let owner = owner.unwrap_or(AccountId(Uuid::nil()));
        let taken = sqlx::query(
            "delete from auth.login_codes c using auth.users u \
             where c.email = $1 and c.purpose = $2 and c.expires_at > now() and c.tries < $3 \
             and c.code_hash = $4 and u.id = $5 and lower(u.email) = c.email \
             returning u.id, u.email, u.phone",
        )
        .bind(email)
        .bind(purpose)
        .bind(CODE_TRIES)
        .bind(code_hash(owner, email, code))
        .bind(owner.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(gone)?;
        if let Some(row) = taken {
            return Ok(person(&row));
        }
        // Nothing was taken, so this was a wrong code, or one already used or spent. A try is
        // spent on whatever row is still there, and the fifth wrong try ends the code for good.
        // That same statement decides whether to write to the holder: only the try that ended the
        // code, and only when this address has not been told in the last day.
        let warn: Option<bool> = sqlx::query_scalar(
            "update auth.login_codes set tries = tries + 1, \
             warned_at = case when tries + 1 >= $3 \
               and (warned_at is null or warned_at < now() - interval '1 day') \
               then now() else warned_at end \
             where email = $1 and purpose = $2 and expires_at > now() and tries < $3 \
             returning coalesce(tries >= $3 and warned_at = now(), false)",
        )
        .bind(email)
        .bind(purpose)
        .bind(CODE_TRIES)
        .fetch_optional(&self.pool)
        .await
        .map_err(gone)?;
        if warn == Some(true) {
            // Sent beside the answer and not before it. A letter takes time, and only an address
            // with an account gets one, so waiting here would tell a stranger which it is.
            let (post, email) = (self.post.clone(), email.to_owned());
            tokio::spawn(async move {
                if let Err(error) = post.warn_tried(&email).await {
                    tracing::warn!("a wrong code notice did not leave: {error}");
                }
            });
        }
        Err(AuthError::Refused)
    }

    async fn by_email(&self, email: &str) -> Result<Option<(Identity, Option<String>)>, AuthError> {
        let row = sqlx::query(
            "select id, email, phone, encrypted_password from auth.users where lower(email) = $1",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(gone)?;
        Ok(row.map(|row| (person(&row), row.get("encrypted_password"))))
    }
}

fn person(row: &sqlx::postgres::PgRow) -> Identity {
    Identity {
        account: AccountId(row.get("id")),
        email: row.get::<Option<String>, _>("email").unwrap_or_default(),
        phone: row.get("phone"),
    }
}

/// End every code sent to the address this account holds. The account's row is held first, so a
/// code being made for it is either here already or not written at all.
async fn end_codes(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    account: AccountId,
) -> Result<(), AuthError> {
    let email: Option<Option<String>> =
        sqlx::query_scalar("select lower(email) from auth.users where id = $1 for no key update")
            .bind(account.0)
            .fetch_optional(&mut **tx)
            .await
            .map_err(gone)?;
    sqlx::query("delete from auth.login_codes where email = $1")
        .bind(email.flatten())
        .execute(&mut **tx)
        .await
        .map_err(gone)?;
    Ok(())
}

/// A database that did not answer is an outage, never a sign out.
fn gone(_: sqlx::Error) -> AuthError {
    AuthError::Unavailable
}

fn address(email: &str) -> String {
    email.trim().to_lowercase()
}

fn new_code() -> String {
    let mut random = rand::rng();
    (0..CODE_DIGITS)
        .map(|_| char::from(b'0' + random.random_range(0..10u8)))
        .collect()
}

/// A code is kept as a hash of itself with the account and the address it was made for.
fn code_hash(account: AccountId, email: &str, code: &str) -> String {
    let digest = Sha256::digest(format!("{account}\n{email}\n{code}"));
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn strong_enough(password: &str) -> Result<(), AuthError> {
    let length = password.chars().count();
    if length < PASSWORD_MIN || password.len() > PASSWORD_MAX_BYTES {
        return Err(AuthError::WeakPassword);
    }
    Ok(())
}

fn map_bcrypt_error(err: BcryptError) -> AuthError {
    match err {
        BcryptError::TooBusy => AuthError::TooBusy,
        BcryptError::Failed => AuthError::Unavailable,
    }
}

async fn hash(limiter: &BcryptLimiter, password: &str) -> Result<String, AuthError> {
    limiter
        .hash(password, bcrypt::DEFAULT_COST)
        .await
        .map_err(map_bcrypt_error)
}

async fn verify(limiter: &BcryptLimiter, password: &str, hash: &str) -> Result<bool, AuthError> {
    limiter
        .verify(password, hash)
        .await
        .map_err(map_bcrypt_error)
}

#[async_trait]
impl AuthService for BuiltInAuth {
    async fn sign_up(&self, email: &str, password: &str) -> Result<Identity, AuthError> {
        strong_enough(password)?;
        let email = address(email);
        let hashed = hash(&self.bcrypt, password).await?;
        let row = sqlx::query(
            "insert into auth.users (id, email, encrypted_password) values ($1, $2, $3) \
             on conflict do nothing returning id, email, phone",
        )
        .bind(Uuid::new_v4())
        .bind(&email)
        .bind(hashed)
        .fetch_optional(&self.pool)
        .await
        .map_err(gone)?;
        row.map(|row| person(&row)).ok_or(AuthError::Taken)
    }

    async fn check_password(&self, email: &str, password: &str) -> Result<Identity, AuthError> {
        let Some((identity, Some(stored))) = self.by_email(&address(email)).await? else {
            let _ = verify(&self.bcrypt, password, DECOY_HASH).await?;
            return Err(AuthError::Refused);
        };
        if verify(&self.bcrypt, password, &stored).await? {
            Ok(identity)
        } else {
            Err(AuthError::Refused)
        }
    }

    async fn send_code(&self, email: &str) -> Result<(), AuthError> {
        self.issue(email, SIGN_IN).await
    }

    async fn check_code(&self, email: &str, code: &str) -> Result<Identity, AuthError> {
        self.spend(email, SIGN_IN, code).await
    }

    async fn send_recovery(&self, email: &str) -> Result<(), AuthError> {
        self.issue(email, RECOVERY).await
    }

    async fn take_recovery(&self, email: &str, code: &str) -> Result<Identity, AuthError> {
        self.spend(email, RECOVERY, code).await
    }

    async fn send_taken_notice(&self, email: &str) -> Result<(), AuthError> {
        if !self.post.ready() {
            return Err(AuthError::Unavailable);
        }
        let email = address(email);
        // Only the holder of an account hears anything, so this cannot be used to write to an
        // address that has none.
        if self.find_email(&email).await?.is_none() {
            return Ok(());
        }
        // As with a sign in code: a provider that refuses must not be the one thing that tells a
        // stranger this address has an account, so the delivery's result stays out of the answer.
        if let Err(error) = self.post.warn_taken(&email).await {
            tracing::warn!("a taken address notice did not leave: {error}");
        }
        Ok(())
    }

    async fn identity(&self, account: AccountId) -> Result<Identity, AuthError> {
        let row = sqlx::query("select id, email, phone from auth.users where id = $1")
            .bind(account.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(gone)?;
        row.map(|row| person(&row)).ok_or(AuthError::Refused)
    }

    fn password_ok(&self, password: &str) -> Result<(), AuthError> {
        strong_enough(password)
    }

    async fn set_password(&self, account: AccountId, password: &str) -> Result<(), AuthError> {
        strong_enough(password)?;
        let hashed = hash(&self.bcrypt, password).await?;
        sqlx::query("update auth.users set encrypted_password = $1 where id = $2")
            .bind(hashed)
            .bind(account.0)
            .execute(&self.pool)
            .await
            .map_err(gone)?;
        Ok(())
    }

    async fn set_email(&self, account: AccountId, email: &str) -> Result<(), AuthError> {
        let mut tx = self.pool.begin().await.map_err(gone)?;
        // A code in flight goes with the address it was sent to. Whoever joins with that address
        // next must not be opened by a code somebody else was sent.
        end_codes(&mut tx, account).await?;
        let done = sqlx::query("update auth.users set email = $1 where id = $2")
            .bind(address(email))
            .bind(account.0)
            .execute(&mut *tx)
            .await;
        match done {
            Ok(_) => tx.commit().await.map_err(gone),
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                Err(AuthError::Taken)
            }
            Err(error) => Err(gone(error)),
        }
    }

    async fn set_phone(&self, account: AccountId, phone: &str) -> Result<(), AuthError> {
        sqlx::query("update auth.users set phone = $1 where id = $2")
            .bind(phone)
            .bind(account.0)
            .execute(&self.pool)
            .await
            .map_err(gone)?;
        Ok(())
    }

    /// Remove the person. Every table keyed to the account goes with the row by cascade; the one
    /// table that is keyed to the address instead, `auth.login_codes`, has no foreign key and is
    /// removed here by name, inside the same transaction, so a code still in flight cannot keep
    /// the address of a deleted account. `holdings::HELD` names this function as the remover.
    async fn delete(&self, account: AccountId) -> Result<(), AuthError> {
        let mut tx = self.pool.begin().await.map_err(gone)?;
        end_codes(&mut tx, account).await?;
        sqlx::query("delete from auth.users where id = $1")
            .bind(account.0)
            .execute(&mut *tx)
            .await
            .map_err(gone)?;
        // Said with the write itself, and in nobody's name, so the server that asked hears it as
        // well: its own store is told only after this, and a request may end before it gets there.
        sqlx::query("select pg_notify('writes', '|a|' || $1::uuid::text)")
            .bind(account.0)
            .execute(&mut *tx)
            .await
            .map_err(gone)?;
        tx.commit().await.map_err(gone)?;
        Ok(())
    }

    async fn find_email(&self, email: &str) -> Result<Option<AccountId>, AuthError> {
        let found = self.by_email(&address(email)).await?;
        Ok(found.map(|(identity, _)| identity.account))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_four_digits_for_fifteen_minutes_and_they_vary() {
        let first = new_code();
        assert_eq!(first.len(), 4);
        assert_eq!(CODE_MINUTES, 15);
        assert!(first.chars().all(|c| c.is_ascii_digit()));
        assert!((0..20).any(|_| new_code() != first));
    }

    #[test]
    fn a_code_is_kept_only_as_a_hash_tied_to_its_account_and_address() {
        let one = AccountId(Uuid::from_u128(1));
        let hashed = code_hash(one, "a@example.test", "4829");
        assert!(!hashed.contains("4829"));
        assert_ne!(hashed, code_hash(one, "b@example.test", "4829"));
        let two = AccountId(Uuid::from_u128(2));
        assert_ne!(hashed, code_hash(two, "a@example.test", "4829"));
    }

    #[test]
    fn a_short_password_and_one_bcrypt_would_cut_are_refused() {
        assert_eq!(strong_enough("short"), Err(AuthError::WeakPassword));
        assert_eq!(strong_enough(&"x".repeat(73)), Err(AuthError::WeakPassword));
        assert_eq!(strong_enough("long-enough"), Ok(()));
    }

    #[test]
    fn the_decoy_is_a_real_hash_so_an_unknown_address_costs_the_same_time() {
        assert!(!bcrypt::verify("anything", DECOY_HASH).unwrap());
    }

    #[test]
    fn an_address_is_compared_without_case_or_spaces() {
        assert_eq!(address("  Ada@Example.TEST "), "ada@example.test");
    }
}
