use bevy::prelude::*;
use crate::components::{PlayerId, GridPosition};
use crate::config::*;

#[derive(Component, Debug, Clone)]
pub struct Bomb {
    pub owner: PlayerId,
    pub range: u8,
    pub timer: Timer,
    pub remote: bool,
}

impl Bomb {
    pub fn new(owner: PlayerId, range: u8, remote: bool) -> Self {
        Self {
            owner,
            range,
            timer: Timer::from_seconds(BOMB_FUSE_SECS, TimerMode::Once),
            remote,
        }
    }
}

#[derive(Component, Debug, Clone)]
pub struct Explosion {
    pub owner: PlayerId,
    pub timer: Timer,
}

impl Explosion {
    pub fn new(owner: PlayerId) -> Self {
        Self {
            owner,
            timer: Timer::from_seconds(EXPLOSION_DURATION_SECS, TimerMode::Once),
        }
    }
}

pub fn explosion_tiles(
    origin: GridPosition,
    range: u8,
    pierce: bool,
    is_blocked: impl Fn(u16, u16) -> Option<bool>,
) -> Vec<GridPosition> {
    let mut tiles = vec![origin];
    let dirs: [(i32, i32); 4] = [(0, 1), (0, -1), (1, 0), (-1, 0)];

    for (dx, dy) in &dirs {
        for i in 1..=range as i32 {
            let nx = origin.x as i32 + dx * i;
            let ny = origin.y as i32 + dy * i;
            if nx < 0 || ny < 0 {
                break;
            }
            let (ux, uy) = (nx as u16, ny as u16);
            match is_blocked(ux, uy) {
                Some(true) => break, // wall: always stop
                Some(false) => {
                    // brick: add tile, continue only if pierce
                    tiles.push(GridPosition::new(ux, uy));
                    if !pierce {
                        break;
                    }
                }
                None => {
                    tiles.push(GridPosition::new(ux, uy));
                }
            }
        }
    }
    tiles
}
