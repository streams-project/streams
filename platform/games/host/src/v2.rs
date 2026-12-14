//! ABI v2 contracts for bounded save-state snapshots, 48 kHz mono/stereo PCM audio ring
//! buffering, and unified multi-slot controller input frames.

use std::collections::VecDeque;

use sha2::{Digest, Sha256};

use crate::{
    BUTTON_BACK, BUTTON_DOWN, BUTTON_LEFT, BUTTON_OK, BUTTON_RIGHT, BUTTON_UP, GameError,
    screen_digest,
};

/// ABI v2 version identifier (ABI v1 games remain strictly isolated under `ABI_VERSION = 1`).
pub const ABI_V2_VERSION: i32 = 2;

/// Maximum serialized save-state payload size (`256 KiB`).
pub const MAX_SAVE_BYTES: usize = 256 * 1024;

/// Current save-state snapshot schema version.
pub const SAVE_SCHEMA_VERSION: u32 = 1;

/// Fixed audio sample rate for ABI v2 audio frames (`48 kHz`).
pub const AUDIO_SAMPLE_RATE_HZ: u32 = 48_000;

/// Maximum samples per channel emitted per game tick (`48_000 Hz / 60 fps = 800`).
pub const AUDIO_SAMPLES_PER_CHANNEL_TICK: usize = 800;

/// Maximum ring buffer capacity in game ticks.
pub const MAX_AUDIO_RING_FRAMES: usize = 64;

/// Maximum supported local/remote player slots (`0..=3`).
pub const MAX_PLAYER_SLOTS: u8 = 4;

/// Fixed wire size in bytes of a serialized [`ControllerFrame`].
pub const CONTROLLER_FRAME_BYTES: usize = 26;
const CONTROLLER_WIRE_MAGIC: [u8; 2] = *b"GC";
const CONTROLLER_WIRE_VERSION: u8 = 1;

// Extended ABI v2 controller button bitflags (backwards-compatible with ABI v1 bits 0..5).
pub const BUTTON_A: u32 = 1 << 6;
pub const BUTTON_B: u32 = 1 << 7;
pub const BUTTON_X: u32 = 1 << 8;
pub const BUTTON_Y: u32 = 1 << 9;
pub const BUTTON_L1: u32 = 1 << 10;
pub const BUTTON_R1: u32 = 1 << 11;
pub const BUTTON_L2: u32 = 1 << 12;
pub const BUTTON_R2: u32 = 1 << 13;
pub const BUTTON_START: u32 = 1 << 14;
pub const BUTTON_SELECT: u32 = 1 << 15;

/// Deterministic, integrity-checked game save-state snapshot scoped to a profile and game ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveStateSnapshot {
    pub schema_version: u32,
    pub profile_id: String,
    pub game_id: String,
    pub bytes: Vec<u8>,
    pub sha256: [u8; 32],
}

impl SaveStateSnapshot {
    /// Construct and hash a save-state snapshot while enforcing [`MAX_SAVE_BYTES`].
    pub fn new(
        profile_id: impl Into<String>,
        game_id: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Result<Self, GameError> {
        let profile_id = profile_id.into();
        let game_id = game_id.into();
        if profile_id.trim().is_empty() || game_id.trim().is_empty() {
            return Err(GameError::SaveStateIsolationMismatch);
        }
        if bytes.len() > MAX_SAVE_BYTES {
            return Err(GameError::SaveStateTooLarge {
                size: bytes.len(),
                max: MAX_SAVE_BYTES,
            });
        }
        let sha256 = screen_digest(&bytes);
        Ok(Self {
            schema_version: SAVE_SCHEMA_VERSION,
            profile_id,
            game_id,
            bytes,
            sha256,
        })
    }

    /// Verify schema version, byte cap, profile/game isolation metadata, and SHA-256 integrity.
    pub fn verify(
        &self,
        expected_profile_id: &str,
        expected_game_id: &str,
    ) -> Result<(), GameError> {
        if self.schema_version != SAVE_SCHEMA_VERSION {
            return Err(GameError::UnsupportedSaveSchema(self.schema_version));
        }
        if self.bytes.len() > MAX_SAVE_BYTES {
            return Err(GameError::SaveStateTooLarge {
                size: self.bytes.len(),
                max: MAX_SAVE_BYTES,
            });
        }
        if expected_profile_id.trim().is_empty()
            || expected_game_id.trim().is_empty()
            || self.profile_id != expected_profile_id
            || self.game_id != expected_game_id
        {
            return Err(GameError::SaveStateIsolationMismatch);
        }
        if screen_digest(&self.bytes) != self.sha256 {
            return Err(GameError::CorruptedSaveState);
        }
        Ok(())
    }
}

/// Channel layout for 48 kHz i16 PCM audio frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioChannels {
    Mono = 1,
    Stereo = 2,
}

impl AudioChannels {
    #[must_use]
    pub const fn count(self) -> usize {
        self as usize
    }
}

/// Contract describing one tick's bounded 48 kHz signed 16-bit PCM audio frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFrameSpec {
    pub sample_rate_hz: u32,
    pub channels: AudioChannels,
    pub samples_per_channel_per_tick: usize,
}

impl AudioFrameSpec {
    /// Construct a validated 48 kHz audio spec for the given channel layout.
    #[must_use]
    pub const fn new(channels: AudioChannels) -> Self {
        Self {
            sample_rate_hz: AUDIO_SAMPLE_RATE_HZ,
            channels,
            samples_per_channel_per_tick: AUDIO_SAMPLES_PER_CHANNEL_TICK,
        }
    }

    /// Validate that the spec stays within the ABI v2 48 kHz 1-frame/tick bounds.
    pub fn validate(&self) -> Result<(), GameError> {
        if self.sample_rate_hz != AUDIO_SAMPLE_RATE_HZ
            || self.samples_per_channel_per_tick == 0
            || self.samples_per_channel_per_tick > AUDIO_SAMPLES_PER_CHANNEL_TICK
        {
            return Err(GameError::InvalidAudioFrame);
        }
        Ok(())
    }

    /// Maximum interleaved `i16` samples permitted in a single tick frame.
    #[must_use]
    pub const fn max_samples_per_tick(&self) -> usize {
        self.samples_per_channel_per_tick * self.channels.count()
    }
}

/// Fixed-capacity ring buffer storing 48 kHz `i16` PCM audio frames, capped at 1 frame per tick.
#[derive(Debug, Clone)]
pub struct AudioRingBuffer {
    spec: AudioFrameSpec,
    capacity_samples: usize,
    samples: VecDeque<i16>,
    overrun_samples: u64,
}

impl AudioRingBuffer {
    /// Allocate a bounded audio ring buffer sized for `capacity_frames` ticks (clamped to `1..=64`).
    pub fn new(spec: AudioFrameSpec, capacity_frames: usize) -> Result<Self, GameError> {
        spec.validate()?;
        if capacity_frames == 0 || capacity_frames > MAX_AUDIO_RING_FRAMES {
            return Err(GameError::InvalidAudioFrame);
        }
        let capacity_samples = capacity_frames * spec.max_samples_per_tick();
        Ok(Self {
            spec,
            capacity_samples,
            samples: VecDeque::with_capacity(capacity_samples),
            overrun_samples: 0,
        })
    }

    #[must_use]
    pub const fn spec(&self) -> AudioFrameSpec {
        self.spec
    }

    #[must_use]
    pub const fn capacity_samples(&self) -> usize {
        self.capacity_samples
    }

    #[must_use]
    pub fn len_samples(&self) -> usize {
        self.samples.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    #[must_use]
    pub const fn overrun_samples(&self) -> u64 {
        self.overrun_samples
    }

    /// Push one game tick of interleaved `i16` PCM samples, rejecting frames exceeding 1 tick.
    pub fn push_tick_frame(&mut self, frame: &[i16]) -> Result<(), GameError> {
        if frame.len() > self.spec.max_samples_per_tick() {
            return Err(GameError::AudioFrameTooLarge {
                samples: frame.len(),
                max: self.spec.max_samples_per_tick(),
            });
        }
        if !frame.len().is_multiple_of(self.spec.channels.count()) {
            return Err(GameError::InvalidAudioFrame);
        }
        let overflow = (self.samples.len() + frame.len()).saturating_sub(self.capacity_samples);
        if overflow > 0 {
            let drain = overflow.min(self.samples.len());
            self.samples.drain(..drain);
            self.overrun_samples = self.overrun_samples.saturating_add(drain as u64);
        }
        self.samples.extend(frame.iter().copied());
        Ok(())
    }

    /// Drain up to `out.len()` interleaved samples into `out`, returning the count written.
    pub fn pop_samples(&mut self, out: &mut [i16]) -> usize {
        let count = out.len().min(self.samples.len());
        for slot in &mut out[..count] {
            if let Some(s) = self.samples.pop_front() {
                *slot = s;
            }
        }
        count
    }
}

/// Unified gamepad / phone-as-controller state across d-pad, dual sticks, face/shoulder buttons,
/// and analog triggers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ControllerInput {
    pub buttons: u32,
    pub left_x: i16,
    pub left_y: i16,
    pub right_x: i16,
    pub right_y: i16,
    pub left_trigger: u8,
    pub right_trigger: u8,
}

impl ControllerInput {
    /// Project unified ABI v2 inputs onto ABI v1 6-button bitmask (`Up/Down/Left/Right/Ok/Back`).
    #[must_use]
    pub const fn to_abi_v1_buttons(&self) -> u32 {
        let mut out = self.buttons
            & (BUTTON_UP | BUTTON_DOWN | BUTTON_LEFT | BUTTON_RIGHT | BUTTON_OK | BUTTON_BACK);
        if (self.buttons & BUTTON_A) != 0 {
            out |= BUTTON_OK;
        }
        if (self.buttons & BUTTON_B) != 0 {
            out |= BUTTON_BACK;
        }
        out
    }
}

/// Sequenced controller frame for local multiplayer or phone-as-controller sessions (`player 0..=3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControllerFrame {
    pub player: u8,
    pub seq: u64,
    pub input: ControllerInput,
}

impl ControllerFrame {
    /// Construct a validated controller frame for player slot `0..=3`.
    pub fn new(player: u8, seq: u64, input: ControllerInput) -> Result<Self, GameError> {
        if player >= MAX_PLAYER_SLOTS {
            return Err(GameError::InvalidControllerSlot(player));
        }
        Ok(Self { player, seq, input })
    }

    /// Serialize into a fixed 26-byte big-endian wire frame.
    #[must_use]
    pub fn to_bytes(&self) -> [u8; CONTROLLER_FRAME_BYTES] {
        let mut buf = [0u8; CONTROLLER_FRAME_BYTES];
        buf[0..2].copy_from_slice(&CONTROLLER_WIRE_MAGIC);
        buf[2] = CONTROLLER_WIRE_VERSION;
        buf[3] = self.player;
        buf[4..12].copy_from_slice(&self.seq.to_be_bytes());
        buf[12..16].copy_from_slice(&self.input.buttons.to_be_bytes());
        buf[16..18].copy_from_slice(&self.input.left_x.to_be_bytes());
        buf[18..20].copy_from_slice(&self.input.left_y.to_be_bytes());
        buf[20..22].copy_from_slice(&self.input.right_x.to_be_bytes());
        buf[22..24].copy_from_slice(&self.input.right_y.to_be_bytes());
        buf[24] = self.input.left_trigger;
        buf[25] = self.input.right_trigger;
        buf
    }

    /// Deserialize and validate a 26-byte wire frame.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, GameError> {
        if bytes.len() != CONTROLLER_FRAME_BYTES
            || bytes[0..2] != CONTROLLER_WIRE_MAGIC
            || bytes[2] != CONTROLLER_WIRE_VERSION
        {
            return Err(GameError::InvalidControllerFrame);
        }
        let player = bytes[3];
        if player >= MAX_PLAYER_SLOTS {
            return Err(GameError::InvalidControllerSlot(player));
        }
        let seq = u64::from_be_bytes(
            bytes[4..12]
                .try_into()
                .map_err(|_| GameError::InvalidControllerFrame)?,
        );
        let buttons = u32::from_be_bytes(
            bytes[12..16]
                .try_into()
                .map_err(|_| GameError::InvalidControllerFrame)?,
        );
        let left_x = i16::from_be_bytes(
            bytes[16..18]
                .try_into()
                .map_err(|_| GameError::InvalidControllerFrame)?,
        );
        let left_y = i16::from_be_bytes(
            bytes[18..20]
                .try_into()
                .map_err(|_| GameError::InvalidControllerFrame)?,
        );
        let right_x = i16::from_be_bytes(
            bytes[20..22]
                .try_into()
                .map_err(|_| GameError::InvalidControllerFrame)?,
        );
        let right_y = i16::from_be_bytes(
            bytes[22..24]
                .try_into()
                .map_err(|_| GameError::InvalidControllerFrame)?,
        );
        let left_trigger = bytes[24];
        let right_trigger = bytes[25];

        Ok(Self {
            player,
            seq,
            input: ControllerInput {
                buttons,
                left_x,
                left_y,
                right_x,
                right_y,
                left_trigger,
                right_trigger,
            },
        })
    }
}

/// Per-player sequence tracker enforcing strict monotonic controller frame ordering (`seq > last_seq`).
#[derive(Debug, Clone, Default)]
pub struct ControllerTimeline {
    last_seq: [Option<u64>; MAX_PLAYER_SLOTS as usize],
    latest: [ControllerInput; MAX_PLAYER_SLOTS as usize],
}

impl ControllerTimeline {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Accept a controller frame only if `player < 4` and `seq` strictly advances past the last
    /// accepted sequence number for that player slot.
    pub fn accept(&mut self, frame: ControllerFrame) -> Result<(), GameError> {
        let idx = usize::from(frame.player);
        if idx >= usize::from(MAX_PLAYER_SLOTS) {
            return Err(GameError::InvalidControllerSlot(frame.player));
        }
        if let Some(prev) = self.last_seq[idx]
            && frame.seq <= prev
        {
            return Err(GameError::StaleControllerSequence {
                player: frame.player,
                seq: frame.seq,
                last_seq: prev,
            });
        }
        self.last_seq[idx] = Some(frame.seq);
        self.latest[idx] = frame.input;
        Ok(())
    }

    fn clear_player(&mut self, player: u8) {
        let idx = usize::from(player);
        if idx < self.last_seq.len() {
            self.last_seq[idx] = None;
            self.latest[idx] = ControllerInput::default();
        }
    }

    #[must_use]
    pub fn input_for(&self, player: u8) -> Option<ControllerInput> {
        self.latest.get(usize::from(player)).copied()
    }

    #[must_use]
    pub fn last_seq_for(&self, player: u8) -> Option<u64> {
        self.last_seq.get(usize::from(player)).copied().flatten()
    }
}

/// Validated short uppercase alphanumeric pairing code for a [`ControllerRoom`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RoomCode(String);

impl RoomCode {
    /// Normalize and validate a room code (`4..=12` ASCII alphanumeric characters).
    pub fn parse(raw: &str) -> Result<Self, GameError> {
        let trimmed = raw.trim();
        if !(4..=12).contains(&trimmed.len()) || !trimmed.chars().all(|c| c.is_ascii_alphanumeric())
        {
            return Err(GameError::InvalidRoomCode);
        }
        Ok(Self(trimmed.to_ascii_uppercase()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn token_digest(token: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"streams-controller-room-v1:");
    hasher.update(token.as_bytes());
    hasher.finalize().into()
}

fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

/// Active paired device bound to a player slot (`0..=3`) inside a [`ControllerRoom`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedController {
    pub player: u8,
    pub device_id: String,
    session_token_hash: [u8; 32],
    pub joined_at_ms: u64,
    pub last_seen_ms: u64,
}

/// Session-bound LAN WebRTC / WebSocket pairing room supporting up to 4 players (`0..=3`).
#[derive(Debug, Clone)]
pub struct ControllerRoom {
    code: RoomCode,
    host_session_hash: [u8; 32],
    created_at_ms: u64,
    expires_at_ms: u64,
    slots: [Option<PairedController>; MAX_PLAYER_SLOTS as usize],
    timeline: ControllerTimeline,
}

impl ControllerRoom {
    /// Open a new pairing room bound to `host_session_token` for `ttl_ms`.
    pub fn new(
        code: RoomCode,
        host_session_token: &str,
        now_ms: u64,
        ttl_ms: u64,
    ) -> Result<Self, GameError> {
        if host_session_token.trim().is_empty() || ttl_ms == 0 {
            return Err(GameError::UnauthorizedController);
        }
        Ok(Self {
            code,
            host_session_hash: token_digest(host_session_token),
            created_at_ms: now_ms,
            expires_at_ms: now_ms.saturating_add(ttl_ms),
            slots: [None, None, None, None],
            timeline: ControllerTimeline::new(),
        })
    }

    #[must_use]
    pub const fn code(&self) -> &RoomCode {
        &self.code
    }

    #[must_use]
    pub const fn created_at_ms(&self) -> u64 {
        self.created_at_ms
    }

    #[must_use]
    pub const fn expires_at_ms(&self) -> u64 {
        self.expires_at_ms
    }

    #[must_use]
    pub const fn is_expired(&self, now_ms: u64) -> bool {
        now_ms >= self.expires_at_ms
    }

    /// Pair a controller device into `preferred_slot` (when free) or the lowest available slot.
    ///
    /// `authorization_token` is required to rejoin an already paired `device_id`; it must be that
    /// device's current token or the room's host token. New device joins should pass `None`.
    pub fn join(
        &mut self,
        device_id: impl Into<String>,
        controller_token: &str,
        authorization_token: Option<&str>,
        preferred_slot: Option<u8>,
        now_ms: u64,
    ) -> Result<u8, GameError> {
        if now_ms < self.created_at_ms {
            return Err(GameError::InvalidControllerTime);
        }
        if self.is_expired(now_ms) {
            return Err(GameError::RoomExpired);
        }
        let device_id = device_id.into();
        if device_id.trim().is_empty() || controller_token.trim().is_empty() {
            return Err(GameError::UnauthorizedController);
        }
        let token_hash = token_digest(controller_token);

        // Controller credentials are distinct from the host credential and each other.
        if ct_eq_32(&token_hash, &self.host_session_hash)
            || self.slots.iter().flatten().any(|slot| {
                slot.device_id != device_id && ct_eq_32(&slot.session_token_hash, &token_hash)
            })
        {
            return Err(GameError::UnauthorizedController);
        }

        // Rejoining an existing device is allowed only with its current token or the host token.
        for idx in 0..self.slots.len() {
            if self.slots[idx]
                .as_ref()
                .is_some_and(|slot| slot.device_id == device_id)
            {
                let authorized = authorization_token.is_some_and(|token| {
                    let auth_hash = token_digest(token);
                    ct_eq_32(&auth_hash, &self.host_session_hash)
                        || self.slots[idx]
                            .as_ref()
                            .is_some_and(|slot| ct_eq_32(&slot.session_token_hash, &auth_hash))
                });
                if !authorized {
                    return Err(GameError::UnauthorizedController);
                }
                let slot = self.slots[idx].as_mut().expect("slot checked above");
                slot.session_token_hash = token_hash;
                slot.last_seen_ms = now_ms;
                return Ok(slot.player);
            }
        }

        let target_idx = if let Some(pref) = preferred_slot {
            let idx = usize::from(pref);
            if idx >= usize::from(MAX_PLAYER_SLOTS) {
                return Err(GameError::InvalidControllerSlot(pref));
            }
            if self.slots[idx].is_none() {
                Some(idx)
            } else {
                self.slots.iter().position(Option::is_none)
            }
        } else {
            self.slots.iter().position(Option::is_none)
        };

        let idx = target_idx.ok_or(GameError::RoomFull)?;
        let player = u8::try_from(idx).map_err(|_| GameError::RoomFull)?;
        self.slots[idx] = Some(PairedController {
            player,
            device_id,
            session_token_hash: token_hash,
            joined_at_ms: now_ms,
            last_seen_ms: now_ms,
        });
        Ok(player)
    }

    /// Unpair `player` when authorized by either the paired controller token or the host session.
    pub fn leave(&mut self, player: u8, token: &str) -> Result<(), GameError> {
        let idx = usize::from(player);
        let slot = self
            .slots
            .get_mut(idx)
            .ok_or(GameError::InvalidControllerSlot(player))?;
        let Some(existing) = slot.as_ref() else {
            return Err(GameError::InvalidControllerSlot(player));
        };
        let presented = token_digest(token);
        if !ct_eq_32(&existing.session_token_hash, &presented)
            && !ct_eq_32(&self.host_session_hash, &presented)
        {
            return Err(GameError::UnauthorizedController);
        }
        *slot = None;
        self.timeline.clear_player(player);
        Ok(())
    }

    /// Authenticate and validate one sequenced controller input frame for a paired slot.
    pub fn submit_frame(
        &mut self,
        controller_token: &str,
        frame: ControllerFrame,
        now_ms: u64,
    ) -> Result<(), GameError> {
        if now_ms < self.created_at_ms {
            return Err(GameError::InvalidControllerTime);
        }
        if self.is_expired(now_ms) {
            return Err(GameError::RoomExpired);
        }
        let idx = usize::from(frame.player);
        let slot = self
            .slots
            .get_mut(idx)
            .ok_or(GameError::InvalidControllerSlot(frame.player))?
            .as_mut()
            .ok_or(GameError::UnauthorizedController)?;

        let presented = token_digest(controller_token);
        if !ct_eq_32(&slot.session_token_hash, &presented) {
            return Err(GameError::UnauthorizedController);
        }

        self.timeline.accept(frame)?;
        slot.last_seen_ms = now_ms;
        Ok(())
    }

    /// Evict paired controllers whose `last_seen_ms + idle_timeout_ms <= now_ms`.
    pub fn prune_idle(&mut self, now_ms: u64, idle_timeout_ms: u64) -> Vec<u8> {
        let mut evicted = Vec::new();
        if now_ms < self.created_at_ms {
            return evicted;
        }
        for slot in &mut self.slots {
            if let Some(ctrl) = slot.as_ref()
                && now_ms.saturating_sub(ctrl.last_seen_ms) >= idle_timeout_ms
            {
                evicted.push(ctrl.player);
                self.timeline.clear_player(ctrl.player);
                *slot = None;
            }
        }
        evicted
    }

    #[must_use]
    pub fn active_players(&self) -> Vec<u8> {
        self.slots
            .iter()
            .filter_map(|s| s.as_ref().map(|c| c.player))
            .collect()
    }

    #[must_use]
    pub fn slot(&self, player: u8) -> Option<&PairedController> {
        self.slots.get(usize::from(player)).and_then(Option::as_ref)
    }

    #[must_use]
    pub const fn timeline(&self) -> &ControllerTimeline {
        &self.timeline
    }
}
