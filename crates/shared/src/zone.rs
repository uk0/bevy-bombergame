use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use crate::config::MASSIVE_MAP_SIZE;

#[derive(Resource, Debug, Clone, Serialize, Deserialize)]
pub struct ShrinkingZone {
    pub center_x: f32,
    pub center_y: f32,
    pub current_radius: f32,
    pub target_radius: f32,
    pub shrink_speed: f32,
    pub damage_per_sec: f32,
    pub phase: u8,
    pub timer: f32,
}

impl Default for ShrinkingZone {
    fn default() -> Self {
        let half = MASSIVE_MAP_SIZE as f32 / 2.0;
        Self {
            center_x: half,
            center_y: half,
            current_radius: half,
            target_radius: half,
            shrink_speed: 0.0,
            damage_per_sec: 1.0,
            phase: 0,
            timer: 0.0,
        }
    }
}

const PHASES: [(f32, f32, f32); 5] = [
    // (duration_secs, target_radius_fraction, damage_per_sec)
    (60.0, 0.70, 1.0),
    (60.0, 0.40, 1.5),
    (60.0, 0.20, 2.0),
    (60.0, 0.08, 3.0),
    (60.0, 0.015, 5.0),
];

impl ShrinkingZone {
    pub fn tick(&mut self, dt: f32) {
        self.timer += dt;

        let phase_idx = self.phase as usize;
        if phase_idx >= PHASES.len() {
            return;
        }

        let (duration, target_frac, dmg) = PHASES[phase_idx];
        let half = MASSIVE_MAP_SIZE as f32 / 2.0;
        self.target_radius = half * target_frac;
        self.damage_per_sec = dmg;

        if self.timer >= duration {
            self.timer = 0.0;
            self.phase += 1;
            self.current_radius = self.target_radius;
        } else {
            let t = self.timer / duration;
            let start_radius = if phase_idx == 0 {
                half
            } else {
                half * PHASES[phase_idx - 1].1
            };
            self.current_radius = start_radius + (self.target_radius - start_radius) * t;
        }
    }

    pub fn is_outside(&self, tile_x: u16, tile_y: u16) -> bool {
        let dx = tile_x as f32 - self.center_x;
        let dy = tile_y as f32 - self.center_y;
        let dist = (dx * dx + dy * dy).sqrt();
        dist > self.current_radius
    }

    pub fn distance_outside(&self, tile_x: u16, tile_y: u16) -> f32 {
        let dx = tile_x as f32 - self.center_x;
        let dy = tile_y as f32 - self.center_y;
        let dist = (dx * dx + dy * dy).sqrt();
        (dist - self.current_radius).max(0.0)
    }

    /// Calculate zone damage at a tile position, capping the distance multiplier
    /// to prevent instant death at the edges.
    pub fn damage_at(&self, tile_x: u16, tile_y: u16, dt: f32) -> f32 {
        let dist = self.distance_outside(tile_x, tile_y);
        if dist <= 0.0 {
            return 0.0;
        }
        // Cap distance factor to prevent instant death
        let dist_factor = (dist / 10.0).min(3.0);
        self.damage_per_sec * dt * (1.0 + dist_factor)
    }
}
