//! The titles kept on this device: one list for every profile, what each is waiting for, and
//! what the host is told to move. The server's grant is the only leave to keep a file, so a file
//! starts with one, and a file already here is asked about again once in a session. The bytes are
//! the host's; nothing here is ever a guess at a size or at progress.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use contract::core_msg::{
    DownloadCard, DownloadOp, DownloadState, DownloadView, DownloadsView, EffectBody, TransferFile,
    TransferOp, TransferState,
};
use contract::kept::{KeptDownload, KeptDownloads};
use contract::play::{DownloadAsk, DownloadGrant};
use contract::{EpisodeRef, TitleKey};

/// The list in the store.
pub const KEY: &str = "saved.pb";

/// Wait after the server gave no usable answer, unless the network comes back first.
const RETRY_AFTER_MS: u64 = 60_000;

/// Grants asked for again in a row for one file whose last grant ran out on the way.
const STALE_MAX: u8 = 2;

/// Names a file at the host. The host may split it at its line ends.
#[must_use]
pub fn key_of(scope: &str, title: TitleKey, episode: Option<&EpisodeRef>) -> String {
    let (season, number) = episode.map_or_else(Default::default, |found| {
        (found.season.to_string(), found.episode.to_string())
    });
    format!("{scope}\n{title}\n{season}\n{number}")
}

/// What the server said to a request for a grant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Grant(DownloadGrant),
    /// This title may not be kept, or no longer.
    Refused,
    /// The request itself was turned down. Asking again gives the same answer.
    Failed,
    /// No answer worth reading. The wait is the server's when it gave one.
    Later(Option<u64>),
}

/// True while the host still has something to fetch for it.
const fn moving(state: DownloadState) -> bool {
    matches!(
        state,
        DownloadState::Queued
            | DownloadState::Running
            | DownloadState::WaitingWifi
            | DownloadState::WaitingConnection
    )
}

/// The list and what it is doing in this run.
#[derive(Default)]
pub struct Saved {
    kept: KeptDownloads,
    /// The profile whose grants may be requested right now.
    scope: Option<String>,
    /// Keys that need a grant, the next one first.
    wants: VecDeque<String>,
    /// The key a grant was asked for.
    asking: Option<String>,
    /// No grant is asked for before this monotonic time.
    not_before: u64,
    /// What the host was last told to fetch, so a changed setting needs no new grant.
    files: BTreeMap<String, TransferFile>,
    stale: BTreeMap<String, u8>,
    /// The list changed in a way that must outlive this run.
    pub write: bool,
    /// A screen would draw something else.
    pub show: bool,
}

impl Saved {
    pub fn load(&mut self, mut kept: KeptDownloads) {
        for held in &mut kept.items {
            // The host says again how each file is doing. Until then nothing is known to move.
            if moving(held.item.state) {
                held.item.state = DownloadState::Queued;
            }
        }
        self.kept = kept;
        self.show = true;
    }

    #[must_use]
    pub const fn kept(&self) -> &KeptDownloads {
        &self.kept
    }

    fn find(&mut self, key: &str) -> Option<&mut KeptDownload> {
        self.kept.items.iter_mut().find(|held| held.item.key == key)
    }

    /// The part of the list one profile sees. A file past its end reads as expired whatever it
    /// was, because it may not be played.
    #[must_use]
    pub fn view(&self, scope: Option<&str>) -> DownloadsView {
        DownloadsView {
            items: self
                .kept
                .items
                .iter()
                .filter(|held| Some(held.scope.as_str()) == scope)
                .map(|held| held.item.clone())
                .collect(),
            wifi_only: !self.kept.any_network,
        }
    }

    /// Mark what ran out. The file stays until the server refuses it: a clock that was wrong, or
    /// a longer end date, brings it back.
    pub fn expire(&mut self, now_ms: u64) {
        for held in &mut self.kept.items {
            if held.item.state == DownloadState::Done
                && held.item.expires_at_ms.is_some_and(|end| end <= now_ms)
            {
                held.item.state = DownloadState::Expired;
                self.write = true;
                self.show = true;
            }
        }
    }

    fn want(&mut self, key: &str) {
        if !self.wants.iter().any(|held| held == key) && self.asking.as_deref() != Some(key) {
            self.wants.push_back(String::from(key));
        }
    }

    /// Another profile is in use. Its files that are not whole are asked for first, then each
    /// whole one once, for its end date and because the rules may have changed.
    pub fn enter(&mut self, scope: Option<&str>) {
        self.scope = scope.map(String::from);
        self.wants.clear();
        self.asking = None;
        self.not_before = 0;
        self.show = true;
        let of = |wanted: fn(&KeptDownload) -> bool| {
            self.kept
                .items
                .iter()
                .filter(|held| Some(held.scope.as_str()) == scope && wanted(held))
                .map(|held| held.item.key.clone())
                .collect::<Vec<_>>()
        };
        let mut keys = of(|held| moving(held.item.state));
        keys.extend(of(|held| {
            held.sha256.is_some()
                && matches!(
                    held.item.state,
                    DownloadState::Done | DownloadState::Expired
                )
        }));
        self.wants.extend(keys);
    }

    /// The network is back, or someone is looking again.
    pub const fn cut_wait(&mut self) {
        self.not_before = 0;
    }

    /// The next request for a grant, when one can go.
    pub fn next_ask(&mut self, mono_ms: u64) -> Option<(String, DownloadAsk)> {
        let scope = self.scope.as_deref()?;
        if self.asking.is_some() || mono_ms < self.not_before {
            return None;
        }
        while let Some(key) = self.wants.pop_front() {
            if let Some(held) = self
                .kept
                .items
                .iter()
                .find(|held| held.item.key == key && held.scope == scope)
            {
                let ask = DownloadAsk {
                    title: held.item.title,
                    episode: held.item.episode.clone(),
                };
                self.asking = Some(key.clone());
                return Some((key, ask));
            }
        }
        None
    }

    #[must_use]
    pub fn next_wake(&self) -> Option<u64> {
        (self.asking.is_none() && !self.wants.is_empty()).then_some(self.not_before)
    }

    /// Something asked of one download by the viewer of `scope`.
    pub fn take(
        &mut self,
        scope: &str,
        op: DownloadOp,
        title: TitleKey,
        episode: Option<EpisodeRef>,
        card: Option<DownloadCard>,
        out: &mut Vec<EffectBody>,
    ) {
        let key = key_of(scope, title, episode.as_ref());
        let state = self.find(&key).map(|held| held.item.state);
        match (op, state) {
            (DownloadOp::Add, None) => {
                let Some(card) = card else { return };
                self.kept.items.push(KeptDownload {
                    scope: String::from(scope),
                    item: DownloadView {
                        key: key.clone(),
                        title,
                        episode,
                        card,
                        state: DownloadState::Queued,
                        bytes: 0,
                        total_bytes: None,
                        expires_at_ms: None,
                    },
                    sha256: None,
                });
                self.ask_again(&key);
            }
            (DownloadOp::Add, Some(state)) if moving(state) || state == DownloadState::Done => {}
            (DownloadOp::Add, Some(_)) | (DownloadOp::Resume, Some(DownloadState::Paused)) => {
                self.ask_again(&key);
            }
            (DownloadOp::Pause, Some(state)) if moving(state) => {
                self.set(&key, DownloadState::Paused);
                self.drop_ask(&key);
                out.push(told(TransferOp::Pause, key));
            }
            (DownloadOp::Remove, Some(_)) => {
                self.kept.items.retain(|held| held.item.key != key);
                self.drop_ask(&key);
                self.files.remove(&key);
                self.write = true;
                self.show = true;
                out.push(told(TransferOp::Remove, key));
            }
            _ => {}
        }
    }

    fn ask_again(&mut self, key: &str) {
        self.stale.remove(key);
        self.set(key, DownloadState::Queued);
        self.not_before = 0;
        self.want(key);
        self.write = true;
    }

    fn drop_ask(&mut self, key: &str) {
        self.wants.retain(|held| held != key);
    }

    fn set(&mut self, key: &str, state: DownloadState) {
        if let Some(held) = self.find(key)
            && held.item.state != state
        {
            held.item.state = state;
            self.write = true;
            self.show = true;
        }
    }

    pub fn wifi_only(&mut self, on: bool, out: &mut Vec<EffectBody>) {
        if self.kept.any_network != on {
            return;
        }
        self.kept.any_network = !on;
        self.write = true;
        self.show = true;
        for held in &self.kept.items {
            if moving(held.item.state)
                && let Some(file) = self.files.get_mut(&held.item.key)
            {
                file.wifi_only = on;
                out.push(start(held.item.key.clone(), file.clone()));
            }
        }
    }

    /// The answer to the last request for a grant.
    pub fn answered(&mut self, mono_ms: u64, answer: Answer, out: &mut Vec<EffectBody>) {
        let Some(key) = self.asking.take() else {
            return;
        };
        let wifi_only = !self.kept.any_network;
        let Some(held) = self.find(&key) else {
            return;
        };
        let state = held.item.state;
        let whole = matches!(state, DownloadState::Done | DownloadState::Expired);
        match answer {
            Answer::Grant(grant) if whole => {
                // Other bytes under the same title are another file. This one keeps its own end.
                if held.sha256.as_deref() == Some(grant.sha256.as_str())
                    && (state == DownloadState::Expired
                        || held.item.expires_at_ms != Some(grant.expires_at_ms))
                {
                    held.item.expires_at_ms = Some(grant.expires_at_ms);
                    let file = file_of(grant, wifi_only);
                    if state == DownloadState::Expired {
                        // The host may have dropped the file at its end, so it says what it holds.
                        held.item.state = DownloadState::Queued;
                        self.files.insert(key.clone(), file.clone());
                    }
                    self.write = true;
                    self.show = true;
                    out.push(start(key, file));
                }
            }
            Answer::Grant(_) if state == DownloadState::Paused => {}
            Answer::Grant(grant) => {
                if held.sha256.as_deref() != Some(grant.sha256.as_str()) {
                    held.item.bytes = 0;
                }
                held.item.state = DownloadState::Queued;
                held.item.total_bytes = Some(grant.total_bytes);
                held.item.expires_at_ms = Some(grant.expires_at_ms);
                held.sha256 = Some(grant.sha256.clone());
                self.write = true;
                self.show = true;
                let file = file_of(grant, wifi_only);
                self.files.insert(key.clone(), file.clone());
                out.push(start(key, file));
            }
            Answer::Refused if whole => {
                held.sha256 = None;
                held.item.bytes = 0;
                held.item.state = DownloadState::Expired;
                self.write = true;
                self.show = true;
                out.push(told(TransferOp::Remove, key));
            }
            Answer::Refused | Answer::Failed => {
                if moving(state) {
                    self.set(&key, DownloadState::Failed);
                }
            }
            Answer::Later(wait) if moving(state) || whole => {
                if moving(state) {
                    self.set(&key, DownloadState::WaitingConnection);
                }
                self.wants.push_front(key);
                self.not_before = mono_ms + wait.unwrap_or(RETRY_AFTER_MS);
            }
            Answer::Later(_) => {}
        }
    }

    /// How a file of the host is doing. A file nobody asked to keep is removed.
    pub fn report(
        &mut self,
        key: String,
        state: TransferState,
        bytes: Option<u64>,
        out: &mut Vec<EffectBody>,
    ) {
        let bytes = match state {
            TransferState::Gone => Some(0),
            _ => bytes,
        };
        self.show |= bytes.is_some();
        let Some(held) = self.kept.items.iter_mut().find(|held| held.item.key == key) else {
            if state != TransferState::Gone {
                out.push(told(TransferOp::Remove, key));
            }
            return;
        };
        let same_scope = self.scope.as_deref() == Some(held.scope.as_str());
        let was = held.item.state;
        if let Some(bytes) = bytes {
            held.item.bytes = bytes;
        }
        if was == DownloadState::Paused && state != TransferState::Done {
            return;
        }
        let next = match state {
            // What it said last before the server refused it.
            _ if was == DownloadState::Expired => return,
            TransferState::Running if was != DownloadState::Done => DownloadState::Running,
            TransferState::WaitingWifi if was != DownloadState::Done => DownloadState::WaitingWifi,
            TransferState::WaitingConnection if was != DownloadState::Done => {
                DownloadState::WaitingConnection
            }
            TransferState::Done => {
                self.files.remove(&key);
                self.stale.remove(&key);
                self.drop_ask(&key);
                if let Some(held) = self.find(&key) {
                    held.item.bytes = held.item.total_bytes.unwrap_or(held.item.bytes);
                }
                DownloadState::Done
            }
            TransferState::Stale | TransferState::Gone if moving(was) => {
                if !same_scope {
                    DownloadState::Queued
                } else {
                    let asked = self.stale.entry(key.clone()).or_default();
                    *asked += 1;
                    if *asked > STALE_MAX {
                        DownloadState::Failed
                    } else {
                        self.want(&key);
                        DownloadState::Queued
                    }
                }
            }
            TransferState::NoRoom => DownloadState::NoRoom,
            TransferState::Failed => DownloadState::Failed,
            TransferState::Gone => DownloadState::Failed,
            _ => return,
        };
        self.set(&key, next);
        if next == DownloadState::Running {
            self.line_moves();
        }
    }

    /// The host moves one file at a time and speaks of that one. Bytes that come for it say the
    /// network the others waited for is here, so they wait for their turn alone.
    fn line_moves(&mut self) {
        for held in &mut self.kept.items {
            if matches!(
                held.item.state,
                DownloadState::WaitingWifi | DownloadState::WaitingConnection
            ) {
                held.item.state = DownloadState::Queued;
                self.write = true;
                self.show = true;
            }
        }
    }

    /// Sign out, or another account: nothing of the last one stays.
    pub fn clear(&mut self, out: &mut Vec<EffectBody>) {
        self.scope = None;
        self.wants.clear();
        self.asking = None;
        self.not_before = 0;
        self.files.clear();
        self.stale.clear();
        if self.kept.items.is_empty() {
            return;
        }
        for held in self.kept.items.drain(..) {
            out.push(told(TransferOp::Remove, held.item.key));
        }
        self.write = true;
        self.show = true;
    }
}

fn file_of(grant: DownloadGrant, wifi_only: bool) -> TransferFile {
    TransferFile {
        url: grant.url,
        total_bytes: grant.total_bytes,
        sha256: grant.sha256,
        expires_at_ms: grant.expires_at_ms,
        wifi_only,
    }
}

const fn start(key: String, file: TransferFile) -> EffectBody {
    EffectBody::Transfer {
        op: TransferOp::Start,
        key,
        file: Some(file),
    }
}

const fn told(op: TransferOp, key: String) -> EffectBody {
    EffectBody::Transfer {
        op,
        key,
        file: None,
    }
}
