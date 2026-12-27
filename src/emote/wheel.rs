//! Удерживаем кнопку, отклоняем мышь или правый стик, отпускаем.
//! Указатель относительный: захват мыши в браузере остаётся у игры.
use super::Gesture;
use crate::{
    common::Roster,
    effects::Effects,
    flow::{AppState, MenuInput, Paused, read_input},
    lobby::LobbySim,
    minigames::Game,
    net::{LocalInput, Net, Outbox, proto::Cmd},
    settings::{Bind, Settings},
    ui::{self, Modal, PAPER, T_GOLD, T_INK},
};
use bevy::{input::mouse::AccumulatedMouseMotion, prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};
use std::f32::consts::TAU;

const STEP: f32 = TAU / Gesture::WHEEL.len() as f32;
const LABELS: [&str; Gesture::WHEEL.len()] =
    ["Помахать", "Пиво", "Позор", "Вприсядку", "Рука-лицо", "Сигара", "Дохлик", "Ни при чём", "На кортах"];

#[derive(Resource, Default)]
pub struct Wheel {
    pub open: bool,
    pub pointer: Vec2,
    blocked: bool,
    cancel: bool,
}

impl Wheel {
    fn pick(&self) -> Option<usize> {
        let p = self.pointer;
        (p.length() >= 0.23).then(|| (p.x.atan2(-p.y) / STEP).round().rem_euclid(Gesture::WHEEL.len() as f32) as usize)
    }
}

pub fn aiming(wheel: Option<Res<Wheel>>) -> bool {
    !wheel.is_some_and(|w| w.blocked)
}

pub fn plugin(app: &mut App) {
    bevy::asset::embedded_asset!(app, "wheel.wesl");
    app.init_resource::<Wheel>()
        .add_plugins(UiMaterialPlugin::<Dial>::default())
        .add_systems(Startup, setup)
        .add_systems(PreUpdate, choose.after(read_input))
        .add_systems(PostUpdate, draw.before(bevy::ui::UiSystems::Layout).before(bevy::asset::AssetEventSystems));
}

#[allow(clippy::too_many_arguments)]
pub fn choose(
    state: Res<State<AppState>>,
    game: Res<State<Game>>,
    lobby: Option<Res<LobbySim>>,
    net: Res<Net>,
    paused: Res<Paused>,
    modals: Query<(), With<Modal>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    pads: Query<&Gamepad>,
    settings: Res<Settings>,
    mut wheel: ResMut<Wheel>,
    mut local: ResMut<LocalInput>,
    mut menu: ResMut<MenuInput>,
    mut out: ResMut<Outbox>,
) {
    // В «Шухере» LB уже занят копией и фонарём.
    let key = if *state.get() == AppState::MiniGame && *game.get() == Game::Shukher {
        GamepadButton::LeftThumb
    } else {
        GamepadButton::LeftTrigger
    };
    let held = settings.active(Bind::Gestures, &keys, &mouse, false) || pads.iter().any(|p| p.pressed(key));
    let enabled = !paused.0
        && modals.is_empty()
        && match state.get() {
            AppState::Lobby => lobby.is_some_and(|l| l.can_gesture(net.slot)),
            AppState::MiniGame => Gesture::allowed(*game.get()),
            _ => false,
        };
    wheel.blocked = false;
    if !enabled || wheel.cancel {
        *wheel = Wheel { cancel: held, ..default() };
        return;
    }
    if !held && !wheel.open {
        return;
    }
    wheel.blocked = true;
    *local = default();
    if menu.back || menu.pause {
        *menu = default();
        wheel.open = false;
        wheel.cancel = held;
        return;
    }
    if !wheel.open {
        wheel.pointer = Vec2::ZERO;
        wheel.open = true;
    }
    // Девять секторов: одними диагоналями стрелок до всех не добраться.
    let step = (keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::ArrowDown)) as i32
        - (keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::ArrowUp)) as i32;
    if let Some(s) = pads.iter().map(Gamepad::right_stick).find(|s| s.length() > 0.3) {
        wheel.pointer = Vec2::new(s.x, -s.y);
    } else if step != 0 {
        let a = wheel.pick().map_or(0, |i| i as i32 + step) as f32 * STEP;
        wheel.pointer = Vec2::new(a.sin(), -a.cos());
    } else {
        wheel.pointer = (wheel.pointer + motion.delta / 95.).clamp_length_max(1.);
    }
    if !held {
        if let Some(i) = wheel.pick() {
            out.0.push(Cmd::Gesture { pick: i as u8 });
        }
        wheel.open = false;
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct Dial {
    #[uniform(0)]
    cursor: Vec4,
}
impl UiMaterial for Dial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(bevy::asset::AssetPath::from_path_buf(bevy::asset::embedded_path!("wheel.wesl")).with_source("embedded"))
    }
}

#[derive(Component)]
struct Overlay;
#[derive(Component)]
struct Label(usize);
#[derive(Component)]
struct Hint;

fn setup(mut commands: Commands, mut dials: ResMut<Assets<Dial>>) {
    commands
        .spawn((Overlay, ui::root_center(), GlobalZIndex(60), Visibility::Hidden, BackgroundColor(Color::srgba(0.01, 0.02, 0.03, 0.34))))
        .with_children(|p| {
            let node = Node { width: Val::Px(510.), height: Val::Px(510.), ..default() };
            p.spawn((node, MaterialNode(dials.add(Dial { cursor: Vec4::new(0., 0., -1., STEP) })))).with_children(|p| {
                let at = |x, y| Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(255. + x - 82.),
                    top: Val::Px(255. + y - 15.),
                    width: Val::Px(164.),
                    height: Val::Px(30.),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                };
                for (i, name) in LABELS.iter().enumerate() {
                    let a = STEP * i as f32;
                    // У широких подписей нижних секторов оставляем зазор до внешней дуги.
                    let (r, size) = if name.chars().count() >= 9 { (166., 14.) } else { (173., 15.) };
                    p.spawn(at(r * a.sin(), 23. - r * a.cos())).with_child((ui::big(*name, size, PAPER), Label(i)));
                }
                p.spawn(at(0., 0.)).with_child((ui::big("", 19., T_GOLD), Hint));
            });
        });
}

fn draw(
    wheel: Res<Wheel>,
    (state, net, lobby, roster, effects): (
        Res<State<AppState>>,
        Res<Net>,
        Option<Res<LobbySim>>,
        Option<Res<Roster>>,
        Option<Res<Effects>>,
    ),
    mut overlay: Single<&mut Visibility, With<Overlay>>,
    dial: Single<&MaterialNode<Dial>>,
    mut dials: ResMut<Assets<Dial>>,
    mut labels: Query<(&Label, &mut TextColor)>,
    mut hint: Single<&mut Text, With<Hint>>,
) {
    overlay.set_if_neq(if wheel.open { Visibility::Visible } else { Visibility::Hidden });
    if !wheel.open {
        return;
    }
    let pick = wheel.pick();
    if let Some(mut d) = dials.get_mut(&dial.0) {
        d.cursor = wheel.pointer.extend(pick.map_or(-1., |i| i as f32)).extend(STEP);
    }
    for (label, mut color) in &mut labels {
        color.set_if_neq(TextColor(if Some(label.0) == pick { T_INK } else { PAPER }));
    }
    let playing = match state.get() {
        AppState::Lobby => lobby.and_then(|l| l.player(net.slot)?.held.play),
        AppState::MiniGame => roster.and_then(|r| effects?.of(r.me()?).play),
        _ => None,
    };
    let word = match pick.map(|i| Gesture::WHEEL[i]) {
        Some(Gesture::Cigar) => "+10%",
        Some(Gesture::Beer) => "+15%",
        Some(Gesture::Innocent) => "Я ТУТ\nНИ ПРИ ЧЁМ",
        Some(g) if g.looping() && playing.is_some_and(|p| p.what == g) => "СТОП",
        Some(g) if g.looping() => "ПО КРУГУ",
        Some(_) => "ОТПУСТИ",
        None => "ЖЕСТЫ",
    };
    if hint.0 != word {
        hint.0 = word.into();
    }
}

#[test]
fn sectors_match_labels_and_center_cancels() {
    let mut w = Wheel::default();
    assert_eq!(w.pick(), None);
    for i in 0..Gesture::WHEEL.len() {
        let a = i as f32 * STEP;
        w.pointer = Vec2::new(a.sin(), -a.cos());
        assert_eq!(w.pick(), Some(i));
    }
}
