//! What other servers on this database write. Every write names its row on one channel (`heard!`
//! in the two Postgres stores, and by hand where an account is deleted), and whatever this server kept of that row is stale from then on.
//! While the channel is down nothing is kept and every question goes to the database. A connection
//! that dies without a word is found by asking it, so what another server wrote can be missed for
//! QUIET and ANSWER together.

use std::sync::Arc;
use std::time::Duration;

use server_accounts::KeptAccounts;
use server_domain::{AccountId, ProfileId, SessionId};
use server_library::KeptLibrary;
use sqlx::PgPool;
use sqlx::postgres::{PgListener, PgNotification};
use tracing::warn;
use uuid::Uuid;

const CHANNEL: &str = "writes";
/// A connection that has been this quiet is asked whether it is still there.
const QUIET: Duration = Duration::from_secs(10);
const ANSWER: Duration = Duration::from_secs(3);
const AGAIN: Duration = Duration::from_secs(1);

/// The two stores that keep what they read, and the name this server writes under.
pub struct Heard {
    pub me: String,
    pub accounts: Arc<KeptAccounts>,
    pub library: Arc<KeptLibrary>,
}

impl Heard {
    fn listen(&self, heard: bool) {
        self.accounts.listen(heard);
        self.library.listen(heard);
    }

    fn note(&self, payload: &str) {
        let mut parts = payload.rsplitn(3, '|');
        let (id, kind, writer) = (parts.next(), parts.next(), parts.next());
        // The stores of this server know their own writes.
        if writer == Some(self.me.as_str()) {
            return;
        }
        let id = id.and_then(|id| Uuid::parse_str(id).ok());
        match (kind, id) {
            (Some("s"), Some(id)) => self.accounts.wrote_session(SessionId(id)),
            (Some("a"), Some(id)) => self.accounts.wrote_account(AccountId(id)),
            (Some("p"), Some(id)) => self.accounts.wrote_profile(ProfileId(id)),
            (Some("l"), Some(id)) => self.library.wrote(ProfileId(id)),
            // A newer server may name something this one does not know. Nothing kept is safe then.
            _ => self.listen(true),
        }
    }

    /// Keep nothing until the channel is open, then follow it for as long as the server runs.
    pub fn follow(self, pool: PgPool) {
        self.listen(false);
        tokio::spawn(async move {
            loop {
                if let Err(error) = self.hear(&pool).await {
                    warn!("Writes of other servers are not heard: {error}");
                }
                self.listen(false);
                tokio::time::sleep(AGAIN).await;
            }
        });
    }

    async fn hear(&self, pool: &PgPool) -> Result<(), sqlx::Error> {
        let mut channel = PgListener::connect_with(pool).await?;
        channel.eager_reconnect(false);
        channel.listen(CHANNEL).await?;
        self.listen(true);
        loop {
            match tokio::time::timeout(QUIET, channel.try_recv()).await {
                Ok(Ok(Some(write))) => self.note(PgNotification::payload(&write)),
                Ok(Ok(None)) => return Ok(()),
                Ok(Err(error)) => return Err(error),
                Err(_) => {
                    let asked = sqlx::query("select 1").execute(&mut channel);
                    tokio::time::timeout(ANSWER, asked)
                        .await
                        .map_err(|_| sqlx::Error::PoolTimedOut)??;
                }
            }
        }
    }
}
