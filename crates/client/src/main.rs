// ==========================================================================
// BomberGame Client — Bevy 0.15 + lightyear 0.19 — 3D Rendering
// ==========================================================================
#![allow(dead_code)]

mod components;
mod assets;
mod camera;
mod rendering;
mod menu;
mod game;
mod input;
mod networking;
mod hud;
mod ai;

use bevy::prelude::*;
use bevy::window::WindowResolution;
use rand::Rng;

use lightyear::prelude::client::*;
use lightyear::client::input::InputSystemSet;

use bombergame_shared::{
    components::*,
    protocol::*,
};

use components::*;

// ---------------------------------------------------------------------------
// Constants (only used in main)
// ---------------------------------------------------------------------------

const SERVER_ADDR: &str = "127.0.0.1";
const SERVER_PORT: u16 = 25599;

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
            }),
    );

    // Tile render timer for skip-frame optimization
    app.insert_resource(components::TileRenderTimer::default());

    // States
    app.init_state::<GamePhase>();
    app.init_state::<GameMode>();

    // Lightyear client plugins
    let server_addr = std::net::SocketAddr::new(
        std::net::IpAddr::V4(SERVER_ADDR.parse::<std::net::Ipv4Addr>().unwrap()),
        SERVER_PORT,
    );
    let client_id = rand::thread_rng().gen_range(1000u64..999_999);
    let auth = Authentication::Manual {
        server_addr,
        client_id,
        private_key: [0u8; 32],
        protocol_id: 0,
    };
    let io = IoConfig::from_transport(
        ClientTransport::UdpSocket(
            std::net::SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED), 0)
        )
    );
    let net_config = NetConfig::Netcode {
        auth,
        config: NetcodeConfig::default(),
        io,
    };
    let client_config = ClientConfig {
        shared: shared_config(),
        net: net_config,
        ..default()
    };
    app.add_plugins(ClientPlugins::new(client_config));
    app.add_plugins(BomberProtocolPlugin);

    // Events
    app.add_event::<BombPlacedEvent>();
    app.add_event::<ExplosionEvent>();
    app.add_event::<PlayerDeathEvent>();
    app.add_event::<BrickDestroyedEvent>();
    app.insert_resource(PendingBombPress::default());
    app.insert_resource(LocalClientId(client_id));
    app.insert_resource(ScreenShake::default());

    // Startup — 3D camera + lighting + 3D assets
    app.add_systems(Startup, camera::setup_camera);
    app.add_systems(Startup, assets::setup_3d_assets);

    // Menu systems
    app.add_systems(OnEnter(GamePhase::Loading), menu::setup_menu);
    app.add_systems(Update, (
        menu::menu_input,
        menu::nickname_popup_input,
        menu::room_list_popup_input,
        menu::receive_room_list_response,
        menu::receive_join_room_response,
    ).run_if(in_state(GamePhase::Loading)));

    // Game setup on entering Playing
    app.add_systems(OnEnter(GamePhase::Playing), game::setup_game);

    // Playing systems — game logic
    app.add_systems(
        Update,
        (
            input::player_input,
            ai::ai_bot_system,
            game::bomb_tick_system,
            game::explosion_tick_system,
            game::powerup_pickup_system,
            game::player_death_system,
            game::round_over_check,
            game::temp_effects_tick,
            game::remote_bomb_detonate,
            game::death_popup_input,
            game::knife_attack_system,
        )
            .run_if(in_state(GamePhase::Playing)),
    );

    // Playing systems — 3D rendering + camera
    app.add_systems(
        Update,
        (
            rendering::movement_lerp_system,
            camera::spring_arm_input,
            camera::camera_follow_system,
            rendering::update_big_player_visual,
            rendering::chunked_tile_renderer,
            rendering::update_minimap,
            rendering::screen_shake_system,
            rendering::health_bar_spawn_system,
            rendering::health_bar_update_system,
            rendering::health_bar_death_system,
            rendering::floating_text_system,
            rendering::hit_flash_system,
            rendering::player_name_label_system,
            rendering::explosion_animate_system,
            rendering::powerup_animate_system,
            rendering::bomb_pulse_system,
        )
            .run_if(in_state(GamePhase::Playing)),
    );

    // Playing systems — HUD + timer
    app.add_systems(
        Update,
        (
            hud::update_hud,
            hud::update_timer_display,
            hud::game_timer_tick,
            hud::scoreboard_toggle,
            hud::kill_feed_fade,
        )
            .run_if(in_state(GamePhase::Playing)),
    );

    // Game over input runs EVERY FRAME
    app.add_systems(Update, game::game_over_input);

    // UI lifecycle manager runs every frame
    app.add_systems(Update, menu::ui_lifecycle_manager);

    // Multiplayer systems
    app.add_systems(
        Update,
        (
            networking::receive_game_start_msg,
            networking::receive_brick_destroy_msg,
            networking::receive_explosion_msg,
            networking::receive_game_over_msg,
            networking::receive_powerup_spawn_msg,
            networking::receive_powerup_pickup_msg,
            networking::receive_zone_update_msg,
            networking::receive_kill_feed_msg,
            networking::receive_alive_count_msg,
            networking::receive_bomb_placed_msg,
            networking::receive_timer_sync_msg,
            networking::handle_predicted_spawn,
            networking::handle_interpolated_spawn,
            networking::sync_net_transforms,
            networking::mp_explosion_tick,
            networking::mp_player_death_handler,
        )
            .run_if(
                in_state(GameMode::ClassicMultiplayer)
                    .or(in_state(GameMode::BattleRoyale)),
            ),
    );

    // Capture bomb press at render framerate
    app.add_systems(
        Update,
        input::capture_bomb_press.run_if(
            in_state(GameMode::ClassicMultiplayer)
                .or(in_state(GameMode::BattleRoyale)),
        ),
    );

    // Multiplayer input buffering in FixedPreUpdate
    app.add_systems(
        FixedPreUpdate,
        input::buffer_client_input
            .in_set(InputSystemSet::WriteClientInputs)
            .run_if(
                in_state(GameMode::ClassicMultiplayer)
                    .or(in_state(GameMode::BattleRoyale)),
            ),
    );

    // Pause toggle
    app.add_systems(Update, input::pause_toggle);

    app.run();
}
