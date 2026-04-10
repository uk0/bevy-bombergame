// ==========================================================================
// AI bot system (SinglePlayer)
// ==========================================================================

use bevy::prelude::*;
use bevy::sprite::Anchor;
use rand::Rng;

use bombergame_shared::{
    bomb::Bomb,
    components::*,
    config::*,
    player::{Player, PlayerStats},
};

use crate::assets::SpriteAssets;
use crate::components::*;

// ===========================================================================
// AI Bot system
// ===========================================================================

pub fn ai_bot_system(
    _time: Res<Time>,
    mode: Res<State<GameMode>>,
    map: Option<Res<MapResource>>,
    mut bots: Query<(
        &mut Player,
        &mut PlayerStats,
        &mut GridPosition,
        &mut MovementState,
        &mut Transform,
        &AiBot,
    )>,
    all_players: Query<(&GridPosition, &Player), (Without<AiBot>, Without<BombSprite>)>,
    bombs_q: Query<(&GridPosition, &Bomb), (With<BombSprite>, Without<AiBot>, Without<Player>)>,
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

    let mut rng = rand::thread_rng();

    for (mut player, mut stats, gp, mut mv, _tf, _bot) in &mut bots {
        if !player.alive || mv.moving {
            continue;
        }

        // Only act ~30% of frames to slow bots down
        if rng.gen::<f32>() > 0.15 {
            continue;
        }

        let my_x = gp.x;
        let my_y = gp.y;

        // Check danger from bombs
        let mut in_danger = false;
        for (bomb_gp, _) in &bombs_q {
            let dist = (bomb_gp.x as i32 - my_x as i32).unsigned_abs()
                + (bomb_gp.y as i32 - my_y as i32).unsigned_abs();
            if dist <= 3 {
                in_danger = true;
                break;
            }
        }

        let dirs: [(i32, i32); 4] = [(0, 1), (0, -1), (1, 0), (-1, 0)];

        if in_danger {
            // Try to flee
            let mut safe_dirs = Vec::new();
            for (ddx, ddy) in &dirs {
                let nx = my_x as i32 + ddx;
                let ny = my_y as i32 + ddy;
                if nx > 0 && ny > 0 {
                    let (ux, uy) = (nx as u16, ny as u16);
                    let bomb_there = bombs_q.iter().any(|(bp, _)| bp.x == ux && bp.y == uy);
                    if map.0.is_walkable(ux, uy) && !bomb_there {
                        safe_dirs.push((*ddx, *ddy));
                    }
                }
            }
            if !safe_dirs.is_empty() {
                let (ddx, ddy) = safe_dirs[rng.gen_range(0..safe_dirs.len())];
                let nx = (my_x as i32 + ddx) as u16;
                let ny = (my_y as i32 + ddy) as u16;
                mv.target = Vec2::new(nx as f32 * TILE_SIZE, ny as f32 * TILE_SIZE);
                mv.moving = true;
                update_bot_direction(&mut player, ddx, ddy);
            }
            continue;
        }

        // Check if near enemy -> place bomb
        let mut near_enemy = false;
        for (other_gp, other_p) in &all_players {
            if other_p.id == player.id || !other_p.alive { continue; }
            let dist = (other_gp.x as i32 - my_x as i32).unsigned_abs()
                + (other_gp.y as i32 - my_y as i32).unsigned_abs();
            if dist <= 3 { near_enemy = true; break; }
        }

        if near_enemy && stats.can_place_bomb() && rng.gen_bool(0.3) {
            // Prevent bomb stacking
            let bomb_at_bot = bombs_q.iter().any(|(bp, _)| bp.x == my_x && bp.y == my_y);
            if !bomb_at_bot {
            if let Some(sprites) = sprites.as_deref() {
                stats.bombs_placed += 1;
                let range = stats.bomb_range;
                let remote = stats.remote_bomb;
                commands.spawn((
                    BombSprite,
                    Bomb::new(player.id, range, remote),
                    GridPosition::new(my_x, my_y),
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
                            my_x as f32 * TILE_SIZE + TILE_SIZE * 0.5,
                            my_y as f32 * TILE_SIZE + TILE_SIZE * 0.5,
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
            } // end bomb_at_bot check
            continue;
        }

        // Random movement
        let mut walkable = Vec::new();
        for (ddx, ddy) in &dirs {
            let nx = my_x as i32 + ddx;
            let ny = my_y as i32 + ddy;
            if nx > 0 && ny > 0 {
                let (ux, uy) = (nx as u16, ny as u16);
                let bomb_there = bombs_q.iter().any(|(bp, _)| bp.x == ux && bp.y == uy);
                if map.0.is_walkable(ux, uy) && !bomb_there {
                    walkable.push((*ddx, *ddy));
                }
            }
        }
        if !walkable.is_empty() {
            let (ddx, ddy) = walkable[rng.gen_range(0..walkable.len())];
            let nx = (my_x as i32 + ddx) as u16;
            let ny = (my_y as i32 + ddy) as u16;
            mv.target = Vec2::new(nx as f32 * TILE_SIZE, ny as f32 * TILE_SIZE);
            mv.moving = true;
            update_bot_direction(&mut player, ddx, ddy);
        }
    }
}

fn update_bot_direction(player: &mut Player, dx: i32, dy: i32) {
    if dx > 0 { player.direction = Direction::Right; }
    else if dx < 0 { player.direction = Direction::Left; }
    else if dy > 0 { player.direction = Direction::Up; }
    else if dy < 0 { player.direction = Direction::Down; }
}
