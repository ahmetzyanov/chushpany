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
use crate::lobby::{BoardUi, Night, WardrobeUi};
use crate::minigames::{Game, GameInfo, Mode};
use crate::net::proto::Cmd;
use crate::net::{LocalInput, Net, Outbox, TickIn};
use crate::palette;
use crate::scenery;
use crate::settings::{open_settings, settings_update, Bind, Settings, SettingsUi};
use crate::ui::*;

// ================================================================= темп ночи
// Таймеры фаз в одном месте (docs/TEMPO.html). Время игры: по сети у всех одинаковое.

/// Голосование отдельным экраном — только перед первым испытанием, дальше голосуют в ларьке.
const VOTE_T: f32 = 12.0;
/// Карточка правил перед первым раундом испытания; все нажали «Готов!» — сразу отсчёт.
const RULES_T: f32 = 12.0;
/// Отсчёт 3·2·1 перед каждым раундом (между раундами — только он).
const COUNT_T: f32 = 3.0;
const RESULTS_T: f32 = 10.0;
/// Ларёк вместе с голосованием за следующую мини-игру.
const SHOP_T: f32 = 25.0;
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
    /// Отладочное окно: из подвала сразу в ночь, без двери.
    pub quick: bool,
    /// Время раунда вместо заданного в мини-игре, секунды.
    pub limit: Option<f32>,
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

mod shop;
pub use shop::ShopItem;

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
    /// Очки серии: за раунд n−1−место.
    pub points: Vec<i32>,
    /// Места по раундам текущей серии.
    pub sub_places: Vec<Vec<u32>>,
    /// Ставки сохраняются до подведения итогов всей серии.
    bets: Vec<usize>,
    previous_shelf: Vec<ShopItem>,
    /// Подлянки на первый раунд испытания: (покупатель, что, цель).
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
    (board, wardrobe): (Res<BoardUi>, Res<WardrobeUi>),
    sui: Res<SettingsUi>,
    paused: Res<Paused>,
    mut local: ResMut<LocalInput>,
    mut menu: ResMut<MenuInput>,
    mut prev_stick: Local<Vec2>,
    game: Res<State<Game>>,
    state: Res<State<AppState>>,
) {
    let kj = |b: Bind| settings.just(&keys, b);
    let mut it = keyboard_intent(*game.get(), &settings, &keys);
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
            // CHUSHPANY_TAPS=1: короткие тычки влево-вправо — проверка плавности предсказания
            let taps = std::env::var_os("CHUSHPANY_TAPS").is_some();
            monkey.1 = if taps { rng.0.range(0.04, 0.25) } else { rng.0.range(0.2, 1.0) };
            let a = rng.0.range(0.0, std::f32::consts::TAU);
            monkey.0.mv = if taps { rng.0.pick(&[Vec2::ZERO, Vec2::X, -Vec2::X]).unwrap() } else if rng.0.chance(0.2) { Vec2::ZERO } else { Vec2::from_angle(a) };
            monkey.0.action_held = rng.0.chance(0.3);
            monkey.0.alt_held = rng.0.chance(0.1);
        }
        it = Intent { action: rng.0.chance(0.05), alt: rng.0.chance(0.01), ..monkey.0 };
        // в голосовании и ларьке тоже листает, покупает и голосует: проверка пути человека, в том числе по сети
        if matches!(*state.get(), AppState::Vote | AppState::Shop) {
            m.right |= it.alt;
            m.down |= rng.0.chance(0.01);
            m.confirm |= rng.0.chance(0.02);
        }
    }
    // открыто окно поверх игры — чушпан стоит
    if board.open || wardrobe.open || sui.open || paused.0 {
        it = Intent::default();
    }
    local.it = Intent { action: local.it.action || it.action, alt: local.it.alt || it.alt, ..it };
    if it.mv != Vec2::ZERO {
        local.moved = it.mv;
    }
}

// На крышах вертикаль не участвует в движении: при W+D скорость бега сохраняется.
fn keyboard_intent(game: Game, settings: &Settings, keys: &ButtonInput<KeyCode>) -> Intent {
    let k = |b: Bind| settings.pressed(keys, b);
    let kj = |b: Bind| settings.just(keys, b);
    let mut mv = Vec2::ZERO;
    if k(Bind::Left) {
        mv.x -= 1.0;
    }
    if k(Bind::Right) {
        mv.x += 1.0;
    }
    if game != Game::Raid && k(Bind::Up) {
        mv.y += 1.0;
    }
    if game != Game::Raid && k(Bind::Down) {
        mv.y -= 1.0;
    }
    Intent {
        mv: mv.clamp_length_max(1.0),
        action: kj(Bind::Action) || (game == Game::Raid && kj(Bind::Up)),
        action_held: k(Bind::Action),
        alt: kj(Bind::Alt),
        alt_held: k(Bind::Alt),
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
struct IntroReady(bool);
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
            .add_systems(Startup, (crate::ui::install_font, setup_camera, setup_art))
            .add_systems(PreUpdate, (read_input, mouse_ui).chain().after(bevy::ui::UiSystems::Focus))
            .add_systems(Update, (pixel_perfect, (crate::ui::dress_brushes, paint_rows).chain().in_set(GameSet::Visual)))
            .add_systems(First, crate::art::run_loader.run_if(resource_exists::<crate::art::ArtLoader>))
            // заставка ждёт атласы: без них первый экран моргнул бы пустыми спрайтами
            .add_systems(Startup, enter_boot.after(setup_art))
            .add_systems(Update, boot_progress.run_if(in_state(AppState::Boot)))
            .add_systems(Update, boot.run_if(in_state(AppState::Boot)).run_if(|ld: Res<crate::art::ArtLoader>| ld.idle()))
            .add_systems(OnEnter(AppState::Menu), enter_menu)
            .add_systems(Update, menu_update.after(after_input()).run_if(in_state(AppState::Menu)))
            .init_resource::<VoteUi>()
            .add_systems(OnEnter(AppState::Vote), (admit_late, enter_vote).chain())
            .add_systems(Update, vote_update.after(after_input()).before(pause_update).run_if(in_state(AppState::Vote)))
            // голоса, рулетка и чушпаны у карточек — общие для голосования и ларька
            .add_systems(
                Update,
                (vote_logic, walk_voters, paint_cards).chain().after(vote_update).after(shop_update).run_if(in_state(AppState::Vote).or_else(in_state(AppState::Shop))),
            )
            .add_systems(Update, prank_icons.run_if(in_state(AppState::Shop).or_else(in_state(AppState::Intro))))
            .add_systems(Update, paint_ready)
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
    // спрайтам и интерфейсу сглаживание краёв не нужно, а MSAA×4 — четыре сэмпла на точку экрана
    commands.spawn((Camera2d, Msaa::Off));
    scenery::spawn_letterbox(&mut commands);
}

/// Мир 320×180 вписан в окно целиком (рисованные карты и спрайты сглажены, целый масштаб им не нужен).
/// Интерфейс свёрстан под окно 1280×720 и масштабируется вместе с окном (важно в браузере).
fn pixel_perfect(
    windows: Query<&Window, (With<PrimaryWindow>, Changed<Window>)>,
    mut cams: Query<&mut Projection, With<Camera2d>>,
    mut ui_scale: ResMut<UiScale>,
) {
    let Ok(w) = windows.single() else { return };
    ui_scale.0 = (w.width() / 1280.0).min(w.height() / 720.0).max(0.25);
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
/// Фон игры (assets/art/maps): у лужи — затопленный двор, у заглушки — крыша.
fn game_map(g: Game) -> &'static str {
    match g.info().key {
        "luzha" => "flood",
        "none" | "raid" => "roof",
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
            p.spawn((Node { width: Val::Px(410.0), height: Val::Px(10.0), ..default() }, BackgroundColor(T_TEAL)))
                .with_child((Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(T_GOLD), TimerBar));
            p.spawn(hud_text("Раскладываем двор…", 18.0, PAPER));
        });
    });
}

fn boot_progress(ld: Res<crate::art::ArtLoader>, mut bars: Query<&mut Node, With<TimerBar>>) {
    set_bar(&mut bars, ld.done as f32 / ld.total.max(1) as f32);
}

fn boot(
    mut commands: Commands,
    mut next: ResMut<NextState<AppState>>,
    cfg: Res<Config>,
    mut lobby: ResMut<LobbySettings>,
    mut settings: ResMut<Settings>,
    mut net: ResMut<Net>,
    mut rng: ResMut<GameRng>,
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
    if cfg.net_create || cfg.net_join.is_some() {
        let url = crate::net::server_url(&cfg);
        net.connect(url, crate::net::hello(&settings, &lobby, cfg.net_join.clone()));
        next.set(AppState::Net);
    } else if let Some(code) = crate::net::ws::invite_code() {
        net.invite = Some(code);
        next.set(AppState::Net);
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
        Mode::Teams => PANEL_BLUE,
    }
}

fn place_color(place: usize) -> Color {
    match place {
        0 => T_GOLD,
        _ => CHALK,
    }
}

/// Управление мини-игры в ряд: [клавиша] что делает. Клавиши — из настроек.
fn controls_list(p: &mut ChildSpawnerCommands, info: &GameInfo, s: &Settings) {
    p.spawn(Node { justify_content: JustifyContent::Center, flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(6.0), ..hbox(18.0) }).with_children(|p| {
        for (c, what) in info.controls {
            p.spawn(hbox(6.0)).with_children(|p| {
                control_keys(p, s, *c);
                p.spawn(text(*what, SMALL, CHALK));
            });
        }
    });
}

/// Строка таблицы игроков на плакате: место, мордочка, цвет, имя, печати, справа — что передали в `right`.
/// Своя строка выделена бирюзовым.
/// `n` — сколько строк в списке: при 9–10 игроках строки ниже, чтобы влезть на экран.
fn player_row(p: &mut ChildSpawnerCommands, art: &Art, n: usize, pl: &PlayerInfo, place: usize, tags: &[(&str, Color)], right: impl FnOnce(&mut ChildSpawnerCommands)) {
    let ic = if n > 8 { 24.0 } else { 32.0 };
    let bg = if pl.you { Color::srgb(0.12, 0.29, 0.31) } else { Color::NONE };
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(1.0)), border: UiRect::bottom(Val::Px(2.0)), ..hbox(10.0) },
        BackgroundColor(bg),
        BorderColor::all(PANEL_LINE),
    ))
    .with_children(|p| {
        p.spawn((text(format!("{}.", place + 1), SMALL, place_color(place)), Node { width: Val::Px(24.0), ..default() }));
        p.spawn((art.face(pl.character), Node { width: Val::Px(ic), height: Val::Px(ic), flex_shrink: 0.0, ..default() }, Outline::new(Val::Px(2.0), Val::ZERO, pl.color)));
        p.spawn(text(pl.name.clone(), SMALL, CHALK));
        if pl.you {
            stamp(p, "ты", CHALK);
        }
        for (t, c) in tags {
            stamp(p, *t, *c);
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
    if mstate.is_final() {
        stamp(p, "РАССВЕТ ×2", T_RED);
    } else {
        stamp(p, format!("{} / {}", mstate.round + 1, mstate.total), PANEL_DIM);
    }
    if pips && mstate.repeats > 1 {
        for k in 0..mstate.repeats {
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

/// Готовность игрока `.0`: галочка (в полоске, строке итогов) — видна, когда готов.
#[derive(Component, Clone)]
struct ReadyTick(usize);
/// «…» над чушпаном в полоске, пока не готов.
#[derive(Component, Clone)]
struct ReadyDots(usize);
/// Мордочка в полоске: не готов — бледная.
#[derive(Component, Clone)]
struct ReadyFace(usize);
/// Галочка над чушпаном на сцене.
#[derive(Component, Clone)]
struct ReadyOver(usize);

fn check_icon(i: usize) -> impl Bundle {
    (Ico(Icon::Check, T_MINT), Node { width: Val::Px(16.0), height: Val::Px(16.0), display: Display::None, flex_shrink: 0.0, ..default() }, ReadyTick(i))
}

/// Люди, которых ждут: ботов не ждут, в одиночной игре ждать некого — пусто.
fn waited(roster: &Roster) -> Vec<usize> {
    let h: Vec<usize> = roster.ids().filter(|&i| !roster.players[i].is_bot).collect();
    if h.len() > 1 { h } else { vec![] }
}

/// Полоска готовности: чушпаны людей, над готовым галочка, над остальными «…».
fn ready_strip(p: &mut ChildSpawnerCommands, art: &Art, roster: &Roster) {
    let humans = waited(roster);
    if humans.is_empty() {
        return;
    }
    p.spawn(Node { justify_content: JustifyContent::Center, flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(4.0), ..hbox(14.0) }).with_children(|p| {
        for i in humans {
            let pl = &roster.players[i];
            p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|p| {
                p.spawn(Node { height: Val::Px(14.0), align_items: AlignItems::Center, ..default() }).with_children(|p| {
                    p.spawn(check_icon(i));
                    p.spawn((text("…", SMALL, PANEL_DIM), ReadyDots(i)));
                });
                p.spawn((art.face(pl.character), Node { width: Val::Px(40.0), height: Val::Px(40.0), ..default() }, Outline::new(Val::Px(2.0), Val::ZERO, pl.color), ReadyFace(i)));
                p.spawn(text(pl.name.clone(), SMALL, if pl.you { CHALK } else { PANEL_DIM }));
            });
        }
    });
}

/// Галочка над чушпаном на сцене (итоги): спрайт-ребёнок, виден, когда игрок готов.
fn ready_over(commands: &mut Commands, art: &Art, critter: Entity, i: usize) {
    commands.entity(critter).with_child((
        ReadyOver(i),
        Sprite { image: art.icons.clone(), texture_atlas: Some(TextureAtlas { layout: art.icons_grid.clone(), index: Icon::Check as usize }), color: T_MINT, custom_size: Some(Vec2::splat(12.0)), ..default() },
        Transform::from_xyz(0.0, 26.0, 0.6),
        Visibility::Hidden,
    ));
}

fn paint_ready(
    ready: Res<Ready>,
    mut ticks: Query<(&ReadyTick, &mut Node), Without<ReadyDots>>,
    mut dots: Query<(&ReadyDots, &mut Node), Without<ReadyTick>>,
    mut faces: Query<(&ReadyFace, &mut ImageNode)>,
    mut over: Query<(&ReadyOver, &mut Visibility)>,
) {
    let on = |i: usize| ready.who.get(i).copied().unwrap_or(false);
    let show = |b: bool| if b { Display::Flex } else { Display::None };
    for (t, mut n) in &mut ticks {
        n.display = show(on(t.0));
    }
    for (d, mut n) in &mut dots {
        n.display = show(!on(d.0));
    }
    for (f, mut img) in &mut faces {
        img.color = Color::WHITE.with_alpha(if on(f.0) { 1.0 } else { 0.5 });
    }
    for (o, mut v) in &mut over {
        *v = if on(o.0) { Visibility::Inherited } else { Visibility::Hidden };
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
        keycap(p, "↑");
        keycap(p, "↓");
        p.spawn((hud_text("Выбор", 13.0, PAPER), Node { margin: UiRect::right(Val::Px(16.0)), ..default() }));
        keycap(p, "Enter");
        p.spawn(hud_text("Подтвердить", 13.0, PAPER));
    });
}

const MENU_ICONS: [Icon; 5] = [Icon::Play, Icon::People, Icon::Book, Icon::Gear, Icon::Close];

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
    ("1. Голосование", "из трёх мини-игр выбираете одну, за ночь без повторов.\nВыбрал — твой чушпан идёт к карточке. Ничья — рулетка."),
    ("2. Испытание", "два коротких раунда одной мини-игры, очки по сумме.\nПеред первым — карточка с правилами, между раундами — 3·2·1."),
    ("3. Итоги", "крышечки за место в серии: чем выше, тем больше. Последнего\nждёт беда — он грязнеет до конца ночи, но остаётся в игре."),
    ("4. Ларёк", "одна подлянка за визит и голос за следующую игру.\nПоследнему в серии первая подлянка даром — месть."),
    ("5. Рассвет", "последнее испытание, крышечки за него двойные.\nОтыграться можно до самого утра."),
];

fn spawn_help(commands: &mut Commands, s: &Settings) {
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
                        (s.ctl(crate::settings::Ctl::Move), "бегать"),
                        (s.name(Bind::Action), "действие"),
                        (s.name(Bind::Alt), "второе действие"),
                        (s.name(Bind::Pause), "пауза"),
                    ],
                );
                p.spawn(text_center("Геймпад: стик — бегать, A — действие, X или правый курок — второе, Start — пауза.\nКлавиши меняются в настройках. В меню работает и мышь.", SMALL, PANEL_DIM));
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
    // командную игру уже выбрали: опоздавшие ждут следующей, если с ними команды не делятся поровну
    if *state.get() == AppState::Intro {
        let max = crate::net::proto::MAX_PLAYERS;
        let new = sim.players.iter().filter(|p| roster.index_of(p.slot).is_none()).count();
        let n = (roster.len() + new).min(max).max(roster.len());
        if n != roster.len() && mstate.current().team_count(n).is_none() {
            return;
        }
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
/// Чушпан игрока `i` на экране голосования: стоит дома (у прилавка), проголосовал — идёт к карточке.
#[derive(Component, Clone)]
struct Voter {
    i: usize,
    home: Vec2,
    pos: Vec2,
}

/// Выключены из голосования (через --game запускаются).
const DISABLED: [Game; 4] = [Game::Fortochka, Game::Duel, Game::Raid, Game::Tarzanka];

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
    let glow = Sprite { image: art.soft_shadow.clone(), color: Color::srgba(0.14, 0.33, 0.36, 0.5), custom_size: Some(Vec2::new(430.0, 250.0)), ..default() };
    commands.spawn((glow, Transform::from_xyz(-64.0, 27.0, 0.01), scope));
}

/// Карточки-афиши игр. `row0` — строка меню первой карточки (мышь выбирает и голосует).
fn spawn_cards(commands: &mut Commands, art: &Art, scope: impl Bundle + Clone, options: &[Game], row0: usize, lay: CardLayout) {
    let width = lay.width * options.len() as f32 + lay.gap * options.len().saturating_sub(1) as f32;
    let wrap = Node {
        position_type: PositionType::Absolute,
        top: Val::Percent(50.0),
        left: Val::Percent(50.0),
        margin: UiRect::new(Val::Px(lay.x), Val::ZERO, Val::Px(lay.top - 360.0), Val::ZERO),
        column_gap: Val::Px(lay.gap),
        width: Val::Px(width),
        ..default()
    };
    // В обоих голосованиях показываем всю афишу 2:3. Под ней оставляем место под подпись.
    let pad = 11.0;
    let poster_h = (lay.width - 2.0 * pad) * 1.5;
    commands.spawn((wrap, UiTransform::from_translation(Val2::percent(-50.0, 0.0)), scope)).with_children(|p| {
        for (k, g) in options.iter().enumerate() {
            let info = g.info();
            let mut mode = info.mode.label().chars();
            let mode: String = mode.next().map(|c| c.to_uppercase().chain(mode).collect()).unwrap_or_default();
            p.spawn((
                Node {
                    width: Val::Px(lay.width), flex_direction: FlexDirection::Column,
                    padding: UiRect { top: Val::Px(18.0), ..UiRect::all(Val::Px(pad)) },
                    height: Val::Px(poster_h + 102.0), ..default()
                },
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
                let poster = art.posters.get(info.key).cloned().unwrap_or_default();
                p.spawn((ImageNode::new(poster), Node { width: Val::Percent(100.0), height: Val::Px(poster_h), flex_shrink: 0.0, ..default() }, CardPoster(k)));
                // билет: название и режим
                p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), padding: UiRect::top(Val::Px(10.0)), ..default() }).with_children(|p| {
                    p.spawn((big(info.title, 18.0, INK), Node { align_self: AlignSelf::Start, ..default() }, CardText(k, false)));
                    p.spawn(hbox(8.0)).with_children(|p| {
                        p.spawn(ico(mode_icon(info.mode), 16.0, INK));
                        p.spawn((text(mode, 14.0, INK), CardText(k, true)));
                    });
                });
                // печать «Играем!» на афише
                p.spawn((
                    Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(pad + poster_h * 0.4), justify_content: JustifyContent::Center, display: Display::None, ..default() },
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
    let n = roster.len();
    let options = vote_options(&mstate.schedule, n, &mut rng);
    vote_start(&mut ui, options, &roster, if cfg.monkey { 3.0 } else if cfg.autoplay { 0.3 } else { VOTE_T }, &mut rng);
    sel.0 = 0;
    night_bg(&mut commands, &art, scope.clone());
    for i in 0..n {
        let home = voter_home(i, n, VOTE_CARDS);
        let e = spawn_critter(&mut commands, &art, &roster, i, home);
        commands.entity(e).entry::<Transform>().and_modify(|mut t| t.scale = Vec3::splat(0.85));
        commands.entity(e).insert((scope.clone(), Voter { i, home, pos: home }));
    }
    let width = 3.0 * VOTE_CARDS.width + 2.0 * VOTE_CARDS.gap;
    commands.spawn((root_center(), scope.clone())).with_children(|p| {
        let head = Node { width: Val::Px(width), height: Val::Px(720.0), padding: UiRect::top(Val::Px(16.0)), flex_direction: FlexDirection::Column, ..default() };
        p.spawn(head).with_children(|p| vote_heading(p, &mstate, "Во что играем?", 54.0));
    });
    spawn_cards(&mut commands, &art, scope, &ui.options, 0, VOTE_CARDS);
    preload_candidates(&mut ld, &ui.options);
}

/// Грузим кандидатов, пока голосуют, и отпускаем старые карты (по ~6 МБ на каждую).
fn preload_candidates(ld: &mut crate::art::ArtLoader, options: &[Game]) {
    let keep: Vec<_> = SCREEN_MAPS.into_iter().chain(["island"]).chain(options.iter().copied().map(game_map)).collect();
    ld.keep_maps(&keep);
    for g in options {
        ld.map(game_map(*g));
    }
}

/// Выбор карточки на отдельном экране голосования: ←→ и Enter или клик.
#[allow(clippy::too_many_arguments)]
fn vote_update(input: Res<MenuInput>, paused: Res<Paused>, roster: Res<Roster>, mut ui: ResMut<VoteUi>, mut out: ResMut<Outbox>, mut sel: ResMut<Sel>, mut bars: Query<&mut Node, With<TimerBar>>, mut sfx: MessageWriter<Sfx>) {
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
        out.0.push(Cmd::Vote { pick: sel.0 as u8 });
        sfx.write(Sfx::Go);
    }
}

/// Голоса из такта, боты, итог и рулетка. Конец — следующая мини-игра в расписание и карточка правил.
#[allow(clippy::too_many_arguments)]
fn vote_logic(
    (paused, net, cfg, tick, time): (Res<Paused>, Res<Net>, Res<Config>, Res<TickIn>, Res<Time>),
    mut roster: ResMut<Roster>,
    mut pending: ResMut<PendingPranks>,
    mut ui: ResMut<VoteUi>,
    mut rng: ResMut<GameRng>,
    mut mstate: ResMut<MatchState>,
    mut next: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<Sfx>,
) {
    // без сети пауза замораживает голосование; по сети игра идёт дальше
    if paused.0 && !net.online {
        return;
    }
    let ui = &mut *ui;
    let opts = ui.options.len();
    let bots: Vec<bool> = roster.players.iter().map(|p| p.is_bot).collect();
    for (s, c) in &tick.cmds {
        let (&Cmd::Vote { pick }, Some(i)) = (c, roster.index_of(*s)) else { continue };
        if ui.winner.is_none() && (pick as usize) < opts && ui.votes.get(i) == Some(&None) {
            ui.votes[i] = Some(pick as usize);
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
        if all || ui.t >= ui.limit {
            let (w, tied) = resolve_vote(&pending, &mut ui.votes, &bots, opts, ui.fallback, &mut rng);
            for i in 0..ui.votes.len() {
                if ui.votes[i].is_some() && !ui.order.contains(&i) {
                    ui.order.push(i);
                }
            }
            shop::settle(&mut pending, &mut roster, &mut rng);
            let (spin, win_at) = spin_steps(&tied, w);
            ui.end_at = if cfg.autoplay { 0.3 } else if spin.is_empty() { WIN_T } else { win_at + SPIN_AFTER };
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
    if now >= ui.end_at {
        if mstate.schedule.len() <= mstate.round {
            mstate.schedule.push(ui.options[w]);
        }
        next.set(AppState::Intro);
    }
}

/// Чушпаны идут к карточкам, за которые проголосовали; у победившей — радуются.
fn walk_voters(time: Res<Time>, ui: Res<VoteUi>, state: Res<State<AppState>>, mut q: Query<(&mut Voter, &mut Transform, &mut Critter)>) {
    let dt = time.delta_secs();
    let layout = if *state.get() == AppState::Shop { SHOP_CARDS } else { VOTE_CARDS };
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
    mut wins: Query<(&CardWin, &mut Node)>,
    mut posters: Query<(&CardPoster, &mut ImageNode)>,
    mut paper: Query<(&CardPaper, &mut ImageNode), Without<CardPoster>>,
) {
    let row0 = if *state.get() == AppState::Shop { SHOP_GAMES } else { 0 };
    let picking = ui.winner.is_none() && !ui.sent && roster.me().is_some();
    let chosen = if picking {
        sel.0.checked_sub(row0)
    } else {
        roster.me().and_then(|i| ui.votes.get(i).copied().flatten())
    };
    let hot = ui.spin.iter().rev().find(|s| s.1 <= ui.since).map(|s| s.0);
    // (поднята, выбыла, печать)
    let look = |k: usize| -> (bool, bool, bool) {
        match ui.winner {
            None => (chosen == Some(k), false, false),
            Some(w) if ui.since >= ui.win_at => (k == w, k != w, k == w),
            Some(_) if !ui.tied.contains(&k) => (false, true, false),
            Some(_) => (hot == Some(k), false, false),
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

fn apply_round_pranks(mstate: &mut MatchState, pending: &mut PendingPranks, effects: &mut Effects, rng: &mut GameRng, limit: f32) {
    if mstate.sub == 0 {
        mstate.pranks = std::mem::take(&mut pending.0);
        mstate.bets = mstate.pranks.iter().filter(|x| x.1 == ShopItem::Bet).map(|x| x.0).collect();
    } else {
        mstate.pranks.clear();
    }
    for e in effects.0.iter_mut() {
        *e = PlayerEffects::default();
    }
    shop::activate(&mstate.pranks, effects, rng, limit);
}

#[allow(clippy::too_many_arguments)]
fn enter_intro(
    mut commands: Commands,
    art: Res<Art>,
    settings: Res<Settings>,
    cfg: Res<Config>,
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
    info.limit = cfg.limit.unwrap_or(info.limit);
    let n = roster.len();
    game.set(g);
    hud.0.clear();
    *clock = RoundClock { elapsed: 0.0, limit: info.limit, round: mstate.round, total_rounds: mstate.total, is_final: mstate.is_final() };
    if mstate.sub == 0 {
        // новое испытание: очки серии с нуля
        mstate.points = vec![0; n];
        mstate.sub_places.clear();
    }
    apply_round_pranks(&mut mstate, &mut pending, &mut effects, &mut rng, info.limit);
    let scope = DespawnOnExit(AppState::Intro);
    let first = mstate.sub == 0;
    commands.spawn((root_center(), scope.clone(), GlobalZIndex(5), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)))).with_children(|p| {
        p.spawn(panel(if first { 640.0 } else { 520.0 })).with_children(|p| {
            p.spawn(Node { justify_content: JustifyContent::Center, ..hbox(8.0) }).with_children(|p| {
                trial_stamps(p, &mstate, true);
                p.spawn(ico(mode_icon(info.mode), 22.0, mode_color(info.mode)));
            });
            p.spawn(title(info.title, 48.0));
            if first {
                // правило — одна фраза; клавиши — клавишами; беда — значком
                p.spawn(text_center(info.rules, 16.0, CHALK));
                controls_list(p, &info, &settings);
                p.spawn(Node { justify_content: JustifyContent::Center, ..default() }).with_children(|p| ico_text(p, Icon::Skull, info.fail, SMALL, T_RED));
                p.spawn(gap(4.0));
                primary_button(p, "Готов!", IntroButton);
                timer_bar(p, 240.0);
                ready_strip(p, &art, &roster);
            } else {
                // между раундами только 3·2·1 и счёт серии полосой: чушпаны по местам, над головой «+N»
                p.spawn((title(COUNT_T.to_string(), 96.0), CountNum));
                let mut order: Vec<usize> = (0..n).collect();
                order.sort_by_key(|&i| -mstate.points[i]);
                let last = mstate.sub_places.last().cloned().unwrap_or_default();
                p.spawn(Node { justify_content: JustifyContent::Center, flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(4.0), ..hbox(12.0) }).with_children(|p| {
                    for &i in &order {
                        let got = last.get(i).map(|&pl| n as i32 - 1 - pl as i32).unwrap_or(0).max(0);
                        let pl = &roster.players[i];
                        p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(2.0), ..default() }).with_children(|p| {
                            p.spawn(text(format!("+{got}"), SMALL, if got > 0 { T_MINT } else { PANEL_DIM }));
                            p.spawn((art.face(pl.character), Node { width: Val::Px(40.0), height: Val::Px(40.0), ..default() }, Outline::new(Val::Px(2.0), Val::ZERO, pl.color)));
                        });
                    }
                });
            }
        });
    });
    // правила — 12 с, все готовы — сразу отсчёт; между раундами сразу отсчёт
    let (wait, counting) = if cfg.autoplay { (1.0, true) } else if first { (RULES_T, false) } else { (COUNT_T, true) };
    commands.spawn((StateTimer(wait), IntroReady(counting), scope));
}

#[allow(clippy::too_many_arguments)]
fn intro_update(
    input: Res<MenuInput>,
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
    if input.confirm && !paused.0 {
        ready.send(&mut out);
    }
    let Ok((mut t, mut counting)) = timer.single_mut() else { return };
    if !counting.0 && (ready.all(&roster) || t.0 <= 0.0) {
        counting.0 = true;
        t.0 = COUNT_T;
    }
    if !counting.0 {
        set_bar(&mut bars, t.0 / RULES_T);
        *last_sec = 0;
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
    critters: Query<(Entity, &Critter, Has<PrankDone>)>,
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
                ShopItem::Police if shop && vote.winner.is_none() => buyer != c.player,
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
        p.spawn(hud_title(info.title, 34.0, HUD_TEXT));
        p.spawn(hbox(8.0)).with_children(|p| {
            p.spawn(hud_title(sub, SMALL, HUD_ACCENT));
            if mstate.is_final() {
                p.spawn(hud_title("×2", SMALL, HUD_BAD));
            }
        });
    });
    // по центру: время и полоска
    if mstate.current() != Game::Domofon {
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
    // В одну строку: не заслоняем игроков и шкалы у нижнего края арены.
    let keys = Node { bottom: Val::Px(if mstate.current() == Game::Divan { 50.0 } else { 14.0 }), left: Val::Px(16.0), position_type: PositionType::Absolute, ..hbox(20.0) };
    commands.spawn((keys, scope)).with_children(|p| {
        for (ctl, what) in info.controls {
            p.spawn(hbox(7.0)).with_children(|p| {
                control_keys(p, &settings, *ctl);
                p.spawn(hud_text(*what, 15.0, HUD_TEXT));
            });
        }
        p.spawn(hbox(7.0)).with_children(|p| {
            keycap(p, settings.name(Bind::Pause));
            p.spawn(hud_text("пауза", 15.0, HUD_TEXT));
        });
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
        let s = format!("{}:{:02}", left / 60, left % 60);
        if t.0 != s {
            t.0 = s;
        }
        c.set_if_neq(TextColor(if hurry { HUD_BAD } else { HUD_TEXT }));
    }
    if let Ok((mut n, mut bg)) = bar.single_mut() {
        n.width = Val::Percent(100.0 * clock.left() / clock.limit.max(0.001));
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

/// Пауза. Без сети время стоит; по сети паузы нет — это просто меню поверх игры.
#[allow(clippy::too_many_arguments)]
fn pause_update(
    mut commands: Commands,
    cfg: Res<Config>,
    input: Res<MenuInput>,
    settings: Res<Settings>,
    mut sui: ResMut<SettingsUi>,
    (board, wardrobe): (Res<BoardUi>, Res<WardrobeUi>),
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
    if cfg.autoplay || sui.open || board.open || wardrobe.open {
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
                    p.spawn(title(if online { "Меню" } else { "Пауза" }, 48.0));
                    if lobby {
                        p.spawn(text_center("Подвал", 32.0, CHALK));
                        p.spawn(text_center("Ночь начнётся, когда все встанут у двери во двор.", SMALL, PANEL_DIM));
                    } else if vote {
                        p.spawn(text_center("Голосование", 32.0, CHALK));
                        p.spawn(text_center("Выбираем, во что играть в следующем испытании.", SMALL, PANEL_DIM));
                    } else {
                        p.spawn(text_center(info.title, 32.0, CHALK));
                        p.spawn(text_center(info.rules, SMALL, PANEL_DIM));
                        controls_list(p, &info, &settings);
                    }
                    if online {
                        p.spawn(text_center("По сети паузы нет: игра идёт дальше, твой чушпан стоит.", SMALL, T_RED));
                    }
                    p.spawn(rule());
                    row_button(p, 0, "Продолжить", 32.0);
                    // 16 — родной размер Unifont: мельче выход из подвала просто не замечали
                    row_button(p, 1, "Настройки", 16.0);
                    row_button(p, 2, if online { "Выйти из подвала" } else { "Выйти в меню" }, 16.0);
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
        if waited.contains(&i) {
            ready_over(&mut commands, &art, e, i);
        }
        let anim = if loser { Anim::Fail } else if sum.places[i] == 0 { Anim::Win } else { Anim::Idle };
        commands.entity(e).entry::<Critter>().and_modify(move |mut c| c.anim = anim);
    }
    let info = sum.game.unwrap_or(Game::None).info();
    let loser_line = if sum.losers.is_empty() {
        "Все справились одинаково, беды не случилось.".to_string()
    } else {
        let names: Vec<String> = sum.losers.iter().map(|&l| roster.players[l].name.clone()).collect();
        format!("Беда! {} {}", names.join(" и "), info.fail)
    };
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
                    p.spawn(text_center(note.clone(), SMALL, PANEL_BLUE));
                }
                if series {
                    p.spawn(text_center("места по раундам · очки серии · крышечки", SMALL, PANEL_DIM));
                }
                for &i in &order {
                    let pl = &roster.players[i];
                    let loser = sum.losers.contains(&i);
                    let tags: &[(&str, Color)] = if loser { &[("беда", T_RED)] } else { &[] };
                    let (g, caps) = (sum.gained[i], pl.caps);
                    let by_round: Vec<String> = mstate.sub_places.iter().map(|pl| (pl[i] + 1).to_string()).collect();
                    let pts = mstate.points.get(i).copied().unwrap_or(0);
                    player_row(p, &art, roster.len(), pl, sum.places[i] as usize, tags, |p| {
                        if series {
                            p.spawn(text(by_round.join(" · "), SMALL, PANEL_DIM));
                            p.spawn((text(pts.to_string(), SMALL, CHALK), TextLayout::justify(Justify::Right), Node { width: Val::Px(32.0), ..default() }));
                        }
                        p.spawn((text(format!("+{g}"), SMALL, if g > 0 { T_MINT } else { PANEL_DIM }), TextLayout::justify(Justify::Right), Node { width: Val::Px(40.0), ..default() }));
                        caps_label(p, caps);
                        if waited.contains(&i) {
                            p.spawn(check_icon(i));
                        }
                    });
                }
                p.spawn(Node { justify_content: JustifyContent::Center, ..default() }).with_children(|p| {
                    if sum.losers.is_empty() {
                        p.spawn(text_center(loser_line, SMALL, PANEL_DIM));
                    } else {
                        ico_text(p, Icon::Skull, loser_line, SMALL, T_RED);
                    }
                });
                primary_button(p, if mstate.is_final() { "К пьедесталу" } else { "Дальше" }, ());
                timer_bar(p, 240.0);
                ready_strip(p, &art, &roster);
            });
        });
    commands.spawn((StateTimer(if cfg.autoplay { 0.8 } else { RESULTS_T }), scope));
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
    if mstate.is_final() {
        next.set(AppState::Podium);
    } else {
        mstate.round += 1;
        next.set(AppState::Shop);
    }
}

// ================================================================= ларёк
// Один экран с голосованием: слева товары и фишки соперников, справа три игры.
// Выбрал игру — чушпан готов и идёт от прилавка к карточке. Кнопки «Уйти» нет.

/// Строки меню: 0..4 — товары, дальше — карточки игр.
const SHOP_GAMES: usize = 4;

#[derive(Resource, Default, Clone)]
struct ShopUi {
    shelf: Vec<ShopItem>,
    lottery: Vec<i32>,
    target: usize,
    /// Уже купил в этот визит (одна покупка за визит).
    used: Vec<bool>,
    /// Был последним в прошлом испытании: первая подлянка даром.
    free: Vec<bool>,
    /// Что купил этот игрок: на товаре печать «взято».
    mine: Option<usize>,
    /// Покупка требует второго нажатия. До него можно сменить цель или уйти к афишам.
    confirm: Option<usize>,
    pending: bool,
    /// Карточка игры, на которой стоит выбор в ряду игр.
    pick: usize,
}

impl ShopUi {
    fn price(&self, buyer: usize, item: ShopItem) -> i32 {
        if item.targeted() && self.free.get(buyer).copied().unwrap_or(false) { 0 } else { item.price() }
    }
}

#[derive(Component, Clone)]
struct ShopCaps;
#[derive(Component, Clone)]
struct ShopPrice(usize);
#[derive(Component, Clone)]
struct ShopName(usize);
#[derive(Component, Clone)]
struct ShopGot(usize);
#[derive(Component, Clone)]
struct ShopChip(usize);
#[derive(Component, Clone)]
struct ShopTarget;
#[derive(Component, Clone)]
struct ShopHint;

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
    let shelf = shop::shelf(&mstate.previous_shelf, options.len() > 1, &mut rng);
    mstate.previous_shelf.clone_from(&shelf);
    let lottery = (0..n).map(|_| rng.int(0, 5)).collect();
    *ui = ShopUi { shelf, lottery, target: first_target, used: vec![false; n], free, ..default() };
    vote_start(&mut vote, options, &roster, if cfg.monkey { 6.0 } else if cfg.autoplay { 0.5 } else { SHOP_T }, &mut rng);
    preload_candidates(&mut ld, &vote.options);
    // Покупатели стоят под афишами, проголосовавшие идут к своей карточке.
    night_bg(&mut commands, &art, scope.clone());
    for i in 0..n {
        let home = voter_home(i, n, SHOP_CARDS);
        let e = spawn_critter(&mut commands, &art, &roster, i, home);
        commands.entity(e).entry::<Transform>().and_modify(|mut t| t.scale = Vec3::splat(0.8));
        commands.entity(e).insert((scope.clone(), Voter { i, home, pos: home }));
    }
    // боты закупаются: по одной подлянке, проигравшие — всегда (даром же)
    for b in 0..n {
        if !roster.players[b].is_bot {
            continue;
        }
        let caps = roster.players[b].caps;
        let free = ui.free[b];
        if !free && (caps < 1 || !rng.chance(0.35 + 0.4 * skill.get(b))) {
            continue;
        }
        let affordable: Vec<_> = ui.shelf.iter().enumerate()
            .filter(|&(_, &it)| ui.price(b, it) <= caps && (!free || it.targeted()))
            .map(|(k, _)| k).collect();
        let Some(k) = rng.pick(&affordable) else { continue };
        let leader = lead.iter().copied().find(|&t| t != b).unwrap_or(b);
        let target = if ui.shelf[k] != ShopItem::Steal && rng.chance(0.3) { rng.int(0, n as i32) as usize } else { leader };
        let target = if target == b { leader } else { target };
        let Some(line) = try_buy(&mut roster, &mut pranks, &mut ui, b, k as u8, target as u8) else { continue };
        if !crate::net::shadow::active() {
            info!("Ларёк: {line}");
        }
    }
    let me = human.map(|h| roster.players[h].caps).unwrap_or(0);
    // Та же система координат, что и у голосующих под афишами, включая поля за 16:9.
    if human.is_none_or(|h| ui.shelf.iter().all(|&it| me < ui.price(h, it))) {
        sel.0 = SHOP_GAMES;
    }
    commands.spawn((root_center(), scope.clone())).with_children(|p| {
        let board = Node { width: Val::Px(1280.0), height: Val::Px(720.0), ..default() };
        p.spawn(board).with_children(|p| {
            let left = Node { position_type: PositionType::Absolute, left: Val::Px(46.0), top: Val::Px(34.0), width: Val::Px(398.0), flex_direction: FlexDirection::Column, ..default() };
            p.spawn(left).with_children(|p| {
                p.spawn(hbox(10.0)).with_children(|p| {
                    p.spawn(big("Ларёк", 54.0, PAPER));
                    p.spawn(grow());
                    p.spawn(ico(Icon::Cap, 32.0, T_GOLD));
                    p.spawn((big(me.to_string(), 34.0, T_GOLD), ShopCaps));
                });
                p.spawn(gap(16.0));
                for (k, it) in ui.shelf.iter().enumerate() {
                    p.spawn((Node { height: Val::Px(92.0), ..hbox(12.0) }, Row(k), Hot(k, Act::Ok))).with_children(|p| {
                        let atlas = TextureAtlas { layout: art.goods_grid.clone(), index: *it as usize };
                        p.spawn((ImageNode::from_atlas_image(art.goods.clone(), atlas), Node { width: Val::Px(84.0), height: Val::Px(84.0), ..default() }));
                        p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() }).with_children(|p| {
                            p.spawn((Text::new(it.name().to_uppercase()), display(if it.name().chars().count() > 12 { 17.0 } else { 23.0 }), TextColor(PAPER), RowText(k, PAPER), ShopName(k)));
                            p.spawn((text(it.desc(), 14.0, HUD_DIM), RowText(k, HUD_DIM)));
                        });
                        p.spawn(grow());
                        let tag = Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)), border: UiRect::all(Val::Px(2.0)), ..hbox(4.0) };
                        p.spawn((tag, ShopPrice(k), BackgroundColor(PAPER), BorderColor::all(Color::NONE), UiTransform::from_rotation(Rot2::degrees(if k % 2 == 0 { -4.0 } else { 3.0 })))).with_children(|p| {
                            p.spawn(ico(Icon::Cap, 17.0, INK));
                            p.spawn((big("", 16.0, INK), ShopPrice(k)));
                        });
                        p.spawn((
                            Node { position_type: PositionType::Absolute, right: Val::Px(0.0), padding: UiRect::axes(Val::Px(9.0), Val::Px(3.0)), border: UiRect::all(Val::Px(3.0)), display: Display::None, ..default() },
                            BackgroundColor(PAPER), BorderColor::all(STAMP), UiTransform::from_rotation(Rot2::degrees(-8.0)), ShopGot(k),
                        )).with_child(big("Взято", 18.0, STAMP));
                    });
                }
                p.spawn(gap(18.0));
                p.spawn((Text::new(""), display(19.0), TextColor(T_GOLD), ShopTarget));
                p.spawn(gap(10.0));
                p.spawn(hbox(3.0)).with_children(|p| {
                    for i in roster.ids().filter(|i| Some(*i) != human) {
                        let pl = &roster.players[i];
                        let chip = Node { width: Val::Px(41.0), height: Val::Px(46.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::bottom(Val::Px(4.0)), ..default() };
                        p.spawn((chip, BackgroundColor(T_INK), BorderColor::all(pl.color), ShopChip(i), Hot(usize::MAX, Act::Pick(i))))
                            .with_child((art.face(pl.character), Node { width: Val::Px(35.0), height: Val::Px(35.0), ..default() }));
                    }
                });
                p.spawn(gap(28.0));
                p.spawn(hbox(7.0)).with_children(|p| {
                    keycap(p, "↑ ↓");
                    p.spawn(text("товар", 15.0, PAPER));
                    keycap(p, "← →");
                    p.spawn(text("цель или игра", 15.0, PAPER));
                });
                p.spawn(gap(8.0));
                p.spawn(hbox(7.0)).with_children(|p| {
                    keycap(p, "Enter");
                    p.spawn((text("", 16.0, PAPER), ShopHint));
                });
            });
            let head = Node { position_type: PositionType::Absolute, top: Val::Px(22.0), left: Val::Px(505.0), width: Val::Px(710.0), flex_direction: FlexDirection::Column, ..default() };
            p.spawn(head).with_children(|p| vote_heading(p, &mstate, "Следующая игра", 46.0));
        });
    });
    spawn_cards(&mut commands, &art, scope, &vote.options, SHOP_GAMES, SHOP_CARDS);
}

/// Покупка из такта: проверки те же у всех. None — не продали (купил уже, не хватает, не та цель).
fn try_buy(roster: &mut Roster, pranks: &mut PendingPranks, ui: &mut ShopUi, b: usize, item: u8, target: u8) -> Option<String> {
    let item = *ui.shelf.get(item as usize)?;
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
    mut texts: Query<(&mut Text, Option<&ShopCaps>, Option<&ShopPrice>, Option<&ShopTarget>, Option<&ShopHint>)>,
    mut names: Query<(&ShopName, &mut RowText)>,
    mut chips: Query<(&ShopChip, &mut BackgroundColor)>,
    mut tags: Query<(&ShopPrice, &mut Node, &mut BackgroundColor, &mut BorderColor), (Without<ShopChip>, Without<ShopGot>, Without<TimerBar>)>,
    mut got: Query<(&ShopGot, &mut Node), Without<TimerBar>>,
    mut bars: Query<&mut Node, With<TimerBar>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let n = roster.len();
    let human = roster.me();
    // покупки этого такта (свои и чужие)
    let mut bought_now = false;
    for (s, c) in &tick.cmds {
        let (&Cmd::Buy { item, target }, Some(b)) = (c, roster.index_of(*s)) else { continue };
        if vote.winner.is_some() || vote.votes.get(b).is_some_and(Option::is_some) {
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
                ui.mine = Some(item as usize);
                sel.0 = SHOP_GAMES + ui.pick;
            }
        }
    }
    set_bar(&mut bars, if vote.winner.is_some() { 0.0 } else { 1.0 - vote.t / vote.limit.max(0.001) });
    let Some(h) = human else {
        for (mut text, _, price, _, hint) in &mut texts {
            if let Some(price) = price {
                text.0 = ui.shelf[price.0].price().to_string();
            } else if hint.is_some() {
                text.0 = "ждём следующего испытания".into();
            }
        }
        return;
    };
    let opts = vote.options.len().max(1);
    let open = vote.winner.is_none() && !vote.sent && !paused.0 && !ui.pending;
    if vote.sent || vote.winner.is_some() {
        sel.0 = SHOP_GAMES + ui.pick;
    }
    // Наведение на уже закрытую полку не должно превратить клик по товару в голос.
    let closed_shelf = ui.used[h] && sel.0 < SHOP_GAMES;
    if closed_shelf {
        sel.0 = SHOP_GAMES + ui.pick;
    }
    if open {
        sel.0 = sel.0.min(SHOP_GAMES + opts - 1);
        if sel.0 >= SHOP_GAMES {
            ui.pick = sel.0 - SHOP_GAMES;
        }
        let in_games = sel.0 >= SHOP_GAMES;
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
        if let Some(t) = input.pick
            && ui.shelf.get(sel.0).is_some_and(|it| it.targeted())
            && !ui.used[h]
            && t != h
            && t < n
        {
            ui.target = t;
            sfx.write(Sfx::Click);
        }
        if (input.left || input.right) && in_games {
            let d = if input.right { 1 } else { opts - 1 };
            ui.pick = (ui.pick + d) % opts;
            sel.0 = SHOP_GAMES + ui.pick;
            sfx.write(Sfx::Click);
        } else if (input.left || input.right) && n > 1 && ui.shelf.get(sel.0).is_some_and(|it| it.targeted()) {
            let d = if input.right { 1 } else { n - 1 };
            let mut t = (ui.target + d) % n;
            if t == h {
                t = (t + d) % n;
            }
            ui.target = t;
            sfx.write(Sfx::Click);
        }
        if input.back || ui.confirm != Some(sel.0) {
            ui.confirm = None;
        }
        if input.confirm && !closed_shelf && !bought_now {
            if sel.0 >= SHOP_GAMES {
                vote.sent = true;
                out.0.push(Cmd::Vote { pick: (sel.0 - SHOP_GAMES) as u8 });
                sfx.write(Sfx::Go);
            } else if !ui.used[h] {
                let item = ui.shelf[sel.0];
                if roster.players[h].caps < ui.price(h, item) {
                    sfx.write(Sfx::Hit);
                } else if ui.confirm == Some(sel.0) {
                    ui.pending = true;
                    ui.confirm = None;
                    out.0.push(Cmd::Buy { item: sel.0 as u8, target: ui.target as u8 });
                } else {
                    ui.confirm = Some(sel.0);
                    sfx.write(Sfx::Click);
                }
            }
        }
    }
    let caps = roster.players[h].caps;
    let free_now = ui.free[h] && !ui.used[h];
    for (sn, mut rt) in &mut names {
        let it = ui.shelf[sn.0];
        rt.1 = if ui.used[h] || caps < ui.price(h, it) { HUD_DIM } else { PAPER };
    }
    for (pr, mut tag, mut bg, mut border) in &mut tags {
        let short = caps < ui.price(h, ui.shelf[pr.0]);
        bg.set_if_neq(BackgroundColor(if short { T_RED } else { PAPER }));
        border.set_if_neq(BorderColor::all(if short { STAMP } else { Color::NONE }));
        let display = if ui.used[h] { Display::None } else { Display::Flex };
        if tag.display != display {
            tag.display = display;
        }
    }
    let selected = ui.mine.unwrap_or(sel.0);
    let self_only = ui.shelf.get(selected).is_none_or(|it| !it.targeted());
    for (c, mut bg) in &mut chips {
        bg.0 = if !self_only && c.0 == ui.target { MARKER } else { T_INK };
    }
    for (g, mut node) in &mut got {
        node.display = if ui.mine == Some(g.0) { Display::Flex } else { Display::None };
    }
    for (mut t, caps_t, price, target, hint) in &mut texts {
        let s = if caps_t.is_some() {
            caps.to_string()
        } else if let Some(pr) = price {
            if free_now && ui.shelf[pr.0].targeted() { "даром".into() } else { ui.shelf[pr.0].price().to_string() }
        } else if target.is_some() {
            let pl = &roster.players[ui.target];
            if ui.mine.is_some_and(|k| ui.shelf[k] == ShopItem::Lottery) { format!("ВЫИГРЫШ   +{}", ui.lottery[h]) }
            else if selected >= SHOP_GAMES { String::new() }
            else if self_only { ui.shelf[selected].name().to_uppercase() } else { format!("КОМУ   /   {}   ·   {} кр.", pl.name, pl.caps) }
        } else if hint.is_some() {
            if vote.sent { "голос принят" }
            else if vote.winner.is_some() { "голосование завершено" }
            else if ui.pending { "покупаем…" }
            else if sel.0 >= SHOP_GAMES { "голосовать" }
            else if caps < ui.price(h, ui.shelf[sel.0]) { "не хватает крышек" }
            else if ui.confirm.is_some() { "подтвердить   ·   Esc отменить" }
            else { "выбрать товар" }.into()
        } else {
            continue;
        };
        if t.0 != s {
            t.0 = s;
        }
    }
}

// ================================================================= пьедестал

/// По сети через минуту все сами возвращаются в подвал.
const PODIUM_NET_T: f32 = 60.0;
/// Плиты пьедестала по местам (раскладка 1280×720): центр, верх, высота.
/// Плиты 1-2-3 (интерфейс 1280×720): середина, верх, высота — сомкнутые, как в ките; и во сколько раз крупнее чушпан на плите.
const PODIUM: [(f32, f32, f32, f32); 3] = [(640.0, 452.0, 178.0, 2.3), (336.0, 504.0, 126.0, 1.8), (944.0, 529.0, 101.0, 1.7)];
const PODIUM_W: f32 = 304.0;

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
    let mut rest = 0;
    for (k, &i) in order.iter().enumerate() {
        let (pos, anim, scale) = if k < 3 {
            // стоят на плитах в рост, как в ките
            let (cx, top, _, scale) = PODIUM[k];
            (Vec2::new((cx - 640.0) / 4.0, (360.0 - top) / 4.0 - 2.0), Anim::Win, scale)
        } else {
            // остальные спят по краям крыши, за плитами
            let (side, j) = (rest % 2, rest / 2);
            rest += 1;
            (Vec2::new(if side == 0 { -1.0 } else { 1.0 } * (124.0 + j as f32 * 11.0), -58.0 - (j % 2) as f32 * 9.0), Anim::Sleep, 1.0)
        };
        let e = spawn_critter(&mut commands, &art, &roster, i, pos);
        commands.entity(e).insert(scope.clone()).remove::<YSort>();
        commands.entity(e).entry::<Critter>().and_modify(move |mut c| c.anim = anim);
        commands.entity(e).entry::<Transform>().and_modify(move |mut t| {
            t.translation.z = 10.0;
            t.scale = Vec3::new(scale, scale, 1.0);
        });
    }
    let mut table = String::new();
    for (k, &i) in order.iter().enumerate() {
        let p = &roster.players[i];
        table.push_str(&format!("{}. {:<10} {} кр.{}\n", k + 1, p.name, p.caps, if p.you { "  ← ты" } else { "" }));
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
    // плиты пьедестала: место, имя, крышечки; первая — золотая
    for (k, &i) in order.iter().take(3).enumerate() {
        let (cx, top, h, _) = PODIUM[k];
        let pl = &roster.players[i];
        let gold = k == 0;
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
                scope.clone(),
            ))
            .with_children(|p| {
                p.spawn((Text::new((k + 1).to_string()), display(60.0), TextColor(fg)));
                p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() }).with_children(|p| {
                    p.spawn((big(pl.name.clone(), 24.0, fg), Node { align_self: AlignSelf::Start, ..default() }));
                    p.spawn(hbox(8.0)).with_children(|p| {
                        p.spawn(ico(Icon::Cap, 22.0, if gold { T_INK } else { T_GOLD }));
                        p.spawn((Text::new(pl.caps.to_string()), display(20.0), TextColor(if gold { T_INK } else { T_GOLD })));
                        if pl.you {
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
            for (k, &i) in order.iter().enumerate().skip(3) {
                let pl = &roster.players[i];
                p.spawn(chip(if pl.you { T_ORANGE } else { PAPER }, T_INK)).with_children(|p| {
                    p.spawn(text((k + 1).to_string(), SMALL, T_INK));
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

    #[test]
    fn raid_jump_keys_preserve_running_speed() {
        let settings = Settings::default();
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyD);
        keys.press(KeyCode::KeyW);
        let jump = keyboard_intent(Game::Raid, &settings, &keys);
        assert!(jump.action);
        assert_eq!(jump.mv, Vec2::X);
        let drive = keyboard_intent(Game::Zhiguli, &settings, &keys);
        assert!(!drive.action && drive.mv.y > 0.);
        keys.clear();
        assert!(keys.pressed(KeyCode::KeyW));
        assert!(!keyboard_intent(Game::Raid, &settings, &keys).action);
        keys.release(KeyCode::KeyW);
        keys.press(KeyCode::Space);
        assert!(keyboard_intent(Game::Raid, &settings, &keys).action);
    }

    #[test]
    fn shop_effects_and_icons_only_last_one_round() {
        let mut state = MatchState::default();
        let mut pending = PendingPranks(vec![(0, ShopItem::Bucket, 1), (0, ShopItem::Banana, 1), (0, ShopItem::Energy, 0)]);
        let mut effects = Effects(vec![PlayerEffects::default(); 2]);
        let mut rng = GameRng(StdRng::seed_from_u64(7));
        apply_round_pranks(&mut state, &mut pending, &mut effects, &mut rng, 30.0);
        assert_eq!(state.pranks.len(), 3);
        assert!(pending.0.is_empty());
        assert_eq!(effects.0[1].bucket, 3.0);
        assert!(effects.0[1].banana_at.is_some());
        assert_eq!(effects.0[0].speed, 1.25);
        state.sub = 1;
        apply_round_pranks(&mut state, &mut pending, &mut effects, &mut rng, 30.0);
        assert!(state.pranks.is_empty());
        assert_eq!(effects.0[1].bucket, 0.0);
        assert!(effects.0[1].banana_at.is_none());
        assert_eq!(effects.0[0].speed, PlayerEffects::default().speed);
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
    fn rotating_shelf_is_shared_and_varied() {
        use ShopItem::*;
        let mut a = GameRng(StdRng::seed_from_u64(17));
        let mut b = a.clone();
        let mut prev = vec![];
        let mut seen = [false; 20];
        let mut rare = 0;
        for i in 0..5000 {
            let voting = i % 2 == 0;
            let items = shop::shelf(&prev, voting, &mut a);
            assert_eq!(items, shop::shelf(&prev, voting, &mut b));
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
    fn police_freezes_only_opponents_and_respects_protection() {
        use ShopItem::*;
        let mut roster = shop_world().remove_resource::<Roster>().unwrap();
        let mut rng = GameRng(StdRng::seed_from_u64(5));
        for (protection, expected) in [(Energy, [0., 1.]), (Seeds, [0., 0.5]), (Mirror, [1., 0.]), (Belt, [0., 0.]), (Cap, [0., 0.])] {
            let mut pending = PendingPranks(vec![(0, Police, 0), (1, protection, 1)]);
            shop::settle(&mut pending, &mut roster, &mut rng);
            let mut effects = Effects(vec![PlayerEffects::default(); 2]);
            shop::activate(&pending.0, &mut effects, &mut rng, 30.);
            assert_eq!([effects.0[0].stun, effects.0[1].stun], expected);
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
        shop::settle(&mut pending, &mut roster, &mut rng);
        assert_eq!((roster.players[0].caps, roster.players[1].caps), (0, 3));
        let mut pending = PendingPranks(vec![(0, Magnet, 0)]);
        shop::settle(&mut pending, &mut roster, &mut rng);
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
            shelf: vec![Lottery, Brick, Belt, Bucket],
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
        let mut effects = Effects(vec![PlayerEffects::default(); 2]);
        let mut rng = GameRng(StdRng::seed_from_u64(3));
        apply_round_pranks(&mut state, &mut pending, &mut effects, &mut rng, 30.);
        state.sub = 1;
        state.points = vec![1, 0];
        apply_round_pranks(&mut state, &mut pending, &mut effects, &mut rng, 30.);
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

    fn shop_world() -> World {
        let player = |i| PlayerInfo { name: "x".into(), character: 0, hat: 0, is_bot: false, caps: 0, mess: 0, color: PAPER, slot: Some(i), you: i == 0 };
        let mut w = World::new();
        w.insert_resource(Roster { players: vec![player(0), player(1)] });
        w.insert_resource(ShopUi { shelf: vec![ShopItem::Banana, ShopItem::Bucket, ShopItem::Energy, ShopItem::Steal], target: 1, used: vec![false; 2], free: vec![true, false], ..default() });
        w.insert_resource(VoteUi { options: vec![Game::Kucha, Game::Kanat], ..default() });
        w.init_resource::<PendingPranks>();
        w.init_resource::<TickIn>();
        w.init_resource::<Paused>();
        w.init_resource::<Outbox>();
        w.init_resource::<Messages<Sfx>>();
        w
    }

    #[test]
    fn shop_prices_follow_freebie_balance_and_purchase() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = shop_world();
        w.insert_resource(Sel(0));
        w.init_resource::<MenuInput>();
        let tag = |k| (ShopPrice(k), Node::default(), BackgroundColor(PAPER), BorderColor::all(Color::NONE));
        let banana = w.spawn(tag(ShopItem::Banana as usize)).id();
        let steal = w.spawn(tag(ShopItem::Steal as usize)).id();
        w.run_system_once(shop_update).unwrap();
        assert_eq!(w.get::<BackgroundColor>(steal).unwrap().0, PAPER, "даром даже с нулём крышек");
        w.resource_mut::<ShopUi>().free[0] = false;
        w.resource_mut::<Roster>().players[0].caps = 2;
        w.run_system_once(shop_update).unwrap();
        assert_eq!(w.get::<BackgroundColor>(banana).unwrap().0, PAPER);
        assert_eq!(w.get::<BackgroundColor>(steal).unwrap().0, T_RED);
        w.resource_mut::<Roster>().players[0].caps = 1;
        w.run_system_once(shop_update).unwrap();
        assert_eq!(w.get::<BackgroundColor>(banana).unwrap().0, T_RED);
        w.resource_mut::<ShopUi>().used[0] = true;
        w.run_system_once(shop_update).unwrap();
        assert_eq!(w.get::<Node>(banana).unwrap().display, Display::None);
    }

    #[test]
    fn shop_confirm_cancel_and_vote() {
        use bevy::ecs::system::RunSystemOnce;
        let mut w = shop_world();
        let mut step = |row, back: bool, cmds| {
            w.insert_resource(Sel(row));
            w.insert_resource(MenuInput { confirm: !back, back, ..default() });
            w.resource_mut::<TickIn>().cmds = cmds;
            w.run_system_once(shop_update).unwrap();
            std::mem::take(&mut w.resource_mut::<Outbox>().0)
        };
        let buy = Cmd::Buy { item: 0, target: 1 };
        assert!(step(0, false, vec![]).is_empty());
        assert!(step(0, true, vec![]).is_empty());
        assert!(step(0, false, vec![]).is_empty());
        assert_eq!(step(0, false, vec![]), [buy.clone()]);
        assert!(step(0, false, vec![]).is_empty(), "ждём такта");
        assert!(step(0, false, vec![(0, buy)]).is_empty(), "повторный клик не голосует");
        assert_eq!(step(SHOP_GAMES + 1, false, vec![]), [Cmd::Vote { pick: 1 }]);
        assert_eq!(w.resource::<PendingPranks>().0.len(), 1);
    }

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
    r.comp::<ReadyDots>();
    r.comp::<ReadyFace>();
    r.comp::<ReadyOver>();
    r.comp::<Card>();
    r.comp::<CardText>();
    r.comp::<CardWin>();
    r.comp::<Voter>();
    r.comp::<PrankIcon>();
    r.comp::<PrankDone>();
    r.comp::<ShopGot>();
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
    r.comp::<ShopTarget>();
    r.comp::<ShopHint>();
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
