use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlayerId(pub u32);

#[derive(Component, Debug, Clone, Copy)]
pub struct GridPosition {
    pub x: u16,
    pub y: u16,
}

impl GridPosition {
    pub fn new(x: u16, y: u16) -> Self {
        Self { x, y }
    }

    pub fn to_world(&self) -> Vec2 {
        Vec2::new(
            self.x as f32 * crate::config::TILE_SIZE,
            self.y as f32 * crate::config::TILE_SIZE,
        )
    }

    pub fn from_world(pos: Vec2) -> Self {
        Self {
            x: (pos.x / crate::config::TILE_SIZE).floor() as u16,
            y: (pos.y / crate::config::TILE_SIZE).floor() as u16,
        }
    }

    pub fn chunk(&self) -> (u8, u8) {
        (
            (self.x / crate::config::CHUNK_SIZE) as u8,
            (self.y / crate::config::CHUNK_SIZE) as u8,
        )
    }
}

#[derive(Component, Debug, Clone)]
pub struct Velocity {
    pub x: f32,
    pub y: f32,
}

impl Default for Velocity {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0 }
    }
}

#[derive(Component, Debug, Clone, Copy)]
pub struct Health {
    pub current: u8,
    pub max: u8,
}

impl Default for Health {
    fn default() -> Self {
        Self {
            current: crate::config::DEFAULT_HEALTH,
            max: crate::config::DEFAULT_HEALTH,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Default for Direction {
    fn default() -> Self {
        Self::Down
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TileKind {
    Empty,
    Wall,
    Brick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, States, Default, Serialize, Deserialize)]
pub enum GameMode {
    #[default]
    Menu,
    SinglePlayer,
    ClassicMultiplayer,
    BattleRoyale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, States, Default)]
pub enum GamePhase {
    #[default]
    Loading,
    Playing,
    Paused,
    GameOver,
}

#[derive(Event, Debug, Clone)]
pub struct BombPlacedEvent {
    pub owner: PlayerId,
    pub position: GridPosition,
    pub range: u8,
}

#[derive(Event, Debug, Clone)]
pub struct ExplosionEvent {
    pub position: GridPosition,
    pub owner: PlayerId,
}

#[derive(Event, Debug, Clone)]
pub struct PlayerDeathEvent {
    pub player: PlayerId,
    pub killer: Option<PlayerId>,
}

#[derive(Event, Debug, Clone)]
pub struct BrickDestroyedEvent {
    pub position: GridPosition,
    pub owner: PlayerId,
}
