// ==========================================================================
// Player input handling, bomb press capture, buffer client input, pause
// ==========================================================================

use bevy::prelude::*;
use bevy::sprite::Anchor;

use lightyear::prelude::client::*;

use bombergame_shared::{
    bomb::Bomb,
    components::*,
    config::*,
    player::{Player, PlayerStats},
    protocol::*,
};

use crate::assets::{SfxAssets, SpriteAssets};
use crate::components::*;

// ===========================================================================
// Player input (SinglePlayer)
// ===========================================================================

pub fn player_input(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<State<GameMode>>,
    sfx: Option<Res<SfxAssets>>,
    mut players: Query<(
        &mut Player,
        &mut PlayerStats,
        &GridPosition,
        &mut MovementState,
    ), With<LocalPlayerMarker>>,
    map: Option<Res<MapResource>>,
    bombs_q: Query<(&GridPosition, &Bomb), With<BombSprite>>,
    mut commands: Commands,
    sprites: Option<Res<SpriteAssets>>,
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

    // Remote bomb detonation: press E or R to detonate all owned bombs
    if stats.remote_bomb && (keys.just_pressed(KeyCode::KeyE) || keys.just_pressed(KeyCode::KeyR)) {
        // We can't mutate bombs_q here since it's an immutable borrow,
        // so we collect entity IDs and handle detonation via commands.
        // Actually we need a mutable query for this — handled in a dedicated system below.
    }

    let mut dx: i32 = 0;
    let mut dy: i32 = 0;

    if keys.pressed(KeyCode::KeyW) { dy = 1; }
    else if keys.pressed(KeyCode::KeyS) { dy = -1; }
    else if keys.pressed(KeyCode::KeyA) { dx = -1; }
    else if keys.pressed(KeyCode::KeyD) { dx = 1; }

    if dx != 0 || dy != 0 {
        let nx = (gp.x as i32 + dx) as u16;
        let ny = (gp.y as i32 + dy) as u16;

        if dx > 0 { player.direction = Direction::Right; }
        else if dx < 0 { player.direction = Direction::Left; }
        else if dy > 0 { player.direction = Direction::Up; }
        else if dy < 0 { player.direction = Direction::Down; }

        // Check bomb collision: non-ghost players can't walk through bombs
        let bomb_at_target = bombs_q.iter().any(|(bp, _)| bp.x == nx && bp.y == ny);
        if map.0.is_walkable(nx, ny) && !(bomb_at_target && !stats.is_ghost) {
            mv.target = Vec2::new(nx as f32 * TILE_SIZE, ny as f32 * TILE_SIZE);
            mv.moving = true;
        }
    }

    if keys.just_pressed(KeyCode::Space) && stats.can_place_bomb() {
        // Prevent bomb stacking: don't place if a bomb already exists at this tile
        let bomb_at_player = bombs_q.iter().any(|(bp, _)| bp.x == gp.x && bp.y == gp.y);
        if bomb_at_player {
            return;
        }
        let sprites = match sprites.as_deref() {
            Some(s) => s,
            None => return,
        };
        stats.bombs_placed += 1;
        if let Some(ref sfx) = sfx {
            commands.spawn(AudioPlayer::new(sfx.bomb_place.clone()));
        }
        let range = stats.bomb_range;
        let remote = stats.remote_bomb;
        commands.spawn((
            BombSprite,
            Bomb::new(player.id, range, remote),
            GridPosition::new(gp.x, gp.y),
            YSorted { base_layer: 1.0 },
            Sprite {
                image: sprites.bomb.clone(),
                texture_atlas: Some(TextureAtlas {
                    layout: sprites.bomb_layout.clone(),
                    index: 0,
                }),
                anchor: Anchor::Center,
                ..default()
            },
            Transform {
                translation: Vec3::new(
                    gp.x as f32 * TILE_SIZE + TILE_SIZE * 0.5,
                    gp.y as f32 * TILE_SIZE + TILE_SIZE * 0.5,
                    2.0,
                ),
                scale: Vec3::new(1.05, 0.80, 1.0),
                ..default()
            },
            SpriteAnimation {
                first_frame: 0,
                frame_count: 3,
                timer: Timer::from_seconds(1.0 / ANIM_FPS, TimerMode::Repeating),
            },
        ));
    }
}

// ===========================================================================
// Multiplayer: capture bomb press and buffer client input
// ===========================================================================

/// Runs at render framerate to capture Space press (bomb) so FixedPreUpdate doesn't miss it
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
    mut input_q: Query<&mut lightyear::inputs::native::ActionState<PlayerInput>, With<Predicted>>,
) {
    let bomb = pending_bomb.0;
    if bomb {
        pending_bomb.0 = false; // consume
    }

    let up = keys.pressed(KeyCode::KeyW);
    let down = keys.pressed(KeyCode::KeyS);
    let left = keys.pressed(KeyCode::KeyA);
    let right = keys.pressed(KeyCode::KeyD);

    for mut action_state in &mut input_q {
        if bomb {
            action_state.value = Some(PlayerInput::PlaceBomb);
        } else if up || down || left || right {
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
