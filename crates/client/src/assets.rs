// ==========================================================================
// 3D materials, meshes, and audio assets
// ==========================================================================

use bevy::prelude::*;

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

/// Pre-built 3D materials for all game entities.
#[derive(Resource)]
pub struct GameMaterials {
    pub ground: Handle<StandardMaterial>,
    pub wall: Handle<StandardMaterial>,
    pub brick: Handle<StandardMaterial>,
    pub player_colors: [Handle<StandardMaterial>; 4],
    pub bomb: Handle<StandardMaterial>,
    pub explosion: Handle<StandardMaterial>,
    pub powerup_default: Handle<StandardMaterial>,
    /// Gray translucent material for dead players
    pub dead_player: Handle<StandardMaterial>,
}

/// Pre-built 3D meshes used across the game.
#[derive(Resource)]
pub struct GameMeshes {
    pub ground_tile: Handle<Mesh>,
    pub wall_cube: Handle<Mesh>,
    pub brick_cube: Handle<Mesh>,
    pub player_capsule: Handle<Mesh>,
    pub bomb_sphere: Handle<Mesh>,
    pub explosion_sphere: Handle<Mesh>,
    pub powerup_sphere: Handle<Mesh>,
    /// Small plane for health bar bg/fg
    pub health_bar_plane: Handle<Mesh>,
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
// 3D asset setup system
// ---------------------------------------------------------------------------

pub fn setup_3d_assets(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // ---- Meshes ----
    let game_meshes = GameMeshes {
        ground_tile: meshes.add(Plane3d::default().mesh().size(1.0, 1.0)),
        wall_cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        brick_cube: meshes.add(Cuboid::new(1.0, 0.8, 1.0)),
        player_capsule: meshes.add(Capsule3d::new(0.25, 0.6)),
        bomb_sphere: meshes.add(Sphere::new(0.3)),
        explosion_sphere: meshes.add(Sphere::new(0.45)),
        powerup_sphere: meshes.add(Sphere::new(0.2)),
        health_bar_plane: meshes.add(Plane3d::default().mesh().size(0.6, 0.06)),
    };

    // ---- Materials ----
    let ground = materials.add(StandardMaterial {
        base_color: Color::srgb(0.28, 0.52, 0.22),
        perceptual_roughness: 0.95,
        metallic: 0.0,
        ..default()
    });

    let wall = materials.add(StandardMaterial {
        base_color: Color::srgb(0.4, 0.4, 0.45),
        perceptual_roughness: 0.7,
        metallic: 0.3,
        ..default()
    });

    let brick = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.32, 0.18),
        perceptual_roughness: 0.85,
        metallic: 0.05,
        ..default()
    });

    let player_colors = [
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.2, 0.4, 0.9),
            perceptual_roughness: 0.5,
            metallic: 0.1,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.9, 0.2, 0.15),
            perceptual_roughness: 0.5,
            metallic: 0.1,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.2, 0.75, 0.3),
            perceptual_roughness: 0.5,
            metallic: 0.1,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.9, 0.8, 0.15),
            perceptual_roughness: 0.5,
            metallic: 0.1,
            ..default()
        }),
    ];

    let bomb = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.08, 0.1),
        perceptual_roughness: 0.3,
        metallic: 0.6,
        ..default()
    });

    let explosion = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.6, 0.1),
        emissive: LinearRgba::new(255.0 / 50.0, 150.0 / 50.0, 30.0 / 50.0, 1.0),
        perceptual_roughness: 0.8,
        metallic: 0.0,
        ..default()
    });

    let powerup_default = materials.add(StandardMaterial {
        base_color: Color::srgb(0.3, 0.9, 0.95),
        emissive: LinearRgba::new(0.3, 0.9, 0.95, 1.0),
        perceptual_roughness: 0.5,
        metallic: 0.2,
        ..default()
    });

    let dead_player = materials.add(StandardMaterial {
        base_color: Color::srgba(0.4, 0.4, 0.4, 0.6),
        alpha_mode: AlphaMode::Blend,
        ..default()
    });

    commands.insert_resource(GameMaterials {
        ground,
        wall,
        brick,
        player_colors,
        bomb,
        explosion,
        powerup_default,
        dead_player,
    });
    commands.insert_resource(game_meshes);

    // ---- Audio (unchanged) ----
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
