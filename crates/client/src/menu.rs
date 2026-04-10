// ==========================================================================
// Menu UI setup/cleanup, nickname popup, menu input handling
// Classic Super Bomberman style
// ==========================================================================

use bevy::prelude::*;
use bevy::input::keyboard::KeyboardInput;
use rand::Rng;

use lightyear::prelude::client::*;

use bombergame_shared::components::*;
use bombergame_shared::protocol::*;

use crate::assets::SfxAssets;
use crate::components::*;

// ---------------------------------------------------------------------------
// Color palette
// ---------------------------------------------------------------------------

const MENU_BG_OUTER: Color = Color::srgba(0.02, 0.01, 0.06, 0.95);
const MENU_BG_INNER: Color = Color::srgba(0.06, 0.04, 0.12, 0.9);
const MENU_BORDER: Color = Color::srgb(0.6, 0.5, 0.2);
const MENU_BORDER_INNER: Color = Color::srgb(0.8, 0.7, 0.3);
const BTN_GREEN: Color = Color::srgb(0.15, 0.55, 0.2);
const BTN_GREEN_TEXT: Color = Color::srgb(0.4, 1.0, 0.45);
const BTN_BLUE: Color = Color::srgb(0.12, 0.25, 0.55);
const BTN_BLUE_TEXT: Color = Color::srgb(0.4, 0.7, 1.0);
const BTN_RED: Color = Color::srgb(0.55, 0.12, 0.12);
const BTN_RED_TEXT: Color = Color::srgb(1.0, 0.4, 0.35);
const BTN_BORDER: Color = Color::srgb(0.45, 0.4, 0.3);
const TITLE_COLOR: Color = Color::srgb(1.0, 0.85, 0.15);
const HINT_COLOR: Color = Color::srgb(0.55, 0.55, 0.55);
const POPUP_BG: Color = Color::srgba(0.0, 0.0, 0.0, 0.8);

// ===========================================================================
// Menu setup
// ===========================================================================

pub fn setup_menu(mut commands: Commands) {
    // Full-screen dark background overlay
    commands.spawn((
        MenuUi,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(MENU_BG_OUTER),
    )).with_children(|bg| {
        // Outer decorative border panel
        bg.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(6.0)),
                border: UiRect::all(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.1, 0.08, 0.05, 0.6)),
            BorderColor(MENU_BORDER),
        )).with_children(|outer| {
            // Inner panel
            outer.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::new(Val::Px(48.0), Val::Px(48.0), Val::Px(32.0), Val::Px(24.0)),
                    row_gap: Val::Px(10.0),
                    border: UiRect::all(Val::Px(2.0)),
                    min_width: Val::Px(420.0),
                    ..default()
                },
                BackgroundColor(MENU_BG_INNER),
                BorderColor(MENU_BORDER_INNER),
            )).with_children(|panel| {
                // Title: BOMBERMAN
                panel.spawn((
                    Text::new("BOMBERMAN"),
                    TextFont { font_size: 52.0, ..default() },
                    TextColor(TITLE_COLOR),
                ));
                // Subtitle decorative line
                panel.spawn((
                    Node {
                        width: Val::Px(200.0),
                        height: Val::Px(2.0),
                        margin: UiRect::axes(Val::Px(0.0), Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(MENU_BORDER),
                ));

                // Spacer
                panel.spawn(Node { height: Val::Px(8.0), ..default() });

                // Button: Single Player (green) — clickable
                spawn_menu_button(panel, "[1] SINGLE PLAYER", BTN_GREEN, BTN_GREEN_TEXT, MenuButton::SinglePlayer);

                // Button: Classic Multiplayer (blue) — clickable
                spawn_menu_button(panel, "[2] CLASSIC MULTIPLAYER", BTN_BLUE, BTN_BLUE_TEXT, MenuButton::ClassicMultiplayer);

                // Button: Battle Royale (red) — clickable
                spawn_menu_button(panel, "[3] BATTLE ROYALE", BTN_RED, BTN_RED_TEXT, MenuButton::BattleRoyale);

                // Spacer
                panel.spawn(Node { height: Val::Px(12.0), ..default() });

                // Controls hint section
                panel.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(3.0),
                        ..default()
                    },
                )).with_children(|hints| {
                    let hint_font = TextFont { font_size: 16.0, ..default() };
                    hints.spawn((
                        Text::new("WASD - Move    SPACE - Bomb"),
                        hint_font.clone(),
                        TextColor(HINT_COLOR),
                    ));
                    hints.spawn((
                        Text::new("K - Knife    TAB - Score    ESC - Quit"),
                        hint_font.clone(),
                        TextColor(HINT_COLOR),
                    ));
                });

                // Spacer
                panel.spawn(Node { height: Val::Px(6.0), ..default() });

                // Version text
                panel.spawn((
                    Text::new("v2.0"),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(Color::srgb(0.35, 0.35, 0.35)),
                ));
            });
        });
    });
}

fn spawn_menu_button(parent: &mut ChildBuilder, label: &str, bg: Color, text_color: Color, btn_id: MenuButton) {
    parent.spawn((
        btn_id,
        Button,
        Node {
            width: Val::Px(320.0),
            height: Val::Px(44.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(2.0)),
            margin: UiRect::axes(Val::Px(0.0), Val::Px(3.0)),
            ..default()
        },
        BackgroundColor(bg),
        BorderColor(BTN_BORDER),
    )).with_children(|btn| {
        btn.spawn((
            Text::new(label),
            TextFont { font_size: 22.0, ..default() },
            TextColor(text_color),
        ));
    });
}

// ===========================================================================
// Menu input
// ===========================================================================

pub fn menu_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut next_mode: ResMut<NextState<GameMode>>,
    sfx: Option<Res<SfxAssets>>,
    mut commands: Commands,
    existing_popup: Query<Entity, With<NicknamePopup>>,
    room_popup: Query<Entity, With<RoomListUi>>,
    mut buttons: Query<(&Interaction, &MenuButton, &mut BackgroundColor), Changed<Interaction>>,
) {
    // Don't process menu keys if nickname popup or room list is open
    if !existing_popup.is_empty() || !room_popup.is_empty() {
        return;
    }

    let mut selected_mode: Option<MenuButton> = None;

    // Keyboard input (1/2/3)
    if keys.just_pressed(KeyCode::Digit1) {
        selected_mode = Some(MenuButton::SinglePlayer);
    } else if keys.just_pressed(KeyCode::Digit2) {
        selected_mode = Some(MenuButton::ClassicMultiplayer);
    } else if keys.just_pressed(KeyCode::Digit3) {
        selected_mode = Some(MenuButton::BattleRoyale);
    }

    // Mouse click + hover on buttons
    for (interaction, btn, mut bg) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                selected_mode = Some(*btn);
            }
            Interaction::Hovered => {
                // Brighten on hover
                let c = bg.0.to_srgba();
                bg.0 = Color::srgb(
                    (c.red + 0.15).min(1.0),
                    (c.green + 0.15).min(1.0),
                    (c.blue + 0.15).min(1.0),
                );
            }
            Interaction::None => {
                // Reset color based on button type
                bg.0 = match btn {
                    MenuButton::SinglePlayer => BTN_GREEN,
                    MenuButton::ClassicMultiplayer => BTN_BLUE,
                    MenuButton::BattleRoyale => BTN_RED,
                };
            }
        }
    }

    // Process selected mode
    if let Some(mode) = selected_mode {
        match mode {
            MenuButton::SinglePlayer => {
                next_mode.set(GameMode::SinglePlayer);
                next_phase.set(GamePhase::Playing);
            }
            MenuButton::ClassicMultiplayer => {
                commands.insert_resource(PendingMultiplayerMode(GameMode::ClassicMultiplayer));
                commands.init_resource::<LocalNickname>();
                spawn_nickname_popup(&mut commands);
            }
            MenuButton::BattleRoyale => {
                commands.insert_resource(PendingMultiplayerMode(GameMode::BattleRoyale));
                commands.init_resource::<LocalNickname>();
                spawn_nickname_popup(&mut commands);
            }
        }
        if let Some(ref sfx) = sfx {
            commands.spawn(AudioPlayer::new(sfx.select.clone()));
        }
    }
}

// ===========================================================================
// Nickname popup — styled
// ===========================================================================

fn spawn_nickname_popup(commands: &mut Commands) {
    commands.spawn((
        NicknamePopup,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(12.0),
            ..default()
        },
        BackgroundColor(POPUP_BG),
    )).with_children(|parent| {
        // Popup panel
        parent.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::new(Val::Px(40.0), Val::Px(40.0), Val::Px(24.0), Val::Px(24.0)),
                row_gap: Val::Px(12.0),
                border: UiRect::all(Val::Px(3.0)),
                min_width: Val::Px(360.0),
                ..default()
            },
            BackgroundColor(MENU_BG_INNER),
            BorderColor(MENU_BORDER),
        )).with_children(|panel| {
            panel.spawn((
                Text::new("ENTER NICKNAME"),
                TextFont { font_size: 26.0, ..default() },
                TextColor(TITLE_COLOR),
            ));
            // Input field background
            panel.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(16.0), Val::Px(8.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    min_width: Val::Px(280.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
                BorderColor(Color::srgb(0.4, 0.35, 0.2)),
            )).with_children(|field| {
                field.spawn((
                    NicknameInputText,
                    Text::new(""),
                    TextFont { font_size: 28.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
            panel.spawn((
                Text::new("[Type]  [Enter] Confirm  [Esc] Cancel"),
                TextFont { font_size: 15.0, ..default() },
                TextColor(HINT_COLOR),
            ));
        });
    });
}

pub fn nickname_popup_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut kb_events: EventReader<KeyboardInput>,
    mut commands: Commands,
    popup: Query<Entity, With<NicknamePopup>>,
    mut input_text: Query<&mut Text, With<NicknameInputText>>,
    mut nickname: Option<ResMut<LocalNickname>>,
) {
    if popup.is_empty() {
        return;
    }
    let Some(ref mut nickname) = nickname else { return };

    // Handle character input via KeyboardInput events
    for ev in kb_events.read() {
        if ev.state != bevy::input::ButtonState::Pressed {
            continue;
        }
        if let bevy::input::keyboard::Key::Character(ref ch) = ev.logical_key {
            for c in ch.chars() {
                if (c.is_alphanumeric() || c == '_' || c == '-') && nickname.0.len() < 16 {
                    nickname.0.push(c);
                }
            }
        }
    }

    // Backspace
    if keys.just_pressed(KeyCode::Backspace) {
        nickname.0.pop();
    }

    // Sync display text with current nickname
    if let Ok(mut text) = input_text.get_single_mut() {
        **text = format!("> {}_", nickname.0);
    }

    // Enter: confirm and show room list
    if keys.just_pressed(KeyCode::Enter) {
        if nickname.0.is_empty() {
            nickname.0 = format!("Player_{}", rand::thread_rng().gen_range(1000u32..9999));
        }
        // Despawn nickname popup
        for e in &popup { commands.entity(e).despawn_recursive(); }
        // Connect to the server (but don't enter Playing yet)
        commands.connect_client();
        // Show room list popup (still in Loading phase)
        commands.insert_resource(WaitingForRoomList(true));
        spawn_room_list_popup(&mut commands);
    }

    // Escape: cancel back to menu
    if keys.just_pressed(KeyCode::Escape) {
        for e in &popup { commands.entity(e).despawn_recursive(); }
        commands.remove_resource::<PendingMultiplayerMode>();
        commands.remove_resource::<LocalNickname>();
    }
}

// ===========================================================================
// UI Lifecycle Manager — despawns UI that doesn't belong to current state
// ===========================================================================

pub fn ui_lifecycle_manager(
    mut commands: Commands,
    phase: Res<State<GamePhase>>,
    menu_ui: Query<Entity, With<MenuUi>>,
    go_ui: Query<Entity, With<GameOverUi>>,
    scoreboard_ui: Query<Entity, With<ScoreboardUi>>,
    death_popup: Query<Entity, With<DeathPopup>>,
    nickname_popup: Query<Entity, With<NicknamePopup>>,
    kill_feed_root: Query<Entity, With<KillFeedRoot>>,
    room_list_ui: Query<Entity, With<RoomListUi>>,
) {
    let p = *phase.get();
    if p != GamePhase::Loading {
        for e in menu_ui.iter() { commands.entity(e).despawn_recursive(); }
        for e in nickname_popup.iter() { commands.entity(e).despawn_recursive(); }
        for e in room_list_ui.iter() { commands.entity(e).despawn_recursive(); }
    }
    if p != GamePhase::GameOver {
        for e in go_ui.iter() { commands.entity(e).despawn_recursive(); }
    }
    if p != GamePhase::Playing {
        for e in scoreboard_ui.iter() { commands.entity(e).despawn_recursive(); }
        for e in death_popup.iter() { commands.entity(e).despawn_recursive(); }
        for e in kill_feed_root.iter() { commands.entity(e).despawn_recursive(); }
    }
}

// ===========================================================================
// Room List Popup
// ===========================================================================

pub fn spawn_room_list_popup(commands: &mut Commands) {
    commands.spawn((
        RoomListUi,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            flex_direction: FlexDirection::Column,
            ..default()
        },
        BackgroundColor(POPUP_BG),
    )).with_children(|parent| {
        parent.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::new(Val::Px(32.0), Val::Px(32.0), Val::Px(20.0), Val::Px(20.0)),
                row_gap: Val::Px(8.0),
                border: UiRect::all(Val::Px(3.0)),
                min_width: Val::Px(440.0),
                max_height: Val::Px(500.0),
                ..default()
            },
            BackgroundColor(MENU_BG_INNER),
            BorderColor(MENU_BORDER),
        )).with_children(|panel| {
            // Title
            panel.spawn((
                Text::new("LOBBY"),
                TextFont { font_size: 30.0, ..default() },
                TextColor(TITLE_COLOR),
            ));

            // Separator
            panel.spawn((
                Node {
                    width: Val::Px(200.0),
                    height: Val::Px(2.0),
                    margin: UiRect::axes(Val::Px(0.0), Val::Px(4.0)),
                    ..default()
                },
                BackgroundColor(MENU_BORDER),
            ));

            // Loading message (will be replaced by room list data)
            panel.spawn((
                Text::new("Connecting to server..."),
                TextFont { font_size: 16.0, ..default() },
                TextColor(HINT_COLOR),
            ));

            // Spacer
            panel.spawn(Node { height: Val::Px(8.0), ..default() });

            // Buttons row at the bottom
            panel.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(8.0),
                ..default()
            }).with_children(|row| {
                // CREATE ROOM button
                row.spawn((
                    CreateRoomBtn,
                    Button,
                    Node {
                        width: Val::Px(130.0),
                        height: Val::Px(36.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(BTN_GREEN),
                    BorderColor(BTN_BORDER),
                )).with_children(|btn| {
                    btn.spawn((
                        Text::new("CREATE"),
                        TextFont { font_size: 16.0, ..default() },
                        TextColor(BTN_GREEN_TEXT),
                    ));
                });

                // REFRESH button
                row.spawn((
                    RefreshRoomsBtn,
                    Button,
                    Node {
                        width: Val::Px(110.0),
                        height: Val::Px(36.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(BTN_BLUE),
                    BorderColor(BTN_BORDER),
                )).with_children(|btn| {
                    btn.spawn((
                        Text::new("REFRESH"),
                        TextFont { font_size: 16.0, ..default() },
                        TextColor(BTN_BLUE_TEXT),
                    ));
                });

                // BACK button
                row.spawn((
                    BackFromRoomsBtn,
                    Button,
                    Node {
                        width: Val::Px(90.0),
                        height: Val::Px(36.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(BTN_RED),
                    BorderColor(BTN_BORDER),
                )).with_children(|btn| {
                    btn.spawn((
                        Text::new("BACK"),
                        TextFont { font_size: 16.0, ..default() },
                        TextColor(BTN_RED_TEXT),
                    ));
                });
            });
        });
    });
}

// ===========================================================================
// Receive room list from server and rebuild UI
// ===========================================================================

pub fn receive_room_list_response(
    mut events: EventReader<ReceiveMessage<RoomListResponse>>,
    mut commands: Commands,
    room_ui: Query<Entity, With<RoomListUi>>,
    mut waiting: Option<ResMut<WaitingForRoomList>>,
    pending_mode: Option<Res<PendingMultiplayerMode>>,
) {
    for event in events.read() {
        let rooms = &event.message.rooms;

        if let Some(ref mut w) = waiting {
            w.0 = false;
        }

        // Despawn old room list UI and rebuild
        for e in room_ui.iter() {
            commands.entity(e).despawn_recursive();
        }

        let pending = pending_mode.as_ref().map(|m| m.0);

        commands.spawn((
            RoomListUi,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(POPUP_BG),
        )).with_children(|parent| {
            parent.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::new(Val::Px(32.0), Val::Px(32.0), Val::Px(20.0), Val::Px(20.0)),
                    row_gap: Val::Px(6.0),
                    border: UiRect::all(Val::Px(3.0)),
                    min_width: Val::Px(440.0),
                    max_height: Val::Px(500.0),
                    ..default()
                },
                BackgroundColor(MENU_BG_INNER),
                BorderColor(MENU_BORDER),
            )).with_children(|panel| {
                panel.spawn((
                    Text::new("LOBBY"),
                    TextFont { font_size: 30.0, ..default() },
                    TextColor(TITLE_COLOR),
                ));

                panel.spawn((
                    Node {
                        width: Val::Px(200.0),
                        height: Val::Px(2.0),
                        margin: UiRect::axes(Val::Px(0.0), Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(MENU_BORDER),
                ));

                // Filter rooms to match the pending mode (if set)
                let filtered: Vec<_> = rooms.iter().filter(|r| {
                    pending.map_or(true, |m| r.mode == m)
                }).collect();

                if filtered.is_empty() {
                    panel.spawn((
                        Text::new("No rooms available. Create one!"),
                        TextFont { font_size: 16.0, ..default() },
                        TextColor(HINT_COLOR),
                    ));
                } else {
                    for room in &filtered {
                        let status_str = match room.status {
                            RoomStatus::Waiting => "WAITING",
                            RoomStatus::Playing => "PLAYING",
                            RoomStatus::Finished => "ENDED",
                        };
                        let mode_str = match room.mode {
                            GameMode::ClassicMultiplayer => "Classic",
                            GameMode::BattleRoyale => "BR",
                            _ => "?",
                        };
                        let label = format!(
                            "{} [{}] {}/{} {}",
                            room.name, mode_str, room.player_count, room.max_players, status_str
                        );

                        let room_id = room.id;
                        panel.spawn((
                            RoomListEntry(room_id),
                            Button,
                            Node {
                                width: Val::Px(380.0),
                                height: Val::Px(34.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(1.0)),
                                margin: UiRect::axes(Val::Px(0.0), Val::Px(2.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.1, 0.1, 0.2, 0.8)),
                            BorderColor(Color::srgb(0.4, 0.4, 0.5)),
                        )).with_children(|btn| {
                            btn.spawn((
                                Text::new(label),
                                TextFont { font_size: 15.0, ..default() },
                                TextColor(Color::srgb(0.85, 0.85, 0.9)),
                            ));
                        });
                    }
                }

                panel.spawn(Node { height: Val::Px(8.0), ..default() });

                // Buttons row
                panel.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(8.0),
                    ..default()
                }).with_children(|row| {
                    row.spawn((
                        CreateRoomBtn,
                        Button,
                        Node {
                            width: Val::Px(130.0),
                            height: Val::Px(36.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(BTN_GREEN),
                        BorderColor(BTN_BORDER),
                    )).with_children(|btn| {
                        btn.spawn((
                            Text::new("CREATE"),
                            TextFont { font_size: 16.0, ..default() },
                            TextColor(BTN_GREEN_TEXT),
                        ));
                    });

                    row.spawn((
                        RefreshRoomsBtn,
                        Button,
                        Node {
                            width: Val::Px(110.0),
                            height: Val::Px(36.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(BTN_BLUE),
                        BorderColor(BTN_BORDER),
                    )).with_children(|btn| {
                        btn.spawn((
                            Text::new("REFRESH"),
                            TextFont { font_size: 16.0, ..default() },
                            TextColor(BTN_BLUE_TEXT),
                        ));
                    });

                    row.spawn((
                        BackFromRoomsBtn,
                        Button,
                        Node {
                            width: Val::Px(90.0),
                            height: Val::Px(36.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(BTN_RED),
                        BorderColor(BTN_BORDER),
                    )).with_children(|btn| {
                        btn.spawn((
                            Text::new("BACK"),
                            TextFont { font_size: 16.0, ..default() },
                            TextColor(BTN_RED_TEXT),
                        ));
                    });
                });
            });
        });
    }
}

// ===========================================================================
// Room list popup interaction — button clicks + keyboard
// ===========================================================================

pub fn room_list_popup_input(
    mut commands: Commands,
    room_ui: Query<Entity, With<RoomListUi>>,
    keys: Res<ButtonInput<KeyCode>>,
    pending_mode: Option<Res<PendingMultiplayerMode>>,
    // Button interactions
    join_btns: Query<(&Interaction, &RoomListEntry), Changed<Interaction>>,
    create_btns: Query<&Interaction, (Changed<Interaction>, With<CreateRoomBtn>)>,
    refresh_btns: Query<&Interaction, (Changed<Interaction>, With<RefreshRoomsBtn>)>,
    back_btns: Query<&Interaction, (Changed<Interaction>, With<BackFromRoomsBtn>)>,
    mut connection_manager: Option<ResMut<ConnectionManager>>,
) {
    if room_ui.is_empty() {
        return;
    }

    // JOIN a room
    for (interaction, entry) in &join_btns {
        if *interaction == Interaction::Pressed {
            if let Some(ref mut cm) = connection_manager {
                let _ = cm.send_message::<ReliableChannel, _>(
                    &JoinRoomRequest { room_id: entry.0 },
                );
            }
        }
    }

    // CREATE room
    for interaction in &create_btns {
        if *interaction == Interaction::Pressed {
            let mode = pending_mode.as_ref().map(|m| m.0).unwrap_or(GameMode::ClassicMultiplayer);
            let name = format!("Room #{}", rand::thread_rng().gen_range(100u32..999));
            if let Some(ref mut cm) = connection_manager {
                let _ = cm.send_message::<ReliableChannel, _>(
                    &CreateRoomRequest { name, mode },
                );
            }
        }
    }

    // REFRESH
    for interaction in &refresh_btns {
        if *interaction == Interaction::Pressed {
            if let Some(ref mut cm) = connection_manager {
                let _ = cm.send_message::<ReliableChannel, _>(&RoomListRequest);
            }
        }
    }

    // BACK
    let mut go_back = false;
    for interaction in &back_btns {
        if *interaction == Interaction::Pressed {
            go_back = true;
        }
    }
    if keys.just_pressed(KeyCode::Escape) {
        go_back = true;
    }

    if go_back {
        for e in room_ui.iter() {
            commands.entity(e).despawn_recursive();
        }
        commands.disconnect_client();
        commands.remove_resource::<PendingMultiplayerMode>();
        commands.remove_resource::<WaitingForRoomList>();
    }
}

// ===========================================================================
// Receive join room response — transition to Playing on success
// ===========================================================================

pub fn receive_join_room_response(
    mut events: EventReader<ReceiveMessage<JoinRoomResponse>>,
    mut commands: Commands,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut next_mode: ResMut<NextState<GameMode>>,
    pending_mode: Option<Res<PendingMultiplayerMode>>,
    room_ui: Query<Entity, With<RoomListUi>>,
) {
    for event in events.read() {
        let msg = &event.message;
        if msg.success {
            let mode = pending_mode.as_ref().map(|m| m.0).unwrap_or(GameMode::ClassicMultiplayer);
            next_mode.set(mode);
            next_phase.set(GamePhase::Playing);
            // Despawn room list UI
            for e in room_ui.iter() {
                commands.entity(e).despawn_recursive();
            }
            commands.remove_resource::<PendingMultiplayerMode>();
            commands.remove_resource::<WaitingForRoomList>();
        }
    }
}
