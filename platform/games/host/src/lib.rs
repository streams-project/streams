//! Sandboxed WebAssembly game host for version 1 of the game ABI.

mod v2;
mod wat;

pub use v2::*;

use sha2::{Digest, Sha256};
use thiserror::Error;
use wasmi::{
    CompilationMode, Config, Engine, Linker, Memory, Module, Store, StoreLimits,
    StoreLimitsBuilder, TypedFunc,
};

pub const ABI_VERSION: i32 = 1;
pub const SCREEN_WIDTH: usize = 320;
pub const SCREEN_HEIGHT: usize = 180;
pub const SCREEN_BYTES: usize = SCREEN_WIDTH * SCREEN_HEIGHT * 4;
pub const MAX_MEMORY_BYTES: usize = 16 * 1024 * 1024;
const WASM_PAGE_BYTES: u64 = 65_536;
const MAX_MEMORY_PAGES: u64 = (MAX_MEMORY_BYTES as u64) / WASM_PAGE_BYTES;

// `paddle.wasm` uses 37,391 fuel units per frame and `plasma.wasm` (computing all 57,600
// pixels every frame from a sine table) uses 4,049,915 fuel units per frame. A limit of
// 10,000,000 fuel units gives over 2x headroom for a full-screen per-pixel effect while
// stopping an infinite loop in a few milliseconds.
pub const FUEL_PER_FRAME: u64 = 10_000_000;
pub const FRAME_INTERVAL_MS: u64 = 16;

pub const BUTTON_UP: u32 = 1;
pub const BUTTON_DOWN: u32 = 2;
pub const BUTTON_LEFT: u32 = 4;
pub const BUTTON_RIGHT: u32 = 8;
pub const BUTTON_OK: u32 = 16;
pub const BUTTON_BACK: u32 = 32;

const REQUIRED_EXPORTS: [&str; 5] = [
    "memory",
    "game_abi",
    "game_init",
    "game_frame",
    "game_screen",
];

#[derive(Debug, Error)]
pub enum GameError {
    #[error("invalid Wasm game module")]
    InvalidModule,
    #[error("game module must not import anything")]
    ImportsForbidden,
    #[error("game module exports do not match ABI version 1")]
    InvalidExports,
    #[error("unsupported game ABI version {0}")]
    UnsupportedAbi(i32),
    #[error("game linear memory exceeds the 16 MB limit")]
    MemoryLimitExceeded,
    #[error("game screen lies outside linear memory")]
    ScreenOutOfBounds,
    #[error("game execution trapped or ran out of fuel")]
    ExecutionFailed,
    #[error("save-state size {size} exceeds {max} byte limit")]
    SaveStateTooLarge { size: usize, max: usize },
    #[error("unsupported save-state schema version {0}")]
    UnsupportedSaveSchema(u32),
    #[error("save-state profile or game isolation mismatch")]
    SaveStateIsolationMismatch,
    #[error("save-state SHA-256 integrity check failed")]
    CorruptedSaveState,
    #[error("audio frame sample count {samples} exceeds {max} per-tick cap")]
    AudioFrameTooLarge { samples: usize, max: usize },
    #[error("invalid audio frame or specification")]
    InvalidAudioFrame,
    #[error("invalid controller player slot {0} (expected 0..4)")]
    InvalidControllerSlot(u8),
    #[error("invalid controller frame payload")]
    InvalidControllerFrame,
    #[error("stale controller sequence {seq} for player {player} (last {last_seq})")]
    StaleControllerSequence { player: u8, seq: u64, last_seq: u64 },
    #[error("invalid controller room code")]
    InvalidRoomCode,
    #[error("controller room is full (max 4 players)")]
    RoomFull,
    #[error("controller room has expired")]
    RoomExpired,
    #[error("controller room time predates its creation")]
    InvalidControllerTime,
    #[error("unauthorized controller or host session token")]
    UnauthorizedController,
}

pub struct Game {
    store: Store<StoreLimits>,
    memory: Memory,
    game_frame: TypedFunc<(i64, i32), ()>,
    game_screen: TypedFunc<(), i32>,
    last_fuel: u64,
}

impl Game {
    /// Refuses a file that is not a game of this ABI, or that imports anything.
    pub fn load(bytes: &[u8], seed: u64) -> Result<Self, GameError> {
        let wasm = wat::maybe_assemble(bytes)?;

        let mut config = Config::default();
        config.consume_fuel(true);
        config.compilation_mode(CompilationMode::Eager);
        let engine = Engine::new(&config);

        let module = Module::new(&engine, &wasm).map_err(|_| GameError::InvalidModule)?;

        if module.imports().next().is_some() {
            return Err(GameError::ImportsForbidden);
        }

        let mut export_count = 0usize;
        for export in module.exports() {
            export_count += 1;
            if !REQUIRED_EXPORTS.contains(&export.name()) {
                return Err(GameError::InvalidExports);
            }
            if let Some(mem_ty) = export.ty().memory() {
                if mem_ty.minimum() > MAX_MEMORY_PAGES {
                    return Err(GameError::MemoryLimitExceeded);
                }
                if mem_ty.maximum().is_some_and(|max| max > MAX_MEMORY_PAGES) {
                    return Err(GameError::MemoryLimitExceeded);
                }
            }
        }
        if export_count != REQUIRED_EXPORTS.len() {
            return Err(GameError::InvalidExports);
        }

        let limits = StoreLimitsBuilder::new()
            .memory_size(MAX_MEMORY_BYTES)
            .memories(1)
            .instances(1)
            .trap_on_grow_failure(true)
            .build();
        let mut store = Store::new(&engine, limits);
        store.limiter(|lim| lim);
        store
            .set_fuel(FUEL_PER_FRAME)
            .map_err(|_| GameError::ExecutionFailed)?;

        let linker = Linker::<StoreLimits>::new(&engine);
        let instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(|_| GameError::InvalidModule)?;

        let memory = instance
            .get_memory(&store, "memory")
            .ok_or(GameError::InvalidExports)?;
        if memory.data_size(&store) > MAX_MEMORY_BYTES {
            return Err(GameError::MemoryLimitExceeded);
        }

        let game_abi = instance
            .get_typed_func::<(), i32>(&store, "game_abi")
            .map_err(|_| GameError::InvalidExports)?;
        let game_init = instance
            .get_typed_func::<i64, ()>(&store, "game_init")
            .map_err(|_| GameError::InvalidExports)?;
        let game_frame = instance
            .get_typed_func::<(i64, i32), ()>(&store, "game_frame")
            .map_err(|_| GameError::InvalidExports)?;
        let game_screen = instance
            .get_typed_func::<(), i32>(&store, "game_screen")
            .map_err(|_| GameError::InvalidExports)?;

        store
            .set_fuel(FUEL_PER_FRAME)
            .map_err(|_| GameError::ExecutionFailed)?;
        let abi = game_abi
            .call(&mut store, ())
            .map_err(|_| GameError::ExecutionFailed)?;
        if abi != ABI_VERSION {
            return Err(GameError::UnsupportedAbi(abi));
        }

        store
            .set_fuel(FUEL_PER_FRAME)
            .map_err(|_| GameError::ExecutionFailed)?;
        game_init
            .call(&mut store, seed as i64)
            .map_err(|_| GameError::ExecutionFailed)?;

        Ok(Self {
            store,
            memory,
            game_frame,
            game_screen,
            last_fuel: 0,
        })
    }

    /// Fuel consumed during the most recent `frame` call.
    pub fn last_frame_fuel(&self) -> u64 {
        self.last_fuel
    }

    fn screen_at(&self, ptr: i32) -> Result<&[u8], GameError> {
        if ptr < 0 {
            return Err(GameError::ScreenOutOfBounds);
        }

        let offset = ptr as usize;
        let end = offset
            .checked_add(SCREEN_BYTES)
            .ok_or(GameError::ScreenOutOfBounds)?;
        let data = self.memory.data(&self.store);
        if end > data.len() {
            return Err(GameError::ScreenOutOfBounds);
        }

        Ok(&data[offset..end])
    }

    /// Reads the current framebuffer without stepping a frame.
    pub fn current_screen(&mut self) -> Result<&[u8], GameError> {
        self.store
            .set_fuel(FUEL_PER_FRAME)
            .map_err(|_| GameError::ExecutionFailed)?;
        let ptr = self
            .game_screen
            .call(&mut self.store, ())
            .map_err(|_| GameError::ExecutionFailed)?;
        self.screen_at(ptr)
    }

    /// One step. `buttons` is the bits above. Runs out of fuel rather than running forever.
    pub fn frame(&mut self, now_ms: u64, buttons: u32) -> Result<&[u8], GameError> {
        self.store
            .set_fuel(FUEL_PER_FRAME)
            .map_err(|_| GameError::ExecutionFailed)?;

        self.game_frame
            .call(&mut self.store, (now_ms as i64, buttons as i32))
            .map_err(|_| GameError::ExecutionFailed)?;

        let ptr = self
            .game_screen
            .call(&mut self.store, ())
            .map_err(|_| GameError::ExecutionFailed)?;
        let remaining = self.store.get_fuel().unwrap_or(0);
        self.last_fuel = FUEL_PER_FRAME.saturating_sub(remaining);
        self.screen_at(ptr)
    }

    /// Export a bounded, SHA-256-verified save-state snapshot scoped to `(profile_id, game_id)`.
    pub fn export_save_state(
        &self,
        profile_id: impl Into<String>,
        game_id: impl Into<String>,
    ) -> Result<SaveStateSnapshot, GameError> {
        let data = self.memory.data(&self.store);
        let used_len = data.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
        if used_len > MAX_SAVE_BYTES {
            return Err(GameError::SaveStateTooLarge {
                size: used_len,
                max: MAX_SAVE_BYTES,
            });
        }
        SaveStateSnapshot::new(profile_id, game_id, data[..used_len].to_vec())
    }

    /// Verify and restore a bounded save-state snapshot into linear memory.
    pub fn import_save_state(
        &mut self,
        snapshot: &SaveStateSnapshot,
        expected_profile_id: &str,
        expected_game_id: &str,
    ) -> Result<(), GameError> {
        snapshot.verify(expected_profile_id, expected_game_id)?;
        let mem = self.memory.data_mut(&mut self.store);
        if snapshot.bytes.len() > mem.len() {
            return Err(GameError::MemoryLimitExceeded);
        }
        mem[..snapshot.bytes.len()].copy_from_slice(&snapshot.bytes);
        mem[snapshot.bytes.len()..].fill(0);
        Ok(())
    }
}

/// Deterministic daily-challenge seed derived solely from a calendar day index.
pub fn daily_seed(day: u32) -> u64 {
    let mut x = (day as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// SHA-256 digest of a rendered framebuffer slice.
pub fn screen_digest(screen: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(screen);
    hasher.finalize().into()
}

/// Single recorded input step in a deterministic replay tape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplayStep {
    pub now_ms: u64,
    pub buttons: u32,
}

/// Final framebuffer and digest produced by running a deterministic replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayOutcome {
    pub digest: [u8; 32],
    pub framebuffer: Vec<u8>,
    pub max_frame_fuel: u64,
}

/// Recorded sequence of inputs for deterministic Wasm game replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayTape {
    pub seed: u64,
    pub steps: Vec<ReplayStep>,
}

impl ReplayTape {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            steps: Vec::new(),
        }
    }

    /// Builds a fixed-timestep tape at `FRAME_INTERVAL_MS` (16 ms) from button bitmasks.
    pub fn from_inputs(seed: u64, inputs: &[u32]) -> Self {
        let steps = inputs
            .iter()
            .enumerate()
            .map(|(i, &buttons)| ReplayStep {
                now_ms: ((i as u64) + 1) * FRAME_INTERVAL_MS,
                buttons,
            })
            .collect();
        Self { seed, steps }
    }

    pub fn push(&mut self, now_ms: u64, buttons: u32) {
        self.steps.push(ReplayStep { now_ms, buttons });
    }

    fn execute<T>(
        &self,
        wasm: &[u8],
        map_screen: impl FnOnce(&[u8]) -> T,
    ) -> Result<(T, u64), GameError> {
        let mut game = Game::load(wasm, self.seed)?;
        let mut max_frame_fuel = 0u64;
        let mapped = if let Some((last, head)) = self.steps.split_last() {
            for step in head {
                let _ = game.frame(step.now_ms, step.buttons)?;
                max_frame_fuel = max_frame_fuel.max(game.last_frame_fuel());
            }
            let mapped = map_screen(game.frame(last.now_ms, last.buttons)?);
            max_frame_fuel = max_frame_fuel.max(game.last_frame_fuel());
            mapped
        } else {
            map_screen(game.current_screen()?)
        };
        Ok((mapped, max_frame_fuel))
    }

    /// Executes the tape in a fresh zero-import sandbox and returns the final framebuffer and digest.
    pub fn run(&self, wasm: &[u8]) -> Result<ReplayOutcome, GameError> {
        let (framebuffer, max_frame_fuel) = self.execute(wasm, |screen| screen.to_vec())?;
        let digest = screen_digest(&framebuffer);
        Ok(ReplayOutcome {
            digest,
            framebuffer,
            max_frame_fuel,
        })
    }

    /// Executes the tape in a fresh zero-import sandbox and returns the SHA-256 digest of the final framebuffer.
    pub fn digest(&self, wasm: &[u8]) -> Result<[u8; 32], GameError> {
        let (digest, _) = self.execute(wasm, screen_digest)?;
        Ok(digest)
    }
}

/// Replays fixed-timestep (`16` ms) button inputs against `wasm` from `seed`,
/// enforcing zero imports and returning the SHA-256 digest of the final framebuffer.
pub fn replay(wasm: &[u8], seed: u64, inputs: &[u32]) -> Result<[u8; 32], GameError> {
    ReplayTape::from_inputs(seed, inputs).digest(wasm)
}
