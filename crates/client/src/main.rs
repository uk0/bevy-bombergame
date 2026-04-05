// ==========================================================================
// BomberGame Client — Bevy 0.15 + lightyear 0.19
// ==========================================================================
#![allow(dead_code)]

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use bevy::prelude::*;
use bevy::input::keyboard::KeyboardInput;
use bevy::sprite::Anchor;
use bevy::window::WindowResolution;
use rand::Rng;

use lightyear::prelude::client::*;
use lightyear::prelude::*;
use lightyear::client::input::InputSystemSet;

use bombergame_shared::{
    bomb::{explosion_tiles, Bomb, Explosion},
    components::*,
    config::*,
    map::GameMap,
    player::{Player, PlayerStats, TempEffects, SCORE_BRICK, SCORE_KILL, SCORE_TO_WIN, SCORE_WIN_ROUND},
    powerup::{Powerup, PowerupKind},
    protocol::*,
    zone::ShrinkingZone,
};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const SERVER_ADDR: &str = "127.0.0.1";
const SERVER_PORT: u16 = 25599;
const ANIM_FPS: f32 = 8.0;
const CAMERA_LERP_SPEED: f32 = 5.0;
const MOVEMENT_LERP_SPEED: f32 = 12.0;
const GAME_START_DELAY: f32 = 2.0;
const BR_CAMERA_SCALE: f32 = 1.2;
const CHUNK_RENDER_RADIUS: i32 = 18;

// ---------------------------------------------------------------------------
// Marker components
// ---------------------------------------------------------------------------

#[derive(Component)] struct MenuUi;
#[derive(Component)] struct GameOverUi;
#[derive(Component)] struct HudRoot;
#[derive(Component)] struct ScoreboardUi;
#[derive(Component)] struct MapTile;
#[derive(Component)] struct BombSprite;
#[derive(Component)] struct ExplosionSprite;
#[derive(Component)] struct PowerupSprite;
#[derive(Component)] struct LocalPlayerMarker;
#[derive(Component)] struct AiBot { id: PlayerId }
#[derive(Component)] struct BrTileOverlay;
#[derive(Component)] struct KillFeedEntry { timer: Timer }
#[derive(Component)] struct HudScoreText;
#[derive(Component)] struct HudAliveText;
#[derive(Component)] struct HudBombText;
#[derive(Component)] struct DeathPopup;
#[derive(Component)] struct TilePos { x: u16, y: u16 }
#[derive(Component)] struct NicknamePopup;
#[derive(Component)] struct NicknameInputText;
#[derive(Component)] struct NicknameLabel;

/// Knife attack cooldown component
#[derive(Component)]
struct KnifeAttack {
    cooldown: Timer,
}

impl Default for KnifeAttack {
    fn default() -> Self {
        Self {
            cooldown: Timer::from_seconds(0.5, TimerMode::Once),
        }
    }
}

/// Minimap root UI node
#[derive(Component)] struct MinimapRoot;
/// Individual minimap dot for a player
#[derive(Component)] struct MinimapDot;

/// Stores the local netcode client ID for game-over winner comparison.
#[derive(Resource)]
struct LocalClientId(u64);

/// Tracks bomb press across frames so FixedPreUpdate doesn't miss just_pressed
#[derive(Resource, Default)]
struct PendingBombPress(bool);

/// Tracks which tiles are currently spawned for chunked rendering
#[derive(Resource, Default)]
struct SpawnedTileSet(std::collections::HashSet<(u16, u16)>);

/// How many tiles around camera to render
const TILE_RENDER_RADIUS: i32 = 22;

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

#[derive(Resource)] struct MapResource(GameMap);
#[derive(Resource)] struct LocalPlayerId(PlayerId);
#[derive(Resource)] struct GameStartTimer(Timer);
#[derive(Resource)] struct SpawnPoints(Vec<GridPosition>);
#[derive(Resource)] struct SpriteAssets {
    tileset: Handle<Image>,
    tileset_layout: Handle<TextureAtlasLayout>,
    players: Handle<Image>,
    players_layout: Handle<TextureAtlasLayout>,
    bomb: Handle<Image>,
    bomb_layout: Handle<TextureAtlasLayout>,
    explosion: Handle<Image>,
    explosion_layout: Handle<TextureAtlasLayout>,
    powerups: Handle<Image>,
    powerups_layout: Handle<TextureAtlasLayout>,
}
#[derive(Resource)] struct SfxAssets {
    bomb_place: Handle<AudioSource>,
    explosion: Handle<AudioSource>,
    powerup: Handle<AudioSource>,
    death: Handle<AudioSource>,
    step: Handle<AudioSource>,
    win: Handle<AudioSource>,
    select: Handle<AudioSource>,
}
#[derive(Resource, Default)] struct BrHudState {
    alive_count: u32,
    total_count: u32,
    zone_phase: u8,
}

/// Stores the local player's chosen nickname.
#[derive(Resource)]
struct LocalNickname(String);

impl Default for LocalNickname {
    fn default() -> Self {
        let n: u32 = rand::thread_rng().gen_range(1000..9999);
        Self(format!("Player_{}", n))
    }
}

/// Tracks which multiplayer mode was selected before the nickname popup.
#[derive(Resource)]
struct PendingMultiplayerMode(GameMode);

// ---------------------------------------------------------------------------
// Movement state for smooth tile-to-tile lerp
// ---------------------------------------------------------------------------

#[derive(Component)]
struct MovementState {
    target: Vec2,
    moving: bool,
}

impl Default for MovementState {
    fn default() -> Self {
        Self { target: Vec2::ZERO, moving: false }
    }
}

// ---------------------------------------------------------------------------
// Animation
// ---------------------------------------------------------------------------

#[derive(Component)]
struct SpriteAnimation {
    first_frame: usize,
    frame_count: usize,
    timer: Timer,
}

// ===========================================================================
// main()
// ===========================================================================

fn main() {
    let asset_path = std::env::current_dir().unwrap().join("assets");

    let mut app = App::new();

    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "BomberGame".into(),
                    resolution: WindowResolution::new(1280.0, 960.0),
                    resizable: true,
                    ..default()
                }),
                ..default()
            })
            .set(AssetPlugin {
                file_path: asset_path.to_string_lossy().into_owned(),
                ..default()
            })
            .set(ImagePlugin::default_nearest()),
    );

    // States
    app.init_state::<GamePhase>();
    app.init_state::<GameMode>();

    // Lightyear client plugins (always present, connection is lazy)
    let server_addr = std::net::SocketAddr::new(
        std::net::IpAddr::V4(SERVER_ADDR.parse::<std::net::Ipv4Addr>().unwrap()),
        SERVER_PORT,
    );
    let client_id = rand::thread_rng().gen_range(1000u64..999_999);
    let auth = lightyear::prelude::client::Authentication::Manual {
        server_addr,
        client_id,
        private_key: [0u8; 32],
        protocol_id: 0,
    };
    let io = lightyear::prelude::client::IoConfig::from_transport(
        lightyear::prelude::client::ClientTransport::UdpSocket(
            std::net::SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED), 0)
        )
    );
    let net_config = lightyear::prelude::client::NetConfig::Netcode {
        auth,
        config: lightyear::prelude::client::NetcodeConfig::default(),
        io,
    };
    let client_config = lightyear::prelude::client::ClientConfig {
        shared: shared_config(),
        net: net_config,
        ..default()
    };
    app.add_plugins(lightyear::prelude::client::ClientPlugins::new(client_config));
    app.add_plugins(BomberProtocolPlugin);

    // Events
    app.add_event::<BombPlacedEvent>();
    app.add_event::<ExplosionEvent>();
    app.add_event::<PlayerDeathEvent>();
    app.add_event::<BrickDestroyedEvent>();
    app.insert_resource(PendingBombPress::default());
    app.insert_resource(LocalClientId(client_id));

    // Startup
    app.add_systems(Startup, setup_camera);
    app.add_systems(Startup, load_sprites);

    // Menu systems
    app.add_systems(OnEnter(GamePhase::Loading), setup_menu);
    app.add_systems(Update, (menu_input, nickname_popup_input).run_if(in_state(GamePhase::Loading)));

    // Game setup on entering Playing
    app.add_systems(OnEnter(GamePhase::Playing), setup_game);

    // Playing systems
    app.add_systems(
        Update,
        (
            player_input,
            ai_bot_system,
            bomb_tick_system,
            explosion_tick_system,
            powerup_pickup_system,
            player_death_system,
            round_over_check,
            movement_lerp_system,
            camera_follow_system,
            animate_sprites,
            update_hud,
            scoreboard_toggle,
            temp_effects_tick,
            update_big_player_visual,
            remote_bomb_detonate,
            death_popup_input,
            chunked_tile_renderer,
            update_player_sprite_direction,
            knife_attack_system,
            update_minimap,
        )
            .run_if(in_state(GamePhase::Playing)),
    );

    // Game over input runs EVERY FRAME (critical lifecycle fix)
    app.add_systems(Update, game_over_input);

    // UI lifecycle manager runs every frame
    app.add_systems(Update, ui_lifecycle_manager);

    // Multiplayer systems (only when connected)
    app.add_systems(
        Update,
        (
            receive_game_start_msg,
            receive_brick_destroy_msg,
            receive_explosion_msg,
            receive_game_over_msg,
            receive_powerup_spawn_msg,
            receive_powerup_pickup_msg,
            receive_zone_update_msg,
            receive_kill_feed_msg,
            receive_alive_count_msg,
            receive_bomb_placed_msg,
            handle_predicted_spawn,
            handle_interpolated_spawn,
            sync_net_transforms,
            mp_explosion_tick,
            mp_player_death_handler,
        )
            .run_if(
                in_state(GameMode::ClassicMultiplayer)
                    .or(in_state(GameMode::BattleRoyale)),
            ),
    );

    // Capture bomb press at render framerate (Update runs at 60fps, FixedPreUpdate at tick rate)
    app.add_systems(
        Update,
        capture_bomb_press.run_if(
            in_state(GameMode::ClassicMultiplayer)
                .or(in_state(GameMode::BattleRoyale)),
        ),
    );

    // Multiplayer input buffering in FixedPreUpdate
    app.add_systems(
        FixedPreUpdate,
        buffer_client_input
            .in_set(InputSystemSet::WriteClientInputs)
            .run_if(
                in_state(GameMode::ClassicMultiplayer)
                    .or(in_state(GameMode::BattleRoyale)),
            ),
    );

    // Pause toggle
    app.add_systems(Update, pause_toggle);

    app.run();
}

// ===========================================================================
// Camera
// ===========================================================================

fn setup_camera(mut commands: Commands) {
    let map_w = CLASSIC_MAP_WIDTH as f32 * TILE_SIZE;
    let map_h = CLASSIC_MAP_HEIGHT as f32 * TILE_SIZE;
    // Zoom in: show ~20 tiles wide in the viewport (player-centric view)
    let visible_tiles_wide = 20.0;
    let scale = (visible_tiles_wide * TILE_SIZE) / 1280.0;
    commands.spawn((
        Camera2d,
        Transform {
            translation: Vec3::new(map_w * 0.5, map_h * 0.5, 0.0),
            scale: Vec3::splat(scale),
            ..default()
        },
    ));
}

// ===========================================================================
// Sprite loading
// ===========================================================================

fn load_sprites(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let tileset = asset_server.load("sprites/tileset.png");
    let tileset_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(32, 32), 3, 1, None, None,
    ));

    let players = asset_server.load("sprites/players.png");
    let players_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(32, 32), 12, 4, None, None,
    ));

    let bomb = asset_server.load("sprites/bomb.png");
    let bomb_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(32, 32), 3, 1, None, None,
    ));

    let explosion = asset_server.load("sprites/explosion.png");
    let explosion_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(32, 32), 5, 1, None, None,
    ));

    let powerups = asset_server.load("sprites/powerups.png");
    let powerups_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(32, 32), PowerupKind::count() as u32, 1, None, None,
    ));

    commands.insert_resource(SpriteAssets {
        tileset, tileset_layout,
        players, players_layout,
        bomb, bomb_layout,
        explosion, explosion_layout,
        powerups, powerups_layout,
    });

    // Load 8-bit sound effects
    commands.insert_resource(SfxAssets {
        bomb_place: asset_server.load("audio/bomb_place.wav"),
        explosion: asset_server.load("audio/explosion.wav"),
        powerup: asset_server.load("audio/powerup.wav"),
        death: asset_server.load("audio/death.wav"),
        step: asset_server.load("audio/step.wav"),
        win: asset_server.load("audio/win.wav"),
        select: asset_server.load("audio/select.wav"),
    });
}

// ===========================================================================
// Menu
// ===========================================================================

fn setup_menu(mut commands: Commands) {
    commands.spawn((
        MenuUi,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(32.0),
            top: Val::Px(32.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(12.0),
            ..default()
        },
    )).with_children(|parent| {
        let style = TextFont {
            font_size: 28.0,
            ..default()
        };
        let small = TextFont {
            font_size: 20.0,
            ..default()
        };
        parent.spawn((Text::new("BOMBERMAN"), style.clone(), TextColor(Color::srgb(1.0, 0.85, 0.2))));
        parent.spawn((Text::new(""), small.clone()));
        parent.spawn((Text::new("[1] Single Player"), style.clone(), TextColor(Color::WHITE)));
        parent.spawn((Text::new("[2] Multiplayer"), style.clone(), TextColor(Color::WHITE)));
        parent.spawn((Text::new("[3] Battle Royale"), style.clone(), TextColor(Color::WHITE)));
        parent.spawn((Text::new(""), small.clone()));
        parent.spawn((Text::new("WASD - Move"), small.clone(), TextColor(Color::srgb(0.7, 0.7, 0.7))));
        parent.spawn((Text::new("SPACE - Place Bomb"), small.clone(), TextColor(Color::srgb(0.7, 0.7, 0.7))));
        parent.spawn((Text::new("K - Knife (backstab)"), small.clone(), TextColor(Color::srgb(0.7, 0.7, 0.7))));
        parent.spawn((Text::new("TAB - Scoreboard"), small.clone(), TextColor(Color::srgb(0.7, 0.7, 0.7))));
        parent.spawn((Text::new("ESC - Pause / Quit"), small.clone(), TextColor(Color::srgb(0.7, 0.7, 0.7))));
    });
}

fn menu_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut next_mode: ResMut<NextState<GameMode>>,
    sfx: Option<Res<SfxAssets>>,
    mut commands: Commands,
    existing_popup: Query<Entity, With<NicknamePopup>>,
) {
    // Don't process menu keys if nickname popup is open
    if !existing_popup.is_empty() {
        return;
    }

    let mut selected = false;
    if keys.just_pressed(KeyCode::Digit1) {
        next_mode.set(GameMode::SinglePlayer);
        next_phase.set(GamePhase::Playing);
        selected = true;
    } else if keys.just_pressed(KeyCode::Digit2) {
        // Show nickname popup instead of connecting directly
        commands.insert_resource(PendingMultiplayerMode(GameMode::ClassicMultiplayer));
        commands.init_resource::<LocalNickname>();
        spawn_nickname_popup(&mut commands);
        selected = true;
    } else if keys.just_pressed(KeyCode::Digit3) {
        commands.insert_resource(PendingMultiplayerMode(GameMode::BattleRoyale));
        commands.init_resource::<LocalNickname>();
        spawn_nickname_popup(&mut commands);
        selected = true;
    }
    if selected {
        if let Some(ref sfx) = sfx {
            commands.spawn(AudioPlayer::new(sfx.select.clone()));
        }
    }
}

// ===========================================================================
// Nickname popup
// ===========================================================================

fn spawn_nickname_popup(commands: &mut Commands) {
    commands.spawn((
        NicknamePopup,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(12.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
    )).with_children(|parent| {
        parent.spawn((
            Text::new("Enter Nickname:"),
            TextFont { font_size: 28.0, ..default() },
            TextColor(Color::srgb(1.0, 0.85, 0.2)),
        ));
        parent.spawn((
            NicknameInputText,
            Text::new(""),
            TextFont { font_size: 32.0, ..default() },
            TextColor(Color::WHITE),
        ));
        parent.spawn((
            Text::new("[Type to change]  [Enter] Confirm  [Esc] Cancel"),
            TextFont { font_size: 18.0, ..default() },
            TextColor(Color::srgb(0.6, 0.6, 0.6)),
        ));
    });
}

fn nickname_popup_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut kb_events: EventReader<KeyboardInput>,
    mut commands: Commands,
    popup: Query<Entity, With<NicknamePopup>>,
    mut input_text: Query<&mut Text, With<NicknameInputText>>,
    mut nickname: Option<ResMut<LocalNickname>>,
    pending_mode: Option<Res<PendingMultiplayerMode>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut next_mode: ResMut<NextState<GameMode>>,
) {
    if popup.is_empty() {
        return;
    }
    let Some(ref mut nickname) = nickname else { return };

    // Handle character input via KeyboardInput events
    for ev in kb_events.read() {
        if ev.state != bevy::input::ButtonState::Pressed {
            continue;
        }
        if let bevy::input::keyboard::Key::Character(ref ch) = ev.logical_key {
            for c in ch.chars() {
                if (c.is_alphanumeric() || c == '_' || c == '-') && nickname.0.len() < 16 {
                    nickname.0.push(c);
                }
            }
        }
    }

    // Backspace
    if keys.just_pressed(KeyCode::Backspace) {
        nickname.0.pop();
    }

    // Sync display text with current nickname
    if let Ok(mut text) = input_text.get_single_mut() {
        **text = format!("> {}_", nickname.0);
    }

    // Enter: confirm and connect
    if keys.just_pressed(KeyCode::Enter) {
        if nickname.0.is_empty() {
            nickname.0 = format!("Player_{}", rand::thread_rng().gen_range(1000u32..9999));
        }
        let mode = pending_mode.map(|m| m.0).unwrap_or(GameMode::ClassicMultiplayer);
        next_mode.set(mode);
        next_phase.set(GamePhase::Playing);
        // Despawn popup
        for e in &popup { commands.entity(e).despawn_recursive(); }
        commands.remove_resource::<PendingMultiplayerMode>();
    }

    // Escape: cancel back to menu
    if keys.just_pressed(KeyCode::Escape) {
        for e in &popup { commands.entity(e).despawn_recursive(); }
        commands.remove_resource::<PendingMultiplayerMode>();
        commands.remove_resource::<LocalNickname>();
    }
}

// ===========================================================================
// UI Lifecycle Manager — despawns UI that doesn't belong to current state
// ===========================================================================

fn ui_lifecycle_manager(
    mut commands: Commands,
    phase: Res<State<GamePhase>>,
    menu_ui: Query<Entity, With<MenuUi>>,
    go_ui: Query<Entity, With<GameOverUi>>,
    scoreboard_ui: Query<Entity, With<ScoreboardUi>>,
    death_popup: Query<Entity, With<DeathPopup>>,
    nickname_popup: Query<Entity, With<NicknamePopup>>,
) {
    let p = *phase.get();
    if p != GamePhase::Loading {
        for e in menu_ui.iter() { commands.entity(e).despawn_recursive(); }
        for e in nickname_popup.iter() { commands.entity(e).despawn_recursive(); }
    }
    if p != GamePhase::GameOver {
        for e in go_ui.iter() { commands.entity(e).despawn_recursive(); }
    }
    if p != GamePhase::Playing {
        for e in scoreboard_ui.iter() { commands.entity(e).despawn_recursive(); }
        for e in death_popup.iter() { commands.entity(e).despawn_recursive(); }
    }
}

// ===========================================================================
// Setup game (SinglePlayer or Multiplayer)
// ===========================================================================

fn setup_game(
    mut commands: Commands,
    mode: Res<State<GameMode>>,
    sprites: Option<Res<SpriteAssets>>,
    // Force-despawn ALL old entities
    old_menu: Query<Entity, With<MenuUi>>,
    old_go: Query<Entity, With<GameOverUi>>,
    old_players: Query<Entity, With<Player>>,
    old_tiles: Query<Entity, With<MapTile>>,
    old_bombs: Query<Entity, With<BombSprite>>,
    old_explosions: Query<Entity, With<ExplosionSprite>>,
    old_powerups: Query<Entity, With<PowerupSprite>>,
    old_hud: Query<Entity, With<HudRoot>>,
    old_scoreboard: Query<Entity, With<ScoreboardUi>>,
    old_bots: Query<Entity, With<AiBot>>,
    old_misc: Query<Entity, Or<(With<BrTileOverlay>, With<KillFeedEntry>, With<DeathPopup>, With<MinimapRoot>, With<MinimapDot>)>>,
) {
    // Despawn everything from previous game
    for e in old_menu.iter()
        .chain(old_go.iter())
        .chain(old_players.iter())
        .chain(old_tiles.iter())
        .chain(old_bombs.iter())
        .chain(old_explosions.iter())
        .chain(old_powerups.iter())
        .chain(old_hud.iter())
        .chain(old_scoreboard.iter())
        .chain(old_bots.iter())
        .chain(old_misc.iter())
    {
        commands.entity(e).despawn_recursive();
    }

    commands.remove_resource::<MapResource>();
    commands.remove_resource::<LocalPlayerId>();
    commands.remove_resource::<GameStartTimer>();
    commands.remove_resource::<SpawnPoints>();
    commands.remove_resource::<SpawnedTileSet>();
    commands.remove_resource::<BrHudState>();
    commands.remove_resource::<ShrinkingZone>();

    let current_mode = *mode.get();

    match current_mode {
        GameMode::SinglePlayer => {
            setup_singleplayer(&mut commands, sprites.as_deref());
        }
        GameMode::ClassicMultiplayer => {
            setup_multiplayer(&mut commands, false);
        }
        GameMode::BattleRoyale => {
            setup_multiplayer(&mut commands, true);
            commands.insert_resource(BrHudState::default());
            commands.insert_resource(ShrinkingZone::default());
        }
        GameMode::Menu => {}
    }
}

// ===========================================================================
// SinglePlayer setup
// ===========================================================================

fn setup_singleplayer(commands: &mut Commands, sprites: Option<&SpriteAssets>) {
    let mut map = GameMap::generate_classic();
    let spawns = map.spawn_positions(4);
    for sp in &spawns {
        map.clear_spawn_area(sp);
    }

    let sprites = match sprites {
        Some(s) => s,
        None => return,
    };

    // Don't spawn tiles here — chunked_tile_renderer will handle it each frame
    // Insert resource to track spawned tiles
    commands.insert_resource(SpawnedTileSet::default());

    // Spawn players (index 0 = human, 1-3 = AI)
    for (i, sp) in spawns.iter().enumerate() {
        let pid = PlayerId(i as u32);
        let world_pos = sp.to_world();
        let color_row = i; // row in spritesheet
        let sprite_index = color_row * 12 + 1; // facing down, middle frame

        let player_entity = commands.spawn((
            Player { id: pid, direction: Direction::Down, alive: true },
            PlayerStats::default(),
            TempEffects::default(),
            KnifeAttack::default(),
            GridPosition::new(sp.x, sp.y),
            Velocity::default(),
            Health::default(),
            MovementState { target: world_pos, moving: false },
            Sprite {
                image: sprites.players.clone(),
                texture_atlas: Some(TextureAtlas {
                    layout: sprites.players_layout.clone(),
                    index: sprite_index,
                }),
                anchor: Anchor::BottomLeft,
                ..default()
            },
            Transform::from_translation(world_pos.extend(10.0)),
            SpriteAnimation {
                first_frame: sprite_index,
                frame_count: 3,
                timer: Timer::from_seconds(1.0 / ANIM_FPS, TimerMode::Repeating),
            },
        )).id();

        if i == 0 {
            commands.entity(player_entity).insert(LocalPlayerMarker);
            commands.insert_resource(LocalPlayerId(pid));
        } else {
            commands.entity(player_entity).insert(AiBot { id: pid });
        }
    }

    commands.insert_resource(MapResource(map));
    commands.insert_resource(SpawnPoints(spawns));
    commands.insert_resource(GameStartTimer(Timer::from_seconds(GAME_START_DELAY, TimerMode::Once)));

    // Spawn HUD
    spawn_hud(commands);

    // Spawn minimap
    spawn_minimap(commands);
}

fn spawn_hud(commands: &mut Commands) {
    commands.spawn((
        HudRoot,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(8.0),
            bottom: Val::Px(8.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            ..default()
        },
    )).with_children(|parent| {
        parent.spawn((
            HudBombText,
            Text::new("Bomb x1"),
            TextFont { font_size: 20.0, ..default() },
            TextColor(Color::srgb(1.0, 0.8, 0.2)),
        ));
        parent.spawn((
            HudScoreText,
            Text::new("Score: 0"),
            TextFont { font_size: 20.0, ..default() },
            TextColor(Color::WHITE),
        ));
    });
}

// ===========================================================================
// Multiplayer setup (Classic + BR)
// ===========================================================================

fn setup_multiplayer(commands: &mut Commands, is_br: bool) {
    // Just connect using the config already registered in main()
    commands.connect_client();

    if is_br {
        commands.insert_resource(BrHudState::default());
    }

    spawn_hud(commands);
    spawn_minimap(commands);
}// ===========================================================================
// Player input (SinglePlayer)
// ===========================================================================

fn player_input(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<State<GameMode>>,
    sfx: Option<Res<SfxAssets>>,
    mut players: Query<(
        &mut Player,
        &mut PlayerStats,
        &GridPosition,
        &mut MovementState,
    ), With<LocalPlayerMarker>>,
    map: Option<Res<MapResource>>,
    bombs_q: Query<(&GridPosition, &Bomb), With<BombSprite>>,
    mut commands: Commands,
    sprites: Option<Res<SpriteAssets>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }
    let map = match map {
        Some(m) => m,
        None => return,
    };

    let Ok((mut player, mut stats, gp, mut mv)) = players.get_single_mut() else {
        return;
    };

    if !player.alive || mv.moving {
        return;
    }

    // Remote bomb detonation: press E or R to detonate all owned bombs
    if stats.remote_bomb && (keys.just_pressed(KeyCode::KeyE) || keys.just_pressed(KeyCode::KeyR)) {
        // We can't mutate bombs_q here since it's an immutable borrow,
        // so we collect entity IDs and handle detonation via commands.
        // Actually we need a mutable query for this — handled in a dedicated system below.
    }

    let mut dx: i32 = 0;
    let mut dy: i32 = 0;

    if keys.pressed(KeyCode::KeyW) { dy = 1; }
    else if keys.pressed(KeyCode::KeyS) { dy = -1; }
    else if keys.pressed(KeyCode::KeyA) { dx = -1; }
    else if keys.pressed(KeyCode::KeyD) { dx = 1; }

    if dx != 0 || dy != 0 {
        let nx = (gp.x as i32 + dx) as u16;
        let ny = (gp.y as i32 + dy) as u16;

        if dx > 0 { player.direction = Direction::Right; }
        else if dx < 0 { player.direction = Direction::Left; }
        else if dy > 0 { player.direction = Direction::Up; }
        else if dy < 0 { player.direction = Direction::Down; }

        // Check bomb collision: non-ghost players can't walk through bombs
        let bomb_at_target = bombs_q.iter().any(|(bp, _)| bp.x == nx && bp.y == ny);
        if map.0.is_walkable(nx, ny) && !(bomb_at_target && !stats.is_ghost) {
            mv.target = Vec2::new(nx as f32 * TILE_SIZE, ny as f32 * TILE_SIZE);
            mv.moving = true;
        }
    }

    if keys.just_pressed(KeyCode::Space) && stats.can_place_bomb() {
        // Prevent bomb stacking: don't place if a bomb already exists at this tile
        let bomb_at_player = bombs_q.iter().any(|(bp, _)| bp.x == gp.x && bp.y == gp.y);
        if bomb_at_player {
            return;
        }
        let sprites = match sprites.as_deref() {
            Some(s) => s,
            None => return,
        };
        stats.bombs_placed += 1;
        if let Some(ref sfx) = sfx {
            commands.spawn(AudioPlayer::new(sfx.bomb_place.clone()));
        }
        let range = stats.bomb_range;
        let remote = stats.remote_bomb;
        commands.spawn((
            BombSprite,
            Bomb::new(player.id, range, remote),
            GridPosition::new(gp.x, gp.y),
            Sprite {
                image: sprites.bomb.clone(),
                texture_atlas: Some(TextureAtlas {
                    layout: sprites.bomb_layout.clone(),
                    index: 0,
                }),
                anchor: Anchor::BottomLeft,
                ..default()
            },
            Transform::from_translation(gp.to_world().extend(5.0)),
            SpriteAnimation {
                first_frame: 0,
                frame_count: 3,
                timer: Timer::from_seconds(1.0 / ANIM_FPS, TimerMode::Repeating),
            },
        ));
    }
}

// ===========================================================================
// AI Bot system (SinglePlayer)
// ===========================================================================

fn ai_bot_system(
    _time: Res<Time>,
    mode: Res<State<GameMode>>,
    map: Option<Res<MapResource>>,
    mut bots: Query<(
        &mut Player,
        &mut PlayerStats,
        &mut GridPosition,
        &mut MovementState,
        &mut Transform,
        &AiBot,
    )>,
    all_players: Query<(&GridPosition, &Player), (Without<AiBot>, Without<BombSprite>)>,
    bombs_q: Query<(&GridPosition, &Bomb), (With<BombSprite>, Without<AiBot>, Without<Player>)>,
    mut commands: Commands,
    sprites: Option<Res<SpriteAssets>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }
    let map = match map {
        Some(m) => m,
        None => return,
    };

    let mut rng = rand::thread_rng();

    for (mut player, mut stats, gp, mut mv, _tf, _bot) in &mut bots {
        if !player.alive || mv.moving {
            continue;
        }

        // Only act ~30% of frames to slow bots down
        if rng.gen::<f32>() > 0.15 {
            continue;
        }

        let my_x = gp.x;
        let my_y = gp.y;

        // Check danger from bombs
        let mut in_danger = false;
        for (bomb_gp, _) in &bombs_q {
            let dist = (bomb_gp.x as i32 - my_x as i32).unsigned_abs()
                + (bomb_gp.y as i32 - my_y as i32).unsigned_abs();
            if dist <= 3 {
                in_danger = true;
                break;
            }
        }

        let dirs: [(i32, i32); 4] = [(0, 1), (0, -1), (1, 0), (-1, 0)];

        if in_danger {
            // Try to flee
            let mut safe_dirs = Vec::new();
            for (ddx, ddy) in &dirs {
                let nx = my_x as i32 + ddx;
                let ny = my_y as i32 + ddy;
                if nx > 0 && ny > 0 {
                    let (ux, uy) = (nx as u16, ny as u16);
                    let bomb_there = bombs_q.iter().any(|(bp, _)| bp.x == ux && bp.y == uy);
                    if map.0.is_walkable(ux, uy) && !bomb_there {
                        safe_dirs.push((*ddx, *ddy));
                    }
                }
            }
            if !safe_dirs.is_empty() {
                let (ddx, ddy) = safe_dirs[rng.gen_range(0..safe_dirs.len())];
                let nx = (my_x as i32 + ddx) as u16;
                let ny = (my_y as i32 + ddy) as u16;
                mv.target = Vec2::new(nx as f32 * TILE_SIZE, ny as f32 * TILE_SIZE);
                mv.moving = true;
                update_bot_direction(&mut player, ddx, ddy);
            }
            continue;
        }

        // Check if near enemy -> place bomb
        let mut near_enemy = false;
        for (other_gp, other_p) in &all_players {
            if other_p.id == player.id || !other_p.alive { continue; }
            let dist = (other_gp.x as i32 - my_x as i32).unsigned_abs()
                + (other_gp.y as i32 - my_y as i32).unsigned_abs();
            if dist <= 3 { near_enemy = true; break; }
        }

        if near_enemy && stats.can_place_bomb() && rng.gen_bool(0.3) {
            // Prevent bomb stacking
            let bomb_at_bot = bombs_q.iter().any(|(bp, _)| bp.x == my_x && bp.y == my_y);
            if !bomb_at_bot {
            if let Some(sprites) = sprites.as_deref() {
                stats.bombs_placed += 1;
                let range = stats.bomb_range;
                let remote = stats.remote_bomb;
                commands.spawn((
                    BombSprite,
                    Bomb::new(player.id, range, remote),
                    GridPosition::new(my_x, my_y),
                    Sprite {
                        image: sprites.bomb.clone(),
                        texture_atlas: Some(TextureAtlas {
                            layout: sprites.bomb_layout.clone(),
                            index: 0,
                        }),
                        anchor: Anchor::BottomLeft,
                        ..default()
                    },
                    Transform::from_translation(
                        Vec2::new(my_x as f32 * TILE_SIZE, my_y as f32 * TILE_SIZE).extend(5.0),
                    ),
                    SpriteAnimation {
                        first_frame: 0,
                        frame_count: 3,
                        timer: Timer::from_seconds(1.0 / ANIM_FPS, TimerMode::Repeating),
                    },
                ));
            }
            } // end bomb_at_bot check
            continue;
        }

        // Random movement
        let mut walkable = Vec::new();
        for (ddx, ddy) in &dirs {
            let nx = my_x as i32 + ddx;
            let ny = my_y as i32 + ddy;
            if nx > 0 && ny > 0 {
                let (ux, uy) = (nx as u16, ny as u16);
                let bomb_there = bombs_q.iter().any(|(bp, _)| bp.x == ux && bp.y == uy);
                if map.0.is_walkable(ux, uy) && !bomb_there {
                    walkable.push((*ddx, *ddy));
                }
            }
        }
        if !walkable.is_empty() {
            let (ddx, ddy) = walkable[rng.gen_range(0..walkable.len())];
            let nx = (my_x as i32 + ddx) as u16;
            let ny = (my_y as i32 + ddy) as u16;
            mv.target = Vec2::new(nx as f32 * TILE_SIZE, ny as f32 * TILE_SIZE);
            mv.moving = true;
            update_bot_direction(&mut player, ddx, ddy);
        }
    }
}

fn update_bot_direction(player: &mut Player, dx: i32, dy: i32) {
    if dx > 0 { player.direction = Direction::Right; }
    else if dx < 0 { player.direction = Direction::Left; }
    else if dy > 0 { player.direction = Direction::Up; }
    else if dy < 0 { player.direction = Direction::Down; }
}

// ===========================================================================
// Bomb tick (SinglePlayer)
// ===========================================================================

fn bomb_tick_system(
    time: Res<Time>,
    mode: Res<State<GameMode>>,
    mut commands: Commands,
    mut map: Option<ResMut<MapResource>>,
    mut bombs: Query<(Entity, &mut Bomb, &GridPosition), With<BombSprite>>,
    mut player_stats: Query<(&Player, &mut PlayerStats)>,
    mut tile_sprites: Query<(&TilePos, &mut Sprite), With<MapTile>>,
    sprites: Option<Res<SpriteAssets>>,
    sfx: Option<Res<SfxAssets>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }
    let map = match map.as_mut() {
        Some(m) => m,
        None => return,
    };

    let sprites = match sprites.as_deref() {
        Some(s) => s,
        None => return,
    };

    let mut to_explode: Vec<(Entity, PlayerId, GridPosition, u8, bool)> = Vec::new();

    for (entity, mut bomb, gp) in &mut bombs {
        bomb.timer.tick(time.delta());
        if bomb.timer.finished() {
            // Look up owner's blast_pierce
            let pierce = player_stats.iter().find(|(p, _)| p.id == bomb.owner)
                .map(|(_, s)| s.blast_pierce).unwrap_or(false);
            to_explode.push((entity, bomb.owner, *gp, bomb.range, pierce));
        }
    }

    for (entity, owner, origin, range, pierce) in to_explode {
        // Return bomb to owner
        for (p, mut stats) in &mut player_stats {
            if p.id == owner {
                stats.bombs_placed = stats.bombs_placed.saturating_sub(1);
                break;
            }
        }

        commands.entity(entity).despawn_recursive();

        // Play explosion sound
        if let Some(ref sfx) = sfx {
            commands.spawn(AudioPlayer::new(sfx.explosion.clone()));
        }

        let tiles = explosion_tiles(origin, range, pierce, |x, y| {
            if map.0.is_wall(x, y) { Some(true) }
            else if map.0.is_brick(x, y) { Some(false) }
            else { None }
        });

        let mut rng = rand::thread_rng();

        for tile in tiles {
            // Destroy brick
            if map.0.is_brick(tile.x, tile.y) {
                map.0.set(tile.x, tile.y, TileKind::Empty);

                // Award score to bomb owner
                for (p, mut stats) in &mut player_stats {
                    if p.id == owner {
                        stats.score += SCORE_BRICK;
                        break;
                    }
                }

                // Update tile sprite: change brick to empty ground
                for (tp, mut sprite) in &mut tile_sprites {
                    if tp.x == tile.x && tp.y == tile.y {
                        if let Some(ref mut atlas) = sprite.texture_atlas {
                            atlas.index = 0; // empty ground
                        }
                        break;
                    }
                }

                // Maybe spawn powerup
                if rng.gen::<f32>() < POWERUP_DROP_CHANCE {
                    let kind = PowerupKind::random(rng.gen::<f32>());
                    commands.spawn((
                        PowerupSprite,
                        Powerup { kind },
                        GridPosition::new(tile.x, tile.y),
                        Sprite {
                            image: sprites.powerups.clone(),
                            texture_atlas: Some(TextureAtlas {
                                layout: sprites.powerups_layout.clone(),
                                index: kind.index(),
                            }),
                            anchor: Anchor::BottomLeft,
                            ..default()
                        },
                        Transform::from_translation(tile.to_world().extend(3.0)),
                    ));
                }
            }

            // Spawn explosion visual
            commands.spawn((
                ExplosionSprite,
                Explosion::new(owner),
                GridPosition::new(tile.x, tile.y),
                Sprite {
                    image: sprites.explosion.clone(),
                    texture_atlas: Some(TextureAtlas {
                        layout: sprites.explosion_layout.clone(),
                        index: 0,
                    }),
                    anchor: Anchor::BottomLeft,
                    ..default()
                },
                Transform::from_translation(tile.to_world().extend(8.0)),
                SpriteAnimation {
                    first_frame: 0,
                    frame_count: 5,
                    timer: Timer::from_seconds(1.0 / (ANIM_FPS * 2.0), TimerMode::Repeating),
                },
            ));
        }
    }
}

// ===========================================================================
// Explosion tick (cleanup)
// ===========================================================================

fn explosion_tick_system(
    time: Res<Time>,
    mut commands: Commands,
    mut explosions: Query<(Entity, &mut Explosion), With<ExplosionSprite>>,
) {
    for (entity, mut exp) in &mut explosions {
        exp.timer.tick(time.delta());
        if exp.timer.finished() {
            commands.entity(entity).despawn_recursive();
        }
    }
}

// ===========================================================================
// Powerup pickup (SinglePlayer)
// ===========================================================================

fn powerup_pickup_system(
    mode: Res<State<GameMode>>,
    mut commands: Commands,
    mut players: Query<(&GridPosition, &Player, &mut PlayerStats, &mut TempEffects)>,
    powerups: Query<(Entity, &GridPosition, &Powerup), With<PowerupSprite>>,
    sfx: Option<Res<SfxAssets>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }

    for (pgp, player, mut stats, mut effects) in &mut players {
        if !player.alive { continue; }
        for (pu_entity, pu_gp, pu) in &powerups {
            if pgp.x == pu_gp.x && pgp.y == pu_gp.y {
                stats.apply_powerup_with_effects(pu.kind, &mut effects);
                commands.entity(pu_entity).despawn_recursive();
                if let Some(ref sfx) = sfx {
                    commands.spawn(AudioPlayer::new(sfx.powerup.clone()));
                }
            }
        }
    }
}

// ===========================================================================
// Player death (SinglePlayer)
// ===========================================================================

fn player_death_system(
    mode: Res<State<GameMode>>,
    local_id: Option<Res<LocalPlayerId>>,
    mut players: Query<(&GridPosition, &MovementState, &Transform, &mut Player, &mut Health, &mut PlayerStats)>,
    explosions: Query<(&GridPosition, &Explosion), With<ExplosionSprite>>,
    existing_popup: Query<Entity, With<DeathPopup>>,
    mut commands: Commands,
    sfx: Option<Res<SfxAssets>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }

    for (pgp, mv, tf, mut player, mut hp, mut stats) in &mut players {
        if !player.alive { continue; }

        // Check collision using both grid position AND actual pixel position
        let actual_gp = GridPosition::from_world(Vec2::new(
            tf.translation.x + TILE_SIZE * 0.5,
            tf.translation.y + TILE_SIZE * 0.5,
        ));
        let target_gp = GridPosition::from_world(Vec2::new(
            mv.target.x + TILE_SIZE * 0.5,
            mv.target.y + TILE_SIZE * 0.5,
        ));

        for (egp, _exp) in &explosions {
            let hit = (pgp.x == egp.x && pgp.y == egp.y)
                || (actual_gp.x == egp.x && actual_gp.y == egp.y)
                || (target_gp.x == egp.x && target_gp.y == egp.y);
            if hit {
                if stats.has_shield {
                    stats.has_shield = false;
                    continue;
                }
                if stats.extra_life {
                    stats.extra_life = false;
                    continue;
                }
                hp.current = hp.current.saturating_sub(1);
                if hp.current == 0 {
                    player.alive = false;
                    if let Some(ref sfx) = sfx {
                        commands.spawn(AudioPlayer::new(sfx.death.clone()));
                    }

                    // Show death popup for local player
                    let is_local = local_id.as_ref().map_or(false, |lid| lid.0 == player.id);
                    if is_local && existing_popup.is_empty() {
                        commands.spawn((
                            DeathPopup,
                            Node {
                                position_type: PositionType::Absolute,
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(12.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
                        )).with_children(|parent| {
                            parent.spawn((
                                Text::new("YOU DIED"),
                                TextFont { font_size: 48.0, ..default() },
                                TextColor(Color::srgb(1.0, 0.2, 0.2)),
                            ));
                            parent.spawn((
                                Text::new(format!("Score: {}", stats.score)),
                                TextFont { font_size: 24.0, ..default() },
                                TextColor(Color::srgb(1.0, 0.8, 0.3)),
                            ));
                            parent.spawn((
                                Text::new("[R] Respawn    [Q] Quit to Menu"),
                                TextFont { font_size: 20.0, ..default() },
                                TextColor(Color::srgb(0.8, 0.8, 0.8)),
                            ));
                        });
                    }
                }
                break;
            }
        }
    }
}

/// Handle death popup input: R to respawn, Q to quit
fn death_popup_input(
    keys: Res<ButtonInput<KeyCode>>,
    popup: Query<Entity, With<DeathPopup>>,
    mut commands: Commands,
    mut players: Query<(&mut Player, &mut Health, &mut PlayerStats, &mut GridPosition, &mut Transform, &mut MovementState)>,
    local_id: Option<Res<LocalPlayerId>>,
    spawn_points: Option<Res<SpawnPoints>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut next_mode: ResMut<NextState<GameMode>>,
) {
    if popup.is_empty() { return; }

    if keys.just_pressed(KeyCode::KeyR) {
        // Respawn: revive local player at spawn point
        if let Some(ref lid) = local_id {
            if let Some(ref spawns) = spawn_points {
                for (mut player, mut hp, mut stats, mut gp, mut tf, mut mv) in &mut players {
                    if player.id == lid.0 {
                        player.alive = true;
                        hp.current = DEFAULT_HEALTH;
                        stats.bombs_placed = 0;
                        stats.is_ghost = false;
                        stats.has_shield = false;
                        stats.blast_pierce = false;
                        // Respawn at original position
                        let idx = player.id.0 as usize;
                        if idx < spawns.0.len() {
                            let sp = spawns.0[idx];
                            gp.x = sp.x;
                            gp.y = sp.y;
                            let world = sp.to_world();
                            tf.translation.x = world.x;
                            tf.translation.y = world.y;
                            mv.target = world;
                            mv.moving = false;
                        }
                        break;
                    }
                }
            }
        }
        // Remove popup
        for e in &popup { commands.entity(e).despawn_recursive(); }
    }

    if keys.just_pressed(KeyCode::KeyQ) {
        // Quit to menu
        for e in &popup { commands.entity(e).despawn_recursive(); }
        next_mode.set(GameMode::Menu);
        next_phase.set(GamePhase::Loading);
    }
}

// ===========================================================================
// Round over check (SinglePlayer)
// ===========================================================================

fn round_over_check(
    mode: Res<State<GameMode>>,
    time: Res<Time>,
    mut timer: Option<ResMut<GameStartTimer>>,
    mut players: Query<(&mut Player, &mut PlayerStats, &mut Health, &mut GridPosition, &mut MovementState, &mut Transform)>,
    mut map: Option<ResMut<MapResource>>,
    spawns: Option<Res<SpawnPoints>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut commands: Commands,
    // For tile refresh
    mut tile_sprites: Query<(&TilePos, &mut Sprite), With<MapTile>>,
    old_bombs: Query<Entity, With<BombSprite>>,
    old_explosions: Query<Entity, With<ExplosionSprite>>,
    old_powerups: Query<Entity, With<PowerupSprite>>,
    sprites: Option<Res<SpriteAssets>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }

    // Wait for game start delay
    if let Some(ref mut t) = timer {
        t.0.tick(time.delta());
        if !t.0.finished() {
            return;
        }
    }

    let alive_count = players.iter().filter(|(p, _, _, _, _, _)| p.alive).count();

    // Check if anyone hit SCORE_TO_WIN
    let mut winner: Option<PlayerId> = None;
    for (player, stats, _, _, _, _) in &players {
        if stats.score >= SCORE_TO_WIN {
            winner = Some(player.id);
            break;
        }
    }

    if let Some(_winner_id) = winner {
        // Match over!
        enter_game_over(&mut commands, &players, &mut next_phase);
        return;
    }

    if alive_count <= 1 {
        // Award round bonus to survivor
        for (player, mut stats, _, _, _, _) in &mut players {
            if player.alive {
                stats.score += SCORE_WIN_ROUND;
            }
        }

        // Check again if someone won the match
        for (player, stats, _, _, _, _) in &players {
            if stats.score >= SCORE_TO_WIN {
                winner = Some(player.id);
                break;
            }
        }

        if winner.is_some() {
            enter_game_over(&mut commands, &players, &mut next_phase);
            return;
        }

        // Reset round: new map, respawn all, keep scores
        reset_round(
            &mut commands,
            &mut players,
            &mut map,
            &spawns,
            &mut tile_sprites,
            &old_bombs,
            &old_explosions,
            &old_powerups,
            sprites.as_deref(),
        );
    }
}

// ===========================================================================
// Reset round (SinglePlayer)
// ===========================================================================

fn reset_round(
    commands: &mut Commands,
    players: &mut Query<(&mut Player, &mut PlayerStats, &mut Health, &mut GridPosition, &mut MovementState, &mut Transform)>,
    map: &mut Option<ResMut<MapResource>>,
    _spawns: &Option<Res<SpawnPoints>>,
    tile_sprites: &mut Query<(&TilePos, &mut Sprite), With<MapTile>>,
    old_bombs: &Query<Entity, With<BombSprite>>,
    old_explosions: &Query<Entity, With<ExplosionSprite>>,
    old_powerups: &Query<Entity, With<PowerupSprite>>,
    sprites: Option<&SpriteAssets>,
) {
    if sprites.is_none() { return; }

    // Despawn bombs, explosions, powerups (NOT tiles — we'll update them in place)
    for e in old_bombs.iter()
        .chain(old_explosions.iter())
        .chain(old_powerups.iter())
    {
        commands.entity(e).despawn_recursive();
    }

    // Generate new map
    let mut new_map = GameMap::generate_classic();
    let new_spawns = new_map.spawn_positions(4);
    for sp in &new_spawns {
        new_map.clear_spawn_area(sp);
    }

    // Update MapResource directly (not deferred) so chunked_tile_renderer sees new data immediately
    if let Some(ref mut map_res) = map {
        map_res.0 = new_map;
    }

    // Update existing tile sprites to match new map data
    for (tp, mut sprite) in tile_sprites.iter_mut() {
        if let Some(ref map_res) = map {
            let new_tile = map_res.0.get(tp.x, tp.y);
            let new_idx = match new_tile {
                TileKind::Empty => 0,
                TileKind::Wall => 1,
                TileKind::Brick => 2,
            };
            if let Some(ref mut atlas) = sprite.texture_atlas {
                atlas.index = new_idx;
            }
        }
    }

    // Clear SpawnedTileSet so chunked_tile_renderer rebuilds any tiles that were
    // despawned (out of camera range). Tiles still in range were updated above.
    // We need to re-insert the set with current tile positions so the renderer
    // doesn't double-spawn tiles that are already updated.
    let mut new_set = std::collections::HashSet::new();
    for (tp, _) in tile_sprites.iter() {
        new_set.insert((tp.x, tp.y));
    }
    commands.insert_resource(SpawnedTileSet(new_set));

    // Respawn all players at spawn positions, keep scores
    let mut idx = 0;
    for (mut player, mut stats, mut hp, mut gp, mut mv, mut tf) in players.iter_mut() {
        let sp = if idx < new_spawns.len() {
            new_spawns[idx]
        } else {
            GridPosition::new(1, 1)
        };
        player.alive = true;
        player.direction = Direction::Down;
        hp.current = DEFAULT_HEALTH;
        hp.max = DEFAULT_HEALTH;
        // Reset powerup effects but keep score
        let score = stats.score;
        *stats = PlayerStats::default();
        stats.score = score;
        gp.x = sp.x;
        gp.y = sp.y;
        let world_pos = sp.to_world();
        mv.target = world_pos;
        mv.moving = false;
        tf.translation = world_pos.extend(10.0);
        idx += 1;
    }

    commands.insert_resource(SpawnPoints(new_spawns));
    commands.insert_resource(GameStartTimer(Timer::from_seconds(GAME_START_DELAY, TimerMode::Once)));
}

// ===========================================================================
// Enter game over
// ===========================================================================

fn enter_game_over(
    commands: &mut Commands,
    players: &Query<(&mut Player, &mut PlayerStats, &mut Health, &mut GridPosition, &mut MovementState, &mut Transform)>,
    next_phase: &mut ResMut<NextState<GamePhase>>,
) {
    // Collect scores
    let mut scores: Vec<(PlayerId, u32, bool)> = Vec::new();
    for (player, stats, _, _, _, _) in players.iter() {
        scores.push((player.id, stats.score, player.alive));
    }
    scores.sort_by(|a, b| b.1.cmp(&a.1));

    // Find local player score (player 0)
    let local_score = scores.iter().find(|s| s.0 == PlayerId(0)).map(|s| s.1).unwrap_or(0);
    let is_winner = local_score >= SCORE_TO_WIN;

    spawn_game_over_ui(commands, &scores, is_winner);
    next_phase.set(GamePhase::GameOver);
}

fn spawn_game_over_ui(
    commands: &mut Commands,
    scores: &[(PlayerId, u32, bool)],
    is_winner: bool,
) {
    let title = if is_winner { "YOU WIN!" } else { "MATCH OVER" };
    let title_color = if is_winner {
        Color::srgb(0.2, 0.9, 0.2)
    } else {
        Color::srgb(0.95, 0.65, 0.1)
    };

    commands.spawn((
        GameOverUi,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(12.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.75)),
    )).with_children(|parent| {
        parent.spawn((
            Text::new(title),
            TextFont { font_size: 48.0, ..default() },
            TextColor(title_color),
        ));

        for (pid, score, alive) in scores {
            let status = if *alive { "" } else { " [DEAD]" };
            let line = format!("Player {} — {} pts{}", pid.0, score, status);
            parent.spawn((
                Text::new(line),
                TextFont { font_size: 24.0, ..default() },
                TextColor(Color::WHITE),
            ));
        }

        parent.spawn((
            Text::new("Press ENTER or SPACE to return to Menu"),
            TextFont { font_size: 20.0, ..default() },
            TextColor(Color::srgb(0.7, 0.7, 0.7)),
        ));
    });
}

// ===========================================================================
// Game over input — runs EVERY FRAME (critical lifecycle fix)
// ===========================================================================

fn game_over_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut next_mode: ResMut<NextState<GameMode>>,
    mode: Res<State<GameMode>>,
    mut commands: Commands,
    go_ui: Query<Entity, With<GameOverUi>>,
    hud_ui: Query<Entity, With<HudRoot>>,
    players: Query<Entity, With<Player>>,
    tiles: Query<Entity, With<MapTile>>,
    bombs: Query<Entity, With<BombSprite>>,
    explosions: Query<Entity, With<ExplosionSprite>>,
    powerups: Query<Entity, With<PowerupSprite>>,
    minimap: Query<Entity, Or<(With<MinimapRoot>, With<MinimapDot>)>>,
    kill_feed: Query<Entity, With<KillFeedEntry>>,
    death_popup: Query<Entity, With<DeathPopup>>,
) {
    // Only respond if GameOver UI actually exists on screen
    if go_ui.is_empty() {
        return;
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space)
        || keys.just_pressed(KeyCode::Escape)
    {
        for e in go_ui.iter()
            .chain(hud_ui.iter())
            .chain(players.iter())
            .chain(tiles.iter())
            .chain(bombs.iter())
            .chain(explosions.iter())
            .chain(powerups.iter())
            .chain(minimap.iter())
            .chain(kill_feed.iter())
            .chain(death_popup.iter())
        {
            commands.entity(e).despawn_recursive();
        }
        commands.remove_resource::<MapResource>();
        commands.remove_resource::<LocalPlayerId>();
        commands.remove_resource::<GameStartTimer>();
        commands.remove_resource::<SpawnPoints>();
        commands.remove_resource::<SpawnedTileSet>();
        commands.remove_resource::<BrHudState>();
        commands.remove_resource::<ShrinkingZone>();

        if *mode.get() == GameMode::ClassicMultiplayer || *mode.get() == GameMode::BattleRoyale {
            commands.disconnect_client();
        }
        next_mode.set(GameMode::Menu);
        next_phase.set(GamePhase::Loading);
    }
}

// ===========================================================================
// Movement lerp
// ===========================================================================

fn movement_lerp_system(
    time: Res<Time>,
    mut query: Query<(&mut Transform, &mut GridPosition, &mut MovementState, &Player)>,
) {
    let dt = time.delta_secs();
    let move_speed = TILE_SIZE * 6.0; // 6 tiles per second
    for (mut tf, mut gp, mut mv, player) in &mut query {
        if !player.alive { continue; }
        if !mv.moving { continue; }

        let current = tf.translation.truncate();
        let target = mv.target;
        let diff = target - current;
        let dist = diff.length();

        if dist < 1.0 {
            // Snap to target
            tf.translation.x = target.x;
            tf.translation.y = target.y;
            gp.x = (target.x / TILE_SIZE).floor() as u16;
            gp.y = (target.y / TILE_SIZE).floor() as u16;
            mv.moving = false;
        } else {
            // Linear movement toward target
            let step = diff.normalize() * move_speed * dt;
            if step.length() >= dist {
                tf.translation.x = target.x;
                tf.translation.y = target.y;
                gp.x = (target.x / TILE_SIZE).floor() as u16;
                gp.y = (target.y / TILE_SIZE).floor() as u16;
                mv.moving = false;
            } else {
                tf.translation.x += step.x;
                tf.translation.y += step.y;
            }
        }
    }
}

// ===========================================================================
// Chunked tile renderer — only spawn tiles near camera
// ===========================================================================

fn chunked_tile_renderer(
    mut commands: Commands,
    camera: Query<&Transform, With<Camera2d>>,
    map: Option<Res<MapResource>>,
    sprites: Option<Res<SpriteAssets>>,
    mut spawned: Option<ResMut<SpawnedTileSet>>,
    existing_tiles: Query<(Entity, &TilePos), With<MapTile>>,
) {
    let Ok(cam_tf) = camera.get_single() else { return };
    let Some(map) = map else { return };
    let Some(sprites) = sprites else { return };
    let Some(ref mut spawned) = spawned else { return };

    let cam_x = (cam_tf.translation.x / TILE_SIZE).floor() as i32;
    let cam_y = (cam_tf.translation.y / TILE_SIZE).floor() as i32;

    let min_x = (cam_x - TILE_RENDER_RADIUS).max(0) as u16;
    let max_x = ((cam_x + TILE_RENDER_RADIUS) as u16).min(map.0.width - 1);
    let min_y = (cam_y - TILE_RENDER_RADIUS).max(0) as u16;
    let max_y = ((cam_y + TILE_RENDER_RADIUS) as u16).min(map.0.height - 1);

    // Despawn tiles outside range
    for (entity, tp) in &existing_tiles {
        if tp.x < min_x || tp.x > max_x || tp.y < min_y || tp.y > max_y {
            spawned.0.remove(&(tp.x, tp.y));
            commands.entity(entity).despawn();
        }
    }

    // Spawn tiles inside range that don't exist yet
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            if spawned.0.contains(&(x, y)) {
                continue;
            }
            let tile = map.0.get(x, y);
            let idx = match tile {
                TileKind::Empty => 0,
                TileKind::Wall => 1,
                TileKind::Brick => 2,
            };
            let world_pos = Vec2::new(x as f32 * TILE_SIZE, y as f32 * TILE_SIZE);
            commands.spawn((
                MapTile,
                TilePos { x, y },
                Sprite {
                    image: sprites.tileset.clone(),
                    texture_atlas: Some(TextureAtlas {
                        layout: sprites.tileset_layout.clone(),
                        index: idx,
                    }),
                    anchor: Anchor::BottomLeft,
                    ..default()
                },
                Transform::from_translation(world_pos.extend(0.0)),
            ));
            spawned.0.insert((x, y));
        }
    }
}

// ===========================================================================
// Camera follow
// ===========================================================================

fn camera_follow_system(
    time: Res<Time>,
    mode: Res<State<GameMode>>,
    local_player: Query<&Transform, (With<LocalPlayerMarker>, Without<Camera2d>)>,
    predicted_players: Query<(&Transform, &NetPlayerId), (With<Predicted>, Without<Camera2d>)>,
    mut camera: Query<&mut Transform, With<Camera2d>>,
) {
    let Ok(mut cam_tf) = camera.get_single_mut() else { return };
    let dt = time.delta_secs();

    let target = match *mode.get() {
        GameMode::SinglePlayer => {
            if let Ok(ptf) = local_player.get_single() {
                ptf.translation.truncate()
            } else {
                return;
            }
        }
        _ => {
            // In multiplayer, follow predicted entity
            // We don't have a local client ID easily, so follow first predicted
            if let Some((ptf, _)) = predicted_players.iter().next() {
                ptf.translation.truncate()
            } else {
                return;
            }
        }
    };

    let current = cam_tf.translation.truncate();
    let new_pos = current.lerp(target, CAMERA_LERP_SPEED * dt);

    // Clamp camera to map boundaries so we never see outside the map
    let cam_scale = cam_tf.scale.x;
    let half_view_w = 1280.0 * cam_scale * 0.5;
    let half_view_h = 960.0 * cam_scale * 0.5;
    let map_w = CLASSIC_MAP_WIDTH as f32 * TILE_SIZE;
    let map_h = CLASSIC_MAP_HEIGHT as f32 * TILE_SIZE;

    let min_x = half_view_w;
    let max_x = (map_w - half_view_w).max(min_x);
    let min_y = half_view_h;
    let max_y = (map_h - half_view_h).max(min_y);

    cam_tf.translation.x = new_pos.x.clamp(min_x, max_x);
    cam_tf.translation.y = new_pos.y.clamp(min_y, max_y);
}

// ===========================================================================
// Sprite animation
// ===========================================================================

fn animate_sprites(
    time: Res<Time>,
    mut query: Query<(&mut SpriteAnimation, &mut Sprite)>,
) {
    for (mut anim, mut sprite) in &mut query {
        anim.timer.tick(time.delta());
        if anim.timer.just_finished() {
            if let Some(ref mut atlas) = sprite.texture_atlas {
                let current_offset = atlas.index - anim.first_frame;
                let next_offset = (current_offset + 1) % anim.frame_count;
                atlas.index = anim.first_frame + next_offset;
            }
        }
    }
}

// ===========================================================================
// Update player sprite direction
// ===========================================================================

fn player_sprite_index(color_idx: usize, direction: &Direction, frame: usize) -> usize {
    let dir_offset = match direction {
        Direction::Down => 0,
        Direction::Left => 3,
        Direction::Right => 6,
        Direction::Up => 9,
    };
    color_idx * 12 + dir_offset + (frame % 3)
}

/// Update player sprite direction — changes first_frame based on facing direction
fn update_player_sprite_direction(
    mut players: Query<(&Player, &mut SpriteAnimation, &mut Sprite)>,
) {
    for (player, mut anim, mut sprite) in &mut players {
        let color_idx = player.id.0 as usize % 4;
        let dir_offset = match player.direction {
            Direction::Down => 0,
            Direction::Up => 3,
            Direction::Left => 6,
            Direction::Right => 9,
        };
        let new_first = color_idx * 12 + dir_offset;
        if anim.first_frame != new_first {
            anim.first_frame = new_first;
            // Also update current sprite index
            if let Some(ref mut atlas) = sprite.texture_atlas {
                let current_offset = (atlas.index.saturating_sub(anim.first_frame)) % anim.frame_count;
                atlas.index = new_first + current_offset;
            }
        }
    }
}

// ===========================================================================
// HUD update
// ===========================================================================

fn update_hud(
    mode: Res<State<GameMode>>,
    local_id: Option<Res<LocalPlayerId>>,
    players: Query<(&Player, &PlayerStats, &GridPosition)>,
    predicted_stats: Query<(&NetBombRange, &NetBombCount, &NetPlayerSpeed, &NetPosition), With<Predicted>>,
    mut hud_text: Query<&mut Text, (With<HudScoreText>, Without<HudBombText>)>,
    mut bomb_text: Query<&mut Text, (With<HudBombText>, Without<HudScoreText>)>,
) {
    let Ok(mut text) = hud_text.get_single_mut() else { return };
    let Ok(mut btext) = bomb_text.get_single_mut() else { return };

    match *mode.get() {
        GameMode::SinglePlayer => {
            if let Some(ref lid) = local_id {
                for (player, stats, gp) in &players {
                    if player.id == lid.0 {
                        **text = format!("Score: {} / {}  Pos:({},{})", stats.score, SCORE_TO_WIN, gp.x, gp.y);
                        let available = stats.bomb_count - stats.bombs_placed;
                        **btext = format!("Bomb x{}  Range:{}  Spd:{:.0}", available, stats.bomb_range, stats.speed);
                        return;
                    }
                }
            }
        }
        GameMode::ClassicMultiplayer | GameMode::BattleRoyale => {
            for (net_range, net_count, net_speed, net_pos) in &predicted_stats {
                let gx = (net_pos.0.x / TILE_SIZE).floor() as i32;
                let gy = (net_pos.0.y / TILE_SIZE).floor() as i32;
                **text = format!("Pos:({},{})  Multiplayer", gx, gy);
                **btext = format!("Bomb x{} | Range:{} | Speed:{:.0}", net_count.0, net_range.0, net_speed.0);
                return;
            }
            **text = "Multiplayer".to_string();
            **btext = String::new();
        }
        _ => {
            **text = String::new();
            **btext = String::new();
        }
    }
}

// ===========================================================================
// Scoreboard toggle (Tab)
// ===========================================================================

fn scoreboard_toggle(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    existing: Query<Entity, With<ScoreboardUi>>,
    players: Query<(&Player, &PlayerStats)>,
) {
    if keys.just_pressed(KeyCode::Tab) {
        if existing.is_empty() {
            // Show scoreboard
            let mut scores: Vec<(PlayerId, u32, bool)> = Vec::new();
            for (player, stats) in &players {
                scores.push((player.id, stats.score, player.alive));
            }
            scores.sort_by(|a, b| b.1.cmp(&a.1));

            commands.spawn((
                ScoreboardUi,
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(16.0),
                    top: Val::Px(16.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    padding: UiRect::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
            )).with_children(|parent| {
                parent.spawn((
                    Text::new("SCOREBOARD"),
                    TextFont { font_size: 22.0, ..default() },
                    TextColor(Color::srgb(1.0, 0.85, 0.2)),
                ));
                for (pid, score, alive) in &scores {
                    let status = if *alive { "" } else { " [DEAD]" };
                    let line = format!("P{}: {} pts{}", pid.0, score, status);
                    parent.spawn((
                        Text::new(line),
                        TextFont { font_size: 18.0, ..default() },
                        TextColor(Color::WHITE),
                    ));
                }
            });
        } else {
            // Hide scoreboard
            for e in existing.iter() {
                commands.entity(e).despawn_recursive();
            }
        }
    }

    // Also hide on Tab release
    if keys.just_released(KeyCode::Tab) {
        for e in existing.iter() {
            commands.entity(e).despawn_recursive();
        }
    }
}

// ===========================================================================
// Pause toggle
// ===========================================================================

fn pause_toggle(
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<GamePhase>>,
    mode: Res<State<GameMode>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
) {
    if !keys.just_pressed(KeyCode::Escape) { return; }

    match *phase.get() {
        GamePhase::Playing => {
            if *mode.get() == GameMode::SinglePlayer {
                next_phase.set(GamePhase::Paused);
            }
        }
        GamePhase::Paused => {
            next_phase.set(GamePhase::Playing);
        }
        _ => {}
    }
}

// ===========================================================================
// Multiplayer: buffer client input
// ===========================================================================

/// Runs at render framerate to capture Space press (bomb) so FixedPreUpdate doesn't miss it
fn capture_bomb_press(
    keys: Res<ButtonInput<KeyCode>>,
    mut pending: ResMut<PendingBombPress>,
) {
    if keys.just_pressed(KeyCode::Space) {
        pending.0 = true;
    }
}

fn buffer_client_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut pending_bomb: ResMut<PendingBombPress>,
    mut input_q: Query<&mut lightyear::inputs::native::ActionState<PlayerInput>, With<Predicted>>,
) {
    let bomb = pending_bomb.0;
    if bomb {
        pending_bomb.0 = false; // consume
    }

    let up = keys.pressed(KeyCode::KeyW);
    let down = keys.pressed(KeyCode::KeyS);
    let left = keys.pressed(KeyCode::KeyA);
    let right = keys.pressed(KeyCode::KeyD);

    for mut action_state in &mut input_q {
        if bomb {
            action_state.value = Some(PlayerInput::PlaceBomb);
        } else if up || down || left || right {
            action_state.value = Some(PlayerInput::Move(MoveDirection {
                up, down, left, right,
            }));
        } else {
            action_state.value = Some(PlayerInput::None);
        }
    }
}

// ===========================================================================
// Multiplayer: receive messages
// ===========================================================================

fn receive_game_start_msg(
    mut events: EventReader<ReceiveMessage<GameStartMsg>>,
    mut commands: Commands,
    // Despawn stale entities from any previous game to ensure clean slate
    old_tiles: Query<Entity, With<MapTile>>,
    old_bombs: Query<Entity, With<BombSprite>>,
    old_explosions: Query<Entity, With<ExplosionSprite>>,
    old_powerups: Query<Entity, With<PowerupSprite>>,
) {
    for event in events.read() {
        let msg = &event.message;
        info!("Received GameStartMsg: seed={}, {}x{}, mode={:?}",
            msg.map_seed, msg.map_width, msg.map_height, msg.game_mode);

        // Clean up any stale visual entities from a previous game
        for e in old_tiles.iter()
            .chain(old_bombs.iter())
            .chain(old_explosions.iter())
            .chain(old_powerups.iter())
        {
            commands.entity(e).despawn_recursive();
        }

        let mut map = if msg.map_width == CLASSIC_MAP_WIDTH {
            GameMap::generate_classic_with_seed(msg.map_seed)
        } else {
            GameMap::generate_massive(msg.map_seed)
        };

        // Use the SAME seed for spawn positions so client matches server exactly
        let spawns = map.spawn_positions_with_seed(msg.player_count as usize, msg.map_seed.wrapping_add(1));
        for sp in &spawns {
            map.clear_spawn_area(sp);
        }

        // Don't spawn tiles here — chunked_tile_renderer handles it each frame.
        // Just insert the map resource and a fresh SpawnedTileSet so the renderer
        // picks up the new map data on the next frame.
        commands.insert_resource(SpawnedTileSet::default());
        commands.insert_resource(MapResource(map));
        commands.insert_resource(SpawnPoints(spawns));
    }
}

fn receive_brick_destroy_msg(
    mut events: EventReader<ReceiveMessage<BrickDestroyMsg>>,
    mut map: Option<ResMut<MapResource>>,
    mut tiles: Query<(&TilePos, &mut Sprite), With<MapTile>>,
) {
    for event in events.read() {
        let msg = &event.message;
        // Update the map resource so future tile spawns (via chunked_tile_renderer)
        // read the correct data when tiles re-enter camera range.
        if let Some(ref mut map) = map {
            map.0.set(msg.x, msg.y, TileKind::Empty);
        }
        // Update existing tile sprite if it's currently rendered
        for (tp, mut sprite) in &mut tiles {
            if tp.x == msg.x && tp.y == msg.y {
                if let Some(ref mut atlas) = sprite.texture_atlas {
                    atlas.index = 0; // Empty tile
                }
            }
        }
    }
}

fn receive_explosion_msg(
    mut events: EventReader<ReceiveMessage<ExplosionMsg>>,
    mut commands: Commands,
    sprites: Option<Res<SpriteAssets>>,
    sfx: Option<Res<SfxAssets>>,
    bomb_sprites: Query<(Entity, &GridPosition), With<BombSprite>>,
) {
    let mut played_sound = false;
    let mut despawned_bombs = std::collections::HashSet::new();
    for event in events.read() {
        let msg = &event.message;

        // Despawn any bomb sprite at this grid position (track to avoid double-despawn)
        for (bomb_entity, bomb_gp) in &bomb_sprites {
            if bomb_gp.x == msg.x && bomb_gp.y == msg.y && !despawned_bombs.contains(&bomb_entity) {
                if let Some(ec) = commands.get_entity(bomb_entity) {
                    ec.despawn_recursive();
                    despawned_bombs.insert(bomb_entity);
                }
            }
        }

        // Play explosion sound once per batch
        if !played_sound {
            if let Some(ref sfx) = sfx {
                commands.spawn(AudioPlayer::new(sfx.explosion.clone()));
            }
            played_sound = true;
        }

        if let Some(ref sprites) = sprites {
            let pos = GridPosition::new(msg.x, msg.y);
            commands.spawn((
                ExplosionSprite,
                Explosion::new(PlayerId(0)), // server doesn't tell us owner in msg
                GridPosition::new(msg.x, msg.y),
                Sprite {
                    image: sprites.explosion.clone(),
                    texture_atlas: Some(TextureAtlas {
                        layout: sprites.explosion_layout.clone(),
                        index: 0,
                    }),
                    anchor: Anchor::BottomLeft,
                    ..default()
                },
                Transform::from_translation(pos.to_world().extend(8.0)),
                SpriteAnimation {
                    first_frame: 0,
                    frame_count: 5,
                    timer: Timer::from_seconds(1.0 / (ANIM_FPS * 2.0), TimerMode::Repeating),
                },
            ));
        }
    }
}

/// Tick and despawn explosion sprites in multiplayer mode.
fn mp_explosion_tick(
    time: Res<Time>,
    mut commands: Commands,
    mut explosions: Query<(Entity, &mut Explosion), With<ExplosionSprite>>,
) {
    for (entity, mut exp) in &mut explosions {
        exp.timer.tick(time.delta());
        if exp.timer.finished() {
            commands.entity(entity).despawn_recursive();
        }
    }
}

fn receive_game_over_msg(
    mut events: EventReader<ReceiveMessage<GameOverMsg>>,
    mut commands: Commands,
    mut next_phase: ResMut<NextState<GamePhase>>,
    go_ui: Query<Entity, With<GameOverUi>>,
    local_cid: Option<Res<LocalClientId>>,
) {
    for event in events.read() {
        // Prevent duplicate UI
        if !go_ui.is_empty() { continue; }

        let msg = &event.message;
        let is_winner = match local_cid.as_ref() {
            Some(cid) => msg.winner_id.map_or(false, |wid| wid == ClientId::Netcode(cid.0)),
            None => false,
        };

        commands.spawn((
            GameOverUi,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.75)),
        )).with_children(|parent| {
            let (title, color) = if msg.winner_id.is_none() {
                ("GAME OVER - Draw", Color::srgb(0.95, 0.65, 0.1))
            } else if is_winner {
                ("YOU WIN!", Color::srgb(0.2, 0.9, 0.2))
            } else {
                ("YOU LOSE", Color::srgb(0.95, 0.2, 0.2))
            };
            parent.spawn((
                Text::new(title),
                TextFont { font_size: 48.0, ..default() },
                TextColor(color),
            ));
            parent.spawn((
                Text::new("Press ENTER or SPACE to return to Menu"),
                TextFont { font_size: 20.0, ..default() },
                TextColor(Color::srgb(0.7, 0.7, 0.7)),
            ));
        });

        next_phase.set(GamePhase::GameOver);
    }
}

fn receive_powerup_spawn_msg(
    mut events: EventReader<ReceiveMessage<PowerupSpawnMsg>>,
    mut commands: Commands,
    sprites: Option<Res<SpriteAssets>>,
) {
    for event in events.read() {
        let msg = &event.message;
        if let Some(ref sprites) = sprites {
            let pos = GridPosition::new(msg.x, msg.y);
            commands.spawn((
                PowerupSprite,
                Powerup { kind: msg.kind },
                GridPosition::new(msg.x, msg.y),
                Sprite {
                    image: sprites.powerups.clone(),
                    texture_atlas: Some(TextureAtlas {
                        layout: sprites.powerups_layout.clone(),
                        index: msg.kind.index(),
                    }),
                    anchor: Anchor::BottomLeft,
                    ..default()
                },
                Transform::from_translation(pos.to_world().extend(3.0)),
            ));
        }
    }
}

fn receive_powerup_pickup_msg(
    mut events: EventReader<ReceiveMessage<PowerupPickupMsg>>,
    mut commands: Commands,
    powerups: Query<(Entity, &GridPosition), With<PowerupSprite>>,
    sfx: Option<Res<SfxAssets>>,
) {
    for event in events.read() {
        let msg = &event.message;
        for (entity, gp) in &powerups {
            if gp.x == msg.x && gp.y == msg.y {
                commands.entity(entity).despawn_recursive();
                if let Some(ref sfx) = sfx {
                    commands.spawn(AudioPlayer::new(sfx.powerup.clone()));
                }
            }
        }
    }
}

fn receive_zone_update_msg(
    mut events: EventReader<ReceiveMessage<ZoneUpdateMsg>>,
    mut zone: Option<ResMut<ShrinkingZone>>,
) {
    for event in events.read() {
        let msg = &event.message;
        if let Some(ref mut zone) = zone {
            zone.center_x = msg.center_x;
            zone.center_y = msg.center_y;
            zone.current_radius = msg.current_radius;
            zone.phase = msg.phase;
        }
    }
}

fn receive_kill_feed_msg(
    mut events: EventReader<ReceiveMessage<KillFeedMsg>>,
    mut commands: Commands,
) {
    for event in events.read() {
        let msg = &event.message;
        let text = if let Some(killer) = msg.killer_id {
            format!("Player {:?} killed Player {:?}", killer, msg.victim_id)
        } else {
            format!("Player {:?} died to zone", msg.victim_id)
        };

        commands.spawn((
            KillFeedEntry { timer: Timer::from_seconds(5.0, TimerMode::Once) },
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(16.0),
                bottom: Val::Px(40.0),
                ..default()
            },
        )).with_children(|parent| {
            parent.spawn((
                Text::new(text),
                TextFont { font_size: 16.0, ..default() },
                TextColor(Color::srgb(1.0, 0.4, 0.4)),
            ));
        });
    }
}

fn receive_alive_count_msg(
    mut events: EventReader<ReceiveMessage<AliveCountMsg>>,
    mut br_hud: Option<ResMut<BrHudState>>,
) {
    for event in events.read() {
        let msg = &event.message;
        if let Some(ref mut hud) = br_hud {
            hud.alive_count = msg.alive;
            hud.total_count = msg.total;
        }
    }
}

// ===========================================================================
// Multiplayer: handle predicted/interpolated entity spawns
// ===========================================================================

fn handle_predicted_spawn(
    mut commands: Commands,
    sprites: Option<Res<SpriteAssets>>,
    nickname: Option<Res<LocalNickname>>,
    new_predicted: Query<
        (Entity, &NetPosition, &NetPlayerColor, &NetPlayerId),
        (Added<Predicted>, Without<Sprite>),
    >,
) {
    let sprites = match sprites.as_deref() {
        Some(s) => s,
        None => return,
    };

    for (entity, net_pos, _net_color, net_pid) in &new_predicted {
        let color_row = (net_pid.0.to_bits() as usize) % 4;
        let sprite_idx = color_row * 12 + 1;

        // Add InputMarker so lightyear knows to buffer/send inputs for this entity
        commands.entity(entity).insert((
            lightyear::inputs::native::InputMarker::<PlayerInput>::default(),
            Sprite {
                image: sprites.players.clone(),
                texture_atlas: Some(TextureAtlas {
                    layout: sprites.players_layout.clone(),
                    index: sprite_idx,
                }),
                anchor: Anchor::BottomLeft,
                ..default()
            },
            Transform::from_translation(net_pos.0.extend(10.0)),
            SpriteAnimation {
                first_frame: sprite_idx,
                frame_count: 3,
                timer: Timer::from_seconds(1.0 / ANIM_FPS, TimerMode::Repeating),
            },
        ));

        // Spawn floating nickname label above the player
        let nick = nickname.as_ref().map(|n| n.0.clone()).unwrap_or_else(|| "Player".to_string());
        commands.entity(entity).with_children(|parent| {
            parent.spawn((
                NicknameLabel,
                Text2d::new(nick),
                TextFont { font_size: 14.0, ..default() },
                TextColor(Color::WHITE),
                Transform::from_translation(Vec3::new(16.0, 36.0, 20.0)),
                Anchor::Center,
            ));
        });
    }
}

fn handle_interpolated_spawn(
    mut commands: Commands,
    sprites: Option<Res<SpriteAssets>>,
    new_interpolated: Query<
        (Entity, &NetPosition, &NetPlayerColor, &NetPlayerId),
        (Added<Interpolated>, Without<Sprite>),
    >,
) {
    let sprites = match sprites.as_deref() {
        Some(s) => s,
        None => return,
    };

    for (entity, net_pos, _net_color, net_pid) in &new_interpolated {
        // With the server-side SyncTarget fix, the owning client only receives
        // Predicted entities and other clients only receive Interpolated entities.
        // No duplicate detection needed.

        let color_row = (net_pid.0.to_bits() as usize) % 4;
        let sprite_idx = color_row * 12 + 1;

        commands.entity(entity).insert((
            Sprite {
                image: sprites.players.clone(),
                texture_atlas: Some(TextureAtlas {
                    layout: sprites.players_layout.clone(),
                    index: sprite_idx,
                }),
                anchor: Anchor::BottomLeft,
                ..default()
            },
            Transform::from_translation(net_pos.0.extend(10.0)),
            SpriteAnimation {
                first_frame: sprite_idx,
                frame_count: 3,
                timer: Timer::from_seconds(1.0 / ANIM_FPS, TimerMode::Repeating),
            },
        ));

        // Show other player's ID as nickname
        let other_nick = format!("Player_{}", net_pid.0.to_bits() % 10000);
        commands.entity(entity).with_children(|parent| {
            parent.spawn((
                NicknameLabel,
                Text2d::new(other_nick),
                TextFont { font_size: 14.0, ..default() },
                TextColor(Color::srgb(0.8, 0.8, 1.0)),
                Transform::from_translation(Vec3::new(16.0, 36.0, 20.0)),
                Anchor::Center,
            ));
        });
    }
}

// ===========================================================================
// Multiplayer: sync transforms from NetPosition
// ===========================================================================

fn sync_net_transforms(
    time: Res<Time>,
    mut predicted: Query<(&NetPosition, &mut Transform), (With<Predicted>, Without<Interpolated>)>,
    mut interpolated: Query<(&NetPosition, &mut Transform), (With<Interpolated>, Without<Predicted>)>,
) {
    // Server-authoritative: just apply positions directly.
    // The server already does AABB collision in process_inputs, so NetPosition
    // will never be inside a wall. No client-side prediction or collision needed.
    for (net_pos, mut tf) in &mut predicted {
        tf.translation.x = net_pos.0.x;
        tf.translation.y = net_pos.0.y;
    }
    // Interpolated (other players): smooth lerp
    let dt = time.delta_secs();
    for (net_pos, mut tf) in &mut interpolated {
        let dx = net_pos.0.x - tf.translation.x;
        let dy = net_pos.0.y - tf.translation.y;
        if dx.abs() < 1.0 && dy.abs() < 1.0 {
            tf.translation.x = net_pos.0.x;
            tf.translation.y = net_pos.0.y;
        } else {
            tf.translation.x += dx * (20.0 * dt).min(1.0);
            tf.translation.y += dy * (20.0 * dt).min(1.0);
        }
    }
}

// ===========================================================================
// Multiplayer: handle player death (NetPlayerAlive → false)
// ===========================================================================

/// Detects when the local predicted player dies in multiplayer and shows death UI.
/// Also grays out dead interpolated (remote) players.
fn mp_player_death_handler(
    mut commands: Commands,
    mode: Res<State<GameMode>>,
    sfx: Option<Res<SfxAssets>>,
    mut predicted_alive: Query<(&NetPlayerAlive, &mut Sprite), (With<Predicted>, Changed<NetPlayerAlive>)>,
    mut interpolated_alive: Query<(&NetPlayerAlive, &mut Sprite), (With<Interpolated>, Without<Predicted>, Changed<NetPlayerAlive>)>,
    existing_popup: Query<Entity, With<DeathPopup>>,
) {
    if *mode.get() != GameMode::ClassicMultiplayer && *mode.get() != GameMode::BattleRoyale {
        return;
    }

    // Handle local player death
    for (alive, mut sprite) in &mut predicted_alive {
        if !alive.0 {
            // Gray out the player sprite
            sprite.color = Color::srgba(0.4, 0.4, 0.4, 0.6);

            // Play death sound
            if let Some(ref sfx) = sfx {
                commands.spawn(AudioPlayer::new(sfx.death.clone()));
            }

            // Show death popup if not already showing
            if existing_popup.is_empty() {
                commands.spawn((
                    DeathPopup,
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
                )).with_children(|parent| {
                    parent.spawn((
                        Text::new("YOU DIED"),
                        TextFont { font_size: 48.0, ..default() },
                        TextColor(Color::srgb(1.0, 0.2, 0.2)),
                    ));
                    parent.spawn((
                        Text::new("Waiting for round to end..."),
                        TextFont { font_size: 20.0, ..default() },
                        TextColor(Color::srgb(0.8, 0.8, 0.8)),
                    ));
                });
            }
        }
    }

    // Gray out dead remote players
    for (alive, mut sprite) in &mut interpolated_alive {
        if !alive.0 {
            sprite.color = Color::srgba(0.4, 0.4, 0.4, 0.6);
        }
    }
}

// ===========================================================================
// TempEffects tick (SinglePlayer)
// ===========================================================================

fn temp_effects_tick(
    time: Res<Time>,
    map: Option<Res<MapResource>>,
    mut query: Query<(&mut PlayerStats, &mut TempEffects, &mut GridPosition, &mut Transform, &mut MovementState)>,
) {
    let dt = time.delta_secs();
    for (mut stats, mut effects, mut gp, mut tf, mut mv) in &mut query {
        let was_ghost = stats.is_ghost;
        stats.tick_temp_effects(&mut effects, dt);

        // If ghost just expired, check if stuck in wall using AABB (not just grid pos)
        if was_ghost && !stats.is_ghost {
            if let Some(ref map) = map {
                let px = tf.translation.x;
                let py = tf.translation.y;
                let margin = 8.0;
                let corners = [
                    (px + margin, py + margin),
                    (px + TILE_SIZE - margin, py + margin),
                    (px + margin, py + TILE_SIZE - margin),
                    (px + TILE_SIZE - margin, py + TILE_SIZE - margin),
                ];
                let stuck = corners.iter().any(|&(cx, cy)| {
                    let tx = (cx / TILE_SIZE).floor() as u16;
                    let ty = (cy / TILE_SIZE).floor() as u16;
                    !map.0.is_walkable(tx, ty)
                });

                if stuck {
                    // Snap to center of current grid tile first
                    let center_x = gp.x as f32 * TILE_SIZE + TILE_SIZE * 0.5;
                    let center_y = gp.y as f32 * TILE_SIZE + TILE_SIZE * 0.5;

                    // If grid tile itself is unwalkable, spiral search
                    if !map.0.is_walkable(gp.x, gp.y) {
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
                                        if ux < map.0.width && uy < map.0.height && map.0.is_walkable(ux, uy) {
                                            gp.x = ux;
                                            gp.y = uy;
                                            let world = Vec2::new(ux as f32 * TILE_SIZE, uy as f32 * TILE_SIZE);
                                            tf.translation.x = world.x;
                                            tf.translation.y = world.y;
                                            mv.target = world;
                                            mv.moving = false;
                                            break 'search;
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        // Grid tile is walkable but hitbox overlaps wall — snap to tile center
                        tf.translation.x = gp.x as f32 * TILE_SIZE;
                        tf.translation.y = gp.y as f32 * TILE_SIZE;
                        mv.target = Vec2::new(tf.translation.x, tf.translation.y);
                        mv.moving = false;
                    }
                }
            }
        }
    }
}

// ===========================================================================
// BigPlayer visual effect
// ===========================================================================

fn update_big_player_visual(
    mut query: Query<(&TempEffects, &mut Transform), With<Player>>,
) {
    for (effects, mut tf) in &mut query {
        if effects.big_player_timer.is_some() {
            tf.scale = Vec3::splat(1.5);
        } else {
            // Only reset if it was scaled up
            if tf.scale.x > 1.0 {
                tf.scale = Vec3::splat(1.0);
            }
        }
    }
}

// ===========================================================================
// Remote bomb detonation (SinglePlayer)
// ===========================================================================

fn remote_bomb_detonate(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<State<GameMode>>,
    players: Query<(&Player, &PlayerStats), With<LocalPlayerMarker>>,
    mut bombs: Query<(&mut Bomb, &GridPosition), With<BombSprite>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }
    let Ok((player, stats)) = players.get_single() else { return };
    if !player.alive || !stats.remote_bomb {
        return;
    }
    if keys.just_pressed(KeyCode::KeyE) || keys.just_pressed(KeyCode::KeyR) {
        for (mut bomb, _) in &mut bombs {
            if bomb.owner == player.id && bomb.remote {
                // Set timer to finished for instant detonation
                let remaining = bomb.timer.remaining();
                bomb.timer.tick(remaining);
            }
        }
    }
}

// ===========================================================================
// Knife attack system (SinglePlayer backstab)
// ===========================================================================

fn knife_attack_system(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<State<GameMode>>,
    mut commands: Commands,
    sfx: Option<Res<SfxAssets>>,
    mut attacker_q: Query<
        (&Player, &GridPosition, &mut KnifeAttack, &mut PlayerStats),
        With<LocalPlayerMarker>,
    >,
    mut targets: Query<
        (&mut Player, &GridPosition, &mut Health),
        (Without<LocalPlayerMarker>, Without<BombSprite>),
    >,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }
    let Ok((attacker, a_gp, mut knife, mut a_stats)) = attacker_q.get_single_mut() else {
        return;
    };
    if !attacker.alive {
        return;
    }

    // Tick cooldown
    knife.cooldown.tick(time.delta());

    if !keys.just_pressed(KeyCode::KeyK) || !knife.cooldown.finished() {
        return;
    }

    let ax = a_gp.x as f32;
    let ay = a_gp.y as f32;
    let a_dir = &attacker.direction;

    for (mut target, t_gp, mut t_hp) in &mut targets {
        if !target.alive {
            continue;
        }
        let tx = t_gp.x as f32;
        let ty = t_gp.y as f32;
        let dist = ((ax - tx).powi(2) + (ay - ty).powi(2)).sqrt();
        if dist > 1.5 {
            continue;
        }

        // Backstab check: attacker's direction matches target's direction
        // (attacker is behind the target, both facing the same way)
        let is_backstab = match (a_dir, &target.direction) {
            (Direction::Right, Direction::Right) => true,
            (Direction::Left, Direction::Left) => true,
            (Direction::Up, Direction::Up) => true,
            (Direction::Down, Direction::Down) => true,
            _ => false,
        };

        if !is_backstab {
            continue;
        }

        // Kill the target
        t_hp.current = 0;
        target.alive = false;
        a_stats.score += SCORE_KILL;

        // Reset cooldown
        knife.cooldown.reset();

        // Play death sound
        if let Some(ref sfx) = sfx {
            commands.spawn(AudioPlayer::new(sfx.death.clone()));
        }

        break; // Only one kill per press
    }
}

// ===========================================================================
// Minimap
// ===========================================================================

fn spawn_minimap(commands: &mut Commands) {
    commands.spawn((
        MinimapRoot,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            top: Val::Px(10.0),
            width: Val::Px(150.0),
            height: Val::Px(150.0),
            border: UiRect::all(Val::Px(2.0)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.08, 0.0, 0.75)),
        BorderColor(Color::srgba(0.0, 0.7, 0.0, 0.6)),
        GlobalZIndex(100),
    ));
}

fn update_minimap(
    mut commands: Commands,
    mode: Res<State<GameMode>>,
    local_player_sp: Query<&GridPosition, With<LocalPlayerMarker>>,
    predicted_pos: Query<&NetPosition, With<Predicted>>,
    all_sp_players: Query<(&Player, &GridPosition)>,
    all_mp_players: Query<(&NetPlayerId, &NetPosition), Or<(With<Predicted>, With<Interpolated>)>>,
    minimap_root: Query<Entity, With<MinimapRoot>>,
    old_dots: Query<Entity, With<MinimapDot>>,
) {
    let Ok(root_entity) = minimap_root.get_single() else { return };

    // Despawn old dots
    for e in &old_dots {
        commands.entity(e).despawn_recursive();
    }

    let radar_size = 150.0f32;
    let radar_half = radar_size * 0.5;
    let view_radius = TILE_RENDER_RADIUS as f32 * 1.2;
    let scale = radar_half / (view_radius * TILE_SIZE);

    // Get local player world position
    let center = match *mode.get() {
        GameMode::SinglePlayer => {
            local_player_sp.get_single().ok().map(|gp| Vec2::new(gp.x as f32 * TILE_SIZE, gp.y as f32 * TILE_SIZE))
        }
        _ => {
            predicted_pos.iter().next().map(|np| np.0)
        }
    };
    let Some(center) = center else { return };

    // Center crosshair dot (self)
    commands.spawn((
        MinimapDot,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(radar_half - 3.0),
            top: Val::Px(radar_half - 3.0),
            width: Val::Px(6.0),
            height: Val::Px(6.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 1.0, 0.0, 0.9)),
        BorderRadius::all(Val::Px(3.0)),
    )).set_parent(root_entity);

    // Coordinate label at bottom of minimap
    let (cx, cy) = match center {
        c => ((c.x / TILE_SIZE).floor() as i32, (c.y / TILE_SIZE).floor() as i32),
    };
    commands.spawn((
        MinimapDot,
        Text::new(format!("({},{})", cx, cy)),
        TextFont { font_size: 11.0, ..default() },
        TextColor(Color::srgba(0.0, 0.9, 0.0, 0.8)),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(2.0),
            left: Val::Px(4.0),
            ..default()
        },
    )).set_parent(root_entity);

    // Radar ring lines (decorative)
    for ring_r in [0.3, 0.6, 0.9] {
        let ring_size = radar_size * ring_r;
        let ring_offset = radar_half - ring_size * 0.5;
        commands.spawn((
            MinimapDot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(ring_offset),
                top: Val::Px(ring_offset),
                width: Val::Px(ring_size),
                height: Val::Px(ring_size),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::NONE),
            BorderColor(Color::srgba(0.0, 0.5, 0.0, 0.2)),
            BorderRadius::all(Val::Px(ring_size * 0.5)),
        )).set_parent(root_entity);
    }

    let dot_colors: [Color; 4] = [
        Color::srgb(0.3, 0.6, 1.0),
        Color::srgb(1.0, 0.3, 0.2),
        Color::srgb(0.2, 0.9, 0.3),
        Color::srgb(1.0, 0.9, 0.2),
    ];

    // Draw other players as dots
    match *mode.get() {
        GameMode::SinglePlayer => {
            for (player, gp) in &all_sp_players {
                if !player.alive { continue; }
                if player.id == PlayerId(0) { continue; } // skip self
                let world = Vec2::new(gp.x as f32 * TILE_SIZE, gp.y as f32 * TILE_SIZE);
                let dx = (world.x - center.x) * scale;
                let dy = (world.y - center.y) * scale;
                if dx.abs() > radar_half || dy.abs() > radar_half { continue; }
                let px = radar_half + dx - 2.0;
                let py = radar_half - dy - 2.0; // flip Y
                let color = dot_colors[(player.id.0 as usize) % dot_colors.len()];
                commands.spawn((
                    MinimapDot,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(px),
                        top: Val::Px(py),
                        width: Val::Px(4.0),
                        height: Val::Px(4.0),
                        ..default()
                    },
                    BackgroundColor(color),
                    BorderRadius::all(Val::Px(2.0)),
                )).set_parent(root_entity);
            }
        }
        _ => {
            for (net_pid, net_pos) in &all_mp_players {
                let dx = (net_pos.0.x - center.x) * scale;
                let dy = (net_pos.0.y - center.y) * scale;
                if dx.abs() > radar_half || dy.abs() > radar_half { continue; }
                let px = radar_half + dx - 2.0;
                let py = radar_half - dy - 2.0;
                let color = dot_colors[(net_pid.0.to_bits() as usize) % dot_colors.len()];
                commands.spawn((
                    MinimapDot,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(px),
                        top: Val::Px(py),
                        width: Val::Px(4.0),
                        height: Val::Px(4.0),
                        ..default()
                    },
                    BackgroundColor(color),
                    BorderRadius::all(Val::Px(2.0)),
                )).set_parent(root_entity);
            }
        }
    }
}

// ===========================================================================
// Multiplayer: receive BombPlacedMsg
// ===========================================================================

fn receive_bomb_placed_msg(
    mut events: EventReader<ReceiveMessage<BombPlacedMsg>>,
    mut commands: Commands,
    sprites: Option<Res<SpriteAssets>>,
    sfx: Option<Res<SfxAssets>>,
) {
    for event in events.read() {
        let msg = &event.message;
        if let Some(ref sfx) = sfx {
            commands.spawn(AudioPlayer::new(sfx.bomb_place.clone()));
        }
        if let Some(ref sprites) = sprites {
            let pos = GridPosition::new(msg.x, msg.y);
            commands.spawn((
                BombSprite,
                Bomb::new(PlayerId(msg.owner_color_idx as u32), 1, false),
                GridPosition::new(msg.x, msg.y),
                Sprite {
                    image: sprites.bomb.clone(),
                    texture_atlas: Some(TextureAtlas {
                        layout: sprites.bomb_layout.clone(),
                        index: 0,
                    }),
                    anchor: Anchor::BottomLeft,
                    ..default()
                },
                Transform::from_translation(pos.to_world().extend(5.0)),
                SpriteAnimation {
                    first_frame: 0,
                    frame_count: 3,
                    timer: Timer::from_seconds(1.0 / ANIM_FPS, TimerMode::Repeating),
                },
            ));
        }
    }
}
