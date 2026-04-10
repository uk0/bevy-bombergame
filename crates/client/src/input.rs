// ==========================================================================
// Player input handling, bomb press capture, buffer client input, pause
// ==========================================================================

use bevy::prelude::*;

use lightyear::prelude::client::*;

use bombergame_shared::{
    bomb::Bomb,
    components::*,
    config::*,
    player::{Player, PlayerStats},
    protocol::*,
};

use crate::assets::{GameMaterials, GameMeshes, SfxAssets};
use crate::camera::SpringArm;
use crate::components::*;
use crate::rendering::grid_to_3d;

// ===========================================================================
// Player input (SinglePlayer)
// ===========================================================================

pub fn player_input(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<State<GameMode>>,
    sfx: Option<Res<SfxAssets>>,
    arm: Option<Res<SpringArm>>,
    mut players: Query<(
        &mut Player,
        &mut PlayerStats,
        &GridPosition,
        &mut MovementState,
    ), With<LocalPlayerMarker>>,
    map: Option<Res<MapResource>>,
    bombs_q: Query<(&GridPosition, &Bomb), With<BombSprite>>,
    mut commands: Commands,
    mats: Option<Res<GameMaterials>>,
    game_meshes: Option<Res<GameMeshes>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }
    let map = match map {
        Some(m) => m,
        None => return,
    };

    let Ok((mut player, mut stats, gp, mut mv)) = players.get_single_mut() else {
        return;
    };

    if !player.alive || mv.moving {
        return;
    }

    // Raw WASD input in camera-relative space
    let raw_x = if keys.pressed(KeyCode::KeyD) { 1.0f32 }
                else if keys.pressed(KeyCode::KeyA) { -1.0 }
                else { 0.0 };
    let raw_y = if keys.pressed(KeyCode::KeyW) { 1.0f32 }
                else if keys.pressed(KeyCode::KeyS) { -1.0 }
                else { 0.0 };

    // Rotate input by camera yaw so WASD follows camera orientation
    let yaw = arm.as_ref().map(|a| a.yaw).unwrap_or(0.0);
    let cos_y = yaw.cos();
    let sin_y = yaw.sin();

    // Camera forward in game grid: (-sin(yaw), cos(yaw))
    // Camera right  in game grid: ( cos(yaw), sin(yaw))
    // Movement = raw_x * right + raw_y * forward
    let world_x = raw_x * cos_y - raw_y * sin_y;
    let world_y = raw_x * sin_y + raw_y * cos_y;

    // Snap to nearest cardinal direction
    let (dx, dy): (i32, i32) = if world_x.abs() < 0.01 && world_y.abs() < 0.01 {
        (0, 0)
    } else if world_x.abs() > world_y.abs() {
        if world_x > 0.0 { (1, 0) } else { (-1, 0) }
    } else {
        if world_y > 0.0 { (0, 1) } else { (0, -1) }
    };

    if dx != 0 || dy != 0 {
        let nx = (gp.x as i32 + dx) as u16;
        let ny = (gp.y as i32 + dy) as u16;

        if dx > 0 { player.direction = Direction::Right; }
        else if dx < 0 { player.direction = Direction::Left; }
        else if dy > 0 { player.direction = Direction::Up; }
        else if dy < 0 { player.direction = Direction::Down; }

        let bomb_at_target = bombs_q.iter().any(|(bp, _)| bp.x == nx && bp.y == ny);
        if map.0.is_walkable(nx, ny) && !(bomb_at_target && !stats.is_ghost) {
            // Target is in pixel coords (same as shared game logic)
            mv.target = Vec2::new(nx as f32 * TILE_SIZE, ny as f32 * TILE_SIZE);
            mv.moving = true;
        }
    }

    if keys.just_pressed(KeyCode::Space) && stats.can_place_bomb() {
        let bomb_at_player = bombs_q.iter().any(|(bp, _)| bp.x == gp.x && bp.y == gp.y);
        if bomb_at_player {
            return;
        }
        let mats = match mats.as_deref() {
            Some(m) => m,
            None => return,
        };
        let game_meshes = match game_meshes.as_deref() {
            Some(m) => m,
            None => return,
        };
        stats.bombs_placed += 1;
        if let Some(ref sfx) = sfx {
            commands.spawn(AudioPlayer::new(sfx.bomb_place.clone()));
        }
        let range = stats.bomb_range;
        let remote = stats.remote_bomb;
        let pos_3d = grid_to_3d(gp.x, gp.y, 0.3);
        commands.spawn((
            BombSprite,
            Bomb::new(player.id, range, remote),
            GridPosition::new(gp.x, gp.y),
            Mesh3d(game_meshes.bomb_sphere.clone()),
            MeshMaterial3d(mats.bomb.clone()),
            Transform::from_translation(pos_3d),
        ));
    }
}

// ===========================================================================
// Multiplayer: capture bomb press and buffer client input
// ===========================================================================

pub fn capture_bomb_press(
    keys: Res<ButtonInput<KeyCode>>,
    mut pending: ResMut<PendingBombPress>,
) {
    if keys.just_pressed(KeyCode::Space) {
        pending.0 = true;
    }
}

pub fn buffer_client_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut pending_bomb: ResMut<PendingBombPress>,
    arm: Option<Res<SpringArm>>,
    mut input_q: Query<&mut lightyear::inputs::native::ActionState<PlayerInput>, With<Predicted>>,
) {
    let bomb = pending_bomb.0;
    if bomb {
        pending_bomb.0 = false;
    }

    // Raw WASD
    let raw_x = if keys.pressed(KeyCode::KeyD) { 1.0f32 }
                else if keys.pressed(KeyCode::KeyA) { -1.0 }
                else { 0.0 };
    let raw_y = if keys.pressed(KeyCode::KeyW) { 1.0f32 }
                else if keys.pressed(KeyCode::KeyS) { -1.0 }
                else { 0.0 };

    let any_move = raw_x.abs() > 0.01 || raw_y.abs() > 0.01;

    // Rotate by camera yaw
    let yaw = arm.as_ref().map(|a| a.yaw).unwrap_or(0.0);
    let cos_y = yaw.cos();
    let sin_y = yaw.sin();
    let world_x = raw_x * cos_y - raw_y * sin_y;
    let world_y = raw_x * sin_y + raw_y * cos_y;

    // Map to MoveDirection — directly set booleans from thresholded float
    // Use lower threshold to not miss diagonal input
    let up = world_y > 0.1;
    let down = world_y < -0.1;
    let left = world_x < -0.1;
    let right = world_x > 0.1;

    for mut action_state in &mut input_q {
        if bomb {
            action_state.value = Some(PlayerInput::PlaceBomb);
        } else if any_move {
            action_state.value = Some(PlayerInput::Move(MoveDirection {
                up, down, left, right,
            }));
        } else {
            action_state.value = Some(PlayerInput::None);
        }
    }
}

// ===========================================================================
// Pause toggle
// ===========================================================================

pub fn pause_toggle(
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<GamePhase>>,
    mode: Res<State<GameMode>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
) {
    if !keys.just_pressed(KeyCode::Escape) { return; }

    match *phase.get() {
        GamePhase::Playing => {
            if *mode.get() == GameMode::SinglePlayer {
                next_phase.set(GamePhase::Paused);
            }
        }
        GamePhase::Paused => {
            next_phase.set(GamePhase::Playing);
        }
        _ => {}
    }
}
