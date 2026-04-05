use bevy::prelude::*;
use crate::components::{PlayerId, Direction};
use crate::config::*;

/// Tracks temporary powerup effects with timers
#[derive(Component, Debug, Clone)]
pub struct TempEffects {
    pub ghost_timer: Option<Timer>,
    pub speed_boost_timer: Option<Timer>,
    pub big_player_timer: Option<Timer>,
    pub base_speed: f32,
}

impl Default for TempEffects {
    fn default() -> Self {
        Self {
            ghost_timer: None,
            speed_boost_timer: None,
            big_player_timer: None,
            base_speed: DEFAULT_SPEED,
        }
    }
}

#[derive(Component, Debug, Clone)]
pub struct Player {
    pub id: PlayerId,
    pub direction: Direction,
    pub alive: bool,
}

#[derive(Component, Debug, Clone)]
pub struct PlayerStats {
    pub bomb_count: u8,
    pub bomb_range: u8,
    pub speed: f32,
    pub has_shield: bool,
    pub is_ghost: bool,
    pub remote_bomb: bool,
    pub blast_pierce: bool,
    pub extra_life: bool,
    pub bombs_placed: u8,
    pub score: u32,
}

impl Default for PlayerStats {
    fn default() -> Self {
        Self {
            bomb_count: DEFAULT_BOMB_COUNT,
            bomb_range: DEFAULT_BOMB_RANGE,
            speed: DEFAULT_SPEED,
            has_shield: false,
            is_ghost: false,
            remote_bomb: false,
            blast_pierce: false,
            extra_life: false,
            bombs_placed: 0,
            score: 0,
        }
    }
}

/// Points awarded for various actions
pub const SCORE_KILL: u32 = 200;
pub const SCORE_BRICK: u32 = 10;
pub const SCORE_POWERUP: u32 = 50;
pub const SCORE_WIN_ROUND: u32 = 300;
pub const SCORE_TO_WIN: u32 = 1000;

impl PlayerStats {
    pub fn can_place_bomb(&self) -> bool {
        self.bombs_placed < self.bomb_count
    }

    pub fn apply_powerup(&mut self, kind: crate::powerup::PowerupKind) {
        use crate::powerup::PowerupKind;
        self.score += SCORE_POWERUP;
        match kind {
            PowerupKind::BombUp => {
                self.bomb_count = (self.bomb_count + 1).min(MAX_BOMB_COUNT);
            }
            PowerupKind::FireUp => {
                self.bomb_range = (self.bomb_range + 1).min(MAX_BOMB_RANGE);
            }
            PowerupKind::SpeedUp => {
                self.speed = (self.speed + 15.0).min(MAX_SPEED);
            }
            PowerupKind::Shield => {
                self.has_shield = true;
            }
            PowerupKind::Ghost => {
                self.is_ghost = true;
                // Timer is set via TempEffects externally
            }
            PowerupKind::RemoteBomb => {
                self.remote_bomb = true;
            }
            PowerupKind::MegaBomb => {
                self.bomb_range = MAX_BOMB_RANGE;
            }
            PowerupKind::BlastPierce => {
                self.blast_pierce = true;
            }
            PowerupKind::BigPlayer => {
                // Timer is set via TempEffects externally
            }
            PowerupKind::SpeedBoost => {
                // base_speed saved via TempEffects externally
                self.speed = MAX_SPEED;
            }
            PowerupKind::ExtraLife => {
                self.extra_life = true;
            }
        }
    }

    /// Apply a powerup and set corresponding temporary effect timers.
    pub fn apply_powerup_with_effects(
        &mut self,
        kind: crate::powerup::PowerupKind,
        effects: &mut TempEffects,
    ) {
        use crate::powerup::PowerupKind;
        match kind {
            PowerupKind::Ghost => {
                effects.ghost_timer =
                    Some(Timer::from_seconds(5.0, TimerMode::Once));
            }
            PowerupKind::SpeedBoost => {
                effects.base_speed = self.speed;
                effects.speed_boost_timer =
                    Some(Timer::from_seconds(8.0, TimerMode::Once));
            }
            PowerupKind::BigPlayer => {
                effects.big_player_timer =
                    Some(Timer::from_seconds(10.0, TimerMode::Once));
            }
            _ => {}
        }
        self.apply_powerup(kind);
    }

    /// Tick temporary effect timers and revert effects when they expire.
    pub fn tick_temp_effects(&mut self, effects: &mut TempEffects, dt: f32) {
        let delta = std::time::Duration::from_secs_f32(dt);

        if let Some(ref mut timer) = effects.ghost_timer {
            timer.tick(delta);
            if timer.finished() {
                self.is_ghost = false;
                effects.ghost_timer = None;
            }
        }

        if let Some(ref mut timer) = effects.speed_boost_timer {
            timer.tick(delta);
            if timer.finished() {
                self.speed = effects.base_speed;
                effects.speed_boost_timer = None;
            }
        }

        if let Some(ref mut timer) = effects.big_player_timer {
            timer.tick(delta);
            if timer.finished() {
                effects.big_player_timer = None;
            }
        }
    }
}
