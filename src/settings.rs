//! Настройки: громкость (общая, музыка, звуки), счётчики FPS и пинга, клавиши, имя и сервер для игры по сети.
//! Хранятся текстом «ключ=значение»: на компьютере в файле, в браузере в localStorage.
use bevy::ecs::schedule::SystemCondition;
use bevy::prelude::*;
use bevy::window::{PresentMode, PrimaryWindow};
use bevy::winit::{UpdateMode, WinitSettings};

use crate::audio::{AudioSettings, Sfx};
use crate::flow::{AppState, MenuInput};
use crate::ui::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bind {
    Up,
    Down,
    Left,
    Right,
    Action,
    Alt,
    Pause,
}

impl Bind {
    pub const ALL: [Bind; 7] = [Bind::Up, Bind::Down, Bind::Left, Bind::Right, Bind::Action, Bind::Alt, Bind::Pause];
    pub fn label(self) -> &'static str {
        match self {
            Bind::Up => "Вверх",
            Bind::Down => "Вниз",
            Bind::Left => "Влево",
            Bind::Right => "Вправо",
            Bind::Action => "Действие",
            Bind::Alt => "Второе действие",
            Bind::Pause => "Пауза",
        }
    }
    fn key(self) -> &'static str {
        match self {
            Bind::Up => "up",
            Bind::Down => "down",
            Bind::Left => "left",
            Bind::Right => "right",
            Bind::Action => "action",
            Bind::Alt => "alt",
            Bind::Pause => "pause",
        }
    }
}

/// Кнопка в подсказках мини-игр: имя берётся из текущих клавиш.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ctl {
    Up,
    Down,
    Left,
    Right,
    Move,
    Action,
    Alt,
    /// Прыжок «По крышам»: на клавиатуре и вверх, и действие, на геймпаде — только A.
    Jump,
    /// Присесть («Балкон»): Ctrl, в браузере и на геймпаде — второе действие.
    Duck,
    /// Крутить головой («Стрелка»): мышь, на геймпаде правый стик.
    Look,
    /// Стрелять туда, куда смотришь: левая кнопка мыши (или действие), на геймпаде A.
    Fire,
    /// Ударить («Балкон»): действие или левая кнопка мыши, на геймпаде A.
    Hit,
    /// «Стрелка»: прыжок и присед с подкатом.
    Hop,
    Slide,
    /// Целиться («Стрелка»): правая кнопка мыши, на геймпаде левый курок.
    Scope,
    /// «Стрелка»: бег, магазин, ствол: основной или пистолет.
    Run,
    Reload,
    Swap,
    /// То же порознь — на карточках стволов.
    Main,
    Side,
    Knife,
    /// Сменить вид (игры в объёме): V, на геймпаде Y.
    View,
    /// Взять, повернуть, открыть (подвал): E, на геймпаде X.
    Take,
}

/// Нажата ли смена вида.
// ponytail: клавиша постоянная, в настройках её нет; понадобится переназначать — завести `Bind`
pub fn view_held(keys: &ButtonInput<KeyCode>, pads: &Query<&Gamepad>) -> bool {
    keys.pressed(KeyCode::KeyV) || pads.iter().any(|p| p.pressed(GamepadButton::North))
}

/// Держит ли прицел. `swap` — под гипнозом кнопки мыши меняются местами.
pub fn scope_held(mouse: &ButtonInput<MouseButton>, pads: &Query<&Gamepad>, swap: bool) -> bool {
    mouse.pressed(if swap { MouseButton::Left } else { MouseButton::Right }) || pads.iter().any(|p| p.pressed(GamepadButton::LeftTrigger2))
}

impl Ctl {
    pub fn binds(self) -> &'static [Bind] {
        match self {
            Ctl::Up => &[Bind::Up],
            Ctl::Down => &[Bind::Down],
            Ctl::Left => &[Bind::Left],
            Ctl::Right => &[Bind::Right],
            Ctl::Move => &[Bind::Up, Bind::Left, Bind::Down, Bind::Right],
            Ctl::Action | Ctl::Fire | Ctl::Hit | Ctl::Hop => &[Bind::Action],
            Ctl::Look | Ctl::View | Ctl::Slide | Ctl::Scope | Ctl::Reload | Ctl::Swap | Ctl::Main | Ctl::Side | Ctl::Knife | Ctl::Take => &[],
            Ctl::Alt | Ctl::Duck | Ctl::Run => &[Bind::Alt],
            Ctl::Jump => &[Bind::Up, Bind::Action],
        }
    }
}

type Keys = [[Option<KeyCode>; 2]; 7];

const DEFAULT_KEYS: Keys = [
    [Some(KeyCode::KeyW), Some(KeyCode::ArrowUp)],
    [Some(KeyCode::KeyS), Some(KeyCode::ArrowDown)],
    [Some(KeyCode::KeyA), Some(KeyCode::ArrowLeft)],
    [Some(KeyCode::KeyD), Some(KeyCode::ArrowRight)],
    [Some(KeyCode::Space), Some(KeyCode::KeyJ)],
    [Some(KeyCode::ShiftLeft), Some(KeyCode::KeyK)],
    [Some(KeyCode::Escape), Some(KeyCode::KeyP)],
];

/// Клавиши, которые можно назначить, и как они подписаны.
const KEY_NAMES: &[(KeyCode, &str)] = {
    use KeyCode::*;
    &[
        (KeyA, "A"), (KeyB, "B"), (KeyC, "C"), (KeyD, "D"), (KeyE, "E"), (KeyF, "F"), (KeyG, "G"), (KeyH, "H"),
        (KeyI, "I"), (KeyJ, "J"), (KeyK, "K"), (KeyL, "L"), (KeyM, "M"), (KeyN, "N"), (KeyO, "O"), (KeyP, "P"),
        (KeyQ, "Q"), (KeyR, "R"), (KeyS, "S"), (KeyT, "T"), (KeyU, "U"), (KeyV, "V"), (KeyW, "W"), (KeyX, "X"),
        (KeyY, "Y"), (KeyZ, "Z"), (Digit0, "0"), (Digit1, "1"), (Digit2, "2"), (Digit3, "3"), (Digit4, "4"),
        (Digit5, "5"), (Digit6, "6"), (Digit7, "7"), (Digit8, "8"), (Digit9, "9"),
        (ArrowUp, "↑"), (ArrowDown, "↓"), (ArrowLeft, "←"), (ArrowRight, "→"),
        (Space, "Пробел"), (ShiftLeft, "Shift"), (ShiftRight, "П.Shift"), (ControlLeft, "Ctrl"), (ControlRight, "П.Ctrl"),
        (AltLeft, "Alt"), (AltRight, "П.Alt"), (Enter, "Enter"), (Tab, "Tab"), (Escape, "Esc"), (Backspace, "Backspace"),
        (Comma, ","), (Period, "."), (Slash, "/"), (Semicolon, ";"), (Quote, "'"), (BracketLeft, "["), (BracketRight, "]"),
        (Minus, "-"), (Equal, "="), (Backquote, "`"), (Backslash, "\\"),
        (Numpad0, "Num0"), (Numpad1, "Num1"), (Numpad2, "Num2"), (Numpad3, "Num3"), (Numpad4, "Num4"),
        (Numpad5, "Num5"), (Numpad6, "Num6"), (Numpad7, "Num7"), (Numpad8, "Num8"), (Numpad9, "Num9"),
    ]
};

pub fn key_name(k: KeyCode) -> &'static str {
    KEY_NAMES.iter().find(|(c, _)| *c == k).map(|(_, n)| *n).unwrap_or("?")
}

#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Settings {
    /// Громкость 0..1: общая, музыки и звуков.
    pub volume: f32,
    pub music: f32,
    pub sfx: f32,
    pub show_fps: bool,
    pub show_ping: bool,
    /// Кадры по экрану. Выкл — кадры сразу, без очереди на обновление экрана: меньше задержка, возможны разрывы.
    /// В браузере кадры всегда по экрану (`requestAnimationFrame`), строки нет.
    pub vsync: bool,
    /// Не больше стольких кадров в секунду; 0 — без лимита. Значения — `CAPS`.
    pub fps_cap: u16,
    /// По две клавиши на действие, в порядке `Bind::ALL`.
    pub keys: Keys,
    /// Имя в игре по сети (пусто — имя зверька).
    pub name: String,
    /// Случайный id этого игрока: сервер по нему пускает только в один подвал.
    pub id: String,
    /// Вид из гардероба: ключи чушпана и шапки («enot,ush»), не номера — порядок в `art_data` может смениться.
    pub look: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { volume: 0.8, music: 0.45, sfx: 0.8, show_fps: false, show_ping: false, vsync: true, fps_cap: 0, keys: DEFAULT_KEYS, name: String::new(), id: String::new(), look: String::new() }
    }
}

impl Settings {
    pub fn bound(&self, b: Bind) -> impl Iterator<Item = KeyCode> + '_ {
        self.keys[b as usize].iter().flatten().copied()
    }
    pub fn pressed(&self, input: &ButtonInput<KeyCode>, b: Bind) -> bool {
        self.bound(b).any(|k| input.pressed(k))
    }
    pub fn just(&self, input: &ButtonInput<KeyCode>, b: Bind) -> bool {
        self.bound(b).any(|k| input.just_pressed(k))
    }
    /// Подпись главной клавиши действия.
    pub fn name(&self, b: Bind) -> String {
        self.bound(b).next().map(key_name).unwrap_or("—").to_string()
    }

    fn to_text(&self) -> String {
        let mut s = format!(
            "volume={}\nmusic={}\nsfx={}\nfps={}\nping={}\nvsync={}\nfps_cap={}\nname={}\nid={}\nlook={}\n",
            self.volume, self.music, self.sfx, self.show_fps as u8, self.show_ping as u8, self.vsync as u8, self.fps_cap, self.name, self.id, self.look
        );
        for b in Bind::ALL {
            let ks: Vec<String> = self.keys[b as usize].iter().map(|k| k.map(|k| format!("{k:?}")).unwrap_or_default()).collect();
            s.push_str(&format!("{}={}\n", b.key(), ks.join(",")));
        }
        s
    }

    fn from_text(text: &str) -> Settings {
        let mut s = Settings::default();
        let parse_key = |v: &str| KEY_NAMES.iter().map(|(k, _)| *k).find(|k| format!("{k:?}") == v);
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k {
                "volume" => s.volume = v.parse::<f32>().unwrap_or(s.volume).clamp(0.0, 1.0),
                "music" => s.music = v.parse::<f32>().unwrap_or(s.music).clamp(0.0, 1.0),
                "sfx" => s.sfx = v.parse::<f32>().unwrap_or(s.sfx).clamp(0.0, 1.0),
                "fps" => s.show_fps = v == "1",
                "ping" => s.show_ping = v == "1",
                "vsync" => s.vsync = v != "0",
                "fps_cap" => s.fps_cap = v.parse().ok().filter(|c| CAPS.contains(c)).unwrap_or(0),
                "name" => s.name = v.chars().take(12).collect(),
                "id" if v.bytes().all(|b| b.is_ascii_hexdigit()) => s.id = v.to_string(),
                "look" => s.look = v.to_string(),
                _ => {
                    if let Some(b) = Bind::ALL.iter().find(|b| b.key() == k) {
                        let mut slots = v.split(',');
                        for slot in &mut s.keys[*b as usize] {
                            *slot = slots.next().and_then(parse_key);
                        }
                    }
                }
            }
        }
        s
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn settings_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("APPDATA").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(base.join("chushpany").join("settings.txt"))
}

#[cfg(not(target_arch = "wasm32"))]
fn load() -> Settings {
    settings_path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| Settings::from_text(&t)).unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn store(s: &Settings) {
    let Some(p) = settings_path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&p, s.to_text()) {
        warn!("Не сохранил настройки в {}: {e}", p.display());
    }
}

#[cfg(target_arch = "wasm32")]
const STORAGE_KEY: &str = "chushpany.settings";

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
fn load() -> Settings {
    storage().and_then(|s| s.get_item(STORAGE_KEY).ok()?).map(|t| Settings::from_text(&t)).unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
fn store(s: &Settings) {
    if let Some(st) = storage() {
        let _ = st.set_item(STORAGE_KEY, &s.to_text());
    }
}

/// Сетевые замеры: пинг до сервера (туда и обратно), пока есть соединение; без сети — None.
#[derive(Resource, Default)]
pub struct NetStats {
    pub ping_ms: Option<f32>,
    /// Запас на разброс сети, мс (по сети).
    pub buffer_ms: Option<f32>,
}

pub struct SettingsPlugin {
    /// Автоигра не читает и не пишет файл настроек: прогоны не зависят от машины.
    pub persist: bool,
}

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        let mut s = if self.persist { load() } else { Settings::default() };
        if s.id.is_empty() {
            s.id = format!("{:016x}", rand::random::<u64>());
        }
        app.insert_resource(s)
            .init_resource::<NetStats>()
            .init_resource::<SettingsUi>()
            .add_systems(Startup, spawn_stats)
            .add_systems(Update, (apply_volume.run_if(resource_changed::<Settings>), apply_frames.run_if(resource_changed::<Settings>.or_eager(state_changed::<AppState>)), update_stats, perf_log.run_if(perf_on)));
        if perf_on() {
            app.add_systems(First, |mut t: ResMut<PerfMain>| t.0 = Some(bevy::platform::time::Instant::now()))
                .add_systems(Last, |mut t: ResMut<PerfMain>| t.1 = t.0.map_or(0.0, |s| s.elapsed().as_secs_f32() * 1000.0))
                .init_resource::<PerfMain>();
        }
        if self.persist {
            app.add_systems(Update, save.run_if(resource_changed::<Settings>));
        }
    }
}

fn apply_volume(s: Res<Settings>, mut audio: ResMut<AudioSettings>) {
    audio.master = s.volume;
    audio.music = s.music;
    audio.sfx = s.sfx;
}

/// Лимит кадров на выбор; 0 — без лимита.
const CAPS: [u16; 4] = [0, 30, 60, 120];

/// VSync — режим показа окна; лимит — пауза между кадрами в цикле winit (он же работает и в браузере,
/// но выше частоты экрана браузер кадров не даст), в меню — не больше 60, в фоне — 15. Без окна (`--headless`) нечего менять.
fn apply_frames(s: Res<Settings>, state: Res<State<AppState>>, mut windows: Query<&mut Window, With<PrimaryWindow>>, winit: Option<ResMut<WinitSettings>>) {
    // замер (`CHUSHPANY_PERF=1`): без vsync и без лимита — сколько кадров машина вытянет
    let perf = perf_on();
    let present = if s.vsync && !perf { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
    for mut w in &mut windows {
        if w.present_mode != present {
            w.present_mode = present;
        }
    }
    let Some(mut winit) = winit else { return };
    // бегают чушпаны только в подвале и мини-игре, на остальных экранах больше 60 кадров ни к чему
    let play = matches!(state.get(), AppState::Lobby | AppState::MiniGame);
    let cap = if perf { 0 } else if play || (1..=60).contains(&s.fps_cap) { s.fps_cap } else { 60 };
    let mode = match cap {
        0 => UpdateMode::Continuous,
        // ждём только таймер: нажатия не будят цикл раньше срока, а копятся до кадра
        n => UpdateMode::Reactive { wait: std::time::Duration::from_secs_f64(1.0 / n as f64), react_to_device_events: false, react_to_user_events: false, react_to_window_events: false },
    };
    // окно не в фокусе (свёрнуто, под другими): 15 кадров, чтобы не жечь батарею. По сети это как
    // короткие зависания подряд: на кадр по 4 такта и 4 нажатия, игра идёт дальше
    // на заставке — полный ход: картинки ставятся в загрузку раз в кадр, а страница до первого клика не в фокусе
    let low = if *state.get() == AppState::Boot { mode } else { UpdateMode::reactive_low_power(std::time::Duration::from_secs_f64(1.0 / 15.0)) };
    if (winit.focused_mode, winit.unfocused_mode) != (mode, low) {
        winit.focused_mode = mode;
        winit.unfocused_mode = low;
    }
}

pub fn perf_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("CHUSHPANY_PERF").is_some())
}

/// Замер кадров: каждые 5 с в лог — экран, игра, среднее, 99-й перцентиль и худший кадр.
/// Начало кадра в основном мире и сколько он занял (мс) — для разбора всплесков.
#[derive(Resource, Default)]
struct PerfMain(Option<bevy::platform::time::Instant>, f32);

fn perf_log(main: Res<PerfMain>, state: Res<State<AppState>>, game: Res<State<crate::minigames::Game>>, mut acc: Local<(Vec<f32>, f32, String)>, mut last: Local<Option<bevy::platform::time::Instant>>) {
    // настоящие часы: в автоигре `Time<Real>` идёт ровным шагом 1/60
    let now = bevy::platform::time::Instant::now();
    let dt = last.replace(now).map_or(0.0, |t| (now - t).as_secs_f32());
    let tag = format!("{:?}/{:?}", state.get(), game.get());
    if acc.2 != tag {
        perf_print(&mut acc);
        acc.2 = tag;
        return; // первый кадр экрана — загрузка сцены, его не считаем
    }
    acc.0.push(dt * 1000.0);
    acc.1 += dt;
    if dt > 1.0 / 120.0 {
        println!("SPIKE {:<24} #{} {:.2}ms (прошлый кадр мира {:.2}ms)", acc.2, acc.0.len(), dt * 1000.0, main.1);
    }
    if acc.1 >= 5.0 {
        perf_print(&mut acc);
    }
}

fn perf_print(acc: &mut (Vec<f32>, f32, String)) {
    let mut v = std::mem::take(&mut acc.0);
    acc.1 = 0.0;
    if v.len() < 30 {
        return;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    let avg = v.iter().sum::<f32>() / n as f32;
    let over = v.iter().filter(|&&x| x > 1000.0 / 120.0).count();
    println!("PERF {:<24} n={n:<5} fps={:<6.0} avg={avg:.2}ms p99={:.2}ms max={:.2}ms >8.3ms:{over}", acc.2, 1000.0 / avg, v[n * 99 / 100], v[n - 1]);
}

fn save(s: Res<Settings>) {
    store(&s);
}

// ---------------------------------------------------------------- счётчики FPS и пинга

#[derive(Component)]
struct StatsText;

fn spawn_stats(mut commands: Commands) {
    commands.spawn((
        hud_text("", SMALL, HUD_TEXT),
        Node { position_type: PositionType::Absolute, right: Val::Px(12.0), bottom: Val::Px(8.0), ..default() },
        GlobalZIndex(50),
        StatsText,
    ));
}

fn update_stats(
    time: Res<Time<Real>>,
    s: Res<Settings>,
    net: Res<NetStats>,
    game: Res<crate::net::Net>,
    mut q: Query<&mut Text, With<StatsText>>,
    mut fps: Local<f32>,
    mut acc: Local<f32>,
) {
    let dt = time.delta_secs();
    if dt > 0.0 {
        // сглаживаем, иначе цифры прыгают каждый кадр
        *fps = if *fps == 0.0 { 1.0 / dt } else { *fps * 0.95 + 0.05 / dt };
    }
    *acc += dt;
    if *acc < 0.25 && !s.is_changed() {
        return;
    }
    *acc = 0.0;
    let mut parts = vec![];
    if s.show_fps {
        parts.push(format!("{:.0} FPS", *fps));
    }
    if s.show_ping {
        parts.push(match net.ping_ms {
            Some(ms) => match net.buffer_ms {
                Some(b) => format!("пинг {ms:.0} мс · запас {b:.0} мс"),
                None => format!("пинг {ms:.0} мс"),
            },
            None => "пинг — нет сети".into(),
        });
    }
    if game.desync {
        parts.push("игра у игроков разошлась: выйдите в меню и зайдите снова".into());
    }
    if let Ok(mut t) = q.single_mut() {
        let s = parts.join("  ·  ");
        if t.0 != s {
            t.0 = s;
        }
    }
}

// ---------------------------------------------------------------- окно настроек

/// Окно настроек открыто поверх меню или паузы. Строки — с номера `ROW0`, чтобы не путаться со строками под окном.
#[derive(Resource, Default)]
pub struct SettingsUi {
    pub open: bool,
    /// Ждём клавишу для (действие, ячейка).
    capture: Option<(usize, usize)>,
    /// Выбранная ячейка в строке клавиш.
    col: usize,
    /// Какая строка была выбрана под окном.
    prev_sel: usize,
    /// Первый кадр после открытия: то же нажатие, что открыло окно, не считается.
    armed: bool,
}

const ROW0: usize = 100;
const R_VOLUME: usize = ROW0;
const R_MUSIC: usize = ROW0 + 1;
const R_SFX: usize = ROW0 + 2;
const R_FPS: usize = ROW0 + 3;
const R_PING: usize = ROW0 + 4;
const R_VSYNC: usize = ROW0 + 5;
const R_CAP: usize = ROW0 + 6;
const R_KEYS: usize = ROW0 + 7;
const R_RESET: usize = R_KEYS + 7;
const R_DONE: usize = R_RESET + 1;

#[derive(Component)]
pub struct SettingsRoot;
#[derive(Component)]
pub struct SetValue(usize);
#[derive(Component)]
pub struct SlotBox(usize, usize);
#[derive(Component)]
pub struct SlotText(usize, usize);
#[derive(Component)]
pub struct SetHint;
/// Клавиша «оставить пустой»: видна, пока ждём новую клавишу.
#[derive(Component)]
pub struct SetWipe;

pub fn open_settings(commands: &mut Commands, ui: &mut SettingsUi, sel: &mut Sel) {
    ui.open = true;
    ui.capture = None;
    ui.col = 0;
    ui.prev_sel = sel.0;
    ui.armed = false;
    sel.0 = R_VOLUME;
    commands
        .spawn((root_center(), SettingsRoot, Modal(30), GlobalZIndex(30), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6))))
        .with_children(|p| {
            p.spawn(panel(760.0)).with_children(|p| {
                p.spawn(title("Настройки", 48.0));
                value_row(p, R_VOLUME, "Громкость");
                value_row(p, R_MUSIC, "Музыка");
                value_row(p, R_SFX, "Звуки");
                value_row(p, R_FPS, "Счётчик FPS");
                value_row(p, R_PING, "Пинг");
                if !WEB {
                    value_row(p, R_VSYNC, "VSync");
                }
                value_row(p, R_CAP, "Лимит FPS");
                p.spawn(rule());
                p.spawn(text_center("Клавиши: выбери ячейку и жми новую", SMALL, PANEL_DIM));
                for (i, b) in Bind::ALL.iter().enumerate() {
                    let row = R_KEYS + i;
                    p.spawn(setting_row(row, 8.0)).with_children(|p| {
                        p.spawn((text(b.label(), SMALL, CHALK), RowText(row, CHALK)));
                        p.spawn(grow());
                        for col in 0..2 {
                            key_slot(p, 108.0, (OwnLook, Hot(row, Act::Pick(col))), SlotBox(i, col), SlotText(i, col));
                        }
                    });
                }
                p.spawn(rule());
                row_button(p, R_RESET, "Вернуть клавиши как было", SMALL);
                row_button(p, R_DONE, "Готово", 32.0);
                p.spawn(Node { justify_content: JustifyContent::Center, ..hbox(8.0) }).with_children(|p| {
                    p.spawn(cue_big(Press::Back, 0.72));
                    p.spawn((text("", SMALL, PANEL_DIM), SetHint));
                    p.spawn((hbox(8.0), SetWipe)).with_children(|p| {
                        key(p, "Backspace".into(), 0.72, false, false);
                        p.spawn(text("оставить пустой", SMALL, PANEL_DIM));
                    });
                });
            });
        });
}

const WEB: bool = cfg!(target_arch = "wasm32");

/// Следующий лимит по кругу: шаг `d` = ±1.
fn next_cap(cap: u16, d: i32) -> u16 {
    let i = CAPS.iter().position(|c| *c == cap).unwrap_or(0) as i32;
    CAPS[(i + d).rem_euclid(CAPS.len() as i32) as usize]
}

/// Строка «Название   ◀ значение ▶».
fn value_row(p: &mut ChildSpawnerCommands, row: usize, label: &str) {
    p.spawn(setting_row(row, 6.0)).with_children(|p| {
        p.spawn((text(label, SMALL, CHALK), RowText(row, CHALK)));
        p.spawn(grow());
        p.spawn((text_center("◀", SMALL, CHALK), RowText(row, CHALK), Hot(row, Act::Left), Node { width: Val::Px(28.0), ..default() }));
        p.spawn((text_center("", SMALL, CHALK), RowText(row, CHALK), SetValue(row), Hot(row, Act::Right), Node { width: Val::Px(200.0), ..default() }));
        p.spawn((text_center("▶", SMALL, CHALK), RowText(row, CHALK), Hot(row, Act::Right), Node { width: Val::Px(28.0), ..default() }));
    });
}

#[allow(clippy::too_many_arguments)]
pub fn settings_update(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    device: Res<Device>,
    input: Res<MenuInput>,
    mut ui: ResMut<SettingsUi>,
    mut sel: ResMut<Sel>,
    mut s: ResMut<Settings>,
    roots: Query<Entity, With<SettingsRoot>>,
    mut texts: Query<(&mut Text, Option<&SetValue>, Option<&SlotText>, Option<&SetHint>)>,
    mut slots: Query<(&SlotBox, &mut BackgroundColor)>,
    mut wipe: Query<&mut Node, With<SetWipe>>,
    mut sfx: MessageWriter<Sfx>,
) {
    if !ui.open {
        return;
    }
    let rows = R_DONE - ROW0 + 1;
    if !ui.armed {
        ui.armed = true;
    } else if let Some((b, col)) = ui.capture {
        // ждём клавишу: Esc или B — отмена, Backspace — убрать
        if keys.just_pressed(KeyCode::Escape) || (*device == Device::Pad && input.back) {
            ui.capture = None;
        } else if keys.just_pressed(KeyCode::Backspace) {
            s.keys[b][col] = None;
            ui.capture = None;
        } else if let Some(k) = keys.get_just_pressed().copied().find(|k| KEY_NAMES.iter().any(|(c, _)| c == k)) {
            // клавиша уходит из других мест, чтобы одна кнопка не делала два дела
            for slot in s.keys.iter_mut().flatten() {
                if *slot == Some(k) {
                    *slot = None;
                }
            }
            s.keys[b][col] = Some(k);
            ui.capture = None;
            sfx.write(Sfx::Coin);
        }
    } else {
        if !(ROW0..=R_DONE).contains(&sel.0) {
            sel.0 = R_VOLUME;
        }
        let i = sel.0 - ROW0;
        if input.up {
            sel.0 = ROW0 + (i + rows - 1) % rows;
            if WEB && sel.0 == R_VSYNC {
                sel.0 -= 1;
            }
            sfx.write(Sfx::Click);
        }
        if input.down {
            sel.0 = ROW0 + (i + 1) % rows;
            if WEB && sel.0 == R_VSYNC {
                sel.0 += 1;
            }
            sfx.write(Sfx::Click);
        }
        let d = input.right as i32 - input.left as i32;
        let key_row = (R_KEYS..R_RESET).contains(&sel.0);
        if d != 0 {
            match sel.0 {
                R_VOLUME | R_MUSIC | R_SFX => {
                    let v = match sel.0 {
                        R_VOLUME => &mut s.volume,
                        R_MUSIC => &mut s.music,
                        _ => &mut s.sfx,
                    };
                    *v = ((*v * 10.0).round() + d as f32).clamp(0.0, 10.0) / 10.0;
                    // музыку и так слышно, а эффекты — пробным звуком
                    if sel.0 != R_MUSIC {
                        sfx.write(Sfx::Beep);
                    }
                }
                R_FPS => s.show_fps = !s.show_fps,
                R_PING => s.show_ping = !s.show_ping,
                R_VSYNC => s.vsync = !s.vsync,
                R_CAP => s.fps_cap = next_cap(s.fps_cap, d),
                _ if key_row => ui.col = if d > 0 { 1 } else { 0 },
                _ => {}
            }
            sfx.write(Sfx::Click);
        }
        if let Some(col) = input.pick {
            if key_row {
                ui.col = col.min(1);
                ui.capture = Some((sel.0 - R_KEYS, ui.col));
            }
        } else if input.confirm {
            match sel.0 {
                R_FPS => s.show_fps = !s.show_fps,
                R_PING => s.show_ping = !s.show_ping,
                R_VSYNC => s.vsync = !s.vsync,
                R_CAP => s.fps_cap = next_cap(s.fps_cap, 1),
                R_RESET => s.keys = DEFAULT_KEYS,
                R_DONE => close(&mut commands, &mut ui, &mut sel, &roots),
                _ if key_row => ui.capture = Some((sel.0 - R_KEYS, ui.col)),
                _ => {}
            }
            sfx.write(Sfx::Click);
        } else if input.back {
            close(&mut commands, &mut ui, &mut sel, &roots);
        }
    }
    if !ui.open {
        return;
    }
    let onoff = |b: bool| if b { "вкл" } else { "выкл" };
    let bar = |v: f32| format!("{}%  {}", (v * 100.0).round(), "█".repeat((v * 10.0).round() as usize));
    for (mut t, value, slot, hint) in &mut texts {
        let v = if let Some(v) = value {
            match v.0 {
                R_VOLUME => bar(s.volume),
                R_MUSIC => bar(s.music),
                R_SFX => bar(s.sfx),
                R_FPS => onoff(s.show_fps).to_string(),
                R_VSYNC => onoff(s.vsync).to_string(),
                R_CAP if s.fps_cap == 0 => "нет".to_string(),
                R_CAP => s.fps_cap.to_string(),
                _ => onoff(s.show_ping).to_string(),
            }
        } else if let Some(sl) = slot {
            if ui.capture == Some((sl.0, sl.1)) { "жми…".to_string() } else { s.keys[sl.0][sl.1].map(key_name).unwrap_or("—").to_string() }
        } else if hint.is_some() {
            if ui.capture.is_some() { "отмена".into() } else { "закрыть".into() }
        } else {
            continue;
        };
        if t.0 != v {
            t.0 = v;
        }
    }
    for mut n in &mut wipe {
        n.display = if ui.capture.is_some() { Display::Flex } else { Display::None };
    }
    for (b, mut bg) in &mut slots {
        bg.0 = if ui.capture == Some((b.0, b.1)) {
            T_MINT
        } else if sel.0 == R_KEYS + b.0 && ui.col == b.1 {
            MARKER
        } else {
            PANEL_KEY
        };
    }
}

fn close(commands: &mut Commands, ui: &mut SettingsUi, sel: &mut Sel, roots: &Query<Entity, With<SettingsRoot>>) {
    ui.open = false;
    sel.0 = ui.prev_sel;
    for e in roots {
        commands.entity(e).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        let mut s = Settings { volume: 0.3, music: 0.1, sfx: 1.0, show_fps: true, vsync: false, fps_cap: 120, name: "Ёжик".into(), id: "00ff".into(), look: "krysa,pom".into(), ..default() };
        s.keys[Bind::Action as usize] = [Some(KeyCode::KeyL), None];
        assert_eq!(Settings::from_text(&s.to_text()), s);
        assert_eq!(Ctl::Jump.binds().iter().map(|&b| s.name(b)).collect::<Vec<_>>(), ["W", "L"]);
        // старый файл без строк про кадры — как было: VSync, без лимита; чужое число лимита не берём
        assert!(Settings::from_text("volume=1").vsync);
        assert_eq!(Settings::from_text("fps_cap=75").fps_cap, 0);
        assert_eq!((next_cap(0, -1), next_cap(120, 1), next_cap(30, 1)), (120, 0, 60));
    }
}
