// ==========================================================================
// Rendering: chunked tile renderer, sprite animation, movement lerp,
// tile spawn/despawn, visual effects (big player, minimap),
// player sprite direction
// ==========================================================================

use bevy::prelude::*;
use bevy::sprite::Anchor;

use lightyear::prelude::client::*;

use bombergame_shared::components::*;
use bombergame_shared::config::*;
use bombergame_shared::player::{Player, TempEffects};
use bombergame_shared::protocol::*;

use crate::assets::SpriteAssets;
use crate::components::*;

// ===========================================================================
// 2.5D Y-sort Z calculation
// ===========================================================================

/// Calculate z-order for 2.5D 3/4 top-down perspective.
/// Objects closer to the camera (lower Y / south) render in front (higher Z).
fn y_sort_z(base_layer: f32, world_y: f32, map_height: f32) -> f32 {
    base_layer + (map_height - world_y / TILE_SIZE) * 0.01
}

// ===========================================================================
// Movement lerp
// ===========================================================================

pub fn movement_lerp_system(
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

pub fn chunked_tile_renderer(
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

    // For perspective camera, the camera is BEHIND+ABOVE the player.
    // We need the ground-plane look-at center, not the camera's 3D position.
    // Compute where the camera's forward ray hits z=0.
    let (center_x, center_y) = if crate::camera::USE_PERSPECTIVE {
        // Camera forward direction from its rotation
        let forward = cam_tf.forward().as_vec3();
        let cam_pos = cam_tf.translation;
        // Ray: cam_pos + t * forward, solve for z=0 → t = -cam_pos.z / forward.z
        if forward.z.abs() > 0.001 {
            let t = -cam_pos.z / forward.z;
            let hit_x = cam_pos.x + forward.x * t;
            let hit_y = cam_pos.y + forward.y * t;
            ((hit_x / TILE_SIZE).floor() as i32, (hit_y / TILE_SIZE).floor() as i32)
        } else {
            ((cam_pos.x / TILE_SIZE).floor() as i32, (cam_pos.y / TILE_SIZE).floor() as i32)
        }
    } else {
        ((cam_tf.translation.x / TILE_SIZE).floor() as i32,
         (cam_tf.translation.y / TILE_SIZE).floor() as i32)
    };

    // Larger render radius for perspective (frustum sees far north)
    let radius = if crate::camera::USE_PERSPECTIVE { TILE_RENDER_RADIUS + 16 } else { TILE_RENDER_RADIUS };
    // Extra north bias: perspective camera sees much further ahead (north)
    let north_extra = if crate::camera::USE_PERSPECTIVE { 12 } else { 0 };

    let min_x = (center_x - radius).max(0) as u16;
    let max_x = ((center_x + radius) as u16).min(map.0.width - 1);
    let min_y = (center_y - radius).max(0) as u16;
    let max_y = ((center_y + radius + north_extra) as u16).min(map.0.height - 1);

    // Despawn tiles outside range (use slightly larger margin to avoid popping)
    let despawn_margin: u16 = 3;
    for (entity, tp) in &existing_tiles {
        if tp.x + despawn_margin < min_x || tp.x > max_x + despawn_margin
            || tp.y + despawn_margin < min_y || tp.y > max_y + despawn_margin
        {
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
            let world_pos = Vec2::new(x as f32 * TILE_SIZE, y as f32 * TILE_SIZE);

            // Always spawn ground tile at z=0.0
            commands.spawn((
                MapTile,
                TilePos { x, y },
                Sprite {
                    image: sprites.tileset.clone(),
                    texture_atlas: Some(TextureAtlas {
                        layout: sprites.tileset_layout.clone(),
                        index: 0, // ground
                    }),
                    anchor: Anchor::BottomLeft,
                    ..default()
                },
                Transform::from_translation(world_pos.extend(0.0)),
            ));

            // For walls and bricks, add overlay on top of the ground with Y-sorted z.
            // 2.5D: the 32x48 tileset already has built-in front face depth — no shadow needed.
            if tile == TileKind::Wall || tile == TileKind::Brick {
                let overlay_idx = match tile {
                    TileKind::Wall => 1,
                    TileKind::Brick => 2,
                    _ => unreachable!(),
                };

                // Overlay sprite with Y-sorted z for proper 2.5D occlusion.
                // Southern walls (lower Y) get higher z → render in front of northern walls.
                let overlay_z = y_sort_z(1.0, world_pos.y, map.0.height as f32);
                commands.spawn((
                    MapTile,
                    TileOverlay,
                    TilePos { x, y },
                    Sprite {
                        image: sprites.tileset.clone(),
                        texture_atlas: Some(TextureAtlas {
                            layout: sprites.tileset_layout.clone(),
                            index: overlay_idx,
                        }),
                        anchor: Anchor::BottomLeft,
                        ..default()
                    },
                    Transform::from_translation(world_pos.extend(overlay_z)),
                ));
            }

            spawned.0.insert((x, y));
        }
    }
}

// ===========================================================================
// Y-sort system — update z for moving entities each frame
// ===========================================================================

/// Updates z-order for all entities with `YSorted` marker based on their Y position.
/// This creates proper 2.5D occlusion: entities further south (lower Y) render in front.
pub fn y_sort_system(
    map: Option<Res<MapResource>>,
    mut query: Query<(&mut Transform, &YSorted)>,
) {
    let Some(map) = map else { return };
    let map_height = map.0.height as f32;
    for (mut tf, ysorted) in &mut query {
        tf.translation.z = y_sort_z(ysorted.base_layer, tf.translation.y, map_height);
    }
}

// ===========================================================================
// Depth-based entity scaling (orthographic fallback mode)
// Entities further from camera appear smaller, closer appear larger.
// ===========================================================================

pub fn depth_scale_system(
    camera: Query<&Transform, With<Camera2d>>,
    mut entities: Query<(&mut Transform, &YSorted), Without<Camera2d>>,
) {
    if crate::camera::USE_PERSPECTIVE {
        return; // Perspective camera handles this natively
    }
    let Ok(cam_tf) = camera.get_single() else { return };
    let cam_y = cam_tf.translation.y;
    let view_range = TILE_RENDER_RADIUS as f32 * TILE_SIZE;

    for (mut tf, _) in &mut entities {
        let dy = tf.translation.y - cam_y;
        let t = (dy / view_range).clamp(-1.0, 1.0);
        // South (close): scale 1.12, North (far): scale 0.88
        let depth_scale = 1.0 - t * 0.12;
        tf.scale = Vec3::new(depth_scale, depth_scale, 1.0);
    }
}

// ===========================================================================
// Screen shake — applies a small random offset to the camera each frame
// while the shake timer is active. Triggered by explosions.
// ===========================================================================

pub fn screen_shake_system(
    time: Res<Time>,
    mut shake: ResMut<ScreenShake>,
    mut camera: Query<&mut Transform, With<Camera2d>>,
) {
    if shake.timer <= 0.0 {
        return;
    }
    shake.timer -= time.delta_secs();
    let Ok(mut cam_tf) = camera.get_single_mut() else { return };
    if shake.timer <= 0.0 {
        // Shake ended — camera follow system will snap back next frame
        shake.intensity = 0.0;
        return;
    }
    // Decaying intensity
    let t = shake.timer.max(0.0);
    let strength = shake.intensity * (t / 0.3).min(1.0);
    let seed = (time.elapsed_secs() * 1000.0) as u32;
    let ox = ((seed.wrapping_mul(374761393) >> 16) % 200) as f32 / 100.0 - 1.0;
    let oy = ((seed.wrapping_mul(668265263) >> 16) % 200) as f32 / 100.0 - 1.0;
    cam_tf.translation.x += ox * strength;
    cam_tf.translation.y += oy * strength;
}

// ===========================================================================
// Sprite animation
// ===========================================================================

pub fn animate_sprites(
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

#[allow(dead_code)]
pub fn player_sprite_index(color_idx: usize, direction: &Direction, frame: usize) -> usize {
    let dir_offset = match direction {
        Direction::Down => 0,
        Direction::Left => 3,
        Direction::Right => 6,
        Direction::Up => 9,
    };
    color_idx * 12 + dir_offset + (frame % 3)
}

/// Update player sprite direction — changes first_frame based on facing direction
pub fn update_player_sprite_direction(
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
// BigPlayer visual effect
// ===========================================================================

pub fn update_big_player_visual(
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
// Minimap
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
