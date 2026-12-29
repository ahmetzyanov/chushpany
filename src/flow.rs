//! Ход ночи: меню → подвал (лобби-локация, `lobby.rs`) → испытания (серии раундов) → итоги/беда → ларёк → … → рассвет → пьедестал.
//!
//! Решения игроков, которые меняют общую игру («готов», покупка), идут командами (`Outbox` → `TickIn`):
//! без сети они применяются в следующем кадре, по сети — у всех в одном такте.
use bevy::prelude::*;
use bevy::text::ComputedTextBlock;
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;
use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::art::{Art, CHARACTERS, HATS};
use crate::audio::Sfx;
use crate::common::*;
use crate::lobby::{BoardUi, Night, WardrobeUi};
use crate::minigames::{Game, Mode};
use crate::net::proto::Cmd;
use crate::net::{LocalInput, Net, Outbox, TickIn};
use crate::palette;
use crate::scenery;
use crate::settings::{open_settings, settings_update, Bind, Ctl, Opt, Settings, SettingsUi};
use crate::ui::*;
use crate::update;

// ================================================================= темп ночи
// Таймеры фаз в одном месте (docs/TEMPO.html). Время игры: по сети у всех одинаковое.

/// Голосование отдельным экраном — только перед первым испытанием, дальше голосуют в ларьке.
const VOTE_T: f32 = 12.0;
/// Карточка правил перед первым раундом испытания; все нажали «Готов!» — сразу отсчёт.
const RULES_T: f32 = 10.0;
/// Отсчёт 3·2·1 перед каждым раундом (между раундами — только он).
const COUNT_T: f32 = 3.0;
const RESULTS_T: f32 = 10.0;
/// Ларёк вместе с голосованием за следующую мини-игру.
const SHOP_T: f32 = 25.0;
/// Все проголосовали — ставня ларька опускается столько секунд, купить ещё можно.
const SHUTTER_T: f32 = 3.0;
/// Голосование без ничьей: столько видно победителя.
const WIN_T: f32 = 1.5;
/// Ничья: пауза перед рулеткой и после штампа «Играем!».
const SPIN_PRE: f32 = 0.4;
const SPIN_AFTER: f32 = 1.0;

#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum AppState {
    #[default]
    Boot,
    Menu,
    /// Экран «Игра по сети»: создать подвал или войти по коду.
    Net,
    /// Подвал: локация, где ждут друзей.
    Lobby,
    /// Голосование: какую из трёх мини-игр играть следующей.
    Vote,
    /// Выбрали игру в объёме: от какого лица играем.
    View,
    /// Сцена мини-игры уже на экране, поверх карточка с правилами (или счёт серии между раундами).
    Intro,
    MiniGame,
    Results,
    Shop,
    Podium,
}

/// Настройки запуска (из командной строки).
#[derive(Resource, Clone, Debug, Default)]
pub struct Config {
    /// Все игроки боты, меню проходятся сами. Для проверок.
    pub autoplay: bool,
    /// Отдельная тестовая локация вместо подвала, без старта ночи.
    pub parking: bool,
    /// Стенд эффектов: семь чушпанов в ряд, на каждом свой. С `only_game` — эффекты по кругу прямо в мини-игре.
    pub effects: bool,
    /// Играть только эту мини-игру.
    pub only_game: Option<Game>,
    pub rounds: Option<usize>,
    /// Раундов в каждом испытании.
    pub repeats: Option<usize>,
    pub bots: Option<usize>,
    pub screenshots: Option<String>,
    pub screenshot_every: f32,
    pub exit_after_match: bool,
    pub matches: usize,
    /// Автоигра, но игрок 0 — «человек», который жмёт кнопки наугад: проверка пути человека.
    pub monkey: bool,
    /// Адрес сервера вместо настроек.
    pub server: Option<String>,
    pub name: Option<String>,
    /// Для проверок по сети: сразу создать подвал / войти по коду; хозяин стартует, когда людей столько.
    pub net_create: bool,
    pub net_join: Option<String>,
    pub net_players: usize,
    /// Отладочное окно: из подвала сразу в ночь, без двери.
    pub quick: bool,
    /// Время раунда вместо заданного в мини-игре, секунды.
    pub limit: Option<f32>,
    /// Для проверок: сразу пьедестал, крышечки по игрокам (первый — ты).
    pub podium: Option<Vec<i32>>,
}

/// Что выбрал этот игрок: вид (меняется у зеркала в подвале) и настройки ночи для нового подвала.
#[derive(Resource, Clone, Debug)]
pub struct LobbySettings {
    pub character: usize,
    pub hat: usize,
    pub night: Night,
}

impl Default for LobbySettings {
    fn default() -> Self {
        LobbySettings { character: 0, hat: 2, night: Night::default() }
    }
}

mod players;
mod shop;
pub use shop::{Fate, Outcome, ShopItem};

/// Итог одного испытания (серии раундов).
#[derive(Clone, Debug, Default)]
pub struct RoundSummary {
    pub game: Option<Game>,
    pub places: Vec<u32>,
    pub gained: Vec<i32>,
    pub losers: Vec<usize>,
    pub note: Option<String>,
    pub forced: bool,
}

#[derive(Resource, Default, Clone)]
pub struct MatchState {
    /// Выбранные мини-игры по порядку; следующую выбирают голосованием перед испытанием.
    pub schedule: Vec<Game>,
    /// Испытаний за ночь.
    pub total: usize,
    pub round: usize,
    /// Раундов в испытании и номер текущего раунда (с 0).
    pub repeats: usize,
    pub sub: usize,
    /// Каким видом решили играть испытание в объёме: `true` — от первого лица. Ещё не выбрали — `None`.
    pub view: Option<bool>,
    /// Очки серии: за раунд n−1−место.
    pub points: Vec<i32>,
    /// Места по раундам текущей серии.
    pub sub_places: Vec<Vec<u32>>,
    /// Ставки сохраняются до подведения итогов всей серии.
    bets: Vec<usize>,
    /// Если вызвали ментов, жеребьёвка нужна ещё до разбора защит.
    teams: Vec<u8>,
    previous_shelves: Vec<Vec<ShopItem>>,
    /// Подлянки на первый раунд испытания: (покупатель, что, цель).
    pub pranks: Vec<(usize, ShopItem, usize)>,
    /// Чем кончился последний ларёк: записи на ставне и журнал на первой карточке испытания.
    pub log: Vec<Outcome>,
    pub last: Option<RoundSummary>,
    /// Доля дороги, которую проехали в «Не глуши».
    pub way: f32,
    pub matches_played: usize,
}

impl MatchState {
    pub fn current(&self) -> Game {
        self.schedule.get(self.round).copied().unwrap_or(Game::None)
    }
    pub(crate) fn teams_for(&self, game: Game, n: usize, rng: &mut GameRng) -> Vec<u8> {
        let k = game.team_count(n).unwrap_or(2);
        if self.teams.is_empty() || self.current() != game {
            return crate::minigames::split_into(n, k, rng);
        }
        let mut teams = self.teams.clone();
        // Опоздавшие до старта добавляются целыми группами, без новой жеребьёвки.
        teams.extend((teams.len()..n).map(|i| (i % k) as u8));
        teams
    }
    pub fn is_final(&self) -> bool {
        self.round + 1 == self.total && !self.trip()
    }
    /// Режим «Не глуши»: один заезд вместо ночи. Без голосования, крышечек, ларька и пьедестала.
    pub fn trip(&self) -> bool {
        self.schedule.first() == Some(&Game::Neglushi)
    }
    /// Число раундов задаёт длину единственной гонки — круги или кольца.
    fn single_race(&self) -> bool {
        matches!(self.current(), Game::Zhiguli | Game::Rally | Game::Glide)
    }
    pub fn rounds(&self) -> usize {
        if self.single_race() || self.trip() { 1 } else { self.repeats }
    }
    /// Перед испытанием: голосование, если мини-игра ещё не выбрана (с `--game` она задана сразу),
    /// для игры с двумя видами — ещё и за вид.
    pub fn next_screen(&self) -> AppState {
        match self.view {
            _ if self.schedule.len() <= self.round => AppState::Vote,
            None if self.current().two_views() => AppState::View,
            _ => AppState::Intro,
        }
    }
    /// Можно ли менять вид на V: выбрали третье лицо, а я не стрелок на балконе — тот всегда смотрит из глаз.
    pub fn can_peek(&self, roster: &Roster) -> bool {
        self.current().two_views() && self.view != Some(true) && !(self.current() == Game::Balkon && roster.me() == Some(crate::minigames::balkon::on_duty(roster, self)))
    }
    /// Клавиши мини-игры для подсказок: V — только тому, у кого она работает.
    fn keys(&self, roster: &Roster) -> impl Iterator<Item = (Ctl, &'static str)> {
        let peek = self.can_peek(roster);
        let controls: &[(Ctl, &'static str)] = if self.current() == Game::Balkon {
            if roster.me() == Some(crate::minigames::balkon::on_duty(roster, self)) {
                &[(Ctl::Paw, "стрелять"), (Ctl::Aim, "приблизить")]
            } else {
                &[(Ctl::Paw, "толкнуть"), (Ctl::Duck, "присесть"), (Ctl::View, "вид")]
            }
        } else {
            self.current().info().controls
        };
        controls.iter().copied().filter(move |c| peek || c.0 != Ctl::View)
    }
}

/// Строка подсказки от мини-игры, показывается в правом верхнем углу (счёт, этаж и т. п.).
#[derive(Resource, Default, Clone)]
pub struct HudLine(pub String);

/// Состояние паузы.
#[derive(Resource, Default, Clone)]
pub struct Paused(pub bool);

// ================================================================= ввод

/// Нажатия для меню (клавиатура, геймпад, мышь), обновляются каждый кадр.
#[derive(Resource, Default, Clone, Copy)]
pub struct MenuInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub confirm: bool,
    /// Подтвердили именно Enter: заставка «Не глуши» показывает пробел, и жмут его за ней следом.
    pub enter: bool,
    pub back: bool,
    /// Взять, открыть (подвал).
    pub take: bool,
    /// Мышью выбран элемент строки (цель в ларьке, ячейка клавиши).
    pub pick: Option<usize>,
    /// Клик мышью по кнопке (Enter или клик, но не Пробел: в полях ввода он печатает).
    pub click: bool,
    /// Клавиша паузы и Q («выйти» в паузе).
    pub pause: bool,
    pub quit: bool,
}

/// Клавиатура и геймпад раз в кадр экрана. Нажатия копятся, пока их не заберёт такт игры:
/// по сети такт может случиться и реже, и чаще кадра (см. `net`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn read_input(
    cfg: Res<Config>,
    settings: Res<Settings>,
    mut rng: ResMut<FxRng>,
    mut monkey: Local<(Intent, f32)>,
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    (board, wardrobe, modals): (Res<BoardUi>, Res<WardrobeUi>, Query<(), With<Modal>>),
    sui: Res<SettingsUi>,
    paused: Res<Paused>,
    mut local: ResMut<LocalInput>,
    mut menu: ResMut<MenuInput>,
    (mut prev_stick, mut toggles, mouse): (Local<Vec2>, Local<[(bool, bool); 2]>, Res<ButtonInput<MouseButton>>),
    game: Res<State<Game>>,
    state: Res<State<AppState>>,
    mut device: ResMut<Device>,
) {
    let kj = |b: Bind| settings.active(b, &keys, &mouse, true);
    let mut it = keyboard_intent(&settings, &keys, &mouse);
    let van = *game.get() == Game::Neglushi && *state.get() != AppState::Lobby;
    if van {
        // 1, 2, 3 — слоты (третий — обе кнопки разом), Q — нож
        let (three, knife) = (kj(Bind::Knife), kj(Bind::Swap));
        (it.main, it.side, it.knife) = (kj(Bind::Main) || three, kj(Bind::Side) || three, knife);
    }
    let mut stick = Vec2::ZERO;
    let mut pad_confirm = false;
    let mut pad_back = false;
    let mut pad_pause = false;
    for pad in &pads {
        let s = pad.left_stick();
        let d = pad.dpad();
        let v = if d.length() > 0.1 {
            d
        } else if s.length() > settings.factor(Opt::LeftZone) {
            s
        } else {
            Vec2::ZERO
        };
        if v != Vec2::ZERO {
            it.digital = d.length() > 0.1;
            it.mv = v.clamp_length_max(1.0);
            stick = v;
        }
        let press = |c: Ctl| pad.any_just_pressed(c.pad().iter().copied());
        let hold = |c: Ctl| pad.any_pressed(c.pad().iter().copied());
        (it.action, it.action_held) = (it.action | press(Ctl::Paw), it.action_held | hold(Ctl::Paw));
        (it.jump, it.jump_held) = (it.jump | press(Ctl::Jump), it.jump_held | hold(Ctl::Jump));
        (it.alt, it.alt_held) = (it.alt | press(Ctl::Fast), it.alt_held | hold(Ctl::Fast));
        (it.duck_press, it.duck) = (it.duck_press | press(Ctl::Duck), it.duck | hold(Ctl::Duck));
        it.ads |= hold(Ctl::Aim);
        it.reload |= press(Ctl::Reset);
        // у фургона эта кнопка листает слоты (`neglushi_view::take_aim`)
        let other = !van && press(Ctl::Swap);
        (it.main, it.side) = (it.main | other, it.side | other);
        it.knife |= press(Ctl::Knife);
        pad_confirm |= pad.just_pressed(GamepadButton::South);
        pad_back |= pad.just_pressed(GamepadButton::East);
        pad_pause |= pad.just_pressed(GamepadButton::Start);
    }
    let take = settings.pressed(Ctl::Take, &keys, &mouse, &pads, true);
    // открыто окно поверх игры — чушпан стоит
    let busy = board.open || wardrobe.open || sui.open || paused.0 || !modals.is_empty();
    if busy || !matches!(state.get(), AppState::Lobby | AppState::MiniGame) {
        *toggles = default();
    } else {
        it.alt_held = crate::settings::hold(&mut toggles[0], it.alt_held, settings.on(Opt::Sprint)) ^ settings.on(Opt::AutoRun);
        if settings.on(Opt::Crouch) { it.duck_press = false; }
        it.duck = crate::settings::hold(&mut toggles[1], it.duck, settings.on(Opt::Crouch));
    }
    let touched = stick.length() > 0.5 || pads.iter().any(|p| p.get_just_pressed().next().is_some());
    let mut now = last_device(*device, !pads.is_empty(), touched, keys.get_just_pressed().next().is_some());
    let ps = *prev_stick;
    let edge = |now: f32, before: f32| now > 0.5 && before <= 0.5;
    // стрелки, Enter и Esc в меню работают всегда, как бы ни переназначили клавиши
    let kjc = |c: KeyCode| keys.just_pressed(c);
    let m = &mut *menu;
    m.up |= kj(Bind::Up) || kjc(KeyCode::ArrowUp) || edge(stick.y, ps.y);
    m.down |= kj(Bind::Down) || kjc(KeyCode::ArrowDown) || edge(-stick.y, -ps.y);
    m.left |= kj(Bind::Left) || kjc(KeyCode::ArrowLeft) || edge(-stick.x, -ps.x);
    m.right |= kj(Bind::Right) || kjc(KeyCode::ArrowRight) || edge(stick.x, ps.x);
    m.confirm |= kjc(KeyCode::Enter) || kjc(KeyCode::NumpadEnter) || kj(Bind::Jump) || pad_confirm;
    m.enter |= kjc(KeyCode::Enter) || kjc(KeyCode::NumpadEnter);
    m.back |= kjc(KeyCode::Escape) || kjc(KeyCode::Backspace) || pad_back;
    m.pause |= kj(Bind::Pause) || kjc(KeyCode::Escape) || pad_pause;
    // Не переключаем уже открытую паузу, если keydown пришёл кадром раньше.
    #[cfg(target_arch = "wasm32")]
    if crate::cursor::unlocked() && !paused.0 && !sui.open && !board.open && !wardrobe.open {
        m.pause = true;
    }
    m.quit |= kjc(KeyCode::KeyQ);
    m.take |= take;
    // в подвале, у фургона и в «Шухере» нажатие `alt` — взять, стать вещью; бегут, пока зажато «быстрее»
    if *state.get() == AppState::Lobby || van || *game.get() == Game::Shukher {
        it.alt = take;
    }
    *prev_stick = stick;
    if cfg.monkey {
        // ponytail: случайное нажатие кнопок вместо клавиатуры, только для проверок
        monkey.1 -= time.delta_secs();
        if monkey.1 <= 0.0 {
            // CHUSHPANY_TAPS=1: короткие тычки влево-вправо — проверка плавности предсказания
            let taps = std::env::var_os("CHUSHPANY_TAPS").is_some();
            monkey.1 = if taps { rng.0.range(0.04, 0.25) } else { rng.0.range(0.2, 1.0) };
            let a = rng.0.range(0.0, std::f32::consts::TAU);
            monkey.0.mv = if taps { rng.0.pick(&[Vec2::ZERO, Vec2::X, -Vec2::X]).unwrap() } else if rng.0.chance(0.2) { Vec2::ZERO } else { Vec2::from_angle(a) };
            monkey.0.action_held = rng.0.chance(0.3);
            monkey.0.alt_held = rng.0.chance(if *game.get() == Game::Futbol { 0.6 } else { 0.1 });
            (monkey.0.jump_held, monkey.0.duck, monkey.0.ads) = (rng.0.chance(0.1), rng.0.chance(0.3), rng.0.chance(0.2));
        }
        it = Intent { action: rng.0.chance(0.05), jump: rng.0.chance(0.02), alt: rng.0.chance(0.01), ..monkey.0 };
        (it.reload, it.main, it.side) = (rng.0.chance(0.005), rng.0.chance(0.005), rng.0.chance(0.005));
        (it.knife, it.show) = (rng.0.chance(0.005), rng.0.chance(0.01));
        // CHUSHPANY_PAD=1: подсказки как с геймпадом — посмотреть на них без геймпада
        if std::env::var_os("CHUSHPANY_PAD").is_some() {
            now = Device::Pad;
        }
        // в голосовании и ларьке тоже листает, покупает и голосует, на карточке и в итогах жмёт «готов»: проверка пути человека, в том числе по сети
        if matches!(*state.get(), AppState::Vote | AppState::View | AppState::Shop | AppState::Intro | AppState::Results) {
            m.right |= it.alt;
            m.down |= rng.0.chance(0.01);
            m.confirm |= rng.0.chance(0.02);
        }
    }
    device.set_if_neq(now);
    if busy {
        *local = LocalInput::default();
    } else {
        local.it = it.after(local.it);
    }
}

/// Чем управляли последним. Геймпад отключили — снова клавиши.
fn last_device(was: Device, connected: bool, pad: bool, key: bool) -> Device {
    match (connected, pad, key) {
        (false, ..) | (_, false, true) => Device::Keys,
        (_, true, _) => Device::Pad,
        _ => was,
    }
}

/// Клавиша всегда значит одно и то же движение, в какой бы игре ни нажали (docs/CONTROLS.html).
/// Для новой игры сюда ничего не дописывают: берут готовое поле.
pub(crate) fn keyboard_intent(settings: &Settings, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> Intent {
    let k = |b: Bind| settings.active(b, keys, mouse, false);
    let kj = |b: Bind| settings.active(b, keys, mouse, true);
    let axis = |plus: Bind, minus: Bind| (k(plus) as i8 - k(minus) as i8) as f32;
    Intent {
        mv: Vec2::new(axis(Bind::Right, Bind::Left), axis(Bind::Up, Bind::Down)).clamp_length_max(1.0),
        digital: true,
        action: kj(Bind::Paw),
        action_held: k(Bind::Paw),
        jump: kj(Bind::Jump),
        jump_held: k(Bind::Jump),
        alt: kj(Bind::Fast),
        alt_held: k(Bind::Fast),
        duck: k(Bind::Duck),
        duck_press: kj(Bind::Duck),
        ads: k(Bind::Aim),
        reload: kj(Bind::Reload),
        // Q — тот, что не в лапах
        main: kj(Bind::Main) || kj(Bind::Swap),
        side: kj(Bind::Side) || kj(Bind::Swap),
        knife: kj(Bind::Knife),
        show: kj(Bind::Inspect),
        ..default()
    }
}

/// Мышь и касания в меню: наведение выбирает строку, клик — действие кнопки.
/// Если открыто окно (`Modal`), работает только то, что внутри верхнего окна.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mouse_ui(
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    windows: Query<&Window, With<PrimaryWindow>>,
    hot: Query<(Entity, &Hot, &RelativeCursorPosition, &InheritedVisibility)>,
    modals: Query<(Entity, &Modal)>,
    parents: Query<&ChildOf>,
    mut sel: ResMut<Sel>,
    mut menu: ResMut<MenuInput>,
    mut last: Local<Option<Vec2>>,
) {
    let cursor = windows.single().ok().and_then(|w| w.cursor_position());
    // стоящая мышь не перебивает выбор с клавиатуры
    let moved = cursor.is_some() && cursor != *last;
    *last = cursor;
    let click = mouse.just_pressed(MouseButton::Left) || touches.any_just_pressed();
    if !moved && !click {
        return;
    }
    let top = modals.iter().max_by_key(|(_, m)| m.0).map(|(e, _)| e);
    for (e, h, rcp, vis) in &hot {
        if !rcp.cursor_over() || !vis.get() {
            continue;
        }
        if let Some(top) = top {
            if !parents.iter_ancestors(e).any(|a| a == top) {
                continue;
            }
        }
        if h.0 != usize::MAX {
            sel.0 = h.0;
        }
        if click {
            match h.1 {
                Act::Select => {}
                Act::Ok => {
                    menu.confirm = true;
                    menu.click = true;
                }
                Act::Left => menu.left = true,
                Act::Right => menu.right = true,
                Act::Back => menu.back = true,
                Act::Pick(i) => menu.pick = Some(i),
            }
        }
    }
}

// ================================================================= плагин

pub struct FlowPlugin;

#[derive(Component, Clone)]
struct IntroButton;
/// Крупная цифра отсчёта между раундами.
#[derive(Component, Clone)]
struct CountNum;
/// Карточка перед раундом: игрок нажал «Готов!», идёт отсчёт.
#[derive(Component, Clone)]
pub(crate) struct IntroReady(pub(crate) bool);
#[derive(Component, Clone)]
struct HudTimer;
#[derive(Component, Clone)]
struct CardPoster(usize);
#[derive(Component, Clone)]
struct CardPaper(usize);
#[derive(Component, Clone)]
struct HudBar;
#[derive(Component, Clone)]
struct HudRight;
#[derive(Component, Clone)]
struct PauseRoot;
/// Таймер экрана: тикает временем игры (по сети — у всех одинаково).
#[derive(Component, Clone)]
pub struct StateTimer(pub f32);

impl Plugin for FlowPlugin {
    fn build(&self, app: &mut App) {
        let after_input = || GameSet::Input;
        app.init_state::<AppState>()
            .init_resource::<LobbySettings>()
            .init_resource::<MatchState>()
            .init_resource::<MenuInput>()
            .init_resource::<HudLine>()
            .init_resource::<Paused>()
            .init_resource::<ShopUi>()
            .init_resource::<Ready>()
            .init_resource::<Sel>()
            .init_resource::<Device>()
            .add_systems(Startup, (crate::ui::install_font, crate::ui::install_mouse, setup_camera, setup_art))
            .add_systems(PreUpdate, (read_input, mouse_ui).chain().after(bevy::ui::UiSystems::Focus))
            .add_systems(Update, (pixel_perfect, (crate::ui::dress_cues, crate::ui::dress_brushes, paint_rows).chain().in_set(GameSet::Visual)))
            .add_systems(First, crate::art::run_loader.run_if(resource_exists::<crate::art::ArtLoader>))
            // заставка ждёт атласы: без них первый экран моргнул бы пустыми спрайтами
            .add_systems(Startup, enter_boot.after(setup_art))
            .add_systems(Update, guard_tab.run_if(state_changed::<AppState>))
            .add_systems(Update, boot_progress.run_if(in_state(AppState::Boot).or_else(in_state(AppState::Menu))))
            .add_systems(Update, boot.run_if(in_state(AppState::Boot)).run_if(|ld: Res<crate::art::ArtLoader>, cfg: Res<Config>| boot_part(&ld, &cfg) >= 1.0 && !matches!(update::gate(), update::Gate::Wait)))
            .add_systems(Update, update::restart.run_if(in_state(AppState::Boot).or_else(in_state(AppState::Menu)).or_else(in_state(AppState::Net))))
            .add_systems(OnEnter(AppState::Menu), enter_menu)
            .add_systems(Update, menu_update.after(after_input()).run_if(in_state(AppState::Menu)).run_if(crate::debug::closed))
            .init_resource::<VoteUi>()
            .add_systems(OnEnter(AppState::Vote), (admit_late, enter_vote).chain())
            .add_systems(OnEnter(AppState::View), (admit_late, enter_view).chain())
            .add_systems(Update, vote_update.after(after_input()).before(pause_update).run_if(in_state(AppState::Vote).or_else(in_state(AppState::View))).run_if(crate::debug::closed))
            // голоса, рулетка и чушпаны у карточек — общие для обоих голосований и ларька
            .add_systems(
                Update,
                (vote_logic, walk_voters, paint_cards).chain().after(vote_update).after(shop_update).run_if(in_state(AppState::Vote).or_else(in_state(AppState::View)).or_else(in_state(AppState::Shop))),
            )
            .add_systems(Update, prank_icons.run_if(in_state(AppState::Shop).or_else(in_state(AppState::Intro))))
            .add_systems(Update, (paint_ready.before(crate::ui::dress_cues), crate::ui::slap.in_set(GameSet::Visual)))
            .add_systems(OnEnter(AppState::Intro), (admit_late, enter_intro).chain())
            .add_systems(Update, intro_update.after(after_input()).run_if(in_state(AppState::Intro)))
            .add_systems(OnEnter(AppState::MiniGame), enter_minigame)
            .add_systems(Update, (minigame_clock.in_set(GameSet::Input), round_over.after(GameSet::Logic), hud_update).run_if(in_state(AppState::MiniGame)))
            .add_systems(PreUpdate, learn_keys.after(read_input))
            .add_systems(Update, hud_keys.after(GameSet::Logic).before(GameSet::Visual).run_if(in_state(AppState::MiniGame).or_else(in_state(AppState::Lobby))))
            .add_systems(EachFrame, hud_float.run_if(in_state(AppState::MiniGame)))
            .add_systems(Update, pause_update.after(after_input()).run_if(in_state(AppState::MiniGame).or_else(in_state(AppState::Intro)).or_else(in_state(AppState::Lobby)).or_else(in_state(AppState::Vote)).or_else(in_state(AppState::View))))
            // окно настроек после экранов: нажатие, что его закрыло, экран под ним уже не увидит
            .add_systems(Update, settings_update.after(menu_update).after(pause_update).before(GameSet::Visual))
            .add_systems(OnExit(AppState::MiniGame), exit_minigame)
            .add_systems(OnEnter(AppState::Results), enter_results)
            .add_systems(Update, results_update.after(after_input()).run_if(in_state(AppState::Results)))
            .add_systems(OnEnter(AppState::Shop), enter_shop)
            .add_systems(Update, shop_update.after(after_input()).run_if(in_state(AppState::Shop)))
            .add_systems(Update, (shop_modal, paint_shop).chain().after(walk_voters).run_if(in_state(AppState::Shop)))
            .add_systems(Update, shop_reveal.after(walk_voters).run_if(in_state(AppState::Shop)))
            .add_systems(PostUpdate, fit_nicks.after(bevy::ui::UiSystems::Content).before(bevy::ui::UiSystems::Layout))
            .add_systems(OnEnter(AppState::Podium), enter_podium)
            .add_systems(Update, podium_update.after(after_input()).run_if(in_state(AppState::Podium)))
            .add_systems(Update, players::overlay.after(GameSet::Logic).before(crate::ui::dress_brushes))
            .add_systems(Update, tick_state_timers);
    }
}

fn setup_camera(mut commands: Commands) {
    // спрайтам и интерфейсу сглаживание краёв не нужно, а MSAA×4 — четыре сэмпла на точку экрана
    commands.spawn((Camera2d, Msaa::Off, bevy::camera::visibility::RenderLayers::from_layers(&[0, crate::mirrors::EYES]))).with_children(scenery::spawn_letterbox);
}

/// Мир 320×180 вписан в окно целиком (рисованные карты и спрайты сглажены, целый масштаб им не нужен).
/// Интерфейс свёрстан под окно 1280×720 и масштабируется вместе с окном (важно в браузере).
fn pixel_perfect(settings: Res<Settings>, windows: Query<Ref<Window>, With<PrimaryWindow>>, mut cams: Query<&mut Projection, With<Camera2d>>, mut ui_scale: ResMut<UiScale>) {
    let Ok(w) = windows.single() else { return };
    if !w.is_changed() && !settings.is_changed() {
        return;
    }
    ui_scale.0 = (w.width() / 1280.0).min(w.height() / 720.0).max(0.25) * settings.factor(Opt::Scale);
    let k = (w.physical_width() as f32 / W).min(w.physical_height() as f32 / H).max(0.25);
    for mut p in &mut cams {
        if let Projection::Orthographic(o) = &mut *p {
            o.scaling_mode = bevy::camera::ScalingMode::WindowSize;
            o.scale = w.scale_factor() / k;
        }
    }
}

fn tick_state_timers(time: Res<Time>, mut q: Query<&mut StateTimer>) {
    for mut t in &mut q {
        t.0 -= time.delta_secs();
    }
}

fn setup_art(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut layouts: ResMut<Assets<TextureAtlasLayout>>) {
    let mut ld = crate::art::ArtLoader::new(&images);
    for m in SCREEN_MAPS {
        ld.map(m);
    }
    let art = crate::art::build_art(&mut images, &mut layouts, &mut ld);
    // «это ты»-стрелка живёт всю игру: стрелка с вывесок, остриём вниз
    let arrow = art.prop(crate::art::Sheet::Signals, 8, 15.0);
    commands.spawn((YouArrow, arrow, Transform::from_xyz(0.0, 0.0, 60.0).with_rotation(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2)), Visibility::Hidden));
    commands.insert_resource(art);
    commands.insert_resource(ld);
}

#[allow(clippy::too_many_arguments)]
/// Загрузка: название и полоска, пока в фоне декодируются картинки.
/// Фон игры (assets/art/maps): у лужи — затопленный двор, у заглушки — крыша, у «Стрелки» — квартал «Зелёнки».
fn game_map(g: Game) -> &'static str {
    match g.info().key {
        "luzha" => "flood",
        "rally" | "neglushi" => "zhiguli",
        "none" | "raid" | "surf" | "glide" => "roof",
        "paintball" | "dvoyniki" | "balkon" | "shukher" => "zelenka",
        k => k,
    }
}

/// Фоны экранов вне мини-игр: грузятся на заставке и не выгружаются.
const SCREEN_MAPS: [&str; 3] = ["cover", "cellar", "roof"];

fn enter_boot(mut commands: Commands, art: Res<Art>) {
    let scope = DespawnOnExit(AppState::Boot);
    scenery::backdrop(&mut commands, "cover", scope.clone());
    let block = Node { width: Val::Px(560.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(16.0), ..default() };
    commands.spawn((root_center(), BackgroundColor(T_INK.with_alpha(0.45)), scope)).with_children(|p| {
        p.spawn((block, UiTransform { translation: Val2::px(-280.0, 0.0), rotation: Rot2::degrees(-3.0), ..default() })).with_children(|p| {
            p.spawn(icon(art.wordmark.clone(), 560.0, 160.0));
            p.spawn((Node { width: Val::Px(410.0), height: Val::Px(10.0), ..default() }, BackgroundColor(PANEL_LINE)))
                .with_child((Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(T_GOLD), TimerBar));
            p.spawn((hud_text("Раскладываем двор…", 18.0, PAPER), update::SplashLine));
        });
    });
}

/// Сколько загружено из нужного после заставки: меню хватает своих картинок, всему остальному (приглашение,
/// запуск для проверок) — ещё и чушпанов с реквизитом.
fn boot_part(ld: &crate::art::ArtLoader, cfg: &Config) -> f32 {
    let menu = !cfg.parking && !cfg.effects && cfg.podium.is_none() && !cfg.net_create && cfg.net_join.is_none() && !cfg.autoplay && cfg.only_game.is_none() && crate::net::ws::invite_code().is_none();
    if menu { ld.menu_part() } else { ld.part() }
}

/// Полоска: на заставке — до первого экрана, в меню — до подвала (`menu_update`).
/// Вышла новая версия — на заставке её закачка.
fn boot_progress(ld: Res<crate::art::ArtLoader>, cfg: Res<Config>, state: Res<State<AppState>>, mut bars: Query<&mut Node, With<TimerBar>>, mut line: Query<&mut Text, With<update::SplashLine>>) {
    let boot = *state.get() == AppState::Boot;
    let new = update::part().filter(|_| boot);
    set_bar(&mut bars, new.unwrap_or_else(|| if boot { boot_part(&ld, &cfg) } else { ld.part() }));
    if let (Some(_), Ok(mut t)) = (new, line.single_mut()) {
        t.set_if_neq(Text::new("Новая версия…"));
    }
}

fn boot(
    mut commands: Commands,
    mut next: ResMut<NextState<AppState>>,
    cfg: Res<Config>,
    mut lobby: ResMut<LobbySettings>,
    mut settings: ResMut<Settings>,
    mut net: ResMut<Net>,
    mut rng: ResMut<GameRng>,
    mut roster: ResMut<Roster>,
) {
    // вид из гардероба помнится между запусками; впервые — случайный чушпан
    match crate::art::parse_look(&settings.look) {
        Some((c, h)) => (lobby.character, lobby.hat) = (c, h),
        None => lobby.character = rng.int(0, CHARACTERS.len() as i32) as usize,
    }
    if let Some(b) = cfg.bots {
        lobby.night.bots = b.clamp(0, crate::lobby::MAX_BOTS as usize) as u8;
    }
    if let Some(r) = cfg.rounds {
        lobby.night.rounds = r.clamp(1, 20) as u8;
    }
    if let Some(r) = cfg.repeats {
        lobby.night.repeats = r.clamp(1, 9) as u8;
    }
    if let Some(n) = &cfg.name {
        settings.name = n.clone();
    }
    if let Some(caps) = &cfg.podium {
        // ponytail: `--podium` для проверок — сразу пьедестал, без ночи
        roster.players = caps
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                let ch = i % CHARACTERS.len();
                PlayerInfo {
                    name: CHARACTERS[ch].name.to_string(),
                    character: ch,
                    hat: i % HATS.len(),
                    is_bot: i > 0,
                    caps: c,
                    mess: 0,
                    color: palette::player_color(i),
                    slot: None,
                    you: i == 0,
                }
            })
            .collect();
        next.set(AppState::Podium);
    } else if cfg.net_create || cfg.net_join.is_some() {
        let url = crate::net::server_url(&cfg);
        net.connect(url, crate::net::hello(&settings, &lobby, cfg.net_join.clone()));
        next.set(AppState::Net);
    } else if let Some(code) = crate::net::ws::invite_code() {
        net.invite = Some(code);
        next.set(AppState::Net);
    } else if cfg.parking {
        commands.insert_resource(crate::lobby::solo_parking(&lobby, &settings));
        next.set(AppState::Lobby);
    } else if cfg.effects && cfg.only_game.is_none() {
        commands.insert_resource(crate::lobby::solo_effects(&lobby, &settings));
        next.set(AppState::Lobby);
    } else if cfg.autoplay || cfg.only_game.is_some() {
        // ponytail: `--game` для проверок — сразу в игру, без меню
        commands.insert_resource(crate::lobby::solo(&lobby, &settings));
        next.set(AppState::Lobby);
    } else {
        next.set(AppState::Menu);
    }
}

// ================================================================= общие кусочки экранов

fn mode_color(m: Mode) -> Color {
    match m {
        Mode::Ffa => T_RED,
        Mode::Teams => PAPER,
        Mode::Coop => T_GOLD,
    }
}

fn place_color(place: usize) -> Color {
    match place {
        0 => T_GOLD,
        _ => CHALK,
    }
}

/// Ширина, отведённая нику рядом с портретом.
#[derive(Component, Clone)]
struct NickWidth(f32);

fn nickname(pl: &PlayerInfo) -> &str {
    if pl.is_bot { pl.name.trim_end_matches(" (бот)") } else { &pl.name }
}

fn nick_label(p: &mut ChildSpawnerCommands, width: f32, label: impl Bundle) {
    let slot = Node { max_width: Val::Px(width), flex_shrink: 0.0, justify_content: JustifyContent::Center, ..default() };
    p.spawn(slot).with_child((label, TextLayout::no_wrap(), Node { flex_shrink: 0.0, ..default() }, NickWidth(width)));
}

/// После замера шрифта ужимаем только слишком широкие ники. Конец ника тоже важен.
fn fit_nicks(mut nicks: Query<(&NickWidth, &ComputedTextBlock, &mut UiTransform), Changed<ComputedTextBlock>>) {
    for (nick, block, mut tf) in &mut nicks {
        let layout = block.buffer();
        let scale = (nick.0 * layout.scale() / layout.full_width().max(1.0)).min(1.0);
        tf.set_if_neq(UiTransform::from_scale(Vec2::new(scale, 1.0)));
    }
}

/// Управление мини-игры в ряд: [клавиша] что делает. Целиком — только в паузе.
fn controls_list(p: &mut ChildSpawnerCommands, keys: impl Iterator<Item = (Ctl, &'static str)>) {
    let mut keys = keys.peekable();
    if keys.peek().is_none() {
        return;
    }
    p.spawn(Node { justify_content: JustifyContent::Center, flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(6.0), ..hbox(18.0) }).with_children(|p| {
        for (c, what) in keys {
            p.spawn(hbox(6.0)).with_children(|p| {
                p.spawn(cue(Press::Do(c)));
                p.spawn(text(what, SMALL, CHALK));
            });
        }
    });
}

/// Строка таблицы игроков на плакате: место, мордочка, цвет, имя, печати, справа — что передали в `right`.
/// Своя строка выделена бирюзовым.
/// `n` — сколько строк в списке: при 9–10 игроках строки ниже, чтобы влезть на экран.
/// `tick` — чью готовность показывать галочкой на мордочке.
fn player_row(p: &mut ChildSpawnerCommands, art: &Art, n: usize, pl: &PlayerInfo, place: usize, tick: Option<usize>, right: impl FnOnce(&mut ChildSpawnerCommands)) {
    let ic = if n > 8 { 24.0 } else { 32.0 };
    let bg = if pl.you { T_UMBER } else { Color::NONE };
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(1.0)), border: UiRect::bottom(Val::Px(2.0)), ..hbox(10.0) },
        BackgroundColor(bg),
        BorderColor::all(PANEL_LINE),
    ))
    .with_children(|p| {
        p.spawn((text(format!("{}.", place + 1), SMALL, place_color(place)), Node { width: Val::Px(24.0), ..default() }));
        p.spawn((art.face(pl.character), Node { width: Val::Px(ic), height: Val::Px(ic), flex_shrink: 0.0, ..default() }, Outline::new(Val::Px(2.0), Val::ZERO, pl.color))).with_children(|p| {
            if let Some(i) = tick {
                p.spawn((face_tick(ic), ReadyTick(i)));
            }
        });
        p.spawn(text(pl.name.clone(), SMALL, CHALK));
        if pl.you {
            stamp(p, "ты", CHALK);
        }
        p.spawn(grow());
        right(p);
    });
}

/// Крышечки: число и значок.
fn caps_label(p: &mut ChildSpawnerCommands, caps: i32) {
    p.spawn(Node { width: Val::Px(56.0), justify_content: JustifyContent::FlexEnd, ..hbox(6.0) }).with_children(|p| {
        p.spawn(text(caps.to_string(), SMALL, CHALK));
        p.spawn(ico(Icon::Cap, 18.0, T_ORANGE));
    });
}

pub fn plural(n: usize, one: &'static str, few: &'static str, many: &'static str) -> &'static str {
    match (n % 10, n % 100) {
        (1, x) if x != 11 => one,
        (2..=4, x) if !(12..=14).contains(&x) => few,
        _ => many,
    }
}

/// Печати «где мы»: испытание n / всего (на рассвете — «РАССВЕТ ×2») и точки раундов ●○.
fn trial_stamps(p: &mut ChildSpawnerCommands, mstate: &MatchState, pips: bool) {
    if mstate.trip() {
        return;
    }
    if mstate.is_final() {
        stamp(p, "РАССВЕТ ×2", T_RED);
    } else {
        stamp(p, format!("{} / {}", mstate.round + 1, mstate.total), PANEL_DIM);
    }
    if pips && mstate.rounds() > 1 {
        for k in 0..mstate.rounds() {
            let on = k <= mstate.sub;
            p.spawn((
                Node { width: Val::Px(10.0), height: Val::Px(10.0), border: UiRect::all(Val::Px(2.0)), border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(if on { T_ORANGE } else { Color::NONE }),
                BorderColor::all(CHALK),
            ));
        }
    }
}

/// Золотая строка над заголовком (`.eyebrow` кита): какое испытание, на рассвете — ×2.
fn eyebrow(p: &mut ChildSpawnerCommands, mstate: &MatchState) {
    p.spawn(ico(Icon::Star, 16.0, T_GOLD));
    let t = if mstate.is_final() { "рассвет ×2".to_string() } else { format!("испытание {} / {}", mstate.round + 1, mstate.total) };
    p.spawn((Text::new(t.to_uppercase()), display(16.0), TextColor(T_GOLD)));
}

/// Тающая полоска времени экрана — вместо «само начнётся через 8».
#[derive(Component, Clone)]
struct TimerBar;

fn timer_bar(p: &mut ChildSpawnerCommands, width: f32) {
    p.spawn((Node { width: Val::Px(width), height: Val::Px(6.0), align_self: AlignSelf::Center, flex_shrink: 0.0, ..default() }, BackgroundColor(PANEL_LINE)))
        .with_child((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(CHALK), TimerBar));
}

fn set_bar(bars: &mut Query<&mut Node, With<TimerBar>>, frac: f32) {
    for mut n in bars.iter_mut() {
        n.width = Val::Percent(100.0 * frac.clamp(0.0, 1.0));
    }
}

/// Готовность игрока `.0`: галочка на мордочке — видна, когда готов.
#[derive(Component, Clone)]
struct ReadyTick(usize);
/// Мордочка в полоске: не готов — тёмная, готов — цветная и приподнята.
#[derive(Component, Clone)]
struct ReadyFace(usize);

/// Люди, которых ждут: ботов не ждут, в одиночной игре ждать некого — пусто.
fn waited(roster: &Roster) -> Vec<usize> {
    let h: Vec<usize> = roster.ids().filter(|&i| !roster.players[i].is_bot).collect();
    if h.len() > 1 { h } else { vec![] }
}

/// Полоска готовности: чушпаны людей, у готового галочка на мордочке.
fn ready_strip(p: &mut ChildSpawnerCommands, art: &Art, roster: &Roster) {
    let humans = waited(roster);
    if humans.is_empty() {
        return;
    }
    p.spawn(Node { justify_content: JustifyContent::Center, flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(4.0), padding: UiRect::top(Val::Px(10.0)), ..hbox(18.0) }).with_children(|p| {
        for i in humans {
            let pl = &roster.players[i];
            p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|p| {
                p.spawn((art.face(pl.character), Node { width: Val::Px(40.0), height: Val::Px(40.0), ..default() }, Outline::new(Val::Px(2.0), Val::ZERO, pl.color), ReadyFace(i)))
                    .with_child((face_tick(40.0), ReadyTick(i)));
                p.spawn(text(pl.name.clone(), SMALL, if pl.you { CHALK } else { PANEL_DIM }));
            });
        }
    });
}

fn paint_ready(
    ready: Res<Ready>,
    roster: Res<Roster>,
    state: Res<State<AppState>>,
    mut ticks: Query<(&ReadyTick, &mut Node)>,
    mut faces: Query<(&ReadyFace, &mut ImageNode, &mut UiTransform)>,
    mut cues: Query<&mut Cue>,
    counting: Query<&IntroReady>,
) {
    let on = |i: usize| ready.who.get(i).copied().unwrap_or(false);
    for (t, mut n) in &mut ticks {
        let d = if on(t.0) { Display::Flex } else { Display::None };
        if n.display != d {
            n.display = d;
        }
    }
    for (f, mut img, mut tf) in &mut faces {
        let c = if on(f.0) { Color::WHITE } else { Color::srgb(0.36, 0.36, 0.36) };
        if img.color != c {
            img.color = c;
            tf.translation = Val2::px(0.0, if on(f.0) { -3.0 } else { 0.0 });
        }
    }
    // нажал «Готов!» или «Дальше» (или пошёл отсчёт) — клавиша на кнопке так и осталась утопленной
    let done = counting.iter().any(|c| c.0) || (matches!(state.get(), AppState::Intro | AppState::Results) && roster.me().is_some_and(on));
    for mut q in &mut cues {
        if q.press == Press::Ok && q.down != done {
            q.down = done;
        }
    }
}

/// Идёт ли игра — для страницы: закрывают вкладку посреди игры (Ctrl+W), и она переспросит (`beforeunload` в index.html).
fn guard_tab(_state: Res<State<AppState>>) {
    #[cfg(target_arch = "wasm32")]
    if let Some(w) = web_sys::window() {
        let playing = !matches!(_state.get(), AppState::Boot | AppState::Menu | AppState::Net);
        let _ = js_sys::Reflect::set(&w, &"chushpanyPlaying".into(), &playing.into());
    }
}

// ================================================================= меню

/// В браузере выходить некуда: «Выход» убран, Esc в меню ничего не закрывает.
const WEB: bool = cfg!(target_arch = "wasm32");
const MENU_ITEMS: &[&str] = if WEB { &["Одиночная игра", "Игра по сети", "Как играть", "Настройки"] } else { &["Одиночная игра", "Игра по сети", "Как играть", "Настройки", "Выход"] };

#[derive(Component, Clone)]
struct MenuToast;

fn enter_menu(mut commands: Commands, art: Res<Art>, mut sel: ResMut<Sel>, net: Res<Net>) {
    sel.0 = 0;
    let scope = DespawnOnExit(AppState::Menu);
    scenery::backdrop(&mut commands, "cover", scope.clone());
    // тень снизу и слева (`.home:after` кита): строки читаются на обложке
    let fade = |angle: f32, c: Color, to: f32| -> Gradient {
        LinearGradient { angle, stops: vec![ColorStop::new(c, Val::Percent(0.0)), ColorStop::new(c.with_alpha(0.0), Val::Percent(to))], ..default() }.into()
    };
    commands.spawn((
        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
        BackgroundGradient(vec![fade(LinearGradient::TO_TOP, Color::srgba(0.024, 0.067, 0.082, 0.86), 15.0), fade(LinearGradient::TO_RIGHT, Color::srgba(0.012, 0.047, 0.059, 0.4), 48.0)]),
        scope.clone(),
    ));
    // слева вывеска и строки, всё чуть наклонено (`.menu-block`); справа на обложке енот
    let block = Node { position_type: PositionType::Absolute, left: Val::Px(69.0), top: Val::Px(74.0), width: Val::Px(560.0), flex_direction: FlexDirection::Column, ..default() };
    commands.spawn((block, UiTransform::from_rotation(Rot2::degrees(-3.0)), scope.clone())).with_children(|p| {
        p.spawn((ImageNode::new(art.wordmark.clone()), Node { width: Val::Px(560.0), height: Val::Px(160.0), ..default() }));
        p.spawn(Node { justify_content: JustifyContent::Center, margin: UiRect::top(Val::Px(-10.0)), ..hbox(12.0) }).with_children(|p| {
            let line = || (Node { width: Val::Px(62.0), height: Val::Px(2.0), ..default() }, BackgroundColor(T_GOLD));
            p.spawn(line());
            p.spawn(ico(Icon::Star, 16.0, T_GOLD));
            p.spawn((Text::new("НОЧНЫЕ ИГРИЩА"), display(19.0), TextColor(T_GOLD), bevy::text::LetterSpacing::Px(3.2)));
            p.spawn(ico(Icon::Star, 16.0, T_GOLD));
            p.spawn(line());
        });
        let rows = Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), margin: UiRect::new(Val::Px(50.0), Val::ZERO, Val::Px(44.0), Val::ZERO), ..default() };
        p.spawn((rows, UiTransform::from_rotation(Rot2::degrees(1.6)))).with_children(|p| {
            for (i, s) in MENU_ITEMS.iter().enumerate() {
                menu_row(p, i, MENU_ICONS[i], *s);
            }
            // почему выкинуло из игры по сети
            let why = if let crate::net::Phase::Failed(s) = &net.phase { s.clone() } else { String::new() };
            p.spawn((hud_text(why, SMALL, HUD_BAD), MenuToast));
        });
    });
    // клавиши внизу слева
    commands.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(51.0), bottom: Val::Px(29.0), ..hbox(7.0) }, scope)).with_children(|p| {
        p.spawn(cue(Press::Nav("↑↓")));
        p.spawn((hud_text("Выбор", 13.0, PAPER), Node { margin: UiRect::right(Val::Px(16.0)), ..default() }));
        p.spawn(cue(Press::Ok));
        p.spawn(hud_text("Подтвердить", 13.0, PAPER));
    });
}

const MENU_ICONS: [Icon; 5] = [Icon::Play, Icon::People, Icon::Book, Icon::Gear, Icon::Close];

#[derive(Component, Clone)]
struct HelpOverlay;

/// Полоска в меню: игрок уже выбрал, куда идёт, а картинки подвала ещё качаются.
#[derive(Component, Clone)]
struct MenuWait;

#[allow(clippy::too_many_arguments)]
fn menu_update(
    mut commands: Commands,
    input: Res<MenuInput>,
    settings: Res<Settings>,
    mut sui: ResMut<SettingsUi>,
    mut sel: ResMut<Sel>,
    help: Query<Entity, With<HelpOverlay>>,
    lobby: Res<LobbySettings>,
    mut next: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    mut sfx: MessageWriter<Sfx>,
    ld: Res<crate::art::ArtLoader>,
    bar: Query<Entity, With<MenuWait>>,
    mut going: Local<Option<usize>>,
) {
    if sui.open {
        return;
    }
    if let Ok(h) = help.single() {
        if input.confirm || input.back {
            commands.entity(h).despawn();
            sfx.write(Sfx::Click);
        }
        return;
    }
    let n = MENU_ITEMS.len();
    sel.0 = sel.0.min(n - 1);
    if input.up {
        sel.0 = (sel.0 + n - 1) % n;
        sfx.write(Sfx::Click);
    }
    if input.down {
        sel.0 = (sel.0 + 1) % n;
        sfx.write(Sfx::Click);
    }
    // передумал, пока ждал, — остаётся в меню
    if input.confirm || input.up || input.down || input.back {
        *going = None;
        bar.iter().for_each(|e| commands.entity(e).despawn());
    }
    if input.confirm {
        sfx.write(Sfx::Go);
        *going = Some(sel.0);
        if sel.0 < 2 && !ld.idle() {
            let at = Node { position_type: PositionType::Absolute, left: Val::Px(51.0), bottom: Val::Px(66.0), width: Val::Px(410.0), height: Val::Px(10.0), ..default() };
            commands
                .spawn((at, BackgroundColor(PANEL_LINE), MenuWait, DespawnOnExit(AppState::Menu)))
                .with_child((Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(T_GOLD), TimerBar));
        }
    }
    // первые две строки ведут к чушпанам: без картинок их не видно
    if let Some(row) = going.take_if(|row| *row >= 2 || ld.idle()) {
        match row {
            0 => {
                commands.insert_resource(crate::lobby::solo(&lobby, &settings));
                next.set(AppState::Lobby);
            }
            1 => next.set(AppState::Net),
            2 => spawn_help(&mut commands),
            3 => open_settings(&mut commands, &mut sui, &mut sel),
            _ => {
                exit.write(AppExit::Success);
            }
        }
    }
    // случайный Esc игру не закрывает: сперва встаёт на «Выход», а закрывает уже оттуда
    if input.back && !WEB {
        if sel.0 == n - 1 {
            exit.write(AppExit::Success);
        } else {
            sel.0 = n - 1;
            sfx.write(Sfx::Click);
        }
    }
}

const HELP_STEPS: &[(&str, &str)] = &[
    ("1. Голосование", "из трёх мини-игр выбираете одну, за ночь без повторов.\nВыбрал — твой чушпан идёт к карточке. Ничья — рулетка."),
    ("2. Испытание", "два коротких раунда одной мини-игры, очки по сумме.\nПеред первым — карточка с правилами, между раундами — 3·2·1."),
    ("3. Итоги", "крышечки за место в серии: чем выше, тем больше. Последнего\nждёт беда — он грязнеет до конца ночи, но остаётся в игре."),
    ("4. Ларёк", "одна подлянка за визит и голос за следующую игру.\nПоследнему в серии первая подлянка даром — месть."),
    ("5. Рассвет", "последнее испытание, крышечки за него двойные.\nОтыграться можно до самого утра."),
    ("«Не глуши»", "другой режим, выбирается на доске в подвале.\nВсе вместе в одном фургоне, без мест и крышечек."),
];

fn spawn_help(commands: &mut Commands) {
    commands
        .spawn((root_center(), HelpOverlay, Modal(10), DespawnOnExit(AppState::Menu), GlobalZIndex(10), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55))))
        .with_children(|p| {
            p.spawn(panel(900.0)).with_children(|p| {
                p.spawn(title("Как играть", 48.0));
                p.spawn(text_center("Одна ночь во дворе — цепочка коротких испытаний.\nУ кого к утру больше всех пивных крышечек, тот и главный на районе.", SMALL, CHALK));
                p.spawn(rule());
                for (head, body) in HELP_STEPS {
                    p.spawn(Node { align_items: AlignItems::FlexStart, ..hbox(12.0) }).with_children(|p| {
                        p.spawn((text(*head, SMALL, T_GOLD), Node { width: Val::Px(140.0), flex_shrink: 0.0, ..default() }));
                        p.spawn(text(*body, SMALL, CHALK));
                    });
                }
                p.spawn(rule());
                hints(
                    p,
                    &[
                        (Press::Do(Ctl::Paw), "лапа"),
                        (Press::Do(Ctl::Jump), "прыжок"),
                        (Press::Do(Ctl::Fast), "быстрее"),
                        (Press::Do(Ctl::Duck), "ниже"),
                        (Press::Do(Ctl::Aim), "навести"),
                        (Press::Do(Ctl::Take), "взять"),
                        (Press::Pause, "пауза"),
                    ],
                );
                p.spawn(text_center("Удерживай Tab, чтобы увидеть игроков. Клавиши меняются в настройках. В меню работает и мышь.", SMALL, PANEL_DIM));
                primary_button(p, "Понятно", ());
            });
        });
}

// ================================================================= старт ночи

/// Кто из подвала идёт в ночь. Без слота — бот.
pub struct Guest {
    pub slot: Option<u8>,
    pub name: String,
    pub character: usize,
    pub hat: usize,
}

/// Запуск матча из подвала.
#[derive(bevy::ecs::system::SystemParam)]
pub struct StartMatch<'w> {
    cfg: Res<'w, Config>,
    roster: ResMut<'w, Roster>,
    skill: ResMut<'w, BotSkill>,
    effects: ResMut<'w, Effects>,
    intents: ResMut<'w, Intents>,
    pranks: ResMut<'w, PendingPranks>,
    rng: ResMut<'w, GameRng>,
    clock: ResMut<'w, RoundClock>,
    pub mstate: ResMut<'w, MatchState>,
    pub next: ResMut<'w, NextState<AppState>>,
}

impl StartMatch<'_> {
    /// `me` — слот игрока за этим экраном; `seed` — по сети общий, чтобы у всех вышла одна ночь.
    pub fn start(&mut self, guests: &[Guest], night: &Night, me: u8, seed: Option<u64>) {
        if let Some(seed) = seed {
            self.rng.0 = StdRng::seed_from_u64(seed);
        }
        let human_is_bot = self.cfg.autoplay && !self.cfg.monkey;
        // «Не глуши»: одна дорога, и едут по ней только люди (боты — лишь в автопрогоне)
        let van = night.van || self.cfg.only_game == Some(Game::Neglushi);
        let guests: Vec<&Guest> = guests.iter().filter(|g| !van || human_is_bot || g.slot.is_some()).collect();
        let players: Vec<PlayerInfo> = guests
            .iter()
            .enumerate()
            .map(|(i, h)| PlayerInfo {
                name: h.name.clone(),
                character: h.character,
                hat: h.hat,
                is_bot: human_is_bot || h.slot.is_none(),
                caps: 0,
                mess: 0,
                color: palette::player_color(i),
                slot: h.slot,
                you: h.slot == Some(me) && !human_is_bot,
            })
            .collect();
        let n = players.len();
        let base = match night.difficulty {
            0 => 0.35,
            2 => 0.85,
            _ => 0.6,
        };
        self.skill.skill = (0..n).map(|_| (base + self.rng.range(-0.1, 0.1)).clamp(0.1, 1.0)).collect();
        self.roster.players = players;
        *self.effects = Effects::new(n);
        self.intents.0 = vec![Intent::default(); n];
        self.pranks.0.clear();
        // часы прошлой ночи (у пришедшего позже их нет) входят в сверку по сети: обнуляем у всех
        *self.clock = RoundClock::default();
        let total = if van { 1 } else { night.rounds.max(1) as usize };
        // мини-игры выбирают голосованием перед каждым испытанием; `--game` — для проверок, без голосования
        let schedule: Vec<Game> = self.cfg.only_game.or(van.then_some(Game::Neglushi)).map(|g| vec![g; total]).unwrap_or_default();
        let played = self.mstate.matches_played;
        // на полигоне (времени без конца) ни голосования за вид, ни правил: сразу 3·2·1 и во двор, вид — на V
        let view = self.cfg.limit.is_some_and(f32::is_infinite).then_some(false);
        *self.mstate = MatchState { schedule, total, view, repeats: night.repeats.max(1) as usize, matches_played: played, ..default() };
        info!("Новый матч: {} игроков ({} людей), {} испытаний по {} раунда", n, guests.iter().filter(|g| g.slot.is_some()).count(), total, self.mstate.repeats);
        self.next.set(self.mstate.next_screen());
    }
}

/// Перед новым испытанием выходят те, кто спустился в подвал посреди ночи. Есть место — новый чушпан
/// с крышечками последнего: не безнадёжно, но и не даром. Мест нет — забирает бота с меньшими крышечками.
#[allow(clippy::too_many_arguments)]
fn admit_late(
    sim: Option<Res<crate::lobby::LobbySim>>,
    net: Res<Net>,
    cfg: Res<Config>,
    state: Res<State<AppState>>,
    mut mstate: ResMut<MatchState>,
    mut roster: ResMut<Roster>,
    mut effects: ResMut<Effects>,
) {
    let Some(sim) = sim else { return };
    // между раундами одной серии состав не трогаем: по нему считаются очки серии
    if *state.get() == AppState::Intro && mstate.sub != 0 {
        return;
    }
    // командную игру уже выбрали: опоздавшие ждут следующей, если с ними команды не делятся поровну
    if *state.get() != AppState::Vote {
        let max = crate::net::proto::MAX_PLAYERS;
        let new = sim.people().filter(|p| roster.index_of(p.slot).is_none()).count();
        let n = (roster.len() + new).min(max).max(roster.len());
        let game = mstate.current();
        if n != roster.len() && (game.team_count(n).is_none() || (!mstate.teams.is_empty() && game.team_count(n) != game.team_count(roster.len()))) {
            return;
        }
    }
    let is_bot = cfg.autoplay && !cfg.monkey;
    for p in sim.people() {
        if roster.index_of(p.slot).is_some() {
            continue;
        }
        let mut info = PlayerInfo {
            name: p.name.clone(),
            character: p.character as usize,
            hat: p.hat as usize,
            is_bot,
            caps: roster.players.iter().map(|q| q.caps).min().unwrap_or(0),
            mess: 0,
            color: Color::NONE,
            slot: Some(p.slot),
            you: p.slot == net.slot && !is_bot,
        };
        let i = if roster.len() < crate::net::proto::MAX_PLAYERS {
            roster.players.push(info);
            effects.join();
            roster.len() - 1
        } else if let Some(i) = roster.ids().filter(|&i| roster.players[i].slot.is_none()).min_by_key(|&i| roster.players[i].caps) {
            (info.caps, info.mess) = (roster.players[i].caps, roster.players[i].mess);
            roster.players[i] = info;
            i
        } else {
            // все десять — люди: выйдет, когда кто-нибудь уйдёт
            continue;
        };
        roster.players[i].color = palette::player_color(i);
        info!("{} выходит посреди ночи", roster.players[i].name);
    }
    let n = roster.len();
    mstate.points.resize(n, 0);
}

/// Кто из людей нажал «готов» на этом экране (карточка, итоги, ларёк, пьедестал).
#[derive(Resource, Default, Clone)]
pub struct Ready {
    who: Vec<bool>,
    /// Своё «готов» уже отправлено.
    sent: bool,
    /// Сколько экран открыт (своё время, только чтобы не нажать случайно сразу).
    shown: f32,
}

impl Ready {
    fn reset(&mut self, n: usize) {
        *self = Ready { who: vec![false; n], ..default() };
    }
    /// «Готов» из такта.
    fn collect(&mut self, tick: &TickIn, roster: &Roster) {
        for (s, c) in &tick.cmds {
            if *c == Cmd::Ready {
                if let Some(i) = roster.index_of(*s) {
                    if i < self.who.len() {
                        self.who[i] = true;
                    }
                }
            }
        }
    }
    /// (готовы, всего людей)
    fn count(&self, roster: &Roster) -> (usize, usize) {
        let humans: Vec<usize> = roster.ids().filter(|&i| !roster.players[i].is_bot).collect();
        (humans.iter().filter(|&&i| self.who.get(i).copied().unwrap_or(false)).count(), humans.len())
    }
    fn all(&self, roster: &Roster) -> bool {
        let (r, n) = self.count(roster);
        r == n
    }
    fn send(&mut self, out: &mut Outbox) {
        if !self.sent {
            self.sent = true;
            out.0.push(Cmd::Ready);
        }
    }
}

// ================================================================= голосование за мини-игру
// Отдельным экраном — только перед первым испытанием; дальше те же афиши справа в ларьке.
// Выбрал игру — твой чушпан идёт к её карточке. Конец, когда проголосовали все люди или вышло время.
// Ничья — проигравшие карточки гаснут, рамка бегает по оставшимся и встаёт на победителе.

/// Сколько мини-игр на выбор.
const VOTE_OPTS: usize = 3;
/// С такой вероятностью бот голосует так же, как люди (большинство людей).
const BOT_FOLLOW: f32 = 0.75;
/// Размеры в UI (1280×720), смещение от центра по X. Голосующие стоят в мире 320×180.
#[derive(Clone, Copy)]
struct CardLayout {
    x: f32,
    top: f32,
    width: f32,
    gap: f32,
    feet: f32,
}

const VOTE_CARDS: CardLayout = CardLayout { x: 0.0, top: 116.0, width: 234.0, gap: 28.0, feet: -73.0 };
const SHOP_CARDS: CardLayout = CardLayout { x: 220.0, top: 116.0, width: 222.0, gap: 22.0, feet: -72.0 };
/// Скорость чушпана, идущего к карточке (пиксели мира в секунду).
const VOTER_SPEED: f32 = 110.0;

#[derive(Resource, Default, Clone)]
struct VoteUi {
    options: Vec<Game>,
    /// Голос каждого игрока: номер варианта.
    votes: Vec<Option<usize>>,
    /// Кто в каком порядке голосовал: в таком порядке встают у карточки.
    order: Vec<usize>,
    /// Свой голос уже отправлен.
    sent: bool,
    /// Когда голосует бот (секунды от открытия экрана); у людей None.
    bot_at: Vec<Option<f32>>,
    /// За что боты, пока не проголосовал ни один человек.
    fallback: usize,
    /// Сколько экран открыт и сколько можно.
    t: f32,
    limit: f32,
    winner: Option<usize>,
    /// Между кем жребий (один вариант — ничьей нет).
    tied: Vec<usize>,
    /// Рулетка: (вариант, с какой секунды после итога подсвечен).
    spin: Vec<(usize, f32)>,
    /// Секунды после итога; когда штамп «Играем!» и когда экран закрывается.
    since: f32,
    win_at: f32,
    end_at: f32,
    /// Ларёк: сколько ставня идёт вниз после того, как проголосовали все (на голосовании 0).
    grace: f32,
    /// Когда закроется: все люди проголосовали + `grace`.
    close_at: Option<f32>,
}

impl VoteUi {
    /// Насколько опущена ставня ларька: последние `grace` секунд до закрытия, закрыт — 1.
    fn shutter(&self) -> f32 {
        if self.winner.is_some() {
            return 1.0;
        }
        if self.grace <= 0.0 {
            return 0.0;
        }
        let end = self.close_at.unwrap_or(self.limit).min(self.limit);
        ((self.t - (end - self.grace)) / self.grace).clamp(0.0, 1.0)
    }
}

/// Записи на ставне всплывают по одной; длинный список быстрее, чтобы уложиться в ~3 с.
fn reveal_step(n: usize) -> f32 {
    (2.5 / n.max(1) as f32).min(0.5)
}

/// Карточка варианта `.0`.
#[derive(Component, Clone)]
struct Card(usize);
/// Текст карточки; `.1` — второстепенный.
#[derive(Component, Clone)]
struct CardText(usize, bool);
/// Штамп «Играем!».
#[derive(Component, Clone)]
struct CardWin(usize);
/// Клавиши у афиш, пока выбираешь: «голосовать» на карточке `.0`, `usize::MAX` — «листать» по бокам.
#[derive(Component, Clone)]
struct CardKey(usize);
/// Чушпан игрока `i` на экране голосования: стоит дома (у прилавка), проголосовал — идёт к карточке.
#[derive(Component, Clone)]
struct Voter {
    i: usize,
    home: Vec2,
    pos: Vec2,
}

/// Выключены из голосования (через --game запускаются).
/// «Не глуши» — не мини-игра, а отдельный режим (`MatchState::trip`): в голосовании его не бывает.
const DISABLED: [Game; 12] = [Game::Neglushi, Game::Fortochka, Game::Duel, Game::Raid, Game::Tarzanka, Game::Kroty, Game::Kucha, Game::Pochta, Game::Divan, Game::Shashlyk, Game::Shelkovitsa, Game::Skakalka];

/// Варианты: ещё не игранные этой ночью, вперемешку. Кончились — снова все.
/// Командные — только если `n` игроков делятся на команды поровну.
fn vote_options(played: &[Game], n: usize, rng: &mut GameRng) -> Vec<Game> {
    let mut pool: Vec<_> = Game::ALL.into_iter().filter(|g| !DISABLED.contains(g) && g.team_count(n).is_some()).collect();
    if pool.iter().any(|g| !played.contains(g)) {
        pool.retain(|g| !played.contains(g));
    }
    rng.shuffle(&mut pool);
    pool.truncate(VOTE_OPTS);
    pool
}

/// Новое голосование: боты заранее решают, на какой секунде голосовать.
fn vote_start(ui: &mut VoteUi, options: Vec<Game>, roster: &Roster, limit: f32, rng: &mut GameRng) {
    let fallback = rng.int(0, options.len() as i32) as usize;
    let bot_at = roster.players.iter().map(|p| if p.is_bot { Some(rng.range(2.0, 9.0).min(limit * 0.7)) } else { None }).collect();
    *ui = VoteUi { options, votes: vec![None; roster.len()], bot_at, fallback, limit, ..default() };
}

/// Голос бота: как большинство людей (`BOT_FOLLOW`), иначе за другой вариант. Люди ещё молчат — за `fallback`.
fn bot_vote(votes: &[Option<usize>], bots: &[bool], opts: usize, fallback: usize, rng: &mut GameRng) -> usize {
    let mut c = vec![0u32; opts];
    for (v, &bot) in votes.iter().zip(bots) {
        if let (Some(v), false) = (v, bot) {
            c[*v] += 1;
        }
    }
    let best = c.iter().copied().max().unwrap_or(0);
    let lead = if best == 0 { fallback } else { rng.pick(&(0..opts).filter(|&k| c[k] == best).collect::<Vec<_>>()).unwrap_or(fallback) };
    if opts < 2 || rng.chance(BOT_FOLLOW) { lead } else { (lead + 1 + rng.int(0, opts as i32 - 1) as usize) % opts }
}

/// Итог: оставшиеся боты голосуют, больше голосов — победитель, ничья — жребий между лидерами.
/// Возвращает (победитель, между кем был жребий).
fn resolve_vote(purchases: &PendingPranks, votes: &mut [Option<usize>], bots: &[bool], opts: usize, fallback: usize, rng: &mut GameRng) -> (usize, Vec<usize>) {
    for i in 0..votes.len() {
        if bots[i] && votes[i].is_none() {
            let v = bot_vote(votes, bots, opts, fallback, rng);
            votes[i] = Some(v);
        }
    }
    let mut c = vec![0u32; opts];
    // При нескольких покупках «Блата» решают только проголосовавшие владельцы.
    let exclusive = purchases.0.iter().any(|&(i, item, _)| item == ShopItem::Blat && votes[i].is_some());
    for (i, &vote) in votes.iter().enumerate() {
        let Some(v) = vote else { continue };
        let item = purchases.0.iter().find(|x| x.0 == i).map(|x| x.1);
        c[v] += match item {
            Some(ShopItem::Blat) => 1,
            _ if exclusive => 0,
            Some(ShopItem::Influence) => 3,
            _ => 1,
        };
    }
    let best = c.iter().copied().max().unwrap_or(0);
    let tied: Vec<usize> = (0..opts).filter(|&k| c[k] == best).collect();
    (rng.pick(&tied).unwrap_or(fallback), tied)
}

/// Рулетка по ничьей: рамка бежит по `tied` слева направо и тормозит, последний шаг — на победителе
/// (победителя уже выбрал общий жребий, анимация только доезжает до него — у всех одинаково).
/// Шаги (вариант, с какой секунды) и когда штамп. Без ничьей — пусто.
fn spin_steps(tied: &[usize], winner: usize) -> (Vec<(usize, f32)>, f32) {
    let l = tied.len();
    if l < 2 {
        return (vec![], 0.0);
    }
    let n = if l == 2 { 12 } else { 13 };
    let wi = tied.iter().position(|&k| k == winner).unwrap_or(0);
    let s0 = (wi + l * n - (n - 1)) % l;
    let mut t = SPIN_PRE;
    let steps = (0..n)
        .map(|j| {
            let at = t;
            let u = j as f32 / (n - 1) as f32;
            t += 0.06 + 0.42 * u * u * u;
            (tied[(s0 + j) % l], at)
        })
        .collect();
    (steps, t)
}

/// По пять голосов в ряд. Шаг и смещение центра совпадают с раскладкой афиш.
fn card_spot(k: usize, opts: usize, slot: usize, lay: CardLayout) -> Vec2 {
    let cx = (lay.x + (k as f32 - (opts as f32 - 1.0) / 2.0) * (lay.width + lay.gap)) / 4.0;
    let (row, col) = (slot / 5, slot % 5);
    let step = lay.width / 4.0 / 5.5;
    Vec2::new(cx + (col as f32 - 2.0 + row as f32 * 0.35) * step, lay.feet - row as f32 * 12.0)
}

fn voter_home(i: usize, n: usize, lay: CardLayout) -> Vec2 {
    let spacing = ((lay.width + lay.gap) * 3.0 / 4.0 / n as f32).min(24.0);
    Vec2::new(lay.x / 4.0 + (i as f32 - (n as f32 - 1.0) / 2.0) * spacing, lay.feet)
}

/// Наклон карточки, как в ките: крайние чуть влево, средняя вправо.
fn card_tilt(k: usize) -> Rot2 {
    Rot2::degrees(if k % 2 == 1 { 1.5 } else { -1.0 })
}

/// Ночь экранов-интерфейсов (голосование, ларёк) с мягким светом слева сверху, как `.maps` кита.
fn night_bg(commands: &mut Commands, art: &Art, scope: impl Bundle + Clone) {
    commands.spawn((Sprite::from_color(T_NIGHT, Vec2::new(320.0, 180.0)), Transform::default(), scope.clone()));
    let glow = Sprite { image: art.soft_shadow.clone(), color: T_UMBER.with_alpha(0.48), custom_size: Some(Vec2::new(430.0, 250.0)), ..default() };
    commands.spawn((glow, Transform::from_xyz(-64.0, 27.0, 0.01), scope));
}

/// Карточки-афиши игр. `row0` — строка меню первой карточки (мышь выбирает и голосует).
fn spawn_cards(commands: &mut Commands, art: &Art, scope: impl Bundle + Clone, options: &[Game], row0: usize, lay: CardLayout) {
    let pic = |k: usize| art.posters.get(options[k].info().key).cloned().unwrap_or_default();
    // Показываем всю афишу 2:3. Под ней оставляем место под подпись.
    deal(commands, art, scope, options.len(), row0, lay, 1.5, 102.0, pic, |p, k| {
        let info = options[k].info();
        let mut mode = info.mode.label().chars();
        let mode: String = mode.next().map(|c| c.to_uppercase().chain(mode).collect()).unwrap_or_default();
        // билет: название и режим
        p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), padding: UiRect::top(Val::Px(10.0)), ..default() }).with_children(|p| {
            p.spawn((big(info.title, 18.0, INK), Node { align_self: AlignSelf::Start, ..default() }, CardText(k, false)));
            p.spawn(hbox(8.0)).with_children(|p| {
                p.spawn(ico(mode_icon(info.mode), 16.0, INK));
                p.spawn((text(mode, 14.0, INK), CardText(k, true)));
            });
        });
        if options[k].deep() {
            let w = lay.width * 0.33;
            let corner = Node { position_type: PositionType::Absolute, top: Val::Px(-15.0), right: Val::Px(-20.0), width: Val::Px(w), height: Val::Px(w * 78.0 / 108.0), ..default() };
            // `CardPoster` — чтобы у выбывшей афиши билет гас вместе с ней
            p.spawn((ImageNode::new(art.ticket3d.clone()), corner, UiTransform::from_rotation(Rot2::degrees(8.0)), CardPoster(k)));
        }
    });
}

/// Виды на выбор в порядке `Art::views`: слева третье лицо, справа первое.
const FACES: [u8; 2] = [3, 1];
const VIEW_CARDS: CardLayout = CardLayout { x: 0.0, top: 116.0, width: 440.0, gap: 36.0, feet: -73.0 };

/// Сколько выбирают вид.
const VIEW_T: f32 = 5.0;
/// Сколько при ничьей светятся обе карточки, прежде чем печать ляжет на третье лицо.
const VIEW_TIE: f32 = 0.7;

/// Две карточки вида: плакат, значок и подпись. Под третьим лицом — клавиша, которой его меняют в игре.
fn spawn_views(commands: &mut Commands, art: &Art, scope: impl Bundle + Clone) {
    deal(commands, art, scope, FACES.len(), 0, VIEW_CARDS, 2.0 / 3.0, 102.0, |k| art.views[k].clone(), |p, k| {
        let third = FACES[k] == 3;
        let (icon, title, note) = if third { (Icon::Behind, "От третьего лица", "сменить на первое") } else { (Icon::Eye, "От первого лица", "без переключения") };
        p.spawn(Node { height: Val::Px(73.0), padding: UiRect::left(Val::Px(6.0)), ..hbox(16.0) }).with_children(|p| {
            p.spawn(ico(icon, 44.0, INK));
            p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() }).with_children(|p| {
                p.spawn((big(title, 22.0, INK), Node { align_self: AlignSelf::Start, ..default() }, CardText(k, false)));
                p.spawn(Node { height: Val::Px(32.0), ..hbox(8.0) }).with_children(|p| {
                    if third {
                        p.spawn(cue(Press::Do(Ctl::View)));
                    }
                    p.spawn((text(note, 15.0, INK), CardText(k, true)));
                });
            });
        });
    });
}

/// Раскладывает карточки: бумага с тенью, картинка (`tall` — высота к ширине), под ней `foot` пикселей на подпись `sign`.
#[allow(clippy::too_many_arguments)]
fn deal(commands: &mut Commands, art: &Art, scope: impl Bundle + Clone, n: usize, row0: usize, lay: CardLayout, tall: f32, foot: f32, pic: impl Fn(usize) -> Handle<Image>, sign: impl Fn(&mut ChildSpawnerCommands, usize)) {
    let wrap = Node {
        position_type: PositionType::Absolute,
        top: Val::Percent(50.0),
        left: Val::Percent(50.0),
        margin: UiRect::new(Val::Px(lay.x), Val::ZERO, Val::Px(lay.top - 360.0), Val::ZERO),
        column_gap: Val::Px(lay.gap),
        width: Val::Px(lay.width * n as f32 + lay.gap * n.saturating_sub(1) as f32),
        ..default()
    };
    let pad = 11.0;
    let high = (lay.width - 2.0 * pad) * tall;
    commands.spawn((wrap, UiTransform::from_translation(Val2::percent(-50.0, 0.0)), scope)).with_children(|p| {
        for k in 0..n {
            p.spawn((
                Node { width: Val::Px(lay.width), flex_direction: FlexDirection::Column, padding: UiRect { top: Val::Px(18.0), ..UiRect::all(Val::Px(pad)) }, height: Val::Px(high + foot), ..default() },
                UiTransform::from_rotation(card_tilt(k)),
                ZIndex(0),
                Card(k),
                Hot(row0 + k, Act::Ok),
                OwnLook,
            ))
            .with_children(|p| {
                // Разворачиваем рваный край через одну афишу. Иллюстрация остаётся целой.
                for (offset, color) in [(6.0, CARD_SHADOW), (0.0, PAPER)] {
                    let node = Node { position_type: PositionType::Absolute, left: Val::Px(offset), top: Val::Px(offset), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
                    let paper = ImageNode { flip_x: k % 2 == 1, ..ImageNode::new(art.ticket.clone()).with_mode(NodeImageMode::Stretch).with_color(color) };
                    let mut entity = p.spawn((node, paper));
                    if offset == 0.0 {
                        entity.insert(CardPaper(k));
                    }
                }
                p.spawn((ImageNode::new(pic(k)), Node { width: Val::Percent(100.0), height: Val::Px(high), flex_shrink: 0.0, ..default() }, CardPoster(k)));
                sign(p, k);
                // чем голосовать — на выбранной афише
                p.spawn((Node { position_type: PositionType::Absolute, right: Val::Px(12.0), bottom: Val::Px(14.0), display: Display::None, ..default() }, CardKey(k))).with_child(cue(Press::Ok));
                // печать «Играем!» на афише
                p.spawn((
                    Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(pad + high * 0.4), justify_content: JustifyContent::Center, display: Display::None, ..default() },
                    CardWin(k),
                ))
                .with_children(|p| {
                    p.spawn((
                        Node { padding: UiRect::axes(Val::Px(14.0), Val::Px(4.0)), border: UiRect::all(Val::Px(3.0)), ..default() },
                        BackgroundColor(PAPER),
                        BorderColor::all(STAMP),
                        UiTransform::from_rotation(Rot2::degrees(-8.0)),
                    ))
                    .with_child(big("Играем!", 30.0, STAMP));
                });
            });
        }
    });
}

/// Значок режима игры.
pub fn mode_icon(m: Mode) -> Icon {
    match m {
        Mode::Ffa => Icon::Duel,
        Mode::Teams => Icon::Teams,
        Mode::Coop => Icon::People,
    }
}

fn vote_heading(p: &mut ChildSpawnerCommands, mstate: &MatchState, title: &str, size: f32) {
    p.spawn(hbox(8.0)).with_children(|p| eyebrow(p, mstate));
    p.spawn(hbox(10.0)).with_children(|p| {
        p.spawn(big(title, size, PAPER));
        p.spawn(grow());
        p.spawn(ico(Icon::Clock, 22.0, PAPER));
        p.spawn((Node { width: Val::Px(146.0), height: Val::Px(7.0), ..default() }, BackgroundColor(T_INK)))
            .with_child((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(T_GOLD), TimerBar));
    });
}

#[allow(clippy::too_many_arguments)]
fn enter_vote(mut commands: Commands, art: Res<Art>, mut ld: ResMut<crate::art::ArtLoader>, roster: Res<Roster>, mstate: Res<MatchState>, cfg: Res<Config>, mut rng: ResMut<GameRng>, mut ui: ResMut<VoteUi>, mut sel: ResMut<Sel>) {
    let scope = DespawnOnExit(AppState::Vote);
    let options = vote_options(&mstate.schedule, roster.len(), &mut rng);
    vote_start(&mut ui, options, &roster, if cfg.monkey { 3.0 } else if cfg.autoplay { 0.3 } else { VOTE_T }, &mut rng);
    sel.0 = 0;
    vote_screen(&mut commands, &art, &roster, &mstate, scope.clone(), "Во что играем?", VOTE_OPTS, VOTE_CARDS);
    spawn_cards(&mut commands, &art, scope, &ui.options, 0, VOTE_CARDS);
    preload_candidates(&mut ld, &ui.options);
}

/// От какого лица играем: та же игра на обеих карточках, боты своего мнения не имеют.
#[allow(clippy::too_many_arguments)]
fn enter_view(mut commands: Commands, art: Res<Art>, mut ld: ResMut<crate::art::ArtLoader>, roster: Res<Roster>, mstate: Res<MatchState>, cfg: Res<Config>, mut ui: ResMut<VoteUi>, mut sel: ResMut<Sel>) {
    let scope = DespawnOnExit(AppState::View);
    let (g, n) = (mstate.current(), roster.len());
    let limit = if cfg.monkey { 3.0 } else if cfg.autoplay { 0.3 } else { VIEW_T };
    *ui = VoteUi { options: vec![g; FACES.len()], votes: vec![None; n], bot_at: vec![None; n], limit, ..default() };
    sel.0 = 0;
    vote_screen(&mut commands, &art, &roster, &mstate, scope.clone(), g.info().title, FACES.len(), VIEW_CARDS);
    spawn_views(&mut commands, &art, scope);
    preload_candidates(&mut ld, &[g]);
}

/// Экран с карточками: ночь, чушпаны рядком, заголовок с часами, по бокам — чем листать.
#[allow(clippy::too_many_arguments)]
fn vote_screen(commands: &mut Commands, art: &Art, roster: &Roster, mstate: &MatchState, scope: impl Bundle + Clone, title: &str, cards: usize, lay: CardLayout) {
    let n = roster.len();
    night_bg(commands, art, scope.clone());
    for i in 0..n {
        let home = voter_home(i, n, lay);
        let e = spawn_critter(commands, art, roster, i, home);
        commands.entity(e).entry::<Transform>().and_modify(|mut t| t.scale = Vec3::splat(0.85));
        commands.entity(e).insert((scope.clone(), Voter { i, home, pos: home }));
    }
    let width = lay.width * cards as f32 + lay.gap * (cards - 1) as f32;
    commands.spawn((root_center(), scope.clone())).with_children(|p| {
        let head = Node { width: Val::Px(width), height: Val::Px(720.0), padding: UiRect::top(Val::Px(16.0)), flex_direction: FlexDirection::Column, ..default() };
        p.spawn(head).with_children(|p| vote_heading(p, mstate, title, 54.0));
    });
    // чем листать — по бокам от афиш
    let sides = Node { position_type: PositionType::Absolute, left: Val::Percent(50.0), top: Val::Px(300.0), width: Val::Px(width + 150.0), justify_content: JustifyContent::SpaceBetween, ..default() };
    commands.spawn((sides, UiTransform::from_translation(Val2::percent(-50.0, 0.0)), CardKey(usize::MAX), scope)).with_children(|p| {
        p.spawn(cue_big(Press::Nav("←"), 1.4));
        p.spawn(cue_big(Press::Nav("→"), 1.4));
    });
}

/// Грузим кандидатов, пока голосуют, и отпускаем старые карты (по ~6 МБ на каждую).
fn preload_candidates(ld: &mut crate::art::ArtLoader, options: &[Game]) {
    let keep: Vec<_> = SCREEN_MAPS.into_iter().chain(options.iter().copied().map(game_map)).collect();
    ld.keep_maps(&keep);
    for g in options {
        ld.map(game_map(*g));
        ld.hurry(&format!("maps/{}.webp", game_map(*g)));
        ld.hurry(&format!("posters/{}.webp", g.info().key));
    }
    if options.iter().any(|g| g.deep()) {
        crate::art::VIEWS.into_iter().chain(["ticket3d.webp"]).for_each(|f| ld.hurry(f));
    }
}

/// Выбор карточки на отдельном экране голосования: ←→ и Enter или клик.
#[allow(clippy::too_many_arguments)]
fn vote_update(input: Res<MenuInput>, state: Res<State<AppState>>, paused: Res<Paused>, roster: Res<Roster>, mut ui: ResMut<VoteUi>, mut out: ResMut<Outbox>, mut sel: ResMut<Sel>, mut bars: Query<&mut Node, With<TimerBar>>, mut sfx: MessageWriter<Sfx>) {
    set_bar(&mut bars, if ui.winner.is_some() { 0.0 } else { 1.0 - ui.t / ui.limit.max(0.001) });
    let opts = ui.options.len();
    if paused.0 || ui.winner.is_some() || ui.sent || roster.me().is_none() || opts == 0 {
        return;
    }
    sel.0 = sel.0.min(opts - 1);
    if input.left {
        sel.0 = (sel.0 + opts - 1) % opts;
        sfx.write(Sfx::Click);
    }
    if input.right {
        sel.0 = (sel.0 + 1) % opts;
        sfx.write(Sfx::Click);
    }
    if input.confirm {
        ui.sent = true;
        let pick = sel.0 as u8;
        out.0.push(if *state.get() == AppState::View { Cmd::View { pick } } else { Cmd::Vote { pick } });
        sfx.write(Sfx::Go);
    }
}

/// Вид выбирают только люди, голос у каждого один. Поровну или все молчат — от третьего лица. Второе — ничья ли.
fn resolve_view(votes: &[Option<usize>]) -> (usize, bool) {
    let c = [0, 1].map(|k| votes.iter().filter(|v| **v == Some(k)).count());
    ((c[1] > c[0]) as usize, c[0] == c[1] && c[0] > 0)
}

/// Голоса из такта, боты, итог и рулетка. Конец — следующая мини-игра в расписание (или вид) и дальше по `next_screen`.
#[allow(clippy::too_many_arguments)]
fn vote_logic(
    (paused, net, cfg, tick, time): (Res<Paused>, Res<Net>, Res<Config>, Res<TickIn>, Res<Time>),
    mut roster: ResMut<Roster>,
    mut pending: ResMut<PendingPranks>,
    mut ui: ResMut<VoteUi>,
    mut rng: ResMut<GameRng>,
    mut mstate: ResMut<MatchState>,
    (state, mut next): (Res<State<AppState>>, ResMut<NextState<AppState>>),
    mut sfx: MessageWriter<Sfx>,
) {
    // без сети пауза замораживает голосование; по сети игра идёт дальше
    if paused.0 && !net.online {
        return;
    }
    let ui = &mut *ui;
    let view = *state.get() == AppState::View;
    let opts = ui.options.len();
    let bots: Vec<bool> = roster.players.iter().map(|p| p.is_bot).collect();
    for (s, c) in &tick.cmds {
        // голос с прошлого экрана мог опоздать: он не за вид
        let pick = match c {
            Cmd::Vote { pick } if !view => *pick,
            Cmd::View { pick } if view => *pick,
            _ => continue,
        };
        let Some(i) = roster.index_of(*s) else { continue };
        // голос можно перекинуть: чушпан перебегает и встаёт в конец очереди у новой афиши
        if ui.winner.is_none() && (pick as usize) < opts && ui.votes.get(i).is_some_and(|v| *v != Some(pick as usize)) {
            ui.votes[i] = Some(pick as usize);
            ui.order.retain(|&j| j != i);
            ui.order.push(i);
            sfx.write(Sfx::Click);
        }
    }
    let dt = time.delta_secs();
    let Some(w) = ui.winner else {
        ui.t += dt;
        for i in 0..ui.votes.len() {
            if ui.votes[i].is_none() && ui.bot_at[i].is_some_and(|at| ui.t >= at) {
                let v = bot_vote(&ui.votes, &bots, opts, ui.fallback, &mut rng);
                ui.votes[i] = Some(v);
                ui.order.push(i);
            }
        }
        let all = roster.ids().filter(|&i| !bots[i]).all(|i| ui.votes[i].is_some());
        if all && ui.close_at.is_none() {
            ui.close_at = Some(ui.t + ui.grace);
        }
        let done = ui.close_at.is_some_and(|at| ui.t >= at) || ui.t >= ui.limit;
        if done && view {
            let (w, tie) = resolve_view(&ui.votes);
            ui.win_at = if tie { VIEW_TIE } else { 0.0 };
            ui.end_at = if cfg.autoplay { 0.3 } else { ui.win_at + SPIN_AFTER };
            ui.tied = if tie { vec![0, 1] } else { vec![w] };
            ui.winner = Some(w);
            if !tie {
                sfx.write(Sfx::Win);
            }
            if !crate::net::shadow::active() {
                info!("Вид: {:?} голоса {:?} → от {}-го лица", ui.options[w], ui.votes, FACES[w]);
            }
        } else if done {
            let (w, tied) = resolve_vote(&pending, &mut ui.votes, &bots, opts, ui.fallback, &mut rng);
            for i in 0..ui.votes.len() {
                if ui.votes[i].is_some() && !ui.order.contains(&i) {
                    ui.order.push(i);
                }
            }
            let k = ui.options[w].team_count(roster.len()).unwrap_or(1);
            mstate.teams = if k > 1 && pending.0.iter().any(|x| x.1 == ShopItem::Police) {
                crate::minigames::split_into(roster.len(), k, &mut rng)
            } else { vec![] };
            mstate.log = shop::settle(&mut pending, &mut roster, &mstate.teams, &mut rng);
            let (spin, win_at) = spin_steps(&tied, w);
            ui.end_at = if cfg.autoplay { 0.3 } else if spin.is_empty() { WIN_T } else { win_at + SPIN_AFTER };
            if !cfg.autoplay && !mstate.log.is_empty() {
                // дочитать записи на ставне
                let n = mstate.log.len();
                ui.end_at = ui.end_at.max(0.3 + n as f32 * reveal_step(n) + 1.0);
            }
            ui.winner = Some(w);
            ui.tied = tied;
            ui.spin = spin;
            ui.win_at = win_at;
            ui.since = 0.0;
            if win_at == 0.0 {
                sfx.write(Sfx::Win);
            }
            if !crate::net::shadow::active() {
                info!("Голосование: {:?} голоса {:?} жребий {:?} → {:?}", ui.options, ui.votes, ui.tied, ui.options[w]);
            }
        }
        return;
    };
    let (before, now) = (ui.since, ui.since + dt);
    ui.since = now;
    // щелчок на каждый шаг рамки, штамп — фанфары
    if ui.spin.iter().any(|&(_, at)| at > before && at <= now) {
        sfx.write(Sfx::Click);
    }
    if ui.win_at > 0.0 && before < ui.win_at && now >= ui.win_at {
        sfx.write(Sfx::Win);
    }
    // боты в споре о виде не участвуют: идут туда, где решили
    if view && now >= ui.win_at {
        for i in roster.ids().filter(|&i| bots[i]) {
            if let Some(v @ None) = ui.votes.get_mut(i) {
                *v = Some(w);
                ui.order.push(i);
            }
        }
    }
    if now >= ui.end_at {
        if view {
            mstate.view = Some(FACES[w] == 1);
        } else if mstate.schedule.len() <= mstate.round {
            mstate.schedule.push(ui.options[w]);
        }
        next.set(mstate.next_screen());
    }
}

/// Чушпаны идут к карточкам, за которые проголосовали; у победившей — радуются.
fn walk_voters(time: Res<Time>, ui: Res<VoteUi>, state: Res<State<AppState>>, mut q: Query<(&mut Voter, &mut Transform, &mut Critter)>) {
    let dt = time.delta_secs();
    let layout = match state.get() {
        AppState::Shop => SHOP_CARDS,
        AppState::View => VIEW_CARDS,
        _ => VOTE_CARDS,
    };
    let opts = ui.options.len();
    let won = |k: usize| ui.winner == Some(k) && ui.since >= ui.win_at;
    for (mut v, mut tf, mut c) in &mut q {
        let vote = ui.votes.get(v.i).copied().flatten();
        let target = match vote {
            Some(k) => card_spot(k, opts, ui.order.iter().filter(|&&j| ui.votes[j] == Some(k)).position(|&j| j == v.i).unwrap_or(0), layout),
            None => v.home,
        };
        let d = target - v.pos;
        if d.length() > 0.5 {
            v.pos += d.clamp_length_max(VOTER_SPEED * dt);
            if d.x.abs() > 0.5 {
                c.facing_left = d.x < 0.0;
            }
            c.anim = Anim::Run;
        } else {
            v.pos = target;
            c.anim = if vote.is_some_and(won) { Anim::Win } else { Anim::Idle };
        }
        tf.translation.x = v.pos.x;
        tf.translation.y = v.pos.y;
    }
}

/// Вид карточек, как `.vote` кита: выбранная выпрямляется, приподнимается и золотится;
/// при ничьей выбывшие гаснут, рамка бежит по лидерам; на победителе печать.
#[allow(clippy::too_many_arguments)]
fn paint_cards(
    ui: Res<VoteUi>,
    sel: Res<Sel>,
    roster: Res<Roster>,
    state: Res<State<AppState>>,
    mut cards: Query<(&Card, &mut UiTransform, &mut ZIndex)>,
    mut texts: Query<(&CardText, &mut TextColor)>,
    mut wins: Query<(&CardWin, &mut Node), Without<CardKey>>,
    mut hints: Query<(&CardKey, &mut Node)>,
    mut posters: Query<(&CardPoster, &mut ImageNode)>,
    mut paper: Query<(&CardPaper, &mut ImageNode), Without<CardPoster>>,
) {
    let shop = *state.get() == AppState::Shop;
    let row0 = if shop { SHOP_GAMES } else { 0 };
    // в ларьке голос можно перекинуть: курсор по афишам виден и после голоса
    let picking = ui.winner.is_none() && (shop || !ui.sent) && roster.me().is_some();
    let mine = roster.me().and_then(|i| ui.votes.get(i).copied().flatten());
    let chosen = picking.then(|| sel.0.checked_sub(row0)).flatten().or(mine);
    let hot = ui.spin.iter().rev().find(|s| s.1 <= ui.since).map(|s| s.0);
    // (поднята, выбыла, печать)
    let look = |k: usize| -> (bool, bool, bool) {
        match ui.winner {
            None => (chosen == Some(k), false, false),
            Some(w) if ui.since >= ui.win_at => (k == w, k != w, k == w),
            Some(_) if !ui.tied.contains(&k) => (false, true, false),
            // вид без рулетки: подняты обе
            Some(_) => (hot == Some(k) || ui.spin.is_empty(), false, false),
        }
    };
    for (c, mut tf, mut z) in &mut cards {
        let up = look(c.0).0;
        let want = UiTransform { translation: Val2::px(0.0, if up { -12.0 } else { 0.0 }), rotation: if up { Rot2::IDENTITY } else { card_tilt(c.0) }, ..default() };
        tf.set_if_neq(want);
        z.set_if_neq(ZIndex(up as i32));
    }
    for (card, mut img) in &mut paper {
        let (up, out, _) = look(card.0);
        let color = if up { T_GOLD } else if out { HUD_DIM } else { PAPER };
        if img.color != color {
            img.color = color;
        }
    }
    for (t, mut col) in &mut texts {
        col.set_if_neq(TextColor(if look(t.0).1 { INK_SOFT } else { INK }));
    }
    // в ларьке клавиши подписаны под полкой
    for (h, mut n) in &mut hints {
        let d = if picking && !shop && (h.0 == usize::MAX || chosen == Some(h.0)) { Display::Flex } else { Display::None };
        if n.display != d {
            n.display = d;
        }
    }
    for (w, mut n) in &mut wins {
        let d = if look(w.0).2 { Display::Flex } else { Display::None };
        if n.display != d {
            n.display = d;
        }
    }
    for (c, mut img) in &mut posters {
        let a = if look(c.0).1 { 0.35 } else { 1.0 };
        if img.color.alpha() != a {
            img.color = Color::WHITE.with_alpha(a);
        }
    }
}

// ================================================================= карточка перед раундом

fn apply_round_pranks(mstate: &mut MatchState, pending: &mut PendingPranks, effects: &mut Effects, roster: &Roster, rng: &mut GameRng, limit: f32) {
    if mstate.sub == 0 {
        mstate.pranks = std::mem::take(&mut pending.0);
        mstate.bets = mstate.pranks.iter().filter(|x| x.1 == ShopItem::Bet).map(|x| x.0).collect();
    } else {
        mstate.pranks.clear();
        mstate.teams.clear();
    }
    let g = mstate.current();
    *effects = Effects::new(roster.len());
    use crate::effects::Control;
    let shooter = (g == Game::Balkon).then(|| crate::minigames::balkon::on_duty(roster, mstate));
    let hops = !g.any_button() && !g.info().controls.iter().any(|c| matches!(c.0, Ctl::Jump | Ctl::Handbrake));
    for i in roster.ids() {
        effects.of_mut(i).unwrap().hops = hops && shooter != Some(i);
        effects.of_mut(i).unwrap().control = match g {
            Game::Balkon if shooter == Some(i) => Control::Shooter,
            Game::Kanat => Control::Pull,
            Game::Paintball => Control::Paintball,
            Game::Stometrovka => Control::Stride,
            Game::Domofon => Control::Arrows,
            Game::Melki => Control::Turn,
            Game::Zhiguli | Game::Rally => Control::Drive,
            Game::Surf | Game::Glide => Control::Flight,
            _ => Control::Walk,
        };
    }
    shop::activate(&mstate.pranks, effects, rng, limit);
}

#[allow(clippy::too_many_arguments)]
fn enter_intro(
    mut commands: Commands,
    art: Res<Art>,
    (cfg, settings): (Res<Config>, Res<Settings>),
    mut mstate: ResMut<MatchState>,
    roster: Res<Roster>,
    mut clock: ResMut<RoundClock>,
    mut game: ResMut<NextState<Game>>,
    mut effects: ResMut<Effects>,
    mut pending: ResMut<PendingPranks>,
    mut rng: ResMut<GameRng>,
    mut hud: ResMut<HudLine>,
    mut ready: ResMut<Ready>,
) {
    ready.reset(roster.len());
    let g = mstate.current();
    let mut info = g.info();
    if mstate.single_race() {
        // один заезд вместо серии: времени — на все её раунды
        info.limit *= mstate.repeats.max(1) as f32;
    }
    info.limit = cfg.limit.unwrap_or(info.limit);
    let n = roster.len();
    game.set(g);
    hud.0.clear();
    *clock = RoundClock { elapsed: 0.0, limit: info.limit, round: mstate.round, total_rounds: mstate.total, is_final: mstate.is_final(), more: mstate.sub + 1 < mstate.rounds() };
    if mstate.sub == 0 {
        // новое испытание: очки серии с нуля
        mstate.points = vec![0; n];
        mstate.sub_places.clear();
    }
    apply_round_pranks(&mut mstate, &mut pending, &mut effects, &roster, &mut rng, info.limit);
    crate::minigames::balkon::view::repaint(&rng);
    let scope = DespawnOnExit(AppState::Intro);
    if mstate.trip() && (!cfg.autoplay || std::env::var_os("CHUSHPANY_FILM").is_some()) {
        // «Не глуши»: вместо карточки с правилами — заставка (`neglushi_film_view.rs`); в углу — кто уже насмотрелся
        let corner = Node { position_type: PositionType::Absolute, right: Val::Px(26.), bottom: Val::Px(18.), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, row_gap: Val::Px(8.), ..default() };
        commands.spawn((corner, scope.clone(), GlobalZIndex(5))).with_children(|p| {
            ready_strip(p, &art, &roster);
            p.spawn(hbox(6.)).with_children(|p| {
                p.spawn(cue(Press::Ok));
                p.spawn(ico(Icon::Next, 26., CHALK));
            });
        });
        commands.spawn((StateTimer(film_left()), IntroReady(false), scope));
        return;
    }
    let first = mstate.sub == 0 && info.limit.is_finite();
    const SCORE_W: f32 = 120.0;
    const SCORE_GAP: f32 = 12.0;
    let width = if mstate.sub > 0 {
        // До шести чушпанов в ряд, дальше делим на две равные по ширине строки.
        let cols = if n <= 6 { n } else { n.div_ceil(2) };
        (64.0 + cols as f32 * (SCORE_W + SCORE_GAP)).max(520.0)
    } else if !first {
        520.0
    } else if mstate.log.len() >= 4 {
        920.0 // две записи в ряд даже с длинными никами
    } else {
        640.0
    };
    commands.spawn((root_center(), scope.clone(), GlobalZIndex(5), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)))).with_children(|p| {
        p.spawn(panel(width)).with_children(|p| {
            p.spawn(Node { justify_content: JustifyContent::Center, ..hbox(8.0) }).with_children(|p| {
                trial_stamps(p, &mstate, true);
                p.spawn(ico(mode_icon(info.mode), 22.0, mode_color(info.mode)));
            });
            p.spawn(title(info.title, 48.0));
            if first {
                // Цель — и есть инструкция: клавиши общие для всех игр. Подписана только та, что есть лишь здесь.
                p.spawn(text_center(info.rules, 24.0, CHALK));
                let own = mstate.keys(&roster).filter(|(c, _)| matches!(c, Ctl::Handbrake | Ctl::Mask) && !settings.knows(*c));
                controls_list(p, own);
                // Журнал ларька: своё золотом, что в тебя — красным.
                if !mstate.log.is_empty() {
                    let me = roster.me();
                    p.spawn(Node { justify_content: JustifyContent::Center, flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(6.0), ..hbox(8.0) }).with_children(|p| {
                        for o in &mstate.log {
                            journal_entry(p, &art, &roster, me, o, 30.0, true, ());
                        }
                    });
                }
                p.spawn(gap(4.0));
                primary_button(p, "Готов!", IntroButton);
                timer_bar(p, 240.0);
                ready_strip(p, &art, &roster);
            } else {
                // между раундами только 3·2·1 и счёт серии полосой: чушпаны по местам, над головой «+N»
                p.spawn((title(COUNT_T.to_string(), 96.0), CountNum));
                let mut order: Vec<usize> = (0..if mstate.sub > 0 { n } else { 0 }).collect();
                order.sort_by_key(|&i| -mstate.points[i]);
                let last = mstate.sub_places.last().cloned().unwrap_or_default();
                p.spawn(Node { justify_content: JustifyContent::Center, flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(14.0), ..hbox(SCORE_GAP) }).with_children(|p| {
                    for &i in &order {
                        let got = last.get(i).map(|&pl| n as i32 - 1 - pl as i32).unwrap_or(0).max(0);
                        let pl = &roster.players[i];
                        let card = Node { width: Val::Px(SCORE_W), flex_shrink: 0.0, flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(5.0), ..default() };
                        p.spawn(card).with_children(|p| {
                            p.spawn(text(format!("+{got}"), SMALL, if got > 0 { T_MINT } else { PANEL_DIM }));
                            p.spawn((art.face(pl.character), Node { width: Val::Px(48.0), height: Val::Px(48.0), ..default() }, Outline::new(Val::Px(2.0), Val::ZERO, pl.color)));
                            nick_label(p, SCORE_W, text(nickname(pl), 16.0, CHALK));
                        });
                    }
                });
            }
        });
    });
    // правила — RULES_T, все готовы — сразу отсчёт; между раундами сразу отсчёт
    let (wait, counting) = if cfg.autoplay { (1.0, true) } else if first { (RULES_T, false) } else { (COUNT_T, true) };
    commands.spawn((StateTimer(wait), IntroReady(counting), scope));
}

/// Сколько идёт заставка «Не глуши». Для снимков `CHUSHPANY_FILM=12` начинает её с двенадцатой секунды.
fn film_left() -> f32 {
    crate::minigames::neglushi::LONG - std::env::var("CHUSHPANY_FILM").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.)
}

#[allow(clippy::too_many_arguments)]
fn intro_update(
    (game, mstate, troupe, loader): (Res<State<Game>>, Res<MatchState>, Option<Res<crate::minigames::balkon::view::Troupe>>, Option<Res<crate::art::ArtLoader>>),
    (input, device): (Res<MenuInput>, Res<Device>),
    paused: Res<Paused>,
    net: Res<Net>,
    tick: Res<TickIn>,
    roster: Res<Roster>,
    mut ready: ResMut<Ready>,
    mut out: ResMut<Outbox>,
    mut timer: Query<(&mut StateTimer, &mut IntroReady)>,
    mut btn: Query<&mut Text, (With<IntroButton>, Without<CountNum>)>,
    mut num: Query<&mut Text, (With<CountNum>, Without<IntroButton>)>,
    mut bars: Query<&mut Node, With<TimerBar>>,
    mut next: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<Sfx>,
    mut last_sec: Local<i32>,
) {
    // без сети пауза замораживает карточку; по сети игра идёт дальше
    if paused.0 && !net.online {
        return;
    }
    ready.collect(&tick, &roster);
    let Ok((mut t, mut counting)) = timer.single_mut() else { return };
    let film = mstate.trip();
    let pad = *device == Device::Pad;
    if (if film { input.enter || pad && input.confirm } else { input.confirm }) && !paused.0 {
        ready.send(&mut out);
    }
    // заставку автопрогон смотрит до конца: пропускать некому
    let all = ready.all(&roster) && !(film && ready.count(&roster).1 == 0);
    if !counting.0 && (all || t.0 <= 0.0) {
        counting.0 = true;
        // заставка, досмотренная до конца, уже потемнела сама
        t.0 = if !film { COUNT_T } else if all { crate::minigames::neglushi::FADE } else { 0. };
    }
    let loading = loader.is_some_and(|ld| !ld.idle());
    if !counting.0 {
        // заставка без сети ждёт, пока загрузятся модели
        if film && !net.online && (loading || troupe.is_none_or(|tr| tr.gait.iter().any(|g| g.look.is_none()))) {
            t.0 = film_left();
        }
        set_bar(&mut bars, t.0 / RULES_T);
        *last_sec = 0;
        return;
    }
    // При быстром старте сцена и модели могут ещё грузиться. В сети отсчёт у всех общий.
    if !net.online && matches!(game.get(), Game::Kanat | Game::Vyshibaly | Game::Palych | Game::Shukher | Game::Rally | Game::Neglushi)
        && (troupe.is_none_or(|tr| tr.gait.iter().any(|g| g.look.is_none())) || loading)
    {
        t.0 = t.0.max(1.);
    }
    if film {
        // после заставки — сразу в кабину: ни отсчёта, ни сигнала
        if t.0 <= 0. {
            next.set(AppState::MiniGame);
        }
        return;
    }
    set_bar(&mut bars, 0.0);
    let sec = t.0.ceil() as i32;
    if let Ok(mut b) = btn.single_mut() {
        let s = format!("{}…", sec.max(1));
        if b.0 != s {
            b.0 = s;
        }
    }
    if let Ok(mut b) = num.single_mut() {
        let s = sec.max(1).to_string();
        if b.0 != s {
            b.0 = s;
        }
    }
    if sec != *last_sec && (1..=3).contains(&sec) {
        sfx.write(Sfx::Beep);
    }
    *last_sec = sec;
    if t.0 <= 0.0 {
        // На сёрфе и на крыльях летим сразу со старта. На холодном запуске дождаться города и моделей.
        // В сети такт старта у всех один и от скорости загрузки экрана не зависит.
        if !net.online && matches!(game.get(), Game::Surf | Game::Glide) && t.0 > -10. && loading {
            return;
        }
        sfx.write(Sfx::Go);
        next.set(AppState::MiniGame);
    }
}

/// Купленные подлянки иконками над головами: над целью кожура или ведро, над покупателем «Бодрячок».
/// В ларьке — купленные сейчас, на карточке правил — действующие в этом испытании.
#[derive(Component, Clone)]
struct PrankIcon;
/// Над этим чушпаном иконки уже повешены.
#[derive(Component, Clone)]
struct PrankDone;

#[allow(clippy::too_many_arguments)]
fn prank_icons(
    mut commands: Commands,
    art: Res<Art>,
    state: Res<State<AppState>>,
    pending: Res<PendingPranks>,
    vote: Res<VoteUi>,
    mstate: Res<MatchState>,
    critters: Query<(Entity, &Critter, Has<PrankDone>), Without<Disguised>>,
    icons: Query<Entity, With<PrankIcon>>,
    mut last: Local<Vec<(usize, ShopItem, usize)>>,
) {
    let shop = *state.get() == AppState::Shop;
    let want = if shop { &pending.0 } else { &mstate.pranks };
    let changed = *last != *want;
    if changed {
        for e in &icons {
            commands.entity(e).despawn();
        }
        *last = want.clone();
    }
    for (e, c, done) in &critters {
        if (done && !changed) || c.player == usize::MAX {
            continue;
        }
        commands.entity(e).insert(PrankDone);
        let mine: Vec<_> = want.iter().filter_map(|&(buyer, item, target)| {
            let visible = match item {
                ShopItem::Police if shop && vote.winner.is_none() => buyer == c.player,
                ShopItem::Police => target == c.player,
                _ if item.targeted() => target == c.player,
                _ => buyer == c.player,
            };
            visible.then_some(item)
        }).collect();
        for (k, it) in mine.iter().enumerate() {
            let badge = Sprite {
                image: art.badges.clone(),
                texture_atlas: Some(TextureAtlas { layout: art.badges_grid.clone(), index: *it as usize }),
                custom_size: Some(Vec2::splat(12.0)),
                ..default()
            };
            let x = (k as f32 - (mine.len() as f32 - 1.0) / 2.0) * 13.0;
            let tf = Transform::from_xyz(x, 30.0, 0.5);
            if shop {
                commands.entity(e).with_child((PrankIcon, badge, tf, DespawnOnExit(AppState::Shop)));
            } else {
                commands.entity(e).with_child((PrankIcon, badge, tf, DespawnOnExit(AppState::Intro)));
            }
        }
    }
}

// ================================================================= идёт раунд: подлянки на виду

/// Клавиша на экране: у значка умения, у ствола, в подвале. Освоил движение — пропала насовсем (`Settings::learn`);
/// под гипнозом возвращается красной и показывает кнопку, которая теперь за неё.
#[derive(Component, Clone)]
pub(crate) struct HudKey(pub Ctl);
/// Для движений без значка — одна клавиша со словом над своим чушпаном: первая неосвоенная. Третье — сколько уже висела.
#[derive(Component, Clone)]
struct HudFloat(Vec<(Ctl, &'static str, f32)>);

/// Не нажал за столько секунд — значит, пока не нужно: до конца раунда не напоминаем.
const HUD_NAG: f32 = 6.0;

/// Что нажимать вместо `c` под гипнозом: лапа и прыжок меняются местами. Второе — поменялось ли.
fn pranked(c: Ctl, swap: bool) -> (Ctl, bool) {
    match c {
        Ctl::Paw if swap => (Ctl::Jump, true),
        Ctl::Jump | Ctl::Handbrake if swap => (Ctl::Paw, true),
        c => (c, false),
    }
}

/// Считает нажатия, пока игрок управляет чушпаном. Держал секунду — ещё одно.
#[allow(clippy::too_many_arguments)]
fn learn_keys(
    time: Res<Time<Real>>,
    (keys, mouse, pads): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>, Query<&Gamepad>),
    (state, game): (Res<State<AppState>>, Res<State<Game>>),
    (sim, net): (Option<Res<crate::lobby::LobbySim>>, Res<Net>),
    modals: Query<(), With<Modal>>,
    mut settings: ResMut<Settings>,
    mut held: Local<[Option<f32>; Ctl::SKILLS.len()]>,
) {
    let lobby = *state.get() == AppState::Lobby;
    if !modals.is_empty() || !lobby && *state.get() != AppState::MiniGame {
        *held = default();
        return;
    }
    let driving = if lobby { sim.is_some_and(|s| s.driving(net.slot)) } else { matches!(game.get(), Game::Zhiguli | Game::Rally) };
    for (c, held) in Ctl::SKILLS.into_iter().zip(held.iter_mut()) {
        let here = match c {
            Ctl::Jump => !driving,
            Ctl::Handbrake => driving,
            Ctl::Take => lobby,
            Ctl::Mask => !lobby && *game.get() == Game::Shukher,
            _ => true,
        };
        let press = |c: Ctl| [true, false].iter().any(|&edge| settings.pressed(c, &keys, &mouse, &pads, edge));
        let down = here && (press(c) || c == Ctl::Swap && [Ctl::Main, Ctl::Side, Ctl::Knife].into_iter().any(press));
        let was = std::mem::replace(held, None);
        if !down {
            continue;
        }
        let t = was.map_or(1., |t| t + time.delta_secs());
        *held = Some(t.fract());
        if t >= 1. && !settings.knows(c) {
            settings.learn(c);
        }
    }
}

fn hud_keys(
    settings: Res<Settings>,
    (roster, effects): (Res<Roster>, Res<Effects>),
    mut keys: Query<(&HudKey, &mut Node, &Children), Without<HudFloat>>,
    mut cues: Query<&mut Cue>,
) {
    let swap = roster.me().is_some_and(|i| effects.has(i, Effect::Swap));
    for (HudKey(c), mut node, kids) in &mut keys {
        let (press, odd) = pranked(*c, swap);
        let show = if odd || !settings.knows(*c) { Display::Flex } else { Display::None };
        if node.display != show {
            node.display = show;
        }
        for &kid in kids {
            if let Ok(mut q) = cues.get_mut(kid) {
                q.set_if_neq(Cue { press: Press::Do(press), odd, ..*q });
            }
        }
    }
}

/// Клавиша над головой: висит у своего чушпана, а из глаз — под серединой экрана.
#[allow(clippy::too_many_arguments)]
fn hud_float(
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    (roster, effects, scale, game, walk): (Res<Roster>, Res<Effects>, Res<UiScale>, Res<State<Game>>, Option<Res<crate::minigames::shukher::Walk>>),
    keys: Query<&HudKey>,
    critters: Query<(Entity, &Critter)>,
    whole: TransformHelper,
    cams: Query<(&Camera, &Transform, &Projection), With<Camera2d>>,
    mut floats: Query<(&mut HudFloat, &mut Node, &Children)>,
    mut cues: Query<&mut Cue>,
    mut words: Query<&mut Text>,
) {
    let Some(me) = roster.me() else { return };
    let swap = effects.has(me, Effect::Swap);
    let mine = critters.iter().find(|c| c.1.player == me);
    // «По крышам» двигает чушпанов вместе с родителем
    let spot = mine.and_then(|m| whole.compute_global_transform(m.0).ok()).map(|tf| tf.translation());
    for (mut float, mut node, kids) in &mut floats {
        let free = |c: Ctl| !keys.iter().any(|k| k.0 == c) && walk.as_ref().is_none_or(|w| w.uses(c));
        let now = float.0.iter_mut().find(|(c, _, t)| free(*c) && (pranked(*c, swap).1 || !settings.knows(*c) && *t < HUD_NAG));
        let now = now.filter(|_| mine.is_none_or(|m| m.1.anim != Anim::Hidden));
        let Some(&mut (c, word, ref mut t)) = now else {
            node.display = Display::None;
            continue;
        };
        // «оставить копию / ударить»: своё слово у каждой роли
        let word = if walk.as_ref().is_some_and(|w| w.hunts()) { word.rsplit(" / ").next() } else { word.split(" / ").next() }.unwrap_or(word);
        let (press, odd) = pranked(c, swap);
        // «жми часто» — клавиша сама и стучит
        let down = *game.get() == Game::Kanat && (time.elapsed_secs() * 5.).fract() < 0.5;
        if !odd {
            *t += time.delta_secs();
        }
        // у «Петарды» там кнопка бомбы
        let low = if *game.get() == Game::Petarda { 92. } else { 74. };
        let at = spot.zip(cams.single().ok()).and_then(|(feet, (cam, eye, lens))| {
            let deep = matches!(lens, Projection::Perspective(_));
            let head = feet + if deep { Vec3::Z * 34. } else { Vec3::Y * 34. };
            let near = deep && eye.translation.distance(head) < 22.;
            cam.world_to_viewport(&GlobalTransform::from(*eye), head).ok().filter(|_| !near)
        });
        let (left, top) = at.map_or((Val::Percent(50.), Val::Percent(low)), |p| (Val::Px(p.x / scale.0), Val::Px(p.y / scale.0)));
        (node.left, node.top, node.display) = (left, top, Display::Flex);
        for &kid in kids {
            if let Ok(mut q) = cues.get_mut(kid) {
                q.set_if_neq(Cue { press: Press::Do(press), odd, down, ..*q });
            } else if let Ok(mut text) = words.get_mut(kid)
                && text.0 != word
            {
                text.0 = word.to_string();
            }
        }
    }
}

// ================================================================= идёт раунд: HUD

/// HUD: голые надписи по углам, без плашек. Сверху — что за игра, время с полоской, счёт мини-игры;
/// слева снизу — клавиши этой мини-игры.
fn enter_minigame(mut commands: Commands, roster: Res<Roster>, mstate: Res<MatchState>) {
    let scope = DespawnOnExit(AppState::MiniGame);
    let info = mstate.current().info();
    let abs = |left: Option<f32>, right: Option<f32>, top: Option<f32>, bottom: Option<f32>| Node {
        position_type: PositionType::Absolute,
        left: left.map(Val::Px).unwrap_or(Val::Auto),
        right: right.map(Val::Px).unwrap_or(Val::Auto),
        top: top.map(Val::Px).unwrap_or(Val::Auto),
        bottom: bottom.map(Val::Px).unwrap_or(Val::Auto),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(4.0),
        ..default()
    };
    let mut sub = String::new();
    if mstate.rounds() > 1 {
        sub.push_str(&format!("раунд {}/{} · ", mstate.sub + 1, mstate.rounds()));
    }
    if !mstate.trip() {
        sub.push_str(&format!("испытание {}/{}", mstate.round + 1, mstate.total));
    }
    // слева сверху: название и где мы
    commands.spawn((abs(Some(16.0), None, Some(10.0), None), scope.clone())).with_children(|p| {
        p.spawn(hud_title(info.title, 34.0, HUD_TEXT));
        p.spawn(hbox(8.0)).with_children(|p| {
            p.spawn(hud_title(sub, SMALL, HUD_ACCENT));
            if mstate.is_final() {
                p.spawn(hud_title("×2", SMALL, HUD_BAD));
            }
        });
    });
    // по центру: время и полоска
    // в «Не глуши» торопит буря, а не часы
    if !matches!(mstate.current(), Game::Domofon | Game::Neglushi) {
        commands
            .spawn((Node { width: Val::Percent(100.0), align_items: AlignItems::Center, ..abs(Some(0.0), None, Some(6.0), None) }, scope.clone()))
            .with_children(|p| {
                p.spawn((hud_title("", 44.0, HUD_TEXT), HudTimer));
                p.spawn((Node { width: Val::Px(150.0), height: Val::Px(7.0), ..default() }, BackgroundColor(T_INK.with_alpha(0.7))))
                    .with_child((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(HUD_ACCENT), HudBar));
            });
    }
    // справа сверху: счёт мини-игры
    commands
        .spawn((abs(None, Some(16.0), Some(14.0), None), scope.clone()))
        .with_child((hud_text("", SMALL, HUD_TEXT), TextLayout::justify(Justify::Right), HudRight));
    if mstate.trip() {
        // «Не глуши» показывает кнопку там, где она нужна
        return;
    }
    // Клавиш внизу нет: они у значков умений, у стволов, а без значка — над чушпаном, пока не освоил.
    // У «Петарды» на бомбе уже есть своя большая кнопка.
    let own = mstate.current() == Game::Petarda && crate::minigames::petarda3d::on();
    let float = mstate.keys(&roster).filter(|(c, _)| !matches!(c, Ctl::View | Ctl::Reset | Ctl::Swap) && !(own && *c == Ctl::Paw));
    let float = HudFloat(float.map(|(c, what)| (c, what, 0.)).collect());
    let node = Node { position_type: PositionType::Absolute, display: Display::None, ..hbox(8.0) };
    let up = UiTransform::from_translation(Val2::percent(-50., -100.));
    commands.spawn((node, up, float, ZIndex(-1), scope)).with_children(|p| {
        p.spawn(cue(Press::Do(Ctl::Paw)));
        p.spawn(hud_text("", 15.0, HUD_TEXT));
    });
}

fn exit_minigame(mut paused: ResMut<Paused>, mut time: ResMut<Time<Virtual>>, mut commands: Commands, q: Query<Entity, With<PauseRoot>>) {
    if paused.0 {
        paused.0 = false;
        time.unpause();
    }
    for e in &q {
        commands.entity(e).despawn();
    }
}

fn minigame_clock(time: Res<Time>, mut clock: ResMut<RoundClock>) {
    clock.elapsed += time.delta_secs();
}

fn hud_update(
    clock: Res<RoundClock>,
    hud: Res<HudLine>,
    mut timer: Query<(&mut Text, &mut TextColor), (With<HudTimer>, Without<HudRight>)>,
    mut right: Query<&mut Text, (With<HudRight>, Without<HudTimer>)>,
    mut bar: Query<(&mut Node, &mut BackgroundColor), With<HudBar>>,
) {
    let left = clock.left().ceil() as i32;
    let hurry = left <= 5;
    // текст меняем, только когда сменилась секунда: иначе раскладка шрифта каждый кадр
    if let Ok((mut t, mut c)) = timer.single_mut() {
        // на полигоне часов нет
        let s = if clock.limit.is_finite() { format!("{}:{:02}", left / 60, left % 60) } else { String::new() };
        if t.0 != s {
            t.0 = s;
        }
        c.set_if_neq(TextColor(if hurry { HUD_BAD } else { HUD_TEXT }));
    }
    if let Ok((mut n, mut bg)) = bar.single_mut() {
        n.width = Val::Percent(if clock.limit.is_finite() { 100.0 * clock.left() / clock.limit.max(0.001) } else { 0.0 });
        bg.set_if_neq(BackgroundColor(if hurry { HUD_BAD } else { HUD_ACCENT }));
    }
    if let Ok(mut t) = right.single_mut() {
        if t.0 != hud.0 {
            t.0 = hud.0.clone();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn round_over(
    mut reader: MessageReader<RoundOver>,
    clock: Res<RoundClock>,
    mut roster: ResMut<Roster>,
    mut mstate: ResMut<MatchState>,
    mut rng: ResMut<GameRng>,
    mut next: ResMut<NextState<AppState>>,
    mut game: ResMut<NextState<Game>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let n = roster.len();
    let mut result: Option<RoundOver> = reader.read().last().cloned();
    let mut forced = false;
    if result.is_none() && clock.elapsed > clock.limit + 15.0 {
        if !crate::net::shadow::active() {
            warn!("Мини-игра {:?} не закончилась вовремя, места случайные", mstate.current());
        }
        let mut order: Vec<usize> = (0..n).collect();
        rng.shuffle(&mut order);
        result = Some(RoundOver::from_order(&order, n));
        forced = true;
    }
    let Some(mut r) = result else { return };
    if r.places.len() != n {
        if !crate::net::shadow::active() {
            warn!("RoundOver: мест {} вместо {}", r.places.len(), n);
        }
        r.places.resize(n, (n.saturating_sub(1)) as u32);
    }
    mstate.points.resize(n, 0);
    // очки раунда: n−1−место («спортивные» места, ничьи делят место)
    for i in 0..n {
        mstate.points[i] += (n as i32 - 1 - r.places[i] as i32).max(0);
    }
    mstate.sub_places.push(r.places.clone());
    if !crate::net::shadow::active() {
        info!("Раунд {} ({:?}) раунд серии {}/{} за {:.0} из {:.0} с места {:?}", mstate.round + 1, mstate.current(), mstate.sub + 1, mstate.rounds(), clock.elapsed, clock.limit, r.places);
    }
    game.set(Game::None);
    if mstate.sub + 1 < mstate.rounds() {
        // следующий раунд серии: та же мини-игра заново
        mstate.sub += 1;
        sfx.write(Sfx::Whoosh);
        next.set(AppState::Intro);
        return;
    }
    mstate.sub = 0;
    if mstate.trip() {
        // дело общее: ни мест, ни крышечек. Место 0 — доехал, 1 — остался на дороге
        let losers = (0..n).filter(|&i| r.places[i] > 0).collect();
        mstate.last = Some(RoundSummary { game: Some(mstate.current()), places: r.places, gained: vec![0; n], losers, note: r.note, forced });
        next.set(AppState::Results);
        return;
    }
    // итог серии: место по сумме очков
    let places: Vec<u32> = (0..n).map(|i| mstate.points.iter().filter(|&&x| x > mstate.points[i]).count() as u32).collect();
    let worst = *places.iter().max().unwrap_or(&0);
    let all_tied = places.iter().all(|&p| p == worst);
    let mult = if mstate.is_final() { 2 } else { 1 };
    let mut gained = vec![0i32; n];
    let mut losers = vec![];
    for i in 0..n {
        let place = places[i];
        let base = if all_tied { 1 } else if place == worst { 0 } else { (n as i32 - 1 - place as i32).max(1) };
        gained[i] = base * mult + if place == 0 && !all_tied && mstate.bets.contains(&i) { 6 } else { 0 };
        if place == worst && !all_tied {
            losers.push(i);
        }
    }
    for i in 0..n {
        roster.players[i].caps = (roster.players[i].caps + gained[i]).max(0);
    }
    for &l in &losers {
        roster.players[l].mess += 1;
    }
    if !crate::net::shadow::active() {
        info!("Испытание {} ({:?}) места {:?} крышечки {:?}", mstate.round + 1, mstate.current(), places, gained);
    }
    mstate.last = Some(RoundSummary { game: Some(mstate.current()), places, gained, losers, note: r.note.clone(), forced });
    sfx.write(Sfx::Fail);
    next.set(AppState::Results);
}

#[derive(Component, Clone)]
struct CopyStatus;

#[derive(Default)]
struct InviteCopy {
    pending: bool,
    until: f32,
}

/// Пауза. Без сети время стоит; по сети паузы нет — это просто меню поверх игры.
#[allow(clippy::too_many_arguments)]
fn pause_update(
    (settings, mut confirming): (Res<Settings>, Local<bool>),
    (mut copy_status, mut copying): (Query<&mut Ico, With<CopyStatus>>, Local<InviteCopy>),
    mut commands: Commands,
    cfg: Res<Config>,
    input: Res<MenuInput>,
    mut sui: ResMut<SettingsUi>,
    (board, wardrobe): (Res<BoardUi>, Res<WardrobeUi>),
    (mstate, roster): (Res<MatchState>, Res<Roster>),
    state: Res<State<AppState>>,
    mut net: ResMut<Net>,
    mut sel: ResMut<Sel>,
    mut paused: ResMut<Paused>,
    mut time: ResMut<Time<Virtual>>,
    roots: Query<Entity, With<PauseRoot>>,
    (mut next, mut game): (ResMut<NextState<AppState>>, ResMut<NextState<Game>>),
    mut sfx: MessageWriter<Sfx>,
) {
    if cfg.autoplay || sui.open || board.open || wardrobe.open {
        return;
    }
    let invite = net.online && *state.get() == AppState::Lobby && crate::net::proto::valid_code(&net.code);
    let exit = 2;
    let count = if invite { 4 } else { 3 };
    if copying.pending && let Some(ok) = crate::net::ws::copied() {
        copying.pending = false;
        copying.until = if ok { time.elapsed_secs() + 2. } else { 0. };
    }
    for mut icon in &mut copy_status {
        icon.set_if_neq(if time.elapsed_secs() < copying.until { Ico(Icon::Check, Color::WHITE) } else { Ico(Icon::Copy, T_INK) });
    }
    let online = net.online;
    let toggle = input.pause;
    if !paused.0 {
        if toggle {
            *confirming = false;
            *copying = default();
            paused.0 = true;
            sel.0 = 0;
            if !online {
                time.pause();
            }
            sfx.write(Sfx::Click);
            let lobby = *state.get() == AppState::Lobby;
            let vote = *state.get() == AppState::Vote;
            let info = mstate.current().info();
            commands.spawn((root_center(), PauseRoot, Modal(20), GlobalZIndex(20), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)))).with_children(|p| {
                if invite {
                    p.spawn(crate::lobby::invite_corner()).with_children(|p| {
                        crate::lobby::invite_badge(p, &net.code, Hot(3, Act::Ok), CopyStatus);
                    });
                }
                p.spawn(panel(if lobby { 520. } else { 720. })).with_children(|p| {
                    p.spawn(title(if online { "Меню" } else { "Пауза" }, 48.0));
                    if vote {
                        p.spawn(text_center("Голосование", 32.0, CHALK));
                        p.spawn(text_center("Выбираем, во что играть в следующем испытании.", SMALL, PANEL_DIM));
                    } else if !lobby {
                        p.spawn(text_center(info.title, 32.0, CHALK));
                        p.spawn(text_center(info.rules, SMALL, PANEL_DIM));
                        controls_list(p, mstate.keys(&roster));
                    }
                    p.spawn(rule());
                    row_button(p, 0, "Продолжить", 32.0);
                    let size = if lobby { 20. } else { 16. };
                    row_button(p, 1, "Настройки", size);
                    row_button(p, exit, if online { "Выйти из подвала" } else { "Выйти в меню" }, size);
                });
            });
        }
        return;
    }
    if input.up {
        sel.0 = (sel.0 + count - 1) % count;
        sfx.write(Sfx::Click);
    }
    if input.down {
        sel.0 = (sel.0 + 1) % count;
        sfx.write(Sfx::Click);
    }
    if *confirming && sel.0 != 0 && sel.0 != exit {
        sel.0 = if input.down { exit } else { 0 };
    }
    if !*confirming && invite && sel.0 == 3 && input.confirm {
        let link = crate::net::ws::invite_link(&net.code, &crate::net::server_url(&cfg)).unwrap_or_else(|| net.code.clone());
        copying.pending = crate::net::ws::copy(&link);
        copying.until = 0.;
        sfx.write(if copying.pending { Sfx::Click } else { Sfx::Fail });
        return;
    }
    if input.confirm && sel.0 == 1 {
        open_settings(&mut commands, &mut sui, &mut sel);
        return;
    }
    let quit = input.quit || (input.confirm && sel.0 == exit);
    if quit && settings.on(Opt::Confirm) && !*confirming {
        *confirming = true;
        sel.0 = exit;
        commands.spawn((root_center(), PauseRoot, GlobalZIndex(25), Modal(25), BackgroundColor(Color::srgba(0., 0., 0., 0.78)))).with_children(|p| {
            p.spawn(panel(490.)).with_children(|p| {
                p.spawn(title("Выйти из матча?", 28.));
                row_button(p, exit, "Выйти", 20.);
                row_button(p, 0, "Продолжить игру", 20.);
            });
        });
        return;
    }
    let resume = toggle || (input.confirm && sel.0 == 0) || (*confirming && input.back);
    if quit || resume {
        paused.0 = false;
        time.unpause();
        for e in &roots {
            commands.entity(e).despawn();
        }
    }
    if quit {
        if online {
            net.leave();
        } else {
            game.set(Game::None);
            next.set(AppState::Menu);
        }
    }
}

// ================================================================= итоги испытания и беда

/// Место на пьедестале по `standings`: равные крышечки — одно место, следующее идёт подряд (1, 2, 2, 3).
fn podium_ranks(roster: &Roster, order: &[usize]) -> Vec<usize> {
    let caps = |k: usize| roster.players[order[k]].caps;
    let mut rank = vec![0; order.len()];
    for k in 1..order.len() {
        rank[k] = rank[k - 1] + (caps(k) != caps(k - 1)) as usize;
    }
    rank
}

fn standings(roster: &Roster) -> Vec<usize> {
    let mut v: Vec<usize> = roster.ids().collect();
    v.sort_by_key(|&i| -roster.players[i].caps);
    v
}

fn enter_results(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mstate: Res<MatchState>, cfg: Res<Config>, mut ready: ResMut<Ready>) {
    ready.reset(roster.len());
    let scope = DespawnOnExit(AppState::Results);
    let Some(sum) = mstate.last.clone() else { return };
    // итоги — на фоне только что сыгранной игры
    scenery::backdrop(&mut commands, game_map(sum.game.unwrap_or(Game::None)), scope.clone());
    let n = roster.len();
    // чушпаны в ряд по местам, ниже таблицы
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| sum.places[i]);
    let waited = waited(&roster);
    for (k, &i) in order.iter().enumerate() {
        let x = -140.0 + 280.0 * (k as f32 + 0.5) / n as f32;
        let loser = sum.losers.contains(&i);
        let y = if loser { -76.0 } else { -64.0 };
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, y));
        commands.entity(e).insert(scope.clone());
        let anim = if loser { Anim::Fail } else if sum.places[i] == 0 { Anim::Win } else { Anim::Idle };
        commands.entity(e).entry::<Critter>().and_modify(move |mut c| c.anim = anim);
    }
    if mstate.trip() {
        trip_over(&mut commands, &art, &roster, &mstate, &sum, scope.clone());
        commands.spawn((StateTimer(if cfg.autoplay { 0.8 } else { RESULTS_T }), scope));
        return;
    }
    let info = sum.game.unwrap_or(Game::None).info();
    let series = mstate.sub_places.len() > 1;
    commands
        .spawn((
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::top(Val::Px(18.0)), ..default() },
            scope.clone(),
        ))
        .with_children(|p| {
            p.spawn(panel(760.0)).with_children(|p| {
                p.spawn(Node { justify_content: JustifyContent::Center, ..hbox(12.0) }).with_children(|p| {
                    p.spawn(title(format!("Итоги · {}", info.title), 32.0));
                    if mstate.is_final() {
                        stamp(p, "×2", T_RED);
                    }
                });
                if let Some(note) = &sum.note {
                    p.spawn(text_center(note.clone(), SMALL, PAPER));
                }
                if series {
                    p.spawn(text_center("места по раундам · очки серии · крышечки", SMALL, PANEL_DIM));
                }
                for &i in &order {
                    let pl = &roster.players[i];
                    let (g, caps) = (sum.gained[i], pl.caps);
                    let by_round: Vec<String> = mstate.sub_places.iter().map(|pl| (pl[i] + 1).to_string()).collect();
                    let pts = mstate.points.get(i).copied().unwrap_or(0);
                    player_row(p, &art, roster.len(), pl, sum.places[i] as usize, waited.contains(&i).then_some(i), |p| {
                        if series {
                            p.spawn(text(by_round.join(" · "), SMALL, PANEL_DIM));
                            p.spawn((text(pts.to_string(), SMALL, CHALK), TextLayout::justify(Justify::Right), Node { width: Val::Px(32.0), ..default() }));
                        }
                        p.spawn((text(format!("+{g}"), SMALL, if g > 0 { T_MINT } else { PANEL_DIM }), TextLayout::justify(Justify::Right), Node { width: Val::Px(40.0), ..default() }));
                        caps_label(p, caps);
                    });
                }
                primary_button(p, if mstate.is_final() { "К пьедесталу" } else { "Дальше" }, ());
                timer_bar(p, 240.0);
            });
        });
    commands.spawn((StateTimer(if cfg.autoplay { 0.8 } else { RESULTS_T }), scope));
}

/// Чем кончился заезд «Не глуши»: дорога полоской, докуда по ней доехали — там и мордочки.
fn trip_over(commands: &mut Commands, art: &Art, roster: &Roster, mstate: &MatchState, sum: &RoundSummary, scope: impl Bundle) {
    let won = sum.places.contains(&0);
    let way = mstate.way.clamp(0.0, 1.0);
    let top = Node { width: Val::Percent(100.0), height: Val::Percent(100.0), position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::top(Val::Px(18.0)), ..default() };
    commands.spawn((top, scope)).with_children(|p| {
        p.spawn(panel(760.0)).with_children(|p| {
            p.spawn(title(if won { "Доехали!" } else { "Не доехали" }, 48.0));
            if let Some(note) = &sum.note {
                p.spawn(text_center(note.clone(), SMALL, PAPER));
            }
            const FACE: f32 = 40.0;
            let line = Node { height: Val::Px(FACE + 34.0), margin: UiRect::axes(Val::Px(34.0), Val::Px(6.0)), ..default() };
            p.spawn(line).with_children(|p| {
                let bar = |to: f32| Node { position_type: PositionType::Absolute, left: Val::ZERO, bottom: Val::Px(8.0), width: Val::Percent(to * 100.0), height: Val::Px(8.0), ..default() };
                p.spawn((bar(1.0), BackgroundColor(PANEL_LINE)));
                p.spawn((bar(way), BackgroundColor(if won { T_MINT } else { T_RED })));
                let goal = Node { position_type: PositionType::Absolute, right: Val::Px(-14.0), bottom: Val::Px(-2.0), width: Val::Px(28.0), height: Val::Px(28.0), ..default() };
                p.spawn((Ico(Icon::Star, if won { T_GOLD } else { PANEL_DIM }), goal));
                // у левого края стопка мордочек растёт вправо, у правого — влево: за полоску не вылезает
                let at = Node { position_type: PositionType::Absolute, left: Val::Percent(way * 100.0), top: Val::ZERO, ..hbox(6.0) };
                p.spawn((at, UiTransform::from_translation(Val2::percent(-way * 100.0, 0.0)))).with_children(|p| {
                    for (i, pl) in roster.players.iter().enumerate() {
                        let mut face = art.face(pl.character);
                        let out = sum.places.get(i).is_some_and(|&x| x > 0) && won;
                        face.color = if out { Color::srgb(0.36, 0.36, 0.36) } else { Color::WHITE };
                        p.spawn((face, Node { width: Val::Px(FACE), height: Val::Px(FACE), ..default() }, Outline::new(Val::Px(2.0), Val::ZERO, pl.color)));
                    }
                });
            });
            primary_button(p, "В подвал", ());
            timer_bar(p, 240.0);
            ready_strip(p, art, roster);
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn results_update(
    input: Res<MenuInput>,
    cfg: Res<Config>,
    tick: Res<TickIn>,
    roster: Res<Roster>,
    mut ready: ResMut<Ready>,
    mut out: ResMut<Outbox>,
    timer: Query<&StateTimer>,
    mut bars: Query<&mut Node, With<TimerBar>>,
    mut mstate: ResMut<MatchState>,
    mut next: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    real: Res<Time<Real>>,
) {
    ready.shown += real.delta_secs();
    ready.collect(&tick, &roster);
    if input.confirm && ready.shown > 1.0 {
        ready.send(&mut out);
    }
    let left = timer.iter().map(|t| t.0).next().unwrap_or(0.0);
    set_bar(&mut bars, left / RESULTS_T);
    let done = left <= 0.0 || (!cfg.autoplay && ready.all(&roster));
    if !done {
        return;
    }
    if mstate.trip() {
        // заезд один: сразу обратно в подвал
        mstate.matches_played += 1;
        if cfg.autoplay && cfg.exit_after_match && mstate.matches_played >= cfg.matches {
            exit.write(AppExit::Success);
        } else {
            next.set(AppState::Lobby);
        }
    } else if mstate.is_final() {
        next.set(AppState::Podium);
    } else {
        mstate.round += 1;
        mstate.view = None;
        next.set(AppState::Shop);
    }
}

// ================================================================= ларёк
// Один экран с голосованием: слева товары и фишки соперников, справа три игры.
// Покупка и голос друг от друга не зависят, голос можно перекинуть. Купил — на ларёк опускается
// ставня с чеком. Все проголосовали — ставня ползёт вниз `SHUTTER_T` секунд, пока она идёт, купить ещё можно.
// Закрылся — на ставне по одной всплывают записи: кто, что, кому и чем кончилось.

/// Строки меню: 0..4 — товары, дальше — карточки игр.
const SHOP_GAMES: usize = 4;
/// Ставня в раскладке 1280×720: слева, сверху, ширина, высота. Закрывает полку и фишки, не заголовок.
const SHUTTER: (f32, f32, f32, f32) = (24.0, 102.0, 462.0, 492.0);
const LOG_INSET: f32 = 16.0;
const LOG_GAP: f32 = 6.0;
const SLAT: Color = Color::srgb(0.35, 0.42, 0.43);
const SLAT_SEAM: Color = Color::srgb(0.24, 0.30, 0.31);
const SLAT_EDGE: Color = Color::srgb(0.17, 0.22, 0.23);

#[derive(Resource, Default, Clone)]
struct ShopUi {
    /// Полка у каждого своя.
    shelves: Vec<Vec<ShopItem>>,
    lottery: Vec<i32>,
    target: usize,
    /// Уже купил в этот визит (одна покупка за визит).
    used: Vec<bool>,
    /// Был последним в прошлом испытании: первая подлянка даром.
    free: Vec<bool>,
    /// Что купил этот игрок и кому: это на чеке.
    mine: Option<(usize, usize)>,
    /// Открыто окно покупки этого товара: в нём цель и подтверждение.
    confirm: Option<usize>,
    pending: bool,
    /// Карточка игры, на которой стоит выбор в ряду игр.
    pick: usize,
    /// Когда бот закупается (секунды ларька); None — не покупает или уже купил.
    bot_at: Vec<Option<f32>>,
    /// Своя ставня после покупки: 0 — поднята, 1 — опущена.
    shut: f32,
    /// Записи на ставне: уже выложены и сколько видно.
    log_spawned: bool,
    shown: usize,
}

impl ShopUi {
    fn shelf(&self, buyer: usize) -> &[ShopItem] {
        self.shelves.get(buyer).map_or(&[], Vec::as_slice)
    }

    fn price(&self, buyer: usize, item: ShopItem) -> i32 {
        if item.targeted() && self.free.get(buyer).copied().unwrap_or(false) { 0 } else { item.price() }
    }
}

/// Части экрана ларька, которые меняются: что показать, чем покрасить, что написать.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum ShopBit {
    Caps,
    /// Ценник товара: прячется у взведённого и после покупки.
    Price(usize),
    PriceText(usize),
    /// Красная черта через ценник: не хватает крышек.
    Cross(usize),
    Name(usize),
    Goods(usize),
    Chip(usize),
    ChipCaps(usize),
    /// Звезда лидера по крышкам: у всех поровну — ни у кого.
    Star(usize),
    Hint,
    Shutter,
    Edge,
    Check,
    CheckGoods,
    CheckTo,
    CheckFace,
    CheckNick,
    CheckWin,
    /// Крышки под ногами чушпана.
    Over(usize),
    OverCaps(usize),
    /// Соперник в окне покупки и прицел на нём.
    Target(usize),
    TargetRing(usize),
}

/// Окно покупки поверх ларька.
#[derive(Component, Clone)]
struct ShopModal;

/// Куда выкладываются записи на ставне.
#[derive(Component, Clone)]
struct ShopLogBox;
#[derive(Component, Clone)]
struct ShopLogEntry(usize);

fn badge_node(art: &Art, item: ShopItem, size: f32) -> impl Bundle {
    let atlas = TextureAtlas { layout: art.badges_grid.clone(), index: item as usize };
    (ImageNode::from_atlas_image(art.badges.clone(), atlas), Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() })
}

/// Запись «ник и портрет, товар → ник и портрет»: отражение ↩, блок ✕, кража «+N».
/// Свои покупки подчёркнуты золотом, то, что прилетит в тебя, — красным.
/// `shown` — сразу видна (на карточке) или ждёт своей очереди (на ставне).
#[allow(clippy::too_many_arguments)]
fn journal_entry(p: &mut ChildSpawnerCommands, art: &Art, roster: &Roster, me: Option<usize>, o: &Outcome, size: f32, shown: bool, extra: impl Bundle) {
    let hits_me = me.is_some() && match o.fate {
        Fate::Reflected => Some(o.buyer) == me,
        Fate::Blocked(_) | Fate::Own => false,
        Fate::PoliceHit(mask) => me.is_some_and(|i| mask & (1 << i) != 0),
        _ => o.target == me,
    };
    let line = if Some(o.buyer) == me { T_GOLD } else if hits_me { T_RED } else { Color::NONE };
    let display = if shown { Display::Flex } else { Display::None };
    // На ставне 430 px. У зеркальца три портрета, у кепки и кражи ещё знак исхода.
    let (size, nick_width) = match o.fate {
        Fate::Reflected => (size.min(26.0), 70.0),
        Fate::Blocked(_) | Fate::Queued | Fate::Stole(_) => (size.min(34.0), 98.0),
        _ => (size, 112.0),
    };
    let player = |p: &mut ChildSpawnerCommands, i: usize| {
        let pl = &roster.players[i];
        nick_label(p, nick_width, text(nickname(pl), if size > 30.0 { 18.0 } else { 15.0 }, CHALK));
        let face = Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() };
        p.spawn((art.face(pl.character), face, Outline::new(Val::Px(2.0), Val::ZERO, pl.color)));
    };
    let entry = Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)), border: UiRect::bottom(Val::Px(3.0)), align_self: AlignSelf::Start, display, ..hbox(5.0) };
    p.spawn((entry, BackgroundColor(T_INK.with_alpha(0.85)), BorderColor::all(line), extra)).with_children(|p| {
        player(p, o.buyer);
        p.spawn(badge_node(art, o.item, size * 0.8));
        if o.fate == Fate::Own {
            return;
        }
        let arrow = if matches!(o.fate, Fate::Stole(n) if n >= 0) { Icon::Back } else { Icon::Next };
        p.spawn(ico(arrow, size * 0.6, HUD_DIM));
        if let Some(t) = o.target {
            player(p, t);
        } else {
            p.spawn(ico(Icon::People, size * 0.8, PAPER));
        }
        match o.fate {
            Fate::Own | Fate::Hit | Fate::PoliceHit(_) => {}
            Fate::Queued => { p.spawn(ico(Icon::Clock, size * 0.6, HUD_DIM)); }
            Fate::Reflected => {
                p.spawn(badge_node(art, ShopItem::Mirror, size * 0.8));
                p.spawn(ico(Icon::Undo, size * 0.6, T_RED));
                player(p, o.buyer);
            }
            Fate::Blocked(shield) => {
                p.spawn(badge_node(art, shield, size * 0.8));
                p.spawn(ico(Icon::Close, size * 0.6, T_RED));
            }
            Fate::Stole(n) => {
                let (amount, color) = if n == 0 { ("0".to_owned(), HUD_DIM) } else { (format!("{n:+}"), if n < 0 { T_RED } else { T_MINT }) };
                p.spawn(big(amount, size * 0.6, color));
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn enter_shop(
    mut commands: Commands,
    art: Res<Art>,
    mut ld: ResMut<crate::art::ArtLoader>,
    mut roster: ResMut<Roster>,
    mut pranks: ResMut<PendingPranks>,
    mut rng: ResMut<GameRng>,
    skill: Res<BotSkill>,
    mut mstate: ResMut<MatchState>,
    mut ui: ResMut<ShopUi>,
    mut vote: ResMut<VoteUi>,
    mut sel: ResMut<Sel>,
    cfg: Res<Config>,
) {
    let scope = DespawnOnExit(AppState::Shop);
    let n = roster.len();
    let human = roster.me();
    let losers = mstate.last.as_ref().map(|s| s.losers.clone()).unwrap_or_default();
    let free: Vec<bool> = (0..n).map(|i| losers.contains(&i)).collect();
    let lead = standings(&roster);
    let first_target = lead.iter().copied().find(|&t| Some(t) != human).unwrap_or(0);

    sel.0 = 0;
    // следующая игра: голосованием; с `--game` она уже в расписании — одна карточка
    let options = if mstate.schedule.len() > mstate.round { vec![mstate.current()] } else { vote_options(&mstate.schedule, n, &mut rng) };
    let shelves = shop::shelves(&mstate.previous_shelves, n, &options, &mut rng);
    mstate.previous_shelves.clone_from(&shelves);
    let lottery = (0..n).map(|_| rng.int(0, 5)).collect();
    let limit = if cfg.monkey { 6.0 } else if cfg.autoplay { 0.5 } else { SHOP_T };
    let grace = if cfg.monkey || cfg.autoplay { 0.0 } else { SHUTTER_T };
    // Боты закупаются по ходу ларька, по одной подлянке; проигравшие — всегда (даром же).
    let bot_at = (0..n)
        .map(|b| {
            let p = &roster.players[b];
            let buys = p.is_bot && (free[b] || (p.caps >= 1 && rng.chance(0.35 + 0.4 * skill.get(b))));
            buys.then(|| if grace == 0.0 { 0.0 } else { rng.range(1.5, 12.0_f32.min(limit * 0.6)) })
        })
        .collect();
    *ui = ShopUi { shelves, lottery, target: first_target, used: vec![false; n], free, bot_at, ..default() };
    vote_start(&mut vote, options, &roster, limit, &mut rng);
    vote.grace = grace;
    preload_candidates(&mut ld, &vote.options);
    for b in 0..n {
        if ui.bot_at[b] == Some(0.0) {
            ui.bot_at[b] = None;
            bot_buy(&mut roster, &mut pranks, &mut ui, b, &mut rng);
        }
    }
    // Покупатели стоят под афишами, проголосовавшие идут к своей карточке.
    night_bg(&mut commands, &art, scope.clone());
    for i in 0..n {
        let home = voter_home(i, n, SHOP_CARDS);
        let e = spawn_critter(&mut commands, &art, &roster, i, home);
        commands.entity(e).entry::<Transform>().and_modify(|mut t| t.scale = Vec3::splat(0.8));
        commands.entity(e).insert((scope.clone(), Voter { i, home, pos: home }));
    }
    let me = human.map(|h| roster.players[h].caps).unwrap_or(0);
    if human.is_none_or(|h| ui.shelf(h).iter().all(|&it| me < ui.price(h, it))) {
        sel.0 = SHOP_GAMES;
    }
    // фишки соперников по крышкам: у лидера звезда
    let mut rivals: Vec<usize> = roster.ids().filter(|i| Some(*i) != human).collect();
    rivals.sort_by_key(|&i| -roster.players[i].caps);
    // Та же система координат, что и у голосующих под афишами, включая поля за 16:9.
    commands.spawn((root_center(), scope.clone())).with_children(|p| {
        let board = Node { width: Val::Px(1280.0), height: Val::Px(720.0), ..default() };
        p.spawn(board).with_children(|p| {
            let left = Node { position_type: PositionType::Absolute, left: Val::Px(46.0), top: Val::Px(34.0), width: Val::Px(398.0), flex_direction: FlexDirection::Column, ..default() };
            p.spawn(left).with_children(|p| {
                p.spawn(hbox(10.0)).with_children(|p| {
                    p.spawn(big("Ларёк", 54.0, PAPER));
                    p.spawn(grow());
                    p.spawn(ico(Icon::Cap, 32.0, T_GOLD));
                    p.spawn((big(me.to_string(), 34.0, T_GOLD), ShopBit::Caps));
                });
                p.spawn(gap(5.0));
                timer_bar(p, 398.0);
                p.spawn(gap(5.0));
                // зритель смотрит полку первого
                for (k, it) in ui.shelf(human.unwrap_or(0)).iter().enumerate() {
                    p.spawn((Node { height: Val::Px(92.0), ..hbox(12.0) }, Row(k), Hot(k, Act::Ok))).with_children(|p| {
                        let atlas = TextureAtlas { layout: art.goods_grid.clone(), index: *it as usize };
                        p.spawn((ImageNode::from_atlas_image(art.goods.clone(), atlas), Node { width: Val::Px(84.0), height: Val::Px(84.0), ..default() }, ShopBit::Goods(k)));
                        p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() }).with_children(|p| {
                            p.spawn((Text::new(it.name().to_uppercase()), display(if it.name().chars().count() > 12 { 17.0 } else { 23.0 }), TextColor(PAPER), RowText(k, PAPER), ShopBit::Name(k)));
                            p.spawn((text(it.desc(), 14.0, HUD_DIM), RowText(k, HUD_DIM)));
                        });
                        p.spawn(grow());
                        let tag = Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)), ..hbox(4.0) };
                        p.spawn((tag, ShopBit::Price(k), BackgroundColor(PAPER), UiTransform::from_rotation(Rot2::degrees(if k % 2 == 0 { -4.0 } else { 3.0 })))).with_children(|p| {
                            p.spawn(ico(Icon::Cap, 17.0, INK));
                            p.spawn((big("", 16.0, INK), ShopBit::PriceText(k)));
                            let cross = Node { position_type: PositionType::Absolute, left: Val::Px(-5.0), right: Val::Px(-5.0), top: Val::Percent(42.0), height: Val::Px(4.0), display: Display::None, ..default() };
                            p.spawn((cross, BackgroundColor(STAMP), UiTransform::from_rotation(Rot2::degrees(-14.0)), ShopBit::Cross(k)));
                        });
                    });
                }
                p.spawn(gap(18.0));
                p.spawn(Node { align_items: AlignItems::FlexEnd, ..hbox(5.0) }).with_children(|p| {
                    for i in rivals {
                        let pl = &roster.players[i];
                        let chip = Node { width: Val::Px(50.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(1.0), padding: UiRect::vertical(Val::Px(3.0)), border: UiRect::bottom(Val::Px(4.0)), ..default() };
                        p.spawn((chip, BackgroundColor(T_INK), BorderColor::all(pl.color), ShopBit::Chip(i))).with_children(|p| {
                            p.spawn((art.face(pl.character), Node { width: Val::Px(38.0), height: Val::Px(38.0), ..default() }));
                            p.spawn(hbox(2.0)).with_children(|p| {
                                p.spawn(ico(Icon::Cap, 12.0, T_GOLD));
                                p.spawn((big(pl.caps.to_string(), 14.0, PAPER), ShopBit::ChipCaps(i)));
                            });
                            let star = Node { position_type: PositionType::Absolute, top: Val::Px(-10.0), right: Val::Px(-7.0), display: Display::None, ..default() };
                            p.spawn((star, ShopBit::Star(i))).with_child(ico(Icon::Star, 20.0, T_GOLD));
                        });
                    }
                });
                p.spawn(gap(26.0));
                p.spawn(hbox(7.0)).with_children(|p| {
                    p.spawn(cue(Press::Nav("↑↓")));
                    p.spawn((text("товар", 15.0, PAPER), Node { margin: UiRect::right(Val::Px(14.0)), ..default() }));
                    p.spawn(cue(Press::Nav("←→")));
                    p.spawn(text("игра", 15.0, PAPER));
                });
                p.spawn(gap(8.0));
                p.spawn(hbox(7.0)).with_children(|p| {
                    p.spawn(cue(Press::Ok));
                    p.spawn((text("", 16.0, PAPER), ShopBit::Hint));
                });
            });
            // ставня: планки прижаты к низу, видимая часть растёт сверху вниз
            let (sx, sy, sw, _) = SHUTTER;
            let shutter = Node {
                position_type: PositionType::Absolute, left: Val::Px(sx), top: Val::Px(sy), width: Val::Px(sw), height: Val::Px(0.0),
                flex_direction: FlexDirection::Column, justify_content: JustifyContent::FlexEnd, overflow: Overflow::clip(), ..default()
            };
            p.spawn((shutter, ShopBit::Shutter)).with_children(|p| {
                for _ in 0..24 {
                    p.spawn((Node { height: Val::Px(20.0), flex_shrink: 0.0, border: UiRect::bottom(Val::Px(3.0)), ..default() }, BackgroundColor(SLAT), BorderColor::all(SLAT_SEAM)));
                }
                p.spawn((Node { height: Val::Px(12.0), flex_shrink: 0.0, ..default() }, BackgroundColor(SLAT_EDGE), ShopBit::Edge));
            });
            // чек на ставне: что купил и кому
            let check = Node { position_type: PositionType::Absolute, left: Val::Px(80.0), top: Val::Px(240.0), padding: UiRect::new(Val::Px(18.0), Val::Px(18.0), Val::Px(16.0), Val::Px(26.0)), display: Display::None, ..hbox(10.0) };
            p.spawn((check, BackgroundColor(PAPER), UiTransform::from_rotation(Rot2::degrees(-4.0)), ShopBit::Check)).with_children(|p| {
                let tape = Node { position_type: PositionType::Absolute, left: Val::Px(110.0), top: Val::Px(-12.0), width: Val::Px(96.0), height: Val::Px(24.0), ..default() };
                p.spawn((tape, BackgroundColor(Color::srgba(0.93, 0.83, 0.62, 0.85)), UiTransform::from_rotation(Rot2::degrees(-5.0))));
                let atlas = TextureAtlas { layout: art.goods_grid.clone(), index: 0 };
                p.spawn((ImageNode::from_atlas_image(art.goods.clone(), atlas), Node { width: Val::Px(110.0), height: Val::Px(110.0), ..default() }, ShopBit::CheckGoods));
                p.spawn((Node { display: Display::None, ..hbox(8.0) }, ShopBit::CheckTo)).with_children(|p| {
                    p.spawn(ico(Icon::Next, 30.0, INK));
                    // Нижний отступ оставляет место под печать «Взято».
                    let to = Node { width: Val::Px(148.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(6.0), padding: UiRect::bottom(Val::Px(36.0)), ..default() };
                    p.spawn(to).with_children(|p| {
                        p.spawn((art.face(0), Node { width: Val::Px(64.0), height: Val::Px(64.0), ..default() }, ShopBit::CheckFace));
                        nick_label(p, 148.0, (text("", 20.0, INK), ShopBit::CheckNick));
                    });
                });
                p.spawn((big("", 34.0, STAMP), Node { display: Display::None, ..default() }, ShopBit::CheckWin));
                let stamp = Node { position_type: PositionType::Absolute, right: Val::Px(-18.0), bottom: Val::Px(14.0), padding: UiRect::axes(Val::Px(9.0), Val::Px(3.0)), border: UiRect::all(Val::Px(3.0)), ..default() };
                p.spawn((stamp, BackgroundColor(PAPER), BorderColor::all(STAMP), UiTransform::from_rotation(Rot2::degrees(-8.0)))).with_child(big("Взято", 18.0, STAMP));
            });
            // записи на ставне после закрытия
            let log = Node {
                position_type: PositionType::Absolute, left: Val::Px(sx + LOG_INSET), top: Val::Px(sy + LOG_INSET), width: Val::Px(sw - 2.0 * LOG_INSET),
                flex_direction: FlexDirection::Column, row_gap: Val::Px(LOG_GAP), ..default()
            };
            p.spawn((log, ShopLogBox));
            // крышки под ногами у каждого
            for i in 0..n {
                let over = Node { position_type: PositionType::Absolute, ..hbox(2.0) };
                p.spawn((over, ShopBit::Over(i))).with_children(|p| {
                    p.spawn(ico(Icon::Cap, 13.0, T_GOLD));
                    p.spawn((big("", 15.0, PAPER), ShopBit::OverCaps(i)));
                });
            }
            let head = Node { position_type: PositionType::Absolute, top: Val::Px(22.0), left: Val::Px(505.0), width: Val::Px(710.0), flex_direction: FlexDirection::Column, ..default() };
            p.spawn(head).with_children(|p| vote_heading(p, &mstate, "Следующая игра", 46.0));
        });
    });
    spawn_cards(&mut commands, &art, scope, &vote.options, SHOP_GAMES, SHOP_CARDS);
}

/// Покупка из такта: проверки те же у всех. None — не продали (купил уже, не хватает, не та цель).
fn try_buy(roster: &mut Roster, pranks: &mut PendingPranks, ui: &mut ShopUi, b: usize, item: u8, target: u8) -> Option<String> {
    let item = *ui.shelf(b).get(item as usize)?;
    if ui.used.get(b).copied().unwrap_or(true) {
        return None;
    }
    let price = ui.price(b, item);
    if roster.players[b].caps < price {
        return None;
    }
    let t = if item.targeted() { target as usize } else { b };
    if t >= roster.len() || (item.targeted() && t == b) {
        return None;
    }
    roster.players[b].caps -= price;
    ui.used[b] = true;
    if item == ShopItem::Lottery {
        roster.players[b].caps += ui.lottery[b];
    } else {
        pranks.0.push((b, item, t));
    }
    Some(format!("{} купил «{}»", roster.players[b].name, item.name()))
}

/// Бот берёт что по карману (проигравший — даром одну из атак) и бьёт лидера, иногда кого попало.
fn bot_buy(roster: &mut Roster, pranks: &mut PendingPranks, ui: &mut ShopUi, b: usize, rng: &mut GameRng) {
    let n = roster.len();
    let caps = roster.players[b].caps;
    let free = ui.free[b];
    let affordable: Vec<_> = ui.shelf(b).iter().enumerate().filter(|&(_, &it)| ui.price(b, it) <= caps && (!free || it.targeted())).map(|(k, _)| k).collect();
    let Some(k) = rng.pick(&affordable) else { return };
    let leader = standings(roster).into_iter().find(|&t| t != b).unwrap_or(b);
    let target = if ui.shelf(b)[k] != ShopItem::Steal && rng.chance(0.3) { rng.int(0, n as i32) as usize } else { leader };
    let target = if target == b { leader } else { target };
    if let Some(line) = try_buy(roster, pranks, ui, b, k as u8, target as u8)
        && !crate::net::shadow::active()
    {
        info!("Ларёк: {line}");
    }
}

/// Ввод ларька: ↑↓ — товары и ряд игр, ←→ — цель или игра, Enter — купить или проголосовать.
#[allow(clippy::too_many_arguments)]
fn shop_update(
    (input, tick, paused): (Res<MenuInput>, Res<TickIn>, Res<Paused>),
    mut roster: ResMut<Roster>,
    mut pranks: ResMut<PendingPranks>,
    mut ui: ResMut<ShopUi>,
    mut vote: ResMut<VoteUi>,
    mut out: ResMut<Outbox>,
    mut sel: ResMut<Sel>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
) {
    let n = roster.len();
    let human = roster.me();
    // боты: каждый в свою секунду; ставня пошла — докупают сразу
    if vote.winner.is_none() {
        let due = |at: f32| vote.t >= at || vote.close_at.is_some();
        for b in 0..n {
            if ui.bot_at.get(b).copied().flatten().is_some_and(due) {
                ui.bot_at[b] = None;
                bot_buy(&mut roster, &mut pranks, &mut ui, b, &mut rng);
            }
        }
    }
    // покупки этого такта (свои и чужие); закрытый ларёк больше не продаёт
    let mut bought_now = false;
    for (s, c) in &tick.cmds {
        let (&Cmd::Buy { item, target }, Some(b)) = (c, roster.index_of(*s)) else { continue };
        if vote.winner.is_some() {
            continue;
        }
        let line = try_buy(&mut roster, &mut pranks, &mut ui, b, item, target);
        if let Some(l) = &line
            && !crate::net::shadow::active()
        {
            info!("Ларёк: {l}");
        }
        if Some(b) == human {
            ui.pending = false;
            sfx.write(if line.is_some() { Sfx::Coin } else { Sfx::Hit });
            if line.is_some() {
                bought_now = true;
                ui.mine = Some((item as usize, target as usize));
                sel.0 = SHOP_GAMES + ui.pick;
            }
        }
    }
    let Some(h) = human else { return };
    let opts = vote.options.len().max(1);
    let open = vote.winner.is_none() && !paused.0 && !ui.pending;
    // Наведение на уже закрытую полку не должно превратить клик по товару в голос.
    let closed_shelf = ui.used[h] && sel.0 < SHOP_GAMES;
    if vote.winner.is_some() || closed_shelf {
        sel.0 = SHOP_GAMES + ui.pick;
    }
    // ставня упала или уже купил — окно покупки закрывается само
    if vote.winner.is_some() || ui.used[h] {
        ui.confirm = None;
    }
    if !open {
        return;
    }
    sel.0 = sel.0.min(SHOP_GAMES + opts - 1);
    if sel.0 >= SHOP_GAMES {
        ui.pick = sel.0 - SHOP_GAMES;
    }
    let in_games = sel.0 >= SHOP_GAMES;
    // окно покупки: стрелки и клик выбирают цель, Enter покупает, Esc закрывает
    if let Some(k) = ui.confirm {
        let item = ui.shelf(h)[k];
        if item.targeted() {
            if let Some(t) = input.pick
                && t != h
                && t < n
                && t != ui.target
            {
                ui.target = t;
                sfx.write(Sfx::Click);
            }
            if (input.left || input.right) && n > 1 {
                // по соперникам слева направо: они стоят по крышкам
                let order: Vec<usize> = standings(&roster).into_iter().filter(|&i| i != h).collect();
                let at = order.iter().position(|&i| i == ui.target).unwrap_or(0);
                let j = if input.right { (at + 1) % order.len() } else { (at + order.len() - 1) % order.len() };
                ui.target = order[j];
                sfx.write(Sfx::Click);
            }
        }
        if input.back {
            ui.confirm = None;
            sfx.write(Sfx::Click);
        } else if input.confirm && !bought_now {
            ui.confirm = None;
            ui.pending = true;
            out.0.push(Cmd::Buy { item: k as u8, target: ui.target as u8 });
        }
        return;
    }
    if input.up || input.down {
        // купил — товары больше не нужны, остаётся ряд игр
        sel.0 = match (in_games, input.down) {
            _ if ui.used[h] => SHOP_GAMES + ui.pick,
            (false, true) if sel.0 + 1 < SHOP_GAMES => sel.0 + 1,
            (false, false) if sel.0 > 0 => sel.0 - 1,
            (false, _) => SHOP_GAMES + ui.pick,
            (true, true) => 0,
            (true, false) => SHOP_GAMES - 1,
        };
        sfx.write(Sfx::Click);
    }
    if (input.left || input.right) && in_games {
        let d = if input.right { 1 } else { opts - 1 };
        ui.pick = (ui.pick + d) % opts;
        sel.0 = SHOP_GAMES + ui.pick;
        sfx.write(Sfx::Click);
    }
    if input.confirm && !closed_shelf && !bought_now {
        if sel.0 >= SHOP_GAMES {
            // голос можно перекинуть; за ту же афишу второй раз не шлём
            let pick = sel.0 - SHOP_GAMES;
            if vote.votes.get(h).copied().flatten() != Some(pick) {
                vote.sent = true;
                out.0.push(Cmd::Vote { pick: pick as u8 });
                sfx.write(Sfx::Go);
            }
        } else if !ui.used[h] {
            if roster.players[h].caps < ui.price(h, ui.shelf(h)[sel.0]) {
                sfx.write(Sfx::Hit);
            } else {
                if ui.target == h || ui.target >= n {
                    ui.target = standings(&roster).into_iter().find(|&i| i != h).unwrap_or(0);
                }
                ui.confirm = Some(sel.0);
                sfx.write(Sfx::Click);
            }
        }
    }
}

/// Окно покупки по центру: товар крупно, у подлянки — соперники с никами, крышками и прицелом.
fn shop_modal(mut commands: Commands, art: Option<Res<Art>>, roster: Res<Roster>, ui: Res<ShopUi>, open: Query<Entity, With<ShopModal>>, mut shown: Local<Option<usize>>) {
    let want = ui.confirm;
    if *shown == want && (want.is_none() || !open.is_empty()) {
        return;
    }
    *shown = want;
    for e in &open {
        commands.entity(e).despawn();
    }
    let (Some(k), Some(art), Some(h)) = (want, art, roster.me()) else { return };
    let item = ui.shelf(h)[k];
    let price = ui.price(h, item);
    let rivals: Vec<usize> = standings(&roster).into_iter().filter(|&i| i != h).collect();
    let best = rivals.iter().map(|&i| roster.players[i].caps).max().unwrap_or(0);
    let leader = |i: usize| best > 0 && roster.players[i].caps == best && rivals.iter().any(|&j| roster.players[j].caps < best);
    // Семь и больше целей — в два ряда, чтобы длинные ники оставались различимы.
    let two_rows = item.targeted() && rivals.len() > 6;
    let goods = if two_rows { 144.0 } else { 210.0 };
    let root = (root_center(), ShopModal, Modal(12), GlobalZIndex(12), DespawnOnExit(AppState::Shop), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)));
    commands.spawn(root).with_children(|p| {
        let (mut win, mark) = panel(1120.0);
        win.align_items = AlignItems::Center;
        win.row_gap = Val::Px(if two_rows { 18.0 } else { 24.0 });
        win.padding = UiRect::axes(Val::Px(36.0), Val::Px(if two_rows { 24.0 } else { 30.0 }));
        p.spawn((win, mark)).with_children(|p| {
            timer_bar(p, 560.0);
            // товар
            p.spawn(hbox(30.0)).with_children(|p| {
                let atlas = TextureAtlas { layout: art.goods_grid.clone(), index: item as usize };
                p.spawn((ImageNode::from_atlas_image(art.goods.clone(), atlas), Node { width: Val::Px(goods), height: Val::Px(goods), ..default() }, UiTransform::from_rotation(Rot2::degrees(-5.0))));
                p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(10.0), max_width: Val::Px(520.0), ..default() }).with_children(|p| {
                    p.spawn(big(item.name().to_uppercase(), if two_rows { 40.0 } else { 46.0 }, PAPER));
                    p.spawn(text(item.desc(), 24.0, HUD_DIM));
                    let tag = Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)), align_self: AlignSelf::Start, margin: UiRect::top(Val::Px(8.0)), ..hbox(6.0) };
                    p.spawn((tag, BackgroundColor(if price == 0 { T_MINT } else { PAPER }), UiTransform::from_rotation(Rot2::degrees(-3.0)))).with_children(|p| {
                        p.spawn(ico(Icon::Cap, 30.0, INK));
                        p.spawn(big(price.to_string(), 30.0, INK));
                    });
                });
            });
            // кому: соперники по крышкам, стрелки по бокам
            if item.targeted() {
                p.spawn(hbox(18.0)).with_children(|p| {
                    p.spawn(cue_big(Press::Nav("←"), 1.7));
                    let width = if rivals.len() == 6 { 124.0 } else { 152.0 };
                    let face = if two_rows { 64.0 } else { 100.0 };
                    let columns = if two_rows { rivals.len().div_ceil(2) } else { 6 };
                    // Выбранная цель приподнимается: оставляем зазор до ценника и соседнего ряда.
                    let grid = Node {
                        flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(34.0),
                        margin: UiRect::top(Val::Px(if two_rows { 24.0 } else { 0.0 })), ..default()
                    };
                    p.spawn(grid).with_children(|p| {
                        for row in rivals.chunks(columns) {
                            p.spawn(hbox(22.0)).with_children(|p| {
                                for &i in row {
                                    shop_target(p, &art, &roster.players[i], i, leader(i), width, face);
                                }
                            });
                        }
                    });
                    p.spawn(cue_big(Press::Nav("→"), 1.7));
                });
            }
            // купить / назад
            p.spawn(hbox(48.0)).with_children(|p| {
                primary_button(p, "Купить", ());
                p.spawn((hbox(12.0), Hot(usize::MAX, Act::Back))).with_children(|p| {
                    p.spawn(cue_big(Press::Back, 1.4));
                    p.spawn(ico(Icon::Close, 30.0, HUD_DIM));
                });
            });
        });
    });
}

fn shop_target(p: &mut ChildSpawnerCommands, art: &Art, pl: &PlayerInfo, i: usize, leader: bool, width: f32, face: f32) {
    let card = Node {
        width: Val::Px(width), flex_shrink: 0.0, flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(4.0),
        padding: UiRect::all(Val::Px(8.0)), border: UiRect::bottom(Val::Px(6.0)), ..default()
    };
    p.spawn((card, BackgroundColor(T_INK), BorderColor::all(pl.color), Outline::new(Val::Px(5.0), Val::ZERO, Color::NONE), ShopBit::Target(i), Hot(usize::MAX, Act::Pick(i))))
        .with_children(|p| {
            let head = Node { width: Val::Px(face), height: Val::Px(face), margin: UiRect::bottom(Val::Px(10.0)), ..default() };
            let ring = Node {
                position_type: PositionType::Absolute, left: Val::Px(-12.0), top: Val::Px(-12.0), width: Val::Px(face + 24.0), height: Val::Px(face + 24.0),
                border: UiRect::all(Val::Px(6.0)), border_radius: BorderRadius::MAX, display: Display::None, ..default()
            };
            p.spawn((art.face(pl.character), head)).with_child((ring, BorderColor::all(T_RED), ShopBit::TargetRing(i)));
            nick_label(p, width - 16.0, text(nickname(pl), if face < 100.0 { 17.0 } else { 19.0 }, CHALK));
            p.spawn(hbox(4.0)).with_children(|p| {
                p.spawn(ico(Icon::Cap, 22.0, T_GOLD));
                p.spawn(big(pl.caps.to_string(), 26.0, PAPER));
            });
            if leader {
                let star = Node { position_type: PositionType::Absolute, top: Val::Px(-16.0), right: Val::Px(-12.0), ..default() };
                p.spawn(star).with_child(ico(Icon::Star, 34.0, T_GOLD));
            }
        });
}

/// Вид ларька: ценники и замки, взведённый товар, фишки, ставня с чеком, крышки под ногами и прицел.
#[allow(clippy::too_many_arguments)]
fn paint_shop(
    (time, art, roster, vote, sel): (Res<Time<Real>>, Option<Res<Art>>, Res<Roster>, Res<VoteUi>, Res<Sel>),
    mut ui: ResMut<ShopUi>,
    voters: Query<&Voter>,
    mut nodes: Query<(&ShopBit, &mut Node), Without<TimerBar>>,
    mut backs: Query<(&ShopBit, &mut BackgroundColor)>,
    mut texts: Query<(&ShopBit, &mut Text)>,
    mut images: Query<(&ShopBit, &mut ImageNode)>,
    mut rows: Query<(&ShopBit, &mut RowText)>,
    mut moves: Query<(&ShopBit, &mut UiTransform)>,
    mut outlines: Query<(&ShopBit, &mut Outline)>,
    mut bars: Query<&mut Node, With<TimerBar>>,
) {
    set_bar(&mut bars, if vote.winner.is_some() { 0.0 } else { 1.0 - vote.t / vote.limit.max(0.001) });
    let h = roster.me();
    let used = h.is_none_or(|h| ui.used.get(h).copied().unwrap_or(true));
    let dt = time.delta_secs();
    ui.shut = if used { (ui.shut + dt * 3.0).min(1.0) } else { 0.0 };
    let shutter = ui.shut.max(vote.shutter());
    let closing = !used && vote.winner.is_none() && vote.shutter() > 0.0;
    let caps = h.map_or(0, |h| roster.players[h].caps);
    let price = |k: usize| h.map_or(0, |h| ui.price(h, ui.shelf(h)[k]));
    let short = |k: usize| k < SHOP_GAMES && caps < price(k);
    let aiming = ui.confirm.is_some_and(|k| ui.shelf(h.unwrap_or(0))[k].targeted());
    let mine = ui.mine.filter(|_| h.is_some());
    let mine_item = mine.and_then(|(k, _)| ui.shelf(h.unwrap_or(0)).get(k).copied());
    let recipient = mine.filter(|_| mine_item.is_some_and(ShopItem::targeted)).and_then(|(_, i)| roster.players.get(i));
    let show = |b: bool| if b { Display::Flex } else { Display::None };
    let rivals: Vec<i32> = roster.ids().filter(|&i| Some(i) != h).map(|i| roster.players[i].caps).collect();
    let best = rivals.iter().copied().max().unwrap_or(0);
    let leader = |i: usize| best > 0 && roster.players[i].caps == best && rivals.iter().any(|&c| c < best);
    // где стоит чушпан на экране: мир 320×180 в раскладке 1280×720
    let spot = |i: usize| voters.iter().find(|v| v.i == i).map(|v| Vec2::new(640.0 + v.pos.x * 4.0, 360.0 - v.pos.y * 4.0));
    for (bit, mut node) in &mut nodes {
        let d = match *bit {
            ShopBit::Price(_) => show(!used),
            ShopBit::Cross(k) => show(short(k)),
            ShopBit::Check => show(mine.is_some() && ui.shut > 0.9 && vote.winner.is_none()),
            ShopBit::CheckTo => show(recipient.is_some()),
            ShopBit::CheckWin => show(mine_item == Some(ShopItem::Lottery)),
            ShopBit::Star(i) => show(leader(i)),
            ShopBit::TargetRing(i) => show(aiming && i == ui.target),
            ShopBit::Shutter => {
                let hgt = Val::Px(SHUTTER.3 * shutter);
                if node.height != hgt {
                    node.height = hgt;
                }
                continue;
            }
            ShopBit::Over(i) => {
                let Some(at) = spot(i) else { continue };
                let (l, t) = (Val::Px(at.x - 20.0), Val::Px(at.y + 4.0));
                if node.left != l || node.top != t {
                    node.left = l;
                    node.top = t;
                }
                continue;
            }
            _ => continue,
        };
        if node.display != d {
            node.display = d;
        }
    }
    for (bit, mut bg) in &mut backs {
        let c = match *bit {
            ShopBit::Price(k) if short(k) => T_RED,
            ShopBit::Price(k) if price(k) == 0 => T_MINT,
            ShopBit::Price(_) => PAPER,
            ShopBit::Target(i) => if aiming && i == ui.target { Color::srgb(0.23, 0.17, 0.07) } else { T_INK },
            ShopBit::Edge => if closing { T_RED } else { SLAT_EDGE },
            _ => continue,
        };
        bg.set_if_neq(BackgroundColor(c));
    }
    for (bit, mut t) in &mut texts {
        let s = match *bit {
            ShopBit::Caps => caps.to_string(),
            ShopBit::PriceText(k) => price(k).to_string(),
            ShopBit::ChipCaps(i) | ShopBit::OverCaps(i) => roster.players.get(i).map_or(0, |p| p.caps).to_string(),
            ShopBit::CheckNick => recipient.map_or("", nickname).to_string(),
            ShopBit::CheckWin => format!("+{}", h.and_then(|h| ui.lottery.get(h)).copied().unwrap_or(0)),
            ShopBit::Hint => {
                let voted = h.and_then(|h| vote.votes.get(h).copied().flatten());
                if vote.winner.is_some() || h.is_none() { "" }
                else if ui.pending { "…" }
                else if sel.0 >= SHOP_GAMES { if voted == Some(sel.0 - SHOP_GAMES) { "твой голос" } else { "голосовать" } }
                else if short(sel.0) { "" }
                else { "выбрать" }.to_string()
            }
            _ => continue,
        };
        if t.0 != s {
            t.0 = s;
        }
    }
    for (bit, mut rt) in &mut rows {
        if let ShopBit::Name(k) = *bit {
            rt.1 = if used || short(k) { HUD_DIM } else { PAPER };
        }
    }
    for (bit, mut o) in &mut outlines {
        if let ShopBit::Target(i) = *bit {
            let c = if aiming && i == ui.target { MARKER } else { Color::NONE };
            if o.color != c {
                o.color = c;
            }
        }
    }
    for (bit, mut tf) in &mut moves {
        let want = match *bit {
            ShopBit::Target(i) if aiming && i == ui.target => UiTransform { translation: Val2::px(0.0, -14.0), scale: Vec2::splat(1.1), ..default() },
            ShopBit::Target(_) => UiTransform::default(),
            _ => continue,
        };
        tf.set_if_neq(want);
    }
    let Some(art) = art else { return };
    let set_face = |img: &mut ImageNode, new: Option<ImageNode>| {
        if let Some(new) = new
            && (img.image != new.image || img.texture_atlas.as_ref().map(|a| a.index) != new.texture_atlas.as_ref().map(|a| a.index))
        {
            img.image = new.image;
            img.texture_atlas = new.texture_atlas;
        }
    };
    for (bit, mut img) in &mut images {
        match *bit {
            ShopBit::Goods(k) => {
                let c = if short(k) || used { Color::srgb(0.4, 0.42, 0.42) } else { Color::WHITE };
                if img.color != c {
                    img.color = c;
                }
            }
            ShopBit::CheckFace => set_face(&mut img, recipient.map(|pl| art.face(pl.character))),
            ShopBit::CheckGoods => {
                if let (Some(it), Some(a)) = (mine_item, img.texture_atlas.as_mut())
                    && a.index != it as usize
                {
                    a.index = it as usize;
                }
            }
            _ => {}
        }
    }
}

/// Ларёк закрылся: на ставне по одной всплывают записи, каждая со своим звуком.
#[allow(clippy::too_many_arguments)]
fn shop_reveal(
    mut commands: Commands,
    art: Res<Art>,
    roster: Res<Roster>,
    mstate: Res<MatchState>,
    vote: Res<VoteUi>,
    mut ui: ResMut<ShopUi>,
    boxes: Query<Entity, With<ShopLogBox>>,
    mut entries: Query<(&ShopLogEntry, &mut Node)>,
    mut sfx: MessageWriter<Sfx>,
) {
    let n = mstate.log.len();
    if vote.winner.is_none() || n == 0 {
        return;
    }
    let Ok(log) = boxes.single() else { return };
    if !ui.log_spawned {
        ui.log_spawned = true;
        let me = roster.me();
        // У записи 13 px на отступы и цветную черту. Даже десятая должна остаться на ставне.
        let height = (SHUTTER.3 - 2.0 * LOG_INSET + LOG_GAP) / n as f32 - LOG_GAP;
        let size = (height - 13.0).floor().min(44.0);
        commands.entity(log).with_children(|p| {
            for (k, o) in mstate.log.iter().enumerate() {
                journal_entry(p, &art, &roster, me, o, size, false, ShopLogEntry(k));
            }
        });
        return;
    }
    let step = reveal_step(n);
    let shown = (((vote.since - 0.3) / step).floor() as i64 + 1).clamp(0, n as i64) as usize;
    if shown > ui.shown {
        let o = &mstate.log[shown - 1];
        sfx.write(match o.fate {
            Fate::Stole(_) => Sfx::Coin,
            Fate::Blocked(_) | Fate::Reflected => Sfx::Thud,
            Fate::Own | Fate::Queued => Sfx::Click,
            Fate::Hit | Fate::PoliceHit(_) => Sfx::Slip,
        });
        ui.shown = shown;
    }
    for (e, mut node) in &mut entries {
        let d = if e.0 < shown { Display::Flex } else { Display::None };
        if node.display != d {
            node.display = d;
        }
    }
}

// ================================================================= пьедестал

/// По сети через минуту все сами возвращаются в подвал.
const PODIUM_NET_T: f32 = 60.0;
const PODIUM_BOTTOM: f32 = 630.0;
const PODIUM_W: f32 = 304.0;
const TIE_FACE: f32 = 22.0;
const TIE_GAP: f32 = 4.0;

/// Центр плиты, её высота и масштаб чушпана. При ничьей даём каждому свою строку
/// и поднимаем старшие ступени вместе с чушпанами, сохраняя перепад высоты.
fn podium_layout(groups: &[Vec<usize>; 3]) -> [(f32, f32, f32); 3] {
    let mut plates = [(640.0, 178.0, 2.3), (336.0, 126.0, 1.8), (944.0, 101.0, 1.7)];
    let mut min_height = 0.0_f32;
    for (r, (_, height, _)) in plates.iter_mut().enumerate().rev() {
        let content = 46.0 + (TIE_FACE + TIE_GAP) * groups[r].len() as f32; // крышки, рамка и строки с никами
        *height = min_height.max(*height).max(content);
        min_height = *height + 20.0;
    }
    plates
}

#[allow(clippy::too_many_arguments)]
fn enter_podium(
    mut commands: Commands,
    art: Res<Art>,
    roster: Res<Roster>,
    mut mstate: ResMut<MatchState>,
    cfg: Res<Config>,
    net: Res<Net>,
    mut ready: ResMut<Ready>,
    mut sel: ResMut<Sel>,
    mut sfx: MessageWriter<Sfx>,
) {
    let scope = DespawnOnExit(AppState::Podium);
    ready.reset(roster.len());
    sel.0 = 0;
    mstate.matches_played += 1;
    sfx.write(Sfx::Win);
    // рассвет на крыше; тройка на пьедестале (плиты — интерфейс, чушпаны стоят на них в мире)
    scenery::backdrop(&mut commands, "roof", scope.clone());
    let order = standings(&roster);
    let rank = podium_ranks(&roster, &order);
    // На каждой ступени фигуры и подписи идут в одном порядке.
    let mut groups: [Vec<usize>; 3] = default();
    for (&i, &place) in order.iter().zip(&rank) {
        if let Some(group) = groups.get_mut(place) {
            group.push(i);
        }
    }
    let podium = podium_layout(&groups);
    let mut rest = 0;
    for (k, &i) in order.iter().enumerate() {
        let group = groups.get(rank[k]);
        let (pos, anim, scale) = if let Some(g) = group {
            // стоят на плитах в рост, как в ките; вдвоём-втроём — теснее и мельче
            let (cx, height, scale) = podium[rank[k]];
            let top = PODIUM_BOTTOM - height;
            let (m, j) = (g.len() as f32, g.iter().position(|&x| x == i).unwrap_or(0) as f32);
            let dx = (j + 0.5) * 64.0 / m - 32.0;
            // На высокой ступени оставляем под заголовком место для прыжка в шапке.
            let scale = (scale / (1.0 + 0.3 * (m - 1.0))).min((top - 155.0) / 100.0);
            (Vec2::new((cx - 640.0) / 4.0 + dx, (360.0 - top) / 4.0 - 2.0), Anim::Win, scale)
        } else {
            // остальные спят по краям крыши, за плитами
            let (side, j) = (rest % 2, rest / 2);
            rest += 1;
            (Vec2::new(if side == 0 { -1.0 } else { 1.0 } * (130.0 + j as f32 * 11.0), -58.0 - (j % 2) as f32 * 9.0), Anim::Sleep, 1.0)
        };
        let e = spawn_critter(&mut commands, &art, &roster, i, pos);
        commands.entity(e).insert(scope.clone()).remove::<YSort>();
        if roster.players[i].you && group.is_some_and(|g| g.len() > 1) {
            commands.entity(e).insert(YouMarker(true));
        }
        commands.entity(e).entry::<Critter>().and_modify(move |mut c| c.anim = anim);
        commands.entity(e).entry::<Transform>().and_modify(move |mut t| {
            t.translation.z = 10.0 + k as f32 * 0.01;
            t.scale = Vec3::new(scale, scale, 1.0);
        });
    }
    let mut table = String::new();
    for (k, &i) in order.iter().enumerate() {
        let p = &roster.players[i];
        table.push_str(&format!("{}. {:<10} {} кр.{}\n", rank[k] + 1, p.name, p.caps, if p.you { "  ← ты" } else { "" }));
    }
    info!("ИТОГ МАТЧА:\n{}", table);
    if cfg.autoplay {
        println!("MATCH_RESULT {}", table.replace('\n', " | "));
    }
    let full = || Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() };
    // заголовок чуть наклонён, как в ките
    commands.spawn((Node { top: Val::Px(30.0), row_gap: Val::Px(0.0), ..full() }, UiTransform::from_rotation(Rot2::degrees(-3.0)), scope.clone())).with_children(|p| {
        p.spawn(hbox(10.0)).with_children(|p| {
            p.spawn(ico(Icon::Star, 20.0, T_INK));
            p.spawn((Text::new("РАССВЕТ"), display(20.0), TextColor(T_INK), bevy::text::LetterSpacing::Px(3.0)));
            p.spawn(ico(Icon::Star, 20.0, T_INK));
        });
        p.spawn((big("Король двора", 80.0, T_INK), shadow(80.0, T_ORANGE)));
    });
    // Плиты пьедестала: место, ники и общий счёт в крышечках. Первая — золотая.
    // Рамка 1280×720 по центру окна, как мир: иначе в окне не 16:9 чушпаны съезжают с плит.
    let frame = commands
        .spawn((Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, scope.clone()))
        .id();
    let plates = commands.spawn((Node { width: Val::Px(1280.0), height: Val::Px(720.0), flex_shrink: 0.0, ..default() }, ChildOf(frame))).id();
    for (r, (cx, h, _)) in podium.into_iter().enumerate() {
        let g = &groups[r];
        let Some(&i) = g.first() else { break };
        let top = PODIUM_BOTTOM - h;
        let pl = &roster.players[i];
        let gold = r == 0;
        let (bg, fg) = if gold { (T_GOLD, T_INK) } else { (Color::srgb_u8(0x13, 0x28, 0x2C), PAPER) };
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(cx - PODIUM_W / 2.0),
                    top: Val::Px(top),
                    width: Val::Px(PODIUM_W),
                    height: Val::Px(h),
                    padding: UiRect::horizontal(Val::Px(24.0)),
                    column_gap: Val::Px(30.0),
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(3.0)),
                    ..default()
                },
                BackgroundColor(bg),
                BorderColor::all(T_INK),
                ChildOf(plates),
            ))
            .with_children(|p| {
                p.spawn((Text::new((r + 1).to_string()), display(60.0), TextColor(fg)));
                p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() }).with_children(|p| {
                    if g.len() == 1 {
                        p.spawn((big(pl.name.clone(), 24.0, fg), Node { align_self: AlignSelf::Start, ..default() }));
                    } else {
                        p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(TIE_GAP), ..default() }).with_children(|p| {
                            for &i in g {
                                let player = &roster.players[i];
                                p.spawn(hbox(8.0)).with_children(|p| {
                                    p.spawn((art.face(player.character), Node { width: Val::Px(TIE_FACE), height: Val::Px(TIE_FACE), flex_shrink: 0.0, ..default() }));
                                    nick_label(p, if player.you { 104.0 } else { 148.0 }, text(nickname(player), 17.0, fg));
                                    if player.you {
                                        p.spawn(chip(T_ORANGE, T_INK)).with_child(big("ты", SMALL, T_INK));
                                    }
                                });
                            }
                        });
                    }
                    p.spawn(hbox(8.0)).with_children(|p| {
                        p.spawn(ico(Icon::Cap, 22.0, if gold { T_INK } else { T_GOLD }));
                        p.spawn((Text::new(pl.caps.to_string()), display(20.0), TextColor(if gold { T_INK } else { T_GOLD })));
                        if g.len() == 1 && pl.you {
                            p.spawn(chip(T_ORANGE, T_INK)).with_child(big("ты", SMALL, T_INK));
                        }
                    });
                });
            });
    }
    // внизу тёмная полоса, как в ките: слева назад, посередине остальные места (по сети — кто готов), справа «Ещё ночь»
    let band = Node {
        position_type: PositionType::Absolute,
        left: Val::Px(0.0),
        right: Val::Px(0.0),
        bottom: Val::Px(0.0),
        height: Val::Px(64.0),
        padding: UiRect::horizontal(Val::Px(30.0)),
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..default()
    };
    commands.spawn((band, BackgroundColor(T_INK.with_alpha(0.94)), scope.clone())).with_children(|p| {
        dark_row(p, 1, Some(Icon::Back), if net.online { "Выйти из подвала" } else { "В меню" }, 16.0);
        p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(4.0), ..default() }).with_children(|p| {
            if net.online {
                timer_bar(p, 240.0);
                ready_strip(p, &art, &roster);
            }
            p.spawn(hbox(10.0)).with_children(|p| {
            for (k, &i) in order.iter().enumerate().filter(|&(k, _)| rank[k] >= 3) {
                let pl = &roster.players[i];
                p.spawn(chip(if pl.you { T_ORANGE } else { PAPER }, T_INK)).with_children(|p| {
                    p.spawn(text((rank[k] + 1).to_string(), SMALL, T_INK));
                    p.spawn((art.face(pl.character), Node { width: Val::Px(22.0), height: Val::Px(22.0), ..default() }));
                    p.spawn(ico(Icon::Cap, 14.0, T_INK));
                    p.spawn(text(pl.caps.to_string(), SMALL, T_INK));
                });
            }
            });
        });
        primary_row(p, 0, "Ещё ночь");
    });
    // по сети через минуту все сами возвращаются в подвал
    commands.spawn((StateTimer(if cfg.autoplay { 1.5 } else if net.online { PODIUM_NET_T } else { 1.0e9 }), scope));
}

#[allow(clippy::too_many_arguments)]
fn podium_update(
    input: Res<MenuInput>,
    cfg: Res<Config>,
    tick: Res<TickIn>,
    roster: Res<Roster>,
    mstate: Res<MatchState>,
    mut net: ResMut<Net>,
    mut ready: ResMut<Ready>,
    mut out: ResMut<Outbox>,
    timer: Query<&StateTimer>,
    mut bars: Query<&mut Node, With<TimerBar>>,
    mut sel: ResMut<Sel>,
    mut next: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    mut sfx: MessageWriter<Sfx>,
    real: Res<Time<Real>>,
) {
    let left = timer.iter().map(|t| t.0).next().unwrap_or(0.0);
    if cfg.autoplay && !net.online {
        if left <= 0.0 {
            if cfg.exit_after_match && mstate.matches_played >= cfg.matches {
                exit.write(AppExit::Success);
            } else {
                next.set(AppState::Lobby);
            }
        }
        return;
    }
    ready.shown += real.delta_secs();
    ready.collect(&tick, &roster);
    if input.up || input.down {
        sel.0 = 1 - sel.0.min(1);
        sfx.write(Sfx::Click);
    }
    if ready.shown > 1.0 {
        if input.confirm && sel.0 == 0 {
            sfx.write(Sfx::Go);
            ready.send(&mut out);
        } else if input.back || input.confirm {
            if net.online {
                net.leave();
            } else {
                next.set(AppState::Menu);
            }
            return;
        }
    }
    // проверка по сети: после ночи выходим
    if cfg.autoplay && cfg.exit_after_match && mstate.matches_played >= cfg.matches {
        exit.write(AppExit::Success);
        return;
    }
    set_bar(&mut bars, left / PODIUM_NET_T);
    if left <= 0.0 || ready.all(&roster) {
        next.set(AppState::Lobby);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Клавиша не знает, какая идёт игра: включает только своё движение, и ничего больше.
    #[test]
    fn one_key_is_one_move() {
        let hold = |keys: &[KeyCode], button: Option<MouseButton>| {
            let (mut k, mut m) = (ButtonInput::default(), ButtonInput::default());
            keys.iter().for_each(|c| k.press(*c));
            button.into_iter().for_each(|b| m.press(b));
            keyboard_intent(&Settings::default(), &k, &m)
        };
        let still = Intent { digital: true, ..default() };
        let same = |a: Intent, b: Intent, what: &str| assert_eq!(format!("{a:?}"), format!("{b:?}"), "{what}");
        let paw = Intent { action: true, action_held: true, ..still };
        let duck = Intent { duck: true, duck_press: true, ..still };
        let fast = Intent { alt: true, alt_held: true, ..still };
        for (code, want) in [
            (KeyCode::KeyJ, paw),
            (KeyCode::Space, Intent { jump: true, jump_held: true, ..still }),
            (KeyCode::ShiftLeft, fast),
            (KeyCode::KeyK, fast),
            (KeyCode::ControlLeft, duck),
            (KeyCode::KeyC, duck),
            (KeyCode::KeyR, Intent { reload: true, ..still }),
            (KeyCode::KeyQ, Intent { main: true, side: true, ..still }),
            (KeyCode::Digit3, Intent { knife: true, ..still }),
            // не прыжок даже там, где бегут только вбок
            (KeyCode::KeyW, Intent { mv: Vec2::Y, ..still }),
            // «взять» значит что-то лишь в подвале и в «Шухере», её читает `read_input`
            (KeyCode::KeyE, still),
        ] {
            same(hold(&[code], None), want, &format!("{code:?}"));
        }
        same(hold(&[], Some(MouseButton::Left)), paw, "ЛКМ");
        same(hold(&[], Some(MouseButton::Right)), Intent { ads: true, ..still }, "ПКМ");
    }

    #[test]
    fn hints_follow_last_device() {
        use Device::*;
        // тронул геймпад — кнопки, тронул клавишу — клавиши, ничего не трогал — как было
        assert_eq!(last_device(Keys, true, true, false), Pad);
        assert_eq!(last_device(Pad, true, false, false), Pad);
        assert_eq!(last_device(Pad, true, false, true), Keys);
        // геймпад отключили
        assert_eq!(last_device(Pad, false, false, false), Keys);
    }

    #[test]
    fn hypnosis_swaps_paw_and_jump_hints() {
        assert_eq!(pranked(Ctl::Paw, true), (Ctl::Jump, true));
        assert_eq!(pranked(Ctl::Handbrake, true), (Ctl::Paw, true));
        assert_eq!(pranked(Ctl::Fast, true), (Ctl::Fast, false));
        assert_eq!(pranked(Ctl::Paw, false), (Ctl::Paw, false));
    }

    #[test]
    fn shop_effects_and_icons_only_last_one_round() {
        let roster = shop_world().remove_resource::<Roster>().unwrap();
        let mut state = MatchState::default();
        let mut pending = PendingPranks(vec![(0, ShopItem::Bucket, 1), (0, ShopItem::Banana, 1), (0, ShopItem::Energy, 0)]);
        let mut effects = Effects::new(2);
        let mut rng = GameRng(StdRng::seed_from_u64(7));
        apply_round_pranks(&mut state, &mut pending, &mut effects, &roster, &mut rng, 30.0);
        assert_eq!(state.pranks.len(), 3);
        assert!(pending.0.is_empty());
        assert!(effects.has(1, Effect::Flip) && effects.of(1).waiting(Effect::Stun) && effects.has(0, Effect::Fast));
        state.sub = 1;
        apply_round_pranks(&mut state, &mut pending, &mut effects, &roster, &mut rng, 30.0);
        assert!(state.pranks.is_empty());
        assert!((0..2).all(|i| {
            let mut held = effects.of(i).clone();
            held.hops = false;
            held == default()
        }));
    }

    #[test]
    fn disabled_games_stay_out_of_votes_even_after_pool_reset() {
        let mut rng = GameRng(StdRng::seed_from_u64(7));
        let mut played = Vec::new();
        for _ in 0..2 {
            for _ in 0..Game::ALL.len() - DISABLED.len() {
                let options = vote_options(&played, 10, &mut rng);
                assert!(options.iter().all(|g| !DISABLED.contains(g)));
                if played.len() == Game::ALL.len() - DISABLED.len() {
                    played.clear();
                }
                assert!(!played.contains(&options[0]));
                played.push(options[0]);
            }
        }
    }

    #[test]
    fn rotating_shelf_is_deterministic_and_varied() {
        use ShopItem::*;
        let mut a = GameRng(StdRng::seed_from_u64(17));
        let mut b = a.clone();
        let mut prev = vec![];
        let mut seen = [false; 20];
        let mut rare = 0;
        for i in 0..5000 {
            let voting = i % 2 == 0;
            let options = &[Game::Luzha, Game::Futbol][..1 + voting as usize];
            let items = shop::shelf(&prev, options, &mut a);
            assert_eq!(items, shop::shelf(&prev, options, &mut b));
            assert_eq!(items.len(), SHOP_GAMES);
            assert!(items.iter().filter(|x| x.targeted()).count() >= 2);
            assert!(items.iter().any(|x| matches!(x, Energy | Cap | Mirror | Seeds | Belt)));
            assert!(items.iter().filter(|x| prev.contains(x)).count() <= 1);
            for (k, &item) in items.iter().enumerate() {
                assert!(!items[..k].contains(&item));
                assert!(voting || !matches!(item, Blat | Influence));
                seen[item as usize] = true;
                rare += matches!(item, Police | Magnet | Chaos | Blat) as usize;
            }
            prev = items;
        }
        assert!(seen.iter().all(|&x| x));
        assert!((400..600).contains(&rare));
    }

    #[test]
    fn every_player_gets_their_own_shelf() {
        let mut rng = GameRng(StdRng::seed_from_u64(17));
        let mut previous = vec![];
        for i in 0..500 {
            let all = shop::shelves(&previous, 8, &[Game::Domofon, Game::Kanat][..1 + i % 2], &mut rng);
            for (k, items) in all.iter().enumerate() {
                assert!(all[..k].iter().all(|other| items.iter().any(|x| !other.contains(x))));
            }
            previous = all;
        }
    }

    #[test]
    fn every_shelf_works_for_every_possible_winner() {
        use ShopItem::*;
        let games: Vec<_> = Game::ALL.into_iter().filter(|g| !DISABLED.contains(g)).collect();
        let mut rng = GameRng(StdRng::seed_from_u64(75));
        let mut previous = vec![];
        for &a in &games {
            for &b in &games {
                let options = if a == b { vec![a] } else { vec![a, b] };
                let all = shop::shelves(&previous, 10, &options, &mut rng);
                for &item in all.iter().flatten() {
                    assert!(item.fits(&options));
                    for &g in &options {
                        match item {
                            Energy | Brick => assert!(!matches!(g, Game::Melki | Game::Domofon)),
                            Bucket => assert_ne!(g, Game::Kanat),
                            Hypnosis => assert!(!g.any_button() && g.info().controls.iter().any(|c| pranked(c.0, true).1), "{g:?}"),
                            Influence | Blat => assert_ne!(a, b),
                            _ => {}
                        }
                    }
                }
                previous = all;
            }
        }
        for &g in &[Game::Kanat, Game::Balkon, Game::Stometrovka] {
            assert!(Energy.fits(&[g]) && Brick.fits(&[g]) && Laces.fits(&[g]));
        }
    }

    #[test]
    fn shooter_and_runner_get_different_effects_from_the_same_item() {
        use ShopItem::*;
        let roster = shop_world().remove_resource::<Roster>().unwrap();
        let mut state = MatchState { schedule: vec![Game::Balkon], ..default() };
        let mut effects = Effects::default();
        let mut rng = GameRng(StdRng::seed_from_u64(17));
        let mut pending = PendingPranks(vec![(0, Energy, 0), (1, Laces, 0), (1, Energy, 1)]);
        apply_round_pranks(&mut state, &mut pending, &mut effects, &roster, &mut rng, 45.);
        assert_eq!(effects.of(0).control, crate::effects::Control::Shooter);
        assert_eq!(effects.of(0).item_pace(), 1.25);
        assert_eq!(effects.of(1).control, crate::effects::Control::Walk);
        let mut intents = Intents(vec![Intent { mv: Vec2::X, action_held: true, ..default() }; 2]);
        assert!(!effects.step(&mut intents, 0., 0.1));
        assert_eq!(intents.get(1).mv.x, 1.25);
        let h = effects.of_mut(0).unwrap();
        assert!(h.trip_on_shot() && h.has(Effect::Stun));
        assert!(!h.waiting(Effect::Stun));
    }

    #[test]
    fn police_uses_the_actual_draw_and_leaves_ally_shields_intact() {
        use ShopItem::*;
        let mut roster = shop_world().remove_resource::<Roster>().unwrap();
        roster.players.resize(8, roster.players[0].clone());
        let mut rng = GameRng(StdRng::seed_from_u64(8));
        for g in [Game::Kanat, Game::Vyshibaly, Game::Futbol, Game::Paintball] {
            let teams = crate::minigames::split_into(8, g.team_count(8).unwrap(), &mut rng);
            let state = MatchState { schedule: vec![g], teams: teams.clone(), ..default() };
            let ally = (1..8).find(|&i| teams[i] == teams[0]).unwrap();
            let foe = (1..8).find(|&i| teams[i] != teams[0]).unwrap();
            let mut pending = PendingPranks(vec![(0, Police, 0), (ally, Cap, ally), (foe, Banana, ally)]);
            let log = shop::settle(&mut pending, &mut roster, &teams, &mut rng);
            assert_eq!(state.teams_for(g, 8, &mut rng), teams);
            assert!(log.iter().any(|o| o.item == Banana && o.fate == Fate::Blocked(Cap)));
            let mask = roster.ids().filter(|&i| teams[i] != teams[0]).fold(0, |m, i| m | (1 << i));
            assert_eq!(log[0].fate, Fate::PoliceHit(mask));
            for i in roster.ids() {
                assert_eq!(pending.0.contains(&(0, Police, i)), teams[i] != teams[0]);
            }
        }
    }

    #[test]
    fn belt_reports_blocks_and_never_prevents_theft() {
        use ShopItem::*;
        let mut roster = shop_world().remove_resource::<Roster>().unwrap();
        roster.players[1].caps = 3;
        let mut rng = GameRng(StdRng::seed_from_u64(5));
        let mut pending = PendingPranks(vec![(0, Brick, 1), (1, Belt, 1), (0, Police, 0), (0, Firecracker, 1), (0, Steal, 1), (0, Laces, 1)]);
        let log = shop::settle(&mut pending, &mut roster, &[], &mut rng);
        assert_eq!(log.iter().filter(|o| o.fate == Fate::Blocked(Belt)).count(), 3);
        assert!(!log.iter().any(|o| matches!(o.fate, Fate::Hit | Fate::PoliceHit(_))));
        assert_eq!(roster.players[1].caps, 0);
        assert_eq!(pending.0, [(1, Belt, 1), (0, Laces, 1)]);
    }

    #[test]
    fn theft_never_targets_buyer_and_magnet_reports_net_transfer() {
        use ShopItem::*;
        let mut roster = shop_world().remove_resource::<Roster>().unwrap();
        roster.players.push(roster.players[1].clone());
        let mut rng = GameRng(StdRng::seed_from_u64(5));
        for _ in 0..80 {
            for p in &mut roster.players { p.caps = 3; }
            let mut pending = PendingPranks(vec![(1, Steal, 0), (2, Chaos, 2)]);
            let log = shop::settle(&mut pending, &mut roster, &[], &mut rng);
            assert_ne!(log[0].target, Some(1));
            assert_eq!(log[0].fate, Fate::Stole(3));
            assert_eq!(roster.players[1].caps, 6);
        }
        for (balance, net) in [(2, 0), (0, -2)] {
            roster.players[0].caps = 3;
            roster.players[2].caps = balance;
            let mut pending = PendingPranks(vec![(0, Magnet, 0), (1, Mirror, 1)]);
            let log = shop::settle(&mut pending, &mut roster, &[], &mut rng);
            assert_eq!(roster.players[0].caps, 3 + net);
            assert_eq!(log.last().unwrap().fate, Fate::Stole(net));
        }
    }

    #[test]
    fn random_hits_happen_early_even_in_long_games() {
        use ShopItem::*;
        let mut rng = GameRng(StdRng::seed_from_u64(43));
        for item in [Banana, Slipper] {
            for _ in 0..100 {
                let mut effects = Effects::new(1);
                shop::activate(&[(1, item, 0)], &mut effects, &mut rng, Game::Petarda.info().limit);
                let mut intents = Intents(vec![default()]);
                assert!(!effects.step(&mut intents, 0.9, 0.1));
                assert!(effects.step(&mut intents, 4., 0.1));
            }
        }
    }

    #[test]
    fn police_freezes_only_opponents_and_respects_protection() {
        use ShopItem::*;
        let mut roster = shop_world().remove_resource::<Roster>().unwrap();
        let mut rng = GameRng(StdRng::seed_from_u64(5));
        for (protection, expected) in [(Energy, [0., 1.]), (Seeds, [0., 0.5]), (Mirror, [1., 0.]), (Belt, [0., 0.]), (Cap, [0., 0.])] {
            let mut pending = PendingPranks(vec![(0, Police, 0), (1, protection, 1)]);
            shop::settle(&mut pending, &mut roster, &[], &mut rng);
            let mut effects = Effects::new(2);
            shop::activate(&pending.0, &mut effects, &mut rng, 30.);
            assert_eq!([0, 1].map(|i| effects.of(i).secs(Effect::Stun)), expected);
        }
    }

    #[test]
    fn theft_respects_shields_and_available_caps() {
        use ShopItem::*;
        let mut roster = shop_world().remove_resource::<Roster>().unwrap();
        let mut rng = GameRng(StdRng::seed_from_u64(5));
        roster.players[0].caps = 2;
        roster.players[1].caps = 1;
        let mut pending = PendingPranks(vec![(0, Steal, 1), (1, Mirror, 1)]);
        shop::settle(&mut pending, &mut roster, &[], &mut rng);
        assert_eq!((roster.players[0].caps, roster.players[1].caps), (0, 3));
        let mut pending = PendingPranks(vec![(0, Magnet, 0)]);
        shop::settle(&mut pending, &mut roster, &[], &mut rng);
        assert_eq!((roster.players[0].caps, roster.players[1].caps), (2, 1));
    }

    #[test]
    fn weighted_vote_and_exclusive_choice() {
        use ShopItem::*;
        let mut rng = GameRng(StdRng::seed_from_u64(9));
        let mut votes = [Some(0), Some(1), Some(1)];
        let mut purchases = PendingPranks(vec![(0, Influence, 0)]);
        assert_eq!(resolve_vote(&purchases, &mut votes, &[false; 3], 2, 0, &mut rng).0, 0);
        purchases.0.push((1, Blat, 1));
        assert_eq!(resolve_vote(&purchases, &mut votes, &[false; 3], 2, 0, &mut rng).0, 1);
        votes[1] = None;
        assert_eq!(resolve_vote(&purchases, &mut votes, &[false; 3], 2, 0, &mut rng).0, 0);
    }

    #[test]
    fn lottery_uses_shelf_slot_and_is_never_free() {
        use ShopItem::*;
        let mut roster = shop_world().remove_resource::<Roster>().unwrap();
        let mut ui = ShopUi {
            shelves: vec![vec![Lottery, Brick, Belt, Bucket]; 2],
            lottery: vec![4, 0], used: vec![false; 2], free: vec![true; 2], ..default()
        };
        let mut pending = PendingPranks::default();
        assert!(try_buy(&mut roster, &mut pending, &mut ui, 0, 0, 1).is_none());
        roster.players[0].caps = 1;
        assert!(try_buy(&mut roster, &mut pending, &mut ui, 0, 0, 1).is_some());
        assert_eq!(roster.players[0].caps, 4);
        assert!(try_buy(&mut roster, &mut pending, &mut ui, 0, 1, 1).is_none());
        assert!(try_buy(&mut roster, &mut pending, &mut ui, 1, 1, 0).is_some());
        assert_eq!(pending.0, [(1, Brick, 0)]);
    }

    #[test]
    fn bet_survives_repeats_and_pays_once_after_final_multiplier() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = shop_world();
        let mut state = MatchState { total: 1, repeats: 2, ..default() };
        let mut pending = PendingPranks(vec![(0, ShopItem::Bet, 0)]);
        let mut effects = Effects::new(2);
        let mut rng = GameRng(StdRng::seed_from_u64(3));
        apply_round_pranks(&mut state, &mut pending, &mut effects, w.resource::<Roster>(), &mut rng, 30.);
        state.sub = 1;
        state.points = vec![1, 0];
        apply_round_pranks(&mut state, &mut pending, &mut effects, w.resource::<Roster>(), &mut rng, 30.);
        w.insert_resource(state);
        w.insert_resource(rng);
        w.init_resource::<RoundClock>();
        w.init_resource::<NextState<Game>>();
        w.init_resource::<NextState<AppState>>();
        w.init_resource::<Messages<RoundOver>>();
        w.write_message(RoundOver::from_order(&[0, 1], 2));
        w.run_system_once(round_over).unwrap();
        assert_eq!(w.resource::<Roster>().players[0].caps, 8);
    }

    #[test]
    fn laps_and_rings_extend_one_race() {
        let state = |g| MatchState { schedule: vec![g], total: 1, repeats: 5, ..default() };
        assert_eq!([Game::Zhiguli, Game::Rally, Game::Glide, Game::Kucha].map(|g| state(g).rounds()), [1, 1, 1, 5]);
    }

    #[test]
    fn rally_waits_for_car_textures_only_offline() {
        use bevy::ecs::system::RunSystemOnce;
        for (online, loading, dressed) in [(false, true, true), (false, false, false), (false, false, true), (true, true, false)] {
            let mut w = shop_world();
            w.insert_resource(State::new(Game::Rally));
            w.init_resource::<NextState<AppState>>();
            w.init_resource::<MenuInput>();
        w.init_resource::<Device>();
            w.init_resource::<Ready>();
            w.init_resource::<Net>();
            w.init_resource::<MatchState>();
            w.resource_mut::<Net>().online = online;
            // Лист с кузовами и модели водителей загружаются независимо.
            let mut drivers = crate::minigames::balkon::view::Troupe::new(w.resource::<Roster>().len());
            for driver in &mut drivers.gait {
                driver.look = dressed.then_some((0, 0, None));
            }
            w.insert_resource(drivers);
            let images = Assets::<Image>::default();
            let mut loader = crate::art::ArtLoader::new(&images);
            if loading {
                let _ = loader.load("zhiguli-car.webp", true);
            }
            w.insert_resource(loader);
            w.spawn((StateTimer(0.), IntroReady(true)));
            w.run_system_once(intro_update).unwrap();
            let started = matches!(*w.resource::<NextState<AppState>>(), NextState::Pending(AppState::MiniGame));
            assert_eq!(started, online || (!loading && dressed), "online={online}, loading={loading}, dressed={dressed}");
        }
    }

    /// Заставка «Не глуши»: без сети ждёт модели с начала, а когда насмотрелись все — темнеет и сразу везёт, без 3·2·1.
    #[test]
    fn film_waits_for_models_and_can_be_skipped() {
        use bevy::ecs::system::RunSystemOnce;
        use crate::minigames::neglushi::{FADE, LONG};
        let mut w = shop_world();
        w.insert_resource(State::new(Game::Neglushi));
        w.insert_resource(MatchState { schedule: vec![Game::Neglushi], total: 1, ..default() });
        w.init_resource::<NextState<AppState>>();
        w.init_resource::<MenuInput>();
        w.init_resource::<Device>();
        w.init_resource::<Net>();
        w.insert_resource(Ready { who: vec![false; 2], ..default() });
        w.insert_resource(crate::minigames::balkon::view::Troupe::new(2));
        let e = w.spawn((StateTimer(5.), IntroReady(false))).id();
        let step = |w: &mut World| {
            w.run_system_once(intro_update).unwrap();
            (w.get::<StateTimer>(e).unwrap().0, w.get::<IntroReady>(e).unwrap().0, matches!(*w.resource::<NextState<AppState>>(), NextState::Pending(AppState::MiniGame)))
        };
        assert_eq!(step(&mut w), (LONG, false, false), "модели едут — заставка стоит");
        for g in &mut w.resource_mut::<crate::minigames::balkon::view::Troupe>().gait {
            g.look = Some((0, 0, None));
        }
        w.get_mut::<StateTimer>(e).unwrap().0 = 9.;
        assert_eq!(step(&mut w), (9., false, false));
        w.resource_mut::<Ready>().who = vec![true, false];
        assert_eq!(step(&mut w), (9., false, false), "один насмотрелся — второй ещё нет");
        w.resource_mut::<Ready>().who = vec![true; 2];
        assert_eq!(step(&mut w), (FADE, true, false));
        w.get_mut::<StateTimer>(e).unwrap().0 = 0.;
        assert!(step(&mut w).2);
        assert_eq!(w.resource::<Messages<Sfx>>().len(), 0, "сигналов отсчёта нет");
    }

    fn shop_world() -> World {
        let player = |i| PlayerInfo { name: "x".into(), character: 0, hat: 0, is_bot: false, caps: 0, mess: 0, color: PAPER, slot: Some(i), you: i == 0 };
        let mut w = World::new();
        w.insert_resource(Roster { players: vec![player(0), player(1)] });
        w.insert_resource(ShopUi { shelves: vec![vec![ShopItem::Banana, ShopItem::Bucket, ShopItem::Energy, ShopItem::Steal]; 8], target: 1, used: vec![false; 2], free: vec![true, false], ..default() });
        w.insert_resource(VoteUi { options: vec![Game::Kucha, Game::Kanat], ..default() });
        w.init_resource::<PendingPranks>();
        w.init_resource::<TickIn>();
        w.init_resource::<Paused>();
        w.init_resource::<Outbox>();
        w.init_resource::<Messages<Sfx>>();
        w.insert_resource(GameRng(StdRng::seed_from_u64(1)));
        w.init_resource::<Time<Real>>();
        w
    }

    /// «Не глуши» — отдельный режим: без голосования, ботов, крышечек, ларька и пьедестала. Мини-игры — как были.
    #[test]
    fn trip_is_its_own_mode() {
        use bevy::ecs::system::RunSystemOnce;
        let begin = |van: bool| {
            let mut w = shop_world();
            for init in [World::init_resource::<Config>, World::init_resource::<BotSkill>, World::init_resource::<Effects>, World::init_resource::<Intents>, World::init_resource::<RoundClock>, World::init_resource::<MatchState>, World::init_resource::<NextState<AppState>>, World::init_resource::<NextState<Game>>, World::init_resource::<MenuInput>, World::init_resource::<Ready>, World::init_resource::<Messages<AppExit>>, World::init_resource::<Messages<RoundOver>>] {
                init(&mut w);
            }
            w.run_system_once(move |mut s: StartMatch| {
                let guest = |slot| Guest { slot, name: "x".into(), character: 0, hat: 0 };
                s.start(&[guest(Some(0)), guest(Some(4)), guest(None)], &Night { van, ..default() }, 0, Some(5));
            })
            .unwrap();
            w
        };
        let next = |w: &World| match w.resource::<NextState<AppState>>() {
            NextState::Pending(s) | NextState::PendingIfDifferent(s) => Some(*s),
            _ => None,
        };
        let w = begin(false);
        assert_eq!((w.resource::<Roster>().len(), next(&w)), (3, Some(AppState::Vote)));
        let mut w = begin(true);
        assert_eq!((w.resource::<Roster>().len(), next(&w)), (2, Some(AppState::Intro)));
        let m = w.resource::<MatchState>();
        assert!(m.trip() && !m.is_final() && m.current() == Game::Neglushi && m.rounds() == 1);
        // второй остался на дороге: итоги без крышечек, а с них — сразу в подвал
        w.write_message(RoundOver { places: vec![0, 1], note: None });
        w.run_system_once(round_over).unwrap();
        assert_eq!(next(&w), Some(AppState::Results));
        assert!(w.resource::<Roster>().players.iter().all(|p| p.caps == 0 && p.mess == 0));
        assert_eq!(w.resource::<MatchState>().last.as_ref().unwrap().losers, [1]);
        w.run_system_once(results_update).unwrap();
        assert_eq!((next(&w), w.resource::<MatchState>().matches_played), (Some(AppState::Lobby), 1));
    }

    #[test]
    fn stray_esc_does_not_close_the_game() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = World::new();
        w.insert_resource(MenuInput { back: true, ..default() });
        w.insert_resource(Sel(0));
        w.init_resource::<Settings>();
        w.init_resource::<SettingsUi>();
        w.init_resource::<LobbySettings>();
        w.init_resource::<NextState<AppState>>();
        w.init_resource::<Messages<AppExit>>();
        w.init_resource::<Messages<Sfx>>();
        w.insert_resource(crate::art::ArtLoader::new(&Assets::default()));
        // первый Esc только встаёт на «Выход», второй закрывает
        for closed in [false, true] {
            w.run_system_once(menu_update).unwrap();
            assert_eq!((w.resource::<Sel>().0, !w.resource::<Messages<AppExit>>().is_empty()), (MENU_ITEMS.len() - 1, closed));
        }
    }

    fn nick_world() -> World {
        let mut w = shop_world();
        let mut images = Assets::default();
        let mut ld = crate::art::ArtLoader::new(&images);
        w.insert_resource(crate::art::build_art(&mut images, &mut Assets::default(), &mut ld));
        w.init_resource::<Config>();
        w.init_resource::<Ready>();
        w.insert_resource(Sel(0));
        let mut roster = w.resource_mut::<Roster>();
        roster.players[0].name = "Игрок".into();
        roster.players[1].name = "ШумныйСосед1".into();
        w
    }

    #[test]
    fn receipt_names_the_confirmed_recipient_only_for_targeted_goods() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = nick_world();
        let to = w.spawn((ShopBit::CheckTo, Node::default())).id();
        let name = w.spawn((ShopBit::CheckNick, Text::default())).id();
        w.resource_mut::<ShopUi>().target = 0;
        for (item, expected, display) in [(0, "ШумныйСосед1", Display::Flex), (2, "", Display::None)] {
            w.resource_mut::<ShopUi>().mine = Some((item, 1));
            w.run_system_once(paint_shop).unwrap();
            assert_eq!(w.get::<Text>(name).unwrap().0, expected);
            assert_eq!(w.get::<Node>(to).unwrap().display, display);
        }
    }

    #[test]
    fn round_scores_keep_names_with_points_after_sorting() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = nick_world();
        w.init_resource::<HudLine>();
        w.init_resource::<Settings>();
        w.init_resource::<Effects>();
        w.init_resource::<RoundClock>();
        w.init_resource::<NextState<Game>>();
        w.insert_resource(MatchState {
            schedule: vec![Game::Melki], total: 1, repeats: 3, sub: 1, points: vec![0, 1], sub_places: vec![vec![1, 0]], ..default()
        });
        w.run_system_once(enter_intro).unwrap();
        let mut scores = Vec::new();
        for (nick, slot) in w.query_filtered::<(&Text, &ChildOf), With<NickWidth>>().iter(&w) {
            let card = w.get::<ChildOf>(slot.parent()).unwrap().parent();
            let points = w.get::<Children>(card).unwrap()[0];
            scores.push((w.get::<Text>(points).unwrap().0.as_str(), nick.0.as_str()));
        }
        scores.sort_unstable();
        assert_eq!(scores, [("+0", "Игрок"), ("+1", "ШумныйСосед1")]);
    }

    #[test]
    fn podium_marks_only_my_row_in_a_tie() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = nick_world();
        w.init_resource::<Net>();
        w.init_resource::<MatchState>();
        let mut winner = w.resource::<Roster>().players[1].clone();
        winner.name = "Первый".into();
        winner.caps = 5;
        winner.slot = Some(2);
        w.resource_mut::<Roster>().players.push(winner);
        w.run_system_once(enter_podium).unwrap();
        let (me, marker) = w.query::<(&Critter, &YouMarker)>().single(&w).unwrap();
        assert!(me.player == 0 && marker.0);
        let mut tied = Vec::new();
        for (nick, slot) in w.query_filtered::<(&Text, &ChildOf), With<NickWidth>>().iter(&w) {
            let row = w.get::<ChildOf>(slot.parent()).unwrap().parent();
            let children = w.get::<Children>(row).unwrap();
            assert!(w.get::<ImageNode>(children[0]).is_some());
            tied.push((nick.0.as_str(), children.len() == 3));
        }
        tied.sort_unstable();
        assert_eq!(tied, [("Игрок", true), ("ШумныйСосед1", false)]);
    }

    #[test]
    fn shop_nicks_follow_players_even_with_identical_portraits() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = nick_world();
        let mut roster = w.resource_mut::<Roster>();
        let mut other = roster.players[1].clone();
        other.name = "ШумныйСосед2".into();
        other.slot = Some(2);
        other.caps = 5;
        roster.players.push(other);

        // После сортировки по крышкам у каждого соперника свой ник, сам покупатель не предлагается.
        w.resource_mut::<ShopUi>().confirm = Some(0);
        w.run_system_once(shop_modal).unwrap();
        let mut targets = Vec::new();
        for (nick, parent) in w.query_filtered::<(&Text, &ChildOf), With<NickWidth>>().iter(&w) {
            let card = w.get::<ChildOf>(parent.parent()).unwrap().parent();
            let ShopBit::Target(i) = w.get::<ShopBit>(card).unwrap() else { panic!() };
            assert_eq!(nick.0, w.resource::<Roster>().players[*i].name);
            targets.push(*i);
        }
        targets.sort_unstable();
        assert_eq!(targets, [1, 2]);

        // У зеркальца подписаны все три портрета, включая возврат покупателю.
        w.insert_resource(MatchState { log: vec![Outcome { buyer: 2, item: ShopItem::Bucket, target: Some(1), fate: Fate::Reflected }], ..default() });
        w.resource_mut::<VoteUi>().winner = Some(0);
        w.spawn(ShopLogBox);
        w.run_system_once(shop_reveal).unwrap();
        let row = w.query_filtered::<&Children, With<ShopLogEntry>>().single(&w).unwrap();
        let names: Vec<_> = row.windows(2).filter(|pair| w.get::<Outline>(pair[1]).is_some()).map(|pair| {
            let nick = w.get::<Children>(pair[0]).unwrap()[0];
            w.get::<Text>(nick).unwrap().0.as_str()
        }).collect();
        assert_eq!(names, ["ШумныйСосед2", "ШумныйСосед1", "ШумныйСосед2"]);
    }

    #[test]
    fn shop_prices_follow_freebie_balance_and_purchase() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = shop_world();
        w.insert_resource(Sel(0));
        w.init_resource::<MenuInput>();
        w.init_resource::<Device>();
        let tag = |k| (ShopBit::Price(k), Node::default(), BackgroundColor(PAPER));
        let banana = w.spawn(tag(0)).id();
        let steal = w.spawn(tag(3)).id();
        let cross = w.spawn((ShopBit::Cross(3), Node::default())).id();
        w.run_system_once(paint_shop).unwrap();
        assert_eq!(w.get::<BackgroundColor>(steal).unwrap().0, T_MINT, "даром даже с нулём крышек");
        assert_eq!(w.get::<Node>(cross).unwrap().display, Display::None);
        w.resource_mut::<ShopUi>().free[0] = false;
        w.resource_mut::<Roster>().players[0].caps = 2;
        w.run_system_once(paint_shop).unwrap();
        assert_eq!(w.get::<BackgroundColor>(banana).unwrap().0, PAPER);
        assert_eq!(w.get::<BackgroundColor>(steal).unwrap().0, T_RED);
        assert_eq!(w.get::<Node>(cross).unwrap().display, Display::Flex, "не хватает — ценник перечёркнут");
        w.resource_mut::<Roster>().players[0].caps = 1;
        w.run_system_once(paint_shop).unwrap();
        assert_eq!(w.get::<BackgroundColor>(banana).unwrap().0, T_RED);
        w.resource_mut::<ShopUi>().used[0] = true;
        w.run_system_once(paint_shop).unwrap();
        assert_eq!(w.get::<Node>(banana).unwrap().display, Display::None);
    }

    #[test]
    fn shop_confirm_cancel_buy_after_vote_and_revote() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = shop_world();
        w.resource_mut::<VoteUi>().votes = vec![None; 2];
        fn step(w: &mut World, row: usize, back: bool, cmds: Vec<(u8, Cmd)>) -> Vec<Cmd> {
            w.insert_resource(Sel(row));
            w.insert_resource(MenuInput { confirm: !back, back, ..default() });
            w.resource_mut::<TickIn>().cmds = cmds;
            w.run_system_once(shop_update).unwrap();
            std::mem::take(&mut w.resource_mut::<Outbox>().0)
        }
        // голос первым: полка после него не закрыта
        assert_eq!(step(&mut w, SHOP_GAMES, false, vec![]), [Cmd::Vote { pick: 0 }]);
        let buy = Cmd::Buy { item: 0, target: 1 };
        assert!(step(&mut w, 0, false, vec![]).is_empty(), "первое нажатие открывает окно");
        assert_eq!(w.resource::<ShopUi>().confirm, Some(0));
        w.insert_resource(MenuInput { down: true, ..default() });
        w.run_system_once(shop_update).unwrap();
        assert_eq!((w.resource::<Sel>().0, w.resource::<ShopUi>().confirm), (0, Some(0)), "в окне стрелки не листают полку");
        assert!(step(&mut w, 0, true, vec![]).is_empty(), "Esc закрывает");
        assert_eq!(w.resource::<ShopUi>().confirm, None);
        assert!(step(&mut w, 0, false, vec![]).is_empty());
        assert_eq!(step(&mut w, 0, false, vec![]), [buy.clone()], "проголосовал — всё равно купил");
        assert!(step(&mut w, 0, false, vec![]).is_empty(), "ждём такта");
        assert!(step(&mut w, 0, false, vec![(0, buy)]).is_empty(), "повторный клик не голосует");
        assert_eq!(w.resource::<PendingPranks>().0.len(), 1);
        // голос можно перекинуть, а за ту же афишу второй раз не шлём
        w.resource_mut::<VoteUi>().votes[0] = Some(0);
        assert!(step(&mut w, SHOP_GAMES, false, vec![]).is_empty());
        assert_eq!(step(&mut w, SHOP_GAMES + 1, false, vec![]), [Cmd::Vote { pick: 1 }]);
    }

    #[test]
    fn shutter_falls_after_everyone_voted_and_on_timeout() {
        let mut v = VoteUi { limit: 25.0, grace: SHUTTER_T, ..default() };
        v.t = 10.0;
        assert_eq!(v.shutter(), 0.0, "никто не проголосовал — поднята");
        v.close_at = Some(12.0);
        assert!((v.shutter() - 1.0 / 3.0).abs() < 1e-5, "все проголосовали в 9 с — ползёт");
        v.close_at = None;
        v.t = 23.5;
        assert!((v.shutter() - 0.5).abs() < 1e-5, "конец таймера — тоже ставня");
        v.grace = 0.0;
        assert_eq!(v.shutter(), 0.0, "голосование без ларька");
        v.winner = Some(0);
        assert_eq!(v.shutter(), 1.0);
    }

    #[test]
    fn bots_buy_during_the_shop_not_at_once() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = shop_world();
        w.resource_mut::<Roster>().players[1].is_bot = true;
        w.resource_mut::<ShopUi>().free[1] = true;
        w.resource_mut::<ShopUi>().bot_at = vec![None, Some(5.0)];
        w.insert_resource(Sel(SHOP_GAMES));
        w.init_resource::<MenuInput>();
        w.init_resource::<Device>();
        w.resource_mut::<VoteUi>().t = 4.0;
        w.run_system_once(shop_update).unwrap();
        assert!(w.resource::<PendingPranks>().0.is_empty(), "рано");
        w.resource_mut::<VoteUi>().close_at = Some(7.0);
        w.run_system_once(shop_update).unwrap();
        assert_eq!(w.resource::<PendingPranks>().0.len(), 1, "ставня пошла — бот докупил");
        assert!(w.resource::<ShopUi>().bot_at[1].is_none());
    }

    #[test]
    fn settle_reports_who_did_what() {
        use ShopItem::*;
        let mut roster = shop_world().remove_resource::<Roster>().unwrap();
        roster.players.push(roster.players[1].clone());
        roster.players[2].caps = 2;
        let mut rng = GameRng(StdRng::seed_from_u64(5));
        let mut pending = PendingPranks(vec![(0, Banana, 1), (1, Mirror, 1), (2, Bucket, 0), (0, Cap, 0), (1, Steal, 2), (2, Energy, 2)]);
        let log = shop::settle(&mut pending, &mut roster, &[], &mut rng);
        let o = |buyer, item, target, fate| Outcome { buyer, item, target, fate };
        assert_eq!(log, [
            o(0, Banana, Some(1), Fate::Reflected),
            o(2, Bucket, Some(0), Fate::Blocked(Cap)),
            o(1, Steal, Some(2), Fate::Stole(2)),
            o(2, Energy, None, Fate::Own),
        ]);
        assert_eq!(pending.0, [(1, Banana, 0), (2, Energy, 2)]);
    }

    #[test]
    fn late_joiner_enters_next_trial() {
        use bevy::ecs::system::RunSystemOnce;
        let p = |slot: Option<u8>, caps| PlayerInfo { name: "x".into(), character: 0, hat: 0, is_bot: slot.is_none(), caps, mess: 0, color: Color::NONE, slot, you: false };
        let world = |players: Vec<PlayerInfo>, state, sub| {
            let mut w = World::new();
            let mut sim = crate::lobby::LobbySim::new(Night::default(), 1);
            for s in [0u8, 3] {
                sim.join(&crate::net::proto::Joined { slot: s, name: format!("и{s}"), character: s, hat: 0 });
            }
            let mut net = Net::default();
            net.slot = 3;
            w.insert_resource(sim);
            w.insert_resource(Effects::new(players.len()));
            w.insert_resource(Roster { players });
            w.insert_resource(net);
            w.insert_resource(Config::default());
            w.insert_resource(State::new(state));
            w.insert_resource(MatchState { sub, ..default() });
            w.run_system_once(admit_late).unwrap();
            w
        };
        // есть место: новый чушпан с крышечками последнего, это «ты» на его экране
        let mut w = world(vec![p(Some(0), 5), p(None, 2)], AppState::Vote, 0);
        let r = w.resource::<Roster>();
        assert_eq!(r.len(), 3);
        assert_eq!((r.players[2].slot, r.players[2].caps, r.players[2].is_bot, r.players[2].you), (Some(3), 2, false, true));
        assert!(w.resource_mut::<Effects>().of_mut(2).is_some());
        w.run_system_once(admit_late).unwrap();
        assert_eq!(w.resource::<Roster>().len(), 3, "второй раз не добавляет");
        // между раундами одной серии — ждёт
        assert_eq!(world(vec![p(Some(0), 5), p(None, 2)], AppState::Intro, 1).resource::<Roster>().len(), 2);
        // мест нет: забирает бота с меньшими крышечками вместе с крышечками
        let full: Vec<PlayerInfo> = std::iter::once(p(Some(0), 5)).chain((1..10).map(|k| p(None, 10 - k))).collect();
        let w = world(full, AppState::Vote, 0);
        let r = w.resource::<Roster>();
        assert_eq!((r.len(), r.players[9].slot, r.players[9].caps), (10, Some(3), 1));
    }

    #[test]
    fn vote_follows_humans_and_never_repeats() {
        let mut rng = GameRng(StdRng::seed_from_u64(7));
        // один человек и семь ботов: боты почти всегда за его вариант
        let (mut follow, mut total) = (0, 0);
        for _ in 0..500 {
            let mut votes = vec![Some(2), None, None, None, None, None, None, None];
            let bots = [false, true, true, true, true, true, true, true];
            let (w, tied) = resolve_vote(&PendingPranks::default(), &mut votes, &bots, 3, 0, &mut rng);
            assert!(votes.iter().all(|v| v.is_some()) && w < 3 && tied.contains(&w));
            follow += votes[1..].iter().filter(|v| **v == Some(2)).count();
            total += 7;
        }
        let k = follow as f32 / total as f32;
        assert!((0.7..0.8).contains(&k), "боты за человека в {k} случаев");
        // за ночь мини-игры не повторяются: 8 испытаний, каждый раз три новых варианта
        let mut played = vec![];
        for _ in 0..8 {
            let o = vote_options(&played, 10, &mut rng);
            assert_eq!(o.len(), VOTE_OPTS);
            assert!(o.iter().all(|g| !played.contains(g)));
            played.push(o[0]);
        }
    }

    /// Вид выбирают перед игрой в объёме, один раз на испытание; V подсказываем только тому, у кого она работает.
    #[test]
    fn view_is_chosen_before_deep_games() {
        let state = |g, view| MatchState { schedule: vec![g], total: 1, repeats: 3, view, ..default() };
        assert_eq!(MatchState::default().next_screen(), AppState::Vote);
        assert_eq!([Game::Kucha, Game::Petarda].map(|g| state(g, None).next_screen()), [AppState::Intro; 2]);
        for (g, first) in [(Game::Palych, true), (Game::Kanat, false), (Game::Vyshibaly, false)] {
            assert!(g.deep());
            assert_eq!(g.fixed_view(), Some(first));
            assert_eq!(state(g, None).next_screen(), AppState::Intro);
            assert!(!state(g, Some(false)).can_peek(&Roster::default()));
        }
        for g in [Game::Zhiguli, Game::Rally, Game::Paintball, Game::Balkon] {
            assert_eq!([None, Some(false), Some(true)].map(|v| state(g, v).next_screen()), [AppState::View, AppState::Intro, AppState::Intro]);
            let mut roster = shop_world().remove_resource::<Roster>().unwrap();
            // на балконе — у кого меньше крышечек
            roster.players[0].caps = 1;
            let hint = |v, r: &Roster| state(g, v).keys(r).any(|k| k.0 == Ctl::View);
            assert_eq!([Some(false), Some(true)].map(|v| hint(v, &roster)), [true, false], "{g:?}");
            roster.players[1].caps = 2;
            assert_eq!(hint(Some(false), &roster), g != Game::Balkon, "{g:?}");
        }
    }

    /// За вид считаются только люди; ничья и молчание — третье лицо; голос с прошлого экрана не в счёт; боты идут за решением.
    #[test]
    fn view_vote_counts_people_only() {
        let run = |cmds: Vec<(u8, Cmd)>| {
            let player = |i: u8| PlayerInfo { name: "x".into(), character: 0, hat: 0, is_bot: i > 1, caps: 0, mess: 0, color: PAPER, slot: (i < 2).then_some(i), you: i == 0 };
            let mut w = shop_world();
            w.insert_resource(Roster { players: (0..4).map(player).collect() });
            w.insert_resource(VoteUi { options: vec![Game::Balkon; 2], votes: vec![None; 4], bot_at: vec![None; 4], limit: VIEW_T, ..default() });
            w.insert_resource(MatchState { schedule: vec![Game::Balkon], total: 2, repeats: 1, ..default() });
            w.insert_resource(State::new(AppState::View));
            w.init_resource::<NextState<AppState>>();
            w.init_resource::<Net>();
            w.init_resource::<Config>();
            let mut time = Time::<()>::default();
            time.advance_by(std::time::Duration::from_millis(100));
            w.insert_resource(time);
            w.resource_mut::<TickIn>().cmds = cmds;
            let id = w.register_system(vote_logic);
            let mut t = 0;
            while matches!(*w.resource::<NextState<AppState>>(), NextState::Unchanged) {
                w.run_system(id).unwrap();
                t += 1;
                assert!(t < 100, "экран не закрывается");
            }
            let m = w.resource::<MatchState>();
            assert_eq!((m.schedule.len(), m.next_screen()), (1, AppState::Intro));
            (m.view, w.resource::<VoteUi>().votes.clone(), t)
        };
        let (view, votes, t) = run(vec![(0, Cmd::View { pick: 1 }), (1, Cmd::View { pick: 1 })]);
        assert_eq!((view, votes), (Some(true), vec![Some(1); 4]));
        assert!(t < 15, "все выбрали — не ждём: {t}");
        let (view, votes, tie) = run(vec![(0, Cmd::View { pick: 1 }), (1, Cmd::View { pick: 0 })]);
        assert_eq!((view, votes), (Some(false), vec![Some(1), Some(0), Some(0), Some(0)]));
        assert!(tie > t, "ничью показываем");
        assert_eq!(run(vec![(0, Cmd::View { pick: 1 })]).0, Some(true), "второй молчит");
        for cmds in [vec![], vec![(0, Cmd::Vote { pick: 1 }), (1, Cmd::Vote { pick: 1 })], vec![(0, Cmd::View { pick: 7 })]] {
            let (view, votes, t) = run(cmds);
            assert_eq!((view, votes), (Some(false), vec![None, None, Some(0), Some(0)]));
            assert!(t > 50, "ждём все пять секунд");
        }
    }

    #[test]
    fn spin_stops_on_winner() {
        for tied in [vec![0, 1], vec![0, 2], vec![1, 2], vec![0, 1, 2]] {
            for &w in &tied {
                let (steps, win_at) = spin_steps(&tied, w);
                assert_eq!(steps.last().map(|s| s.0), Some(w), "ничья {tied:?}, жребий {w}");
                assert!(steps.iter().all(|s| tied.contains(&s.0)), "рамка только по участникам ничьей");
                assert!(steps.windows(2).all(|p| p[0].1 < p[1].1 && p[0].0 != p[1].0), "рамка каждый шаг переходит дальше");
                assert!((2.0..3.0).contains(&win_at), "рулетка ~2,5 с, а не {win_at}");
            }
        }
        assert_eq!(spin_steps(&[1], 1), (vec![], 0.0), "без ничьей — сразу");
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<IntroButton>();
    r.comp::<CardPoster>();
    r.comp::<CardPaper>();
    r.comp::<CountNum>();
    r.comp::<TimerBar>();
    r.comp::<ReadyTick>();
    r.comp::<ReadyFace>();
    r.comp::<Card>();
    r.comp::<CardText>();
    r.comp::<CardWin>();
    r.comp::<CardKey>();
    r.comp::<Voter>();
    r.comp::<PrankIcon>();
    r.comp::<PrankDone>();
    r.comp::<IntroReady>();
    r.comp::<HudTimer>();
    r.comp::<HudBar>();
    r.comp::<HudRight>();
    r.comp::<PauseRoot>();
    r.comp::<CopyStatus>();
    r.comp::<StateTimer>();
    r.comp::<MenuToast>();
    r.comp::<HelpOverlay>();
    r.comp::<MenuWait>();
    r.comp::<ShopBit>();
    r.comp::<ShopLogBox>();
    r.comp::<ShopLogEntry>();
    r.comp::<ShopModal>();
    r.comp::<NickWidth>();
    r.comp::<HudKey>();
    r.comp::<HudFloat>();
    r.res::<Config>();
    r.res::<LobbySettings>();
    r.res::<MatchState>();
    r.res::<HudLine>();
    r.res::<Paused>();
    r.res::<MenuInput>();
    r.res::<Ready>();
    r.res::<VoteUi>();
    r.res::<ShopUi>();
}
