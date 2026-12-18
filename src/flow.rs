//! Ход ночи: меню → подвал (лобби-локация, `lobby.rs`) → испытания (серии раундов) → итоги/беда → ларёк → … → рассвет → пьедестал.
//!
//! Решения игроков, которые меняют общую игру («готов», покупка), идут командами (`Outbox` → `TickIn`):
//! без сети они применяются в следующем кадре, по сети — у всех в одном такте.
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;
use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::art::{Art, CHARACTERS, HATS};
use crate::audio::Sfx;
use crate::common::*;
use crate::lobby::{BoardUi, Night};
use crate::minigames::{Game, GameInfo, Mode};
use crate::net::proto::Cmd;
use crate::net::{LocalInput, Net, Outbox, TickIn};
use crate::palette;
use crate::scenery;
use crate::settings::{open_settings, settings_update, Bind, Settings, SettingsUi};
use crate::ui::*;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopItem {
    Banana,
    Bucket,
    Energy,
    Steal,
}

/// Сколько крышечек забирает «Стырить».
const STEAL: i32 = 3;

impl ShopItem {
    pub const ALL: [ShopItem; 4] = [ShopItem::Banana, ShopItem::Bucket, ShopItem::Energy, ShopItem::Steal];
    pub fn name(self) -> &'static str {
        match self {
            ShopItem::Banana => "Банановая кожура",
            ShopItem::Bucket => "Ведро на голову",
            ShopItem::Energy => "Энергетик «Бодрячок»",
            ShopItem::Steal => "Стырить крышечки",
        }
    }
    pub fn desc(self) -> &'static str {
        match self {
            ShopItem::Banana => "цель шлёпается в каждом раунде испытания",
            ShopItem::Bucket => "у цели по 5 с управление задом наперёд",
            ShopItem::Energy => "ты на четверть быстрее всё испытание",
            ShopItem::Steal => "забрать у цели до 3 крышечек сразу",
        }
    }
    /// Цена: подлянка должна стоить меньше, чем отнимает у соперника, иначе её никто не берёт.
    /// «Стырить» по цене равно добыче: себе в ноль, сопернику минус три. Поэтому одна покупка за визит.
    pub fn price(self) -> i32 {
        match self {
            ShopItem::Banana => 2,
            ShopItem::Bucket => 2,
            ShopItem::Energy => 2,
            ShopItem::Steal => 3,
        }
    }
    pub fn targeted(self) -> bool {
        !matches!(self, ShopItem::Energy)
    }
    /// Картинка товара и её размер в интерфейсе (спрайты ×4).
    fn icon(self, art: &Art) -> (Handle<Image>, f32, f32) {
        match self {
            ShopItem::Banana => (art.banana.clone(), 24.0, 20.0),
            ShopItem::Bucket => (art.bucket.clone(), 40.0, 20.0),
            ShopItem::Energy => (art.can.clone(), 16.0, 20.0),
            ShopItem::Steal => (art.cap.clone(), 20.0, 20.0),
        }
    }
}

/// Итог одного испытания (серии раундов).
#[derive(Clone, Debug, Default)]
pub struct RoundSummary {
    pub game: Option<Game>,
    pub places: Vec<u32>,
    pub gained: Vec<i32>,
    /// Из них бонус мини-игры (за предательство в кооп-играх).
    pub bonus: Vec<i32>,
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
    /// Очки серии: за раунд n−1−место.
    pub points: Vec<i32>,
    pub bonus: Vec<i32>,
    /// Места по раундам текущей серии.
    pub sub_places: Vec<Vec<u32>>,
    /// Подлянки, действующие всё текущее испытание: (покупатель, что, цель).
    pub pranks: Vec<(usize, ShopItem, usize)>,
    pub last: Option<RoundSummary>,
    pub matches_played: usize,
}

impl MatchState {
    pub fn current(&self) -> Game {
        self.schedule.get(self.round).copied().unwrap_or(Game::None)
    }
    pub fn is_final(&self) -> bool {
        self.round + 1 == self.total
    }
    /// Перед испытанием: голосование, если мини-игра ещё не выбрана (с `--game` она задана сразу).
    pub fn next_screen(&self) -> AppState {
        if self.schedule.len() > self.round { AppState::Intro } else { AppState::Vote }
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
    pub back: bool,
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
fn read_input(
    cfg: Res<Config>,
    settings: Res<Settings>,
    mut rng: ResMut<FxRng>,
    mut monkey: Local<(Intent, f32)>,
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    board: Res<BoardUi>,
    sui: Res<SettingsUi>,
    paused: Res<Paused>,
    mut local: ResMut<LocalInput>,
    mut menu: ResMut<MenuInput>,
    mut prev_stick: Local<Vec2>,
    state: Res<State<AppState>>,
) {
    let k = |b: Bind| settings.pressed(&keys, b);
    let kj = |b: Bind| settings.just(&keys, b);
    let mut mv = Vec2::ZERO;
    if k(Bind::Left) {
        mv.x -= 1.0;
    }
    if k(Bind::Right) {
        mv.x += 1.0;
    }
    if k(Bind::Up) {
        mv.y += 1.0;
    }
    if k(Bind::Down) {
        mv.y -= 1.0;
    }
    let mut it = Intent { mv: mv.clamp_length_max(1.0), action: kj(Bind::Action), action_held: k(Bind::Action), alt: kj(Bind::Alt), alt_held: k(Bind::Alt) };
    let mut stick = Vec2::ZERO;
    let mut pad_confirm = false;
    let mut pad_back = false;
    let mut pad_pause = false;
    for pad in &pads {
        let s = pad.left_stick();
        let d = pad.dpad();
        let v = if d.length() > 0.1 { d } else if s.length() > 0.25 { s } else { Vec2::ZERO };
        if v != Vec2::ZERO {
            it.mv = v.clamp_length_max(1.0);
            stick = v;
        }
        if pad.just_pressed(GamepadButton::South) {
            it.action = true;
            pad_confirm = true;
        }
        if pad.pressed(GamepadButton::South) {
            it.action_held = true;
        }
        if pad.just_pressed(GamepadButton::West) || pad.just_pressed(GamepadButton::RightTrigger) {
            it.alt = true;
        }
        if pad.pressed(GamepadButton::West) || pad.pressed(GamepadButton::RightTrigger) {
            it.alt_held = true;
        }
        if pad.just_pressed(GamepadButton::East) {
            pad_back = true;
        }
        pad_pause |= pad.just_pressed(GamepadButton::Start);
    }
    let ps = *prev_stick;
    let edge = |now: f32, before: f32| now > 0.5 && before <= 0.5;
    // стрелки, Enter и Esc в меню работают всегда, как бы ни переназначили клавиши
    let kjc = |c: KeyCode| keys.just_pressed(c);
    let m = &mut *menu;
    m.up |= kj(Bind::Up) || kjc(KeyCode::ArrowUp) || edge(stick.y, ps.y);
    m.down |= kj(Bind::Down) || kjc(KeyCode::ArrowDown) || edge(-stick.y, -ps.y);
    m.left |= kj(Bind::Left) || kjc(KeyCode::ArrowLeft) || edge(-stick.x, -ps.x);
    m.right |= kj(Bind::Right) || kjc(KeyCode::ArrowRight) || edge(stick.x, ps.x);
    m.confirm |= kjc(KeyCode::Enter) || kjc(KeyCode::NumpadEnter) || kj(Bind::Action) || pad_confirm;
    m.back |= kjc(KeyCode::Escape) || kjc(KeyCode::Backspace) || pad_back;
    m.pause |= kj(Bind::Pause) || pad_pause;
    m.quit |= kjc(KeyCode::KeyQ);
    *prev_stick = stick;
    if cfg.monkey {
        // ponytail: случайное нажатие кнопок вместо клавиатуры, только для проверок
        monkey.1 -= time.delta_secs();
        if monkey.1 <= 0.0 {
            monkey.1 = rng.0.range(0.2, 1.0);
            let a = rng.0.range(0.0, std::f32::consts::TAU);
            monkey.0.mv = if rng.0.chance(0.2) { Vec2::ZERO } else { Vec2::from_angle(a) };
            monkey.0.action_held = rng.0.chance(0.3);
            monkey.0.alt_held = rng.0.chance(0.1);
        }
        it = Intent { action: rng.0.chance(0.05), alt: rng.0.chance(0.01), ..monkey.0 };
        // в голосовании тоже листает и голосует: проверка голоса человека, в том числе по сети
        if *state.get() == AppState::Vote {
            m.right |= it.alt;
            m.confirm |= rng.0.chance(0.02);
        }
    }
    // открыто окно поверх игры — зверёк стоит
    if board.open || sui.open || paused.0 {
        it = Intent::default();
    }
    local.it = Intent { action: local.it.action || it.action, alt: local.it.alt || it.alt, ..it };
}

/// Мышь и касания в меню: наведение выбирает строку, клик — действие кнопки.
/// Если открыто окно (`Modal`), работает только то, что внутри верхнего окна.
#[allow(clippy::too_many_arguments)]
fn mouse_ui(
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
#[derive(Component, Clone)]
struct IntroAfk;
/// Карточка перед раундом: игрок нажал «Готов!», идёт отсчёт.
#[derive(Component, Clone)]
struct IntroReady(bool);
#[derive(Component, Clone)]
struct HudTimer;
#[derive(Component, Clone)]
struct HudBar;
#[derive(Component, Clone)]
struct HudRight;
#[derive(Component, Clone)]
struct PauseRoot;
#[derive(Component, Clone)]
struct ResultsButton;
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
            .add_systems(Startup, (crate::ui::install_font, setup_camera, setup_art, crate::lobby::setup_art))
            .add_systems(PreUpdate, (read_input, mouse_ui).chain().after(bevy::ui::UiSystems::Focus))
            .add_systems(Update, (pixel_perfect, paint_rows.in_set(GameSet::Visual)))
            .add_systems(Update, boot.run_if(in_state(AppState::Boot)))
            .add_systems(OnEnter(AppState::Menu), enter_menu)
            .add_systems(Update, menu_update.after(after_input()).run_if(in_state(AppState::Menu)))
            .init_resource::<VoteUi>()
            .add_systems(OnEnter(AppState::Vote), (admit_late, enter_vote).chain())
            .add_systems(Update, vote_update.after(after_input()).before(pause_update).run_if(in_state(AppState::Vote)))
            .add_systems(OnEnter(AppState::Intro), (admit_late, enter_intro).chain())
            .add_systems(Update, intro_update.after(after_input()).run_if(in_state(AppState::Intro)))
            .add_systems(OnEnter(AppState::MiniGame), enter_minigame)
            .add_systems(Update, (minigame_clock.in_set(GameSet::Input), round_over.after(GameSet::Logic), hud_update).run_if(in_state(AppState::MiniGame)))
            .add_systems(Update, pause_update.after(after_input()).run_if(in_state(AppState::MiniGame).or_else(in_state(AppState::Intro)).or_else(in_state(AppState::Lobby)).or_else(in_state(AppState::Vote))))
            // окно настроек после экранов: нажатие, что его закрыло, экран под ним уже не увидит
            .add_systems(Update, settings_update.after(menu_update).after(pause_update).before(GameSet::Visual))
            .add_systems(OnExit(AppState::MiniGame), exit_minigame)
            .add_systems(OnEnter(AppState::Results), enter_results)
            .add_systems(Update, results_update.after(after_input()).run_if(in_state(AppState::Results)))
            .add_systems(OnEnter(AppState::Shop), enter_shop)
            .add_systems(Update, shop_update.after(after_input()).run_if(in_state(AppState::Shop)))
            .add_systems(OnEnter(AppState::Podium), enter_podium)
            .add_systems(Update, podium_update.after(after_input()).run_if(in_state(AppState::Podium)))
            .add_systems(Update, tick_state_timers);
    }
}

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
    scenery::spawn_letterbox(&mut commands);
}

/// Пиксель-перфект: 1 пиксель игры = целое число физических пикселей экрана.
/// Интерфейс свёрстан под окно 1280×720 и масштабируется вместе с окном (важно в браузере).
fn pixel_perfect(
    windows: Query<&Window, (With<PrimaryWindow>, Changed<Window>)>,
    mut cams: Query<&mut Projection, With<Camera2d>>,
    mut ui_scale: ResMut<UiScale>,
) {
    let Ok(w) = windows.single() else { return };
    ui_scale.0 = (w.width() / 1280.0).min(w.height() / 720.0).max(0.25);
    let k = (w.physical_width() as f32 / W).min(w.physical_height() as f32 / H).floor().max(1.0);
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

fn setup_art(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(crate::art::build_art(&mut images));
    // «это ты»-стрелка живёт всю игру
    let arrow = crate::art::make(&mut images, &["wwwww", ".www.", "..w.."], &[('w', [0xff, 0xd6, 0x6b])]);
    commands.spawn((YouArrow, Sprite { image: arrow, ..default() }, Transform::from_xyz(0.0, 0.0, 60.0), Visibility::Hidden));
}

#[allow(clippy::too_many_arguments)]
fn boot(
    mut commands: Commands,
    mut next: ResMut<NextState<AppState>>,
    cfg: Res<Config>,
    mut lobby: ResMut<LobbySettings>,
    mut settings: ResMut<Settings>,
    mut net: ResMut<Net>,
    mut rng: ResMut<GameRng>,
) {
    lobby.character = rng.int(0, CHARACTERS.len() as i32) as usize;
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
    if cfg.net_create || cfg.net_join.is_some() {
        let url = crate::net::server_url(&cfg);
        net.connect(url, crate::net::hello(&settings, &lobby, cfg.net_join.clone()));
        next.set(AppState::Net);
    } else if let Some(code) = crate::net::ws::invite_code() {
        net.invite = Some(code);
        next.set(AppState::Net);
    } else if cfg.autoplay {
        commands.insert_resource(crate::lobby::solo(&lobby, &settings));
        next.set(AppState::Lobby);
    } else {
        next.set(AppState::Menu);
    }
}

// ================================================================= общие кусочки экранов

fn mode_color(m: Mode) -> Color {
    match m {
        Mode::Ffa => STAMP,
        Mode::CoopBetray => INK,
        Mode::Teams => INK_BLUE,
    }
}

fn place_color(place: usize) -> Color {
    match place {
        0 => STAMP,
        _ => INK,
    }
}

/// Управление мини-игры столбиком: [клавиша] что делает. Клавиши — из настроек.
fn controls_list(p: &mut ChildSpawnerCommands, info: &GameInfo, s: &Settings) {
    p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(6.0), ..default() }).with_children(|p| {
        for (c, what) in info.controls {
            p.spawn(hbox(10.0)).with_children(|p| {
                keycap(p, s.ctl(*c));
                p.spawn(text(*what, SMALL, INK));
            });
        }
    });
}

/// Строка таблицы игроков на бумаге: место, мордочка, цвет, имя, печати, справа — что передали в `right`.
/// Своя строка выделена жёлтым маркером.
/// `n` — сколько строк в списке: при 9–10 игроках строки ниже, чтобы влезть на экран.
fn player_row(p: &mut ChildSpawnerCommands, art: &Art, n: usize, pl: &PlayerInfo, place: usize, tags: &[(&str, Color)], right: impl FnOnce(&mut ChildSpawnerCommands)) {
    let ic = if n > 8 { 24.0 } else { 32.0 };
    let bg = if pl.you { MARKER } else { Color::NONE };
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(1.0)), border: UiRect::bottom(Val::Px(2.0)), ..hbox(10.0) },
        BackgroundColor(bg),
        BorderColor::all(PAPER_LINE),
    ))
    .with_children(|p| {
        p.spawn((text(format!("{}.", place + 1), SMALL, place_color(place)), Node { width: Val::Px(24.0), ..default() }));
        p.spawn(icon(art.chars[pl.character].clone(), ic, ic));
        p.spawn(swatch(pl.color));
        p.spawn(text(pl.name.clone(), SMALL, INK));
        if pl.you {
            stamp(p, "ты", INK);
        }
        for (t, c) in tags {
            stamp(p, *t, *c);
        }
        p.spawn(grow());
        right(p);
    });
}

/// Крышечки: число и значок.
fn caps_label(p: &mut ChildSpawnerCommands, art: &Art, caps: i32) {
    p.spawn(Node { width: Val::Px(56.0), justify_content: JustifyContent::FlexEnd, ..hbox(6.0) }).with_children(|p| {
        p.spawn(text(caps.to_string(), SMALL, INK));
        p.spawn(icon(art.cap.clone(), 20.0, 20.0));
    });
}

pub fn plural(n: usize, one: &'static str, few: &'static str, many: &'static str) -> &'static str {
    match (n % 10, n % 100) {
        (1, x) if x != 11 => one,
        (2..=4, x) if !(12..=14).contains(&x) => few,
        _ => many,
    }
}

// ================================================================= меню

/// В браузере выходить некуда: «Выход» убран, Esc в меню ничего не закрывает.
const WEB: bool = cfg!(target_arch = "wasm32");
const MENU_ITEMS: &[&str] = if WEB { &["Одиночная игра", "Игра по сети", "Как играть", "Настройки"] } else { &["Одиночная игра", "Игра по сети", "Как играть", "Настройки", "Выход"] };

#[derive(Component, Clone)]
struct MenuToast;

fn enter_menu(mut commands: Commands, art: Res<Art>, mut rng: ResMut<FxRng>, mut sel: ResMut<Sel>, net: Res<Net>) {
    sel.0 = 0;
    let scope = DespawnOnExit(AppState::Menu);
    scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    // зверьё во дворе
    let mut picks: Vec<usize> = (0..CHARACTERS.len()).collect();
    rng.0.shuffle(&mut picks);
    for (n, &c) in picks.iter().take(6).enumerate() {
        let x = -130.0 + n as f32 * 52.0 + rng.0.range(-6.0, 6.0);
        let y = -30.0 - rng.0.range(0.0, 40.0);
        let hat = rng.0.int(0, HATS.len() as i32) as usize;
        let e = spawn_critter_look(&mut commands, &art, c, hat, 0, None, Vec2::new(x, y));
        let anim = [Anim::Idle, Anim::Sleep, Anim::Idle, Anim::Win, Anim::Idle, Anim::Sleep][n];
        commands.entity(e).insert(scope.clone());
        commands.entity(e).entry::<Critter>().and_modify(move |mut c| {
            c.anim = anim;
            c.facing_left = n % 2 == 1;
        });
    }
    commands.spawn((root_center(), scope)).with_children(|p| {
        // объявление на подъезде: поверх окон панельки голый заголовок не читается
        p.spawn(panel(520.0)).with_children(|p| {
            tape(p);
            p.spawn(title("ЧУШПАНЫ", 96.0));
            // «№» нет в подмножестве Unifont
            p.spawn(text_center("ночные игрища двора дома 14", SMALL, INK_SOFT));
            p.spawn(rule());
            for (i, s) in MENU_ITEMS.iter().enumerate() {
                row_button(p, i, *s, 32.0, Color::NONE);
            }
            // почему выкинуло из игры по сети
            let why = if let crate::net::Phase::Failed(s) = &net.phase { s.clone() } else { String::new() };
            p.spawn((text_center(why, SMALL, STAMP), MenuToast));
        });
    });
}

#[derive(Component, Clone)]
struct HelpOverlay;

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
    if input.confirm {
        sfx.write(Sfx::Go);
        match sel.0 {
            0 => {
                commands.insert_resource(crate::lobby::solo(&lobby, &settings));
                next.set(AppState::Lobby);
            }
            1 => next.set(AppState::Net),
            2 => spawn_help(&mut commands, &settings),
            3 => open_settings(&mut commands, &mut sui, &mut sel),
            _ => {
                exit.write(AppExit::Success);
            }
        }
    }
    if input.back && !WEB {
        exit.write(AppExit::Success);
    }
}

const HELP_STEPS: &[(&str, &str)] = &[
    ("1. Голосование", "из трёх случайных мини-игр выбираете одну, за ночь без повторов.\nБоты чаще всего голосуют так же, как люди."),
    ("2. Испытание", "мини-игра из нескольких коротких раундов, очки по сумме.\nПеред первым раундом — карточка с правилами, игра ждёт «Готов!»."),
    ("3. Итоги", "крышечки за место в серии: чем выше, тем больше. Последнего\nждёт беда — он грязнеет до конца ночи, но остаётся в игре."),
    ("4. Ларёк", "одна подлянка за визит, действует всё следующее испытание.\nПоследнему в серии первая подлянка даром — месть."),
    ("5. Рассвет", "последнее испытание, крышечки за него двойные.\nОтыграться можно до самого утра."),
];

fn spawn_help(commands: &mut Commands, s: &Settings) {
    commands
        .spawn((root_center(), HelpOverlay, Modal(10), DespawnOnExit(AppState::Menu), GlobalZIndex(10), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55))))
        .with_children(|p| {
            p.spawn(panel(900.0)).with_children(|p| {
                tape(p);
                p.spawn(title("Как играть", 48.0));
                p.spawn(text_center("Одна ночь во дворе — цепочка коротких испытаний.\nУ кого к утру больше всех пивных крышечек, тот и главный на районе.", SMALL, INK));
                p.spawn(rule());
                for (head, body) in HELP_STEPS {
                    p.spawn(Node { align_items: AlignItems::FlexStart, ..hbox(12.0) }).with_children(|p| {
                        p.spawn((text(*head, SMALL, STAMP), Node { width: Val::Px(140.0), flex_shrink: 0.0, ..default() }));
                        p.spawn(text(*body, SMALL, INK));
                    });
                }
                p.spawn(rule());
                hints(
                    p,
                    &[
                        (s.ctl(crate::settings::Ctl::Move), "бегать"),
                        (s.name(Bind::Action), "действие"),
                        (s.name(Bind::Alt), "второе действие"),
                        (s.name(Bind::Pause), "пауза"),
                    ],
                );
                p.spawn(text_center("Геймпад: стик — бегать, A — действие, X или правый курок — второе, Start — пауза.\nКлавиши меняются в настройках. В меню работает и мышь.", SMALL, INK_SOFT));
                primary_button(p, "Понятно", ());
            });
        });
}

// ================================================================= старт ночи

/// Человек из подвала, который идёт в ночь.
pub struct Human {
    pub slot: u8,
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
    pub fn start(&mut self, humans: &[Human], night: &Night, me: u8, seed: Option<u64>) {
        if let Some(seed) = seed {
            self.rng.0 = StdRng::seed_from_u64(seed);
        }
        let human_is_bot = self.cfg.autoplay && !self.cfg.monkey;
        let mut players: Vec<PlayerInfo> = humans
            .iter()
            .enumerate()
            .map(|(i, h)| PlayerInfo {
                name: h.name.clone(),
                character: h.character,
                hat: h.hat,
                is_bot: human_is_bot,
                caps: 0,
                mess: 0,
                color: palette::player_color(i),
                slot: Some(h.slot),
                you: h.slot == me && !human_is_bot,
            })
            .collect();
        // боты — зверьки, которых не выбрали люди
        let mut chars: Vec<usize> = (0..CHARACTERS.len()).filter(|c| !humans.iter().any(|h| h.character == *c)).collect();
        if chars.is_empty() {
            chars = (0..CHARACTERS.len()).collect();
        }
        self.rng.shuffle(&mut chars);
        for k in 0..night.bots_for(humans.len()) {
            let i = players.len();
            let c = chars[k % chars.len()];
            players.push(PlayerInfo {
                name: CHARACTERS[c].name.to_string(),
                character: c,
                hat: self.rng.int(0, HATS.len() as i32) as usize,
                is_bot: true,
                caps: 0,
                mess: 0,
                color: palette::player_color(i),
                slot: None,
                you: false,
            });
        }
        let n = players.len();
        let base = match night.difficulty {
            0 => 0.35,
            2 => 0.85,
            _ => 0.6,
        };
        self.skill.skill = (0..n).map(|_| (base + self.rng.range(-0.1, 0.1)).clamp(0.1, 1.0)).collect();
        self.roster.players = players;
        self.effects.0 = vec![PlayerEffects::default(); n];
        self.intents.0 = vec![Intent::default(); n];
        self.pranks.0.clear();
        // часы прошлой ночи (у пришедшего позже их нет) входят в сверку по сети: обнуляем у всех
        *self.clock = RoundClock::default();
        let total = night.rounds.max(1) as usize;
        // мини-игры выбирают голосованием перед каждым испытанием; `--game` — для проверок, без голосования
        let schedule: Vec<Game> = self.cfg.only_game.map(|g| vec![g; total]).unwrap_or_default();
        let played = self.mstate.matches_played;
        *self.mstate = MatchState { schedule, total, repeats: night.repeats.max(1) as usize, matches_played: played, ..default() };
        info!("Новый матч: {} игроков ({} людей), {} испытаний по {} раунда", n, humans.len(), total, self.mstate.repeats);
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
    let is_bot = cfg.autoplay && !cfg.monkey;
    for p in &sim.players {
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
            effects.0.push(PlayerEffects::default());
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
    mstate.bonus.resize(n, 0);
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
    fn waiting_line(&self, roster: &Roster) -> String {
        let (r, n) = self.count(roster);
        if self.sent && n > 1 { format!("ждём остальных: готовы {r} из {n}") } else { String::new() }
    }
}

// ================================================================= голосование за мини-игру

/// Сколько мини-игр на выбор.
const VOTE_OPTS: usize = 3;
/// С такой вероятностью бот голосует так же, как люди (большинство людей).
const BOT_FOLLOW: f32 = 0.75;

#[derive(Resource, Default, Clone)]
struct VoteUi {
    options: Vec<Game>,
    /// Голос каждого игрока: номер варианта.
    votes: Vec<Option<usize>>,
    /// Свой голос уже отправлен.
    sent: bool,
    winner: Option<usize>,
}

/// Квадратик цвета игрока `.1` под вариантом `.0`: виден, когда тот за него проголосовал.
#[derive(Component, Clone)]
struct VoteMark(usize, usize);
#[derive(Component, Clone)]
struct VoteFooter;

/// Варианты: ещё не игранные этой ночью, вперемешку. Кончились — снова все.
fn vote_options(played: &[Game], rng: &mut GameRng) -> Vec<Game> {
    let mut pool: Vec<Game> = Game::ALL.iter().copied().filter(|g| !played.contains(g)).collect();
    if pool.is_empty() {
        pool = Game::ALL.to_vec();
    }
    rng.shuffle(&mut pool);
    pool.truncate(VOTE_OPTS);
    pool
}

/// Голоса людей уже в `votes`. Боты голосуют как большинство людей (`BOT_FOLLOW`), иначе за другой
/// вариант; не голосовал никто из людей — за случайный. Победитель — больше голосов, ничья — жребий.
fn resolve_vote(votes: &mut [Option<usize>], bots: &[bool], opts: usize, rng: &mut GameRng) -> usize {
    let top = |votes: &[Option<usize>], rng: &mut GameRng| -> Option<usize> {
        let mut c = vec![0u32; opts];
        for &v in votes.iter().flatten() {
            c[v] += 1;
        }
        let best = *c.iter().max()?;
        let tied: Vec<usize> = (0..opts).filter(|&k| c[k] == best && best > 0).collect();
        rng.pick(&tied)
    };
    let lead = top(votes, rng).unwrap_or_else(|| rng.int(0, opts as i32) as usize);
    for (v, &bot) in votes.iter_mut().zip(bots) {
        if bot {
            let other = (lead + 1 + rng.int(0, opts as i32 - 1) as usize) % opts;
            *v = Some(if opts < 2 || rng.chance(BOT_FOLLOW) { lead } else { other });
        }
    }
    top(votes, rng).unwrap_or(lead)
}

#[allow(clippy::too_many_arguments)]
fn enter_vote(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mstate: Res<MatchState>, cfg: Res<Config>, mut rng: ResMut<GameRng>, mut ui: ResMut<VoteUi>, mut sel: ResMut<Sel>) {
    let scope = DespawnOnExit(AppState::Vote);
    let n = roster.len();
    let options = vote_options(&mstate.schedule, &mut rng);
    *ui = VoteUi { votes: vec![None; n], options, ..default() };
    sel.0 = 0;
    scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    for i in 0..n {
        let x = -140.0 + 280.0 * (i as f32 + 0.5) / n as f32;
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, -70.0));
        commands.entity(e).insert(scope.clone());
    }
    commands.spawn((root_center(), scope.clone())).with_children(|p| {
        p.spawn(panel(960.0)).with_children(|p| {
            tape(p);
            p.spawn(Node { justify_content: JustifyContent::Center, ..hbox(8.0) }).with_children(|p| {
                if mstate.is_final() {
                    stamp(p, "РАССВЕТ · крышечки ×2", STAMP);
                } else {
                    stamp(p, format!("Испытание {} из {}", mstate.round + 1, mstate.total), INK_SOFT);
                }
            });
            p.spawn(title("Во что играем?", 48.0));
            p.spawn(Node { justify_content: JustifyContent::Center, align_items: AlignItems::Stretch, ..hbox(12.0) }).with_children(|p| {
                for (k, g) in ui.options.iter().enumerate() {
                    let info = g.info();
                    p.spawn((
                        Node { width: Val::Px(280.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), padding: UiRect::all(Val::Px(10.0)), border: UiRect::all(Val::Px(2.0)), ..default() },
                        BackgroundColor(Color::NONE),
                        BorderColor::all(INK),
                        Row(k),
                        Hot(k, Act::Ok),
                    ))
                    .with_children(|p| {
                        p.spawn((text_center(info.title, 32.0, INK), RowText(k, false)));
                        p.spawn((text_center(info.mode.label(), SMALL, INK), RowText(k, true)));
                        p.spawn((text(info.rules, SMALL, INK), RowText(k, true)));
                        p.spawn(grow());
                        p.spawn(Node { flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, min_height: Val::Px(16.0), ..hbox(4.0) }).with_children(|p| {
                            for (i, pl) in roster.players.iter().enumerate() {
                                p.spawn((swatch(pl.color), VoteMark(k, i))).insert(Node { width: Val::Px(14.0), height: Val::Px(14.0), border: UiRect::all(Val::Px(2.0)), display: Display::None, ..default() });
                            }
                        });
                    });
                }
            });
            p.spawn((text_center("", SMALL, INK_SOFT), VoteFooter));
        });
    });
    commands.spawn((StateTimer(if cfg.monkey { 3.0 } else if cfg.autoplay { 0.3 } else { 20.0 }), scope));
}

#[allow(clippy::too_many_arguments)]
fn vote_update(
    (input, paused, net, cfg, tick): (Res<MenuInput>, Res<Paused>, Res<Net>, Res<Config>, Res<TickIn>),
    roster: Res<Roster>,
    mut ui: ResMut<VoteUi>,
    mut out: ResMut<Outbox>,
    mut sel: ResMut<Sel>,
    mut rng: ResMut<GameRng>,
    mut mstate: ResMut<MatchState>,
    mut timer: Query<&mut StateTimer>,
    mut marks: Query<(&VoteMark, &mut Node)>,
    mut footer: Query<&mut Text, With<VoteFooter>>,
    mut next: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<Sfx>,
) {
    // без сети пауза замораживает голосование; по сети игра идёт дальше
    if paused.0 && !net.online {
        return;
    }
    let opts = ui.options.len();
    for (s, c) in &tick.cmds {
        let (&Cmd::Vote { pick }, Some(i)) = (c, roster.index_of(*s)) else { continue };
        if ui.winner.is_none() && (pick as usize) < opts && ui.votes.get(i) == Some(&None) {
            ui.votes[i] = Some(pick as usize);
            sfx.write(Sfx::Click);
        }
    }
    let me = roster.me();
    if ui.winner.is_none() && !paused.0 && me.is_some() && !ui.sent {
        if input.left {
            sel.0 = (sel.0 + opts - 1) % opts;
            sfx.write(Sfx::Click);
        }
        if input.right {
            sel.0 = (sel.0 + 1) % opts;
            sfx.write(Sfx::Click);
        }
        if input.confirm && sel.0 < opts {
            ui.sent = true;
            out.0.push(Cmd::Vote { pick: sel.0 as u8 });
            sfx.write(Sfx::Go);
        }
    }
    let Ok(mut t) = timer.single_mut() else { return };
    let humans: Vec<usize> = roster.ids().filter(|&i| !roster.players[i].is_bot).collect();
    let voted = humans.iter().filter(|&&i| ui.votes[i].is_some()).count();
    match ui.winner {
        None if voted == humans.len() || t.0 <= 0.0 => {
            let bots: Vec<bool> = roster.players.iter().map(|p| p.is_bot).collect();
            let w = resolve_vote(&mut ui.votes, &bots, opts, &mut rng);
            ui.winner = Some(w);
            sel.0 = w;
            t.0 = if cfg.autoplay { 0.3 } else { 2.5 };
            if !crate::net::shadow::active() {
                info!("Голосование: {:?} голоса {:?} → {:?}", ui.options, ui.votes, ui.options[w]);
            }
            sfx.write(Sfx::Win);
        }
        Some(w) if t.0 <= 0.0 => {
            mstate.schedule.push(ui.options[w]);
            next.set(AppState::Intro);
            return;
        }
        _ => {}
    }
    for (m, mut node) in &mut marks {
        let on = ui.votes.get(m.1).copied().flatten() == Some(m.0);
        node.display = if on { Display::Flex } else { Display::None };
    }
    let left = t.0.ceil().max(0.0) as i32;
    let s = match ui.winner {
        Some(w) => format!("Играем: {}!", ui.options[w].info().title),
        None if ui.sent => format!("Голос принят. Ждём остальных: {voted} из {} · {left}", humans.len()),
        None if me.is_some() => format!("←→ выбрать · Пробел, Enter или клик — голос · осталось {left}"),
        None => String::new(),
    };
    if let Ok(mut f) = footer.single_mut() {
        if f.0 != s {
            f.0 = s;
        }
    }
}

// ================================================================= карточка перед раундом

#[allow(clippy::too_many_arguments)]
fn enter_intro(
    mut commands: Commands,
    art: Res<Art>,
    settings: Res<Settings>,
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
    let info = g.info();
    let n = roster.len();
    game.set(g);
    hud.0.clear();
    *clock = RoundClock { elapsed: 0.0, limit: info.limit, round: mstate.round, total_rounds: mstate.total, is_final: mstate.is_final() };
    if mstate.sub == 0 {
        // новое испытание: очки серии с нуля, подлянки из ларька действуют всю серию
        mstate.points = vec![0; n];
        mstate.bonus = vec![0; n];
        mstate.sub_places.clear();
        mstate.pranks = pending.0.drain(..).collect();
    }
    for e in effects.0.iter_mut() {
        *e = PlayerEffects::default();
    }
    let mut notes = Vec::new();
    for &(buyer, item, target) in &mstate.pranks {
        let bn = roster.players[buyer].name.clone();
        let tn = roster.players.get(target).map(|p| p.name.clone()).unwrap_or_default();
        match item {
            ShopItem::Banana => {
                if let Some(e) = effects.0.get_mut(target) {
                    e.banana_at = Some(rng.range(4.0, (info.limit * 0.6).max(6.0)));
                }
                notes.push(format!("{bn} подложил кожуру: {tn}"));
            }
            ShopItem::Bucket => {
                if let Some(e) = effects.0.get_mut(target) {
                    e.bucket = 5.0;
                }
                notes.push(format!("{bn} надел ведро на {tn}"));
            }
            ShopItem::Energy => {
                if let Some(e) = effects.0.get_mut(buyer) {
                    e.speed = 1.25;
                }
                notes.push(format!("{bn} выпил «Бодрячок»"));
            }
            ShopItem::Steal => {}
        }
    }
    let scope = DespawnOnExit(AppState::Intro);
    let first = mstate.sub == 0;
    let series = if mstate.repeats > 1 { format!("Раунд {} из {}", mstate.sub + 1, mstate.repeats) } else { String::new() };
    commands.spawn((root_center(), scope.clone(), GlobalZIndex(5), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)))).with_children(|p| {
        p.spawn(panel(if first { 820.0 } else { 640.0 })).with_children(|p| {
            tape(p);
            p.spawn(Node { justify_content: JustifyContent::Center, ..hbox(8.0) }).with_children(|p| {
                if mstate.is_final() {
                    stamp(p, "РАССВЕТ · крышечки ×2", STAMP);
                } else {
                    stamp(p, format!("Испытание {} из {}", mstate.round + 1, mstate.total), INK_SOFT);
                }
                if !series.is_empty() {
                    stamp(p, series.clone(), INK);
                }
                stamp(p, info.mode.label(), mode_color(info.mode));
            });
            p.spawn(title(info.title, 48.0));
            if first {
                p.spawn(text_center(info.rules, SMALL, INK));
                p.spawn(rule());
                controls_list(p, &info, &settings);
                p.spawn(rule());
                p.spawn(text_center(format!("☠ Последнего ждёт беда: {}", info.fail), SMALL, STAMP));
                if mstate.repeats > 1 {
                    p.spawn(text_center(format!("{} {} подряд: в каждом очки за место, итог по сумме.", mstate.repeats, plural(mstate.repeats, "раунд", "раунда", "раундов")), SMALL, INK_SOFT));
                }
            } else {
                // счёт серии после прошлого раунда
                p.spawn(text_center(format!("Счёт серии после раунда {}", mstate.sub), SMALL, INK_SOFT));
                let mut order: Vec<usize> = (0..n).collect();
                order.sort_by_key(|&i| -mstate.points[i]);
                let last = mstate.sub_places.last().cloned().unwrap_or_default();
                for &i in &order {
                    let place = mstate.points.iter().filter(|&&x| x > mstate.points[i]).count();
                    let got = last.get(i).map(|&pl| n as i32 - 1 - pl as i32).unwrap_or(0).max(0);
                    let pts = mstate.points[i];
                    player_row(p, &art, roster.len(), &roster.players[i], place, &[], |p| {
                        p.spawn(text(format!("+{got}"), SMALL, if got > 0 { INK_GREEN } else { INK_SOFT }));
                        p.spawn((text(format!("{pts} {}", plural(pts.unsigned_abs() as usize, "очко", "очка", "очков")), SMALL, INK), TextLayout::justify(Justify::Right), Node { width: Val::Px(96.0), ..default() }));
                    });
                }
            }
            if !notes.is_empty() {
                p.spawn(text_center(format!("Подлянки из ларька: {}", notes.join(", ")), SMALL, STAMP));
            }
            p.spawn(gap(4.0));
            primary_button(p, if first { "Готов!" } else { "Поехали!" }, IntroButton);
            p.spawn((text_center("", SMALL, INK_SOFT), IntroAfk));
        });
    });
    // на правила — сколько хочешь (30 с — страховка от ушедшего за чаем); между раундами — 8 с
    let wait = if first { 30.0 } else { 8.0 };
    commands.spawn((StateTimer(wait), IntroReady(false), scope));
}

#[allow(clippy::too_many_arguments)]
fn intro_update(
    input: Res<MenuInput>,
    paused: Res<Paused>,
    net: Res<Net>,
    cfg: Res<Config>,
    tick: Res<TickIn>,
    roster: Res<Roster>,
    mut ready: ResMut<Ready>,
    mut out: ResMut<Outbox>,
    mut timer: Query<(&mut StateTimer, &mut IntroReady)>,
    mut btn: Query<&mut Text, (With<IntroButton>, Without<IntroAfk>)>,
    mut afk: Query<&mut Text, (With<IntroAfk>, Without<IntroButton>)>,
    mut next: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<Sfx>,
    mut last_sec: Local<i32>,
) {
    // без сети пауза замораживает карточку; по сети игра идёт дальше
    if paused.0 && !net.online {
        return;
    }
    ready.collect(&tick, &roster);
    if input.confirm && !paused.0 {
        ready.send(&mut out);
    }
    let Ok((mut t, mut counting)) = timer.single_mut() else { return };
    if !counting.0 && (cfg.autoplay || ready.all(&roster) || t.0 <= 0.0) {
        counting.0 = true;
        t.0 = if cfg.autoplay { 1.0 } else { 3.0 };
        *last_sec = 0;
    }
    if !counting.0 {
        if let Ok(mut a) = afk.single_mut() {
            let wait = ready.waiting_line(&roster);
            let s = if !wait.is_empty() {
                format!("{wait} · само начнётся через {}", t.0.ceil() as i32)
            } else if t.0 < 10.0 {
                format!("само начнётся через {}", t.0.ceil() as i32)
            } else {
                "Пробел, Enter или клик — и поехали".to_string()
            };
            if a.0 != s {
                a.0 = s;
            }
        }
        return;
    }
    let sec = t.0.ceil() as i32;
    if let Ok(mut b) = btn.single_mut() {
        b.0 = format!("{}…", sec.max(1));
    }
    if let Ok(mut a) = afk.single_mut() {
        a.0.clear();
    }
    if sec != *last_sec && (1..=3).contains(&sec) {
        sfx.write(Sfx::Beep);
    }
    *last_sec = sec;
    if t.0 <= 0.0 {
        sfx.write(Sfx::Go);
        next.set(AppState::MiniGame);
    }
}

// ================================================================= идёт раунд: HUD

/// HUD: голые надписи по углам, без плашек. Сверху — что за игра, время с полоской, счёт мини-игры;
/// слева снизу — клавиши этой мини-игры.
fn enter_minigame(mut commands: Commands, mstate: Res<MatchState>, settings: Res<Settings>) {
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
    if mstate.repeats > 1 {
        sub.push_str(&format!("раунд {}/{} · ", mstate.sub + 1, mstate.repeats));
    }
    sub.push_str(&format!("испытание {}/{}", mstate.round + 1, mstate.total));
    // слева сверху: название и где мы
    commands.spawn((abs(Some(16.0), None, Some(10.0), None), scope.clone())).with_children(|p| {
        p.spawn(hud_text(info.title, 32.0, HUD_TEXT));
        p.spawn(hbox(8.0)).with_children(|p| {
            p.spawn(hud_text(sub, SMALL, HUD_TEXT));
            if mstate.is_final() {
                p.spawn(hud_text("×2", SMALL, HUD_BAD));
            }
        });
    });
    // по центру: время и полоска
    commands
        .spawn((Node { width: Val::Percent(100.0), align_items: AlignItems::Center, ..abs(Some(0.0), None, Some(6.0), None) }, scope.clone()))
        .with_children(|p| {
            p.spawn((hud_text("", 48.0, HUD_TEXT), HudTimer));
            p.spawn((Node { width: Val::Px(160.0), height: Val::Px(10.0), border: UiRect::all(Val::Px(2.0)), ..default() }, BackgroundColor(INK), BorderColor::all(INK)))
                .with_child((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(HUD_ACCENT), HudBar));
        });
    // справа сверху: счёт мини-игры
    commands
        .spawn((abs(None, Some(16.0), Some(14.0), None), scope.clone()))
        .with_child((hud_text("", SMALL, HUD_TEXT), TextLayout::justify(Justify::Right), HudRight));
    // слева снизу: клавиши
    commands.spawn((abs(Some(16.0), None, None, Some(14.0)), scope)).with_children(|p| {
        let mut rows: Vec<(String, &str)> = info.controls.iter().map(|(c, w)| (settings.ctl(*c), *w)).collect();
        rows.push((settings.name(Bind::Pause), "пауза"));
        for (k, what) in rows {
            p.spawn(hbox(8.0)).with_children(|p| {
                keycap(p, k);
                p.spawn(hud_text(what, SMALL, HUD_TEXT));
            });
        }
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
    if let Ok((mut t, mut c)) = timer.single_mut() {
        t.0 = left.to_string();
        c.0 = if hurry { HUD_BAD } else { HUD_TEXT };
    }
    if let Ok((mut n, mut bg)) = bar.single_mut() {
        n.width = Val::Percent(100.0 * clock.left() / clock.limit.max(0.001));
        bg.0 = if hurry { HUD_BAD } else { HUD_ACCENT };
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
    mstate.bonus.resize(n, 0);
    // очки раунда: n−1−место («спортивные» места, ничьи делят место)
    for i in 0..n {
        mstate.points[i] += (n as i32 - 1 - r.places[i] as i32).max(0);
    }
    for (p, b) in &r.bonus {
        if *p < n {
            mstate.bonus[*p] += *b;
        }
    }
    mstate.sub_places.push(r.places.clone());
    if !crate::net::shadow::active() {
        info!("Раунд {} ({:?}) раунд серии {}/{} за {:.0} из {:.0} с места {:?}", mstate.round + 1, mstate.current(), mstate.sub + 1, mstate.repeats, clock.elapsed, clock.limit, r.places);
    }
    game.set(Game::None);
    if mstate.sub + 1 < mstate.repeats {
        // следующий раунд серии: та же мини-игра заново
        mstate.sub += 1;
        sfx.write(Sfx::Whoosh);
        next.set(AppState::Intro);
        return;
    }
    mstate.sub = 0;
    // итог серии: место по сумме очков
    let places: Vec<u32> = (0..n).map(|i| mstate.points.iter().filter(|&&x| x > mstate.points[i]).count() as u32).collect();
    let worst = *places.iter().max().unwrap_or(&0);
    let all_tied = places.iter().all(|&p| p == worst);
    let mult = if mstate.is_final() { 2 } else { 1 };
    let mut gained = vec![0i32; n];
    let mut losers = vec![];
    // бонус за предательство усредняем по раундам: серия — один результат, а не три
    let reps = mstate.repeats as i32;
    let bonus: Vec<i32> = mstate.bonus.iter().map(|&b| (b + reps - 1).div_euclid(reps).max(0)).collect();
    for i in 0..n {
        let place = places[i];
        let base = if all_tied { 1 } else if place == worst { 0 } else { (n as i32 - 1 - place as i32).max(1) };
        gained[i] = base * mult + bonus[i];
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
    mstate.last = Some(RoundSummary { game: Some(mstate.current()), places, gained, bonus, losers, note: r.note.clone(), forced });
    sfx.write(Sfx::Fail);
    next.set(AppState::Results);
}

/// Пауза. Без сети время стоит; по сети паузы нет — это просто меню поверх игры.
#[allow(clippy::too_many_arguments)]
fn pause_update(
    mut commands: Commands,
    cfg: Res<Config>,
    input: Res<MenuInput>,
    settings: Res<Settings>,
    mut sui: ResMut<SettingsUi>,
    board: Res<BoardUi>,
    mstate: Res<MatchState>,
    state: Res<State<AppState>>,
    mut net: ResMut<Net>,
    mut sel: ResMut<Sel>,
    mut paused: ResMut<Paused>,
    mut time: ResMut<Time<Virtual>>,
    roots: Query<Entity, With<PauseRoot>>,
    mut next: ResMut<NextState<AppState>>,
    mut game: ResMut<NextState<Game>>,
    mut sfx: MessageWriter<Sfx>,
) {
    if cfg.autoplay || sui.open || board.open {
        return;
    }
    let online = net.online;
    let toggle = input.pause;
    if !paused.0 {
        if toggle {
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
                p.spawn(panel(720.0)).with_children(|p| {
                    tape(p);
                    p.spawn(title(if online { "Меню" } else { "Пауза" }, 48.0));
                    if lobby {
                        p.spawn(text_center("Подвал", 32.0, INK));
                        p.spawn(text_center("Ночь начнётся, когда все встанут у двери во двор.", SMALL, INK_SOFT));
                    } else if vote {
                        p.spawn(text_center("Голосование", 32.0, INK));
                        p.spawn(text_center("Выбираем, во что играть в следующем испытании.", SMALL, INK_SOFT));
                    } else {
                        p.spawn(text_center(info.title, 32.0, INK));
                        p.spawn(text_center(info.rules, SMALL, INK_SOFT));
                        controls_list(p, &info, &settings);
                    }
                    if online {
                        p.spawn(text_center("По сети паузы нет: игра идёт дальше, твой зверёк стоит.", SMALL, STAMP));
                    }
                    p.spawn(rule());
                    row_button(p, 0, "Продолжить", 32.0, INK);
                    // 16 — родной размер Unifont: мельче выход из подвала просто не замечали
                    row_button(p, 1, "Настройки", 16.0, Color::NONE);
                    row_button(p, 2, if online { "Выйти из подвала" } else { "Выйти в меню" }, 16.0, Color::NONE);
                });
            });
        }
        return;
    }
    if input.up {
        sel.0 = (sel.0 + 2) % 3;
        sfx.write(Sfx::Click);
    }
    if input.down {
        sel.0 = (sel.0 + 1) % 3;
        sfx.write(Sfx::Click);
    }
    if input.confirm && sel.0 == 1 {
        open_settings(&mut commands, &mut sui, &mut sel);
        return;
    }
    let quit = input.quit || (input.confirm && sel.0 == 2);
    let resume = toggle || (input.confirm && sel.0 == 0);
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

fn standings(roster: &Roster) -> Vec<usize> {
    let mut v: Vec<usize> = roster.ids().collect();
    v.sort_by_key(|&i| -roster.players[i].caps);
    v
}

fn enter_results(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mstate: Res<MatchState>, cfg: Res<Config>, mut ready: ResMut<Ready>) {
    ready.reset(roster.len());
    let scope = DespawnOnExit(AppState::Results);
    scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    let Some(sum) = mstate.last.clone() else { return };
    let n = roster.len();
    // зверьки в ряд по местам, ниже таблицы
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| sum.places[i]);
    for (k, &i) in order.iter().enumerate() {
        let x = -140.0 + 280.0 * (k as f32 + 0.5) / n as f32;
        let loser = sum.losers.contains(&i);
        let y = if loser { -76.0 } else { -64.0 };
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, y));
        commands.entity(e).insert(scope.clone());
        let anim = if loser { Anim::Fail } else if sum.places[i] == 0 { Anim::Win } else { Anim::Idle };
        commands.entity(e).entry::<Critter>().and_modify(move |mut c| c.anim = anim);
    }
    let info = sum.game.unwrap_or(Game::None).info();
    let loser_line = if sum.losers.is_empty() {
        "Все справились одинаково, беды не случилось.".to_string()
    } else {
        let names: Vec<String> = sum.losers.iter().map(|&l| roster.players[l].name.clone()).collect();
        format!("☠ Беда! {} {}", names.join(" и "), info.fail)
    };
    let series = mstate.sub_places.len() > 1;
    commands
        .spawn((
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::top(Val::Px(18.0)), ..default() },
            scope.clone(),
        ))
        .with_children(|p| {
            p.spawn(panel(760.0)).with_children(|p| {
                tape(p);
                p.spawn(Node { justify_content: JustifyContent::Center, ..hbox(12.0) }).with_children(|p| {
                    p.spawn(title(format!("Итоги · {}", info.title), 32.0));
                    if mstate.is_final() {
                        stamp(p, "×2", STAMP);
                    }
                });
                if let Some(note) = &sum.note {
                    p.spawn(text_center(note.clone(), SMALL, INK_BLUE));
                }
                if series {
                    p.spawn(text_center("места по раундам · очки серии · крышечки", SMALL, INK_SOFT));
                }
                for &i in &order {
                    let pl = &roster.players[i];
                    let loser = sum.losers.contains(&i);
                    let tags: &[(&str, Color)] = if loser { &[("беда", STAMP)] } else { &[] };
                    let (g, b, caps) = (sum.gained[i], sum.bonus.get(i).copied().unwrap_or(0), pl.caps);
                    let by_round: Vec<String> = mstate.sub_places.iter().map(|pl| (pl[i] + 1).to_string()).collect();
                    let pts = mstate.points.get(i).copied().unwrap_or(0);
                    player_row(p, &art, roster.len(), pl, sum.places[i] as usize, tags, |p| {
                        if b > 0 {
                            p.spawn(text(format!("+{b} за предательство"), SMALL, INK_BLUE));
                        }
                        if series {
                            p.spawn(text(by_round.join(" · "), SMALL, INK_SOFT));
                            p.spawn((text(pts.to_string(), SMALL, INK), TextLayout::justify(Justify::Right), Node { width: Val::Px(32.0), ..default() }));
                        }
                        p.spawn((text(format!("+{g}"), SMALL, if g > 0 { INK_GREEN } else { INK_SOFT }), TextLayout::justify(Justify::Right), Node { width: Val::Px(40.0), ..default() }));
                        caps_label(p, &art, caps);
                    });
                }
                p.spawn(text_center(loser_line, SMALL, STAMP));
                primary_button(p, "", ResultsButton);
            });
        });
    commands.spawn((StateTimer(if cfg.autoplay { 0.8 } else { 15.0 }), scope));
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
    mut btn: Query<&mut Text, With<ResultsButton>>,
    mut mstate: ResMut<MatchState>,
    mut next: ResMut<NextState<AppState>>,
    real: Res<Time<Real>>,
) {
    ready.shown += real.delta_secs();
    ready.collect(&tick, &roster);
    if input.confirm && ready.shown > 1.0 {
        ready.send(&mut out);
    }
    let left = timer.iter().map(|t| t.0).next().unwrap_or(0.0);
    if let Ok(mut t) = btn.single_mut() {
        let base = if mstate.is_final() { "К пьедесталу ▶" } else { "В ларёк ▶" };
        let wait = ready.waiting_line(&roster);
        let s = if wait.is_empty() { format!("{base} {}", left.ceil().max(0.0) as i32) } else { format!("{} · {wait}", left.ceil().max(0.0) as i32) };
        if t.0 != s {
            t.0 = s;
        }
    }
    let done = left <= 0.0 || (!cfg.autoplay && ready.all(&roster));
    if !done {
        return;
    }
    if mstate.is_final() {
        next.set(AppState::Podium);
    } else {
        mstate.round += 1;
        next.set(AppState::Shop);
    }
}

// ================================================================= ларёк

/// Строка «Уйти из ларька» идёт после товаров.
const SHOP_LEAVE: usize = ShopItem::ALL.len();

#[derive(Resource, Default, Clone)]
struct ShopUi {
    target: usize,
    log: Vec<String>,
    /// Уже купил в этот визит (одна покупка за визит).
    used: Vec<bool>,
    /// Был последним в прошлом испытании: первая подлянка даром.
    free: Vec<bool>,
    /// Реплика продавца на последнее действие человека.
    msg: String,
}

impl ShopUi {
    fn price(&self, buyer: usize, item: ShopItem) -> i32 {
        if self.free.get(buyer).copied().unwrap_or(false) { 0 } else { item.price() }
    }
}

#[derive(Component, Clone)]
struct ShopCaps;
#[derive(Component, Clone)]
struct ShopPrice(usize);
#[derive(Component, Clone)]
struct ShopName(usize);
#[derive(Component, Clone)]
struct ShopChip(usize);
#[derive(Component, Clone)]
struct ShopChipText(usize);
#[derive(Component, Clone)]
struct ShopTargetLabel;
#[derive(Component, Clone)]
struct ShopLog;
#[derive(Component, Clone)]
struct ShopFooter;
#[derive(Component, Clone)]
struct ShopBanner;

#[allow(clippy::too_many_arguments)]
fn enter_shop(
    mut commands: Commands,
    art: Res<Art>,
    mut roster: ResMut<Roster>,
    mut pranks: ResMut<PendingPranks>,
    mut rng: ResMut<GameRng>,
    skill: Res<BotSkill>,
    mstate: Res<MatchState>,
    mut ui: ResMut<ShopUi>,
    mut sel: ResMut<Sel>,
    mut ready: ResMut<Ready>,
    cfg: Res<Config>,
) {
    let scope = DespawnOnExit(AppState::Shop);
    let n = roster.len();
    ready.reset(n);
    let human = roster.me();
    let losers = mstate.last.as_ref().map(|s| s.losers.clone()).unwrap_or_default();
    let free: Vec<bool> = (0..n).map(|i| losers.contains(&i)).collect();
    let lead = standings(&roster);
    let first_target = lead.iter().copied().find(|&t| Some(t) != human).unwrap_or(0);
    *ui = ShopUi { target: first_target, log: vec![], used: vec![false; n], free, msg: String::new() };
    sel.0 = 0;
    // ларёк
    scenery::sky(&mut commands, scope.clone(), 320.0, 110.0, &[palette::NIGHT, palette::DUSK, palette::PLUM], 0.0);
    scenery::stars(&mut commands, scope.clone(), 3, 30, 50.0, 0.1);
    scenery::rect(&mut commands, scope.clone(), 0.0, 110.0, 320.0, 70.0, palette::ASPHALT, 0.2);
    scenery::rect(&mut commands, scope.clone(), 180.0, 30.0, 120.0, 82.0, palette::BIN_GREEN, 1.0);
    scenery::rect(&mut commands, scope.clone(), 176.0, 24.0, 128.0, 8.0, palette::RED, 1.1);
    for i in 0..8 {
        scenery::rect(&mut commands, scope.clone(), 176.0 + i as f32 * 16.0, 32.0, 8.0, 6.0, palette::CREAM, 1.1);
    }
    scenery::rect(&mut commands, scope.clone(), 196.0, 46.0, 88.0, 40.0, palette::LAMP, 1.2);
    scenery::rect(&mut commands, scope.clone(), 198.0, 48.0, 84.0, 36.0, Color::srgb(0.96, 0.8, 0.45), 1.21);
    for (k, img) in [art.banana.clone(), art.bucket.clone(), art.can.clone(), art.cap.clone()].into_iter().enumerate() {
        commands.spawn((Sprite { image: img, ..default() }, Transform::from_translation((scenery::screen_to_world(212.0 + k as f32 * 18.0, 70.0)).extend(1.3)), scope.clone()));
    }
    scenery::rect(&mut commands, scope.clone(), 180.0, 86.0, 120.0, 4.0, palette::INK, 1.25);
    // продавец — крыса в окошке
    let e = spawn_critter_look(&mut commands, &art, 2, 1, 0, None, scenery::screen_to_world(240.0, 86.0));
    commands.entity(e).insert(scope.clone()).remove::<YSort>();
    commands.entity(e).entry::<Transform>().and_modify(|mut t| t.translation.z = 1.22);
    // покупатели — у ларька, справа от панели
    for i in 0..n {
        let x = 10.0 + i as f32 * 19.0;
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, -52.0 - (i % 2) as f32 * 10.0));
        commands.entity(e).insert(scope.clone());
    }
    // боты закупаются: по одной подлянке, проигравшие — всегда (даром же)
    for b in 0..n {
        if !roster.players[b].is_bot {
            continue;
        }
        let caps = roster.players[b].caps;
        let free = ui.free[b];
        if !free && (caps < 2 || !rng.chance(0.35 + 0.4 * skill.get(b))) {
            continue;
        }
        let affordable: Vec<ShopItem> = ShopItem::ALL.iter().copied().filter(|&it| ui.price(b, it) <= caps).collect();
        // цель — лидер (кроме себя); иногда случайный, но красть у бедного нет смысла
        let leader = lead.iter().copied().find(|&t| t != b).unwrap_or(b);
        let item = if free && roster.players[leader].caps >= STEAL { Some(ShopItem::Steal) } else { rng.pick(&affordable) };
        let Some(item) = item else { continue };
        let target = if item != ShopItem::Steal && rng.chance(0.3) { rng.int(0, n as i32) as usize } else { leader };
        let target = if target == b { leader } else { target };
        roster.players[b].caps -= ui.price(b, item);
        ui.used[b] = true;
        let line = apply_purchase(&mut roster, &mut pranks, b, item, target);
        ui.log.push(line);
    }
    let next = match mstate.current() {
        Game::None => "выберем голосованием".to_string(),
        g => g.info().title.to_string(),
    };
    let me = human.map(|h| roster.players[h].caps).unwrap_or(0);
    commands
        .spawn((
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart, padding: UiRect::axes(Val::Px(24.0), Val::Px(22.0)), ..default() },
            scope.clone(),
        ))
        .with_children(|p| {
            p.spawn(panel(640.0)).with_children(|p| {
                tape(p);
                p.spawn(hbox(10.0)).with_children(|p| {
                    p.spawn((text("Ларёк «У Сёмы»", 32.0, INK), shadow(32.0, TITLE_SHADOW)));
                    p.spawn(grow());
                    p.spawn(text("у тебя", SMALL, INK_SOFT));
                    p.spawn((text(me.to_string(), 32.0, INK), ShopCaps));
                    p.spawn(icon(art.cap.clone(), 20.0, 20.0));
                });
                p.spawn(text(format!("Дальше: {next}, {} {}. Одна покупка за визит,\nподлянка действует всё следующее испытание.", mstate.repeats, plural(mstate.repeats, "раунд", "раунда", "раундов")), SMALL, INK_SOFT));
                p.spawn((chip(MARKER, INK), ShopBanner)).with_child(text("Ты был последним — первая подлянка даром. Месть!", SMALL, INK));
                for (k, it) in ShopItem::ALL.iter().enumerate() {
                    let (img, w, h) = it.icon(&art);
                    p.spawn((Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(3.0)), ..hbox(10.0) }, BackgroundColor(Color::NONE), Row(k), Hot(k, Act::Ok))).with_children(|p| {
                        p.spawn(Node { width: Val::Px(44.0), justify_content: JustifyContent::Center, flex_shrink: 0.0, ..default() }).with_child(icon(img, w, h));
                        p.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|p| {
                            p.spawn((text(it.name(), SMALL, INK), RowText(k, false), ShopName(k)));
                            p.spawn((text(it.desc(), SMALL, INK_SOFT), RowText(k, true)));
                        });
                        p.spawn(grow());
                        // ценник
                        p.spawn(chip(MARKER, INK)).with_children(|p| {
                            p.spawn((text("", SMALL, INK), ShopPrice(k)));
                            p.spawn(icon(art.cap.clone(), 20.0, 20.0));
                        });
                    });
                }
                p.spawn(rule());
                // цель: фишки соперников, жмутся мышью или ←→
                p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(6.0), ..hbox(6.0) }).with_children(|p| {
                    p.spawn((text("Кому:", SMALL, INK), ShopTargetLabel, Node { width: Val::Px(96.0), ..default() }));
                    for i in 0..n {
                        if Some(i) == human {
                            continue;
                        }
                        let pl = &roster.players[i];
                        p.spawn((chip(Color::NONE, INK), ShopChip(i), Hot(usize::MAX, Act::Pick(i)))).with_children(|p| {
                            p.spawn(swatch(pl.color));
                            p.spawn((text("", SMALL, INK), ShopChipText(i)));
                        });
                    }
                });
                row_button(p, SHOP_LEAVE, "Уйти из ларька ▶", SMALL, INK);
                p.spawn((text("", SMALL, INK), ShopLog));
                p.spawn((text_center("", SMALL, INK_SOFT), ShopFooter));
            });
        });
    commands.spawn((StateTimer(if cfg.autoplay { 0.5 } else { 45.0 }), scope));
}

fn apply_purchase(roster: &mut Roster, pranks: &mut PendingPranks, buyer: usize, item: ShopItem, target: usize) -> String {
    let bn = roster.players[buyer].name.clone();
    let tn = roster.players[target].name.clone();
    if item == ShopItem::Steal {
        let take = roster.players[target].caps.min(STEAL);
        roster.players[target].caps -= take;
        roster.players[buyer].caps += take;
        let w = plural(take as usize, "крышечку", "крышечки", "крышечек");
        format!("{bn} стырил {take} {w} у {tn}")
    } else {
        pranks.0.push((buyer, item, target));
        if item.targeted() { format!("{bn} купил «{}» для {tn}", item.name()) } else { format!("{bn} купил «{}»", item.name()) }
    }
}

/// Покупка из такта: проверки те же у всех, ответ продавца — тому, кто покупал.
fn try_buy(roster: &mut Roster, pranks: &mut PendingPranks, ui: &mut ShopUi, b: usize, item: u8, target: u8) -> Option<String> {
    let item = *ShopItem::ALL.get(item as usize)?;
    if ui.used.get(b).copied().unwrap_or(true) {
        return Some("Сёма: «Одна штука в руки! Приходи после испытания»".into());
    }
    let price = ui.price(b, item);
    if roster.players[b].caps < price {
        return Some("Сёма: «Крышечек не хватает, дружок»".into());
    }
    let t = if item.targeted() { target as usize } else { b };
    if t >= roster.len() || (item.targeted() && t == b) {
        return Some("Сёма: «Кому-кому?»".into());
    }
    roster.players[b].caps -= price;
    ui.used[b] = true;
    Some(apply_purchase(roster, pranks, b, item, t))
}

#[allow(clippy::too_many_arguments)]
fn shop_update(
    (input, cfg, tick, mstate): (Res<MenuInput>, Res<Config>, Res<TickIn>, Res<MatchState>),
    mut roster: ResMut<Roster>,
    mut pranks: ResMut<PendingPranks>,
    mut ui: ResMut<ShopUi>,
    mut ready: ResMut<Ready>,
    mut out: ResMut<Outbox>,
    mut sel: ResMut<Sel>,
    timer: Query<&StateTimer>,
    mut texts: Query<(&mut Text, Option<&ShopCaps>, Option<&ShopPrice>, Option<&ShopChipText>, Option<&ShopLog>, Option<&ShopFooter>, Option<&ShopTargetLabel>)>,
    mut names: Query<(&ShopName, &mut RowText)>,
    mut chips: Query<(&ShopChip, &mut BackgroundColor)>,
    mut banner: Query<&mut Node, With<ShopBanner>>,
    mut next: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<Sfx>,
    real: Res<Time<Real>>,
) {
    ready.shown += real.delta_secs();
    ready.collect(&tick, &roster);
    let n = roster.len();
    let human = roster.me();
    // покупки этого такта (свои и чужие)
    for (s, c) in &tick.cmds {
        let (&Cmd::Buy { item, target }, Some(b)) = (c, roster.index_of(*s)) else { continue };
        let Some(msg) = try_buy(&mut roster, &mut pranks, &mut ui, b, item, target) else { continue };
        if Some(b) == human {
            let ok = ui.used[b] && !msg.starts_with("Сёма");
            sfx.write(if ok { Sfx::Coin } else { Sfx::Hit });
            if ok {
                sel.0 = SHOP_LEAVE;
            }
            ui.msg = msg;
        } else if !msg.starts_with("Сёма") {
            ui.log.push(msg);
        }
    }
    let left = timer.iter().map(|t| t.0).next().unwrap_or(0.0);
    let rows = SHOP_LEAVE + 1;
    if let Some(h) = human {
        sel.0 = sel.0.min(rows - 1);
        if input.up {
            sel.0 = (sel.0 + rows - 1) % rows;
            sfx.write(Sfx::Click);
        }
        if input.down {
            sel.0 = (sel.0 + 1) % rows;
            sfx.write(Sfx::Click);
        }
        if let Some(t) = input.pick {
            if t != h && t < n {
                ui.target = t;
                sfx.write(Sfx::Click);
            }
        }
        if (input.left || input.right) && n > 1 {
            let d = if input.right { 1 } else { n - 1 };
            let mut t = (ui.target + d) % n;
            if t == h {
                t = (t + d) % n;
            }
            ui.target = t;
            sfx.write(Sfx::Click);
        }
        if input.confirm && ready.shown > 0.3 && !ready.sent {
            if sel.0 == SHOP_LEAVE {
                ready.send(&mut out);
                sfx.write(Sfx::Click);
            } else {
                out.0.push(Cmd::Buy { item: sel.0 as u8, target: ui.target as u8 });
            }
        }
        if input.back {
            ready.send(&mut out);
        }
    }
    if left <= 0.0 || (!cfg.autoplay && ready.all(&roster)) {
        next.set(mstate.next_screen());
        return;
    }
    let Some(h) = human else { return };
    let caps = roster.players[h].caps;
    let free_now = ui.free[h] && !ui.used[h];
    let item = ShopItem::ALL.get(sel.0).copied();
    for (sn, mut rt) in &mut names {
        let it = ShopItem::ALL[sn.0];
        rt.1 = ui.used[h] || caps < ui.price(h, it);
    }
    if let Ok(mut b) = banner.single_mut() {
        b.display = if free_now { Display::Flex } else { Display::None };
    }
    for (c, mut bg) in &mut chips {
        bg.0 = if c.0 == ui.target { MARKER } else { Color::NONE };
    }
    let mut log = String::new();
    if !ui.msg.is_empty() {
        log.push_str(&format!("{}\n", ui.msg));
    }
    if !ui.log.is_empty() {
        log.push_str("У ларька:\n");
        // ponytail: последние 6 строк, больше в панель не влезает
        for l in ui.log.iter().rev().take(6).rev() {
            log.push_str(&format!("  {l}\n"));
        }
    }
    for (mut t, caps_t, price, chip, log_t, footer, label) in &mut texts {
        let s = if caps_t.is_some() {
            caps.to_string()
        } else if let Some(pr) = price {
            let it = ShopItem::ALL[pr.0];
            if free_now { "даром".into() } else { it.price().to_string() }
        } else if let Some(c) = chip {
            let pl = &roster.players[c.0];
            format!("{} {}", pl.name, pl.caps)
        } else if log_t.is_some() {
            log.clone()
        } else if footer.is_some() {
            let wait = ready.waiting_line(&roster);
            if wait.is_empty() { format!("Ларёк закроется через {}", left.ceil() as i32) } else { format!("Ты ушёл, {wait}. Ларёк закроется через {}", left.ceil() as i32) }
        } else if label.is_some() {
            if item.is_some_and(|it| !it.targeted()) { "Себе.".into() } else { "Кому:".into() }
        } else {
            continue;
        };
        if t.0 != s {
            t.0 = s;
        }
    }
}

// ================================================================= пьедестал

#[allow(clippy::too_many_arguments)]
/// Сдвиг пьедестала вправо (экранные пиксели): слева таблица итогов шириной ~125.
const PODIUM_DX: f32 = 70.0;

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
    // рассвет над гаражами
    scenery::sky(&mut commands, scope.clone(), 320.0, 120.0, &[palette::DUSK, palette::PLUM, palette::CORAL, palette::PEACH, palette::LAMP], 0.0);
    scenery::rect(&mut commands, scope.clone(), 140.0 + PODIUM_DX, 100.0, 40.0, 20.0, palette::CREAM, 0.1);
    scenery::rect(&mut commands, scope.clone(), 0.0, 120.0, 320.0, 60.0, palette::ASPHALT, 0.2);
    // гаражи: в центре выше всех; сдвинуты вправо, чтобы второе место не пряталось за таблицей
    let garages = [(100.0, 80.0, 40.0, palette::STEEL_BLUE), (140.0, 60.0, 40.0, palette::RUST), (180.0, 90.0, 40.0, palette::BIN_GREEN)];
    for (x, top, w, col) in garages {
        let x = x + PODIUM_DX;
        scenery::rect(&mut commands, scope.clone(), x, top, w, 140.0 - top, Color::srgb(0.48, 0.42, 0.40), 1.0);
        scenery::rect(&mut commands, scope.clone(), x + 4.0, top + 10.0, w - 8.0, 130.0 - top, col, 1.01);
        scenery::rect(&mut commands, scope.clone(), x - 2.0, top - 2.0, w + 4.0, 3.0, Color::srgb(0.29, 0.23, 0.23), 1.02);
    }
    let order = standings(&roster);
    let spots = [(160.0, 58.0), (120.0, 78.0), (200.0, 88.0)];
    for (k, &i) in order.iter().enumerate() {
        let (pos, anim) = if k < 3 {
            (scenery::screen_to_world(spots[k].0 + PODIUM_DX, spots[k].1), Anim::Win)
        } else {
            // справа внизу: слева панель итогов
            (scenery::screen_to_world(300.0 - (k - 3) as f32 * 24.0, 168.0), Anim::Sleep)
        };
        let e = spawn_critter(&mut commands, &art, &roster, i, pos);
        commands.entity(e).insert(scope.clone()).remove::<YSort>();
        commands.entity(e).entry::<Critter>().and_modify(move |mut c| c.anim = anim);
        commands.entity(e).entry::<Transform>().and_modify(|mut t| t.translation.z = 10.0);
    }
    let winner = &roster.players[order[0]];
    let mut table = String::new();
    for (k, &i) in order.iter().enumerate() {
        let p = &roster.players[i];
        table.push_str(&format!("{}. {:<10} {} кр.{}\n", k + 1, p.name, p.caps, if p.you { "  ← ты" } else { "" }));
    }
    info!("ИТОГ МАТЧА:\n{}", table);
    if cfg.autoplay {
        println!("MATCH_RESULT {}", table.replace('\n', " | "));
    }
    commands
        .spawn((
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), position_type: PositionType::Absolute, flex_direction: FlexDirection::Row, padding: UiRect::axes(Val::Px(24.0), Val::Px(22.0)), ..default() },
            scope.clone(),
        ))
        .with_children(|p| {
            p.spawn(panel(470.0)).with_children(|p| {
                tape(p);
                p.spawn(title("РАССВЕТ", 48.0));
                p.spawn(text_center(if winner.you { "Главный на районе — ты!" } else { "Главный на районе" }, SMALL, INK_SOFT));
                p.spawn(Node { justify_content: JustifyContent::Center, ..hbox(12.0) }).with_children(|p| {
                    p.spawn(icon(art.chars[winner.character].clone(), 32.0, 32.0));
                    p.spawn(title(winner.name.clone(), 32.0));
                });
                p.spawn(rule());
                for (k, &i) in order.iter().enumerate() {
                    let pl = &roster.players[i];
                    player_row(p, &art, roster.len(), pl, k, &[], |p| caps_label(p, &art, pl.caps));
                }
                p.spawn(gap(4.0));
                row_button(p, 0, "В подвал ▶", 32.0, INK);
                row_button(p, 1, if net.online { "Выйти из подвала" } else { "В меню" }, SMALL, Color::NONE);
                p.spawn((text_center("", SMALL, INK_SOFT), PodiumWait));
            });
        });
    // по сети через минуту все сами возвращаются в подвал
    commands.spawn((StateTimer(if cfg.autoplay { 1.5 } else if net.online { 60.0 } else { 1.0e9 }), scope));
}

#[derive(Component, Clone)]
struct PodiumWait;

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
    mut wait: Query<&mut Text, With<PodiumWait>>,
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
    if let Ok(mut t) = wait.single_mut() {
        let w = ready.waiting_line(&roster);
        let s = if net.online && left < 1.0e8 { format!("{w}{}в подвал сами через {}", if w.is_empty() { "" } else { " · " }, left.ceil() as i32) } else { w };
        if t.0 != s {
            t.0 = s;
        }
    }
    if left <= 0.0 || ready.all(&roster) {
        next.set(AppState::Lobby);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_joiner_enters_next_trial() {
        use bevy::ecs::system::RunSystemOnce;
        let p = |slot: Option<u8>, caps| PlayerInfo { name: "x".into(), character: 0, hat: 0, is_bot: slot.is_none(), caps, mess: 0, color: Color::NONE, slot, you: false };
        let world = |players: Vec<PlayerInfo>, state, sub| {
            let mut w = World::new();
            let mut sim = crate::lobby::LobbySim::new(Night::default());
            for s in [0u8, 3] {
                sim.join(&crate::net::proto::Joined { slot: s, name: format!("и{s}"), character: s, hat: 0 });
            }
            let mut net = Net::default();
            net.slot = 3;
            w.insert_resource(sim);
            w.insert_resource(Effects(vec![PlayerEffects::default(); players.len()]));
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
        assert_eq!(w.resource::<Effects>().0.len(), 3);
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
            let w = resolve_vote(&mut votes, &bots, 3, &mut rng);
            assert!(votes.iter().all(|v| v.is_some()) && w < 3);
            follow += votes[1..].iter().filter(|v| **v == Some(2)).count();
            total += 7;
        }
        let k = follow as f32 / total as f32;
        assert!((0.7..0.8).contains(&k), "боты за человека в {k} случаев");
        // за ночь мини-игры не повторяются: 8 испытаний, каждый раз три новых варианта
        let mut played = vec![];
        for _ in 0..8 {
            let o = vote_options(&played, &mut rng);
            assert_eq!(o.len(), VOTE_OPTS);
            assert!(o.iter().all(|g| !played.contains(g)));
            played.push(o[0]);
        }
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<IntroButton>();
    r.comp::<IntroAfk>();
    r.comp::<ResultsButton>();
    r.comp::<VoteMark>();
    r.comp::<VoteFooter>();
    r.comp::<ShopTargetLabel>();
    r.comp::<ShopLog>();
    r.comp::<ShopFooter>();
    r.comp::<ShopBanner>();
    r.comp::<PodiumWait>();
    r.comp::<IntroReady>();
    r.comp::<HudTimer>();
    r.comp::<HudBar>();
    r.comp::<HudRight>();
    r.comp::<PauseRoot>();
    r.comp::<StateTimer>();
    r.comp::<MenuToast>();
    r.comp::<HelpOverlay>();
    r.comp::<ShopCaps>();
    r.comp::<ShopPrice>();
    r.comp::<ShopName>();
    r.comp::<ShopChip>();
    r.comp::<ShopChipText>();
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
