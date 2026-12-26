//! Native desktop WebAssembly game launcher and save-state runner powered by `game-host`.
//!
//! Instantiates built-in zero-import ABI v1 games (`paddle`, `plasma`, `breakwater`) inside
//! `wasmi` when a user selects a game from the opt-in `ScreenName::Games` surface, maps keyboard controls to
//! `game-host` button masks, and persists SHA-256-verified [`SaveStateSnapshot`]s via [`Store`].

use contract::screen::{Screen, ScreenName};
use game_host::{
    BUTTON_BACK, BUTTON_DOWN, BUTTON_LEFT, BUTTON_OK, BUTTON_RIGHT, BUTTON_UP, Game, GameError,
    SAVE_SCHEMA_VERSION, SCREEN_BYTES, SaveStateSnapshot, screen_digest,
};

use crate::ports::Store;
use crate::surfaces::Ask;

const PADDLE_WASM: &[u8] = include_bytes!("../../../platform/games/host/tests/paddle.wasm");
const PLASMA_WASM: &[u8] = include_bytes!("../../../platform/games/host/tests/plasma.wasm");
const BREAKWATER_WASM: &[u8] = include_bytes!("../../../platform/games/breakwater/breakwater.wasm");

const SAVE_KEY_PREFIX: &str = "games/save/";

/// Built-in sandboxed Wasm games listed on the opt-in Games screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinGame {
    Paddle,
    Plasma,
    Breakwater,
}

impl BuiltinGame {
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Paddle => "paddle",
            Self::Plasma => "plasma",
            Self::Breakwater => "breakwater",
        }
    }

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Paddle => "Paddle",
            Self::Plasma => "Plasma",
            Self::Breakwater => "Signal at Breakwater Point",
        }
    }

    #[must_use]
    pub const fn route(self) -> &'static str {
        match self {
            Self::Paddle => "/games/paddle",
            Self::Plasma => "/games/plasma",
            Self::Breakwater => "/games/breakwater",
        }
    }

    #[must_use]
    pub const fn wasm_bytes(self) -> &'static [u8] {
        match self {
            Self::Paddle => PADDLE_WASM,
            Self::Plasma => PLASMA_WASM,
            Self::Breakwater => BREAKWATER_WASM,
        }
    }

    /// Resolve a built-in game from either a route (`"/games/paddle"`) or bare id (`"paddle"`).
    #[must_use]
    pub fn from_target(target: &str) -> Option<Self> {
        let trimmed = target.trim().trim_end_matches('/');
        let id = trimmed.strip_prefix("/games/").unwrap_or(trimmed);
        if id.eq_ignore_ascii_case("paddle") {
            Some(Self::Paddle)
        } else if id.eq_ignore_ascii_case("plasma") {
            Some(Self::Plasma)
        } else if id.eq_ignore_ascii_case("breakwater") {
            Some(Self::Breakwater)
        } else {
            None
        }
    }
}

/// Keyboard controls forwarded from a desktop window into a running game session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameKey {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
}

impl GameKey {
    #[must_use]
    pub const fn bit(self) -> u32 {
        match self {
            Self::Up => BUTTON_UP,
            Self::Down => BUTTON_DOWN,
            Self::Left => BUTTON_LEFT,
            Self::Right => BUTTON_RIGHT,
            Self::Ok => BUTTON_OK,
            Self::Back => BUTTON_BACK,
        }
    }

    /// Convert a slice of active keyboard keys into a `game-host` bitmask.
    #[must_use]
    pub fn mask(keys: &[Self]) -> u32 {
        keys.iter().fold(0u32, |acc, k| acc | k.bit())
    }
}

/// Errors returned while launching, stepping, or persisting a native desktop game session.
#[derive(Debug)]
pub enum DesktopGameError {
    UnknownGame(String),
    Host(GameError),
    Persistence(String),
}

impl std::fmt::Display for DesktopGameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownGame(target) => write!(f, "unknown desktop game `{target}`"),
            Self::Host(err) => write!(f, "game host error: {err}"),
            Self::Persistence(msg) => write!(f, "game save persistence error: {msg}"),
        }
    }
}

impl std::error::Error for DesktopGameError {}

impl From<GameError> for DesktopGameError {
    fn from(err: GameError) -> Self {
        Self::Host(err)
    }
}

/// Active `wasmi` game instance paired with its profile/game isolation metadata.
pub struct DesktopGameSession {
    game_id: BuiltinGame,
    profile_id: String,
    instance: Game,
    framebuffer: Vec<u8>,
}

impl DesktopGameSession {
    #[must_use]
    pub const fn game(&self) -> BuiltinGame {
        self.game_id
    }

    #[must_use]
    pub fn profile_id(&self) -> &str {
        &self.profile_id
    }

    /// Step one frame with pressed keyboard keys and return the `320x180` RGBA framebuffer.
    pub fn step_keys(&mut self, now_ms: u64, keys: &[GameKey]) -> Result<&[u8], DesktopGameError> {
        self.step_mask(now_ms, GameKey::mask(keys))
    }

    /// Step one frame with a raw button bitmask and return the `320x180` RGBA framebuffer.
    pub fn step_mask(&mut self, now_ms: u64, buttons: u32) -> Result<&[u8], DesktopGameError> {
        let frame = self.instance.frame(now_ms, buttons)?;
        self.framebuffer.clear();
        self.framebuffer.extend_from_slice(frame);
        Ok(&self.framebuffer)
    }

    #[must_use]
    pub fn framebuffer(&self) -> &[u8] {
        &self.framebuffer
    }

    #[must_use]
    pub fn screen_digest(&self) -> [u8; 32] {
        screen_digest(&self.framebuffer)
    }

    #[must_use]
    pub fn last_frame_fuel(&self) -> u64 {
        self.instance.last_frame_fuel()
    }

    /// Export a bounded (`<= 256 KiB`), SHA-256-verified save snapshot.
    pub fn export_snapshot(&self) -> Result<SaveStateSnapshot, DesktopGameError> {
        Ok(self
            .instance
            .export_save_state(self.profile_id.as_str(), self.game_id.id())?)
    }

    /// Verify and restore a [`SaveStateSnapshot`] into this running instance.
    pub fn import_snapshot(
        &mut self,
        snapshot: &SaveStateSnapshot,
    ) -> Result<(), DesktopGameError> {
        self.instance
            .import_save_state(snapshot, &self.profile_id, self.game_id.id())?;
        let current = self.instance.current_screen()?;
        self.framebuffer.clear();
        self.framebuffer.extend_from_slice(current);
        Ok(())
    }
}

/// Stateless launcher and save-state bridge between the `ScreenName::Games` surface and `game-host`.
pub struct DesktopGamesRunner;

impl DesktopGamesRunner {
    /// Extract selectable [`BuiltinGame`] entries listed on a server-built `ScreenName::Games`.
    #[must_use]
    pub fn games_on_screen(screen: &Screen) -> Vec<BuiltinGame> {
        if screen.name != ScreenName::Games {
            return Vec::new();
        }
        screen
            .sections
            .iter()
            .filter_map(|section| {
                section
                    .notice
                    .as_ref()
                    .and_then(|n| n.action_address.as_deref())
                    .and_then(BuiltinGame::from_target)
                    .or_else(|| BuiltinGame::from_target(section.id.trim_start_matches("game.")))
            })
            .collect()
    }

    /// Launch a built-in game from a [`Surface`](crate::Surface) navigation [`Ask`].
    pub fn launch_from_ask(
        ask: &Ask,
        profile_id: impl Into<String>,
        seed: u64,
    ) -> Result<Option<DesktopGameSession>, DesktopGameError> {
        let Ask::Go(path) = ask else {
            return Ok(None);
        };
        if !path.trim_start().starts_with("/games/") {
            return Ok(None);
        }
        let session = Self::launch(path, profile_id, seed)?;
        Ok(Some(session))
    }

    /// Instantiate a built-in game (`"paddle"` / `"plasma"` or `"/games/..."`) inside `wasmi`.
    pub fn launch(
        target: &str,
        profile_id: impl Into<String>,
        seed: u64,
    ) -> Result<DesktopGameSession, DesktopGameError> {
        let game_id = BuiltinGame::from_target(target)
            .ok_or_else(|| DesktopGameError::UnknownGame(target.to_owned()))?;
        Self::launch_wasm(game_id, game_id.wasm_bytes(), profile_id, seed)
    }

    /// Instantiate a specific game module bytes inside `wasmi` (for built-ins or compact custom saves).
    pub fn launch_wasm(
        game_id: BuiltinGame,
        wasm_bytes: &[u8],
        profile_id: impl Into<String>,
        seed: u64,
    ) -> Result<DesktopGameSession, DesktopGameError> {
        let profile_id = profile_id.into();
        let mut instance = Game::load(wasm_bytes, seed)?;
        let initial = instance.current_screen()?.to_vec();
        debug_assert_eq!(initial.len(), SCREEN_BYTES);
        Ok(DesktopGameSession {
            game_id,
            profile_id,
            instance,
            framebuffer: initial,
        })
    }

    /// Persist a [`SaveStateSnapshot`] into `store` scoped by `(profile_id, game_id)`.
    pub fn save_to_store(
        store: &dyn Store,
        snapshot: &SaveStateSnapshot,
    ) -> Result<(), DesktopGameError> {
        snapshot.verify(&snapshot.profile_id, &snapshot.game_id)?;
        let key = save_store_key(&snapshot.profile_id, &snapshot.game_id);
        let encoded = encode_snapshot_json(snapshot);
        if !store.put(&key, encoded.as_bytes()) {
            return Err(DesktopGameError::Persistence(format!(
                "store refused save write for `{key}`"
            )));
        }
        Ok(())
    }

    /// Load and SHA-256-verify a [`SaveStateSnapshot`] for `(profile_id, game)` from `store`.
    pub fn load_from_store(
        store: &dyn Store,
        profile_id: &str,
        game: BuiltinGame,
    ) -> Result<Option<SaveStateSnapshot>, DesktopGameError> {
        let key = save_store_key(profile_id, game.id());
        let Some(raw) = store.get(&key) else {
            return Ok(None);
        };
        let text = std::str::from_utf8(&raw).map_err(|err| {
            DesktopGameError::Persistence(format!("invalid UTF-8 save snapshot for `{key}`: {err}"))
        })?;
        let snapshot = decode_snapshot_json(text)?;
        snapshot.verify(profile_id, game.id())?;
        Ok(Some(snapshot))
    }

    /// Launch a game and automatically restore any persisted [`SaveStateSnapshot`] for `(profile_id, game)`.
    pub fn launch_or_resume(
        target: &str,
        profile_id: &str,
        seed: u64,
        store: &dyn Store,
    ) -> Result<DesktopGameSession, DesktopGameError> {
        let mut session = Self::launch(target, profile_id, seed)?;
        if let Some(snapshot) = Self::load_from_store(store, profile_id, session.game())? {
            session.import_snapshot(&snapshot)?;
        }
        Ok(session)
    }
}

fn save_store_key(profile_id: &str, game_id: &str) -> String {
    format!("{SAVE_KEY_PREFIX}{profile_id}/{game_id}")
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(HEX[usize::from(b >> 4)]));
        out.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
    out
}

fn hex_decode(hex: &str) -> Result<Vec<u8>, DesktopGameError> {
    let bytes = hex.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return Err(DesktopGameError::Persistence(
            "odd hex length in saved game state".to_owned(),
        ));
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let hi = char::from(pair[0])
            .to_digit(16)
            .ok_or_else(|| DesktopGameError::Persistence("invalid hex nibble".to_owned()))?;
        let lo = char::from(pair[1])
            .to_digit(16)
            .ok_or_else(|| DesktopGameError::Persistence("invalid hex nibble".to_owned()))?;
        out.push(u8::try_from(hi * 16 + lo).unwrap_or(0));
    }
    Ok(out)
}

fn encode_snapshot_json(snapshot: &SaveStateSnapshot) -> String {
    serde_json::json!({
        "schema_version": snapshot.schema_version,
        "profile_id": snapshot.profile_id,
        "game_id": snapshot.game_id,
        "sha256": hex_encode(&snapshot.sha256),
        "bytes_hex": hex_encode(&snapshot.bytes),
    })
    .to_string()
}

fn decode_snapshot_json(raw: &str) -> Result<SaveStateSnapshot, DesktopGameError> {
    let val: serde_json::Value = serde_json::from_str(raw)
        .map_err(|e| DesktopGameError::Persistence(format!("invalid save json: {e}")))?;
    let schema_version = u32::try_from(
        val.get("schema_version")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(u64::from(SAVE_SCHEMA_VERSION)),
    )
    .map_err(|_| DesktopGameError::Persistence("invalid schema_version".to_owned()))?;
    let profile_id = val
        .get("profile_id")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| DesktopGameError::Persistence("missing profile_id".to_owned()))?
        .to_owned();
    let game_id = val
        .get("game_id")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| DesktopGameError::Persistence("missing game_id".to_owned()))?
        .to_owned();
    let sha_hex = val
        .get("sha256")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| DesktopGameError::Persistence("missing sha256".to_owned()))?;
    let sha_vec = hex_decode(sha_hex)?;
    let sha256: [u8; 32] = sha_vec
        .try_into()
        .map_err(|_| DesktopGameError::Persistence("invalid sha256 length".to_owned()))?;
    let bytes_hex = val
        .get("bytes_hex")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| DesktopGameError::Persistence("missing bytes_hex".to_owned()))?;
    let bytes = hex_decode(bytes_hex)?;
    Ok(SaveStateSnapshot {
        schema_version,
        profile_id,
        game_id,
        bytes,
        sha256,
    })
}
