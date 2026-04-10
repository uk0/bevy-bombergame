// ==========================================================================
// 3D Rendering: chunked tile renderer, movement lerp, health bars,
// floating damage text, screen shake, player name labels, minimap,
// big player visual, hit flash, death material swap
// ==========================================================================

use bevy::prelude::*;

use lightyear::prelude::client::*;

use bombergame_shared::bomb::Explosion;
use bombergame_shared::components::*;
use bombergame_shared::config::*;
use bombergame_shared::player::{Player, TempEffects};
use bombergame_shared::protocol::*;

use crate::assets::{GameMaterials, GameMeshes};
use crate::camera::GameCamera;
use crate::components::*;

// ===========================================================================
// Coordinate conversion helpers
// ===========================================================================

/// Convert pixel-space position (shared game logic) to 3D world coords.
/// Game logic uses (gx * TILE_SIZE, gy * TILE_SIZE) as tile origin (bottom-left).
/// We add +0.5 tile offset to CENTER the entity on the tile.
/// 3D world: X=right, Y=up, Z=south (positive Z toward camera).
pub fn pixel_to_3d(px: f32, py: f32, height: f32) -> Vec3 {
    Vec3::new(px / TILE_SIZE + 0.5, height, -(py / TILE_SIZE + 0.5))
}

/// Convert grid coordinates to 3D center of tile.
pub fn grid_to_3d(gx: u16, gy: u16, height: f32) -> Vec3 {
    Vec3::new(gx as f32 + 0.5, height, -(gy as f32 + 0.5))
}

/// Convert 3D world position back to pixel-space Vec2 for game logic.
/// Reverse of pixel_to_3d: subtract the 0.5 tile center offset.
pub fn world3d_to_pixel(pos: Vec3) -> Vec2 {
    Vec2::new((pos.x - 0.5) * TILE_SIZE, (-pos.z - 0.5) * TILE_SIZE)
}

// ===========================================================================
// Movement lerp — interpolate in pixel space, write 3D transform
// ===========================================================================

pub fn movement_lerp_system(
    time: Res<Time>,
    mut query: Query<(&mut Transform, &mut GridPosition, &mut MovementState, &Player)>,
) {
    let dt = time.delta_secs();
    let move_speed = TILE_SIZE * 6.0; // 6 tiles per second (in pixel space)
    for (mut tf, mut gp, mut mv, player) in &mut query {
        if !player.alive { continue; }
        if !mv.moving { continue; }

        // Derive current pixel position from 3D transform
        let current = world3d_to_pixel(tf.translation);
        let target = mv.target; // pixel coords

        let diff = target - current;
        let dist = diff.length();

        // Generous snap threshold to prevent float precision stuck-in-moving
        if dist < 2.0 {
            // Snap to target
            gp.x = (target.x / TILE_SIZE).floor() as u16;
            gp.y = (target.y / TILE_SIZE).floor() as u16;
            mv.moving = false;
            // Write 3D position — player stands on ground
            tf.translation = pixel_to_3d(target.x, target.y, 0.55);
        } else {
            // Linear movement toward target
            let step = diff.normalize() * move_speed * dt;
            let new_pixel = if step.length() >= dist {
                gp.x = (target.x / TILE_SIZE).floor() as u16;
                gp.y = (target.y / TILE_SIZE).floor() as u16;
                mv.moving = false;
                target
            } else {
                current + step
            };
            tf.translation = pixel_to_3d(new_pixel.x, new_pixel.y, 0.55);
        }
    }
}

// ===========================================================================
// Chunked 3D tile renderer — only spawn tiles near camera
// ===========================================================================

pub fn chunked_tile_renderer(
    mut commands: Commands,
    camera: Query<&Transform, With<GameCamera>>,
    map: Option<Res<MapResource>>,
    mats: Option<Res<GameMaterials>>,
    game_meshes: Option<Res<GameMeshes>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut spawned: Option<ResMut<SpawnedTileSet>>,
    mut timer: ResMut<TileRenderTimer>,
    existing_tiles: Query<(Entity, &TilePos), With<MapTile>>,
    ground_plane: Query<Entity, With<GroundPlane>>,
) {
    let Ok(cam_tf) = camera.get_single() else { return };
    let Some(map) = map else { return };
    let Some(mats) = mats else { return };
    let Some(game_meshes) = game_meshes else { return };
    let Some(ref mut spawned) = spawned else { return };

    // Spawn a single large ground plane covering the entire map (once)
    if ground_plane.is_empty() {
        let w = map.0.width as f32;
        let h = map.0.height as f32;
        let ground_mesh = meshes.add(Plane3d::default().mesh().size(w, h));
        commands.spawn((
            GroundPlane,
            MapTile,
            Mesh3d(ground_mesh),
            MeshMaterial3d(mats.ground.clone()),
            Transform::from_xyz(w / 2.0, 0.0, -(h / 2.0)),
        ));
    }

    // Skip-frame optimization: only run full tile check every 4 frames
    timer.0 = timer.0.wrapping_add(1);
    if timer.0 % 4 != 0 {
        return;
    }

    // Camera is in 3D world coords — convert to grid
    let cam_gx = cam_tf.translation.x.floor() as i32;
    let cam_gy = (-cam_tf.translation.z).floor() as i32;

    let min_x = (cam_gx - TILE_RENDER_RADIUS).max(0) as u16;
    let max_x = ((cam_gx + TILE_RENDER_RADIUS) as u16).min(map.0.width - 1);
    let min_y = (cam_gy - TILE_RENDER_RADIUS).max(0) as u16;
    let max_y = ((cam_gy + TILE_RENDER_RADIUS) as u16).min(map.0.height - 1);

    // Batch despawn: collect entities to despawn first, then despawn all at once
    let despawn_margin: u16 = 3;
    let to_despawn: Vec<(Entity, u16, u16)> = existing_tiles
        .iter()
        .filter(|(_, tp)| {
            tp.x + despawn_margin < min_x || tp.x > max_x + despawn_margin
                || tp.y + despawn_margin < min_y || tp.y > max_y + despawn_margin
        })
        .map(|(entity, tp)| (entity, tp.x, tp.y))
        .collect();

    for (entity, tx, ty) in to_despawn {
        spawned.0.remove(&(tx, ty));
        commands.entity(entity).despawn();
    }

    // Spawn tiles inside range that don't exist yet
    // Only spawn walls and bricks — ground is handled by the single plane above
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            if spawned.0.contains(&(x, y)) {
                continue;
            }
            let tile = map.0.get(x, y);
            let center_x = x as f32 + 0.5;
            let center_z = -(y as f32 + 0.5);

            // For walls: cuboid sitting on ground (Y center = 0.5)
            if tile == TileKind::Wall {
                commands.spawn((
                    MapTile,
                    TileOverlay,
                    TileWall,
                    TilePos { x, y },
                    Mesh3d(game_meshes.wall_cube.clone()),
                    MeshMaterial3d(mats.wall.clone()),
                    Transform::from_xyz(center_x, 0.5, center_z),
                ));
            }

            // For bricks: slightly shorter cuboid (0.8 tall, center at 0.4)
            if tile == TileKind::Brick {
                commands.spawn((
                    MapTile,
                    TileOverlay,
                    TileBrick,
                    TilePos { x, y },
                    Mesh3d(game_meshes.brick_cube.clone()),
                    MeshMaterial3d(mats.brick.clone()),
                    Transform::from_xyz(center_x, 0.4, center_z),
                ));
            }

            spawned.0.insert((x, y));
        }
    }
}

// ===========================================================================
// Screen shake — applies a small random offset to the camera each frame
// ===========================================================================

pub fn screen_shake_system(
    time: Res<Time>,
    mut shake: ResMut<ScreenShake>,
    mut camera: Query<&mut Transform, With<GameCamera>>,
) {
    if shake.timer <= 0.0 {
        return;
    }
    shake.timer -= time.delta_secs();
    let Ok(mut cam_tf) = camera.get_single_mut() else { return };
    if shake.timer <= 0.0 {
        shake.intensity = 0.0;
        return;
    }
    let t = shake.timer.max(0.0);
    let strength = shake.intensity * (t / 0.3).min(1.0) * 0.03; // scale down for 3D
    let seed = (time.elapsed_secs() * 1000.0) as u32;
    let ox = ((seed.wrapping_mul(374761393) >> 16) % 200) as f32 / 100.0 - 1.0;
    let oy = ((seed.wrapping_mul(668265263) >> 16) % 200) as f32 / 100.0 - 1.0;
    cam_tf.translation.x += ox * strength;
    cam_tf.translation.y += oy * strength;
}

// ===========================================================================
// BigPlayer visual effect (scale up)
// ===========================================================================

pub fn update_big_player_visual(
    mut query: Query<(&TempEffects, &mut Transform), With<Player>>,
) {
    for (effects, mut tf) in &mut query {
        if effects.big_player_timer.is_some() {
            tf.scale = Vec3::splat(1.5);
        } else {
            if tf.scale.x > 1.0 {
                tf.scale = Vec3::splat(1.0);
            }
        }
    }
}

// ===========================================================================
// Minimap (UI-based, works the same with 3D camera)
// ===========================================================================

pub fn spawn_minimap(commands: &mut Commands) {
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

pub fn update_minimap(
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

    // Get local player world position (in pixel coords for minimap math)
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

    // Coordinate label
    let (cx, cy) = ((center.x / TILE_SIZE).floor() as i32, (center.y / TILE_SIZE).floor() as i32);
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

    match *mode.get() {
        GameMode::SinglePlayer => {
            for (player, gp) in &all_sp_players {
                if !player.alive { continue; }
                if player.id == PlayerId(0) { continue; }
                let world = Vec2::new(gp.x as f32 * TILE_SIZE, gp.y as f32 * TILE_SIZE);
                let dx = (world.x - center.x) * scale;
                let dy = (world.y - center.y) * scale;
                if dx.abs() > radar_half || dy.abs() > radar_half { continue; }
                let px = radar_half + dx - 2.0;
                let py = radar_half - dy - 2.0;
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
// ARPG Health bars — spawn as children of Player entities (3D planes)
// ===========================================================================

/// Auto-spawn health bar meshes for any Player that doesn't have one yet
pub fn health_bar_spawn_system(
    mut commands: Commands,
    mats: Option<Res<GameMaterials>>,
    game_meshes: Option<Res<GameMeshes>>,
    mut mat_assets: ResMut<Assets<StandardMaterial>>,
    players: Query<(Entity, &Player), Without<HasHealthBar>>,
) {
    let Some(game_meshes) = game_meshes else { return };
    let Some(_mats) = mats else { return };

    for (entity, player) in &players {
        if !player.alive { continue; }

        // Background bar (dark gray) — small plane above player
        let bg_mat = mat_assets.add(StandardMaterial {
            base_color: Color::srgba(0.15, 0.15, 0.15, 0.8),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        let bg = commands.spawn((
            HealthBarBg,
            Mesh3d(game_meshes.health_bar_plane.clone()),
            MeshMaterial3d(bg_mat),
            Transform::from_translation(Vec3::new(0.0, 1.2, 0.0)),
        )).id();

        // Foreground bar (green) — slightly above bg
        let fg_mat = mat_assets.add(StandardMaterial {
            base_color: Color::srgb(0.2, 0.9, 0.2),
            unlit: true,
            ..default()
        });
        let fg = commands.spawn((
            HealthBarFg,
            Mesh3d(game_meshes.health_bar_plane.clone()),
            MeshMaterial3d(fg_mat),
            Transform::from_translation(Vec3::new(0.0, 1.21, 0.0)),
        )).id();

        commands.entity(entity).insert(HasHealthBar);
        commands.entity(entity).add_children(&[bg, fg]);
    }
}

/// Update health bar scale/color based on current HP
pub fn health_bar_update_system(
    players: Query<(&Health, &Children), With<HasHealthBar>>,
    mut fg_transforms: Query<(&mut Transform, &MeshMaterial3d<StandardMaterial>), (With<HealthBarFg>, Without<HealthBarBg>)>,
    mut mat_assets: ResMut<Assets<StandardMaterial>>,
) {
    for (health, children) in &players {
        for &child in children.iter() {
            if let Ok((mut tf, mat_handle)) = fg_transforms.get_mut(child) {
                let ratio = health.current as f32 / health.max as f32;
                tf.scale.x = ratio;

                // Color based on HP ratio
                let color = if ratio > 0.66 {
                    Color::srgb(0.2, 0.9, 0.2) // green
                } else if ratio > 0.33 {
                    Color::srgb(0.95, 0.85, 0.15) // yellow
                } else {
                    Color::srgb(0.95, 0.2, 0.15) // red
                };
                if let Some(mat) = mat_assets.get_mut(&mat_handle.0) {
                    mat.base_color = color;
                }
            }
        }
    }
}

/// Hide health bars for dead players
pub fn health_bar_death_system(
    mut commands: Commands,
    players: Query<(Entity, &Player, &Children), With<HasHealthBar>>,
    bg_query: Query<Entity, With<HealthBarBg>>,
    fg_query: Query<Entity, With<HealthBarFg>>,
) {
    for (entity, player, children) in &players {
        if !player.alive {
            for &child in children.iter() {
                if bg_query.get(child).is_ok() || fg_query.get(child).is_ok() {
                    commands.entity(child).despawn();
                }
            }
            commands.entity(entity).remove::<HasHealthBar>();
        }
    }
}

// ===========================================================================
// Floating damage text — drifts upward and fades out (Text2d in 3D space)
// ===========================================================================

pub fn spawn_floating_damage(
    commands: &mut Commands,
    world_pos: Vec3,
    text: &str,
) {
    commands.spawn((
        FloatingText {
            timer: Timer::from_seconds(1.0, TimerMode::Once),
            velocity_y: 2.0, // world units per second (was 60 pixels)
        },
        Text2d::new(text.to_string()),
        TextFont { font_size: 16.0, ..default() },
        TextColor(Color::srgb(1.0, 0.2, 0.15)),
        Transform::from_translation(Vec3::new(
            world_pos.x,
            world_pos.y + 1.0,
            world_pos.z,
        )),
    ));
}

/// Move floating text upward and fade out, then despawn
pub fn floating_text_system(
    time: Res<Time>,
    mut commands: Commands,
    mut texts: Query<(Entity, &mut FloatingText, &mut Transform, &mut TextColor)>,
) {
    let dt = time.delta_secs();
    for (entity, mut ft, mut tf, mut color) in &mut texts {
        ft.timer.tick(time.delta());

        // Drift upward in 3D (Y axis)
        tf.translation.y += ft.velocity_y * dt;

        // Fade out over lifetime
        let remaining = ft.timer.remaining_secs();
        let total = ft.timer.duration().as_secs_f32();
        let alpha = if total > 0.0 { remaining / total } else { 0.0 };
        let c = color.0.to_srgba();
        color.0 = Color::srgba(c.red, c.green, c.blue, alpha);

        if ft.timer.finished() {
            commands.entity(entity).despawn();
        }
    }
}

// ===========================================================================
// Hit flash — swap to bright material briefly
// ===========================================================================

pub fn hit_flash_system(
    time: Res<Time>,
    mut commands: Commands,
    mats: Option<Res<GameMaterials>>,
    mut flashed: Query<(Entity, &mut HitFlash, &Player, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let Some(mats) = mats else { return };
    for (entity, mut flash, player, mut mat_handle) in &mut flashed {
        flash.timer.tick(time.delta());
        if flash.timer.finished() {
            // Restore original player color
            let color_idx = player.id.0 as usize % 4;
            mat_handle.0 = mats.player_colors[color_idx].clone();
            commands.entity(entity).remove::<HitFlash>();
        }
        // During flash, we keep the current (white-ish) material
        // which was set when HitFlash was inserted
    }
}

// ===========================================================================
// Player name labels (SinglePlayer) — Text2d children in 3D space
// ===========================================================================

pub fn player_name_label_system(
    mut commands: Commands,
    mode: Res<State<GameMode>>,
    players: Query<(Entity, &Player), Without<HasNameLabel>>,
) {
    if *mode.get() != GameMode::SinglePlayer { return; }

    for (entity, player) in &players {
        let label_text = format!("P{}", player.id.0 + 1);
        commands.entity(entity).insert(HasNameLabel);
        commands.entity(entity).with_children(|parent| {
            parent.spawn((
                NicknameLabel,
                Text2d::new(label_text),
                TextFont { font_size: 12.0, ..default() },
                TextColor(Color::WHITE),
                Transform::from_translation(Vec3::new(0.0, 1.5, 0.0)),
            ));
        });
    }
}

// ===========================================================================
// Explosion animate — scale up/down + fade PointLight
// ===========================================================================

pub fn explosion_animate_system(
    mut query: Query<(&Explosion, &mut Transform, Option<&mut PointLight>), With<ExplosionSprite>>,
) {
    for (exp, mut tf, point_light) in &mut query {
        let progress = exp.timer.fraction(); // 0.0 -> 1.0

        // Scale: grow fast to 1.2 at 30%, then shrink to 0.0 at 100%
        let scale = if progress < 0.3 {
            let t = progress / 0.3;
            0.2 + (1.2 - 0.2) * t
        } else {
            let t = (progress - 0.3) / 0.7;
            1.2 * (1.0 - t)
        };
        tf.scale = Vec3::splat(scale.max(0.01));

        // Fade PointLight intensity on origin explosion
        if let Some(mut light) = point_light {
            light.intensity = 50000.0 * (1.0 - progress);
        }
    }
}

// ===========================================================================
// Powerup rotation + bobbing animation
// ===========================================================================

pub fn powerup_animate_system(
    time: Res<Time>,
    mut query: Query<&mut Transform, With<PowerupSprite>>,
) {
    for mut tf in &mut query {
        // Slow spin around Y axis
        tf.rotate_y(time.delta_secs() * 2.0);
        // Bob up and down
        tf.translation.y = 0.3 + (time.elapsed_secs() * 3.0).sin() * 0.1;
    }
}

// ===========================================================================
// Bomb pulsing animation
// ===========================================================================

pub fn bomb_pulse_system(
    time: Res<Time>,
    mut query: Query<&mut Transform, With<BombSprite>>,
) {
    for mut tf in &mut query {
        let pulse = 1.0 + (time.elapsed_secs() * 4.0).sin() * 0.08;
        tf.scale = Vec3::splat(pulse);
    }
}
