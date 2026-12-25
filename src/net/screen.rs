//! Экран «Игра по сети»: имя и выбор — создать свой подвал или войти к другу по коду.
//! Пришёл по ссылке-приглашению — только имя и «Войти».
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;

use super::{Net, Phase};
use crate::audio::Sfx;
use crate::flow::{AppState, Config, LobbySettings, MenuInput};
use crate::settings::Settings;
use crate::ui::*;

const R_NAME: usize = 0;
/// Создать подвал (по приглашению — войти в него).
const R_GO: usize = 1;
const R_CODE: usize = 2;
const R_BACK: usize = 3;
const ROWS: usize = 4;

/// Что набрано в полях (имя пишется в настройки при входе).
#[derive(Resource, Default)]
struct Fields {
    name: String,
    code: String,
    /// Пришёл по ссылке: код уже известен, строки с кодом нет.
    invite: bool,
}

#[derive(Component)]
struct FieldText(usize);
#[derive(Component)]
struct Status;

pub fn plugin(app: &mut App) {
    app.init_resource::<Fields>()
        .add_systems(OnEnter(AppState::Net), enter)
        .add_systems(Update, update.after(crate::common::GameSet::Input).run_if(in_state(AppState::Net)));
}

// Единая сетка экрана: поля и кнопки одной высоты и одного кегля, подписи и пояснения — мелким.
const H: f32 = 40.0;
const FONT: f32 = 16.0;

/// Чем отменить, пока стучимся.
#[derive(Component)]
struct CancelKey;

/// Рамка поля ввода: выбранное — жёлтым маркером.
#[derive(Component)]
struct FieldBox(usize);

/// Поле ввода высотой `H`; растягивается по ширине строки.
fn field(p: &mut ChildSpawnerCommands, row: usize) {
    p.spawn((
        Node {
            flex_grow: 1.0,
            height: Val::Px(H),
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(10.0), Val::ZERO),
            border: UiRect { left: Val::Px(2.0), right: Val::Px(2.0), top: Val::Px(2.0), bottom: Val::Px(4.0) },
            ..default()
        },
        BackgroundColor(PANEL_KEY),
        BorderColor::all(INK),
        FieldBox(row),
        OwnLook,
        Hot(row, Act::Select),
    ))
    .with_child((text("", FONT, INK), FieldText(row)));
}

/// Кнопка высотой `H` на общем мазке меню. `width: None` — во всю строку.
fn button(p: &mut ChildSpawnerCommands, row: usize, label: &str, width: Option<f32>) {
    p.spawn((
        Node {
            width: width.map(Val::Px).unwrap_or(Val::Percent(100.0)),
            height: Val::Px(H),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Row(row),
        Hot(row, Act::Ok),
    ))
    .with_child((big(label, FONT, CHALK), RowText(row, CHALK)));
}

/// Подпись над полем и само поле.
fn labeled_field(p: &mut ChildSpawnerCommands, row: usize, label: &str) {
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() }).with_children(|p| {
        p.spawn(text(label, SMALL, PANEL_DIM));
        p.spawn(hbox(0.0)).with_children(|p| field(p, row));
    });
}

/// Линейка — «или» — линейка.
fn or_divider(p: &mut ChildSpawnerCommands) {
    let line = || (Node { flex_grow: 1.0, height: Val::Px(2.0), ..default() }, BackgroundColor(PANEL_LINE));
    p.spawn(Node { margin: UiRect::vertical(Val::Px(4.0)), ..hbox(12.0) }).with_children(|p| {
        p.spawn(line());
        p.spawn(text("или", FONT, PANEL_DIM));
        p.spawn(line());
    });
}

fn enter(mut commands: Commands, settings: Res<Settings>, mut fields: ResMut<Fields>, mut sel: ResMut<Sel>, mut net: ResMut<Net>) {
    fields.name = settings.name.clone();
    fields.invite = false;
    if let Some(code) = net.invite.take() {
        fields.code = code;
        fields.invite = true;
    }
    sel.0 = if net.busy() { R_BACK } else if fields.invite { R_NAME } else { R_GO };
    let invite = fields.invite;
    let code = fields.code.clone();
    let scope = DespawnOnExit(AppState::Net);
    crate::scenery::backdrop(&mut commands, "cellar", scope.clone());
    commands.spawn((root_center(), scope)).with_children(|p| {
        p.spawn(panel(480.0)).with_children(|p| {
            if invite {
                p.spawn(title("Зовут в подвал", 48.0));
                p.spawn(text_center(format!("Подвал {code}. Впиши имя — и заходи."), SMALL, PANEL_DIM));
            } else {
                p.spawn(title("Игра по сети", 48.0));
                p.spawn(text_center("Свой подвал — позовёшь друзей ссылкой.\nИли зайди к другу по коду.", SMALL, PANEL_DIM));
            }
            p.spawn(rule());
            labeled_field(p, R_NAME, "Как звать");
            if invite {
                button(p, R_GO, "Войти", None);
            } else {
                button(p, R_GO, "Создать подвал", None);
                or_divider(p);
                p.spawn(hbox(8.0)).with_children(|p| {
                    field(p, R_CODE);
                    button(p, R_CODE, "Войти", Some(120.0));
                });
            }
            row_button(p, R_BACK, "Назад", SMALL);
            p.spawn((text_center("", SMALL, T_RED), Status));
            p.spawn((Node { justify_content: JustifyContent::Center, display: Display::None, ..hbox(8.0) }, CancelKey)).with_children(|p| {
                p.spawn(cue(Press::Back));
                p.spawn(text("отмена", SMALL, PANEL_DIM));
            });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn update(
    keys: Res<ButtonInput<KeyCode>>,
    mut typed: MessageReader<KeyboardInput>,
    (input, device): (Res<MenuInput>, Res<Device>),
    cfg: Res<Config>,
    lobby: Res<LobbySettings>,
    mut settings: ResMut<Settings>,
    mut fields: ResMut<Fields>,
    mut sel: ResMut<Sel>,
    mut net: ResMut<Net>,
    mut next: ResMut<NextState<AppState>>,
    mut texts: Query<(&mut Text, &mut TextColor, Option<&FieldText>, Option<&Status>)>,
    mut boxes: Query<(&FieldBox, &mut BackgroundColor)>,
    mut cancel: Query<&mut Node, With<CancelKey>>,
    mut sfx: MessageWriter<Sfx>,
    time: Res<Time>,
) {
    // стрелки и Tab — строки; WASD не трогаем, ими печатают. С геймпада — как в остальных меню
    let k = |c: KeyCode| keys.just_pressed(c);
    let pad = *device == Device::Pad;
    let skip = |r: usize| fields.invite && r == R_CODE;
    if k(KeyCode::ArrowUp) || (pad && input.up) {
        sel.0 = (sel.0 + ROWS - 1) % ROWS;
        if skip(sel.0) {
            sel.0 -= 1;
        }
        sfx.write(Sfx::Click);
    }
    if k(KeyCode::ArrowDown) || k(KeyCode::Tab) || (pad && input.down) {
        sel.0 = (sel.0 + 1) % ROWS;
        if skip(sel.0) {
            sel.0 += 1;
        }
        sfx.write(Sfx::Click);
    }
    sel.0 = sel.0.min(ROWS - 1);
    // цифры с кнопок сразу в код друга: «Создать» выбрана по умолчанию, а пришли войти
    let pressed = typed.read().filter(|e| e.state == ButtonState::Pressed).cloned().collect::<Vec<_>>();
    if !fields.invite && !net.busy() && (sel.0 == R_GO || sel.0 == R_BACK) && pressed.iter().any(|e| matches!(&e.logical_key, Key::Character(s) if s.chars().all(|c| c.is_ascii_digit()))) {
        sel.0 = R_CODE;
    }
    let row = sel.0;
    for e in &pressed {
        if net.busy() {
            continue;
        }
        let field = match row {
            R_NAME => &mut fields.name,
            R_CODE if !fields.invite => &mut fields.code,
            _ => continue,
        };
        if e.key_code == KeyCode::Backspace {
            field.pop();
            continue;
        }
        let s = match &e.logical_key {
            Key::Character(s) => s.to_string(),
            Key::Space => " ".into(),
            _ => continue,
        };
        for c in s.chars() {
            match row {
                // код набирается цифрами на любой раскладке
                R_CODE if c.is_ascii_digit() && field.len() < super::proto::CODE_LEN => field.push(c),
                R_NAME if !c.is_control() && field.chars().count() < 12 => field.push(c),
                _ => {}
            }
        }
    }
    let enter = k(KeyCode::Enter) || k(KeyCode::NumpadEnter) || input.click || (pad && input.confirm);
    let back = k(KeyCode::Escape) || (pad && input.back);
    if back {
        sfx.write(Sfx::Click);
        if net.busy() {
            net.leave();
        } else {
            next.set(AppState::Menu);
        }
        return;
    }
    if enter && !net.busy() {
        // имя — в настройки (сохранятся сами)
        if settings.name != fields.name.trim() {
            settings.name = fields.name.trim().to_string();
        }
        let url = super::server_url(&cfg);
        match row {
            R_NAME if !fields.invite => sel.0 = R_GO,
            R_GO if !fields.invite => {
                sfx.write(Sfx::Go);
                net.connect(url, super::hello(&settings, &lobby, None));
            }
            // по приглашению Enter на имени сразу впускает
            R_NAME | R_GO | R_CODE if super::proto::valid_code(&fields.code) => {
                sfx.write(Sfx::Go);
                net.connect(url, super::hello(&settings, &lobby, Some(fields.code.clone())));
            }
            R_CODE => {
                sfx.write(Sfx::Hit);
                net.phase = Phase::Failed("Код — четыре цифры".into());
            }
            _ => next.set(AppState::Menu),
        }
    }
    let blink = if (time.elapsed_secs() * 2.0) as i32 % 2 == 0 { "_" } else { " " };
    let status = match &net.phase {
        Phase::Off | Phase::Online => String::new(),
        Phase::Connecting => match crate::update::part() {
            Some(p) => format!("Вышла новая версия, качаем: {:.0} %", p * 100.0),
            None => "Стучимся на сервер…".into(),
        },
        // снимок подвала даёт игра того, кто уже внутри; свёрнутая — не даст, пока не развернут
        Phase::Loading if net.pings.iter().any(|p| p.0 != net.slot) && net.pings.iter().all(|p| p.0 == net.slot || p.1 == u16::MAX) => {
            "Пустили! Друзья свернули игру — зайдёшь, как только кто-то вернётся".into()
        }
        Phase::Loading => "Пустили! Спускаемся в подвал…".into(),
        Phase::Waiting(s) => s.clone(),
        Phase::Failed(s) => s.clone(),
    };
    for mut n in &mut cancel {
        n.display = if net.busy() { Display::Flex } else { Display::None };
    }
    for (b, mut bg) in &mut boxes {
        bg.0 = if sel.0 == b.0 && !net.busy() { MARKER } else { PANEL_KEY };
    }
    for (mut t, mut color, f, st) in &mut texts {
        let s = if let Some(f) = f {
            let v = if f.0 == R_NAME { fields.name.clone() } else { fields.code.clone() };
            let placeholder = if f.0 == R_NAME { crate::art::CHARACTERS[lobby.character].name } else { "код из 4 цифр" };
            let empty = v.is_empty();
            color.0 = if empty && sel.0 != f.0 { INK_SOFT } else { INK };
            if sel.0 == f.0 && !net.busy() {
                format!("{v}{blink}")
            } else if empty {
                placeholder.to_string()
            } else {
                v
            }
        } else if st.is_some() {
            status.clone()
        } else {
            continue;
        };
        if t.0 != s {
            t.0 = s;
        }
    }
}
