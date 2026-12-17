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

fn field_row(p: &mut ChildSpawnerCommands, row: usize, label: &str) {
    p.spawn((Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(2.0)), ..hbox(8.0) }, BackgroundColor(Color::NONE), Row(row), Hot(row, Act::Select))).with_children(|p| {
        p.spawn((text(label, SMALL, INK), RowText(row, false), Node { width: Val::Px(120.0), flex_shrink: 0.0, ..default() }));
        p.spawn((
            Node { flex_grow: 1.0, padding: UiRect::axes(Val::Px(8.0), Val::ZERO), border: UiRect { left: Val::Px(2.0), right: Val::Px(2.0), top: Val::Px(2.0), bottom: Val::Px(4.0) }, ..default() },
            BackgroundColor(KEY),
            BorderColor::all(INK),
        ))
        .with_child((text("", SMALL, INK), FieldText(row)));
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
    crate::scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    commands.spawn((root_center(), scope)).with_children(|p| {
        p.spawn(panel(560.0)).with_children(|p| {
            tape(p);
            if invite {
                p.spawn(title("Зовут в подвал", 48.0));
                p.spawn(text_center(format!("Подвал {code}. Впиши имя — и заходи."), SMALL, INK_SOFT));
                p.spawn(rule());
                field_row(p, R_NAME, "Как звать");
                row_button(p, R_GO, "Войти", 32.0, INK);
            } else {
                p.spawn(title("Игра по сети", 48.0));
                p.spawn(text_center("Свой подвал — позовёшь друзей ссылкой. Или зайди к другу по коду.", SMALL, INK_SOFT));
                p.spawn(rule());
                field_row(p, R_NAME, "Как звать");
                row_button(p, R_GO, "Создать подвал", 32.0, INK);
                p.spawn(text_center("или", SMALL, INK_SOFT));
                field_row(p, R_CODE, "Код друга");
            }
            row_button(p, R_BACK, "Назад", SMALL, Color::NONE);
            p.spawn((text_center("", SMALL, STAMP), Status));
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn update(
    keys: Res<ButtonInput<KeyCode>>,
    mut typed: MessageReader<KeyboardInput>,
    input: Res<MenuInput>,
    cfg: Res<Config>,
    lobby: Res<LobbySettings>,
    mut settings: ResMut<Settings>,
    mut fields: ResMut<Fields>,
    mut sel: ResMut<Sel>,
    mut net: ResMut<Net>,
    mut next: ResMut<NextState<AppState>>,
    mut texts: Query<(&mut Text, Option<&FieldText>, Option<&Status>)>,
    mut sfx: MessageWriter<Sfx>,
    time: Res<Time>,
) {
    // стрелки и Tab — строки; WASD не трогаем, ими печатают
    let k = |c: KeyCode| keys.just_pressed(c);
    let skip = |r: usize| fields.invite && r == R_CODE;
    if k(KeyCode::ArrowUp) {
        sel.0 = (sel.0 + ROWS - 1) % ROWS;
        if skip(sel.0) {
            sel.0 -= 1;
        }
        sfx.write(Sfx::Click);
    }
    if k(KeyCode::ArrowDown) || k(KeyCode::Tab) {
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
    let enter = k(KeyCode::Enter) || k(KeyCode::NumpadEnter) || input.click;
    let back = k(KeyCode::Escape);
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
        Phase::Connecting => "Стучимся на сервер…  (Esc — отмена)".into(),
        // снимок подвала даёт игра того, кто уже внутри; свёрнутая — не даст, пока не развернут
        Phase::Loading if net.pings.iter().any(|p| p.0 != net.slot) && net.pings.iter().all(|p| p.0 == net.slot || p.1 == u16::MAX) => {
            "Пустили! Друзья свернули игру — зайдёшь, как только кто-то вернётся  (Esc — отмена)".into()
        }
        Phase::Loading => "Пустили! Спускаемся в подвал…  (Esc — отмена)".into(),
        Phase::Waiting(s) => format!("{s}  (Esc — отмена)"),
        Phase::Failed(s) => s.clone(),
    };
    for (mut t, f, st) in &mut texts {
        let s = if let Some(f) = f {
            let v = if f.0 == R_NAME { fields.name.clone() } else { fields.code.clone() };
            let placeholder = if f.0 == R_NAME { crate::art::CHARACTERS[lobby.character].name } else { "4 цифры, Enter — войти" };
            if sel.0 == f.0 && !net.busy() {
                format!("{v}{blink}")
            } else if v.is_empty() {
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
