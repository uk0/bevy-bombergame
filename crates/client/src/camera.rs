// ==========================================================================
// 3D Spring Arm Camera — adjustable perspective camera.
// Scroll wheel: zoom (distance). Q/E: yaw rotate. R: reset.
// Directional sun light + ambient light.
// ==========================================================================

use bevy::prelude::*;
use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::pbr::{CascadeShadowConfigBuilder, DistanceFog, FogFalloff};

use lightyear::prelude::client::*;

use bombergame_shared::components::*;
use bombergame_shared::protocol::*;

use crate::components::*;

// ===========================================================================
// Spring arm resource — runtime-adjustable 3D camera parameters
// ===========================================================================

#[derive(Resource)]
pub struct SpringArm {
    /// Distance from target (world units). Range [8, 40]. Default 15.
    pub distance: f32,
    /// Vertical angle in radians (negative = looking down). Default -0.9 (~50 deg down).
    pub pitch: f32,
    /// Horizontal angle in radians. Default 0.0 (looking north/negative Z).
    pub yaw: f32,
    /// Offset from player position (world units).
    pub target_offset: Vec3,
}

impl Default for SpringArm {
    fn default() -> Self {
        Self {
            distance: 12.0,
            pitch: -1.0,
            yaw: 0.0,
            target_offset: Vec3::new(0.0, 2.0, 0.0),
        }
    }
}

/// Marker for the main 3D game camera (distinct from UI cameras).
#[derive(Component)]
pub struct GameCamera;

// ===========================================================================
// Camera + lighting setup
// ===========================================================================

pub fn setup_camera(mut commands: Commands) {
    // 3D perspective camera with atmospheric fog + MSAA disabled for perf
    commands.spawn((
        GameCamera,
        Camera3d::default(),
        Msaa::Off,
        DistanceFog {
            color: Color::srgba(0.15, 0.15, 0.2, 1.0),
            falloff: FogFalloff::Linear {
                start: 20.0,
                end: 50.0,
            },
            ..default()
        },
        Transform::from_xyz(0.0, 15.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(SpringArm::default());

    // Directional sun light with optimized shadow cascades
    commands.spawn((
        DirectionalLight {
            illuminance: 12000.0,
            shadows_enabled: true,
            shadow_depth_bias: 0.02,
            shadow_normal_bias: 1.0,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.8, 0.3, 0.0)),
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 30.0,
            ..default()
        }.build(),
    ));

    // Ambient light
    commands.insert_resource(AmbientLight {
        color: Color::srgb(0.9, 0.85, 0.8),
        brightness: 300.0,
    });
}

// ===========================================================================
// Spring arm input — scroll wheel zoom, Q/E yaw, R reset
// ===========================================================================

pub fn spring_arm_input(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut scroll: EventReader<MouseWheel>,
    mut motion: EventReader<MouseMotion>,
    mut arm: ResMut<SpringArm>,
) {
    // Scroll wheel: zoom
    for ev in scroll.read() {
        arm.distance = (arm.distance - ev.y * 1.5).clamp(8.0, 40.0);
    }

    // Right mouse button drag: yaw + pitch rotation
    if buttons.pressed(MouseButton::Right) {
        for ev in motion.read() {
            arm.yaw -= ev.delta.x * 0.005;
            arm.pitch = (arm.pitch - ev.delta.y * 0.005).clamp(-1.5, -0.3);
        }
    } else {
        // Drain unused mouse motion events to prevent accumulation
        motion.read().last();
    }

    // Q: rotate left, E: rotate right
    if keys.pressed(KeyCode::KeyQ) {
        arm.yaw -= 0.02;
    }
    if keys.pressed(KeyCode::KeyE) {
        arm.yaw += 0.02;
    }

    // R: reset to defaults
    if keys.just_pressed(KeyCode::KeyR) {
        *arm = SpringArm::default();
    }
}

// ===========================================================================
// Camera follow with spring arm orbit
// ===========================================================================

pub fn camera_follow_system(
    time: Res<Time>,
    mode: Res<State<GameMode>>,
    arm: Res<SpringArm>,
    local_player: Query<&Transform, (With<LocalPlayerMarker>, Without<GameCamera>)>,
    predicted_players: Query<(&Transform, &NetPlayerId), (With<Predicted>, Without<GameCamera>)>,
    mut camera: Query<&mut Transform, With<GameCamera>>,
) {
    let Ok(mut cam_tf) = camera.get_single_mut() else { return };
    let dt = time.delta_secs();

    // Find the player position to follow
    let player_pos = match *mode.get() {
        GameMode::SinglePlayer => {
            if let Ok(ptf) = local_player.get_single() {
                ptf.translation
            } else {
                return;
            }
        }
        _ => {
            if let Some((ptf, _)) = predicted_players.iter().next() {
                ptf.translation
            } else {
                return;
            }
        }
    };

    // Target: player position + offset
    let target = player_pos + arm.target_offset;

    // Compute camera position from spring arm orbit
    // pitch: rotation around X axis (negative = looking down)
    // yaw: rotation around Y axis
    let cos_pitch = arm.pitch.cos();
    let sin_pitch = arm.pitch.sin();
    let cos_yaw = arm.yaw.cos();
    let sin_yaw = arm.yaw.sin();

    let offset = Vec3::new(
        arm.distance * cos_pitch * sin_yaw,
        -arm.distance * sin_pitch,
        arm.distance * cos_pitch * cos_yaw,
    );

    let desired_pos = target + offset;

    // Smooth lerp toward desired position
    let lerp_speed = CAMERA_LERP_SPEED * dt;
    let new_pos = cam_tf.translation.lerp(desired_pos, lerp_speed.min(1.0));

    cam_tf.translation = new_pos;
    // Always look at the target
    *cam_tf = cam_tf.looking_at(target, Vec3::Y);
    // Restore the smoothed position (looking_at overwrites translation)
    cam_tf.translation = new_pos;
}
