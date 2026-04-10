// ==========================================================================
// Camera setup and camera follow system
// ==========================================================================

use bevy::prelude::*;

use lightyear::prelude::client::*;

use bombergame_shared::components::*;
use bombergame_shared::config::*;
use bombergame_shared::protocol::*;

use crate::components::*;

// ===========================================================================
// Camera setup
// ===========================================================================

pub fn setup_camera(mut commands: Commands) {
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
