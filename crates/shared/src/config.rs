use bevy::prelude::*;

pub const TILE_SIZE: f32 = 32.0;

pub const CLASSIC_MAP_WIDTH: u16 = 81;
pub const CLASSIC_MAP_HEIGHT: u16 = 61;
pub const MEDIUM_MAP_SIZE: u16 = 51;
pub const MASSIVE_MAP_SIZE: u16 = 201;

pub const CHUNK_SIZE: u16 = 16;

pub const DEFAULT_BOMB_COUNT: u8 = 1;
pub const DEFAULT_BOMB_RANGE: u8 = 1;
pub const DEFAULT_SPEED: f32 = 180.0;
pub const MAX_BOMB_COUNT: u8 = 8;
pub const MAX_BOMB_RANGE: u8 = 10;
pub const MAX_SPEED: f32 = 400.0;
pub const DEFAULT_HEALTH: u8 = 3;

pub const BOMB_FUSE_SECS: f32 = 3.0;
pub const EXPLOSION_DURATION_SECS: f32 = 0.5;

pub const BR_PHASE_DURATIONS: [f32; 5] = [60.0, 120.0, 180.0, 240.0, 300.0];
pub const BR_ZONE_DAMAGE_PER_SEC: f32 = 1.0;

pub const SERVER_TICK_RATE: f64 = 20.0;
pub const POWERUP_DROP_CHANCE: f32 = 0.35;

pub const COLOR_GROUND: Color = Color::srgb(0.76, 0.70, 0.50);
pub const COLOR_WALL: Color = Color::srgb(0.30, 0.30, 0.35);
pub const COLOR_BRICK: Color = Color::srgb(0.65, 0.40, 0.25);
pub const COLOR_BOMB: Color = Color::srgb(0.15, 0.15, 0.15);
pub const COLOR_EXPLOSION: Color = Color::srgb(1.0, 0.55, 0.0);

pub const PLAYER_COLORS: [Color; 4] = [
    Color::srgb(0.20, 0.60, 0.95),
    Color::srgb(0.95, 0.30, 0.20),
    Color::srgb(0.20, 0.85, 0.30),
    Color::srgb(0.95, 0.85, 0.15),
];
