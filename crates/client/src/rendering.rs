// ==========================================================================
// Rendering: chunked tile renderer, sprite animation, movement lerp,
// tile spawn/despawn, visual effects (big player, minimap, ARPG effects),
// player sprite direction, health bars, floating damage, hit flash
// ==========================================================================

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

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

/// Z-order layer constants.
/// Walls and entities share the SAME base so Y-sorting handles occlusion:
/// - Player north of wall → wall renders in front (correct 2.5D)
/// - Player south of wall → player renders in front (correct 2.5D)
pub const Z_GROUND: f32 = 0.0;
/// Walls and entities on same Y-sort layer — occlusion by Y position.
pub const Z_SORTABLE: f32 = 0.001;
/// Explosions always on top of everything.
pub const Z_EXPLOSION: f32 = 0.005;

// Keep old names as aliases for compatibility
pub const Z_WALL_BASE: f32 = Z_SORTABLE;
pub const Z_ENTITY_BASE: f32 = Z_SORTABLE;

/// Calculate z-order for 2.5D. Lower Y (south/closer) = higher Z (in front).
/// Entities at same Y as walls get a tiny +0.000001 to render in front.
fn y_sort_z(base_layer: f32, world_y: f32, map_height: f32) -> f32 {
    base_layer + (map_height - world_y / TILE_SIZE) * 0.00001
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

    let cam_x = (cam_tf.translation.x / TILE_SIZE).floor() as i32;
    let cam_y = (cam_tf.translation.y / TILE_SIZE).floor() as i32;

    let min_x = (cam_x - TILE_RENDER_RADIUS).max(0) as u16;
    let max_x = ((cam_x + TILE_RENDER_RADIUS) as u16).min(map.0.width - 1);
    let min_y = (cam_y - TILE_RENDER_RADIUS).max(0) as u16;
    let max_y = ((cam_y + TILE_RENDER_RADIUS) as u16).min(map.0.height - 1);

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
                let overlay_z = y_sort_z(Z_WALL_BASE, world_pos.y, map.0.height as f32);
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
        // Tiny epsilon so entities at same Y as walls render slightly in front
        tf.translation.z = y_sort_z(ysorted.base_layer, tf.translation.y, map_height) + 0.000002;
    }
}

// NOTE: depth_scale_system removed — all perspective handled by camera,
// no runtime scale hacks on entities.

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

// ===========================================================================
// Create white pixel resource for solid-color sprites
// ===========================================================================

pub fn setup_white_pixel(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
) {
    let image = Image::new_fill(
        Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        TextureDimension::D2,
        &[255, 255, 255, 255],
        TextureFormat::Rgba8UnormSrgb,
        default(),
    );
    let handle = images.add(image);
    commands.insert_resource(WhitePixel(handle));
}

// ===========================================================================
// ARPG Health bars — spawn as children of Player entities
// ===========================================================================

/// Auto-spawn health bar sprites for any Player that doesn't have one yet
pub fn health_bar_spawn_system(
    mut commands: Commands,
    white_pixel: Option<Res<WhitePixel>>,
    players: Query<(Entity, &Player), Without<HasHealthBar>>,
) {
    let Some(wp) = white_pixel else { return };

    for (entity, player) in &players {
        if !player.alive { continue; }

        // Background bar (dark gray)
        let bg = commands.spawn((
            HealthBarBg,
            Sprite {
                image: wp.0.clone(),
                color: Color::srgba(0.15, 0.15, 0.15, 0.8),
                custom_size: Some(Vec2::new(20.0, 3.0)),
                anchor: Anchor::BottomLeft,
                ..default()
            },
            Transform::from_translation(Vec3::new(6.0, 40.0, 50.0)),
        )).id();

        // Foreground bar (colored by HP)
        let fg = commands.spawn((
            HealthBarFg,
            Sprite {
                image: wp.0.clone(),
                color: Color::srgb(0.2, 0.9, 0.2),
                custom_size: Some(Vec2::new(20.0, 3.0)),
                anchor: Anchor::BottomLeft,
                ..default()
            },
            Transform::from_translation(Vec3::new(6.0, 40.0, 51.0)),
        )).id();

        commands.entity(entity).insert(HasHealthBar);
        commands.entity(entity).add_children(&[bg, fg]);
    }
}

/// Update health bar color and width based on current HP
pub fn health_bar_update_system(
    players: Query<(&Health, &Children), With<HasHealthBar>>,
    mut fg_sprites: Query<(&mut Sprite, &mut Transform), (With<HealthBarFg>, Without<HealthBarBg>)>,
) {
    for (health, children) in &players {
        for &child in children.iter() {
            if let Ok((mut sprite, mut tf)) = fg_sprites.get_mut(child) {
                let ratio = health.current as f32 / health.max as f32;
                let bar_width = 20.0 * ratio;
                sprite.custom_size = Some(Vec2::new(bar_width, 3.0));

                // Color based on HP ratio
                sprite.color = if ratio > 0.66 {
                    Color::srgb(0.2, 0.9, 0.2) // green
                } else if ratio > 0.33 {
                    Color::srgb(0.95, 0.85, 0.15) // yellow
                } else {
                    Color::srgb(0.95, 0.2, 0.15) // red
                };

                // Ensure position stays consistent
                tf.translation.x = 6.0;
                tf.translation.y = 40.0;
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
// Floating damage text — drifts upward and fades out
// ===========================================================================

/// Spawn a floating damage number at a world position
pub fn spawn_floating_damage(
    commands: &mut Commands,
    world_pos: Vec3,
    text: &str,
) {
    commands.spawn((
        FloatingText {
            timer: Timer::from_seconds(1.0, TimerMode::Once),
            velocity_y: 60.0,
        },
        Text2d::new(text.to_string()),
        TextFont { font_size: 16.0, ..default() },
        TextColor(Color::srgb(1.0, 0.2, 0.15)),
        Transform::from_translation(Vec3::new(
            world_pos.x + 16.0,
            world_pos.y + 32.0,
            100.0,
        )),
        Anchor::Center,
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

        // Drift upward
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
// Hit flash — sprite turns bright white briefly
// ===========================================================================

pub fn hit_flash_system(
    time: Res<Time>,
    mut commands: Commands,
    mut flashed: Query<(Entity, &mut HitFlash, &mut Sprite)>,
) {
    for (entity, mut flash, mut sprite) in &mut flashed {
        flash.timer.tick(time.delta());
        if flash.timer.finished() {
            // Reset to normal (no tint)
            sprite.color = Color::WHITE;
            commands.entity(entity).remove::<HitFlash>();
        } else {
            // HDR bright flash for visibility
            sprite.color = Color::srgb(10.0, 10.0, 10.0);
        }
    }
}

// ===========================================================================
// Player name labels (SinglePlayer) — spawn as children
// ===========================================================================

/// Auto-spawn "P1", "P2" name labels above players in singleplayer
pub fn player_name_label_system(
    mut commands: Commands,
    mode: Res<State<GameMode>>,
    players: Query<(Entity, &Player), Without<HasNameLabel>>,
) {
    // Only for singleplayer — MP handles labels in networking.rs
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
                Transform::from_translation(Vec3::new(16.0, 46.0, 52.0)),
                Anchor::Center,
            ));
        });
    }
}
