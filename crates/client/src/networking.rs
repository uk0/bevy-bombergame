// ==========================================================================
// All multiplayer receive handlers, predicted/interpolated spawn,
// sync net transforms, mp-specific systems — 3D version
// ==========================================================================

use bevy::prelude::*;

use lightyear::prelude::client::*;
use lightyear::prelude::*;

use bombergame_shared::{
    bomb::{Bomb, Explosion},
    components::*,
    config::*,
    map::GameMap,
    powerup::Powerup,
    protocol::*,
    zone::ShrinkingZone,
};

use crate::assets::{GameMaterials, GameMeshes, SfxAssets};
use crate::components::*;
use crate::rendering::{pixel_to_3d, grid_to_3d};

// ===========================================================================
// Receive game start
// ===========================================================================

pub fn receive_game_start_msg(
    mut events: EventReader<ReceiveMessage<GameStartMsg>>,
    mut commands: Commands,
    old_tiles: Query<Entity, With<MapTile>>,
    old_bombs: Query<Entity, With<BombSprite>>,
    old_explosions: Query<Entity, With<ExplosionSprite>>,
    old_powerups: Query<Entity, With<PowerupSprite>>,
) {
    for event in events.read() {
        let msg = &event.message;
        info!("Received GameStartMsg: seed={}, {}x{}, mode={:?}",
            msg.map_seed, msg.map_width, msg.map_height, msg.game_mode);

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

        let spawns = map.spawn_positions_with_seed(msg.player_count as usize, msg.map_seed.wrapping_add(1));
        for sp in &spawns {
            map.clear_spawn_area(sp);
        }

        commands.insert_resource(SpawnedTileSet::default());
        commands.insert_resource(MapResource(map));
        commands.insert_resource(SpawnPoints(spawns));
    }
}

// ===========================================================================
// Receive brick destroy
// ===========================================================================

pub fn receive_brick_destroy_msg(
    mut events: EventReader<ReceiveMessage<BrickDestroyMsg>>,
    mut commands: Commands,
    mut map: Option<ResMut<MapResource>>,
    overlays: Query<(Entity, &TilePos), With<TileOverlay>>,
) {
    for event in events.read() {
        let msg = &event.message;
        if let Some(ref mut map) = map {
            map.0.set(msg.x, msg.y, TileKind::Empty);
        }
        for (entity, tp) in &overlays {
            if tp.x == msg.x && tp.y == msg.y {
                commands.entity(entity).despawn();
            }
        }
    }
}

// ===========================================================================
// Receive explosion
// ===========================================================================

pub fn receive_explosion_msg(
    mut events: EventReader<ReceiveMessage<ExplosionMsg>>,
    mut commands: Commands,
    mats: Option<Res<GameMaterials>>,
    game_meshes: Option<Res<GameMeshes>>,
    sfx: Option<Res<SfxAssets>>,
    bomb_sprites: Query<(Entity, &GridPosition), With<BombSprite>>,
) {
    let mut played_sound = false;
    let mut despawned_bombs = std::collections::HashSet::new();
    for event in events.read() {
        let msg = &event.message;

        for (bomb_entity, bomb_gp) in &bomb_sprites {
            if bomb_gp.x == msg.x && bomb_gp.y == msg.y && !despawned_bombs.contains(&bomb_entity) {
                if let Some(ec) = commands.get_entity(bomb_entity) {
                    ec.despawn_recursive();
                    despawned_bombs.insert(bomb_entity);
                }
            }
        }

        if !played_sound {
            if let Some(ref sfx) = sfx {
                commands.spawn(AudioPlayer::new(sfx.explosion.clone()));
            }
            played_sound = true;
        }

        if let (Some(ref mats), Some(ref game_meshes)) = (mats.as_deref(), game_meshes.as_deref()) {
            let pos_3d = grid_to_3d(msg.x, msg.y, 0.4);
            commands.spawn((
                ExplosionSprite,
                Explosion::new(PlayerId(0)),
                GridPosition::new(msg.x, msg.y),
                Mesh3d(game_meshes.explosion_sphere.clone()),
                MeshMaterial3d(mats.explosion.clone()),
                Transform::from_translation(pos_3d),
            ));
        }
    }
}

// ===========================================================================
// MP explosion tick (cleanup)
// ===========================================================================

pub fn mp_explosion_tick(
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
// Receive game over
// ===========================================================================

pub fn receive_game_over_msg(
    mut events: EventReader<ReceiveMessage<GameOverMsg>>,
    mut commands: Commands,
    mut next_phase: ResMut<NextState<GamePhase>>,
    go_ui: Query<Entity, With<GameOverUi>>,
    local_cid: Option<Res<LocalClientId>>,
) {
    for event in events.read() {
        if !go_ui.is_empty() { continue; }

        let msg = &event.message;
        let is_winner = match local_cid.as_ref() {
            Some(cid) => msg.winner_id.map_or(false, |wid| wid == ClientId::Netcode(cid.0)),
            None => false,
        };

        let (title, title_color, banner_border) = if msg.winner_id.is_none() {
            ("GAME OVER - Draw", Color::srgb(0.95, 0.65, 0.1), Color::srgb(0.6, 0.5, 0.2))
        } else if is_winner {
            ("YOU WIN!", Color::srgb(0.2, 1.0, 0.3), Color::srgb(0.15, 0.6, 0.2))
        } else {
            ("YOU LOSE", Color::srgb(0.95, 0.2, 0.2), Color::srgb(0.6, 0.15, 0.1))
        };

        commands.spawn((
            GameOverUi,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.02, 0.8)),
        )).with_children(|overlay| {
            overlay.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::new(Val::Px(48.0), Val::Px(48.0), Val::Px(28.0), Val::Px(24.0)),
                    row_gap: Val::Px(16.0),
                    border: UiRect::all(Val::Px(3.0)),
                    min_width: Val::Px(360.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.04, 0.1, 0.95)),
                BorderColor(banner_border),
            )).with_children(|panel| {
                panel.spawn((
                    Text::new(title),
                    TextFont { font_size: 52.0, ..default() },
                    TextColor(title_color),
                ));
                panel.spawn((
                    Node { width: Val::Px(200.0), height: Val::Px(2.0), ..default() },
                    BackgroundColor(Color::srgb(0.5, 0.4, 0.2)),
                ));
                panel.spawn((
                    Text::new("Press ENTER to return to Menu"),
                    TextFont { font_size: 18.0, ..default() },
                    TextColor(Color::srgb(0.6, 0.6, 0.6)),
                ));
            });
        });

        next_phase.set(GamePhase::GameOver);
    }
}

// ===========================================================================
// Receive powerup spawn
// ===========================================================================

pub fn receive_powerup_spawn_msg(
    mut events: EventReader<ReceiveMessage<PowerupSpawnMsg>>,
    mut commands: Commands,
    mats: Option<Res<GameMaterials>>,
    game_meshes: Option<Res<GameMeshes>>,
) {
    for event in events.read() {
        let msg = &event.message;
        if let (Some(ref mats), Some(ref game_meshes)) = (mats.as_deref(), game_meshes.as_deref()) {
            let pos_3d = grid_to_3d(msg.x, msg.y, 0.3);
            commands.spawn((
                PowerupSprite,
                Powerup { kind: msg.kind },
                GridPosition::new(msg.x, msg.y),
                Mesh3d(game_meshes.powerup_sphere.clone()),
                MeshMaterial3d(mats.powerup_default.clone()),
                Transform::from_translation(pos_3d),
            ));
        }
    }
}

// ===========================================================================
// Receive powerup pickup
// ===========================================================================

pub fn receive_powerup_pickup_msg(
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

// ===========================================================================
// Receive zone update
// ===========================================================================

pub fn receive_zone_update_msg(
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

// ===========================================================================
// Receive kill feed
// ===========================================================================

pub fn receive_kill_feed_msg(
    mut events: EventReader<ReceiveMessage<KillFeedMsg>>,
    mut commands: Commands,
    feed_root: Query<Entity, With<KillFeedRoot>>,
) {
    let root = feed_root.get_single().ok();
    for event in events.read() {
        let msg = &event.message;
        let text = if let Some(killer) = msg.killer_id {
            format!("{:?} > {:?}", killer, msg.victim_id)
        } else {
            format!("{:?} > zone", msg.victim_id)
        };

        let entry = commands.spawn((
            KillFeedEntry { timer: Timer::from_seconds(5.0, TimerMode::Once) },
            Node {
                padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                margin: UiRect::bottom(Val::Px(2.0)),
                border: UiRect::left(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            BorderColor(Color::srgb(0.8, 0.25, 0.2)),
        )).with_children(|parent| {
            parent.spawn((
                Text::new(text),
                TextFont { font_size: 15.0, ..default() },
                TextColor(Color::srgba(1.0, 0.45, 0.4, 1.0)),
            ));
        }).id();
        if let Some(root_entity) = root {
            commands.entity(root_entity).add_child(entry);
        }
    }
}

// ===========================================================================
// Receive alive count
// ===========================================================================

pub fn receive_alive_count_msg(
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
// Receive bomb placed
// ===========================================================================

pub fn receive_bomb_placed_msg(
    mut events: EventReader<ReceiveMessage<BombPlacedMsg>>,
    mut commands: Commands,
    mats: Option<Res<GameMaterials>>,
    game_meshes: Option<Res<GameMeshes>>,
    sfx: Option<Res<SfxAssets>>,
) {
    for event in events.read() {
        let msg = &event.message;
        if let Some(ref sfx) = sfx {
            commands.spawn(AudioPlayer::new(sfx.bomb_place.clone()));
        }
        if let (Some(ref mats), Some(ref game_meshes)) = (mats.as_deref(), game_meshes.as_deref()) {
            let pos_3d = grid_to_3d(msg.x, msg.y, 0.3);
            commands.spawn((
                BombSprite,
                Bomb::new(PlayerId(msg.owner_color_idx as u32), 1, false),
                GridPosition::new(msg.x, msg.y),
                Mesh3d(game_meshes.bomb_sphere.clone()),
                MeshMaterial3d(mats.bomb.clone()),
                Transform::from_translation(pos_3d),
            ));
        }
    }
}

// ===========================================================================
// Handle predicted spawn
// ===========================================================================

pub fn handle_predicted_spawn(
    mut commands: Commands,
    mats: Option<Res<GameMaterials>>,
    game_meshes: Option<Res<GameMeshes>>,
    nickname: Option<Res<LocalNickname>>,
    new_predicted: Query<
        (Entity, &NetPosition, &NetPlayerColor, &NetPlayerId),
        (Added<Predicted>, Without<Mesh3d>),
    >,
) {
    let mats = match mats.as_deref() {
        Some(m) => m,
        None => return,
    };
    let game_meshes = match game_meshes.as_deref() {
        Some(m) => m,
        None => return,
    };

    for (entity, net_pos, _net_color, net_pid) in &new_predicted {
        let color_idx = (net_pid.0.to_bits() as usize) % 4;

        // Convert pixel-space net_pos to 3D
        let pos_3d = pixel_to_3d(net_pos.0.x, net_pos.0.y, 0.55);

        commands.entity(entity).insert((
            lightyear::inputs::native::InputMarker::<PlayerInput>::default(),
            Mesh3d(game_meshes.player_capsule.clone()),
            MeshMaterial3d(mats.player_colors[color_idx].clone()),
            Transform::from_translation(pos_3d),
        ));

        // Nickname label
        let nick = nickname.as_ref().map(|n| n.0.clone()).unwrap_or_else(|| "Player".to_string());
        commands.entity(entity).with_children(|parent| {
            parent.spawn((
                NicknameLabel,
                Text2d::new(nick),
                TextFont { font_size: 14.0, ..default() },
                TextColor(Color::WHITE),
                Transform::from_translation(Vec3::new(0.0, 1.5, 0.0)),
            ));
        });
    }
}

// ===========================================================================
// Handle interpolated spawn
// ===========================================================================

pub fn handle_interpolated_spawn(
    mut commands: Commands,
    mats: Option<Res<GameMaterials>>,
    game_meshes: Option<Res<GameMeshes>>,
    new_interpolated: Query<
        (Entity, &NetPosition, &NetPlayerColor, &NetPlayerId),
        (Added<Interpolated>, Without<Mesh3d>),
    >,
) {
    let mats = match mats.as_deref() {
        Some(m) => m,
        None => return,
    };
    let game_meshes = match game_meshes.as_deref() {
        Some(m) => m,
        None => return,
    };

    for (entity, net_pos, _net_color, net_pid) in &new_interpolated {
        let color_idx = (net_pid.0.to_bits() as usize) % 4;

        let pos_3d = pixel_to_3d(net_pos.0.x, net_pos.0.y, 0.55);

        commands.entity(entity).insert((
            Mesh3d(game_meshes.player_capsule.clone()),
            MeshMaterial3d(mats.player_colors[color_idx].clone()),
            Transform::from_translation(pos_3d),
        ));

        let other_nick = format!("Player_{}", net_pid.0.to_bits() % 10000);
        commands.entity(entity).with_children(|parent| {
            parent.spawn((
                NicknameLabel,
                Text2d::new(other_nick),
                TextFont { font_size: 14.0, ..default() },
                TextColor(Color::srgb(0.8, 0.8, 1.0)),
                Transform::from_translation(Vec3::new(0.0, 1.5, 0.0)),
            ));
        });
    }
}

// ===========================================================================
// Sync transforms from NetPosition (pixel coords → 3D)
// ===========================================================================

pub fn sync_net_transforms(
    time: Res<Time>,
    mut predicted: Query<(&NetPosition, &mut Transform), (With<Predicted>, Without<Interpolated>)>,
    mut interpolated: Query<(&NetPosition, &mut Transform), (With<Interpolated>, Without<Predicted>)>,
) {
    for (net_pos, mut tf) in &mut predicted {
        let target = pixel_to_3d(net_pos.0.x, net_pos.0.y, 0.55);
        tf.translation = target;
    }

    let dt = time.delta_secs();
    for (net_pos, mut tf) in &mut interpolated {
        let target = pixel_to_3d(net_pos.0.x, net_pos.0.y, 0.55);
        let diff = target - tf.translation;
        if diff.length() < 0.05 {
            tf.translation = target;
        } else {
            tf.translation += diff * (20.0 * dt).min(1.0);
        }
    }
}

// ===========================================================================
// MP player death handler
// ===========================================================================

pub fn mp_player_death_handler(
    mut commands: Commands,
    mode: Res<State<GameMode>>,
    sfx: Option<Res<SfxAssets>>,
    mats: Option<Res<GameMaterials>>,
    predicted_alive: Query<(Entity, &NetPlayerAlive), (With<Predicted>, Changed<NetPlayerAlive>)>,
    interpolated_alive: Query<(Entity, &NetPlayerAlive), (With<Interpolated>, Without<Predicted>, Changed<NetPlayerAlive>)>,
    existing_popup: Query<Entity, With<DeathPopup>>,
) {
    if *mode.get() != GameMode::ClassicMultiplayer && *mode.get() != GameMode::BattleRoyale {
        return;
    }

    // Handle local player death
    for (entity, alive) in &predicted_alive {
        if !alive.0 {
            // Swap to dead material
            if let Some(ref mats) = mats {
                commands.entity(entity).insert(
                    MeshMaterial3d(mats.dead_player.clone()),
                );
            }

            if let Some(ref sfx) = sfx {
                commands.spawn(AudioPlayer::new(sfx.death.clone()));
            }

            if existing_popup.is_empty() {
                commands.spawn((
                    DeathPopup,
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.08, 0.0, 0.0, 0.7)),
                )).with_children(|overlay| {
                    overlay.spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            padding: UiRect::new(Val::Px(48.0), Val::Px(48.0), Val::Px(28.0), Val::Px(24.0)),
                            row_gap: Val::Px(14.0),
                            border: UiRect::all(Val::Px(3.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.05, 0.02, 0.02, 0.92)),
                        BorderColor(Color::srgb(0.6, 0.15, 0.1)),
                    )).with_children(|panel| {
                        panel.spawn((
                            Text::new("YOU DIED"),
                            TextFont { font_size: 56.0, ..default() },
                            TextColor(Color::srgb(0.95, 0.15, 0.1)),
                        ));
                        panel.spawn((
                            Node { width: Val::Px(180.0), height: Val::Px(2.0), ..default() },
                            BackgroundColor(Color::srgb(0.4, 0.1, 0.08)),
                        ));
                        panel.spawn((
                            Text::new("Waiting for round to end..."),
                            TextFont { font_size: 18.0, ..default() },
                            TextColor(Color::srgb(0.65, 0.65, 0.65)),
                        ));
                    });
                });
            }
        }
    }

    // Gray out dead remote players
    for (entity, alive) in &interpolated_alive {
        if !alive.0 {
            if let Some(ref mats) = mats {
                commands.entity(entity).insert(
                    MeshMaterial3d(mats.dead_player.clone()),
                );
            }
        }
    }
}

// ===========================================================================
// Receive timer sync from server
// ===========================================================================

pub fn receive_timer_sync_msg(
    mut events: EventReader<ReceiveMessage<TimerSyncMsg>>,
    mut timer: Option<ResMut<GameRoundTimer>>,
    mut commands: Commands,
) {
    for event in events.read() {
        let msg = &event.message;
        if let Some(ref mut t) = timer {
            t.remaining = msg.remaining_secs;
            t.total = msg.total_secs;
        } else {
            // If no timer exists yet, create one from server data
            commands.insert_resource(GameRoundTimer::new(msg.total_secs));
        }
    }
}
