// ==========================================================================
// Sprite / texture atlas loading, SpriteAssets, SfxAssets resources
// ==========================================================================

use bevy::prelude::*;
use bombergame_shared::powerup::PowerupKind;

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

#[derive(Resource)]
pub struct SpriteAssets {
    pub tileset: Handle<Image>,
    pub tileset_layout: Handle<TextureAtlasLayout>,
    pub players: Handle<Image>,
    pub players_layout: Handle<TextureAtlasLayout>,
    pub bomb: Handle<Image>,
    pub bomb_layout: Handle<TextureAtlasLayout>,
    pub explosion: Handle<Image>,
    pub explosion_layout: Handle<TextureAtlasLayout>,
    pub powerups: Handle<Image>,
    pub powerups_layout: Handle<TextureAtlasLayout>,
}

#[derive(Resource)]
pub struct SfxAssets {
    pub bomb_place: Handle<AudioSource>,
    pub explosion: Handle<AudioSource>,
    pub powerup: Handle<AudioSource>,
    pub death: Handle<AudioSource>,
    pub step: Handle<AudioSource>,
    pub win: Handle<AudioSource>,
    pub select: Handle<AudioSource>,
}

// ---------------------------------------------------------------------------
// Sprite loading system
// ---------------------------------------------------------------------------

pub fn load_sprites(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let tileset = asset_server.load("sprites/tileset.png");
    let tileset_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(32, 48), 3, 1, None, None,  // 2.5D: tiles are 32x48 (32 top + 16 front face)
    ));

    let players = asset_server.load("sprites/players.png");
    let players_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(32, 32), 12, 4, None, None,
    ));

    let bomb = asset_server.load("sprites/bomb.png");
    let bomb_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(32, 32), 3, 1, None, None,
    ));

    let explosion = asset_server.load("sprites/explosion.png");
    let explosion_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(32, 32), 5, 1, None, None,
    ));

    let powerups = asset_server.load("sprites/powerups.png");
    let powerups_layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::new(32, 32), PowerupKind::count() as u32, 1, None, None,
    ));

    commands.insert_resource(SpriteAssets {
        tileset, tileset_layout,
        players, players_layout,
        bomb, bomb_layout,
        explosion, explosion_layout,
        powerups, powerups_layout,
    });

    // Load 8-bit sound effects
    commands.insert_resource(SfxAssets {
        bomb_place: asset_server.load("audio/bomb_place.wav"),
        explosion: asset_server.load("audio/explosion.wav"),
        powerup: asset_server.load("audio/powerup.wav"),
        death: asset_server.load("audio/death.wav"),
        step: asset_server.load("audio/step.wav"),
        win: asset_server.load("audio/win.wav"),
        select: asset_server.load("audio/select.wav"),
    });
}
