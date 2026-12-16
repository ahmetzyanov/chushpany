//! Ход ночи: меню → подвал (лобби) → испытания (серии раундов) → итоги/беда → ларёк → … → рассвет → пьедестал.
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use bevy::window::PrimaryWindow;

use crate::art::{Art, CHARACTERS, HATS};
use crate::audio::Sfx;
use crate::common::*;
use crate::minigames::{Game, GameInfo, Mode};
use crate::palette;
use crate::scenery;
use crate::settings::{open_settings, settings_update, Bind, Settings, SettingsUi};
use crate::ui::*;

#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum AppState {
    #[default]
    Boot,
    Menu,
    Lobby,
    /// Сцена мини-игры уже на экране, поверх карточка с правилами (или счёт серии между раундами).
    Intro,
    MiniGame,
    Results,
    Shop,
    Podium,
}

/// Настройки запуска (из командной строки).
#[derive(Resource, Clone, Debug)]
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
}

#[derive(Resource, Clone, Debug)]
pub struct LobbySettings {
    pub character: usize,
    pub hat: usize,
    pub bots: usize,
    pub difficulty: Difficulty,
    /// Испытаний (мини-игр) за ночь.
    pub rounds: usize,
    /// Раундов в каждом испытании: итог по сумме, меньше решает случай.
    pub repeats: usize,
}

impl Default for LobbySettings {
    fn default() -> Self {
        LobbySettings { character: 0, hat: 2, bots: 5, difficulty: Difficulty::Normal, rounds: 5, repeats: 3 }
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
    pub schedule: Vec<Game>,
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
        self.round + 1 == self.schedule.len()
    }
}

/// Строка подсказки от мини-игры, показывается в правом верхнем углу (счёт, этаж и т. п.).
#[derive(Resource, Default)]
pub struct HudLine(pub String);

/// Состояние паузы.
#[derive(Resource, Default)]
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
}

#[allow(clippy::too_many_arguments)]
fn read_input(
    cfg: Res<Config>,
    settings: Res<Settings>,
    mut rng: ResMut<GameRng>,
    mut monkey: Local<(Intent, f32)>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    roster: Res<Roster>,
    mut intents: ResMut<Intents>,
    mut menu: ResMut<MenuInput>,
    mut prev_stick: Local<Vec2>,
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
    }
    let ps = *prev_stick;
    let edge = |now: f32, before: f32| now > 0.5 && before <= 0.5;
    // стрелки, Enter и Esc в меню работают всегда, как бы ни переназначили клавиши
    let kjc = |c: KeyCode| keys.just_pressed(c);
    *menu = MenuInput {
        up: kj(Bind::Up) || kjc(KeyCode::ArrowUp) || edge(stick.y, ps.y),
        down: kj(Bind::Down) || kjc(KeyCode::ArrowDown) || edge(-stick.y, -ps.y),
        left: kj(Bind::Left) || kjc(KeyCode::ArrowLeft) || edge(-stick.x, -ps.x),
        right: kj(Bind::Right) || kjc(KeyCode::ArrowRight) || edge(stick.x, ps.x),
        confirm: kjc(KeyCode::Enter) || kjc(KeyCode::NumpadEnter) || kj(Bind::Action) || pad_confirm,
        back: kjc(KeyCode::Escape) || kjc(KeyCode::Backspace) || pad_back,
        pick: None,
    };
    *prev_stick = stick;
    if cfg.monkey {
        // ponytail: случайное нажатие кнопок вместо клавиатуры, только для проверок
        monkey.1 -= time.delta_secs();
        if monkey.1 <= 0.0 {
            monkey.1 = rng.range(0.2, 1.0);
            let a = rng.range(0.0, std::f32::consts::TAU);
            monkey.0.mv = if rng.chance(0.2) { Vec2::ZERO } else { Vec2::from_angle(a) };
            monkey.0.action_held = rng.chance(0.3);
            monkey.0.alt_held = rng.chance(0.1);
        }
        it = Intent { action: rng.chance(0.05), alt: rng.chance(0.01), ..monkey.0 };
    }
    for (i, p) in roster.players.iter().enumerate() {
        if !p.is_bot {
            intents.set(i, it);
        }
    }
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
                Act::Ok => menu.confirm = true,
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

#[derive(Component)]
struct LobbyValue(usize);
#[derive(Component)]
struct LobbyName;
#[derive(Component)]
struct LobbyPreview;
#[derive(Component)]
struct LobbyInfoText;
#[derive(Component)]
struct LobbyEstimate;
#[derive(Component)]
struct IntroButton;
#[derive(Component)]
struct IntroAfk;
/// Карточка перед раундом: игрок нажал «Готов!», идёт отсчёт.
#[derive(Component)]
struct IntroReady(bool);
#[derive(Component)]
struct HudTimer;
#[derive(Component)]
struct HudBar;
#[derive(Component)]
struct HudRight;
#[derive(Component)]
struct PauseRoot;
#[derive(Component)]
struct ResultsButton;
#[derive(Component)]
struct StateTimer(f32);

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
            .init_resource::<Sel>()
            .add_systems(Startup, (crate::ui::install_font, setup_camera, setup_art))
            .add_systems(Update, ((read_input, mouse_ui).chain().in_set(GameSet::Input), pixel_perfect, paint_rows.in_set(GameSet::Visual)))
            .add_systems(Update, boot.run_if(in_state(AppState::Boot)))
            .add_systems(OnEnter(AppState::Menu), enter_menu)
            .add_systems(Update, menu_update.after(after_input()).run_if(in_state(AppState::Menu)))
            .add_systems(OnEnter(AppState::Lobby), enter_lobby)
            .add_systems(Update, lobby_update.after(after_input()).run_if(in_state(AppState::Lobby)))
            .add_systems(OnEnter(AppState::Intro), enter_intro)
            .add_systems(Update, intro_update.after(after_input()).run_if(in_state(AppState::Intro)))
            .add_systems(OnEnter(AppState::MiniGame), enter_minigame)
            .add_systems(Update, (minigame_clock.in_set(GameSet::Input), round_over.after(GameSet::Logic), hud_update).run_if(in_state(AppState::MiniGame)))
            .add_systems(Update, pause_update.after(after_input()).run_if(in_state(AppState::MiniGame).or_else(in_state(AppState::Intro))))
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

fn boot(mut next: ResMut<NextState<AppState>>, cfg: Res<Config>, mut lobby: ResMut<LobbySettings>, mut rng: ResMut<GameRng>) {
    lobby.character = rng.int(0, CHARACTERS.len() as i32) as usize;
    if let Some(b) = cfg.bots {
        lobby.bots = b.clamp(1, 7);
    }
    if let Some(r) = cfg.rounds {
        lobby.rounds = r.max(1);
    }
    if let Some(r) = cfg.repeats {
        lobby.repeats = r.clamp(1, 9);
    }
    next.set(if cfg.autoplay { AppState::Lobby } else { AppState::Menu });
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
                p.spawn(text(*what, 16.0, INK));
            });
        }
    });
}

/// Строка таблицы игроков на бумаге: место, мордочка, цвет, имя, печати, справа — что передали в `right`.
/// Своя строка выделена жёлтым маркером.
fn player_row(p: &mut ChildSpawnerCommands, art: &Art, pl: &PlayerInfo, place: usize, tags: &[(&str, Color)], right: impl FnOnce(&mut ChildSpawnerCommands)) {
    let bg = if !pl.is_bot { MARKER } else { Color::NONE };
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(1.0)), border: UiRect::bottom(Val::Px(2.0)), ..hbox(10.0) },
        BackgroundColor(bg),
        BorderColor::all(PAPER_LINE),
    ))
    .with_children(|p| {
        p.spawn((text(format!("{}.", place + 1), 16.0, place_color(place)), Node { width: Val::Px(24.0), ..default() }));
        p.spawn(icon(art.chars[pl.character].clone(), 32.0, 32.0));
        p.spawn(swatch(pl.color));
        p.spawn(text(pl.name.clone(), 16.0, INK));
        if !pl.is_bot {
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
        p.spawn(text(caps.to_string(), 16.0, INK));
        p.spawn(icon(art.cap.clone(), 20.0, 20.0));
    });
}

fn plural(n: usize, one: &'static str, few: &'static str, many: &'static str) -> &'static str {
    match (n % 10, n % 100) {
        (1, x) if x != 11 => one,
        (2..=4, x) if !(12..=14).contains(&x) => few,
        _ => many,
    }
}

// ================================================================= меню

/// В браузере выходить некуда: «Выход» убран, Esc в меню ничего не закрывает.
const WEB: bool = cfg!(target_arch = "wasm32");
const MENU_ITEMS: &[&str] = if WEB { &["Одиночная игра", "Мультиплеер", "Как играть", "Настройки"] } else { &["Одиночная игра", "Мультиплеер", "Как играть", "Настройки", "Выход"] };
/// Строка сетевой игры: видна, но пока недоступна.
const MENU_MULTI: usize = 1;

#[derive(Component)]
struct MenuToast;

fn enter_menu(mut commands: Commands, art: Res<Art>, mut rng: ResMut<GameRng>, mut sel: ResMut<Sel>) {
    sel.0 = 0;
    let scope = DespawnOnExit(AppState::Menu);
    scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    // зверьё во дворе
    let mut picks: Vec<usize> = (0..CHARACTERS.len()).collect();
    rng.shuffle(&mut picks);
    for (n, &c) in picks.iter().take(6).enumerate() {
        let x = -130.0 + n as f32 * 52.0 + rng.range(-6.0, 6.0);
        let y = -30.0 - rng.range(0.0, 40.0);
        let hat = rng.int(0, HATS.len() as i32) as usize;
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
            p.spawn(text_center("ночные игрища двора дома 14", 16.0, INK_SOFT));
            p.spawn(rule());
            for (i, s) in MENU_ITEMS.iter().enumerate() {
                if i == MENU_MULTI {
                    p.spawn((
                        Node { padding: UiRect::axes(Val::Px(16.0), Val::Px(2.0)), justify_content: JustifyContent::Center, border: UiRect::all(Val::Px(2.0)), ..hbox(12.0) },
                        BackgroundColor(Color::NONE),
                        BorderColor::all(Color::NONE),
                        Row(i),
                        Hot(i, Act::Ok),
                    ))
                    .with_children(|p| {
                        p.spawn((text(*s, 32.0, INK_SOFT), RowText(i, true)));
                        stamp(p, "скоро", STAMP);
                    });
                } else {
                    row_button(p, i, *s, 32.0, Color::NONE);
                }
            }
            p.spawn((text_center("", 16.0, STAMP), MenuToast));
            p.spawn(rule());
            hints(p, &keys(&[("↑↓", "выбор"), ("Enter", "ок")]));
        });
    });
}

#[derive(Component)]
struct HelpOverlay;

#[allow(clippy::too_many_arguments)]
fn menu_update(
    mut commands: Commands,
    input: Res<MenuInput>,
    settings: Res<Settings>,
    mut sui: ResMut<SettingsUi>,
    mut sel: ResMut<Sel>,
    help: Query<Entity, With<HelpOverlay>>,
    mut toast: Query<&mut Text, With<MenuToast>>,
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
        sfx.write(if sel.0 == MENU_MULTI { Sfx::Hit } else { Sfx::Go });
        match sel.0 {
            0 => {
                next.set(AppState::Lobby);
            }
            MENU_MULTI => {
                if let Ok(mut t) = toast.single_mut() {
                    t.0 = "Игра по сети скоро. Пока — ты против ботов.".into();
                }
            }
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
    ("1. Испытание", "мини-игра из нескольких коротких раундов, очки по сумме.\nПеред первым раундом — карточка с правилами, игра ждёт «Готов!»."),
    ("2. Итоги", "крышечки за место в серии: чем выше, тем больше. Последнего\nждёт беда — он грязнеет до конца ночи, но остаётся в игре."),
    ("3. Ларёк", "одна подлянка за визит, действует всё следующее испытание.\nПоследнему в серии первая подлянка даром — месть."),
    ("4. Рассвет", "последнее испытание, крышечки за него двойные.\nОтыграться можно до самого утра."),
];

fn spawn_help(commands: &mut Commands, s: &Settings) {
    commands
        .spawn((root_center(), HelpOverlay, Modal(10), DespawnOnExit(AppState::Menu), GlobalZIndex(10), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55))))
        .with_children(|p| {
            p.spawn(panel(900.0)).with_children(|p| {
                tape(p);
                p.spawn(title("Как играть", 48.0));
                p.spawn(text_center("Одна ночь во дворе — цепочка коротких испытаний.\nУ кого к утру больше всех пивных крышечек, тот и главный на районе.", 16.0, INK));
                p.spawn(rule());
                for (head, body) in HELP_STEPS {
                    p.spawn(Node { align_items: AlignItems::FlexStart, ..hbox(12.0) }).with_children(|p| {
                        p.spawn((text(*head, 16.0, STAMP), Node { width: Val::Px(140.0), flex_shrink: 0.0, ..default() }));
                        p.spawn(text(*body, 16.0, INK));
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
                p.spawn(text_center("Геймпад: стик — бегать, A — действие, X или правый курок — второе, Start — пауза.\nКлавиши меняются в настройках. В меню работает и мышь.", 16.0, INK_SOFT));
                primary_button(p, "Понятно", ());
            });
        });
}

// ================================================================= лобби (подвал)

const LOBBY_ROWS: usize = 7;
const LOBBY_LABELS: [&str; LOBBY_ROWS - 1] = ["Зверёк", "Шапка", "Соседи-боты", "Боты", "Испытаний", "Раундов в каждом"];
const ROUND_OPTS: [usize; 3] = [3, 5, 8];
const REPEAT_OPTS: [usize; 4] = [1, 2, 3, 5];

/// Строка-переключатель «Название   ◀ значение ▶».
fn spinner_row(p: &mut ChildSpawnerCommands, row: usize, label: &str) {
    p.spawn((Node { padding: UiRect::axes(Val::Px(12.0), Val::Px(2.0)), ..hbox(6.0) }, BackgroundColor(Color::NONE), Row(row), Hot(row, Act::Select))).with_children(|p| {
        p.spawn((text(label, 16.0, INK), RowText(row, false), Node { width: Val::Px(160.0), flex_shrink: 0.0, ..default() }));
        p.spawn(grow());
        p.spawn((text_center("◀", 16.0, INK), RowText(row, false), Hot(row, Act::Left), Node { width: Val::Px(28.0), ..default() }));
        p.spawn((text_center("", 16.0, INK), RowText(row, false), LobbyValue(row), Hot(row, Act::Right), Node { width: Val::Px(220.0), ..default() }));
        p.spawn((text_center("▶", 16.0, INK), RowText(row, false), Hot(row, Act::Right), Node { width: Val::Px(28.0), ..default() }));
    });
}

fn spawn_lobby_preview(commands: &mut Commands, art: &Art, lobby: &LobbySettings) {
    let e = spawn_critter_look(commands, art, lobby.character, lobby.hat, 0, None, Vec2::new(-100.0, -50.0));
    commands.entity(e).insert((LobbyPreview, DespawnOnExit(AppState::Lobby))).remove::<YSort>();
    commands.entity(e).entry::<Transform>().and_modify(|mut t| {
        t.scale = Vec3::splat(4.0);
        t.translation.z = 10.0;
    });
}

fn enter_lobby(mut commands: Commands, art: Res<Art>, lobby: Res<LobbySettings>, cfg: Res<Config>, mut sel: ResMut<Sel>) {
    sel.0 = LOBBY_ROWS - 1;
    let scope = DespawnOnExit(AppState::Lobby);
    // подвал: тёмные трубы и лампочка
    scenery::rect(&mut commands, scope.clone(), 0.0, 0.0, 320.0, 180.0, Color::srgb(0.16, 0.13, 0.18), 0.0);
    scenery::rect(&mut commands, scope.clone(), 0.0, 140.0, 320.0, 40.0, Color::srgb(0.24, 0.2, 0.24), 0.1);
    scenery::rect(&mut commands, scope.clone(), 0.0, 20.0, 320.0, 4.0, palette::RUST, 0.2);
    scenery::rect(&mut commands, scope.clone(), 0.0, 30.0, 320.0, 3.0, palette::STEEL_BLUE, 0.2);
    scenery::rect(&mut commands, scope.clone(), 60.0, 0.0, 1.0, 40.0, palette::INK, 0.3);
    scenery::rect(&mut commands, scope.clone(), 57.0, 40.0, 7.0, 6.0, palette::LAMP, 0.3);
    for i in 0..30 {
        let s = i as f32;
        scenery::rect(&mut commands, scope.clone(), 60.0 - s, 46.0 + s * 3.0, 1.0 + s * 2.0, 1.0, Color::srgba(1.0, 0.85, 0.4, 0.06), 0.25);
    }
    spawn_lobby_preview(&mut commands, &art, &lobby);
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexStart,
                padding: UiRect::all(Val::Px(30.0)),
                ..default()
            },
            scope.clone(),
        ))
        .with_children(|p| {
            // слева карточка зверька, под ней стоит большое превью
            p.spawn(Node { width: Val::Px(470.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(10.0), ..default() }).with_children(|p| {
                p.spawn(hud_text("ПОДВАЛ", 48.0, HUD_TEXT));
                p.spawn(hud_text("Зверёк и шапка только для вида: умений нет.", 16.0, HUD_DIM));
                p.spawn(panel(470.0)).with_children(|p| {
                    tape(p);
                    p.spawn((text("", 32.0, INK), shadow(32.0, TITLE_SHADOW), LobbyName));
                    p.spawn((text("", 16.0, INK), LobbyInfoText));
                });
            });
            p.spawn(panel(600.0)).with_children(|p| {
                tape(p);
                p.spawn(title("Настройки ночи", 32.0));
                for (i, l) in LOBBY_LABELS.iter().enumerate() {
                    spinner_row(p, i, l);
                }
                p.spawn((text_center("", 16.0, INK_SOFT), LobbyEstimate));
                row_button(p, LOBBY_ROWS - 1, "Начать ночь ▶", 32.0, INK);
                p.spawn(rule());
                hints(p, &keys(&[("↑↓", "строка"), ("←→", "менять"), ("Enter", "начать"), ("Esc", "назад")]));
            });
        });
    if cfg.autoplay {
        commands.spawn((StateTimer(0.3), scope));
    }
}

fn diff_name(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "сонные",
        Difficulty::Normal => "бодрые",
        Difficulty::Hard => "злые",
    }
}

#[allow(clippy::too_many_arguments)]
fn lobby_update(
    mut commands: Commands,
    input: Res<MenuInput>,
    cfg: Res<Config>,
    art: Res<Art>,
    mut lobby: ResMut<LobbySettings>,
    mut sel: ResMut<Sel>,
    mut texts: Query<(&mut Text, Option<&LobbyValue>, Option<&LobbyName>, Option<&LobbyInfoText>, Option<&LobbyEstimate>)>,
    preview: Query<Entity, With<LobbyPreview>>,
    timer: Query<&StateTimer>,
    mut sfx: MessageWriter<Sfx>,
    mut start: StartMatch,
) {
    let auto_go = cfg.autoplay && timer.iter().any(|t| t.0 <= 0.0);
    if input.back && !cfg.autoplay {
        start.next.set(AppState::Menu);
        return;
    }
    sel.0 = sel.0.min(LOBBY_ROWS - 1);
    if input.up {
        sel.0 = (sel.0 + LOBBY_ROWS - 1) % LOBBY_ROWS;
        sfx.write(Sfx::Click);
    }
    if input.down {
        sel.0 = (sel.0 + 1) % LOBBY_ROWS;
        sfx.write(Sfx::Click);
    }
    let d = input.right as i32 - input.left as i32;
    let step = |opts: &[usize], v: usize| {
        let i = opts.iter().position(|x| *x == v).unwrap_or(1) as i32;
        opts[(i + d).clamp(0, opts.len() as i32 - 1) as usize]
    };
    let mut look_changed = false;
    if d != 0 {
        sfx.write(Sfx::Click);
        match sel.0 {
            0 => {
                lobby.character = (lobby.character as i32 + d).rem_euclid(CHARACTERS.len() as i32) as usize;
                look_changed = true;
            }
            1 => {
                lobby.hat = (lobby.hat as i32 + d).rem_euclid(HATS.len() as i32) as usize;
                look_changed = true;
            }
            2 => lobby.bots = (lobby.bots as i32 + d).clamp(1, 7) as usize,
            3 => {
                let all = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];
                let i = all.iter().position(|x| *x == lobby.difficulty).unwrap_or(1) as i32;
                lobby.difficulty = all[(i + d).clamp(0, 2) as usize];
            }
            4 => lobby.rounds = step(&ROUND_OPTS, lobby.rounds),
            5 => lobby.repeats = step(&REPEAT_OPTS, lobby.repeats),
            _ => {}
        }
    }
    if look_changed {
        for e in &preview {
            commands.entity(e).despawn();
        }
        spawn_lobby_preview(&mut commands, &art, &lobby);
    }
    let ch = &CHARACTERS[lobby.character];
    let values = [
        ch.name.to_string(),
        HATS[lobby.hat].name.to_string(),
        format!("{} (всего {} игроков)", lobby.bots, lobby.bots + 1),
        diff_name(lobby.difficulty).to_string(),
        format!("{} за ночь", lobby.rounds),
        format!("{} {}", lobby.repeats, plural(lobby.repeats, "раунд", "раунда", "раундов")),
    ];
    // ponytail: прикидка длительности, раунд в среднем ~50 с, карточки и ларёк ~45 с на испытание
    let minutes = (lobby.rounds * (lobby.repeats * 50 + 45)).div_ceil(60);
    for (mut t, value, name, info, est) in &mut texts {
        let s = if let Some(v) = value {
            values[v.0].clone()
        } else if name.is_some() {
            ch.name.to_string()
        } else if info.is_some() {
            format!("{}\n\nПовадка: {}\nНеряшливость: {}\n\n{}", ch.kind, ch.manner, ch.mess, ch.phrase)
        } else if est.is_some() {
            format!("Ночь примерно на {minutes} мин")
        } else {
            continue;
        };
        if t.0 != s {
            t.0 = s;
        }
    }
    if input.confirm && sel.0 != LOBBY_ROWS - 1 && !auto_go {
        // Enter на настройке переводит на «Начать ночь»: второй Enter — старт
        sel.0 = LOBBY_ROWS - 1;
        sfx.write(Sfx::Click);
    } else if input.confirm || auto_go {
        sfx.write(Sfx::Go);
        start.start(&lobby);
    }
}

/// Запуск матча из настроек лобби.
#[derive(bevy::ecs::system::SystemParam)]
pub struct StartMatch<'w> {
    cfg: Res<'w, Config>,
    roster: ResMut<'w, Roster>,
    skill: ResMut<'w, BotSkill>,
    effects: ResMut<'w, Effects>,
    intents: ResMut<'w, Intents>,
    pranks: ResMut<'w, PendingPranks>,
    rng: ResMut<'w, GameRng>,
    pub mstate: ResMut<'w, MatchState>,
    pub next: ResMut<'w, NextState<AppState>>,
}

impl StartMatch<'_> {
    pub fn start(&mut self, lobby: &LobbySettings) {
        let lobby = lobby.clone();
        let n = lobby.bots + 1;
        let mut chars: Vec<usize> = (0..CHARACTERS.len()).filter(|&c| c != lobby.character).collect();
        self.rng.shuffle(&mut chars);
        let mut players = vec![PlayerInfo {
            name: CHARACTERS[lobby.character].name.to_string(),
            character: lobby.character,
            hat: lobby.hat,
            is_bot: self.cfg.autoplay && !self.cfg.monkey,
            caps: 0,
            mess: 0,
            color: palette::PLAYER_COLORS[0],
        }];
        for i in 1..n {
            let c = chars[(i - 1) % chars.len()];
            players.push(PlayerInfo {
                name: CHARACTERS[c].name.to_string(),
                character: c,
                hat: self.rng.int(0, HATS.len() as i32) as usize,
                is_bot: true,
                caps: 0,
                mess: 0,
                color: palette::PLAYER_COLORS[i % 8],
            });
        }
        let base = match lobby.difficulty {
            Difficulty::Easy => 0.35,
            Difficulty::Normal => 0.6,
            Difficulty::Hard => 0.85,
        };
        self.skill.skill = (0..n).map(|_| (base + self.rng.range(-0.1, 0.1)).clamp(0.1, 1.0)).collect();
        self.roster.players = players;
        self.effects.0 = vec![PlayerEffects::default(); n];
        self.intents.0 = vec![Intent::default(); n];
        self.pranks.0.clear();
        let mut schedule: Vec<Game> = if let Some(g) = self.cfg.only_game {
            vec![g; lobby.rounds]
        } else {
            let mut all = Game::ALL.to_vec();
            self.rng.shuffle(&mut all);
            let mut s = Vec::new();
            while s.len() < lobby.rounds {
                s.extend(all.iter().copied());
            }
            s.truncate(lobby.rounds);
            s
        };
        if schedule.is_empty() {
            schedule.push(Game::Luzha);
        }
        let played = self.mstate.matches_played;
        *self.mstate = MatchState { schedule, repeats: lobby.repeats.max(1), matches_played: played, ..default() };
        info!("Новый матч: {} игроков, испытания: {:?} по {} раунда", n, self.mstate.schedule, self.mstate.repeats);
        self.next.set(AppState::Intro);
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
    cfg: Res<Config>,
) {
    let g = mstate.current();
    let info = g.info();
    let n = roster.len();
    game.set(g);
    hud.0.clear();
    *clock = RoundClock { elapsed: 0.0, limit: info.limit, round: mstate.round, total_rounds: mstate.schedule.len(), is_final: mstate.is_final() };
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
                    stamp(p, format!("Испытание {} из {}", mstate.round + 1, mstate.schedule.len()), INK_SOFT);
                }
                if !series.is_empty() {
                    stamp(p, series.clone(), INK);
                }
                stamp(p, info.mode.label(), mode_color(info.mode));
            });
            p.spawn(title(info.title, 48.0));
            if first {
                p.spawn(text_center(info.rules, 16.0, INK));
                p.spawn(rule());
                controls_list(p, &info, &settings);
                p.spawn(rule());
                p.spawn(text_center(format!("☠ Последнего ждёт беда: {}", info.fail), 16.0, STAMP));
                if mstate.repeats > 1 {
                    p.spawn(text_center(format!("{} {} подряд: в каждом очки за место, итог по сумме.", mstate.repeats, plural(mstate.repeats, "раунд", "раунда", "раундов")), 16.0, INK_SOFT));
                }
            } else {
                // счёт серии после прошлого раунда
                p.spawn(text_center(format!("Счёт серии после раунда {}", mstate.sub), 16.0, INK_SOFT));
                let mut order: Vec<usize> = (0..n).collect();
                order.sort_by_key(|&i| -mstate.points[i]);
                let last = mstate.sub_places.last().cloned().unwrap_or_default();
                for &i in &order {
                    let place = mstate.points.iter().filter(|&&x| x > mstate.points[i]).count();
                    let got = last.get(i).map(|&pl| n as i32 - 1 - pl as i32).unwrap_or(0).max(0);
                    let pts = mstate.points[i];
                    player_row(p, &art, &roster.players[i], place, &[], |p| {
                        p.spawn(text(format!("+{got}"), 16.0, if got > 0 { INK_GREEN } else { INK_SOFT }));
                        p.spawn((text(format!("{pts} {}", plural(pts.unsigned_abs() as usize, "очко", "очка", "очков")), 16.0, INK), TextLayout::justify(Justify::Right), Node { width: Val::Px(96.0), ..default() }));
                    });
                }
            }
            if !notes.is_empty() {
                p.spawn(text_center(format!("Подлянки из ларька: {}", notes.join(", ")), 16.0, STAMP));
            }
            p.spawn(gap(4.0));
            primary_button(p, if first { "Готов!" } else { "Поехали!" }, IntroButton);
            p.spawn((text_center("", 16.0, INK_SOFT), IntroAfk));
        });
    });
    // на правила — сколько хочешь (30 с — страховка от ушедшего за чаем); между раундами — 8 с
    let wait = if cfg.autoplay { 1.0 } else if first { 30.0 } else { 8.0 };
    commands.spawn((StateTimer(wait), IntroReady(cfg.autoplay), scope));
}

#[allow(clippy::too_many_arguments)]
fn intro_update(
    input: Res<MenuInput>,
    paused: Res<Paused>,
    mut timer: Query<(&mut StateTimer, &mut IntroReady)>,
    mut btn: Query<&mut Text, (With<IntroButton>, Without<IntroAfk>)>,
    mut afk: Query<&mut Text, (With<IntroAfk>, Without<IntroButton>)>,
    mut next: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<Sfx>,
    mut last_sec: Local<i32>,
) {
    if paused.0 {
        return;
    }
    let Ok((mut t, mut ready)) = timer.single_mut() else { return };
    if !ready.0 && (input.confirm || t.0 <= 0.0) {
        ready.0 = true;
        t.0 = 3.0;
        *last_sec = 0;
    }
    if !ready.0 {
        if let Ok(mut a) = afk.single_mut() {
            let s = if t.0 < 10.0 { format!("само начнётся через {}", t.0.ceil() as i32) } else { "Пробел, Enter или клик — и поехали".to_string() };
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
    sub.push_str(&format!("испытание {}/{}", mstate.round + 1, mstate.schedule.len()));
    // слева сверху: название и где мы
    commands.spawn((abs(Some(16.0), None, Some(10.0), None), scope.clone())).with_children(|p| {
        p.spawn(hud_text(info.title, 32.0, HUD_TEXT));
        p.spawn(hbox(8.0)).with_children(|p| {
            p.spawn(hud_text(sub, 16.0, HUD_TEXT));
            if mstate.is_final() {
                p.spawn(hud_text("×2", 16.0, HUD_BAD));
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
        .with_child((hud_text("", 16.0, HUD_TEXT), TextLayout::justify(Justify::Right), HudRight));
    // слева снизу: клавиши
    commands.spawn((abs(Some(16.0), None, None, Some(14.0)), scope)).with_children(|p| {
        let mut rows: Vec<(String, &str)> = info.controls.iter().map(|(c, w)| (settings.ctl(*c), *w)).collect();
        rows.push((settings.name(Bind::Pause), "пауза"));
        for (k, what) in rows {
            p.spawn(hbox(8.0)).with_children(|p| {
                keycap(p, k);
                p.spawn(hud_text(what, 16.0, HUD_TEXT));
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
        warn!("Мини-игра {:?} не закончилась вовремя, места случайные", mstate.current());
        let mut order: Vec<usize> = (0..n).collect();
        rng.shuffle(&mut order);
        result = Some(RoundOver::from_order(&order, n));
        forced = true;
    }
    let Some(mut r) = result else { return };
    if r.places.len() != n {
        warn!("RoundOver: мест {} вместо {}", r.places.len(), n);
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
    info!("Раунд {} ({:?}) раунд серии {}/{} места {:?}", mstate.round + 1, mstate.current(), mstate.sub + 1, mstate.repeats, r.places);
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
    info!("Испытание {} ({:?}) места {:?} крышечки {:?}", mstate.round + 1, mstate.current(), places, gained);
    mstate.last = Some(RoundSummary { game: Some(mstate.current()), places, gained, bonus, losers, note: r.note.clone(), forced });
    sfx.write(Sfx::Fail);
    next.set(AppState::Results);
}

#[allow(clippy::too_many_arguments)]
fn pause_update(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    cfg: Res<Config>,
    input: Res<MenuInput>,
    settings: Res<Settings>,
    mut sui: ResMut<SettingsUi>,
    mstate: Res<MatchState>,
    mut sel: ResMut<Sel>,
    mut paused: ResMut<Paused>,
    mut time: ResMut<Time<Virtual>>,
    roots: Query<Entity, With<PauseRoot>>,
    mut next: ResMut<NextState<AppState>>,
    mut game: ResMut<NextState<Game>>,
    mut sfx: MessageWriter<Sfx>,
) {
    if cfg.autoplay || sui.open {
        return;
    }
    let toggle = settings.just(&keys, Bind::Pause) || pads.iter().any(|p| p.just_pressed(GamepadButton::Start));
    if !paused.0 {
        if toggle {
            paused.0 = true;
            sel.0 = 0;
            time.pause();
            sfx.write(Sfx::Click);
            let info = mstate.current().info();
            commands.spawn((root_center(), PauseRoot, Modal(20), GlobalZIndex(20), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)))).with_children(|p| {
                p.spawn(panel(720.0)).with_children(|p| {
                    tape(p);
                    p.spawn(title("Пауза", 48.0));
                    p.spawn(text_center(info.title, 32.0, INK));
                    p.spawn(text_center(info.rules, 16.0, INK_SOFT));
                    controls_list(p, &info, &settings);
                    p.spawn(rule());
                    row_button(p, 0, "Продолжить", 32.0, INK);
                    row_button(p, 1, "Настройки", 16.0, Color::NONE);
                    row_button(p, 2, "Выйти в меню", 16.0, Color::NONE);
                    hints(p, &[(settings.name(Bind::Pause), "продолжить"), ("Q".into(), "выйти в меню")]);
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
    let quit = keys.just_pressed(KeyCode::KeyQ) || (input.confirm && sel.0 == 2);
    let resume = toggle || (input.confirm && sel.0 == 0);
    if quit || resume {
        paused.0 = false;
        time.unpause();
        for e in &roots {
            commands.entity(e).despawn();
        }
    }
    if quit {
        game.set(Game::None);
        next.set(AppState::Menu);
    }
}

// ================================================================= итоги испытания и беда

fn standings(roster: &Roster) -> Vec<usize> {
    let mut v: Vec<usize> = roster.ids().collect();
    v.sort_by_key(|&i| -roster.players[i].caps);
    v
}

fn enter_results(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mstate: Res<MatchState>, cfg: Res<Config>) {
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
                    p.spawn(text_center(note.clone(), 16.0, INK_BLUE));
                }
                if series {
                    p.spawn(text_center("места по раундам · очки серии · крышечки", 16.0, INK_SOFT));
                }
                for &i in &order {
                    let pl = &roster.players[i];
                    let loser = sum.losers.contains(&i);
                    let tags: &[(&str, Color)] = if loser { &[("беда", STAMP)] } else { &[] };
                    let (g, b, caps) = (sum.gained[i], sum.bonus.get(i).copied().unwrap_or(0), pl.caps);
                    let by_round: Vec<String> = mstate.sub_places.iter().map(|pl| (pl[i] + 1).to_string()).collect();
                    let pts = mstate.points.get(i).copied().unwrap_or(0);
                    player_row(p, &art, pl, sum.places[i] as usize, tags, |p| {
                        if b > 0 {
                            p.spawn(text(format!("+{b} за предательство"), 16.0, INK_BLUE));
                        }
                        if series {
                            p.spawn(text(by_round.join(" · "), 16.0, INK_SOFT));
                            p.spawn((text(pts.to_string(), 16.0, INK), TextLayout::justify(Justify::Right), Node { width: Val::Px(32.0), ..default() }));
                        }
                        p.spawn((text(format!("+{g}"), 16.0, if g > 0 { INK_GREEN } else { INK_SOFT }), TextLayout::justify(Justify::Right), Node { width: Val::Px(40.0), ..default() }));
                        caps_label(p, &art, caps);
                    });
                }
                p.spawn(text_center(loser_line, 16.0, STAMP));
                primary_button(p, "", ResultsButton);
            });
        });
    commands.spawn((StateTimer(if cfg.autoplay { 0.8 } else { 15.0 }), scope));
}

fn results_update(
    input: Res<MenuInput>,
    timer: Query<&StateTimer>,
    mut btn: Query<&mut Text, With<ResultsButton>>,
    mut mstate: ResMut<MatchState>,
    mut next: ResMut<NextState<AppState>>,
    mut armed: Local<f32>,
    time: Res<Time>,
) {
    *armed += time.delta_secs();
    let left = timer.iter().map(|t| t.0).next().unwrap_or(0.0);
    if let Ok(mut t) = btn.single_mut() {
        let base = if mstate.is_final() { "К пьедесталу ▶" } else { "В ларёк ▶" };
        let s = format!("{base} {}", left.ceil().max(0.0) as i32);
        if t.0 != s {
            t.0 = s;
        }
    }
    let done = left <= 0.0 || (input.confirm && *armed > 1.0);
    if !done {
        return;
    }
    *armed = 0.0;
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

#[derive(Resource, Default)]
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

#[derive(Component)]
struct ShopCaps;
#[derive(Component)]
struct ShopPrice(usize);
#[derive(Component)]
struct ShopName(usize);
#[derive(Component)]
struct ShopChip(usize);
#[derive(Component)]
struct ShopChipText(usize);
#[derive(Component)]
struct ShopTargetLabel;
#[derive(Component)]
struct ShopLog;
#[derive(Component)]
struct ShopFooter;
#[derive(Component)]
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
    cfg: Res<Config>,
) {
    let scope = DespawnOnExit(AppState::Shop);
    let n = roster.len();
    let human = roster.players.iter().position(|p| !p.is_bot);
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
    let next = mstate.current().info();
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
                    p.spawn(text("у тебя", 16.0, INK_SOFT));
                    p.spawn((text(me.to_string(), 32.0, INK), ShopCaps));
                    p.spawn(icon(art.cap.clone(), 20.0, 20.0));
                });
                p.spawn(text(
                    format!("Дальше: {}, {} {}. Одна покупка за визит,\nподлянка действует всё следующее испытание.", next.title, mstate.repeats, plural(mstate.repeats, "раунд", "раунда", "раундов")),
                    16.0,
                    INK_SOFT,
                ));
                p.spawn((chip(MARKER, INK), ShopBanner)).with_child(text("Ты был последним — первая подлянка даром. Месть!", 16.0, INK));
                for (k, it) in ShopItem::ALL.iter().enumerate() {
                    let (img, w, h) = it.icon(&art);
                    p.spawn((Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(3.0)), ..hbox(10.0) }, BackgroundColor(Color::NONE), Row(k), Hot(k, Act::Ok))).with_children(|p| {
                        p.spawn(Node { width: Val::Px(44.0), justify_content: JustifyContent::Center, flex_shrink: 0.0, ..default() }).with_child(icon(img, w, h));
                        p.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|p| {
                            p.spawn((text(it.name(), 16.0, INK), RowText(k, false), ShopName(k)));
                            p.spawn((text(it.desc(), 16.0, INK_SOFT), RowText(k, true)));
                        });
                        p.spawn(grow());
                        // ценник
                        p.spawn(chip(MARKER, INK)).with_children(|p| {
                            p.spawn((text("", 16.0, INK), ShopPrice(k)));
                            p.spawn(icon(art.cap.clone(), 20.0, 20.0));
                        });
                    });
                }
                p.spawn(rule());
                // цель: фишки соперников, жмутся мышью или ←→
                p.spawn(Node { flex_wrap: FlexWrap::Wrap, row_gap: Val::Px(6.0), ..hbox(6.0) }).with_children(|p| {
                    p.spawn((text("Кому:", 16.0, INK), ShopTargetLabel, Node { width: Val::Px(96.0), ..default() }));
                    for i in 0..n {
                        if Some(i) == human {
                            continue;
                        }
                        let pl = &roster.players[i];
                        p.spawn((chip(Color::NONE, INK), ShopChip(i), Hot(usize::MAX, Act::Pick(i)))).with_children(|p| {
                            p.spawn(swatch(pl.color));
                            p.spawn((text("", 16.0, INK), ShopChipText(i)));
                        });
                    }
                });
                row_button(p, SHOP_LEAVE, "Уйти из ларька ▶", 16.0, INK);
                p.spawn((text("", 16.0, INK), ShopLog));
                p.spawn(rule());
                hints(p, &keys(&[("↑↓", "товар"), ("←→", "кому"), ("Enter", "купить"), ("Esc", "уйти")]));
                p.spawn((text_center("", 16.0, INK_SOFT), ShopFooter));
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

#[allow(clippy::too_many_arguments)]
fn shop_update(
    input: Res<MenuInput>,
    mut roster: ResMut<Roster>,
    mut pranks: ResMut<PendingPranks>,
    mut ui: ResMut<ShopUi>,
    mut sel: ResMut<Sel>,
    timer: Query<&StateTimer>,
    mut texts: Query<(&mut Text, Option<&ShopCaps>, Option<&ShopPrice>, Option<&ShopChipText>, Option<&ShopLog>, Option<&ShopFooter>, Option<&ShopTargetLabel>)>,
    mut names: Query<(&ShopName, &mut RowText)>,
    mut chips: Query<(&ShopChip, &mut BackgroundColor)>,
    mut banner: Query<&mut Node, With<ShopBanner>>,
    mut next: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<Sfx>,
    mut armed: Local<f32>,
    time: Res<Time>,
) {
    *armed += time.delta_secs();
    let n = roster.len();
    let human = roster.players.iter().position(|p| !p.is_bot);
    let left = timer.iter().map(|t| t.0).next().unwrap_or(0.0);
    let rows = SHOP_LEAVE + 1;
    let mut leave = left <= 0.0;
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
        if input.confirm && *armed > 0.3 {
            if sel.0 == SHOP_LEAVE {
                leave = true;
            } else {
                let item = ShopItem::ALL[sel.0];
                let price = ui.price(h, item);
                if ui.used[h] {
                    ui.msg = "Сёма: «Одна штука в руки! Приходи после испытания»".into();
                    sfx.write(Sfx::Hit);
                } else if roster.players[h].caps < price {
                    ui.msg = "Сёма: «Крышечек не хватает, дружок»".into();
                    sfx.write(Sfx::Hit);
                } else {
                    roster.players[h].caps -= price;
                    ui.used[h] = true;
                    let t = if item.targeted() { ui.target } else { h };
                    ui.msg = apply_purchase(&mut roster, &mut pranks, h, item, t);
                    sel.0 = SHOP_LEAVE;
                    sfx.write(Sfx::Coin);
                }
            }
        }
        if input.back {
            leave = true;
        }
    }
    if leave {
        *armed = 0.0;
        next.set(AppState::Intro);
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
            format!("Ларёк закроется через {}", left.ceil() as i32)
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

fn enter_podium(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut mstate: ResMut<MatchState>, cfg: Res<Config>, mut sel: ResMut<Sel>, mut sfx: MessageWriter<Sfx>) {
    let scope = DespawnOnExit(AppState::Podium);
    sel.0 = 0;
    mstate.matches_played += 1;
    sfx.write(Sfx::Win);
    // рассвет над гаражами
    scenery::sky(&mut commands, scope.clone(), 320.0, 120.0, &[palette::DUSK, palette::PLUM, palette::CORAL, palette::PEACH, palette::LAMP], 0.0);
    scenery::rect(&mut commands, scope.clone(), 140.0, 100.0, 40.0, 20.0, palette::CREAM, 0.1);
    scenery::rect(&mut commands, scope.clone(), 0.0, 120.0, 320.0, 60.0, palette::ASPHALT, 0.2);
    // гаражи: в центре выше всех
    let garages = [(100.0, 80.0, 40.0, palette::STEEL_BLUE), (140.0, 60.0, 40.0, palette::RUST), (180.0, 90.0, 40.0, palette::BIN_GREEN)];
    for (x, top, w, col) in garages {
        scenery::rect(&mut commands, scope.clone(), x, top, w, 140.0 - top, Color::srgb(0.48, 0.42, 0.40), 1.0);
        scenery::rect(&mut commands, scope.clone(), x + 4.0, top + 10.0, w - 8.0, 130.0 - top, col, 1.01);
        scenery::rect(&mut commands, scope.clone(), x - 2.0, top - 2.0, w + 4.0, 3.0, Color::srgb(0.29, 0.23, 0.23), 1.02);
    }
    let order = standings(&roster);
    let spots = [(160.0, 58.0), (120.0, 78.0), (200.0, 88.0)];
    for (k, &i) in order.iter().enumerate() {
        let (pos, anim) = if k < 3 {
            (scenery::screen_to_world(spots[k].0, spots[k].1), Anim::Win)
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
        table.push_str(&format!("{}. {:<10} {} кр.{}\n", k + 1, p.name, p.caps, if !p.is_bot { "  ← ты" } else { "" }));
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
                p.spawn(text_center(if winner.is_bot { "Главный на районе" } else { "Главный на районе — ты!" }, 16.0, INK_SOFT));
                p.spawn(Node { justify_content: JustifyContent::Center, ..hbox(12.0) }).with_children(|p| {
                    p.spawn(icon(art.chars[winner.character].clone(), 32.0, 32.0));
                    p.spawn(title(winner.name.clone(), 32.0));
                });
                p.spawn(rule());
                for (k, &i) in order.iter().enumerate() {
                    let pl = &roster.players[i];
                    player_row(p, &art, pl, k, &[], |p| caps_label(p, &art, pl.caps));
                }
                p.spawn(gap(4.0));
                row_button(p, 0, "Ещё ночь", 32.0, INK);
                row_button(p, 1, "В меню", 16.0, Color::NONE);
            });
        });
    commands.spawn((StateTimer(if cfg.autoplay { 1.5 } else { 1.0e9 }), scope));
}

#[allow(clippy::too_many_arguments)]
fn podium_update(
    input: Res<MenuInput>,
    cfg: Res<Config>,
    timer: Query<&StateTimer>,
    lobby: Res<LobbySettings>,
    mut sel: ResMut<Sel>,
    mut start: StartMatch,
    mut exit: MessageWriter<AppExit>,
    mut sfx: MessageWriter<Sfx>,
    mut armed: Local<f32>,
    time: Res<Time>,
) {
    *armed += time.delta_secs();
    if cfg.autoplay {
        if timer.iter().any(|t| t.0 <= 0.0) {
            *armed = 0.0;
            if cfg.exit_after_match && start.mstate.matches_played >= cfg.matches {
                exit.write(AppExit::Success);
            } else {
                start.start(&lobby);
            }
        }
        return;
    }
    if input.up || input.down {
        sel.0 = 1 - sel.0.min(1);
        sfx.write(Sfx::Click);
    }
    if *armed < 1.0 {
        return;
    }
    if input.confirm && sel.0 == 0 {
        *armed = 0.0;
        sfx.write(Sfx::Go);
        start.start(&lobby);
    } else if input.back || input.confirm {
        *armed = 0.0;
        start.next.set(AppState::Menu);
    }
}
