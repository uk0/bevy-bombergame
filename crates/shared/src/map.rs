use crate::components::{GridPosition, TileKind};
use crate::config::*;
use rand::Rng;
use rand::rngs::StdRng;
use rand::SeedableRng;
#[derive(Debug, Clone)]
pub struct GameMap {
    pub width: u16,
    pub height: u16,
    pub tiles: Vec<TileKind>,
}

impl GameMap {
    pub fn get(&self, x: u16, y: u16) -> TileKind {
        if x >= self.width || y >= self.height {
            return TileKind::Wall;
        }
        self.tiles[(y as usize) * (self.width as usize) + (x as usize)]
    }

    pub fn set(&mut self, x: u16, y: u16, kind: TileKind) {
        if x < self.width && y < self.height {
            self.tiles[(y as usize) * (self.width as usize) + (x as usize)] = kind;
        }
    }

    pub fn is_walkable(&self, x: u16, y: u16) -> bool {
        self.get(x, y) == TileKind::Empty
    }

    pub fn is_wall(&self, x: u16, y: u16) -> bool {
        self.get(x, y) == TileKind::Wall
    }

    pub fn is_brick(&self, x: u16, y: u16) -> bool {
        self.get(x, y) == TileKind::Brick
    }

    /// Generate a classic map with a random seed.
    pub fn generate_classic() -> Self {
        let seed: u64 = rand::thread_rng().gen();
        Self::generate_classic_with_seed(seed)
    }

    /// Generate a classic map deterministically from a seed.
    /// Both server and client must call this with the same seed
    /// to produce identical maps in multiplayer.
    pub fn generate_classic_with_seed(seed: u64) -> Self {
        let w = CLASSIC_MAP_WIDTH;
        let h = CLASSIC_MAP_HEIGHT;
        let mut tiles = vec![TileKind::Empty; (w as usize) * (h as usize)];
        let mut rng = StdRng::seed_from_u64(seed);

        for y in 0..h {
            for x in 0..w {
                let idx = (y as usize) * (w as usize) + (x as usize);
                if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                    tiles[idx] = TileKind::Wall;
                } else if x % 2 == 0 && y % 2 == 0 {
                    tiles[idx] = TileKind::Wall;
                } else if !Self::is_spawn_safe(x, y, w, h) && rng.gen_bool(0.7) {
                    tiles[idx] = TileKind::Brick;
                }
            }
        }

        Self { width: w, height: h, tiles }
    }

    pub fn generate_massive(seed: u64) -> Self {
        let size = MASSIVE_MAP_SIZE;
        let mut tiles = vec![TileKind::Empty; (size as usize) * (size as usize)];

        for y in 0..size {
            for x in 0..size {
                let idx = (y as usize) * (size as usize) + (x as usize);
                if x == 0 || y == 0 || x == size - 1 || y == size - 1 {
                    tiles[idx] = TileKind::Wall;
                } else if x % 2 == 0 && y % 2 == 0 {
                    tiles[idx] = TileKind::Wall;
                } else {
                    let noise_val = Self::simple_noise(x, y, seed);
                    if noise_val > 0.45 {
                        tiles[idx] = TileKind::Brick;
                    }
                }
            }
        }

        Self { width: size, height: size, tiles }
    }

    fn is_spawn_safe(x: u16, y: u16, w: u16, h: u16) -> bool {
        let corners = [
            (1u16, 1u16), (1, 2), (2, 1),
            (w - 2, 1), (w - 3, 1), (w - 2, 2),
            (1, h - 2), (1, h - 3), (2, h - 2),
            (w - 2, h - 2), (w - 3, h - 2), (w - 2, h - 3),
        ];
        corners.iter().any(|&(cx, cy)| cx == x && cy == y)
    }

    fn simple_noise(x: u16, y: u16, seed: u64) -> f32 {
        let hash = (x as u64)
            .wrapping_mul(374761393)
            .wrapping_add((y as u64).wrapping_mul(668265263))
            .wrapping_add(seed);
        let hash = hash.wrapping_mul(hash).wrapping_shr(16);
        (hash % 1000) as f32 / 1000.0
    }

    pub fn spawn_positions(&self, count: usize) -> Vec<GridPosition> {
        let seed: u64 = rand::thread_rng().gen();
        self.spawn_positions_with_seed(count, seed)
    }

    pub fn spawn_positions_with_seed(&self, count: usize, seed: u64) -> Vec<GridPosition> {
        let mut positions = Vec::new();
        let mut rng = StdRng::seed_from_u64(seed);
        let mut attempts = 0;
        let max_attempts = count * 500;

        while positions.len() < count && attempts < max_attempts {
            attempts += 1;
            // Only pick odd coordinates (avoids grid-pattern walls at even,even)
            let x = rng.gen_range(1..self.width - 1) | 1; // force odd
            let y = rng.gen_range(1..self.height - 1) | 1;
            if x >= self.width - 1 || y >= self.height - 1 { continue; }

            // Must be walkable
            if !self.is_walkable(x, y) { continue; }

            // Must have at least 2 adjacent walkable tiles (escape route)
            let mut adj_walkable = 0;
            if x > 0 && self.is_walkable(x - 1, y) { adj_walkable += 1; }
            if x + 1 < self.width && self.is_walkable(x + 1, y) { adj_walkable += 1; }
            if y > 0 && self.is_walkable(x, y - 1) { adj_walkable += 1; }
            if y + 1 < self.height && self.is_walkable(x, y + 1) { adj_walkable += 1; }
            if adj_walkable < 2 { continue; }

            // Min 8 tiles manhattan from other spawns
            let too_close = positions.iter().any(|p: &GridPosition| {
                let dx = (p.x as i32 - x as i32).unsigned_abs();
                let dy = (p.y as i32 - y as i32).unsigned_abs();
                dx + dy < 8
            });
            if too_close { continue; }

            positions.push(GridPosition::new(x, y));
        }

        // Fallback corners
        if positions.len() < count {
            for &(fx, fy) in &[(1u16, 1u16), (self.width - 2, 1), (1, self.height - 2), (self.width - 2, self.height - 2)] {
                if positions.len() >= count { break; }
                if !positions.iter().any(|p| p.x == fx && p.y == fy) {
                    positions.push(GridPosition::new(fx, fy));
                }
            }
        }
        positions
    }

    pub fn clear_spawn_area(&mut self, pos: &GridPosition) {
        // Clear the spawn tile + 2 tiles in each cardinal direction (classic bomberman L-shape)
        let clear_positions: [(i32, i32); 9] = [
            (0, 0),
            (1, 0), (2, 0), (-1, 0), (-2, 0),
            (0, 1), (0, 2), (0, -1), (0, -2),
        ];
        for (dx, dy) in &clear_positions {
            let nx = pos.x as i32 + dx;
            let ny = pos.y as i32 + dy;
            if nx > 0 && ny > 0 && (nx as u16) < self.width - 1 && (ny as u16) < self.height - 1 {
                let tile = self.get(nx as u16, ny as u16);
                if tile == TileKind::Brick {
                    self.set(nx as u16, ny as u16, TileKind::Empty);
                }
            }
        }
    }
}
