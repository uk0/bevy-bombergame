use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use bevy::app::ScheduleRunnerPlugin;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use rand::Rng;

use lightyear::prelude::server::*;
use lightyear::prelude::*;
use lightyear::server::message::ReceiveMessage as ServerReceiveMessage;
use lightyear::server::relevance::room::{RoomId, RoomManager};

use bombergame_shared::{
    bomb::{explosion_tiles, Bomb, Explosion},
    components::*,
    config::*,
    map::GameMap,
    player::{Player, PlayerStats, TempEffects},
    powerup::{Powerup, PowerupKind},
    protocol::*,
    zone::ShrinkingZone,
};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const SERVER_PORT: u16 = 25599;
const MAX_PLAYERS_CLASSIC: u32 = 8;
const MAX_PLAYERS_BR: u32 = 1000;

/// Interval (seconds) between ZoneUpdateMsg broadcasts.
const ZONE_UPDATE_INTERVAL: f32 = 2.0;

/// Timer duration for Classic Multiplayer rooms (10 minutes).
const CLASSIC_TIMER_SECS: f32 = 600.0;

/// Timer duration for Battle Royale rooms (15 minutes).
const BR_TIMER_SECS: f32 = 900.0;

/// Interval (seconds) between timer sync broadcasts to clients.
const TIMER_SYNC_INTERVAL: f32 = 1.0 / 64.0; // 64 tick sync

/// Minimum players required to auto-start a Classic room.
const CLASSIC_MIN_START: u32 = 2;

// Player colors for up to 8 players (classic mode)
const NET_PLAYER_COLORS: [Color; 8] = [
    Color::srgb(0.20, 0.60, 0.95), // blue
    Color::srgb(0.95, 0.30, 0.20), // red
    Color::srgb(0.20, 0.85, 0.30), // green
    Color::srgb(0.95, 0.85, 0.15), // yellow
    Color::srgb(0.85, 0.20, 0.85), // purple
    Color::srgb(0.95, 0.60, 0.20), // orange
    Color::srgb(0.20, 0.90, 0.85), // cyan
    Color::srgb(0.90, 0.90, 0.90), // white
];

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

/// Which mode the server is running in (determined at startup).
#[derive(Resource, Clone, Copy, PartialEq, Eq)]
struct ActiveGameMode(GameMode);

#[derive(Resource)]
struct ServerMap {
    map: GameMap,
    seed: u64,
}

/// Pre-generated spawn points, cached at map creation
#[derive(Resource)]
struct ServerSpawnPoints(Vec<GridPosition>);

#[derive(Resource, Default)]
struct GameRoom {
    player_count: u32,
    alive_count: u32,
    winner: Option<ClientId>,
    /// Maps ClientId -> Entity for connected players
    client_entities: HashMap<ClientId, Entity>,
    /// Next color index
    next_color_idx: usize,
}

/// Timer for periodic zone update broadcasts.
#[derive(Resource)]
struct ZoneUpdateTimer(Timer);

impl Default for ZoneUpdateTimer {
    fn default() -> Self {
        Self(Timer::from_seconds(ZONE_UPDATE_INTERVAL, TimerMode::Repeating))
    }
}

// ---------------------------------------------------------------------------
// Room / Lobby resources
// ---------------------------------------------------------------------------

/// Manages all game rooms on the server.
#[derive(Resource)]
struct ServerRooms {
    rooms: HashMap<u32, ServerRoom>,
    next_id: u32,
    /// Maps ClientId -> room they're in (for fast lookup).
    client_room: HashMap<ClientId, u32>,
}

impl Default for ServerRooms {
    fn default() -> Self {
        Self {
            rooms: HashMap::new(),
            next_id: 1,
            client_room: HashMap::new(),
        }
    }
}

struct ServerRoom {
    info: RoomInfo,
    players: Vec<ClientId>,
    timer_remaining: f32,
    timer_total: f32,
    timer_sync_cooldown: f32,
    map_seed: u64,
    map: Option<GameMap>,
    spawn_points: Vec<GridPosition>,
    /// Per-room alive tracking
    alive_count: u32,
    winner: Option<ClientId>,
    /// Per-room color index
    next_color_idx: usize,
    /// Maps ClientId -> Entity for players in this room
    client_entities: HashMap<ClientId, Entity>,
}

/// Marker: this player entity is a bot.
#[derive(Component)]
struct Bot;

/// Tracks per-bot AI cooldown.
#[derive(Component)]
struct BotAiTimer(Timer);

/// Grid position for bombs on the server.
#[derive(Component)]
struct BombPosition(GridPosition);

/// Movement cooldown — prevents moving every single tick (60Hz would be too fast)
#[derive(Component)]
struct MoveCooldown(Timer);

impl Default for MoveCooldown {
    fn default() -> Self {
        // ~8 tiles per second base speed
        Self(Timer::from_seconds(0.12, TimerMode::Once))
    }
}

/// Tracks which chunk a player is currently in (for AOI room updates).
#[derive(Component)]
struct PlayerChunk(u8, u8);

// ---------------------------------------------------------------------------
// Startup: generate map, start server
// ---------------------------------------------------------------------------

fn start_server(mut commands: Commands) {
    commands.start_server();
    info!("Lightyear server started, listening on UDP port {}", SERVER_PORT);
}

fn setup_map(mut commands: Commands, mode: Res<ActiveGameMode>) {
    let seed: u64 = rand::thread_rng().gen();

    let max_players = match mode.0 {
        GameMode::BattleRoyale => MAX_PLAYERS_BR,
        _ => MAX_PLAYERS_CLASSIC,
    };

    let mut map = match mode.0 {
        GameMode::BattleRoyale => GameMap::generate_massive(seed),
        _ => GameMap::generate_classic_with_seed(seed),
    };

    // Pre-clear spawn areas
    // Use deterministic seed for spawn positions so client can reproduce exactly
    let spawns = map.spawn_positions_with_seed(max_players as usize, seed.wrapping_add(1));
    for sp in &spawns {
        map.clear_spawn_area(sp);
    }

    commands.insert_resource(ServerSpawnPoints(spawns));
    commands.insert_resource(ServerMap { map, seed });
    commands.insert_resource(GameRoom::default());

    if mode.0 == GameMode::BattleRoyale {
        commands.insert_resource(ShrinkingZone::default());
        commands.insert_resource(ZoneUpdateTimer::default());
    }

    info!(
        "Server map generated (mode={:?}) with seed {}",
        mode.0, seed
    );
}

// ---------------------------------------------------------------------------
// Default rooms + room request handling
// ---------------------------------------------------------------------------

fn setup_default_rooms(mut commands: Commands, _mode: Res<ActiveGameMode>) {
    let mut rooms = ServerRooms::default();

    // Create default rooms for BOTH modes so clients can choose either
    for &(game_mode, max_players, timer_total, mode_name) in &[
        (GameMode::ClassicMultiplayer, MAX_PLAYERS_CLASSIC, CLASSIC_TIMER_SECS, "Classic Room"),
        (GameMode::BattleRoyale, MAX_PLAYERS_BR, BR_TIMER_SECS, "BR Arena"),
    ] {
        let room_id = rooms.next_id;
        rooms.next_id += 1;

        let seed: u64 = rand::thread_rng().gen();
        let mut map = match game_mode {
            GameMode::BattleRoyale => GameMap::generate_massive(seed),
            _ => GameMap::generate_classic_with_seed(seed),
        };
        let spawns = map.spawn_positions_with_seed(max_players as usize, seed.wrapping_add(1));
        for sp in &spawns {
            map.clear_spawn_area(sp);
        }

        rooms.rooms.insert(room_id, ServerRoom {
            info: RoomInfo {
                id: room_id,
                name: mode_name.to_string(),
                mode: game_mode,
                player_count: 0,
                max_players,
                status: RoomStatus::Waiting,
            },
            players: Vec::new(),
            timer_remaining: timer_total,
            timer_total,
            timer_sync_cooldown: 0.0,
            map_seed: seed,
            map: Some(map),
            spawn_points: spawns,
            alive_count: 0,
            winner: None,
            next_color_idx: 0,
            client_entities: HashMap::new(),
        });
        info!("Created default room '{}' (id={}) for {:?}", mode_name, room_id, game_mode);
    }

    commands.insert_resource(rooms);
}

fn handle_room_requests(
    mut list_events: EventReader<ServerReceiveMessage<RoomListRequest>>,
    mut create_events: EventReader<ServerReceiveMessage<CreateRoomRequest>>,
    mut join_events: EventReader<ServerReceiveMessage<JoinRoomRequest>>,
    mut server_rooms: ResMut<ServerRooms>,
    mut game_room: ResMut<GameRoom>,
    mut server_map: ResMut<ServerMap>,
    mut spawn_points: ResMut<ServerSpawnPoints>,
    mode: Res<ActiveGameMode>,
    mut commands: Commands,
    mut connection_manager: ResMut<ConnectionManager>,
    mut room_manager: ResMut<RoomManager>,
    // Queries for cleaning up stale entities when room starts fresh
    old_bombs: Query<Entity, With<Bomb>>,
    old_explosions: Query<Entity, (With<Explosion>, Without<Player>)>,
    old_powerups: Query<Entity, (With<Powerup>, Without<Player>)>,
    old_players: Query<Entity, (With<Player>, Without<Bomb>, Without<Powerup>)>,
) {
    // Handle room list requests
    for event in list_events.read() {
        let client_id = event.from;
        let rooms: Vec<RoomInfo> = server_rooms.rooms.values().map(|r| r.info.clone()).collect();
        let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
            &RoomListResponse { rooms },
            NetworkTarget::Single(client_id),
        );
    }

    // Handle create room requests
    for event in create_events.read() {
        let client_id = event.from;
        let msg = &event.message;

        let room_id = server_rooms.next_id;
        server_rooms.next_id += 1;

        let (max_players, timer_total) = match msg.mode {
            GameMode::BattleRoyale => (MAX_PLAYERS_BR, BR_TIMER_SECS),
            _ => (MAX_PLAYERS_CLASSIC, CLASSIC_TIMER_SECS),
        };

        let seed: u64 = rand::thread_rng().gen();
        let mut map = match msg.mode {
            GameMode::BattleRoyale => GameMap::generate_massive(seed),
            _ => GameMap::generate_classic_with_seed(seed),
        };
        let spawns = map.spawn_positions_with_seed(max_players as usize, seed.wrapping_add(1));
        for sp in &spawns {
            map.clear_spawn_area(sp);
        }

        let room = ServerRoom {
            info: RoomInfo {
                id: room_id,
                name: msg.name.clone(),
                mode: msg.mode,
                player_count: 0,
                max_players,
                status: RoomStatus::Waiting,
            },
            players: Vec::new(),
            timer_remaining: timer_total,
            timer_total,
            timer_sync_cooldown: 0.0,
            map_seed: seed,
            map: Some(map),
            spawn_points: spawns,
            alive_count: 0,
            winner: None,
            next_color_idx: 0,
            client_entities: HashMap::new(),
        };

        info!("Room '{}' (id={}) created by {:?}", msg.name, room_id, client_id);
        server_rooms.rooms.insert(room_id, room);

        // Auto-join the creator
        let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
            &JoinRoomResponse { room_id, success: true, mode: msg.mode },
            NetworkTarget::Single(client_id),
        );
        join_player_to_room(&mut server_rooms, &mut game_room, &mut server_map, &mut spawn_points,
                            &mode, &mut commands, &mut connection_manager, &mut room_manager,
                            client_id, room_id,
                            &old_bombs, &old_explosions, &old_powerups, &old_players);
    }

    // Handle join room requests
    for event in join_events.read() {
        let client_id = event.from;
        let room_id = event.message.room_id;

        let success = if let Some(room) = server_rooms.rooms.get(&room_id) {
            room.info.player_count < room.info.max_players && room.info.status != RoomStatus::Finished
        } else {
            false
        };

        let room_mode = server_rooms.rooms.get(&room_id)
            .map(|r| r.info.mode)
            .unwrap_or(GameMode::ClassicMultiplayer);
        let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
            &JoinRoomResponse { room_id, success, mode: room_mode },
            NetworkTarget::Single(client_id),
        );

        if success {
            join_player_to_room(&mut server_rooms, &mut game_room, &mut server_map, &mut spawn_points,
                                &mode, &mut commands, &mut connection_manager, &mut room_manager,
                                client_id, room_id,
                                &old_bombs, &old_explosions, &old_powerups, &old_players);
        }
    }
}

/// Add a player to a specific room and spawn their entity.
fn join_player_to_room(
    server_rooms: &mut ServerRooms,
    game_room: &mut GameRoom,
    server_map: &mut ServerMap,
    _spawn_points: &mut ServerSpawnPoints,
    _mode: &ActiveGameMode,
    commands: &mut Commands,
    connection_manager: &mut ConnectionManager,
    room_manager: &mut RoomManager,
    client_id: ClientId,
    room_id: u32,
    _old_bombs: &Query<Entity, With<Bomb>>,
    _old_explosions: &Query<Entity, (With<Explosion>, Without<Player>)>,
    _old_powerups: &Query<Entity, (With<Powerup>, Without<Player>)>,
    _old_players: &Query<Entity, (With<Player>, Without<Bomb>, Without<Powerup>)>,
) {
    // Remove from any previous room
    if let Some(old_room_id) = server_rooms.client_room.remove(&client_id) {
        if let Some(old_room) = server_rooms.rooms.get_mut(&old_room_id) {
            old_room.players.retain(|c| *c != client_id);
            old_room.info.player_count = old_room.players.len() as u32;
        }
    }

    let room = match server_rooms.rooms.get_mut(&room_id) {
        Some(r) => r,
        None => return,
    };

    room.players.push(client_id);
    room.info.player_count = room.players.len() as u32;
    server_rooms.client_room.insert(client_id, room_id);

    // Spawn player entity using room's map data
    let spawn_idx = room.info.player_count.saturating_sub(1) as usize;
    let spawn_pos = if spawn_idx < room.spawn_points.len() {
        room.spawn_points[spawn_idx]
    } else {
        GridPosition::new(1, 1)
    };

    let color_idx = room.next_color_idx % NET_PLAYER_COLORS.len();
    let color = NET_PLAYER_COLORS[color_idx];
    room.next_color_idx += 1;

    let replicate = if room.info.mode == GameMode::BattleRoyale {
        Replicate {
            relevance_mode: NetworkRelevanceMode::InterestManagement,
            sync: SyncTarget {
                prediction: NetworkTarget::Single(client_id),
                interpolation: NetworkTarget::AllExceptSingle(client_id),
            },
            controlled_by: ControlledBy {
                target: NetworkTarget::Single(client_id),
                ..default()
            },
            ..default()
        }
    } else {
        Replicate {
            sync: SyncTarget {
                prediction: NetworkTarget::Single(client_id),
                interpolation: NetworkTarget::AllExceptSingle(client_id),
            },
            controlled_by: ControlledBy {
                target: NetworkTarget::Single(client_id),
                ..default()
            },
            ..default()
        }
    };

    let chunk = spawn_pos.chunk();

    // Corner-based pixel coords (same as SP). Client pixel_to_3d adds +0.5 for visual centering.
    let entity_cmd = commands.spawn((
        replicate,
        NetPlayerId(client_id),
        NetPosition(Vec2::new(
            spawn_pos.x as f32 * TILE_SIZE,
            spawn_pos.y as f32 * TILE_SIZE,
        )),
        NetPlayerColor(color),
        NetPlayerAlive(true),
        NetBombRange(DEFAULT_BOMB_RANGE),
        NetBombCount(DEFAULT_BOMB_COUNT),
        NetPlayerSpeed(DEFAULT_SPEED),
        NetPlayerDirection(Direction::Down),
        Player {
            id: PlayerId(client_id.to_bits() as u32),
            direction: Direction::Down,
            alive: true,
        },
        PlayerStats::default(),
    ));

    let entity = entity_cmd.id();

    commands.entity(entity).insert((
        TempEffects::default(),
        GridPosition::new(spawn_pos.x, spawn_pos.y),
        Velocity::default(),
        Health::default(),
        PlayerChunk(chunk.0, chunk.1),
        MoveCooldown::default(),
    ));

    if room.info.mode == GameMode::BattleRoyale {
        let aoi_rooms = surrounding_room_ids(chunk.0, chunk.1);
        for rid in &aoi_rooms {
            room_manager.add_client(client_id, *rid);
            room_manager.add_entity(entity, *rid);
        }
    }

    room.client_entities.insert(client_id, entity);
    room.alive_count += 1;

    // Also update the legacy GameRoom
    game_room.client_entities.insert(client_id, entity);
    game_room.player_count = game_room.client_entities.len() as u32;
    game_room.alive_count += 1;

    info!(
        "Player {:?} joined room {} ('{}'), {}/{} players",
        client_id, room_id, room.info.name, room.info.player_count, room.info.max_players
    );

    // Check if room should auto-start
    let should_start = room.info.status == RoomStatus::Waiting && match room.info.mode {
        GameMode::ClassicMultiplayer => room.info.player_count >= CLASSIC_MIN_START,
        GameMode::BattleRoyale => room.info.player_count >= 1,
        _ => false,
    };

    if should_start {
        room.info.status = RoomStatus::Playing;
        room.timer_remaining = room.timer_total;
        room.timer_sync_cooldown = 0.0;

        // Sync room map to global ServerMap so collision detection uses the correct map
        if let Some(ref room_map) = room.map {
            server_map.map = room_map.clone();
            server_map.seed = room.map_seed;
        }
        _spawn_points.0 = room.spawn_points.clone();

        let map_seed = room.map_seed;
        let map_width = server_map.map.width;
        let map_height = server_map.map.height;

        // Send GameStartMsg to all players in the room
        for &pid in &room.players {
            let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
                &GameStartMsg {
                    map_seed,
                    map_width,
                    map_height,
                    player_count: room.info.player_count,
                    game_mode: room.info.mode,
                },
                NetworkTarget::Single(pid),
            );
        }

        info!("Room {} ('{}') started with {} players!", room_id, room.info.name, room.info.player_count);
    }
    // Note: for Classic rooms still in Waiting status, we intentionally
    // don't send GameStartMsg yet — it will be sent when the room starts
    // (i.e. when enough players join). This avoids the first player
    // receiving a duplicate GameStartMsg that causes a visual reset.
}

// ---------------------------------------------------------------------------
// Room timer ticking + sync
// ---------------------------------------------------------------------------

fn tick_room_timers(
    time: Res<Time>,
    mut server_rooms: ResMut<ServerRooms>,
    mut connection_manager: ResMut<ConnectionManager>,
) {
    let dt = time.delta_secs();

    for (room_id, room) in server_rooms.rooms.iter_mut() {
        if room.info.status != RoomStatus::Playing {
            continue;
        }

        room.timer_remaining -= dt;

        // Timer sync broadcast
        room.timer_sync_cooldown -= dt;
        if room.timer_sync_cooldown <= 0.0 {
            room.timer_sync_cooldown = TIMER_SYNC_INTERVAL;
            for &pid in &room.players {
                let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
                    &TimerSyncMsg {
                        remaining_secs: room.timer_remaining.max(0.0),
                        total_secs: room.timer_total,
                    },
                    NetworkTarget::Single(pid),
                );
            }
        }

        // Timer expired
        if room.timer_remaining <= 0.0 {
            room.timer_remaining = 0.0;
            room.info.status = RoomStatus::Finished;

            for &pid in &room.players {
                let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
                    &GameOverMsg { winner_id: room.winner },
                    NetworkTarget::Single(pid),
                );
            }
            info!("Room {} ('{}') timer expired — game over!", room_id, room.info.name);
        }
    }
}

// ---------------------------------------------------------------------------
// Connection handling
// ---------------------------------------------------------------------------

fn handle_connections(
    mut connect_events: EventReader<ConnectEvent>,
    mut connection_manager: ResMut<ConnectionManager>,
    server_rooms: Res<ServerRooms>,
) {
    for event in connect_events.read() {
        let client_id = event.client_id;
        info!("Client connected: {:?} — sending room list", client_id);

        // Send room list to newly connected client so they can pick a room
        let rooms: Vec<RoomInfo> = server_rooms.rooms.values().map(|r| r.info.clone()).collect();
        let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
            &RoomListResponse { rooms },
            NetworkTarget::Single(client_id),
        );
    }
}

fn handle_disconnections(
    mut disconnect_events: EventReader<DisconnectEvent>,
    mut room: ResMut<GameRoom>,
    mut server_rooms: ResMut<ServerRooms>,
    mut commands: Commands,
    _mode: Res<ActiveGameMode>,
    mut connection_manager: ResMut<ConnectionManager>,
) {
    for event in disconnect_events.read() {
        let client_id = event.client_id;
        info!("Client disconnected: {:?}", client_id);

        // Clean up from room system
        if let Some(room_id) = server_rooms.client_room.remove(&client_id) {
            if let Some(sr) = server_rooms.rooms.get_mut(&room_id) {
                sr.players.retain(|c| *c != client_id);
                sr.info.player_count = sr.players.len() as u32;
                if let Some(entity) = sr.client_entities.remove(&client_id) {
                    if let Some(mut ec) = commands.get_entity(entity) {
                        ec.despawn();
                    }
                }
                sr.alive_count = sr.alive_count.saturating_sub(1);

                // BR mode: broadcast updated alive count
                if sr.info.mode == GameMode::BattleRoyale {
                    for &pid in &sr.players {
                        let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
                            &AliveCountMsg {
                                alive: sr.alive_count,
                                total: sr.info.player_count,
                            },
                            NetworkTarget::Single(pid),
                        );
                    }
                }
            }
        }

        // Legacy GameRoom cleanup
        if let Some(entity) = room.client_entities.remove(&client_id) {
            if let Some(mut ec) = commands.get_entity(entity) {
                ec.despawn();
            }
            room.player_count = room.player_count.saturating_sub(1);
            room.alive_count = room.alive_count.saturating_sub(1);
        }
    }
}

// ---------------------------------------------------------------------------
// Input processing (FixedUpdate)
// ---------------------------------------------------------------------------

fn process_inputs(
    time: Res<Time<Fixed>>,
    mut query: Query<(
        &NetPlayerId,
        &mut NetPosition,
        &NetPlayerSpeed,
        &NetPlayerAlive,
        &mut Player,
        &mut PlayerStats,
        &mut GridPosition,
        &mut NetPlayerDirection,
        &NetPlayerColor,
        &lightyear::inputs::native::ActionState<PlayerInput>,
        &mut MoveCooldown,
    )>,
    bombs_q: Query<&BombPosition, Without<Player>>,
    server_map: Res<ServerMap>,
    mut commands: Commands,
    mut connection_manager: ResMut<ConnectionManager>,
) {
    let dt = time.delta();
    for (_net_pid, mut net_pos, net_speed, net_alive, mut player, mut stats, mut gp, mut net_dir, net_color, action_state, mut move_cd) in
        &mut query
    {
        if !net_alive.0 || !player.alive {
            continue;
        }

        // Tick movement cooldown
        move_cd.0.tick(dt);

        let Some(ref input) = action_state.value else {
            continue;
        };

        match input {
            PlayerInput::Move(dir) => {
                // Only move if cooldown finished
                if !move_cd.0.finished() {
                    // Don't skip — fall through so PlaceBomb can still work next tick
                    // But don't move
                } else {
                    if dir.up {
                        player.direction = Direction::Up;
                    } else if dir.down {
                        player.direction = Direction::Down;
                    } else if dir.left {
                        player.direction = Direction::Left;
                    } else if dir.right {
                        player.direction = Direction::Right;
                    }
                    net_dir.0 = player.direction;

                    // Pixel-based continuous movement with AABB collision
                    let mut dx = 0.0f32;
                    let mut dy = 0.0f32;
                    if dir.up { dy += 1.0; }
                    if dir.down { dy -= 1.0; }
                    if dir.left { dx -= 1.0; }
                    if dir.right { dx += 1.0; }

                    // Normalize diagonal movement so it's not faster
                    let len = (dx * dx + dy * dy).sqrt();
                    if len < 0.01 { continue; } // no movement
                    dx /= len;
                    dy /= len;

                    let speed = net_speed.0 * time.delta_secs();
                    // Cap step size to prevent tunneling (independent of collision margin)
                    let max_step = 6.0;
                    let step = speed.min(max_step);
                    let new_x = (net_pos.0.x + dx * step)
                        .max(TILE_SIZE)
                        .min((server_map.map.width as f32 - 2.0) * TILE_SIZE);
                    let new_y = (net_pos.0.y + dy * step)
                        .max(TILE_SIZE)
                        .min((server_map.map.height as f32 - 2.0) * TILE_SIZE);

                    // AABB collision: player at corner (px, py), occupies (px..px+32, py..py+32)
                    // Inset by margin so player doesn't get stuck at exact tile boundaries
                    let margin = 1.5;
                    let check_points = [
                        (new_x + margin, new_y + margin),
                        (new_x + TILE_SIZE - margin, new_y + margin),
                        (new_x + margin, new_y + TILE_SIZE - margin),
                        (new_x + TILE_SIZE - margin, new_y + TILE_SIZE - margin),
                    ];

                    let mut blocked = false;
                    if !stats.is_ghost {
                        for &(cx, cy) in &check_points {
                            let tile_x = (cx / TILE_SIZE).floor() as u16;
                            let tile_y = (cy / TILE_SIZE).floor() as u16;
                            if !server_map.map.is_walkable(tile_x, tile_y) {
                                blocked = true;
                                break;
                            }
                        }
                    }

                    // Bomb collision check (corner pos + half tile for center)
                    let new_gp = GridPosition::from_world(Vec2::new(
                        new_x + TILE_SIZE * 0.5,
                        new_y + TILE_SIZE * 0.5,
                    ));
                    if !blocked && !stats.is_ghost {
                        let on_bomb_now = bombs_q.iter().any(|bp| bp.0.x == gp.x && bp.0.y == gp.y);
                        let bomb_at_target = bombs_q.iter().any(|bp| bp.0.x == new_gp.x && bp.0.y == new_gp.y);
                        if bomb_at_target && !on_bomb_now {
                            blocked = true;
                        }
                    }

                    if !blocked {
                        // Try full movement
                        net_pos.0.x = new_x;
                        net_pos.0.y = new_y;
                        gp.x = new_gp.x;
                        gp.y = new_gp.y;
                    } else {
                        // Try axis-separated movement (slide along walls)
                        let mut slide_x = net_pos.0.x;
                        let mut slide_y = net_pos.0.y;

                        // Try X only (corner-based AABB)
                        if dir.left || dir.right {
                            let x_dir = if dir.right { 1.0 } else { -1.0 };
                            let try_x = (net_pos.0.x + x_dir * step)
                                .max(TILE_SIZE).min((server_map.map.width as f32 - 2.0) * TILE_SIZE);
                            let pts = [
                                (try_x + margin, net_pos.0.y + margin),
                                (try_x + TILE_SIZE - margin, net_pos.0.y + margin),
                                (try_x + margin, net_pos.0.y + TILE_SIZE - margin),
                                (try_x + TILE_SIZE - margin, net_pos.0.y + TILE_SIZE - margin),
                            ];
                            let x_ok = stats.is_ghost || pts.iter().all(|&(cx, cy)| {
                                server_map.map.is_walkable((cx / TILE_SIZE).floor() as u16, (cy / TILE_SIZE).floor() as u16)
                            });
                            if x_ok { slide_x = try_x; }
                        }

                        // Try Y only (corner-based AABB)
                        if dir.up || dir.down {
                            let y_dir = if dir.up { 1.0 } else { -1.0 };
                            let try_y = (net_pos.0.y + y_dir * step)
                                .max(TILE_SIZE).min((server_map.map.height as f32 - 2.0) * TILE_SIZE);
                            let pts = [
                                (slide_x + margin, try_y + margin),
                                (slide_x + TILE_SIZE - margin, try_y + margin),
                                (slide_x + margin, try_y + TILE_SIZE - margin),
                                (slide_x + TILE_SIZE - margin, try_y + TILE_SIZE - margin),
                            ];
                            let y_ok = stats.is_ghost || pts.iter().all(|&(cx, cy)| {
                                server_map.map.is_walkable((cx / TILE_SIZE).floor() as u16, (cy / TILE_SIZE).floor() as u16)
                            });
                            if y_ok { slide_y = try_y; }
                        }

                        net_pos.0.x = slide_x;
                        net_pos.0.y = slide_y;
                        let slid_gp = GridPosition::from_world(Vec2::new(
                            slide_x + TILE_SIZE * 0.5,
                            slide_y + TILE_SIZE * 0.5,
                        ));
                        gp.x = slid_gp.x;
                        gp.y = slid_gp.y;
                    }
                }
            }
            PlayerInput::PlaceBomb => {
                // Prevent bomb stacking
                let bomb_exists = bombs_q.iter().any(|bp| bp.0.x == gp.x && bp.0.y == gp.y);
                if !bomb_exists && stats.can_place_bomb() {
                    stats.bombs_placed += 1;
                    let range = stats.bomb_range;
                    let remote = stats.remote_bomb;
                    commands.spawn((
                        Bomb::new(player.id, range, remote),
                        BombPosition(GridPosition::new(gp.x, gp.y)),
                        GridPosition::new(gp.x, gp.y),
                    ));

                    // Determine color index from player color
                    let color_idx = NET_PLAYER_COLORS.iter().position(|c| *c == net_color.0).unwrap_or(0) as u8;

                    // Broadcast bomb placement to all clients
                    let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
                        &BombPlacedMsg {
                            x: gp.x,
                            y: gp.y,
                            owner_color_idx: color_idx,
                            fuse_secs: BOMB_FUSE_SECS,
                        },
                        NetworkTarget::All,
                    );
                }
            }
            PlayerInput::None => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Temp effects tick
// ---------------------------------------------------------------------------

fn temp_effects_tick(
    time: Res<Time<Fixed>>,
    map: Res<ServerMap>,
    mut query: Query<(&mut PlayerStats, &mut TempEffects, &mut GridPosition, &mut NetPosition)>,
) {
    let dt = time.delta_secs();
    for (mut stats, mut effects, mut gp, mut net_pos) in &mut query {
        let was_ghost = stats.is_ghost;
        stats.tick_temp_effects(&mut effects, dt);

        // If ghost just expired, check if player is stuck using AABB
        if was_ghost && !stats.is_ghost {
            let px = net_pos.0.x;
            let py = net_pos.0.y;
            let margin = 0.5;
            let corners = [
                (px + margin, py + margin),
                (px + TILE_SIZE - margin, py + margin),
                (px + margin, py + TILE_SIZE - margin),
                (px + TILE_SIZE - margin, py + TILE_SIZE - margin),
            ];
            let stuck = corners.iter().any(|&(cx, cy)| {
                let tx = (cx / TILE_SIZE).floor() as u16;
                let ty = (cy / TILE_SIZE).floor() as u16;
                !map.map.is_walkable(tx, ty)
            });

            if stuck {
                if !map.map.is_walkable(gp.x, gp.y) {
                    // Grid tile unwalkable — spiral search
                    let mut found = false;
                    'search: for radius in 1..20u16 {
                        for dy in -(radius as i32)..=(radius as i32) {
                            for dx in -(radius as i32)..=(radius as i32) {
                                if dx.unsigned_abs() as u16 != radius && dy.unsigned_abs() as u16 != radius {
                                    continue;
                                }
                                let nx = gp.x as i32 + dx;
                                let ny = gp.y as i32 + dy;
                                if nx > 0 && ny > 0 {
                                    let (ux, uy) = (nx as u16, ny as u16);
                                    if ux < map.map.width && uy < map.map.height && map.map.is_walkable(ux, uy) {
                                        gp.x = ux;
                                        gp.y = uy;
                                        net_pos.0 = Vec2::new(ux as f32 * TILE_SIZE, uy as f32 * TILE_SIZE);
                                        found = true;
                                        break 'search;
                                    }
                                }
                            }
                        }
                    }
                    if !found {
                        gp.x = 1;
                        gp.y = 1;
                        net_pos.0 = Vec2::new(TILE_SIZE, TILE_SIZE);
                    }
                } else {
                    // Grid tile walkable but hitbox overlaps wall — snap to tile origin
                    net_pos.0 = Vec2::new(gp.x as f32 * TILE_SIZE, gp.y as f32 * TILE_SIZE);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Bomb systems
// ---------------------------------------------------------------------------

fn bomb_tick_system(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    mut map: ResMut<ServerMap>,
    mut bombs: Query<(Entity, &mut Bomb, &BombPosition)>,
    mut player_stats: Query<(&Player, &mut PlayerStats)>,
    mut connection_manager: ResMut<ConnectionManager>,
) {
    for (entity, mut bomb, bpos) in &mut bombs {
        bomb.timer.tick(time.delta());
        if bomb.timer.finished() {
            // Look up owner's blast_pierce
            let pierce = player_stats.iter().find_map(|(p, s)| {
                if p.id == bomb.owner { Some(s.blast_pierce) } else { None }
            }).unwrap_or(false);

            // Return bomb to owner
            for (p, mut stats) in &mut player_stats {
                if p.id == bomb.owner {
                    stats.bombs_placed = stats.bombs_placed.saturating_sub(1);
                    break;
                }
            }

            let tiles = explosion_tiles(bpos.0, bomb.range, pierce, |x, y| {
                if map.map.is_wall(x, y) {
                    Some(true)
                } else if map.map.is_brick(x, y) {
                    Some(false)
                } else {
                    None
                }
            });

            let owner = bomb.owner;
            commands.entity(entity).despawn();

            for tile in tiles {
                // Send explosion message to all clients
                let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
                    &ExplosionMsg {
                        x: tile.x,
                        y: tile.y,
                    },
                    NetworkTarget::All,
                );

                // Spawn server-side explosion entity for damage detection
                commands.spawn((
                    Explosion::new(owner),
                    GridPosition::new(tile.x, tile.y),
                ));

                // Handle brick destruction — clear in server map immediately
                if map.map.is_brick(tile.x, tile.y) {
                    map.map.set(tile.x, tile.y, TileKind::Empty);
                    let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
                        &BrickDestroyMsg {
                            x: tile.x,
                            y: tile.y,
                        },
                        NetworkTarget::All,
                    );

                    // Maybe spawn a powerup
                    let mut rng = rand::thread_rng();
                    if rng.gen::<f32>() < POWERUP_DROP_CHANCE {
                        let kind = PowerupKind::random(rng.gen::<f32>());
                        commands.spawn((
                            Powerup { kind },
                            GridPosition::new(tile.x, tile.y),
                        ));
                        let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
                            &PowerupSpawnMsg {
                                x: tile.x,
                                y: tile.y,
                                kind,
                            },
                            NetworkTarget::All,
                        );
                    }
                }
            }
        }
    }
}

fn brick_destroy_system(
    mut map: ResMut<ServerMap>,
    explosions: Query<&GridPosition, With<Explosion>>,
    mut commands: Commands,
    mut connection_manager: ResMut<ConnectionManager>,
) {
    let mut rng = rand::thread_rng();
    // Check all explosion positions for bricks to destroy
    for gp in &explosions {
        if map.map.is_brick(gp.x, gp.y) {
            map.map.set(gp.x, gp.y, TileKind::Empty);

            // Maybe spawn a powerup
            if rng.gen::<f32>() < POWERUP_DROP_CHANCE {
                let kind = PowerupKind::random(rng.gen::<f32>());
                commands.spawn((
                    Powerup { kind },
                    GridPosition::new(gp.x, gp.y),
                ));

                let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
                    &PowerupSpawnMsg {
                        x: gp.x,
                        y: gp.y,
                        kind,
                    },
                    NetworkTarget::All,
                );
            }
        }
    }
}

fn explosion_cleanup(
    time: Res<Time<Fixed>>,
    mut commands: Commands,
    mut explosions: Query<(Entity, &mut Explosion)>,
) {
    for (entity, mut exp) in &mut explosions {
        exp.timer.tick(time.delta());
        if exp.timer.finished() {
            commands.entity(entity).despawn();
        }
    }
}

// ---------------------------------------------------------------------------
// Powerup collection
// ---------------------------------------------------------------------------

fn powerup_collection_system(
    mut commands: Commands,
    players: Query<(&GridPosition, &Player, Entity)>,
    mut stats_q: Query<(&mut PlayerStats, &mut TempEffects, &mut NetBombRange, &mut NetBombCount, &mut NetPlayerSpeed)>,
    powerups: Query<(Entity, &GridPosition, &Powerup)>,
    mut connection_manager: ResMut<ConnectionManager>,
) {
    for (pgp, player, player_entity) in &players {
        if !player.alive {
            continue;
        }
        for (pu_entity, pu_gp, pu) in &powerups {
            if pgp.x == pu_gp.x && pgp.y == pu_gp.y {
                if let Ok((mut stats, mut effects, mut net_range, mut net_count, mut net_speed)) =
                    stats_q.get_mut(player_entity)
                {
                    stats.apply_powerup_with_effects(pu.kind, &mut effects);
                    // Sync net components
                    net_range.0 = stats.bomb_range;
                    net_count.0 = stats.bomb_count;
                    net_speed.0 = stats.speed;

                    let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
                        &PowerupPickupMsg {
                            x: pu_gp.x,
                            y: pu_gp.y,
                        },
                        NetworkTarget::All,
                    );
                }
                commands.entity(pu_entity).despawn();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Player death detection
// ---------------------------------------------------------------------------

fn player_death_system(
    mut players: Query<(
        &GridPosition,
        &mut Player,
        &mut Health,
        &mut PlayerStats,
        &mut NetPlayerAlive,
        &NetPlayerId,
    )>,
    explosions: Query<(&GridPosition, &Explosion)>,
    mut room: ResMut<GameRoom>,
    mode: Res<ActiveGameMode>,
    mut connection_manager: ResMut<ConnectionManager>,
) {
    for (pgp, mut player, mut hp, mut stats, mut net_alive, net_pid) in &mut players {
        if !player.alive {
            continue;
        }
        for (egp, exp) in &explosions {
            if pgp.x == egp.x && pgp.y == egp.y {
                if stats.has_shield {
                    stats.has_shield = false;
                    continue;
                }
                hp.current = hp.current.saturating_sub(1);
                if hp.current == 0 {
                    // Check extra life before killing
                    if stats.extra_life {
                        stats.extra_life = false;
                        hp.current = 1;
                        continue;
                    }
                    player.alive = false;
                    net_alive.0 = false;
                    room.alive_count = room.alive_count.saturating_sub(1);
                    info!(
                        "Player {} killed ({} alive)",
                        player.id.0, room.alive_count
                    );

                    // BR mode: send kill feed and alive count
                    if mode.0 == GameMode::BattleRoyale {
                        // Find killer by matching explosion owner PlayerId to a client
                        let killer_cid = room.client_entities.iter().find_map(|(cid, _)| {
                            if exp.owner.0 == cid.to_bits() as u32 && exp.owner != player.id {
                                Some(*cid)
                            } else {
                                None
                            }
                        });

                        let _ = connection_manager
                            .send_message_to_target::<ReliableChannel, _>(
                                &KillFeedMsg {
                                    victim_id: net_pid.0,
                                    killer_id: killer_cid,
                                },
                                NetworkTarget::All,
                            );

                        let _ = connection_manager
                            .send_message_to_target::<ReliableChannel, _>(
                                &AliveCountMsg {
                                    alive: room.alive_count,
                                    total: room.player_count,
                                },
                                NetworkTarget::All,
                            );
                    }
                }
                break;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Game over detection
// ---------------------------------------------------------------------------

fn game_over_system(
    mut room: ResMut<GameRoom>,
    players: Query<(&Player, &NetPlayerId)>,
    mut connection_manager: ResMut<ConnectionManager>,
) {
    if room.player_count < 2 || room.alive_count > 1 {
        return;
    }
    if room.winner.is_some() {
        return;
    }

    let mut winner_client: Option<ClientId> = None;
    for (p, net_pid) in &players {
        if p.alive {
            winner_client = Some(net_pid.0);
            break;
        }
    }

    room.winner = winner_client;

    let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
        &GameOverMsg {
            winner_id: winner_client,
        },
        NetworkTarget::All,
    );

    if let Some(winner) = winner_client {
        info!("GAME OVER - Client {:?} wins!", winner);
    } else {
        info!("GAME OVER - Draw!");
    }
}

// ---------------------------------------------------------------------------
// Bot AI (for filling empty slots)
// ---------------------------------------------------------------------------

fn bot_ai_system(
    time: Res<Time>,
    map: Res<ServerMap>,
    mut bots: Query<
        (
            &mut GridPosition,
            &mut Velocity,
            &mut Player,
            &mut PlayerStats,
            &mut NetPosition,
            &mut BotAiTimer,
        ),
        With<Bot>,
    >,
    bombs_q: Query<(&BombPosition, &Bomb)>,
    all_players: Query<(&GridPosition, &Player), Without<Bot>>,
    mut commands: Commands,
) {
    let mut rng = rand::thread_rng();

    for (mut gp, mut vel, mut player, mut stats, mut net_pos, mut ai_timer) in &mut bots {
        if !player.alive {
            vel.x = 0.0;
            vel.y = 0.0;
            continue;
        }
        ai_timer.0.tick(time.delta());
        if !ai_timer.0.finished() {
            continue;
        }

        let my_x = gp.x;
        let my_y = gp.y;

        // Danger detection
        let mut in_danger = false;
        for (bp, bomb) in &bombs_q {
            let tiles = explosion_tiles(bp.0, bomb.range, false, |x, y| {
                if map.map.is_wall(x, y) {
                    Some(true)
                } else if map.map.is_brick(x, y) {
                    Some(false)
                } else {
                    None
                }
            });
            if tiles.iter().any(|t| t.x == my_x && t.y == my_y) {
                in_danger = true;
                break;
            }
        }

        if in_danger {
            let dirs: [(i32, i32); 4] = [(0, 1), (0, -1), (1, 0), (-1, 0)];
            let mut safe_dirs = Vec::new();
            for (ddx, ddy) in &dirs {
                let nx = my_x as i32 + ddx;
                let ny = my_y as i32 + ddy;
                if nx < 0 || ny < 0 {
                    continue;
                }
                if map.map.is_walkable(nx as u16, ny as u16) {
                    safe_dirs.push((*ddx, *ddy));
                }
            }
            if !safe_dirs.is_empty() {
                let (ddx, ddy) = safe_dirs[rng.gen_range(0..safe_dirs.len())];
                vel.x = ddx as f32;
                vel.y = ddy as f32;
                player.direction = dir_from_delta(ddx, ddy);
                // Move bot
                let nx = (my_x as i32 + ddx) as u16;
                let ny = (my_y as i32 + ddy) as u16;
                gp.x = nx;
                gp.y = ny;
                net_pos.0 = Vec2::new(nx as f32 * TILE_SIZE, ny as f32 * TILE_SIZE);
            }
            continue;
        }

        // Bomb placement near enemies
        let mut near_enemy = false;
        for (other_gp, other_p) in &all_players {
            if other_p.id == player.id || !other_p.alive {
                continue;
            }
            let dist = (other_gp.x as i32 - my_x as i32).unsigned_abs()
                + (other_gp.y as i32 - my_y as i32).unsigned_abs();
            if dist <= 3 {
                near_enemy = true;
                break;
            }
        }
        if near_enemy && stats.can_place_bomb() && rng.gen_bool(0.4) {
            stats.bombs_placed += 1;
            let range = stats.bomb_range;
            let remote = stats.remote_bomb;
            commands.spawn((
                Bomb::new(player.id, range, remote),
                BombPosition(GridPosition::new(my_x, my_y)),
                GridPosition::new(my_x, my_y),
            ));
            continue;
        }

        // Random movement
        let dirs: [(i32, i32); 4] = [(0, 1), (0, -1), (1, 0), (-1, 0)];
        let mut walkable = Vec::new();
        for (ddx, ddy) in &dirs {
            let nx = my_x as i32 + ddx;
            let ny = my_y as i32 + ddy;
            if nx < 0 || ny < 0 {
                continue;
            }
            if map.map.is_walkable(nx as u16, ny as u16) {
                walkable.push((*ddx, *ddy));
            }
        }
        if walkable.is_empty() {
            vel.x = 0.0;
            vel.y = 0.0;
        } else {
            let (ddx, ddy) = walkable[rng.gen_range(0..walkable.len())];
            vel.x = ddx as f32;
            vel.y = ddy as f32;
            player.direction = dir_from_delta(ddx, ddy);
            let nx = (my_x as i32 + ddx) as u16;
            let ny = (my_y as i32 + ddy) as u16;
            if map.map.is_walkable(nx, ny) {
                gp.x = nx;
                gp.y = ny;
                net_pos.0 = Vec2::new(nx as f32 * TILE_SIZE, ny as f32 * TILE_SIZE);
            }
        }
    }
}

fn dir_from_delta(dx: i32, dy: i32) -> Direction {
    match (dx, dy) {
        (0, 1) => Direction::Up,
        (0, -1) => Direction::Down,
        (1, 0) => Direction::Right,
        (-1, 0) => Direction::Left,
        _ => Direction::Down,
    }
}

// ---------------------------------------------------------------------------
// AOI (Area of Interest) helpers
// ---------------------------------------------------------------------------

/// Convert chunk coordinates to a lightyear RoomId.
fn chunk_to_room_id(cx: u8, cy: u8) -> RoomId {
    RoomId((cx as u64) * 256 + (cy as u64))
}

/// Get the 3x3 surrounding room IDs for a given chunk.
fn surrounding_room_ids(cx: u8, cy: u8) -> Vec<RoomId> {
    let mut rooms = Vec::with_capacity(9);
    for dy in -1i8..=1 {
        for dx in -1i8..=1 {
            let nx = cx as i8 + dx;
            let ny = cy as i8 + dy;
            if nx >= 0 && ny >= 0 {
                rooms.push(chunk_to_room_id(nx as u8, ny as u8));
            }
        }
    }
    rooms
}

// ---------------------------------------------------------------------------
// AOI room update system (BR mode)
// ---------------------------------------------------------------------------

/// When a player moves to a new chunk, update their room membership.
fn aoi_room_update_system(
    mut players: Query<(
        Entity,
        &NetPlayerId,
        &GridPosition,
        &mut PlayerChunk,
        &Player,
    )>,
    mut room_manager: ResMut<RoomManager>,
    mode: Res<ActiveGameMode>,
) {
    if mode.0 != GameMode::BattleRoyale {
        return;
    }

    for (entity, net_pid, gp, mut pchunk, player) in &mut players {
        if !player.alive {
            continue;
        }
        let new_chunk = gp.chunk();
        if new_chunk.0 == pchunk.0 && new_chunk.1 == pchunk.1 {
            continue;
        }

        let old_rooms = surrounding_room_ids(pchunk.0, pchunk.1);
        let new_rooms = surrounding_room_ids(new_chunk.0, new_chunk.1);

        // Remove from rooms no longer in range
        for rid in &old_rooms {
            if !new_rooms.contains(rid) {
                room_manager.remove_client(net_pid.0, *rid);
                room_manager.remove_entity(entity, *rid);
            }
        }

        // Add to newly entered rooms
        for rid in &new_rooms {
            if !old_rooms.contains(rid) {
                room_manager.add_client(net_pid.0, *rid);
                room_manager.add_entity(entity, *rid);
            }
        }

        pchunk.0 = new_chunk.0;
        pchunk.1 = new_chunk.1;
    }
}

/// Add bombs/explosions/powerups to the appropriate room when spawned (BR mode).
fn aoi_entity_room_system(
    new_bombs: Query<(Entity, &GridPosition), (With<Bomb>, Without<Player>)>,
    new_explosions: Query<(Entity, &GridPosition), (With<Explosion>, Without<Player>)>,
    new_powerups: Query<(Entity, &GridPosition), (With<Powerup>, Without<Player>)>,
    mut room_manager: ResMut<RoomManager>,
    mode: Res<ActiveGameMode>,
) {
    if mode.0 != GameMode::BattleRoyale {
        return;
    }

    // For each entity with a grid position, add to its chunk room
    // (lightyear deduplicates, so re-adding is safe)
    for (entity, gp) in new_bombs.iter().chain(new_explosions.iter()).chain(new_powerups.iter()) {
        let chunk = gp.chunk();
        let rid = chunk_to_room_id(chunk.0, chunk.1);
        room_manager.add_entity(entity, rid);
    }
}

// ---------------------------------------------------------------------------
// Battle Royale: zone tick + damage
// ---------------------------------------------------------------------------

fn zone_tick_system(
    time: Res<Time>,
    mut zone: ResMut<ShrinkingZone>,
    mut zone_timer: ResMut<ZoneUpdateTimer>,
    mut connection_manager: ResMut<ConnectionManager>,
) {
    let dt = time.delta_secs();
    zone.tick(dt);

    zone_timer.0.tick(time.delta());
    if zone_timer.0.just_finished() {
        let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
            &ZoneUpdateMsg {
                center_x: zone.center_x,
                center_y: zone.center_y,
                current_radius: zone.current_radius,
                phase: zone.phase,
            },
            NetworkTarget::All,
        );
    }
}

fn zone_damage_system(
    zone: Res<ShrinkingZone>,
    time: Res<Time>,
    mut players: Query<(
        &GridPosition,
        &mut Player,
        &mut Health,
        &mut NetPlayerAlive,
        &NetPlayerId,
    )>,
    mut room: ResMut<GameRoom>,
    mut connection_manager: ResMut<ConnectionManager>,
) {
    let dt = time.delta_secs();

    for (gp, mut player, mut hp, mut net_alive, net_pid) in &mut players {
        if !player.alive {
            continue;
        }

        let damage = zone.damage_at(gp.x, gp.y, dt);
        if damage <= 0.0 {
            continue;
        }

        let damage_u8 = (damage as u8).max(1);
        hp.current = hp.current.saturating_sub(damage_u8);

        if hp.current == 0 {
            player.alive = false;
            net_alive.0 = false;
            room.alive_count = room.alive_count.saturating_sub(1);
            info!(
                "Player {} killed by zone ({} alive)",
                player.id.0, room.alive_count
            );

            // Zone kill: no killer
            let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
                &KillFeedMsg {
                    victim_id: net_pid.0,
                    killer_id: None,
                },
                NetworkTarget::All,
            );

            let _ = connection_manager.send_message_to_target::<ReliableChannel, _>(
                &AliveCountMsg {
                    alive: room.alive_count,
                    total: room.player_count,
                },
                NetworkTarget::All,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Mode selection from CLI / env
// ---------------------------------------------------------------------------

fn detect_game_mode() -> GameMode {
    // Check command-line args
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--battle-royale") {
        return GameMode::BattleRoyale;
    }

    // Check environment variable
    if let Ok(val) = std::env::var("GAME_MODE") {
        if val.eq_ignore_ascii_case("br") || val.eq_ignore_ascii_case("battle-royale") || val.eq_ignore_ascii_case("battleroyale") {
            return GameMode::BattleRoyale;
        }
    }

    GameMode::ClassicMultiplayer
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

fn main() {
    let game_mode = detect_game_mode();
    info!("Selected game mode: {:?}", game_mode);

    // Build lightyear server config
    let server_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), SERVER_PORT);

    let net_config = NetConfig::Netcode {
        config: NetcodeConfig::default(),
        io: IoConfig {
            transport: ServerTransport::UdpSocket(server_addr),
            ..default()
        },
    };

    let server_config = ServerConfig {
        shared: shared_config(),
        net: vec![net_config],
        replication: ReplicationConfig {
            ..default()
        },
        ..default()
    };

    info!("BomberGame dedicated server starting on {}...", server_addr);

    let mut app = App::new();

    app
        // Headless: no rendering, no window
        .add_plugins(MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(
            Duration::from_secs_f64(1.0 / FIXED_TIMESTEP_HZ),
        )))
        .add_plugins(bevy::log::LogPlugin {
            level: bevy::log::Level::INFO,
            filter: "wgpu=error,bevy_ecs=warn,bevy_time=warn".to_string(),
            ..default()
        })
        .add_plugins(StatesPlugin)
        .add_plugins(HierarchyPlugin)
        // Lightyear server (includes RoomPlugin automatically)
        .add_plugins(ServerPlugins {
            config: server_config,
        })
        // Protocol registration
        .add_plugins(BomberProtocolPlugin)
        // Mode resource (available before Startup)
        .insert_resource(ActiveGameMode(game_mode))
        // States
        .init_state::<GamePhase>()
        .init_state::<GameMode>()
        // Events (server-side only)
        .add_event::<BombPlacedEvent>()
        .add_event::<ExplosionEvent>()
        .add_event::<PlayerDeathEvent>()
        .add_event::<BrickDestroyedEvent>()
        // Startup
        .add_systems(Startup, (setup_map, setup_default_rooms, start_server))
        // Connection + room handling (Update)
        .add_systems(
            Update,
            (handle_connections, handle_disconnections, handle_room_requests, tick_room_timers),
        )
        // Game logic (FixedUpdate) -- shared between modes
        .add_systems(
            FixedUpdate,
            (
                process_inputs,
                temp_effects_tick,
                bot_ai_system,
                bomb_tick_system,
                brick_destroy_system,
                explosion_cleanup,
                powerup_collection_system,
                player_death_system,
                game_over_system,
            )
                .chain(),
        );

    // Battle Royale specific systems
    if game_mode == GameMode::BattleRoyale {
        app.add_systems(
            FixedUpdate,
            (
                zone_tick_system,
                zone_damage_system,
                aoi_room_update_system,
                aoi_entity_room_system,
            )
                .after(game_over_system),
        );
    }

    app.run();
}
