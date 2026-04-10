use std::ops::{Add, Mul};
use std::time::Duration;

use bevy::ecs::entity::MapEntities;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use lightyear::client::components::ComponentSyncMode;
use lightyear::prelude::*;

pub const FIXED_TIMESTEP_HZ: f64 = 128.0;
pub const REPLICATION_INTERVAL: Duration = Duration::from_millis(8);

// ---------------------------------------------------------------------------
// Replicated components
// ---------------------------------------------------------------------------

#[derive(Component, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NetPlayerId(pub ClientId);

#[derive(Component, Serialize, Deserialize, Clone, Debug, PartialEq, Deref, DerefMut)]
pub struct NetPosition(pub Vec2);

impl Add for NetPosition {
    type Output = NetPosition;
    fn add(self, rhs: NetPosition) -> NetPosition {
        NetPosition(self.0 + rhs.0)
    }
}

impl Mul<f32> for &NetPosition {
    type Output = NetPosition;
    fn mul(self, rhs: f32) -> NetPosition {
        NetPosition(self.0 * rhs)
    }
}

#[derive(Component, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NetPlayerColor(pub Color);

#[derive(Component, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NetPlayerAlive(pub bool);

#[derive(Component, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NetBombRange(pub u8);

#[derive(Component, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NetBombCount(pub u8);

#[derive(Component, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NetPlayerSpeed(pub f32);

// ---------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq, Clone)]
pub struct MoveDirection {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
}

impl MoveDirection {
    pub fn is_none(&self) -> bool {
        !self.up && !self.down && !self.left && !self.right
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub enum PlayerInput {
    Move(MoveDirection),
    PlaceBomb,
    None,
}

impl MapEntities for PlayerInput {
    fn map_entities<M: EntityMapper>(&mut self, _entity_mapper: &mut M) {}
}

// ---------------------------------------------------------------------------
// Channels
// ---------------------------------------------------------------------------

#[derive(Channel)]
pub struct ReliableChannel;

#[derive(Channel)]
pub struct UnreliableChannel;

// ---------------------------------------------------------------------------
// Messages
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GameStartMsg {
    pub map_seed: u64,
    pub map_width: u16,
    pub map_height: u16,
    pub player_count: u32,
    pub game_mode: crate::components::GameMode,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GameOverMsg {
    pub winner_id: Option<ClientId>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BrickDestroyMsg {
    pub x: u16,
    pub y: u16,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ExplosionMsg {
    pub x: u16,
    pub y: u16,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PowerupSpawnMsg {
    pub x: u16,
    pub y: u16,
    pub kind: crate::powerup::PowerupKind,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PowerupPickupMsg {
    pub x: u16,
    pub y: u16,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ZoneUpdateMsg {
    pub center_x: f32,
    pub center_y: f32,
    pub current_radius: f32,
    pub phase: u8,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct KillFeedMsg {
    pub victim_id: ClientId,
    pub killer_id: Option<ClientId>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AliveCountMsg {
    pub alive: u32,
    pub total: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BombPlacedMsg {
    pub x: u16,
    pub y: u16,
    pub owner_color_idx: u8,
    pub fuse_secs: f32,
}

// ---------------------------------------------------------------------------
// Room / Lobby messages
// ---------------------------------------------------------------------------

/// Client -> Server: request room list
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RoomListRequest;

/// Server -> Client: room list response
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RoomListResponse {
    pub rooms: Vec<RoomInfo>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RoomInfo {
    pub id: u32,
    pub name: String,
    pub mode: crate::components::GameMode,
    pub player_count: u32,
    pub max_players: u32,
    pub status: RoomStatus,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum RoomStatus {
    Waiting,
    Playing,
    Finished,
}

/// Client -> Server: create a room
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CreateRoomRequest {
    pub name: String,
    pub mode: crate::components::GameMode,
}

/// Client -> Server: join a room
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct JoinRoomRequest {
    pub room_id: u32,
}

/// Server -> Client: join room response
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct JoinRoomResponse {
    pub room_id: u32,
    pub success: bool,
    pub mode: crate::components::GameMode,
}

/// Server -> Client: game timer sync (sent every 5 seconds)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TimerSyncMsg {
    pub remaining_secs: f32,
    pub total_secs: f32,
}

#[derive(Component, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NetPlayerDirection(pub crate::components::Direction);

pub fn shared_config() -> SharedConfig {
    SharedConfig {
        server_replication_send_interval: REPLICATION_INTERVAL,
        tick: TickConfig {
            tick_duration: Duration::from_secs_f64(1.0 / FIXED_TIMESTEP_HZ),
        },
        ..default()
    }
}

// ---------------------------------------------------------------------------
// Protocol plugin
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct BomberProtocolPlugin;

impl Plugin for BomberProtocolPlugin {
    fn build(&self, app: &mut App) {
        // Inputs
        app.add_plugins(InputPlugin::<PlayerInput>::default());

        // Components: replicated from server to client
        app.register_component::<NetPlayerId>(ChannelDirection::ServerToClient)
            .add_prediction(ComponentSyncMode::Once)
            .add_interpolation(ComponentSyncMode::Once);

        app.register_component::<NetPosition>(ChannelDirection::ServerToClient)
            .add_prediction(ComponentSyncMode::Simple)
            .add_interpolation(ComponentSyncMode::Full)
            .add_linear_interpolation_fn();

        app.register_component::<NetPlayerColor>(ChannelDirection::ServerToClient)
            .add_prediction(ComponentSyncMode::Once)
            .add_interpolation(ComponentSyncMode::Once);

        app.register_component::<NetPlayerAlive>(ChannelDirection::ServerToClient)
            .add_prediction(ComponentSyncMode::Simple)
            .add_interpolation(ComponentSyncMode::Simple);

        app.register_component::<NetBombRange>(ChannelDirection::ServerToClient)
            .add_prediction(ComponentSyncMode::Simple)
            .add_interpolation(ComponentSyncMode::Simple);

        app.register_component::<NetBombCount>(ChannelDirection::ServerToClient)
            .add_prediction(ComponentSyncMode::Simple)
            .add_interpolation(ComponentSyncMode::Simple);

        app.register_component::<NetPlayerSpeed>(ChannelDirection::ServerToClient)
            .add_prediction(ComponentSyncMode::Simple)
            .add_interpolation(ComponentSyncMode::Simple);

        app.register_component::<NetPlayerDirection>(ChannelDirection::ServerToClient)
            .add_prediction(ComponentSyncMode::Simple)
            .add_interpolation(ComponentSyncMode::Simple);

        // Messages
        app.register_message::<GameStartMsg>(ChannelDirection::ServerToClient);
        app.register_message::<GameOverMsg>(ChannelDirection::ServerToClient);
        app.register_message::<BrickDestroyMsg>(ChannelDirection::ServerToClient);
        app.register_message::<ExplosionMsg>(ChannelDirection::ServerToClient);
        app.register_message::<PowerupSpawnMsg>(ChannelDirection::ServerToClient);
        app.register_message::<PowerupPickupMsg>(ChannelDirection::ServerToClient);
        app.register_message::<ZoneUpdateMsg>(ChannelDirection::ServerToClient);
        app.register_message::<KillFeedMsg>(ChannelDirection::ServerToClient);
        app.register_message::<AliveCountMsg>(ChannelDirection::ServerToClient);
        app.register_message::<BombPlacedMsg>(ChannelDirection::ServerToClient);

        // Room / lobby messages
        app.register_message::<RoomListRequest>(ChannelDirection::ClientToServer);
        app.register_message::<RoomListResponse>(ChannelDirection::ServerToClient);
        app.register_message::<CreateRoomRequest>(ChannelDirection::ClientToServer);
        app.register_message::<JoinRoomRequest>(ChannelDirection::ClientToServer);
        app.register_message::<JoinRoomResponse>(ChannelDirection::ServerToClient);
        app.register_message::<TimerSyncMsg>(ChannelDirection::ServerToClient);

        // Channels
        app.add_channel::<ReliableChannel>(ChannelSettings {
            mode: ChannelMode::OrderedReliable(ReliableSettings::default()),
            ..default()
        });
        app.add_channel::<UnreliableChannel>(ChannelSettings {
            mode: ChannelMode::UnorderedUnreliable,
            ..default()
        });
    }
}

// ---------------------------------------------------------------------------
// Shared movement (used by both client prediction and server)
// ---------------------------------------------------------------------------

pub fn shared_movement(position: &mut NetPosition, input: &PlayerInput, speed: f32) {
    let move_speed = speed / FIXED_TIMESTEP_HZ as f32;
    if let PlayerInput::Move(dir) = input {
        if dir.up {
            position.0.y += move_speed;
        }
        if dir.down {
            position.0.y -= move_speed;
        }
        if dir.left {
            position.0.x -= move_speed;
        }
        if dir.right {
            position.0.x += move_speed;
        }
    }
}
