//! Resumable, profile-scoped offline media downloads over direct HTTP range transfers.
//!
//! Enforces `platform/offline` rights and expiry semantics, HTTPS-only URLs in production,
//! disabled redirects, no transparent decompression, strong-ETag 1 MiB resumable `Range` +
//! `If-Match` transfers with strict `206 Content-Range` verification, non-truncating `.part`
//! resume, full SHA-256 verification before atomic publish, and bounded quota accounting.

use std::collections::{HashMap, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use contract::play::DownloadGrant;
use contract::{EpisodeRef, TitleKey};
use offline::downloads::RightsPolicy;
use reqwest::header::{
    ACCEPT_ENCODING, CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_RANGE, ETAG, HeaderMap, IF_MATCH,
    RANGE,
};
use reqwest::{Client, StatusCode, Url, redirect};
use sha2::{Digest, Sha256};

use crate::adapters::{create_own_only, file_name, key_of, own_only};

const SUBDIR: &str = "offline-downloads";
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_STORE_BYTES: u64 = 20 * 1024 * 1024 * 1024;
const CONNECT_TIMEOUT_MS: u64 = 15_000;
const READ_TIMEOUT_MS: u64 = 30_000;
const STALE_PART_MS: u64 = 24 * 60 * 60 * 1000;
const CHECKPOINT_BYTES: u64 = 1024 * 1024;
const MAX_META_BYTES: u64 = 4096;
const MAX_RESUME_BYTES: u64 = 8192;
const MAX_URL_LENGTH: usize = 4096;
const MAX_ETAG_LENGTH: usize = 256;
const MAX_SCOPE_LENGTH: usize = 256;
const MAX_TITLE_LENGTH: usize = 512;
const MAX_LABEL_LENGTH: usize = 512;
const MAX_ENCODED_TITLE: usize = 2048;
const MAX_ENCODED_LABEL: usize = 2048;
const INTEGRITY_CACHE_SIZE: usize = 256;
const IO_BUF_BYTES: usize = 64 * 1024;

/// A verified, unexpired offline download belonging to a profile scope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedDownload {
    pub title: TitleKey,
    pub episode: Option<EpisodeRef>,
    pub label: Option<String>,
    /// How much of the disk it takes.
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileSignature {
    len: u64,
    modified_ns: u128,
    digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Meta {
    expires: u64,
    digest: String,
    scope_hash: String,
    bytes: u64,
    title: TitleKey,
    episode: Option<EpisodeRef>,
    label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Resume {
    url: String,
    digest: String,
    bytes: u64,
    expires: u64,
    scope_hash: String,
    etag: String,
    offset: u64,
}

#[derive(Default)]
struct IntegrityCache {
    order: VecDeque<String>,
    entries: HashMap<String, FileSignature>,
}

impl IntegrityCache {
    fn contains(&self, key: &str, sig: &FileSignature) -> bool {
        self.entries.get(key).is_some_and(|cached| cached == sig)
    }

    fn insert(&mut self, key: String, sig: FileSignature) {
        if self.entries.contains_key(&key) {
            self.order.retain(|item| item != &key);
        } else if self.entries.len() >= INTEGRITY_CACHE_SIZE
            && let Some(oldest) = self.order.pop_front()
        {
            self.entries.remove(&oldest);
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, sig);
    }

    fn remove(&mut self, key: &str) {
        self.entries.remove(key);
        self.order.retain(|item| item != key);
    }
}

struct ActiveAssetGuard<'a> {
    active: &'a Mutex<HashMap<String, usize>>,
    key: String,
}

impl<'a> ActiveAssetGuard<'a> {
    fn enter(active: &'a Mutex<HashMap<String, usize>>, key: &str) -> Self {
        let mut map = lock_unpoisoned(active);
        *map.entry(key.to_owned()).or_insert(0) += 1;
        Self {
            active,
            key: key.to_owned(),
        }
    }
}

impl Drop for ActiveAssetGuard<'_> {
    fn drop(&mut self) {
        let mut map = lock_unpoisoned(self.active);
        if let Some(count) = map.get_mut(&self.key) {
            if *count <= 1 {
                map.remove(&self.key);
            } else {
                *count -= 1;
            }
        }
    }
}

struct QuotaReservation<'a> {
    reserved: &'a Mutex<u64>,
    amount: u64,
}

impl Drop for QuotaReservation<'_> {
    fn drop(&mut self) {
        if self.amount > 0 {
            let mut guard = lock_unpoisoned(self.reserved);
            *guard = guard.saturating_sub(self.amount);
        }
    }
}

struct PublishingGuard<'a> {
    active: bool,
    dest: &'a Path,
    meta: &'a Path,
    folder: &'a Path,
    cache: &'a Mutex<IntegrityCache>,
    key: &'a str,
}

impl Drop for PublishingGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            let _ = std::fs::remove_file(self.dest);
            let _ = std::fs::remove_file(self.meta);
            lock_unpoisoned(self.cache).remove(self.key);
            sync_dir(self.folder);
        }
    }
}

/// Keeps and opens server-authorized direct media files under `<root>/offline-downloads/`.
pub struct FileDownloads {
    folder: PathBuf,
    client: Client,
    runtime: tokio::runtime::Runtime,
    max_store_bytes: u64,
    loopback_port: Option<u16>,
    item_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    active_assets: Mutex<HashMap<String, usize>>,
    reserved_bytes: Mutex<u64>,
    integrity_cache: Mutex<IntegrityCache>,
}

impl FileDownloads {
    /// Creates an offline downloads adapter storing assets under `<root>/offline-downloads/`.
    ///
    /// # Panics
    /// Panics if the internal Tokio runtime or TLS client cannot be initialized.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let folder = root.into().join(SUBDIR);
        let _ = std::fs::create_dir_all(&folder);
        let client = Client::builder()
            .redirect(redirect::Policy::none())
            .connect_timeout(Duration::from_millis(CONNECT_TIMEOUT_MS))
            .read_timeout(Duration::from_millis(READ_TIMEOUT_MS))
            .build()
            .expect("reqwest client builds");
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime builds");
        Self {
            folder,
            client,
            runtime,
            max_store_bytes: MAX_STORE_BYTES,
            loopback_port: None,
            item_locks: Mutex::new(HashMap::new()),
            active_assets: Mutex::new(HashMap::new()),
            reserved_bytes: Mutex::new(0),
            integrity_cache: Mutex::new(IntegrityCache::default()),
        }
    }

    /// Rewrites validated `https://` grant URLs to `http://127.0.0.1:<port>` for local fault
    /// tests while still rejecting non-HTTPS or credentialed grant URLs.
    #[doc(hidden)]
    #[must_use]
    pub const fn allow_loopback_http(mut self, port: u16) -> Self {
        self.loopback_port = Some(port);
        self
    }

    /// Overrides the store byte cap (defaults to 20 GiB).
    #[must_use]
    pub const fn with_max_store_bytes(mut self, max_bytes: u64) -> Self {
        self.max_store_bytes = max_bytes;
        self
    }

    /// Directory where `.media`, `.meta`, `.part`, and `.resume` files are kept.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Executes or resumes a server-authorized direct media download into `scope`.
    #[must_use]
    pub fn download(&self, scope: &str, grant: &DownloadGrant, label: Option<&str>) -> bool {
        if !valid_scope(scope)
            || grant.profile_id.trim().is_empty()
            || grant.profile_id.len() > MAX_SCOPE_LENGTH
        {
            return false;
        }
        let now_ms = current_time_ms();
        let rights = RightsPolicy {
            downloadable: true,
            expires_at_ms: Some(grant.expires_at_ms),
        };
        if !rights.is_permitted(now_ms)
            || grant.total_bytes == 0
            || grant.total_bytes > MAX_FILE_BYTES
            || !valid_sha256_hex(&grant.sha256)
            || !valid_url(&grant.url)
            || grant.title.to_string().len() > MAX_TITLE_LENGTH
            || label.is_some_and(|value| value.len() > MAX_LABEL_LENGTH)
        {
            return false;
        }
        let Some(connect_url) = self.connect_url(&grant.url) else {
            return false;
        };

        let key = asset_key(scope, grant.title, grant.episode.as_ref());
        let _active = ActiveAssetGuard::enter(&self.active_assets, &key);
        let item_lock = self.item_lock(&key);
        let _item_guard = lock_unpoisoned(&item_lock);

        if std::fs::create_dir_all(&self.folder).is_err() {
            return false;
        }

        let dest = self.data_file(&key);
        let meta = self.meta_file(&key);
        let scope_hash = sha256_hex(scope.as_bytes());

        // Reuse an already verified file only after rechecking its bytes against this fresh grant.
        if dest.is_file()
            && dest
                .metadata()
                .is_ok_and(|info| info.len() == grant.total_bytes)
            && read_meta(&meta).is_some_and(|existing| {
                existing.scope_hash == scope_hash
                    && existing.digest == grant.sha256
                    && existing.bytes == grant.total_bytes
                    && sha256_file(&dest).is_ok_and(|actual| actual == grant.sha256)
            })
        {
            if !rights.is_permitted(current_time_ms()) {
                return false;
            }
            if write_meta(
                &meta,
                grant.expires_at_ms,
                &grant.sha256,
                &scope_hash,
                grant.total_bytes,
                grant.title,
                grant.episode.as_ref(),
                label,
            ) {
                sync_dir(&self.folder);
                self.remember_integrity(&key, &dest, &grant.sha256);
                return true;
            }
        }

        let Some(_reservation) = self.reserve_quota(&key, grant.total_bytes) else {
            return false;
        };

        let tmp = self.part_file(&key);
        let metatmp = self.meta_part_file(&key);
        let resume_file = self.resume_file(&key);
        let resume = read_resume(&resume_file);
        let part_len = tmp.metadata().map(|info| info.len()).unwrap_or(0);

        let resume_match = resume.as_ref().filter(|entry| {
            entry.url == grant.url
                && entry.digest == grant.sha256
                && entry.bytes == grant.total_bytes
                && entry.scope_hash == scope_hash
                && is_strong_etag(&entry.etag)
                && tmp.is_file()
                && part_len >= entry.offset
                && entry.offset > 0
                && entry.offset < grant.total_bytes
        });

        let (offset, resume_etag) = if let Some(entry) = resume_match {
            if part_len > entry.offset {
                let trimmed = OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(&tmp)
                    .and_then(|file| {
                        own_only(&file)?;
                        file.set_len(entry.offset)?;
                        file.sync_all()
                    });
                if trimmed.is_err() {
                    let _ = std::fs::remove_file(&tmp);
                    let _ = std::fs::remove_file(&resume_file);
                    return false;
                }
            }
            (entry.offset, Some(entry.etag.as_str()))
        } else {
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::remove_file(&resume_file);
            (0_u64, None)
        };

        let mut hasher = Sha256::new();
        if offset > 0 {
            let Ok(prior) = File::open(&tmp) else {
                let _ = std::fs::remove_file(&tmp);
                let _ = std::fs::remove_file(&resume_file);
                return false;
            };
            let mut reader = BufReader::with_capacity(IO_BUF_BYTES, prior);
            let mut buf = [0_u8; IO_BUF_BYTES];
            let mut seen = 0_u64;
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(read) => {
                        seen = seen.saturating_add(read as u64);
                        hasher.update(&buf[..read]);
                    }
                    Err(_) => {
                        let _ = std::fs::remove_file(&tmp);
                        let _ = std::fs::remove_file(&resume_file);
                        return false;
                    }
                }
            }
            if seen != offset {
                let _ = std::fs::remove_file(&tmp);
                let _ = std::fs::remove_file(&resume_file);
                return false;
            }
        }

        let transfer_ok = self.block_on(self.transfer(
            grant,
            &rights,
            &connect_url,
            &scope_hash,
            offset,
            resume_etag,
            &tmp,
            &resume_file,
            hasher,
        ));
        if !transfer_ok {
            let _ = std::fs::remove_file(&metatmp);
            return false;
        }

        if !write_meta(
            &metatmp,
            grant.expires_at_ms,
            &grant.sha256,
            &scope_hash,
            grant.total_bytes,
            grant.title,
            grant.episode.as_ref(),
            label,
        ) {
            let _ = std::fs::remove_file(&metatmp);
            return false;
        }

        // Remove stale metadata first so a crash cannot pair old metadata with new media bytes.
        let _ = std::fs::remove_file(&meta);
        let mut publishing = PublishingGuard {
            active: true,
            dest: &dest,
            meta: &meta,
            folder: &self.folder,
            cache: &self.integrity_cache,
            key: &key,
        };
        if std::fs::rename(&tmp, &dest).is_err() || std::fs::rename(&metatmp, &meta).is_err() {
            let _ = std::fs::remove_file(&metatmp);
            return false;
        }
        let _ = std::fs::remove_file(&resume_file);
        let _ = std::fs::remove_file(self.resume_tmp_file(&key));
        sync_dir(&self.folder);
        self.remember_integrity(&key, &dest, &grant.sha256);
        publishing.active = false;
        true
    }

    #[allow(clippy::too_many_arguments)]
    async fn transfer(
        &self,
        grant: &DownloadGrant,
        rights: &RightsPolicy,
        connect_url: &str,
        scope_hash: &str,
        offset: u64,
        resume_etag: Option<&str>,
        tmp: &Path,
        resume_file: &Path,
        mut hasher: Sha256,
    ) -> bool {
        let mut request = self
            .client
            .get(connect_url)
            .header(ACCEPT_ENCODING, "identity");
        if offset > 0 {
            let Some(expected_etag) = resume_etag else {
                return false;
            };
            request = request
                .header(RANGE, format!("bytes={offset}-"))
                .header(IF_MATCH, expected_etag);
        }

        let Ok(mut response) = request.send().await else {
            return false;
        };
        if response.url().as_str() != connect_url {
            if offset > 0 {
                discard_partial(tmp, resume_file);
            }
            return false;
        }

        let status = response.status();
        if offset == 0 && status != StatusCode::OK {
            return false;
        }
        if offset > 0 && status != StatusCode::PARTIAL_CONTENT {
            discard_partial(tmp, resume_file);
            return false;
        }

        let headers = response.headers();
        if has_duplicate_header(headers, CONTENT_ENCODING)
            || has_duplicate_header(headers, ETAG)
            || has_duplicate_header(headers, CONTENT_RANGE)
            || has_duplicate_header(headers, CONTENT_LENGTH)
        {
            if offset > 0 {
                discard_partial(tmp, resume_file);
            }
            return false;
        }

        if let Some(encoding) = single_header_str(headers, CONTENT_ENCODING)
            && !encoding.trim().is_empty()
            && !encoding.trim().eq_ignore_ascii_case("identity")
        {
            if offset > 0 {
                discard_partial(tmp, resume_file);
            }
            return false;
        }

        let etag = single_header_str(headers, ETAG).map(str::to_owned);
        if offset > 0 {
            let Some(expected_etag) = resume_etag else {
                discard_partial(tmp, resume_file);
                return false;
            };
            if !etag
                .as_deref()
                .is_some_and(|tag| is_strong_etag(tag) && tag == expected_etag)
            {
                discard_partial(tmp, resume_file);
                return false;
            }
        }

        let expected_length = grant.total_bytes.saturating_sub(offset);
        if let Some(raw_len) = single_header_str(headers, CONTENT_LENGTH) {
            let Ok(declared_len) = raw_len.trim().parse::<u64>() else {
                if offset > 0 {
                    discard_partial(tmp, resume_file);
                }
                return false;
            };
            if declared_len != expected_length {
                if offset > 0 {
                    discard_partial(tmp, resume_file);
                }
                return false;
            }
        } else if let Some(declared_len) = response.content_length()
            && declared_len != expected_length
        {
            if offset > 0 {
                discard_partial(tmp, resume_file);
            }
            return false;
        }

        if offset > 0 {
            let expected_range = format!(
                "bytes {offset}-{}/{}",
                grant.total_bytes - 1,
                grant.total_bytes
            );
            if single_header_str(headers, CONTENT_RANGE) != Some(expected_range.as_str()) {
                discard_partial(tmp, resume_file);
                return false;
            }
        }

        let strong_etag = etag.as_deref().filter(|tag| is_strong_etag(tag));
        if offset == 0
            && let Some(tag) = strong_etag
        {
            let _ = self.write_resume(resume_file, grant, scope_hash, tag, 0);
        }

        let file = if offset == 0 {
            create_own_only(tmp).and_then(|file| {
                own_only(&file)?;
                Ok(file)
            })
        } else {
            OpenOptions::new()
                .read(true)
                .write(true)
                .open(tmp)
                .and_then(|mut file| {
                    own_only(&file)?;
                    file.seek(SeekFrom::Start(offset))?;
                    Ok(file)
                })
        };
        let Ok(file) = file else {
            return false;
        };

        let mut writer = BufWriter::with_capacity(IO_BUF_BYTES, file);
        let mut count = offset;
        let mut last_checkpoint = offset;

        loop {
            if !rights.is_permitted(current_time_ms()) {
                return false;
            }
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    let Some(next_count) = count.checked_add(chunk.len() as u64) else {
                        return false;
                    };
                    if next_count > grant.total_bytes || next_count > MAX_FILE_BYTES {
                        return false;
                    }
                    count = next_count;
                    hasher.update(&chunk);
                    if writer.write_all(&chunk).is_err() {
                        return false;
                    }
                    if let Some(tag) = strong_etag
                        && count.saturating_sub(last_checkpoint) >= CHECKPOINT_BYTES
                    {
                        if writer.flush().is_err() || writer.get_ref().sync_all().is_err() {
                            return false;
                        }
                        if self
                            .write_resume(resume_file, grant, scope_hash, tag, count)
                            .is_err()
                        {
                            return false;
                        }
                        last_checkpoint = count;
                    }
                }
                Ok(None) => break,
                Err(_) => {
                    let _ = writer.flush();
                    let _ = writer.get_ref().sync_all();
                    return false;
                }
            }
        }

        if writer.flush().is_err() || writer.get_ref().sync_all().is_err() {
            return false;
        }
        let actual = digest_to_hex(&hasher.finalize());
        if count != grant.total_bytes
            || actual != grant.sha256
            || !rights.is_permitted(current_time_ms())
        {
            if count == grant.total_bytes && actual != grant.sha256 {
                discard_partial(tmp, resume_file);
            }
            return false;
        }
        true
    }

    /// Returns a `file:///` URL if the asset is present, unexpired, and SHA-256 verified.
    #[must_use]
    pub fn ready(
        &self,
        scope: &str,
        title: TitleKey,
        episode: Option<EpisodeRef>,
    ) -> Option<String> {
        if !valid_scope(scope) {
            return None;
        }
        let key = asset_key(scope, title, episode.as_ref());
        let _active = ActiveAssetGuard::enter(&self.active_assets, &key);
        let item_lock = self.item_lock(&key);
        let _item_guard = lock_unpoisoned(&item_lock);
        self.ready_locked(&key, &sha256_hex(scope.as_bytes()), current_time_ms())
    }

    fn ready_locked(&self, key: &str, scope_hash: &str, now_ms: u64) -> Option<String> {
        let data = self.data_file(key);
        let meta = self.meta_file(key);
        let metadata = read_meta(&meta)?;
        let data_len = data.metadata().ok()?.len();
        let policy = RightsPolicy {
            downloadable: true,
            expires_at_ms: Some(metadata.expires),
        };
        if metadata.scope_hash != scope_hash
            || !policy.is_permitted(now_ms)
            || data_len != metadata.bytes
            || data_len == 0
            || !valid_sha256_hex(&metadata.digest)
        {
            if now_ms >= metadata.expires {
                let _ = std::fs::remove_file(&data);
                let _ = std::fs::remove_file(&meta);
                lock_unpoisoned(&self.integrity_cache).remove(key);
            }
            return None;
        }

        let sig = file_signature(&data, &metadata.digest)?;
        let valid = lock_unpoisoned(&self.integrity_cache).contains(key, &sig)
            || match sha256_file(&data) {
                Ok(actual) if actual == metadata.digest => {
                    self.remember_integrity(key, &data, &metadata.digest);
                    true
                }
                _ => {
                    lock_unpoisoned(&self.integrity_cache).remove(key);
                    false
                }
            };
        if valid {
            file_url(&data)
        } else {
            let _ = std::fs::remove_file(&data);
            let _ = std::fs::remove_file(&meta);
            None
        }
    }

    /// Deletes any completed or partial download files for `(scope, title, episode)`.
    #[must_use]
    pub fn remove(&self, scope: &str, title: TitleKey, episode: Option<EpisodeRef>) -> bool {
        if !valid_scope(scope) {
            return false;
        }
        let key = asset_key(scope, title, episode.as_ref());
        let _active = ActiveAssetGuard::enter(&self.active_assets, &key);
        let item_lock = self.item_lock(&key);
        let _item_guard = lock_unpoisoned(&item_lock);

        lock_unpoisoned(&self.integrity_cache).remove(&key);
        let files = [
            self.data_file(&key),
            self.meta_file(&key),
            self.part_file(&key),
            self.meta_part_file(&key),
            self.resume_file(&key),
            self.resume_tmp_file(&key),
        ];
        files
            .into_iter()
            .all(|path| !path.exists() || std::fs::remove_file(&path).is_ok())
    }

    /// Lists every verified, unexpired download belonging to `scope`.
    #[must_use]
    pub fn list(&self, scope: &str) -> Vec<SavedDownload> {
        if !valid_scope(scope) {
            return Vec::new();
        }
        let Ok(entries) = std::fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let scope_hash = sha256_hex(scope.as_bytes());
        let now_ms = current_time_ms();
        let mut items = Vec::new();
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let Some(key) = name.strip_suffix(".meta") else {
                continue;
            };
            let Some(metadata) = read_meta(&entry.path()) else {
                continue;
            };
            if metadata.scope_hash != scope_hash || now_ms >= metadata.expires {
                continue;
            }
            if asset_key(scope, metadata.title, metadata.episode.as_ref()) != key {
                continue;
            }
            if self
                .ready(scope, metadata.title, metadata.episode.clone())
                .is_none()
            {
                continue;
            }
            items.push(SavedDownload {
                title: metadata.title,
                episode: metadata.episode,
                label: metadata.label,
                bytes: metadata.bytes,
            });
        }
        items.sort_by(|left, right| {
            (
                left.title,
                left.episode.as_ref().map(|ep| (ep.season, ep.episode)),
                left.label.as_deref(),
            )
                .cmp(&(
                    right.title,
                    right.episode.as_ref().map(|ep| (ep.season, ep.episode)),
                    right.label.as_deref(),
                ))
        });
        items
    }

    /// Removes expired completed downloads (evaluated at `now_ms`) and stale orphaned partials.
    #[must_use]
    pub fn purge_expired(&self, now_ms: u64) -> usize {
        self.clean_expired_and_stale(now_ms)
    }

    fn clean_expired_and_stale(&self, now_ms: u64) -> usize {
        let Ok(entries) = std::fs::read_dir(&self.folder) else {
            return 0;
        };
        let mut purged_expired = 0_usize;
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if let Some(key) = name
                .strip_suffix(".meta.part")
                .or_else(|| name.strip_suffix(".part"))
            {
                if is_stale(&path, now_ms) && self.is_asset_idle(key) {
                    let _ = std::fs::remove_file(&path);
                }
            } else if let Some(key) = name.strip_suffix(".media") {
                if self.is_asset_idle(key)
                    && !self.meta_file(key).exists()
                    && is_stale(&path, now_ms)
                {
                    let _ = std::fs::remove_file(&path);
                    lock_unpoisoned(&self.integrity_cache).remove(key);
                }
            } else if let Some(key) = name
                .strip_suffix(".resume.tmp")
                .or_else(|| name.strip_suffix(".resume"))
            {
                if self.is_asset_idle(key) {
                    let partial_exists = self.part_file(key).exists();
                    let complete = self.meta_file(key).exists();
                    if complete || !partial_exists || is_stale(&path, now_ms) {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            } else if let Some(key) = name.strip_suffix(".meta")
                && self.is_asset_idle(key)
                && read_meta(&path).is_some_and(|meta| now_ms >= meta.expires)
            {
                let item_lock = self.item_lock(key);
                let _guard = lock_unpoisoned(&item_lock);
                let _ = std::fs::remove_file(self.data_file(key));
                let _ = std::fs::remove_file(&path);
                lock_unpoisoned(&self.integrity_cache).remove(key);
                purged_expired += 1;
            }
        }
        purged_expired
    }

    fn reserve_quota(&self, key: &str, total_bytes: u64) -> Option<QuotaReservation<'_>> {
        self.clean_expired_and_stale(current_time_ms());
        let mut guard = lock_unpoisoned(&self.reserved_bytes);
        let current = std::fs::read_dir(&self.folder)
            .ok()?
            .flatten()
            .filter(|entry| {
                entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| name.ends_with(".media") || name.ends_with(".part"))
            })
            .filter_map(|entry| entry.metadata().ok().map(|meta| meta.len()))
            .fold(0_u64, u64::saturating_add);
        let partial = self
            .part_file(key)
            .metadata()
            .map(|meta| meta.len())
            .unwrap_or(0);
        if partial > total_bytes || partial > MAX_FILE_BYTES {
            return None;
        }
        let need = total_bytes.saturating_sub(partial);
        let projected = current.checked_add(*guard)?.checked_add(need)?;
        if projected <= self.max_store_bytes {
            *guard = (*guard).checked_add(need)?;
            Some(QuotaReservation {
                reserved: &self.reserved_bytes,
                amount: need,
            })
        } else {
            None
        }
    }

    fn write_resume(
        &self,
        file: &Path,
        grant: &DownloadGrant,
        scope_hash: &str,
        etag: &str,
        offset: u64,
    ) -> std::io::Result<()> {
        let mut temp_name = file.as_os_str().to_os_string();
        temp_name.push(".tmp");
        let temp = PathBuf::from(temp_name);
        let payload = format!(
            "{}\n{}\n{}\n{}\n{}\n{}\n{}",
            grant.url,
            grant.sha256,
            grant.total_bytes,
            grant.expires_at_ms,
            scope_hash,
            etag,
            offset
        );
        if payload.len() as u64 > MAX_RESUME_BYTES {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "resume metadata exceeds maximum size",
            ));
        }
        {
            let mut out = create_own_only(&temp)?;
            own_only(&out)?;
            out.write_all(payload.as_bytes())?;
            out.sync_all()?;
        }
        if let Err(err) = std::fs::rename(&temp, file) {
            let _ = std::fs::remove_file(&temp);
            return Err(err);
        }
        Ok(())
    }

    fn connect_url(&self, grant_url: &str) -> Option<String> {
        let parsed = Url::parse(grant_url).ok()?;
        if !parsed.scheme().eq_ignore_ascii_case("https") {
            return None;
        }
        if let Some(port) = self.loopback_port {
            let mut path_and_query = parsed.path().to_owned();
            if let Some(query) = parsed.query() {
                path_and_query.push('?');
                path_and_query.push_str(query);
            }
            Some(format!("http://127.0.0.1:{port}{path_and_query}"))
        } else {
            Some(grant_url.to_owned())
        }
    }

    fn block_on<F>(&self, future: F) -> F::Output
    where
        F: std::future::Future + Send,
        F::Output: Send,
    {
        if tokio::runtime::Handle::try_current().is_ok() {
            std::thread::scope(|scope| {
                scope
                    .spawn(|| self.runtime.block_on(future))
                    .join()
                    .expect("download worker thread completes")
            })
        } else {
            self.runtime.block_on(future)
        }
    }

    fn item_lock(&self, key: &str) -> Arc<Mutex<()>> {
        let mut locks = lock_unpoisoned(&self.item_locks);
        Arc::clone(
            locks
                .entry(key.to_owned())
                .or_insert_with(|| Arc::new(Mutex::new(()))),
        )
    }

    fn is_asset_idle(&self, key: &str) -> bool {
        !lock_unpoisoned(&self.active_assets).contains_key(key)
    }

    fn remember_integrity(&self, key: &str, file: &Path, digest: &str) {
        if let Some(sig) = file_signature(file, digest) {
            lock_unpoisoned(&self.integrity_cache).insert(key.to_owned(), sig);
        }
    }

    fn data_file(&self, key: &str) -> PathBuf {
        self.folder.join(format!("{key}.media"))
    }

    fn meta_file(&self, key: &str) -> PathBuf {
        self.folder.join(format!("{key}.meta"))
    }

    fn part_file(&self, key: &str) -> PathBuf {
        self.folder.join(format!("{key}.part"))
    }

    fn meta_part_file(&self, key: &str) -> PathBuf {
        self.folder.join(format!("{key}.meta.part"))
    }

    fn resume_file(&self, key: &str) -> PathBuf {
        self.folder.join(format!("{key}.resume"))
    }

    fn resume_tmp_file(&self, key: &str) -> PathBuf {
        self.folder.join(format!("{key}.resume.tmp"))
    }
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Keep these words as a file of this name in the viewer's own Downloads folder, beside and never
/// over one that is there. False where it could not be written.
#[must_use]
pub fn save_file(name: &str, text: &str) -> bool {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    home.is_some_and(|home| save_file_in(&Path::new(&home).join("Downloads"), name, text))
}

fn save_file_in(folder: &Path, name: &str, text: &str) -> bool {
    use std::io::Write as _;
    let (stem, end) = name.rsplit_once('.').unwrap_or((name, "txt"));
    if fs::create_dir_all(folder).is_err() {
        return false;
    }
    for copy in 1..100 {
        let file = if copy == 1 {
            folder.join(format!("{stem}.{end}"))
        } else {
            folder.join(format!("{stem}-{copy}.{end}"))
        };
        match fs::File::create_new(&file) {
            Ok(mut out) => return out.write_all(text.as_bytes()).is_ok(),
            Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return false,
        }
    }
    false
}

fn current_time_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |dur| u64::try_from(dur.as_millis()).unwrap_or(u64::MAX))
}

fn is_stale(path: &Path, now_ms: u64) -> bool {
    let Ok(meta) = path.metadata() else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    let modified_ms = modified
        .duration_since(UNIX_EPOCH)
        .map_or(0, |dur| u64::try_from(dur.as_millis()).unwrap_or(u64::MAX));
    now_ms.saturating_sub(modified_ms) > STALE_PART_MS
}

fn valid_scope(scope: &str) -> bool {
    !scope.trim().is_empty() && scope.len() <= MAX_SCOPE_LENGTH
}

fn valid_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn valid_url(value: &str) -> bool {
    if value.len() > MAX_URL_LENGTH || value.contains('\r') || value.contains('\n') {
        return false;
    }
    let Ok(parsed) = Url::parse(value) else {
        return false;
    };
    parsed.scheme().eq_ignore_ascii_case("https")
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.host_str().is_some()
}

fn is_strong_etag(tag: &str) -> bool {
    if tag.len() > MAX_ETAG_LENGTH {
        return false;
    }
    let Some(inner) = tag
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    else {
        return false;
    };
    inner
        .bytes()
        .all(|byte| byte == b'!' || (b'#'..=b'~').contains(&byte) || byte >= 0x80)
}

fn has_duplicate_header(headers: &HeaderMap, name: reqwest::header::HeaderName) -> bool {
    let mut values = headers.get_all(name).iter();
    values.next().is_some() && values.next().is_some()
}

fn single_header_str(headers: &HeaderMap, name: reqwest::header::HeaderName) -> Option<&str> {
    let mut values = headers.get_all(name).iter();
    let first = values.next()?;
    if values.next().is_some() {
        return None;
    }
    first.to_str().ok()
}

fn discard_partial(tmp: &Path, resume_file: &Path) {
    let _ = std::fs::remove_file(tmp);
    let _ = std::fs::remove_file(resume_file);
}

fn asset_key(scope: &str, title: TitleKey, episode: Option<&EpisodeRef>) -> String {
    let season = episode.map_or_else(String::new, |ep| ep.season.to_string());
    let ep_num = episode.map_or_else(String::new, |ep| ep.episode.to_string());
    let raw = format!("{scope}\n{title}\n{season}\n{ep_num}");
    sha256_hex(raw.as_bytes())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    digest_to_hex(&hasher.finalize())
}

fn sha256_file(path: &Path) -> std::io::Result<String> {
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(IO_BUF_BYTES, file);
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; IO_BUF_BYTES];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(digest_to_hex(&hasher.finalize()))
}

fn digest_to_hex(digest: &[u8]) -> String {
    let mut out = String::with_capacity(digest.len() * 2);
    for &byte in digest {
        out.push(char::from_digit(u32::from(byte >> 4), 16).unwrap_or('0'));
        out.push(char::from_digit(u32::from(byte & 15), 16).unwrap_or('0'));
    }
    out
}

fn file_signature(path: &Path, digest: &str) -> Option<FileSignature> {
    let meta = path.metadata().ok()?;
    let modified = meta.modified().ok()?;
    let modified_ns = modified
        .duration_since(UNIX_EPOCH)
        .map_or(0, |dur| dur.as_nanos());
    Some(FileSignature {
        len: meta.len(),
        modified_ns,
        digest: digest.to_owned(),
    })
}

fn file_url(path: &Path) -> Option<String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(path)
    };
    Url::from_file_path(absolute).ok().map(String::from)
}

#[allow(clippy::too_many_arguments)]
fn write_meta(
    path: &Path,
    expires: u64,
    digest: &str,
    scope_hash: &str,
    bytes: u64,
    title: TitleKey,
    episode: Option<&EpisodeRef>,
    label: Option<&str>,
) -> bool {
    let title_str = title.to_string();
    if title_str.len() > MAX_TITLE_LENGTH
        || label.is_some_and(|value| value.len() > MAX_LABEL_LENGTH)
    {
        return false;
    }
    let encoded_title = file_name(&title_str);
    let encoded_label = label.map_or_else(String::new, file_name);
    if encoded_title.len() > MAX_ENCODED_TITLE || encoded_label.len() > MAX_ENCODED_LABEL {
        return false;
    }
    let season = episode.map_or_else(String::new, |ep| ep.season.to_string());
    let ep_num = episode.map_or_else(String::new, |ep| ep.episode.to_string());
    let content = format!(
        "{expires}\n{digest}\n{scope_hash}\n{bytes}\n{encoded_title}\n{season}\n{ep_num}\n{encoded_label}"
    );
    if content.len() as u64 > MAX_META_BYTES {
        return false;
    }
    create_own_only(path)
        .and_then(|mut file| {
            own_only(&file)?;
            file.write_all(content.as_bytes())?;
            file.sync_all()
        })
        .is_ok()
}

fn read_meta(path: &Path) -> Option<Meta> {
    let file_meta = path.metadata().ok()?;
    if !file_meta.is_file() || file_meta.len() > MAX_META_BYTES {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.len() != 8 {
        return None;
    }
    if lines[4].len() > MAX_ENCODED_TITLE || lines[7].len() > MAX_ENCODED_LABEL {
        return None;
    }
    let expires = lines[0].parse().ok()?;
    let digest = lines[1].to_owned();
    if !valid_sha256_hex(&digest) {
        return None;
    }
    let scope_hash = lines[2].to_owned();
    if !valid_sha256_hex(&scope_hash) {
        return None;
    }
    let bytes = lines[3].parse().ok()?;
    let title_str = key_of(lines[4])?;
    let title = TitleKey::parse(&title_str).ok()?;
    let episode = match (lines[5].is_empty(), lines[6].is_empty()) {
        (true, true) => None,
        (false, false) => {
            let season = lines[5].parse().ok()?;
            let episode = lines[6].parse().ok()?;
            Some(EpisodeRef { season, episode })
        }
        _ => return None,
    };
    let label = if lines[7].is_empty() {
        None
    } else {
        Some(key_of(lines[7])?)
    };
    Some(Meta {
        expires,
        digest,
        scope_hash,
        bytes,
        title,
        episode,
        label,
    })
}

fn read_resume(path: &Path) -> Option<Resume> {
    let file_meta = path.metadata().ok()?;
    if !file_meta.is_file() || file_meta.len() > MAX_RESUME_BYTES {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.len() != 7
        || lines[0].len() > MAX_URL_LENGTH
        || !valid_sha256_hex(lines[1])
        || !valid_sha256_hex(lines[4])
        || lines[5].len() > MAX_ETAG_LENGTH
    {
        return None;
    }
    Some(Resume {
        url: lines[0].to_owned(),
        digest: lines[1].to_owned(),
        bytes: lines[2].parse().ok()?,
        expires: lines[3].parse().ok()?,
        scope_hash: lines[4].to_owned(),
        etag: lines[5].to_owned(),
        offset: lines[6].parse().ok()?,
    })
}

fn sync_dir(folder: &Path) {
    if let Ok(dir) = File::open(folder) {
        let _ = dir.sync_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strong_etag_accepts_quoted_and_rejects_weak_or_unquoted() {
        assert!(is_strong_etag(r#""happy-1""#));
        assert!(is_strong_etag(r#""v1/abc_123!""#));
        assert!(!is_strong_etag(r#"W/"weak-1""#));
        assert!(!is_strong_etag("unquoted"));
        assert!(!is_strong_etag("\"has space\""));
        assert!(!is_strong_etag("\"has\nnewline\""));
    }

    #[test]
    fn valid_url_requires_https_and_forbids_userinfo_or_newlines() {
        assert!(valid_url("https://cdn.example/movie.mp4?token=1"));
        assert!(!valid_url("http://127.0.0.1:8080/movie.mp4"));
        assert!(!valid_url("https://user:pass@cdn.example/movie.mp4"));
        assert!(!valid_url("https://cdn.example/movie.mp4\r\nInjected: 1"));
    }

    #[test]
    fn quota_reservation_restores_reserved_bytes_on_drop_and_refuses_overflow() {
        let dir = std::env::temp_dir().join(format!("desktop-dl-quota-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let dl = FileDownloads::new(&dir).with_max_store_bytes(100);

        {
            let guard = dl.reserve_quota("k1", 80).expect("fits in 100-byte cap");
            assert_eq!(*lock_unpoisoned(&dl.reserved_bytes), 80);
            assert!(dl.reserve_quota("k2", 30).is_none());
            drop(guard);
        }

        assert_eq!(*lock_unpoisoned(&dl.reserved_bytes), 0);
        assert!(dl.reserve_quota("k2", 100).is_some());
        assert_eq!(*lock_unpoisoned(&dl.reserved_bytes), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn expired_and_oversized_grants_are_refused_before_network() {
        let dir = std::env::temp_dir().join(format!("desktop-dl-grant-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let dl = FileDownloads::new(&dir);
        let expired = DownloadGrant {
            title: TitleKey::parse("movie:1").unwrap(),
            episode: None,
            profile_id: "p1".to_owned(),
            url: "https://cdn.example/video.mp4".to_owned(),
            total_bytes: 16,
            sha256: "a".repeat(64),
            expires_at_ms: 1,
        };
        assert!(!dl.download("p1", &expired, None));

        let bad_sha = DownloadGrant {
            expires_at_ms: current_time_ms() + 60_000,
            sha256: "not-a-sha".to_owned(),
            ..expired
        };
        assert!(!dl.download("p1", &bad_sha, None));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
