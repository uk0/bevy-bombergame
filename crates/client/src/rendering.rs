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

            // For walls and bricks, add shadow + overlay on top of the ground
            if tile == TileKind::Wall || tile == TileKind::Brick {
                let overlay_idx = match tile {
                    TileKind::Wall => 1,
                    TileKind::Brick => 2,
                    _ => unreachable!(),
                };

                // Shadow sprite at z=0.5 (offset 2px right, 2px down)
                commands.spawn((
                    MapTile,
                    TileShadow,
                    TilePos { x, y },
                    Sprite {
                        image: sprites.tileset.clone(),
                        texture_atlas: Some(TextureAtlas {
                            layout: sprites.tileset_layout.clone(),
                            index: overlay_idx,
                        }),
                        color: Color::srgba(0.0, 0.0, 0.0, 0.3),
                        anchor: Anchor::BottomLeft,
                        ..default()
                    },
                    Transform::from_translation(Vec3::new(
                        world_pos.x + 2.0,
                        world_pos.y - 2.0,
                        0.5,
                    )),
                ));

                // Overlay sprite at z=1.0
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
                    Transform::from_translation(world_pos.extend(1.0)),
                ));
            }

            spawned.0.insert((x, y));
        }
    }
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
