// ==========================================================================
// HUD setup/update, scoreboard, kill feed, death popup, BR HUD,
// alive count display — Classic Super Bomberman style
// ==========================================================================

use bevy::prelude::*;

use lightyear::prelude::client::*;

use bombergame_shared::components::*;
use bombergame_shared::player::{Player, PlayerStats, SCORE_TO_WIN};
use bombergame_shared::protocol::*;

use crate::components::*;

// ---------------------------------------------------------------------------
// Color palette — classic Bomberman
// ---------------------------------------------------------------------------

const HUD_BG: Color = Color::srgba(0.08, 0.06, 0.12, 0.88);
const HUD_BORDER: Color = Color::srgb(0.55, 0.45, 0.2);
const HUD_BORDER_INNER: Color = Color::srgb(0.75, 0.65, 0.3);
const TEXT_WHITE: Color = Color::srgb(0.95, 0.95, 0.95);
const TEXT_GOLD: Color = Color::srgb(1.0, 0.85, 0.15);
const TEXT_RED: Color = Color::srgb(1.0, 0.25, 0.2);
const TEXT_CYAN: Color = Color::srgb(0.3, 0.9, 0.95);
const TEXT_GREEN: Color = Color::srgb(0.3, 0.95, 0.35);
const SCOREBOARD_BG: Color = Color::srgba(0.05, 0.04, 0.1, 0.92);
const SCOREBOARD_ROW_EVEN: Color = Color::srgba(0.12, 0.1, 0.18, 0.6);
const SCOREBOARD_ROW_ODD: Color = Color::srgba(0.18, 0.15, 0.25, 0.6);
const SCOREBOARD_HEADER_BG: Color = Color::srgba(0.25, 0.18, 0.08, 0.8);

// ===========================================================================
// HUD spawn — horizontal status bar at screen bottom
// ===========================================================================

pub fn spawn_hud(commands: &mut Commands) {
    commands.spawn((
        HudRoot,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            bottom: Val::Px(0.0),
            height: Val::Px(52.0),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(16.0), Val::Px(6.0)),
            border: UiRect::top(Val::Px(2.0)),
            ..default()
        },
        BackgroundColor(HUD_BG),
        BorderColor(HUD_BORDER),
    )).with_children(|parent| {
        // ---- Left section: player icon + HP ----
        parent.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        }).with_children(|left| {
            // Player color indicator square
            left.spawn((
                HudPlayerIcon,
                Node {
                    width: Val::Px(18.0),
                    height: Val::Px(18.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.2, 0.6, 1.0)),
                BorderColor(HUD_BORDER_INNER),
            ));
            // HP text label
            left.spawn((
                Text::new("HP"),
                TextFont { font_size: 14.0, ..default() },
                TextColor(TEXT_WHITE),
            ));
            left.spawn((
                HudHpText,
                Text::new("3/3"),
                TextFont { font_size: 20.0, ..default() },
                TextColor(TEXT_RED),
            ));
        });

        // ---- Center section: bomb / fire / speed ----
        parent.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(20.0),
            ..default()
        }).with_children(|center| {
            // Bomb count
            center.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(4.0),
                ..default()
            }).with_children(|item| {
                item.spawn((
                    Text::new("BOMB"),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(TEXT_CYAN),
                ));
                item.spawn((
                    HudBombText,
                    Text::new("x1"),
                    TextFont { font_size: 20.0, ..default() },
                    TextColor(TEXT_GOLD),
                ));
            });

            // Fire range
            center.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(4.0),
                ..default()
            }).with_children(|item| {
                item.spawn((
                    Text::new("FIRE"),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(Color::srgb(1.0, 0.5, 0.1)),
                ));
                item.spawn((
                    HudRangeText,
                    Text::new("2"),
                    TextFont { font_size: 20.0, ..default() },
                    TextColor(TEXT_GOLD),
                ));
            });

            // Speed
            center.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(4.0),
                ..default()
            }).with_children(|item| {
                item.spawn((
                    Text::new("SPD"),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(TEXT_GREEN),
                ));
                item.spawn((
                    HudSpeedText,
                    Text::new("1"),
                    TextFont { font_size: 20.0, ..default() },
                    TextColor(TEXT_GOLD),
                ));
            });
        });

        // ---- Right section: score ----
        parent.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(6.0),
            ..default()
        }).with_children(|right| {
            right.spawn((
                Text::new("SCORE "),
                TextFont { font_size: 18.0, ..default() },
                TextColor(TEXT_WHITE),
            ));
            right.spawn((
                HudScoreText,
                Text::new("0"),
                TextFont { font_size: 22.0, ..default() },
                TextColor(TEXT_GOLD),
            ));
        });
    });

    // ---- Timer display (top-center) ----
    commands.spawn((
        HudTimerText,
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(10.0),
            left: Val::Percent(50.0),
            margin: UiRect::left(Val::Px(-60.0)), // center the 120px wide text
            width: Val::Px(120.0),
            height: Val::Px(36.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.05, 0.03, 0.1, 0.85)),
        BorderColor(HUD_BORDER),
    )).with_children(|timer_box| {
        timer_box.spawn((
            HudTimerText,
            Text::new("--:--"),
            TextFont { font_size: 24.0, ..default() },
            TextColor(TEXT_WHITE),
        ));
    });

    // ---- Kill feed container (top-right) ----
    commands.spawn((
        KillFeedRoot,
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(12.0),
            top: Val::Px(12.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            max_height: Val::Px(200.0),
            overflow: Overflow::clip(),
            ..default()
        },
    ));
}

// ===========================================================================
// HUD update
// ===========================================================================

pub fn update_hud(
    mode: Res<State<GameMode>>,
    local_id: Option<Res<LocalPlayerId>>,
    players: Query<(&Player, &PlayerStats, &GridPosition, &Health)>,
    predicted_stats: Query<(&NetBombRange, &NetBombCount, &NetPlayerSpeed, &NetPosition), With<Predicted>>,
    mut score_text: Query<
        &mut Text,
        (With<HudScoreText>, Without<HudBombText>, Without<HudHpText>, Without<HudRangeText>, Without<HudSpeedText>),
    >,
    mut bomb_text: Query<
        &mut Text,
        (With<HudBombText>, Without<HudScoreText>, Without<HudHpText>, Without<HudRangeText>, Without<HudSpeedText>),
    >,
    mut hp_text: Query<
        &mut Text,
        (With<HudHpText>, Without<HudScoreText>, Without<HudBombText>, Without<HudRangeText>, Without<HudSpeedText>),
    >,
    mut range_text: Query<
        &mut Text,
        (With<HudRangeText>, Without<HudScoreText>, Without<HudBombText>, Without<HudHpText>, Without<HudSpeedText>),
    >,
    mut speed_text: Query<
        &mut Text,
        (With<HudSpeedText>, Without<HudScoreText>, Without<HudBombText>, Without<HudHpText>, Without<HudRangeText>),
    >,
) {
    let Ok(mut stxt) = score_text.get_single_mut() else { return };
    let Ok(mut btxt) = bomb_text.get_single_mut() else { return };
    let Ok(mut htxt) = hp_text.get_single_mut() else { return };
    let Ok(mut rtxt) = range_text.get_single_mut() else { return };
    let Ok(mut sptxt) = speed_text.get_single_mut() else { return };

    match *mode.get() {
        GameMode::SinglePlayer => {
            if let Some(ref lid) = local_id {
                for (player, stats, _gp, health) in &players {
                    if player.id == lid.0 {
                        **stxt = format!("{} / {}", stats.score, SCORE_TO_WIN);
                        let available = stats.bomb_count - stats.bombs_placed;
                        **btxt = format!("x{}", available);
                        **rtxt = format!("{}", stats.bomb_range);
                        **sptxt = format!("{:.0}", stats.speed);
                        // HP as number
                        **htxt = format!("{}/{}", health.current, health.max);
                        return;
                    }
                }
            }
        }
        GameMode::ClassicMultiplayer | GameMode::BattleRoyale => {
            for (net_range, net_count, net_speed, _net_pos) in &predicted_stats {
                **btxt = format!("x{}", net_count.0);
                **rtxt = format!("{}", net_range.0);
                **sptxt = format!("{:.0}", net_speed.0);
                **stxt = "MP".to_string();
                **htxt = "3/3".to_string();
                return;
            }
            **stxt = "---".to_string();
            **btxt = String::new();
            **rtxt = String::new();
            **sptxt = String::new();
            **htxt = String::new();
        }
        _ => {
            **stxt = String::new();
            **btxt = String::new();
            **htxt = String::new();
            **rtxt = String::new();
            **sptxt = String::new();
        }
    }
}

// ===========================================================================
// Timer display update
// ===========================================================================

pub fn update_timer_display(
    timer: Option<Res<GameRoundTimer>>,
    mut texts: Query<(&mut Text, &mut TextColor), With<HudTimerText>>,
) {
    for (mut text, mut color) in &mut texts {
        if let Some(ref t) = timer {
            let (m, s) = t.minutes_seconds();
            **text = format!("{:02}:{:02}", m, s);
            // Flash red when < 60 seconds
            if t.remaining < 60.0 {
                color.0 = TEXT_RED;
            } else if t.remaining < 180.0 {
                color.0 = TEXT_GOLD;
            } else {
                color.0 = TEXT_WHITE;
            }
        } else {
            **text = "--:--".to_string();
        }
    }
}

/// Tick the game round timer down. Trigger game over when time expires.
pub fn game_timer_tick(
    time: Res<Time>,
    mode: Res<State<GameMode>>,
    mut timer: Option<ResMut<GameRoundTimer>>,
    mut commands: Commands,
    go_ui: Query<Entity, With<GameOverUi>>,
    players: Query<(&Player, &PlayerStats)>,
) {
    let Some(ref mut timer) = timer else { return };

    // Only tick the timer client-side for SinglePlayer.
    // For MP/BR the server syncs the timer via TimerSyncMsg.
    match *mode.get() {
        GameMode::SinglePlayer => {
            timer.remaining -= time.delta_secs();
        }
        GameMode::ClassicMultiplayer | GameMode::BattleRoyale => {
            // Server-authoritative timer — don't tick locally
        }
        _ => return,
    }

    if timer.remaining <= 0.0 && go_ui.is_empty() {
        timer.remaining = 0.0;

        // Find winner (highest score)
        let mut best: Option<(PlayerId, u32)> = None;
        for (player, stats) in &players {
            if best.is_none() || stats.score > best.unwrap().1 {
                best = Some((player.id, stats.score));
            }
        }

        let winner_text = if let Some((pid, score)) = best {
            format!("TIME UP! Winner: P{} ({} pts)", pid.0, score)
        } else {
            "TIME UP!".to_string()
        };

        // Spawn game over UI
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
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
            GlobalZIndex(80),
        )).with_children(|parent| {
            parent.spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(32.0)),
                row_gap: Val::Px(12.0),
                border: UiRect::all(Val::Px(3.0)),
                ..default()
            }).with_children(|panel| {
                panel.spawn((
                    Text::new("GAME OVER"),
                    TextFont { font_size: 48.0, ..default() },
                    TextColor(Color::srgb(1.0, 0.3, 0.2)),
                ));
                panel.spawn((
                    Text::new(winner_text),
                    TextFont { font_size: 24.0, ..default() },
                    TextColor(TEXT_GOLD),
                ));
                panel.spawn((
                    Text::new("[Q] Return to Menu"),
                    TextFont { font_size: 18.0, ..default() },
                    TextColor(Color::srgb(0.6, 0.6, 0.6)),
                ));
            });
        });
    }
}

// ===========================================================================
// Kill feed fade system
// ===========================================================================

pub fn kill_feed_fade(
    time: Res<Time>,
    mut commands: Commands,
    mut entries: Query<(Entity, &mut KillFeedEntry, &Children)>,
    mut text_colors: Query<&mut TextColor>,
) {
    for (entity, mut entry, children) in &mut entries {
        entry.timer.tick(time.delta());
        let remaining = entry.timer.remaining_secs();
        let total = entry.timer.duration().as_secs_f32();
        // Fade out during the last 2 seconds
        let alpha = if remaining < 2.0 { remaining / 2.0 } else { 1.0 };

        for &child in children.iter() {
            if let Ok(mut tc) = text_colors.get_mut(child) {
                let c = tc.0.to_srgba();
                tc.0 = Color::srgba(c.red, c.green, c.blue, alpha);
            }
        }

        if entry.timer.finished() || total <= 0.0 {
            commands.entity(entity).despawn_recursive();
        }
    }
}

// ===========================================================================
// Scoreboard toggle (Tab) — styled with classic Bomberman look
// ===========================================================================

pub fn scoreboard_toggle(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    existing: Query<Entity, With<ScoreboardUi>>,
    players: Query<(&Player, &PlayerStats)>,
) {
    if keys.just_pressed(KeyCode::Tab) {
        if existing.is_empty() {
            // Collect and sort scores
            let mut scores: Vec<(PlayerId, u32, bool)> = Vec::new();
            for (player, stats) in &players {
                scores.push((player.id, stats.score, player.alive));
            }
            scores.sort_by(|a, b| b.1.cmp(&a.1));

            commands.spawn((
                ScoreboardUi,
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(16.0),
                    top: Val::Px(16.0),
                    flex_direction: FlexDirection::Column,
                    min_width: Val::Px(260.0),
                    border: UiRect::all(Val::Px(3.0)),
                    ..default()
                },
                BackgroundColor(SCOREBOARD_BG),
                BorderColor(HUD_BORDER),
            )).with_children(|parent| {
                // Header
                parent.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(16.0), Val::Px(8.0)),
                        justify_content: JustifyContent::Center,
                        border: UiRect::bottom(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(SCOREBOARD_HEADER_BG),
                    BorderColor(HUD_BORDER_INNER),
                )).with_children(|header| {
                    header.spawn((
                        Text::new("SCOREBOARD"),
                        TextFont { font_size: 22.0, ..default() },
                        TextColor(TEXT_GOLD),
                    ));
                });

                // Column header row
                parent.spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
                        border: UiRect::bottom(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor(Color::srgba(0.5, 0.4, 0.2, 0.4)),
                )).with_children(|row| {
                    row.spawn((
                        Text::new("PLAYER"),
                        TextFont { font_size: 14.0, ..default() },
                        TextColor(Color::srgb(0.6, 0.6, 0.6)),
                    ));
                    row.spawn((
                        Text::new("SCORE"),
                        TextFont { font_size: 14.0, ..default() },
                        TextColor(Color::srgb(0.6, 0.6, 0.6)),
                    ));
                });

                // Score rows with alternating colors
                for (i, (pid, score, alive)) in scores.iter().enumerate() {
                    let row_bg = if i % 2 == 0 { SCOREBOARD_ROW_EVEN } else { SCOREBOARD_ROW_ODD };
                    let name_color = if *alive { TEXT_WHITE } else { Color::srgb(0.5, 0.5, 0.5) };
                    let score_color = if *alive { TEXT_GOLD } else { Color::srgb(0.5, 0.45, 0.3) };

                    parent.spawn((
                        Node {
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceBetween,
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                            ..default()
                        },
                        BackgroundColor(row_bg),
                    )).with_children(|row| {
                        let status = if *alive { "" } else { " [DEAD]" };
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
        } else {
            for e in existing.iter() {
                commands.entity(e).despawn_recursive();
            }
        }
    }

    // Also hide on Tab release
    if keys.just_released(KeyCode::Tab) {
        for e in existing.iter() {
            commands.entity(e).despawn_recursive();
        }
    }
}

// ===========================================================================
// Vignette overlay — darkened edges for atmospheric ARPG feel
// ===========================================================================

pub fn spawn_vignette(commands: &mut Commands) {
    // Root container covering entire screen
    commands.spawn((
        VignetteOverlay,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        GlobalZIndex(90),
    )).with_children(|parent| {
        // Top edge
        parent.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Px(60.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.3)),
        ));
        // Bottom edge
        parent.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Px(60.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.3)),
        ));
        // Left edge
        parent.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(40.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.2)),
        ));
        // Right edge
        parent.spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(40.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.2)),
        ));
    });
}
