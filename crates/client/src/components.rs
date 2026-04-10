// ==========================================================================
// Components, Resources, and Constants used across client modules
// ==========================================================================

use bevy::prelude::*;
use rand::Rng;
use bombergame_shared::components::*;
use bombergame_shared::map::GameMap;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

pub const ANIM_FPS: f32 = 8.0;
pub const CAMERA_LERP_SPEED: f32 = 3.5;
pub const MOVEMENT_LERP_SPEED: f32 = 12.0;
pub const GAME_START_DELAY: f32 = 2.0;
pub const BR_CAMERA_SCALE: f32 = 1.2;
pub const CHUNK_RENDER_RADIUS: i32 = 18;
pub const TILE_RENDER_RADIUS: i32 = 22;

// ---------------------------------------------------------------------------
// Marker components
// ---------------------------------------------------------------------------

#[derive(Component)]
pub struct MenuUi;

#[derive(Component, Clone, Copy)]
pub enum MenuButton {
    SinglePlayer,
    ClassicMultiplayer,
    BattleRoyale,
}

/// Game round timer — countdown to end of match.
#[derive(Resource)]
pub struct GameRoundTimer {
    pub remaining: f32,
    pub total: f32,
}

impl GameRoundTimer {
    pub fn new(seconds: f32) -> Self {
        Self { remaining: seconds, total: seconds }
    }
    pub fn minutes_seconds(&self) -> (u32, u32) {
        let secs = self.remaining.max(0.0) as u32;
        (secs / 60, secs % 60)
    }
    pub fn is_finished(&self) -> bool {
        self.remaining <= 0.0
    }
}

#[derive(Component)]
pub struct HudTimerText;

#[derive(Component)]
pub struct GameOverUi;

#[derive(Component)]
pub struct HudRoot;

#[derive(Component)]
pub struct ScoreboardUi;

#[derive(Component)]
pub struct MapTile;

#[derive(Component)]
pub struct BombSprite;

#[derive(Component)]
pub struct ExplosionSprite;

#[derive(Component)]
pub struct PowerupSprite;

#[derive(Component)]
pub struct LocalPlayerMarker;

#[derive(Component)]
pub struct AiBot {
    pub id: PlayerId,
}

#[derive(Component)]
pub struct TileOverlay;

// YSorted removed — 3D rendering uses depth buffer, no manual Z sorting needed

#[derive(Component)]
pub struct BrTileOverlay;

#[derive(Component)]
pub struct KillFeedEntry {
    pub timer: Timer,
}

#[derive(Component)]
pub struct HudScoreText;

#[derive(Component)]
pub struct HudAliveText;

#[derive(Component)]
pub struct HudBombText;

#[derive(Component)]
pub struct HudHpText;

#[derive(Component)]
pub struct HudRangeText;

#[derive(Component)]
pub struct HudSpeedText;

#[derive(Component)]
pub struct HudPlayerIcon;

#[derive(Component)]
pub struct KillFeedRoot;

#[derive(Component)]
pub struct DeathPopup;

#[derive(Component)]
pub struct TilePos {
    pub x: u16,
    pub y: u16,
}

#[derive(Component)]
pub struct NicknamePopup;

#[derive(Component)]
pub struct NicknameInputText;

#[derive(Component)]
pub struct NicknameLabel;

/// Root node for the room list popup UI.
#[derive(Component)]
pub struct RoomListUi;

/// Marks a button that corresponds to a specific room to join.
#[derive(Component)]
pub struct RoomListEntry(pub u32);

/// "Create Room" button in the room list popup.
#[derive(Component)]
pub struct CreateRoomBtn;

/// "Refresh" button in the room list popup.
#[derive(Component)]
pub struct RefreshRoomsBtn;

/// "Back" button in the room list popup.
#[derive(Component)]
pub struct BackFromRoomsBtn;

/// Tracks whether the client is waiting for room data from the server.
#[derive(Resource, Default)]
pub struct WaitingForRoomList(pub bool);

/// Knife attack cooldown component
#[derive(Component)]
pub struct KnifeAttack {
    pub cooldown: Timer,
}

impl Default for KnifeAttack {
    fn default() -> Self {
        Self {
            cooldown: Timer::from_seconds(0.5, TimerMode::Once),
        }
    }
}

/// Health bar background (dark gray)
#[derive(Component)]
pub struct HealthBarBg;

/// Health bar foreground (colored by HP)
#[derive(Component)]
pub struct HealthBarFg;

/// Marks a player entity as having a health bar already spawned
#[derive(Component)]
pub struct HasHealthBar;

/// Floating damage text that drifts upward and fades
#[derive(Component)]
pub struct FloatingText {
    pub timer: Timer,
    pub velocity_y: f32,
}

/// Hit flash effect — sprite turns bright white briefly
#[derive(Component)]
pub struct HitFlash {
    pub timer: Timer,
}

/// Vignette overlay for atmospheric ARPG edge darkening
#[derive(Component)]
pub struct VignetteOverlay;

/// Marks a player entity as having a name label already spawned
#[derive(Component)]
pub struct HasNameLabel;

/// Minimap root UI node
#[derive(Component)]
pub struct MinimapRoot;

/// Individual minimap dot for a player
#[derive(Component)]
pub struct MinimapDot;

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

// WhitePixel removed — 3D health bars use GameMaterials/GameMeshes

/// Stores the local netcode client ID for game-over winner comparison.
#[derive(Resource)]
pub struct LocalClientId(pub u64);

/// Tracks bomb press across frames so FixedPreUpdate doesn't miss just_pressed
#[derive(Resource, Default)]
pub struct PendingBombPress(pub bool);

/// Tracks which tiles are currently spawned for chunked rendering
#[derive(Resource, Default)]
pub struct SpawnedTileSet(pub std::collections::HashSet<(u16, u16)>);

#[derive(Resource)]
pub struct MapResource(pub GameMap);

#[derive(Resource)]
pub struct LocalPlayerId(pub PlayerId);

#[derive(Resource)]
pub struct GameStartTimer(pub Timer);

#[derive(Resource)]
pub struct SpawnPoints(pub Vec<GridPosition>);

#[derive(Resource, Default)]
pub struct BrHudState {
    pub alive_count: u32,
    pub total_count: u32,
    pub zone_phase: u8,
}

/// Stores the local player's chosen nickname.
#[derive(Resource)]
pub struct LocalNickname(pub String);

impl Default for LocalNickname {
    fn default() -> Self {
        let n: u32 = rand::thread_rng().gen_range(1000..9999);
        Self(format!("Player_{}", n))
    }
}

/// Tracks which multiplayer mode was selected before the nickname popup.
#[derive(Resource)]
pub struct PendingMultiplayerMode(pub GameMode);

// ---------------------------------------------------------------------------
// Movement state for smooth tile-to-tile lerp
// ---------------------------------------------------------------------------

#[derive(Component)]
pub struct MovementState {
    pub target: Vec2,
    pub moving: bool,
}

impl Default for MovementState {
    fn default() -> Self {
        Self {
            target: Vec2::ZERO,
            moving: false,
        }
    }
}

// ---------------------------------------------------------------------------
// Screen shake
// ---------------------------------------------------------------------------

#[derive(Resource, Default)]
pub struct ScreenShake {
    pub timer: f32,
    pub intensity: f32,
}

// SpriteAnimation removed — 3D entities don't use sprite sheet animation

/// Marker for 3D wall tiles (used for despawning on brick destroy)
#[derive(Component)]
pub struct TileWall;

/// Marker for 3D brick tiles
#[derive(Component)]
pub struct TileBrick;

/// Marker for the single large ground plane entity
#[derive(Component)]
pub struct GroundPlane;

/// Frame counter for skip-frame tile checking optimization.
/// The full tile spawn/despawn pass only runs every 4 frames.
#[derive(Resource, Default)]
pub struct TileRenderTimer(pub u32);
