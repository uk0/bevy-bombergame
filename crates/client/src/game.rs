// ==========================================================================
// Game setup (SP & MP), bomb tick, explosion tick, powerup pickup,
// player death, round over check, temp effects, knife attack, remote bomb,
// game over
// ==========================================================================

use bevy::prelude::*;
use bevy::sprite::Anchor;
use rand::Rng;

use lightyear::prelude::client::*;

use bombergame_shared::{
    bomb::{explosion_tiles, Bomb, Explosion},
    components::*,
    config::*,
    map::GameMap,
    player::{Player, PlayerStats, TempEffects, SCORE_BRICK, SCORE_KILL, SCORE_TO_WIN, SCORE_WIN_ROUND},
    powerup::{Powerup, PowerupKind},
    zone::ShrinkingZone,
};

use crate::assets::{SfxAssets, SpriteAssets};
use crate::components::*;
use crate::hud::{spawn_hud, spawn_vignette};
use crate::rendering::{spawn_minimap, spawn_floating_damage};

// ===========================================================================
// Setup game (SinglePlayer or Multiplayer)
// ===========================================================================

pub fn setup_game(
    mut commands: Commands,
    mode: Res<State<GameMode>>,
    sprites: Option<Res<SpriteAssets>>,
    // Force-despawn ALL old entities
    old_menu: Query<Entity, With<MenuUi>>,
    old_go: Query<Entity, With<GameOverUi>>,
    old_players: Query<Entity, With<Player>>,
    old_tiles: Query<Entity, With<MapTile>>,
    old_bombs: Query<Entity, With<BombSprite>>,
    old_explosions: Query<Entity, With<ExplosionSprite>>,
    old_powerups: Query<Entity, With<PowerupSprite>>,
    old_hud: Query<Entity, With<HudRoot>>,
    old_scoreboard: Query<Entity, With<ScoreboardUi>>,
    old_bots: Query<Entity, With<AiBot>>,
    old_misc: Query<Entity, Or<(With<BrTileOverlay>, With<KillFeedEntry>, With<DeathPopup>, With<MinimapRoot>, With<MinimapDot>, With<KillFeedRoot>)>>,
    old_vignette: Query<Entity, With<VignetteOverlay>>,
    old_floating: Query<Entity, With<FloatingText>>,
) {
    // Despawn everything from previous game
    for e in old_menu.iter()
        .chain(old_go.iter())
        .chain(old_players.iter())
        .chain(old_tiles.iter())
        .chain(old_bombs.iter())
        .chain(old_explosions.iter())
        .chain(old_powerups.iter())
        .chain(old_hud.iter())
        .chain(old_scoreboard.iter())
        .chain(old_bots.iter())
        .chain(old_misc.iter())
        .chain(old_vignette.iter())
        .chain(old_floating.iter())
    {
        commands.entity(e).despawn_recursive();
    }

    commands.remove_resource::<MapResource>();
    commands.remove_resource::<LocalPlayerId>();
    commands.remove_resource::<GameStartTimer>();
    commands.remove_resource::<SpawnPoints>();
    commands.remove_resource::<SpawnedTileSet>();
    commands.remove_resource::<BrHudState>();
    commands.remove_resource::<ShrinkingZone>();

    let current_mode = *mode.get();

    match current_mode {
        GameMode::SinglePlayer => {
            setup_singleplayer(&mut commands, sprites.as_deref());
        }
        GameMode::ClassicMultiplayer => {
            setup_multiplayer(&mut commands, false);
        }
        GameMode::BattleRoyale => {
            setup_multiplayer(&mut commands, true);
            commands.insert_resource(BrHudState::default());
            commands.insert_resource(ShrinkingZone::default());
        }
        GameMode::Menu => {}
    }

    // Spawn atmospheric vignette overlay for all game modes
    if current_mode != GameMode::Menu {
        spawn_vignette(&mut commands);
    }
}

// ===========================================================================
// SinglePlayer setup
// ===========================================================================

fn setup_singleplayer(commands: &mut Commands, sprites: Option<&SpriteAssets>) {
    let mut map = GameMap::generate_classic();
    let spawns = map.spawn_positions(4);
    for sp in &spawns {
        map.clear_spawn_area(sp);
    }

    let sprites = match sprites {
        Some(s) => s,
        None => return,
    };

    // Don't spawn tiles here — chunked_tile_renderer will handle it each frame
    // Insert resource to track spawned tiles
    commands.insert_resource(SpawnedTileSet::default());

    // Spawn players (index 0 = human, 1-3 = AI)
    for (i, sp) in spawns.iter().enumerate() {
        let pid = PlayerId(i as u32);
        let world_pos = sp.to_world();
        let color_row = i; // row in spritesheet
        let sprite_index = color_row * 12 + 1; // facing down, middle frame

        let player_entity = commands.spawn((
            Player { id: pid, direction: Direction::Down, alive: true },
            PlayerStats::default(),
            TempEffects::default(),
            KnifeAttack::default(),
            GridPosition::new(sp.x, sp.y),
            Velocity::default(),
            Health::default(),
            MovementState { target: world_pos, moving: false },
            YSorted { base_layer: crate::rendering::Z_ENTITY_BASE },
            Sprite {
                image: sprites.players.clone(),
                texture_atlas: Some(TextureAtlas {
                    layout: sprites.players_layout.clone(),
                    index: sprite_index,
                }),
                anchor: Anchor::BottomLeft,
                ..default()
            },
            Transform::from_translation(world_pos.extend(crate::rendering::Z_ENTITY_BASE)),
            SpriteAnimation {
                first_frame: sprite_index,
                frame_count: 3,
                timer: Timer::from_seconds(1.0 / ANIM_FPS, TimerMode::Repeating),
            },
        )).id();

        if i == 0 {
            commands.entity(player_entity).insert(LocalPlayerMarker);
            commands.insert_resource(LocalPlayerId(pid));
        } else {
            commands.entity(player_entity).insert(AiBot { id: pid });
        }
    }

    commands.insert_resource(MapResource(map));
    commands.insert_resource(SpawnPoints(spawns));
    commands.insert_resource(GameStartTimer(Timer::from_seconds(GAME_START_DELAY, TimerMode::Once)));

    // Spawn HUD
    spawn_hud(commands);

    // Spawn minimap
    spawn_minimap(commands);
}

// ===========================================================================
// Multiplayer setup (Classic + BR)
// ===========================================================================

fn setup_multiplayer(commands: &mut Commands, is_br: bool) {
    // Just connect using the config already registered in main()
    commands.connect_client();

    if is_br {
        commands.insert_resource(BrHudState::default());
    }

    spawn_hud(commands);
    spawn_minimap(commands);
}

// ===========================================================================
// Bomb tick (SinglePlayer)
// ===========================================================================

pub fn bomb_tick_system(
    time: Res<Time>,
    mode: Res<State<GameMode>>,
    mut commands: Commands,
    mut map: Option<ResMut<MapResource>>,
    mut bombs: Query<(Entity, &mut Bomb, &GridPosition), With<BombSprite>>,
    mut player_stats: Query<(&Player, &mut PlayerStats)>,
    overlay_tiles: Query<(Entity, &TilePos), With<TileOverlay>>,
    sprites: Option<Res<SpriteAssets>>,
    sfx: Option<Res<SfxAssets>>,
    mut shake: Option<ResMut<ScreenShake>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }
    let map = match map.as_mut() {
        Some(m) => m,
        None => return,
    };

    let sprites = match sprites.as_deref() {
        Some(s) => s,
        None => return,
    };

    let mut to_explode: Vec<(Entity, PlayerId, GridPosition, u8, bool)> = Vec::new();

    for (entity, mut bomb, gp) in &mut bombs {
        bomb.timer.tick(time.delta());
        if bomb.timer.finished() {
            // Look up owner's blast_pierce
            let pierce = player_stats.iter().find(|(p, _)| p.id == bomb.owner)
                .map(|(_, s)| s.blast_pierce).unwrap_or(false);
            to_explode.push((entity, bomb.owner, *gp, bomb.range, pierce));
        }
    }

    for (entity, owner, origin, range, pierce) in to_explode {
        // Return bomb to owner
        for (p, mut stats) in &mut player_stats {
            if p.id == owner {
                stats.bombs_placed = stats.bombs_placed.saturating_sub(1);
                break;
            }
        }

        commands.entity(entity).despawn_recursive();

        // Play explosion sound + screen shake
        if let Some(ref sfx) = sfx {
            commands.spawn(AudioPlayer::new(sfx.explosion.clone()));
        }
        if let Some(mut shake) = shake.as_mut() {
            shake.timer = 0.25;
            shake.intensity = 3.5;
        }

        let tiles = explosion_tiles(origin, range, pierce, |x, y| {
            if map.0.is_wall(x, y) { Some(true) }
            else if map.0.is_brick(x, y) { Some(false) }
            else { None }
        });

        let mut rng = rand::thread_rng();

        for tile in tiles {
            // Destroy brick
            if map.0.is_brick(tile.x, tile.y) {
                map.0.set(tile.x, tile.y, TileKind::Empty);

                // Award score to bomb owner
                for (p, mut stats) in &mut player_stats {
                    if p.id == owner {
                        stats.score += SCORE_BRICK;
                        break;
                    }
                }

                // Despawn overlay at this brick position
                // (ground tile underneath already shows ground sprite)
                for (entity, tp) in &overlay_tiles {
                    if tp.x == tile.x && tp.y == tile.y {
                        commands.entity(entity).despawn();
                    }
                }

                // Maybe spawn powerup
                if rng.gen::<f32>() < POWERUP_DROP_CHANCE {
                    let kind = PowerupKind::random(rng.gen::<f32>());
                    commands.spawn((
                        PowerupSprite,
                        Powerup { kind },
                        GridPosition::new(tile.x, tile.y),
                        YSorted { base_layer: crate::rendering::Z_ENTITY_BASE },
                        Sprite {
                            image: sprites.powerups.clone(),
                            texture_atlas: Some(TextureAtlas {
                                layout: sprites.powerups_layout.clone(),
                                index: kind.index(),
                            }),
                            anchor: Anchor::BottomLeft,
                            ..default()
                        },
                        Transform::from_translation(tile.to_world().extend(crate::rendering::Z_ENTITY_BASE)),
                    ));
                }
            }

            // Spawn explosion visual (z=50 — always on top)
            // No manual scale — perspective camera handles spatial foreshortening
            commands.spawn((
                ExplosionSprite,
                Explosion::new(owner),
                GridPosition::new(tile.x, tile.y),
                Sprite {
                    image: sprites.explosion.clone(),
                    texture_atlas: Some(TextureAtlas {
                        layout: sprites.explosion_layout.clone(),
                        index: 0,
                    }),
                    anchor: Anchor::BottomLeft,
                    ..default()
                },
                Transform::from_xyz(
                    tile.x as f32 * TILE_SIZE,
                    tile.y as f32 * TILE_SIZE,
                    crate::rendering::Z_EXPLOSION,
                ),
                SpriteAnimation {
                    first_frame: 0,
                    frame_count: 5,
                    timer: Timer::from_seconds(1.0 / (ANIM_FPS * 2.0), TimerMode::Repeating),
                },
            ));
        }
    }
}

// ===========================================================================
// Explosion tick (cleanup)
// ===========================================================================

pub fn explosion_tick_system(
    time: Res<Time>,
    mut commands: Commands,
    mut explosions: Query<(Entity, &mut Explosion), With<ExplosionSprite>>,
) {
    for (entity, mut exp) in &mut explosions {
        exp.timer.tick(time.delta());
        if exp.timer.finished() {
            commands.entity(entity).despawn_recursive();
        }
    }
}

// ===========================================================================
// Powerup pickup (SinglePlayer)
// ===========================================================================

pub fn powerup_pickup_system(
    mode: Res<State<GameMode>>,
    mut commands: Commands,
    mut players: Query<(&GridPosition, &Player, &mut PlayerStats, &mut TempEffects)>,
    powerups: Query<(Entity, &GridPosition, &Powerup), With<PowerupSprite>>,
    sfx: Option<Res<SfxAssets>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }

    for (pgp, player, mut stats, mut effects) in &mut players {
        if !player.alive { continue; }
        for (pu_entity, pu_gp, pu) in &powerups {
            if pgp.x == pu_gp.x && pgp.y == pu_gp.y {
                stats.apply_powerup_with_effects(pu.kind, &mut effects);
                commands.entity(pu_entity).despawn_recursive();
                if let Some(ref sfx) = sfx {
                    commands.spawn(AudioPlayer::new(sfx.powerup.clone()));
                }
            }
        }
    }
}

// ===========================================================================
// Player death (SinglePlayer)
// ===========================================================================

pub fn player_death_system(
    mode: Res<State<GameMode>>,
    local_id: Option<Res<LocalPlayerId>>,
    mut players: Query<(Entity, &GridPosition, &MovementState, &Transform, &mut Player, &mut Health, &mut PlayerStats)>,
    explosions: Query<(&GridPosition, &Explosion), With<ExplosionSprite>>,
    existing_popup: Query<Entity, With<DeathPopup>>,
    mut commands: Commands,
    sfx: Option<Res<SfxAssets>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }

    for (entity, pgp, mv, tf, mut player, mut hp, mut stats) in &mut players {
        if !player.alive { continue; }

        // Check collision using both grid position AND actual pixel position
        let actual_gp = GridPosition::from_world(Vec2::new(
            tf.translation.x + TILE_SIZE * 0.5,
            tf.translation.y + TILE_SIZE * 0.5,
        ));
        let target_gp = GridPosition::from_world(Vec2::new(
            mv.target.x + TILE_SIZE * 0.5,
            mv.target.y + TILE_SIZE * 0.5,
        ));

        for (egp, _exp) in &explosions {
            let hit = (pgp.x == egp.x && pgp.y == egp.y)
                || (actual_gp.x == egp.x && actual_gp.y == egp.y)
                || (target_gp.x == egp.x && target_gp.y == egp.y);
            if hit {
                if stats.has_shield {
                    stats.has_shield = false;
                    continue;
                }
                if stats.extra_life {
                    stats.extra_life = false;
                    continue;
                }
                hp.current = hp.current.saturating_sub(1);

                // ARPG effects: floating damage number + hit flash
                spawn_floating_damage(&mut commands, tf.translation, "-1");
                commands.entity(entity).insert(HitFlash {
                    timer: Timer::from_seconds(0.1, TimerMode::Once),
                });
                if hp.current == 0 {
                    player.alive = false;
                    if let Some(ref sfx) = sfx {
                        commands.spawn(AudioPlayer::new(sfx.death.clone()));
                    }

                    // Show death popup for local player — styled vignette
                    let is_local = local_id.as_ref().map_or(false, |lid| lid.0 == player.id);
                    if is_local && existing_popup.is_empty() {
                        commands.spawn((
                            DeathPopup,
                            Node {
                                position_type: PositionType::Absolute,
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.08, 0.0, 0.0, 0.7)),
                        )).with_children(|overlay| {
                            overlay.spawn((
                                Node {
                                    flex_direction: FlexDirection::Column,
                                    align_items: AlignItems::Center,
                                    padding: UiRect::new(Val::Px(48.0), Val::Px(48.0), Val::Px(28.0), Val::Px(24.0)),
                                    row_gap: Val::Px(14.0),
                                    border: UiRect::all(Val::Px(3.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.05, 0.02, 0.02, 0.92)),
                                BorderColor(Color::srgb(0.6, 0.15, 0.1)),
                            )).with_children(|panel| {
                                panel.spawn((
                                    Text::new("YOU DIED"),
                                    TextFont { font_size: 56.0, ..default() },
                                    TextColor(Color::srgb(0.95, 0.15, 0.1)),
                                ));
                                panel.spawn((
                                    Text::new(format!("Score: {}", stats.score)),
                                    TextFont { font_size: 24.0, ..default() },
                                    TextColor(Color::srgb(1.0, 0.85, 0.15)),
                                ));
                                panel.spawn((
                                    Node { width: Val::Px(180.0), height: Val::Px(2.0), ..default() },
                                    BackgroundColor(Color::srgb(0.4, 0.1, 0.08)),
                                ));
                                panel.spawn((
                                    Text::new("[R] Respawn    [Q] Quit to Menu"),
                                    TextFont { font_size: 18.0, ..default() },
                                    TextColor(Color::srgb(0.65, 0.65, 0.65)),
                                ));
                            });
                        });
                    }
                }
                break;
            }
        }
    }
}

/// Handle death popup input: R to respawn, Q to quit
pub fn death_popup_input(
    keys: Res<ButtonInput<KeyCode>>,
    popup: Query<Entity, With<DeathPopup>>,
    mut commands: Commands,
    mut players: Query<(&mut Player, &mut Health, &mut PlayerStats, &mut GridPosition, &mut Transform, &mut MovementState)>,
    local_id: Option<Res<LocalPlayerId>>,
    spawn_points: Option<Res<SpawnPoints>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut next_mode: ResMut<NextState<GameMode>>,
) {
    if popup.is_empty() { return; }

    if keys.just_pressed(KeyCode::KeyR) {
        // Respawn: revive local player at spawn point
        if let Some(ref lid) = local_id {
            if let Some(ref spawns) = spawn_points {
                for (mut player, mut hp, mut stats, mut gp, mut tf, mut mv) in &mut players {
                    if player.id == lid.0 {
                        player.alive = true;
                        hp.current = DEFAULT_HEALTH;
                        stats.bombs_placed = 0;
                        stats.is_ghost = false;
                        stats.has_shield = false;
                        stats.blast_pierce = false;
                        // Respawn at original position
                        let idx = player.id.0 as usize;
                        if idx < spawns.0.len() {
                            let sp = spawns.0[idx];
                            gp.x = sp.x;
                            gp.y = sp.y;
                            let world = sp.to_world();
                            tf.translation.x = world.x;
                            tf.translation.y = world.y;
                            mv.target = world;
                            mv.moving = false;
                        }
                        break;
                    }
                }
            }
        }
        // Remove popup
        for e in &popup { commands.entity(e).despawn_recursive(); }
    }

    if keys.just_pressed(KeyCode::KeyQ) {
        // Quit to menu
        for e in &popup { commands.entity(e).despawn_recursive(); }
        next_mode.set(GameMode::Menu);
        next_phase.set(GamePhase::Loading);
    }
}

// ===========================================================================
// Round over check (SinglePlayer)
// ===========================================================================

pub fn round_over_check(
    mode: Res<State<GameMode>>,
    time: Res<Time>,
    mut timer: Option<ResMut<GameStartTimer>>,
    mut players: Query<(&mut Player, &mut PlayerStats, &mut Health, &mut GridPosition, &mut MovementState, &mut Transform)>,
    mut map: Option<ResMut<MapResource>>,
    spawns: Option<Res<SpawnPoints>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut commands: Commands,
    // For tile despawn on round reset
    tile_sprites: Query<(Entity, &TilePos), With<MapTile>>,
    old_bombs: Query<Entity, With<BombSprite>>,
    old_explosions: Query<Entity, With<ExplosionSprite>>,
    old_powerups: Query<Entity, With<PowerupSprite>>,
    sprites: Option<Res<SpriteAssets>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }

    // Wait for game start delay
    if let Some(ref mut t) = timer {
        t.0.tick(time.delta());
        if !t.0.finished() {
            return;
        }
    }

    let alive_count = players.iter().filter(|(p, _, _, _, _, _)| p.alive).count();

    // Check if anyone hit SCORE_TO_WIN
    let mut winner: Option<PlayerId> = None;
    for (player, stats, _, _, _, _) in &players {
        if stats.score >= SCORE_TO_WIN {
            winner = Some(player.id);
            break;
        }
    }

    if let Some(_winner_id) = winner {
        // Match over!
        enter_game_over(&mut commands, &players, &mut next_phase);
        return;
    }

    if alive_count <= 1 {
        // Award round bonus to survivor
        for (player, mut stats, _, _, _, _) in &mut players {
            if player.alive {
                stats.score += SCORE_WIN_ROUND;
            }
        }

        // Check again if someone won the match
        for (player, stats, _, _, _, _) in &players {
            if stats.score >= SCORE_TO_WIN {
                winner = Some(player.id);
                break;
            }
        }

        if winner.is_some() {
            enter_game_over(&mut commands, &players, &mut next_phase);
            return;
        }

        // Reset round: new map, respawn all, keep scores
        reset_round(
            &mut commands,
            &mut players,
            &mut map,
            &spawns,
            &tile_sprites,
            &old_bombs,
            &old_explosions,
            &old_powerups,
            sprites.as_deref(),
        );
    }
}

// ===========================================================================
// Reset round (SinglePlayer)
// ===========================================================================

fn reset_round(
    commands: &mut Commands,
    players: &mut Query<(&mut Player, &mut PlayerStats, &mut Health, &mut GridPosition, &mut MovementState, &mut Transform)>,
    map: &mut Option<ResMut<MapResource>>,
    _spawns: &Option<Res<SpawnPoints>>,
    tile_sprites: &Query<(Entity, &TilePos), With<MapTile>>,
    old_bombs: &Query<Entity, With<BombSprite>>,
    old_explosions: &Query<Entity, With<ExplosionSprite>>,
    old_powerups: &Query<Entity, With<PowerupSprite>>,
    sprites: Option<&SpriteAssets>,
) {
    if sprites.is_none() { return; }

    // Despawn bombs, explosions, powerups (NOT tiles — we'll update them in place)
    for e in old_bombs.iter()
        .chain(old_explosions.iter())
        .chain(old_powerups.iter())
    {
        commands.entity(e).despawn_recursive();
    }

    // Generate new map
    let mut new_map = GameMap::generate_classic();
    let new_spawns = new_map.spawn_positions(4);
    for sp in &new_spawns {
        new_map.clear_spawn_area(sp);
    }

    // Update MapResource directly (not deferred) so chunked_tile_renderer sees new data immediately
    if let Some(ref mut map_res) = map {
        map_res.0 = new_map;
    }

    // Despawn all existing tile entities (ground + shadow + overlay) and let
    // the chunked_tile_renderer rebuild them next frame with correct layering.
    for (entity, _) in tile_sprites.iter() {
        commands.entity(entity).despawn();
    }
    commands.insert_resource(SpawnedTileSet::default());

    // Respawn all players at spawn positions, keep scores
    let mut idx = 0;
    for (mut player, mut stats, mut hp, mut gp, mut mv, mut tf) in players.iter_mut() {
        let sp = if idx < new_spawns.len() {
            new_spawns[idx]
        } else {
            GridPosition::new(1, 1)
        };
        player.alive = true;
        player.direction = Direction::Down;
        hp.current = DEFAULT_HEALTH;
        hp.max = DEFAULT_HEALTH;
        // Reset powerup effects but keep score
        let score = stats.score;
        *stats = PlayerStats::default();
        stats.score = score;
        gp.x = sp.x;
        gp.y = sp.y;
        let world_pos = sp.to_world();
        mv.target = world_pos;
        mv.moving = false;
        tf.translation = world_pos.extend(crate::rendering::Z_ENTITY_BASE);
        idx += 1;
    }

    commands.insert_resource(SpawnPoints(new_spawns));
    commands.insert_resource(GameStartTimer(Timer::from_seconds(GAME_START_DELAY, TimerMode::Once)));
}

// ===========================================================================
// Enter game over
// ===========================================================================

fn enter_game_over(
    commands: &mut Commands,
    players: &Query<(&mut Player, &mut PlayerStats, &mut Health, &mut GridPosition, &mut MovementState, &mut Transform)>,
    next_phase: &mut ResMut<NextState<GamePhase>>,
) {
    // Collect scores
    let mut scores: Vec<(PlayerId, u32, bool)> = Vec::new();
    for (player, stats, _, _, _, _) in players.iter() {
        scores.push((player.id, stats.score, player.alive));
    }
    scores.sort_by(|a, b| b.1.cmp(&a.1));

    // Find local player score (player 0)
    let local_score = scores.iter().find(|s| s.0 == PlayerId(0)).map(|s| s.1).unwrap_or(0);
    let is_winner = local_score >= SCORE_TO_WIN;

    spawn_game_over_ui(commands, &scores, is_winner);
    next_phase.set(GamePhase::GameOver);
}

fn spawn_game_over_ui(
    commands: &mut Commands,
    scores: &[(PlayerId, u32, bool)],
    is_winner: bool,
) {
    let title = if is_winner { "YOU WIN!" } else { "GAME OVER" };
    let title_color = if is_winner {
        Color::srgb(0.2, 1.0, 0.3)
    } else {
        Color::srgb(0.95, 0.65, 0.1)
    };
    let banner_border = if is_winner {
        Color::srgb(0.15, 0.6, 0.2)
    } else {
        Color::srgb(0.6, 0.5, 0.2)
    };

    commands.spawn((
        GameOverUi,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.02, 0.8)),
    )).with_children(|overlay| {
        // Main panel
        overlay.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(3.0)),
                min_width: Val::Px(380.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.04, 0.1, 0.95)),
            BorderColor(banner_border),
        )).with_children(|panel| {
            // Banner header
            panel.spawn((
                Node {
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    padding: UiRect::axes(Val::Px(24.0), Val::Px(14.0)),
                    border: UiRect::bottom(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.15, 0.1, 0.05, 0.8)),
                BorderColor(Color::srgb(0.5, 0.4, 0.2)),
            )).with_children(|banner| {
                banner.spawn((
                    Text::new(title),
                    TextFont { font_size: 52.0, ..default() },
                    TextColor(title_color),
                ));
            });

            // Score table
            panel.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    width: Val::Percent(100.0),
                    padding: UiRect::axes(Val::Px(0.0), Val::Px(8.0)),
                    ..default()
                },
            )).with_children(|table| {
                // Column headers
                table.spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::axes(Val::Px(16.0), Val::Px(4.0)),
                        border: UiRect::bottom(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor(Color::srgba(0.4, 0.3, 0.15, 0.5)),
                )).with_children(|hdr| {
                    hdr.spawn((
                        Text::new("RANK"),
                        TextFont { font_size: 14.0, ..default() },
                        TextColor(Color::srgb(0.5, 0.5, 0.5)),
                    ));
                    hdr.spawn((
                        Text::new("PLAYER"),
                        TextFont { font_size: 14.0, ..default() },
                        TextColor(Color::srgb(0.5, 0.5, 0.5)),
                    ));
                    hdr.spawn((
                        Text::new("SCORE"),
                        TextFont { font_size: 14.0, ..default() },
                        TextColor(Color::srgb(0.5, 0.5, 0.5)),
                    ));
                });

                for (i, (pid, score, alive)) in scores.iter().enumerate() {
                    let row_bg = if i % 2 == 0 {
                        Color::srgba(0.1, 0.08, 0.16, 0.5)
                    } else {
                        Color::srgba(0.16, 0.13, 0.22, 0.5)
                    };
                    let name_color = if *alive {
                        Color::srgb(0.95, 0.95, 0.95)
                    } else {
                        Color::srgb(0.5, 0.5, 0.5)
                    };
                    let score_color = if i == 0 {
                        Color::srgb(1.0, 0.85, 0.15)
                    } else {
                        Color::srgb(0.8, 0.8, 0.8)
                    };

                    table.spawn((
                        Node {
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceBetween,
                            padding: UiRect::axes(Val::Px(16.0), Val::Px(6.0)),
                            ..default()
                        },
                        BackgroundColor(row_bg),
                    )).with_children(|row| {
                        row.spawn((
                            Text::new(format!("#{}", i + 1)),
                            TextFont { font_size: 18.0, ..default() },
                            TextColor(Color::srgb(0.6, 0.6, 0.6)),
                        ));
                        let status = if *alive { "" } else { " \u{2620}" };
                        row.spawn((
                            Text::new(format!("P{}{}", pid.0, status)),
                            TextFont { font_size: 18.0, ..default() },
                            TextColor(name_color),
                        ));
                        row.spawn((
                            Text::new(format!("{} pts", score)),
                            TextFont { font_size: 18.0, ..default() },
                            TextColor(score_color),
                        ));
                    });
                }
            });

            // Footer
            panel.spawn((
                Node {
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    padding: UiRect::axes(Val::Px(16.0), Val::Px(12.0)),
                    border: UiRect::top(Val::Px(2.0)),
                    ..default()
                },
                BorderColor(Color::srgba(0.4, 0.3, 0.15, 0.4)),
            )).with_children(|footer| {
                footer.spawn((
                    Text::new("Press ENTER to return to Menu"),
                    TextFont { font_size: 18.0, ..default() },
                    TextColor(Color::srgb(0.6, 0.6, 0.6)),
                ));
            });
        });
    });
}

// ===========================================================================
// Game over input — runs EVERY FRAME (critical lifecycle fix)
// ===========================================================================

pub fn game_over_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut next_mode: ResMut<NextState<GameMode>>,
    mode: Res<State<GameMode>>,
    mut commands: Commands,
    go_ui: Query<Entity, With<GameOverUi>>,
    hud_ui: Query<Entity, With<HudRoot>>,
    players: Query<Entity, With<Player>>,
    tiles: Query<Entity, With<MapTile>>,
    bombs: Query<Entity, With<BombSprite>>,
    explosions: Query<Entity, With<ExplosionSprite>>,
    powerups: Query<Entity, With<PowerupSprite>>,
    minimap: Query<Entity, Or<(With<MinimapRoot>, With<MinimapDot>)>>,
    kill_feed: Query<Entity, With<KillFeedEntry>>,
    kill_feed_root: Query<Entity, With<KillFeedRoot>>,
    death_popup: Query<Entity, With<DeathPopup>>,
) {
    // Only respond if GameOver UI actually exists on screen
    if go_ui.is_empty() {
        return;
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space)
        || keys.just_pressed(KeyCode::Escape)
    {
        for e in go_ui.iter()
            .chain(hud_ui.iter())
            .chain(players.iter())
            .chain(tiles.iter())
            .chain(bombs.iter())
            .chain(explosions.iter())
            .chain(powerups.iter())
            .chain(minimap.iter())
            .chain(kill_feed.iter())
            .chain(kill_feed_root.iter())
            .chain(death_popup.iter())
        {
            commands.entity(e).despawn_recursive();
        }
        commands.remove_resource::<MapResource>();
        commands.remove_resource::<LocalPlayerId>();
        commands.remove_resource::<GameStartTimer>();
        commands.remove_resource::<SpawnPoints>();
        commands.remove_resource::<SpawnedTileSet>();
        commands.remove_resource::<BrHudState>();
        commands.remove_resource::<ShrinkingZone>();

        if *mode.get() == GameMode::ClassicMultiplayer || *mode.get() == GameMode::BattleRoyale {
            commands.disconnect_client();
        }
        next_mode.set(GameMode::Menu);
        next_phase.set(GamePhase::Loading);
    }
}

// ===========================================================================
// TempEffects tick (SinglePlayer)
// ===========================================================================

pub fn temp_effects_tick(
    time: Res<Time>,
    map: Option<Res<MapResource>>,
    mut query: Query<(&mut PlayerStats, &mut TempEffects, &mut GridPosition, &mut Transform, &mut MovementState)>,
) {
    let dt = time.delta_secs();
    for (mut stats, mut effects, mut gp, mut tf, mut mv) in &mut query {
        let was_ghost = stats.is_ghost;
        stats.tick_temp_effects(&mut effects, dt);

        // If ghost just expired, check if stuck in wall using AABB (not just grid pos)
        if was_ghost && !stats.is_ghost {
            if let Some(ref map) = map {
                let px = tf.translation.x;
                let py = tf.translation.y;
                let margin = 8.0;
                let corners = [
                    (px + margin, py + margin),
                    (px + TILE_SIZE - margin, py + margin),
                    (px + margin, py + TILE_SIZE - margin),
                    (px + TILE_SIZE - margin, py + TILE_SIZE - margin),
                ];
                let stuck = corners.iter().any(|&(cx, cy)| {
                    let tx = (cx / TILE_SIZE).floor() as u16;
                    let ty = (cy / TILE_SIZE).floor() as u16;
                    !map.0.is_walkable(tx, ty)
                });

                if stuck {
                    // Snap to center of current grid tile first
                    let _center_x = gp.x as f32 * TILE_SIZE + TILE_SIZE * 0.5;
                    let _center_y = gp.y as f32 * TILE_SIZE + TILE_SIZE * 0.5;

                    // If grid tile itself is unwalkable, spiral search
                    if !map.0.is_walkable(gp.x, gp.y) {
                        'search: for radius in 1..20u16 {
                            for dy in -(radius as i32)..=(radius as i32) {
                                for dx in -(radius as i32)..=(radius as i32) {
                                    if dx.unsigned_abs() as u16 != radius && dy.unsigned_abs() as u16 != radius {
                                        continue;
                                    }
                                    let nx = gp.x as i32 + dx;
                                    let ny = gp.y as i32 + dy;
                                    if nx > 0 && ny > 0 {
                                        let (ux, uy) = (nx as u16, ny as u16);
                                        if ux < map.0.width && uy < map.0.height && map.0.is_walkable(ux, uy) {
                                            gp.x = ux;
                                            gp.y = uy;
                                            let world = Vec2::new(ux as f32 * TILE_SIZE, uy as f32 * TILE_SIZE);
                                            tf.translation.x = world.x;
                                            tf.translation.y = world.y;
                                            mv.target = world;
                                            mv.moving = false;
                                            break 'search;
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        // Grid tile is walkable but hitbox overlaps wall — snap to tile center
                        tf.translation.x = gp.x as f32 * TILE_SIZE;
                        tf.translation.y = gp.y as f32 * TILE_SIZE;
                        mv.target = Vec2::new(tf.translation.x, tf.translation.y);
                        mv.moving = false;
                    }
                }
            }
        }
    }
}

// ===========================================================================
// Remote bomb detonation (SinglePlayer)
// ===========================================================================

pub fn remote_bomb_detonate(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<State<GameMode>>,
    players: Query<(&Player, &PlayerStats), With<LocalPlayerMarker>>,
    mut bombs: Query<(&mut Bomb, &GridPosition), With<BombSprite>>,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }
    let Ok((player, stats)) = players.get_single() else { return };
    if !player.alive || !stats.remote_bomb {
        return;
    }
    if keys.just_pressed(KeyCode::KeyE) || keys.just_pressed(KeyCode::KeyR) {
        for (mut bomb, _) in &mut bombs {
            if bomb.owner == player.id && bomb.remote {
                // Set timer to finished for instant detonation
                let remaining = bomb.timer.remaining();
                bomb.timer.tick(remaining);
            }
        }
    }
}

// ===========================================================================
// Knife attack system (SinglePlayer backstab)
// ===========================================================================

pub fn knife_attack_system(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<State<GameMode>>,
    mut commands: Commands,
    sfx: Option<Res<SfxAssets>>,
    mut attacker_q: Query<
        (&Player, &GridPosition, &mut KnifeAttack, &mut PlayerStats),
        With<LocalPlayerMarker>,
    >,
    mut targets: Query<
        (&mut Player, &GridPosition, &mut Health),
        (Without<LocalPlayerMarker>, Without<BombSprite>),
    >,
) {
    if *mode.get() != GameMode::SinglePlayer {
        return;
    }
    let Ok((attacker, a_gp, mut knife, mut a_stats)) = attacker_q.get_single_mut() else {
        return;
    };
    if !attacker.alive {
        return;
    }

    // Tick cooldown
    knife.cooldown.tick(time.delta());

    if !keys.just_pressed(KeyCode::KeyK) || !knife.cooldown.finished() {
        return;
    }

    let ax = a_gp.x as f32;
    let ay = a_gp.y as f32;
    let a_dir = &attacker.direction;

    for (mut target, t_gp, mut t_hp) in &mut targets {
        if !target.alive {
            continue;
        }
        let tx = t_gp.x as f32;
        let ty = t_gp.y as f32;
        let dist = ((ax - tx).powi(2) + (ay - ty).powi(2)).sqrt();
        if dist > 1.5 {
            continue;
        }

        // Backstab check: attacker's direction matches target's direction
        // (attacker is behind the target, both facing the same way)
        let is_backstab = match (a_dir, &target.direction) {
            (Direction::Right, Direction::Right) => true,
            (Direction::Left, Direction::Left) => true,
            (Direction::Up, Direction::Up) => true,
            (Direction::Down, Direction::Down) => true,
            _ => false,
        };

        if !is_backstab {
            continue;
        }

        // Kill the target
        t_hp.current = 0;
        target.alive = false;
        a_stats.score += SCORE_KILL;

        // Reset cooldown
        knife.cooldown.reset();

        // Play death sound
        if let Some(ref sfx) = sfx {
            commands.spawn(AudioPlayer::new(sfx.death.clone()));
        }

        break; // Only one kill per press
    }
}
