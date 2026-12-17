//! Экран «Игра по сети»: имя, создать подвал, войти по коду друга, адрес сервера.
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;

use super::{Net, Phase};
use crate::audio::Sfx;
use crate::flow::{AppState, Config, LobbySettings, MenuInput};
use crate::settings::Settings;
use crate::ui::*;

const R_NAME: usize = 0;
const R_CREATE: usize = 1;
const R_CODE: usize = 2;
const R_SERVER: usize = 3;
const R_BACK: usize = 4;
const ROWS: usize = 5;

/// Что набрано в полях (имя и сервер сразу пишутся в настройки при входе).
#[derive(Resource, Default)]
struct Fields {
    name: String,
    code: String,
    server: String,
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
        p.spawn((text(label, 16.0, INK), RowText(row, false), Node { width: Val::Px(150.0), flex_shrink: 0.0, ..default() }));
        p.spawn((
            Node { width: Val::Px(400.0), padding: UiRect::axes(Val::Px(8.0), Val::ZERO), border: UiRect { left: Val::Px(2.0), right: Val::Px(2.0), top: Val::Px(2.0), bottom: Val::Px(4.0) }, ..default() },
            BackgroundColor(KEY),
            BorderColor::all(INK),
        ))
        .with_child((text("", 16.0, INK), FieldText(row)));
    });
}

fn enter(mut commands: Commands, settings: Res<Settings>, mut fields: ResMut<Fields>, mut sel: ResMut<Sel>, net: Res<Net>) {
    fields.name = settings.name.clone();
    fields.server = if settings.server.is_empty() { super::default_url() } else { settings.server.clone() };
    sel.0 = if net.busy() { R_BACK } else { R_CREATE };
    let scope = DespawnOnExit(AppState::Net);
    crate::scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    commands.spawn((root_center(), scope)).with_children(|p| {
        p.spawn(panel(720.0)).with_children(|p| {
            tape(p);
            p.spawn(title("Игра по сети", 48.0));
            p.spawn(text_center("Создай подвал и продиктуй друзьям код из 4 цифр.\nПока все собираются — бегайте по подвалу. Ночь начнётся, когда все встанут у двери.", 16.0, INK_SOFT));
            p.spawn(rule());
            field_row(p, R_NAME, "Как звать");
            row_button(p, R_CREATE, "Создать подвал", 32.0, INK);
            field_row(p, R_CODE, "Код друга");
            field_row(p, R_SERVER, "Сервер");
            row_button(p, R_BACK, "Назад", 16.0, Color::NONE);
            p.spawn((text_center("", 16.0, STAMP), Status));
            p.spawn(rule());
            hints(p, &keys(&[("↑↓", "строка"), ("буквы", "печатать"), ("Enter", "ок"), ("Esc", "назад")]));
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
    if k(KeyCode::ArrowUp) {
        sel.0 = (sel.0 + ROWS - 1) % ROWS;
        sfx.write(Sfx::Click);
    }
    if k(KeyCode::ArrowDown) || k(KeyCode::Tab) {
        sel.0 = (sel.0 + 1) % ROWS;
        sfx.write(Sfx::Click);
    }
    sel.0 = sel.0.min(ROWS - 1);
    let row = sel.0;
    for e in typed.read() {
        if e.state != ButtonState::Pressed || net.busy() {
            continue;
        }
        let field = match row {
            R_NAME => &mut fields.name,
            R_CODE => &mut fields.code,
            R_SERVER => &mut fields.server,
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
                R_SERVER if c.is_ascii_graphic() && field.len() < 120 => field.push(c),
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
        // имя и сервер — в настройки (сохранятся сами)
        if settings.name != fields.name || settings.server != fields.server {
            let def = super::default_url();
            settings.name = fields.name.trim().to_string();
            settings.server = if fields.server.trim() == def { String::new() } else { fields.server.trim().to_string() };
        }
        let url = super::server_url(&settings, &cfg);
        match row {
            R_NAME => sel.0 = R_CREATE,
            R_SERVER => sel.0 = R_CREATE,
            R_CREATE => {
                sfx.write(Sfx::Go);
                net.connect(url, super::hello(&settings, &lobby, None));
            }
            R_CODE if super::proto::valid_code(&fields.code) => {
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
            let v = match f.0 {
                R_NAME => fields.name.clone(),
                R_CODE => fields.code.clone(),
                _ => fields.server.clone(),
            };
            let placeholder = match f.0 {
                R_NAME => crate::art::CHARACTERS[lobby.character].name,
                R_CODE => "четыре цифры",
                _ => "",
            };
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
