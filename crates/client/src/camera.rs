// ==========================================================================
// Camera setup and camera follow system
// 2.5D perspective: Camera2d + PerspectiveProjection swap for true tilt.
// If sprites don't render, set USE_PERSPECTIVE = false for fallback.
// ==========================================================================

use bevy::prelude::*;

use lightyear::prelude::client::*;

use bombergame_shared::components::*;
use bombergame_shared::config::*;
use bombergame_shared::protocol::*;

use crate::components::*;

// ===========================================================================
// Perspective camera constants
// ===========================================================================

/// Set to false to use orthographic fallback with Y-compression + entity depth scaling.
pub const USE_PERSPECTIVE: bool = true;

// --- Perspective mode constants ---
/// Camera height above the game plane (Z position).
pub const CAMERA_HEIGHT: f32 = 420.0;
/// Camera offset south of the player (negative = behind/south).
pub const CAMERA_Y_OFFSET: f32 = -260.0;
/// Camera look-ahead distance north of the player.
pub const CAMERA_LOOK_AHEAD: f32 = 120.0;
/// Perspective field of view in radians (~48°).
pub const CAMERA_FOV: f32 = 0.85;

// --- Orthographic fallback constants ---
/// Y-axis compression for orthographic fallback.
pub const ORTHO_Y_RATIO: f32 = 0.60;
/// Camera look-ahead in tiles (player at bottom 35% of screen).
pub const ORTHO_LOOK_AHEAD_TILES: f32 = 4.0;

// ===========================================================================
// Camera setup
// ===========================================================================

pub fn setup_camera(mut commands: Commands) {
    let map_w = CLASSIC_MAP_WIDTH as f32 * TILE_SIZE;
    let map_h = CLASSIC_MAP_HEIGHT as f32 * TILE_SIZE;
    let start_x = map_w * 0.5;
    let start_y = map_h * 0.5;

    if USE_PERSPECTIVE {
        // Perspective camera: swap OrthographicProjection → PerspectiveProjection
        // Camera2d marker keeps sprites in the 2D render pipeline.
        let cam = commands.spawn((
            Camera2d,
            Transform::from_xyz(start_x, start_y + CAMERA_Y_OFFSET, CAMERA_HEIGHT)
                .looking_at(
                    Vec3::new(start_x, start_y + CAMERA_LOOK_AHEAD, 0.0),
                    Vec3::Y,
                ),
        )).id();
        commands.entity(cam).remove::<OrthographicProjection>();
        commands.entity(cam).insert(PerspectiveProjection {
            fov: CAMERA_FOV,
            near: 1.0,
            far: 5000.0,
            ..default()
        });
    } else {
        // Orthographic fallback with aggressive Y-compression + look-ahead
        let visible_tiles_wide = 20.0;
        let scale_x = (visible_tiles_wide * TILE_SIZE) / 1280.0;
        let scale_y = scale_x / ORTHO_Y_RATIO;
        commands.spawn((
            Camera2d,
            Transform {
                translation: Vec3::new(start_x, start_y, 0.0),
                scale: Vec3::new(scale_x, scale_y, 1.0),
                ..default()
            },
        ));
    }
}

// ===========================================================================
// Camera follow
// ===========================================================================

pub fn camera_follow_system(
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
            if let Some((ptf, _)) = predicted_players.iter().next() {
                ptf.translation.truncate()
            } else {
                return;
            }
        }
    };

    let map_w = CLASSIC_MAP_WIDTH as f32 * TILE_SIZE;
    let map_h = CLASSIC_MAP_HEIGHT as f32 * TILE_SIZE;

    if USE_PERSPECTIVE {
        // Perspective mode: position camera behind + above, looking at player area
        let current_look = Vec2::new(
            cam_tf.translation.x,
            cam_tf.translation.y - CAMERA_Y_OFFSET,
        );
        let new_look = current_look.lerp(target, CAMERA_LERP_SPEED * dt);

        let margin_x = TILE_SIZE * 8.0;
        let margin_y = TILE_SIZE * 6.0;
        let cx = new_look.x.clamp(margin_x, map_w - margin_x);
        let cy = new_look.y.clamp(margin_y, map_h - margin_y);

        let cam_pos = Vec3::new(cx, cy + CAMERA_Y_OFFSET, CAMERA_HEIGHT);
        let look_at = Vec3::new(cx, cy + CAMERA_LOOK_AHEAD, 0.0);
        *cam_tf = Transform::from_translation(cam_pos).looking_at(look_at, Vec3::Y);
    } else {
        // Orthographic fallback: standard 2D follow with look-ahead offset
        let look_ahead = Vec2::new(0.0, TILE_SIZE * ORTHO_LOOK_AHEAD_TILES);
        let offset_target = target + look_ahead;
        let current = cam_tf.translation.truncate();
        let new_pos = current.lerp(offset_target, CAMERA_LERP_SPEED * dt);

        let half_view_w = 1280.0 * cam_tf.scale.x * 0.5;
        let half_view_h = 960.0 * cam_tf.scale.y * 0.5;
        let min_x = half_view_w;
        let max_x = (map_w - half_view_w).max(min_x);
        let min_y = half_view_h;
        let max_y = (map_h - half_view_h).max(min_y);

        cam_tf.translation.x = new_pos.x.clamp(min_x, max_x);
        cam_tf.translation.y = new_pos.y.clamp(min_y, max_y);
    }
}
