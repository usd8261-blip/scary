use super::{advance_time, handle_input, start_new_game, GameMode, GameState};
use bevy::{
    input::touch::{TouchInput, TouchPhase},
    prelude::*,
    window::{PrimaryWindow, WindowFocused},
};
use std::collections::HashMap;

pub struct MobilePlugin;

impl Plugin for MobilePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_controls)
            .add_systems(Update, read_touches.before(advance_time).before(handle_input))
            .add_systems(PostUpdate, (show_controls, highlight_buttons));
    }
}

struct Control {
    key: KeyCode,
    label: &'static str,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

const CONTROLS: &[Control] = &[
    Control { key: KeyCode::KeyW, label: "↑", x: 12., y: 59., width: 9., height: 17. },
    Control { key: KeyCode::KeyA, label: "←", x: 2., y: 78., width: 9., height: 17. },
    Control { key: KeyCode::KeyS, label: "↓", x: 12., y: 78., width: 9., height: 17. },
    Control { key: KeyCode::KeyD, label: "→", x: 22., y: 78., width: 9., height: 17. },
    Control { key: KeyCode::ShiftLeft, label: "Бег", x: 2., y: 59., width: 9., height: 17. },
    Control { key: KeyCode::KeyE, label: "Действие", x: 80., y: 76., width: 18., height: 19. },
    Control { key: KeyCode::Space, label: "Дыхание", x: 64., y: 78., width: 15., height: 17. },
    Control { key: KeyCode::KeyF, label: "Свет", x: 84., y: 57., width: 14., height: 17. },
    Control { key: KeyCode::KeyP, label: "Пауза", x: 86., y: 24., width: 12., height: 14. },
];

#[derive(Component)]
struct MobileControls;

#[derive(Component)]
struct MobileButton(KeyCode);

fn setup_controls(mut commands: Commands, assets: Res<AssetServer>) {
    let font = assets.load(super::game_asset("fonts/consola.ttf"));
    commands.spawn((NodeBundle {
        style: Style {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.),
            height: Val::Percent(100.),
            ..default()
        },
        visibility: Visibility::Hidden,
        z_index: ZIndex::Global(10),
        ..default()
    }, MobileControls)).with_children(|parent| {
        for control in CONTROLS {
            parent.spawn((NodeBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(control.x),
                    top: Val::Percent(control.y),
                    width: Val::Percent(control.width),
                    height: Val::Percent(control.height),
                    border: UiRect::all(Val::Px(1.)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                ..default()
            }, MobileButton(control.key))).with_children(|button| {
                button.spawn(TextBundle::from_section(control.label, TextStyle {
                    font: font.clone(),
                    font_size: if control.label.chars().count() == 1 { 26. } else { 14. },
                    color: Color::WHITE,
                }));
            });
        }
    });
}

fn highlight_buttons(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut buttons: Query<(&MobileButton, &mut BackgroundColor, &mut BorderColor)>,
) {
    for (button, mut fill, mut border) in &mut buttons {
        let (background, outline) = if keyboard.pressed(button.0) {
            (Color::srgba(0.28, 0.40, 0.34, 0.94), Color::srgb(0.72, 0.88, 0.78))
        } else if button.0 == KeyCode::KeyE {
            (Color::srgba(0.27, 0.20, 0.12, 0.84), Color::srgb(0.70, 0.54, 0.30))
        } else {
            (Color::srgba(0.07, 0.10, 0.09, 0.76), Color::srgb(0.35, 0.47, 0.42))
        };
        *fill = BackgroundColor(background);
        *border = BorderColor(outline);
    }
}

fn show_controls(state: Res<GameState>, mut controls: Query<&mut Visibility, With<MobileControls>>) {
    for mut visibility in &mut controls {
        *visibility = if state.mode == GameMode::Playing { Visibility::Visible } else { Visibility::Hidden };
    }
}

#[derive(Clone, Copy)]
enum Finger {
    Button(KeyCode),
    Look(Vec2),
}

fn read_touches(
    mut touches: EventReader<TouchInput>,
    mut focus: EventReader<WindowFocused>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut fingers: Local<HashMap<u64, Finger>>,
    mut keyboard: ResMut<ButtonInput<KeyCode>>,
    mut state: ResMut<GameState>,
) {
    if focus.read().last().is_some_and(|event| !event.focused) {
        fingers.clear();
        for control in CONTROLS {
            keyboard.release(control.key);
        }
        if state.mode == GameMode::Playing {
            state.mode = GameMode::Paused;
        }
        touches.clear();
        return;
    }
    if state.mode != GameMode::Playing {
        fingers.clear();
        for control in CONTROLS {
            keyboard.release(control.key);
        }
        if touches.read().any(|event| event.phase == TouchPhase::Started) {
            match state.mode {
                GameMode::Menu | GameMode::Ended => start_new_game(&mut state),
                GameMode::Paused => state.mode = GameMode::Playing,
                GameMode::Playing => {}
            }
        }
        // Consume the remainder of this tap so it cannot activate a game control.
        touches.clear();
        return;
    }

    let Ok(window) = window.get_single() else { return };
    for event in touches.read() {
        let position = event.position;
        match event.phase {
            TouchPhase::Started => {
                let x = 100. * position.x / window.width();
                let y = 100. * position.y / window.height();
                let control = CONTROLS.iter().find(|c| {
                    x >= c.x && x < c.x + c.width && y >= c.y && y < c.y + c.height
                });
                let finger = if let Some(control) = control {
                    keyboard.press(control.key);
                    Finger::Button(control.key)
                } else {
                    Finger::Look(position)
                };
                fingers.insert(event.id, finger);
            }
            TouchPhase::Moved => {
                if let Some(Finger::Look(previous)) = fingers.get_mut(&event.id) {
                    let delta = (position - *previous) / window.height().max(1.);
                    *previous = position;
                    if state.mode == GameMode::Playing && state.player.hidden.is_none() {
                        state.player.yaw -= delta.x * 2.4;
                        state.player.pitch = (state.player.pitch - delta.y * 2.4).clamp(-1.35, 1.35);
                    }
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                if let Some(Finger::Button(key)) = fingers.remove(&event.id) {
                    if !fingers.values().any(|finger| matches!(finger, Finger::Button(other) if *other == key)) {
                        keyboard.release(key);
                    }
                }
            }
        }
    }
}

