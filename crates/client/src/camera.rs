// ==========================================================================
// Camera setup and follow — orthographic 2.5D with art-based perspective.
// No perspective projection (causes tile distortion/offset with 2D sprites).
// The 3/4 depth illusion comes from: tileset art (top+front faces),
// Y-compression, and camera look-ahead positioning.
// ==========================================================================

use bevy::prelude::*;

use lightyear::prelude::client::*;

use bombergame_shared::components::*;
use bombergame_shared::config::*;
use bombergame_shared::protocol::*;

use crate::components::*;

// ===========================================================================
// Orthographic 2.5D constants
// ===========================================================================

/// Y-compression ratio: vertical = 82% of horizontal.
/// Mild tilt — works WITH the 2.5D tile art (front faces), not against it.
pub const Y_RATIO: f32 = 0.78;

/// Camera look-ahead in tiles — player sits at bottom ~35% of screen.
pub const LOOK_AHEAD_TILES: f32 = 4.0;

/// How many tiles wide the viewport shows.
pub const VISIBLE_TILES_WIDE: f32 = 20.0;

// ===========================================================================
// Camera setup
// ===========================================================================

pub fn setup_camera(mut commands: Commands) {
    let map_w = CLASSIC_MAP_WIDTH as f32 * TILE_SIZE;
    let map_h = CLASSIC_MAP_HEIGHT as f32 * TILE_SIZE;

    // Mild Y-compression for tilted ground feel.
    // The tile art (32x48 with front faces) provides the main depth cue;
    // the camera compression adds the subtle ground-plane tilt.
    let scale_x = (VISIBLE_TILES_WIDE * TILE_SIZE) / 1280.0;
    let scale_y = scale_x / Y_RATIO;

    commands.spawn((
        Camera2d,
        Transform {
            translation: Vec3::new(map_w * 0.5, map_h * 0.5, 0.0),
            scale: Vec3::new(scale_x, scale_y, 1.0),
            ..default()
        },
    ));
}

// ===========================================================================
// Camera follow with look-ahead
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

    // Look-ahead: camera center is NORTH of the player
    let look_ahead = Vec2::new(0.0, TILE_SIZE * LOOK_AHEAD_TILES);
    let offset_target = target + look_ahead;
    let current = cam_tf.translation.truncate();
    let new_pos = current.lerp(offset_target, CAMERA_LERP_SPEED * dt);

    // Clamp to map boundaries
    let half_view_w = 1280.0 * cam_tf.scale.x * 0.5;
    let half_view_h = 960.0 * cam_tf.scale.y * 0.5;
    let map_w = CLASSIC_MAP_WIDTH as f32 * TILE_SIZE;
    let map_h = CLASSIC_MAP_HEIGHT as f32 * TILE_SIZE;

    let min_x = half_view_w;
    let max_x = (map_w - half_view_w).max(min_x);
    let min_y = half_view_h;
    let max_y = (map_h - half_view_h).max(min_y);

    cam_tf.translation.x = new_pos.x.clamp(min_x, max_x);
    cam_tf.translation.y = new_pos.y.clamp(min_y, max_y);
}
