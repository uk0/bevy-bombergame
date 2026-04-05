use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PowerupKind {
    BombUp,
    FireUp,
    SpeedUp,
    Shield,
    MegaBomb,
    Ghost,
    RemoteBomb,
    // New powerups
    BlastPierce,   // Explosions pass through bricks (pierce)
    BigPlayer,     // Larger collision / visual size
    SpeedBoost,    // Temporary massive speed boost
    ExtraLife,     // Respawn once on death
}

impl PowerupKind {
    pub fn drop_weight(&self) -> f32 {
        match self {
            Self::BombUp => 22.0,
            Self::FireUp => 22.0,
            Self::SpeedUp => 16.0,
            Self::Shield => 8.0,
            Self::Ghost => 6.0,
            Self::RemoteBomb => 5.0,
            Self::MegaBomb => 3.0,
            Self::BlastPierce => 6.0,
            Self::BigPlayer => 4.0,
            Self::SpeedBoost => 5.0,
            Self::ExtraLife => 3.0,
        }
    }

    pub fn random(rng_val: f32) -> Self {
        let all = Self::all_with_weights();
        let total: f32 = all.iter().map(|(_, w)| w).sum();
        let mut acc = 0.0;
        let roll = rng_val * total;
        for (kind, weight) in &all {
            acc += weight;
            if roll < acc {
                return *kind;
            }
        }
        Self::BombUp
    }

    fn all_with_weights() -> Vec<(Self, f32)> {
        vec![
            (Self::BombUp, 22.0),
            (Self::FireUp, 22.0),
            (Self::SpeedUp, 16.0),
            (Self::Shield, 8.0),
            (Self::Ghost, 6.0),
            (Self::RemoteBomb, 5.0),
            (Self::MegaBomb, 3.0),
            (Self::BlastPierce, 6.0),
            (Self::BigPlayer, 4.0),
            (Self::SpeedBoost, 5.0),
            (Self::ExtraLife, 3.0),
        ]
    }

    pub fn index(&self) -> usize {
        match self {
            Self::BombUp => 0,
            Self::FireUp => 1,
            Self::SpeedUp => 2,
            Self::Shield => 3,
            Self::MegaBomb => 4,
            Self::Ghost => 5,
            Self::RemoteBomb => 6,
            Self::BlastPierce => 7,
            Self::BigPlayer => 8,
            Self::SpeedBoost => 9,
            Self::ExtraLife => 10,
        }
    }

    pub fn count() -> usize { 11 }
}

#[derive(Component, Debug, Clone)]
pub struct Powerup {
    pub kind: PowerupKind,
}

#[derive(Component, Debug)]
pub struct PowerupPickupCooldown(pub Timer);
