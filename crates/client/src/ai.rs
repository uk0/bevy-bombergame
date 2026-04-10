// ==========================================================================
// AI bot system (SinglePlayer) — 3D version
// ==========================================================================

use bevy::prelude::*;
use rand::Rng;

use bombergame_shared::{
    bomb::Bomb,
    components::*,
    config::*,
    player::{Player, PlayerStats},
};

use crate::assets::{GameMaterials, GameMeshes};
use crate::components::*;
use crate::rendering::grid_to_3d;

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

    let mut rng = rand::thread_rng();

    for (mut player, mut stats, gp, mut mv, _tf, _bot) in &mut bots {
        if !player.alive || mv.moving {
            continue;
        }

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
                // Movement target in pixel coords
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
            let bomb_at_bot = bombs_q.iter().any(|(bp, _)| bp.x == my_x && bp.y == my_y);
            if !bomb_at_bot {
                if let (Some(mats), Some(game_meshes)) = (mats.as_deref(), game_meshes.as_deref()) {
                    stats.bombs_placed += 1;
                    let range = stats.bomb_range;
                    let remote = stats.remote_bomb;
                    let pos_3d = grid_to_3d(my_x, my_y, 0.3);
                    commands.spawn((
                        BombSprite,
                        Bomb::new(player.id, range, remote),
                        GridPosition::new(my_x, my_y),
                        Mesh3d(game_meshes.bomb_sphere.clone()),
                        MeshMaterial3d(mats.bomb.clone()),
                        Transform::from_translation(pos_3d),
                    ));
                }
            }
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
