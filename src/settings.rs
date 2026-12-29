//! Личные параметры и раскладка. Общие настройки матча остаются в подвале.
use bevy::ecs::schedule::SystemCondition;
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::window::{PresentMode, PrimaryWindow};
use bevy::winit::{UpdateMode, WinitSettings};

use crate::audio::{AudioSettings, Sfx};
use crate::flow::{AppState, MenuInput};
use crate::ui::*;

mod menu;
mod options;
pub mod reticle;
pub use menu::{SettingsUi, open_settings, settings_update};
pub use options::Opt;
use options::Values;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Key(KeyCode),
    Mouse(MouseButton),
}
impl Button {
    fn label(self) -> &'static str {
        match self {
            Self::Key(k) => key_name(k),
            Self::Mouse(b) => match b {
                MouseButton::Left => "ЛКМ",
                MouseButton::Right => "ПКМ",
                MouseButton::Middle => "СКМ",
                MouseButton::Back => "М4",
                MouseButton::Forward => "М5",
                _ => "?",
            },
        }
    }
    fn encode(self) -> String {
        match self {
            Self::Key(k) => format!("{k:?}"),
            Self::Mouse(_) => self.label().into(),
        }
    }
    fn parse(v: &str) -> Option<Self> {
        KEY_NAMES
            .iter()
            .map(|(k, _)| Self::Key(*k))
            .chain([MouseButton::Left, MouseButton::Right, MouseButton::Middle, MouseButton::Back, MouseButton::Forward].map(Self::Mouse))
            .find(|b| b.encode() == v)
    }
}

/// Одна кнопка — одно движение тела, во всех играх одинаковое (docs/CONTROLS.html).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bind {
    Up,
    Down,
    Left,
    Right,
    Paw,
    Jump,
    Fast,
    Duck,
    Aim,
    Take,
    Reload,
    Swap,
    Main,
    Side,
    Knife,
    Inspect,
    View,
    Gestures,
    Pause,
    Talk,
    Throw,
}
impl Bind {
    pub const ALL: [Self; 21] = [
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Paw,
        Self::Jump,
        Self::Fast,
        Self::Duck,
        Self::Aim,
        Self::Take,
        Self::Reload,
        Self::Swap,
        Self::Main,
        Self::Side,
        Self::Knife,
        Self::Inspect,
        Self::View,
        Self::Gestures,
        Self::Pause,
        Self::Talk,
        Self::Throw,
    ];
    pub fn label(self) -> &'static str {
        [
            "Вверх",
            "Вниз",
            "Влево",
            "Вправо",
            "Лапа: толкнуть / огонь",
            "Прыжок / ручник",
            "Быстрее: бег / рывок",
            "Присесть / подкат",
            "Прицел / фонарь",
            "Взять / открыть",
            "Перезарядка",
            "Сменить оружие",
            "Основное",
            "Пистолет",
            "Нож",
            "Осмотреть",
            "Сменить вид",
            "Колесо жестов",
            "Пауза",
            "Говорить",
            "Бросить вещь",
        ][self as usize]
    }
    /// Имя в файле настроек. «action», «alt» и «fire» остались с тех пор, когда у игр было две раскладки.
    fn key(self) -> &'static str {
        ["up", "down", "left", "right", "fire", "action", "alt", "duck", "aim", "take", "reload", "swap", "main", "side", "knife", "inspect", "view", "gestures", "pause", "talk", "throw"]
            [self as usize]
    }
}

/// Кнопка в подсказках: какая это клавиша, решают настройки. WASD, мыши и перезарядки тут нет нарочно: их не подписываем.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ctl {
    Paw,
    Jump,
    Fast,
    Duck,
    Aim,
    Take,
    /// Тот же прыжок за рулём и то же «взять» в «Шухере»: осваивают их отдельно.
    Handbrake,
    Mask,
    /// «Сёрф» и «На крыльях»: вернуться на трассу.
    Reset,
    /// Ствол: все три сразу и порознь — у самих стволов.
    Swap,
    Main,
    Side,
    Knife,
    /// «Не глуши»: третий слот, нож на поясе и бросок.
    Third,
    Blade,
    Throw,
    View,
    Gestures,
}

impl Ctl {
    pub fn bind(self) -> Bind {
        match self {
            Self::Paw => Bind::Paw,
            Self::Jump | Self::Handbrake => Bind::Jump,
            Self::Fast => Bind::Fast,
            Self::Duck => Bind::Duck,
            Self::Aim => Bind::Aim,
            Self::Take | Self::Mask => Bind::Take,
            Self::Reset => Bind::Reload,
            Self::Swap | Self::Blade => Bind::Swap,
            Self::Main => Bind::Main,
            Self::Side => Bind::Side,
            Self::Knife | Self::Third => Bind::Knife,
            Self::View => Bind::View,
            Self::Gestures => Bind::Gestures,
            Self::Throw => Bind::Throw,
        }
    }
    /// То же на геймпаде; в подсказке — первая.
    pub fn pad(self) -> &'static [GamepadButton] {
        use GamepadButton::*;
        match self {
            Self::Paw => &[RightTrigger2],
            Self::Jump | Self::Handbrake => &[South],
            Self::Fast => &[RightTrigger, LeftThumb],
            Self::Duck => &[East],
            Self::Aim => &[LeftTrigger2],
            Self::Take | Self::Mask | Self::Reset => &[West],
            Self::Swap | Self::Main | Self::Side | Self::Third => &[North],
            Self::Knife | Self::Blade => &[RightThumb],
            Self::View => &[Select],
            // В «Не глуши» колесо жестов отключено.
            Self::Gestures | Self::Throw => &[LeftTrigger],
        }
    }
    /// Что осваивают нажатиями. Вид и возврат на трассу подписаны только в паузе.
    pub const SKILLS: [Self; 10] = [Self::Paw, Self::Jump, Self::Fast, Self::Duck, Self::Aim, Self::Take, Self::Handbrake, Self::Mask, Self::Swap, Self::Gestures];
    fn skill(self) -> Option<usize> {
        let whole = if matches!(self, Self::Main | Self::Side | Self::Knife) { Self::Swap } else { self };
        Self::SKILLS.iter().position(|c| *c == whole)
    }
}

/// Столько нажатий (или секунд удержания) — и подсказка больше не нужна, ни в этом раунде, ни в следующих.
const LEARNED: u8 = 3;

type Keys = [[Option<Button>; 2]; Bind::ALL.len()];
const CTRL_DUCK: [Option<Button>; 2] = [Some(Button::Key(KeyCode::ControlLeft)), Some(Button::Key(KeyCode::KeyC))];
/// Присед. В браузере Ctrl вместе с W закроет вкладку: там C, а Ctrl — только если игрок назначит сам.
const fn duck_keys(web: bool) -> [Option<Button>; 2] {
    if web { [CTRL_DUCK[1], None] } else { CTRL_DUCK }
}
/// Номер раскладки в сохранённых настройках; старым один раз ставим нынешнюю (см. `parse`).
/// 2 — Ctrl у приседа в браузере заменён, 3 — раскладка одна на все игры, J — лапа.
const KEYS_VERSION: u8 = 3;
const DEFAULT_KEYS: Keys = [
    [Some(Button::Key(KeyCode::KeyW)), Some(Button::Key(KeyCode::ArrowUp))],
    [Some(Button::Key(KeyCode::KeyS)), Some(Button::Key(KeyCode::ArrowDown))],
    [Some(Button::Key(KeyCode::KeyA)), Some(Button::Key(KeyCode::ArrowLeft))],
    [Some(Button::Key(KeyCode::KeyD)), Some(Button::Key(KeyCode::ArrowRight))],
    [Some(Button::Mouse(MouseButton::Left)), Some(Button::Key(KeyCode::KeyJ))],
    [Some(Button::Key(KeyCode::Space)), None],
    [Some(Button::Key(KeyCode::ShiftLeft)), Some(Button::Key(KeyCode::KeyK))],
    duck_keys(cfg!(target_arch = "wasm32")),
    [Some(Button::Mouse(MouseButton::Right)), None],
    [Some(Button::Key(KeyCode::KeyE)), None],
    [Some(Button::Key(KeyCode::KeyR)), None],
    [Some(Button::Key(KeyCode::KeyQ)), None],
    [Some(Button::Key(KeyCode::Digit1)), None],
    [Some(Button::Key(KeyCode::Digit2)), None],
    [Some(Button::Key(KeyCode::Digit3)), None],
    [Some(Button::Key(KeyCode::KeyF)), None],
    [Some(Button::Key(KeyCode::KeyV)), None],
    [Some(Button::Key(KeyCode::KeyG)), None],
    [Some(Button::Key(KeyCode::Escape)), Some(Button::Key(KeyCode::KeyP))],
    [Some(Button::Key(KeyCode::KeyB)), None],
    [Some(Button::Key(KeyCode::KeyX)), None],
];

/// Клавиши, которые можно назначить, и как они подписаны.
const KEY_NAMES: &[(KeyCode, &str)] = {
    use KeyCode::*;
    &[
        (KeyA, "A"),
        (KeyB, "B"),
        (KeyC, "C"),
        (KeyD, "D"),
        (KeyE, "E"),
        (KeyF, "F"),
        (KeyG, "G"),
        (KeyH, "H"),
        (KeyI, "I"),
        (KeyJ, "J"),
        (KeyK, "K"),
        (KeyL, "L"),
        (KeyM, "M"),
        (KeyN, "N"),
        (KeyO, "O"),
        (KeyP, "P"),
        (KeyQ, "Q"),
        (KeyR, "R"),
        (KeyS, "S"),
        (KeyT, "T"),
        (KeyU, "U"),
        (KeyV, "V"),
        (KeyW, "W"),
        (KeyX, "X"),
        (KeyY, "Y"),
        (KeyZ, "Z"),
        (Digit0, "0"),
        (Digit1, "1"),
        (Digit2, "2"),
        (Digit3, "3"),
        (Digit4, "4"),
        (Digit5, "5"),
        (Digit6, "6"),
        (Digit7, "7"),
        (Digit8, "8"),
        (Digit9, "9"),
        (ArrowUp, "↑"),
        (ArrowDown, "↓"),
        (ArrowLeft, "←"),
        (ArrowRight, "→"),
        (Space, "Пробел"),
        (ShiftLeft, "Shift"),
        (ShiftRight, "П.Shift"),
        (ControlLeft, "Ctrl"),
        (ControlRight, "П.Ctrl"),
        (AltLeft, "Alt"),
        (AltRight, "П.Alt"),
        (Enter, "Enter"),
        (Tab, "Tab"),
        (Escape, "Esc"),
        (Backspace, "Backspace"),
        (Comma, ","),
        (Period, "."),
        (Slash, "/"),
        (Semicolon, ";"),
        (Quote, "'"),
        (BracketLeft, "["),
        (BracketRight, "]"),
        (Minus, "-"),
        (Equal, "="),
        (Backquote, "`"),
        (Backslash, "\\"),
        (Numpad0, "Num0"),
        (Numpad1, "Num1"),
        (Numpad2, "Num2"),
        (Numpad3, "Num3"),
        (Numpad4, "Num4"),
        (Numpad5, "Num5"),
        (Numpad6, "Num6"),
        (Numpad7, "Num7"),
        (Numpad8, "Num8"),
        (Numpad9, "Num9"),
    ]
};

pub fn key_name(k: KeyCode) -> &'static str {
    KEY_NAMES.iter().find(|(c, _)| *c == k).map(|(_, n)| *n).unwrap_or("?")
}

#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Settings {
    values: Values,
    pub keys: Keys,
    pub last_hand: u8,
    /// Имя в игре по сети (пусто — имя чушпана).
    pub name: String,
    /// Случайный id этого игрока: сервер по нему пускает только в один подвал.
    pub id: String,
    /// Вид из гардероба: ключи чушпана и шапки («enot,ush»), не номера — порядок в `art_data` может смениться.
    pub look: String,
    /// Сколько раз нажал каждую из `Ctl::SKILLS`, не больше `LEARNED`.
    learned: [u8; Ctl::SKILLS.len()],
}

impl Default for Settings {
    fn default() -> Self {
        Settings { values: default(), keys: DEFAULT_KEYS, last_hand: 0, name: String::new(), id: String::new(), look: String::new(), learned: default() }
    }
}

impl Settings {
    pub fn active(&self, b: Bind, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, edge: bool) -> bool {
        self.keys[b as usize].iter().flatten().any(|&button| match button {
            Button::Mouse(m) => {
                if edge {
                    mouse.just_pressed(m)
                } else {
                    mouse.pressed(m)
                }
            }
            Button::Key(k) => {
                let hit = |k| if edge { keys.just_pressed(k) } else { keys.pressed(k) };
                hit(k)
                    || (b == Bind::Duck
                        && k == KeyCode::ControlLeft
                        && self.keys[b as usize] == DEFAULT_KEYS[b as usize]
                        && !self.keys.iter().flatten().any(|s| *s == Some(Button::Key(KeyCode::ControlRight)))
                        && hit(KeyCode::ControlRight))
            }
        })
    }
    /// Подсказка к этой кнопке больше не нужна.
    pub fn knows(&self, c: Ctl) -> bool {
        self.on(Opt::Skip) || c.skill().is_none_or(|i| self.learned[i] >= LEARNED)
    }
    pub fn learn(&mut self, c: Ctl) {
        if let Some(i) = c.skill() {
            self.learned[i] = (self.learned[i] + 1).min(LEARNED);
        }
    }
    /// Нажато клавишей, мышью или на геймпаде.
    pub fn pressed(&self, c: Ctl, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, pads: &Query<&Gamepad>, edge: bool) -> bool {
        self.active(c.bind(), keys, mouse, edge) || pads.iter().any(|p| if edge { p.any_just_pressed(c.pad().iter().copied()) } else { p.any_pressed(c.pad().iter().copied()) })
    }
    pub fn name(&self, b: Bind) -> String {
        self.keys[b as usize].iter().flatten().next().map(|k| k.label()).unwrap_or("—").into()
    }
    fn to_text(&self) -> String {
        let mut s = format!("name={}\nid={}\nlook={}\nkeys={KEYS_VERSION}\nlearned={}\n", self.name, self.id, self.look, self.learned.map(|n| n.to_string()).join(","));
        self.save_options(&mut s);
        for b in Bind::ALL {
            let ks: Vec<String> = self.keys[b as usize].iter().map(|k| k.map(Button::encode).unwrap_or_default()).collect();
            s.push_str(&format!("{}={}\n", b.key(), ks.join(",")));
        }
        s
    }

    fn from_text(text: &str) -> Settings {
        Self::parse(text, DEFAULT_KEYS[Bind::Duck as usize])
    }
    fn parse(text: &str, duck: [Option<Button>; 2]) -> Settings {
        let mut s = Settings::default();
        s.keys[Bind::Duck as usize] = duck;
        s.load_options(text);
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k {
                "name" => s.name = v.chars().take(12).collect(),
                "id" if v.bytes().all(|b| b.is_ascii_hexdigit()) => s.id = v.to_string(),
                "look" => s.look = v.to_string(),
                "learned" => s.learned.iter_mut().zip(v.split(',')).for_each(|(n, v)| *n = v.parse().unwrap_or(0).min(LEARNED)),
                _ => {
                    if let Some(b) = Bind::ALL.iter().find(|b| b.key() == k) {
                        let mut slots = v.split(',');
                        for slot in &mut s.keys[*b as usize] {
                            *slot = slots.next().and_then(Button::parse);
                        }
                    }
                }
            }
        }
        let version = text.lines().find_map(|l| l.strip_prefix("keys=")?.parse().ok()).unwrap_or(0);
        // В прежней раскладке игрок мог назначить X сам. Не дублируем его кнопку.
        if !text.lines().any(|l| l.starts_with("throw="))
            && Bind::ALL.into_iter().any(|b| b != Bind::Throw && s.keys[b as usize].contains(&Some(Button::Key(KeyCode::KeyX))))
        {
            s.keys[Bind::Throw as usize] = [None; 2];
        }
        // раньше Ctrl стоял на приседе и в браузере
        if version < 2 && s.keys[Bind::Duck as usize] == CTRL_DUCK {
            s.keys[Bind::Duck as usize] = duck;
        }
        // раньше J прыгала вместе с Пробелом, а колёсико стволы не меняло; своё назначение не трогаем
        if version < 3 {
            let [key_j, space] = [KeyCode::KeyJ, KeyCode::Space].map(|k| Some(Button::Key(k)));
            if s.keys[Bind::Jump as usize] == [space, key_j] {
                s.keys[Bind::Jump as usize] = DEFAULT_KEYS[Bind::Jump as usize];
            }
            if s.keys[Bind::Paw as usize] == [Some(Button::Mouse(MouseButton::Left)), None] && !s.keys.iter().flatten().any(|k| *k == key_j) {
                s.keys[Bind::Paw as usize][1] = key_j;
            }
            s.change(Opt::Wheel, 1);
        }
        s
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn settings_path() -> Option<std::path::PathBuf> {
    let base =
        std::env::var_os("APPDATA").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(base.join("chushpany").join("settings.txt"))
}

/// Любая паника — ещё и в `crash.txt` рядом с настройками: у релиза на Windows консоли нет.
#[cfg(not(target_arch = "wasm32"))]
pub fn log_panics() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // ponytail: файл только растёт, пара килобайт на падение
        let file = settings_path().map(|p| p.with_file_name("crash.txt")).and_then(|p| {
            std::fs::create_dir_all(p.parent()?).ok()?;
            std::fs::File::options().append(true).create(true).open(p).ok()
        });
        if let Some(mut f) = file {
            let at = std::time::UNIX_EPOCH.elapsed().unwrap_or_default().as_secs();
            let _ = std::io::Write::write_fmt(&mut f, format_args!("unix {at}, {}, {}\n{info}\n{}\n", crate::net::build_id(), std::env::consts::OS, std::backtrace::Backtrace::force_capture()));
        }
        usual(info);
    }));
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
        // `CHUSHPANY_SET="opt.Mirror=1 opt.Shadows=0"` — настройки прогона или снимка
        let mut s = if self.persist { load() } else { std::env::var("CHUSHPANY_SET").map_or_else(|_| default(), |v| Settings::from_text(&v.replace(' ', "\n"))) };
        if s.id.is_empty() {
            s.id = format!("{:016x}", rand::random::<u64>());
        }
        app.insert_resource(s)
            .init_resource::<NetStats>()
            .init_resource::<SettingsUi>()
            .init_resource::<reticle::Reticles>()
            .add_systems(PostUpdate, large_text)
            .add_systems(Startup, spawn_stats)
            .add_systems(
                Update,
                (
                    apply_volume,
                    apply_display,
                    reticle::refresh.run_if(resource_changed::<Settings>),
                    apply_frames.run_if(resource_changed::<Settings>.or_eager(state_changed::<AppState>)),
                    update_stats,
                    perf_log.run_if(perf_on),
                ),
            );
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

fn apply_volume(s: Res<Settings>, windows: Query<&Window, With<PrimaryWindow>>, mut audio: ResMut<AudioSettings>) {
    audio.master = if s.on(Opt::Mute) && windows.iter().any(|w| !w.focused) { 0. } else { s.factor(Opt::Volume) };
    audio.music = s.factor(Opt::Music);
    audio.sfx = s.factor(Opt::Sfx);
    audio.ambient = s.factor(Opt::Ambient);
}

/// Лимит кадров на выбор; 0 — без лимита.
const CAPS: [u16; 4] = [0, 30, 60, 120];

/// VSync — режим показа окна; лимит — пауза между кадрами в цикле winit (он же работает и в браузере,
/// но выше частоты экрана браузер кадров не даст), в меню — не больше 60, в фоне — 15. Без окна (`--headless`) нечего менять.
fn apply_frames(s: Res<Settings>, state: Res<State<AppState>>, mut windows: Query<&mut Window, With<PrimaryWindow>>, winit: Option<ResMut<WinitSettings>>) {
    // замер (`CHUSHPANY_PERF=1`): без vsync и без лимита — сколько кадров машина вытянет
    let perf = perf_on();
    let present = if s.on(Opt::Sync) && !perf { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
    for mut w in &mut windows {
        if w.present_mode != present {
            w.present_mode = present;
        }
    }
    let Some(mut winit) = winit else { return };
    // бегают чушпаны только в подвале и мини-игре, на остальных экранах больше 60 кадров ни к чему
    let play = matches!(state.get(), AppState::Lobby | AppState::MiniGame);
    let cap = if perf {
        0
    } else if play || (1..=60).contains(&s.fps_cap()) {
        s.fps_cap()
    } else {
        60
    };
    let mode = match cap {
        0 => UpdateMode::Continuous,
        // ждём только таймер: нажатия не будят цикл раньше срока, а копятся до кадра
        n => UpdateMode::Reactive {
            wait: std::time::Duration::from_secs_f64(1.0 / n as f64),
            react_to_device_events: false,
            react_to_user_events: false,
            react_to_window_events: false,
        },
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

fn perf_log(
    main: Res<PerfMain>,
    state: Res<State<AppState>>,
    game: Res<State<crate::minigames::Game>>,
    mut acc: Local<(Vec<f32>, f32, String)>,
    mut last: Local<Option<bevy::platform::time::Instant>>,
) {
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
    if s.on(Opt::Fps) {
        parts.push(format!("{:.0} FPS", *fps));
    }
    if s.on(Opt::Ping) {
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

pub fn hold(state: &mut (bool, bool), down: bool, toggle: bool) -> bool {
    if !toggle {
        state.1 = down;
    } else if down && !state.0 {
        state.1 = !state.1;
    }
    state.0 = down;
    state.1
}

impl Settings {
    pub fn aim_or_stab(&self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, pads: &Query<&Gamepad>, knife: bool, zoom: &mut (bool, bool)) -> bool {
        let down = self.pressed(Ctl::Aim, keys, mouse, pads, false);
        // Укол не защёлкивается вместе с прицелом. Учитываем и клик, закончившийся за один кадр.
        if knife {
            *zoom = (down, false);
            return down || self.pressed(Ctl::Aim, keys, mouse, pads, true);
        }
        hold(zoom, down, self.on(Opt::Zoom))
    }
    pub fn view(&self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, pads: &Query<&Gamepad>) -> bool {
        self.pressed(Ctl::View, keys, mouse, pads, false)
    }
    pub fn zoom_speed(&self, ads: f32, scope: bool) -> f32 {
        1. + ads * (self.factor(if scope { Opt::Scope } else { Opt::Ads }) - 1.)
    }
    pub fn motion(&self, delta: Vec2, filter: &mut Vec2, dt: f32) -> Vec2 {
        let axis = |k, flip| self.factor(k) * if self.on(flip) { -1. } else { 1. };
        let scale = Vec2::new(axis(Opt::Horizontal, Opt::InvertX), axis(Opt::Vertical, Opt::InvertY)) * self.factor(Opt::Sense);
        let delay = self.factor(Opt::Smooth) * 0.07;
        let total = delta * scale + *filter;
        *filter = if delay > 0. { total * (-dt / delay).exp() } else { Vec2::ZERO };
        total - *filter
    }
    pub fn dim_flashes(&self) -> bool {
        self.on(Opt::Flashes) || self.on(Opt::Simple)
    }
}

fn apply_display(
    s: Res<Settings>,
    mut eyes: ResMut<crate::space::Eyes>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut cams: Query<(&Projection, &mut Msaa), With<Camera2d>>,
    mut last: Local<Option<(i32, i32)>>,
) {
    if s.is_changed() {
        (eyes.fov, eyes.car) = (s.val(Opt::Fov) as f32, s.val(Opt::CarFov) as f32);
        eyes.left = s.on(Opt::LeftHand);
    }
    for (p, mut msaa) in &mut cams {
        let want = if matches!(p, Projection::Perspective(_)) && s.on(Opt::Msaa) { Msaa::Sample4 } else { Msaa::Off };
        msaa.set_if_neq(want);
    }
    if cfg!(target_arch = "wasm32") {
        return;
    }
    let Ok(mut w) = windows.single_mut() else { return };
    let pair = (s.val(Opt::Window), s.val(Opt::Resolution));
    if *last == Some(pair) {
        return;
    }
    use bevy::window::{MonitorSelection, VideoModeSelection, WindowMode};
    if last.is_some() || pair.0 != 0 || matches!(w.mode, WindowMode::Windowed) {
        w.mode = match pair.0 {
            1 => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            2 => WindowMode::Fullscreen(MonitorSelection::Current, VideoModeSelection::Current),
            _ => WindowMode::Windowed,
        };
        if pair.0 == 0 {
            let (x, y) = [(960., 540.), (1280., 720.), (1600., 900.), (1920., 1080.), (2560., 1440.)][pair.1 as usize];
            w.resolution.set(x, y);
        }
    }
    *last = Some(pair);
}

#[derive(Component)]
struct OriginalFont(f32);

fn large_text(mut commands: Commands, s: Res<Settings>, mut fonts: Query<(Entity, &mut TextFont, Option<&OriginalFont>)>) {
    for (e, mut f, original) in &mut fonts {
        let FontSize::Px(px) = f.font_size else { continue };
        let size = original.map_or(px, |n| n.0);
        if size >= 25. {
            continue;
        }
        if original.is_none() && s.on(Opt::Large) {
            commands.entity(e).insert(OriginalFont(px));
        }
        let want = if s.on(Opt::Large) { size * 1.15 } else { size };
        if px != want {
            f.font_size = FontSize::Px(want);
        }
    }
}
impl Settings {
    pub fn shadow(&self, cam: &Transform, position: Vec3) -> bool {
        match self.val(Opt::Shadows) {
            0 => false,
            1 => position.distance_squared(cam.translation) < 160. * 160.,
            _ => true,
        }
    }
    pub fn particle(&self, e: Entity) -> bool {
        let stride = [4, 2, 1][self.effects() as usize];
        e.to_bits() % stride == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn throw_key_respects_existing_bindings() {
        assert_eq!(Settings::from_text("keys=3").name(Ctl::Throw.bind()), "X");
        let old = Settings::from_text("keys=3\ntake=KeyX,");
        assert_eq!((old.name(Bind::Take).as_str(), old.name(Bind::Throw).as_str()), ("X", "—"));
        let rebound = Settings::from_text("keys=3\nthrow=KeyL,");
        let prefs = Settings::from_text(&rebound.to_text());
        let (mut keys, mouse) = (ButtonInput::default(), ButtonInput::default());
        keys.press(KeyCode::KeyX);
        assert!(!prefs.active(Bind::Throw, &keys, &mouse, false));
        keys.press(KeyCode::KeyL);
        keys.clear();
        assert!(prefs.active(Bind::Throw, &keys, &mouse, false));
        keys.release(KeyCode::KeyL);
        assert!(!prefs.active(Bind::Throw, &keys, &mouse, false));
    }
    #[test]
    fn settings_round_trip() {
        let mut s = Settings::from_text("volume=0.3\nmusic=0.1\nsfx=1\nfps=1\nvsync=0\nfps_cap=120\nname=Ёжик\nid=00ff\nlook=krysa,pom\naction=KeyL,");
        assert_eq!(s.name(Bind::Jump), "L");
        assert_eq!((s.val(Opt::Volume), s.fps_cap(), s.on(Opt::Sync)), (30, 120, false));
        assert!(!s.on(Opt::Adaptive));
        s.keys[Bind::Aim as usize][1] = Some(Button::Mouse(MouseButton::Back));
        s.change(Opt::Sense, 143);
        s.change(Opt::Slot, 2);
        s.change(Opt::Red, 17);
        let code = s.code(2);
        s.change(Opt::Slot, 1);
        assert_eq!(s.val(Opt::Red), 255);
        assert!(!s.import(1, "BAD"));
        assert!(s.import(1, &code));
        assert_eq!(s.val(Opt::Red), 17);
        assert_eq!(Settings::from_text(&s.to_text()), s);
        for group in 0..options::SECTIONS.len() {
            s.reset_group(group);
        }
        assert_eq!((s.id.as_str(), s.name.as_str(), s.look.as_str()), ("00ff", "Ёжик", "krysa,pom"));
        assert_eq!(s.values, Settings::default().values);
        assert_eq!(Settings::from_text("fps_cap=75").fps_cap(), 0);
    }
    /// Старая раскладка по умолчанию сменилась новой, своё назначение осталось; освоенное хранится и второй раз не сбрасывается.
    #[test]
    fn old_keys_move_to_the_single_layout() {
        let names = |s: &Settings, b: Bind| s.keys[b as usize].map(|k| k.map_or("", Button::label));
        let old = Settings::from_text("keys=2\nopt.Wheel=0\naction=Space,KeyJ\nalt=ShiftLeft,KeyK\nfire=ЛКМ,\n");
        assert_eq!([Bind::Paw, Bind::Jump, Bind::Fast].map(|b| names(&old, b)), [["ЛКМ", "J"], ["Пробел", ""], ["Shift", "K"]]);
        assert!(old.on(Opt::Wheel) && old == Settings::default());
        let own = Settings::from_text("keys=2\naction=KeyL,KeyJ\nfire=ЛКМ,\n");
        assert_eq!([Bind::Paw, Bind::Jump].map(|b| names(&own, b)), [["ЛКМ", ""], ["L", "J"]]);
        let mut s = own;
        s.change(Opt::Wheel, 0);
        for n in 0..5 {
            assert_eq!(s.knows(Ctl::Side), n >= 3);
            s.learn(Ctl::Swap);
        }
        assert!(!s.knows(Ctl::Jump) && s.knows(Ctl::View));
        assert_eq!(Settings::from_text(&s.to_text()), s);
    }
    #[test]
    fn web_duck_is_not_ctrl() {
        let web = |text: &str| Settings::parse(text, duck_keys(true)).name(Bind::Duck);
        let old = format!("{}=ControlLeft,KeyC\n", Bind::Duck.key());
        // новый игрок и тот, у кого сохранён прежний Ctrl
        assert_eq!([web(""), web(&old)], ["C", "C"]);
        // назначил Ctrl сам — остаётся
        let mut s = Settings::parse(&old, duck_keys(true));
        s.keys[Bind::Duck as usize] = CTRL_DUCK;
        assert_eq!(web(&s.to_text()), "Ctrl");
        // на компьютере всё по-прежнему
        assert_eq!(Settings::from_text(&old).name(Bind::Duck), "Ctrl");
    }
    #[test]
    fn quality_presets_do_not_enable_dynamic_detail() {
        let mut s = Settings::default();
        for v in 0..=3 {
            s.change(Opt::Quality, v);
            assert!(!s.on(Opt::Adaptive));
        }
        s.change(Opt::Adaptive, 1);
        assert!(Settings::from_text(&s.to_text()).on(Opt::Adaptive));
        s.reset_group(0);
        assert!(!s.on(Opt::Adaptive));
    }
    #[test]
    fn knife_right_click_never_latches() {
        use bevy::ecs::system::RunSystemOnce;
        World::new().run_system_once(|pads: Query<&Gamepad>| {
            let mut s = Settings::default();
            if !s.on(Opt::Zoom) {
                s.change(Opt::Zoom, 1);
            }
            let (keys, mut mouse, mut zoom) = (ButtonInput::default(), ButtonInput::default(), (false, true));
            let stab = |mouse: &ButtonInput<MouseButton>, zoom: &mut (bool, bool)| s.aim_or_stab(&keys, mouse, &pads, true, zoom);
            assert!(!stab(&mouse, &mut zoom));
            mouse.press(MouseButton::Right);
            assert!(stab(&mouse, &mut zoom));
            mouse.clear();
            mouse.release(MouseButton::Right);
            assert!(!stab(&mouse, &mut zoom));
            assert!(!s.aim_or_stab(&keys, &mouse, &pads, false, &mut zoom));
        }).unwrap();
    }

    #[test]
    fn aim_and_toggle() {
        let mut s = Settings::default();
        s.change(Opt::InvertY, 1);
        s.change(Opt::Sense, 150);
        s.change(Opt::Scope, 25);
        assert_eq!(s.motion(Vec2::ONE, &mut Vec2::default(), 0.1), Vec2::new(1.5, -1.5));
        assert_eq!(s.zoom_speed(1., true), 0.25);
        let mut state = (false, false);
        assert_eq!([true, true, false, true, false].map(|down| hold(&mut state, down, true)), [true, true, true, false, false]);
    }
}
