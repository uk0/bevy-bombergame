// ==========================================================================
// Spring Arm Camera — adjustable 2.5D orthographic camera.
// Scroll wheel: zoom in/out. Q/E: tilt Y-compression. R: reset.
// ==========================================================================

use bevy::prelude::*;
use bevy::input::mouse::MouseWheel;

use lightyear::prelude::client::*;

use bombergame_shared::components::*;
use bombergame_shared::config::*;
use bombergame_shared::protocol::*;

use crate::components::*;

// ===========================================================================
// Spring arm resource — runtime-adjustable camera parameters
// ===========================================================================

#[derive(Resource)]
pub struct SpringArm {
    /// Y/X ratio: lower = more tilt. Range [0.5, 1.0]. Default 0.72.
    pub y_ratio: f32,
    /// Zoom: how many tiles visible horizontally. Range [10, 40]. Default 20.
    pub zoom_tiles: f32,
    /// Look-ahead: tiles north of player to show. Range [0, 10]. Default 5.
    pub look_ahead: f32,
}

impl Default for SpringArm {
    fn default() -> Self {
        Self {
            y_ratio: 0.72,
            zoom_tiles: 15.0,
            look_ahead: 3.0,
        }
    }
}

// ===========================================================================
// Camera setup
// ===========================================================================

pub fn setup_camera(mut commands: Commands) {
    let map_w = CLASSIC_MAP_WIDTH as f32 * TILE_SIZE;
    let map_h = CLASSIC_MAP_HEIGHT as f32 * TILE_SIZE;

    let arm = SpringArm::default();
    let scale_x = (arm.zoom_tiles * TILE_SIZE) / 1280.0;
    let scale_y = scale_x / arm.y_ratio;

    commands.spawn((
        Camera2d,
        Transform {
            translation: Vec3::new(map_w * 0.5, map_h * 0.5, 0.0),
            scale: Vec3::new(scale_x, scale_y, 1.0),
            ..default()
        },
    ));
    commands.insert_resource(arm);
}

// ===========================================================================
// Spring arm input — scroll wheel zoom, Q/E tilt, R reset
// ===========================================================================

pub fn spring_arm_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut scroll: EventReader<MouseWheel>,
    mut arm: ResMut<SpringArm>,
    mut camera: Query<&mut Transform, With<Camera2d>>,
) {
    let Ok(mut cam_tf) = camera.get_single_mut() else { return };
    let mut changed = false;

    // Scroll wheel: zoom
    for ev in scroll.read() {
        arm.zoom_tiles = (arm.zoom_tiles - ev.y * 2.0).clamp(10.0, 40.0);
        changed = true;
    }

    // Q: more tilt (flatten), E: less tilt (upright)
    if keys.pressed(KeyCode::KeyQ) {
        arm.y_ratio = (arm.y_ratio - 0.005).clamp(0.50, 1.0);
        changed = true;
    }
    if keys.pressed(KeyCode::KeyE) {
        arm.y_ratio = (arm.y_ratio + 0.005).clamp(0.50, 1.0);
        changed = true;
    }

    // R: reset to defaults
    if keys.just_pressed(KeyCode::KeyR) {
        *arm = SpringArm::default();
        changed = true;
    }

    // Apply scale changes
    if changed {
        let scale_x = (arm.zoom_tiles * TILE_SIZE) / 1280.0;
        let scale_y = scale_x / arm.y_ratio;
        cam_tf.scale = Vec3::new(scale_x, scale_y, 1.0);
    }
}

// ===========================================================================
// Camera follow with look-ahead
// ===========================================================================

pub fn camera_follow_system(
    time: Res<Time>,
    mode: Res<State<GameMode>>,
    arm: Res<SpringArm>,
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
    let look_ahead = Vec2::new(0.0, TILE_SIZE * arm.look_ahead);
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
