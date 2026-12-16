//! Ход ночи: меню → подвал (лобби) → испытания → итоги/беда → ларёк → … → рассвет → пьедестал.
use bevy::prelude::*;

use crate::art::{Art, CHARACTERS, HATS};
use crate::audio::Sfx;
use crate::common::*;
use crate::minigames::Game;
use crate::palette;
use crate::scenery;
use crate::ui::*;

#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum AppState {
    #[default]
    Boot,
    Menu,
    Lobby,
    /// Сцена мини-игры уже на экране, поверх карточка с правилами.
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
    pub rounds: usize,
}

impl Default for LobbySettings {
    fn default() -> Self {
        LobbySettings { character: 0, hat: 2, bots: 5, difficulty: Difficulty::Normal, rounds: 8 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopItem {
    Banana,
    Bucket,
    Energy,
    Steal,
}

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
            ShopItem::Banana => "цель поскользнётся посреди следующего испытания",
            ShopItem::Bucket => "у цели 5 секунд управление задом наперёд",
            ShopItem::Energy => "ты бегаешь на четверть быстрее весь следующий раунд",
            ShopItem::Steal => "забираешь у цели 2 крышечки прямо сейчас",
        }
    }
    pub fn price(self) -> i32 {
        match self {
            ShopItem::Banana => 2,
            ShopItem::Bucket => 3,
            ShopItem::Energy => 2,
            ShopItem::Steal => 3,
        }
    }
    pub fn targeted(self) -> bool {
        !matches!(self, ShopItem::Energy)
    }
}

/// Итог одного раунда.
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
    pub schedule: Vec<Game>,
    pub round: usize,
    pub last: Option<RoundSummary>,
    pub matches_played: usize,
    pub shop_log: Vec<String>,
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

/// Нажатия для меню (клавиатура и геймпад), обновляются каждый кадр.
#[derive(Resource, Default, Clone, Copy)]
pub struct MenuInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub confirm: bool,
    pub back: bool,
}

fn read_input(
    cfg: Res<Config>,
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
    let k = |c: &[KeyCode]| keys.any_pressed(c.iter().copied());
    let kj = |c: &[KeyCode]| keys.any_just_pressed(c.iter().copied());
    let mut mv = Vec2::ZERO;
    if k(&[KeyCode::ArrowLeft, KeyCode::KeyA]) {
        mv.x -= 1.0;
    }
    if k(&[KeyCode::ArrowRight, KeyCode::KeyD]) {
        mv.x += 1.0;
    }
    if k(&[KeyCode::ArrowUp, KeyCode::KeyW]) {
        mv.y += 1.0;
    }
    if k(&[KeyCode::ArrowDown, KeyCode::KeyS]) {
        mv.y -= 1.0;
    }
    let act_keys = [KeyCode::Space, KeyCode::KeyJ, KeyCode::KeyZ];
    let alt_keys = [KeyCode::ShiftLeft, KeyCode::ShiftRight, KeyCode::KeyK, KeyCode::KeyX];
    let mut it = Intent {
        mv: mv.clamp_length_max(1.0),
        action: kj(&act_keys),
        action_held: k(&act_keys),
        alt: kj(&alt_keys),
        alt_held: k(&alt_keys),
    };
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
        if pad.just_pressed(GamepadButton::East) || pad.just_pressed(GamepadButton::Start) {
            pad_back = pad.just_pressed(GamepadButton::East);
        }
    }
    let ps = *prev_stick;
    let edge = |now: f32, before: f32| now > 0.5 && before <= 0.5;
    *menu = MenuInput {
        up: kj(&[KeyCode::ArrowUp, KeyCode::KeyW]) || edge(stick.y, ps.y),
        down: kj(&[KeyCode::ArrowDown, KeyCode::KeyS]) || edge(-stick.y, -ps.y),
        left: kj(&[KeyCode::ArrowLeft, KeyCode::KeyA]) || edge(-stick.x, -ps.x),
        right: kj(&[KeyCode::ArrowRight, KeyCode::KeyD]) || edge(stick.x, ps.x),
        confirm: kj(&[KeyCode::Enter, KeyCode::Space, KeyCode::NumpadEnter]) || pad_confirm,
        back: kj(&[KeyCode::Escape, KeyCode::Backspace]) || pad_back,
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

// ================================================================= плагин

pub struct FlowPlugin;

#[derive(Component)]
struct MenuSel(usize);
#[derive(Component)]
struct MenuItemText(usize);
#[derive(Component)]
struct LobbyRowText(usize);
#[derive(Component)]
struct LobbyPreview;
#[derive(Component)]
struct LobbyInfoText;
#[derive(Component)]
struct IntroCountdown;
#[derive(Component)]
struct HudTimer;
#[derive(Component)]
struct HudRight;
#[derive(Component)]
struct HudRoot;
#[derive(Component)]
struct PauseRoot;
#[derive(Component)]
struct ShopListText;
#[derive(Component)]
struct ShopTimerText;
#[derive(Component)]
struct StateTimer(f32);

impl Plugin for FlowPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .init_resource::<LobbySettings>()
            .init_resource::<MatchState>()
            .init_resource::<MenuInput>()
            .init_resource::<HudLine>()
            .init_resource::<Paused>()
            .init_resource::<ShopUi>()
            .add_systems(Startup, (crate::ui::install_font, setup_camera, setup_art))
            .add_systems(Update, (read_input.in_set(GameSet::Input), pixel_perfect))
            .add_systems(Update, boot.run_if(in_state(AppState::Boot)))
            .add_systems(OnEnter(AppState::Menu), enter_menu)
            .add_systems(Update, menu_update.run_if(in_state(AppState::Menu)))
            .add_systems(OnEnter(AppState::Lobby), enter_lobby)
            .add_systems(Update, lobby_update.run_if(in_state(AppState::Lobby)))
            .add_systems(OnEnter(AppState::Intro), enter_intro)
            .add_systems(Update, intro_update.run_if(in_state(AppState::Intro)))
            .add_systems(OnEnter(AppState::MiniGame), enter_minigame)
            .add_systems(Update, (minigame_clock.in_set(GameSet::Input), round_over.after(GameSet::Logic), hud_update).run_if(in_state(AppState::MiniGame)))
            .add_systems(Update, pause_update.run_if(in_state(AppState::MiniGame).or_else(in_state(AppState::Intro))))
            .add_systems(OnExit(AppState::MiniGame), exit_minigame)
            .add_systems(OnEnter(AppState::Results), enter_results)
            .add_systems(Update, results_update.run_if(in_state(AppState::Results)))
            .add_systems(OnEnter(AppState::Shop), enter_shop)
            .add_systems(Update, shop_update.run_if(in_state(AppState::Shop)))
            .add_systems(OnEnter(AppState::Podium), enter_podium)
            .add_systems(Update, podium_update.run_if(in_state(AppState::Podium)))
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
    windows: Query<&Window, (With<bevy::window::PrimaryWindow>, Changed<Window>)>,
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
    next.set(if cfg.autoplay { AppState::Lobby } else { AppState::Menu });
}

// ================================================================= меню

/// В браузере выходить некуда: «Выход» убран, Esc в меню ничего не закрывает.
const WEB: bool = cfg!(target_arch = "wasm32");
const MENU_ITEMS: &[&str] = if WEB { &["Играть", "Как играть"] } else { &["Играть", "Как играть", "Выход"] };

fn enter_menu(mut commands: Commands, art: Res<Art>, mut rng: ResMut<GameRng>) {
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
    commands
        .spawn((root_center(), scope.clone()))
        .with_children(|p| {
            // на панели: поверх окон панельки заголовок не читается
            p.spawn(panel(640.0)).with_children(|p| {
                p.spawn(text_center("ЧУШПАНЫ", 96.0, UI_ACCENT));
                // «№» нет в подмножестве Unifont
                p.spawn(text_center("ночные игрища двора дома 14", 32.0, UI_TEXT));
                p.spawn(Node { height: Val::Px(16.0), ..default() });
                for (i, s) in MENU_ITEMS.iter().enumerate() {
                    p.spawn((text_center(*s, 32.0, UI_TEXT), MenuItemText(i)));
                }
                p.spawn(Node { height: Val::Px(16.0), ..default() });
                p.spawn(text_center("Стрелки/WASD — выбор, Enter/Пробел — ок, Esc — назад", 16.0, UI_DIM));
            });
        });
    commands.spawn((MenuSel(0), scope));
}

#[derive(Component)]
struct HelpOverlay;

fn menu_update(
    mut commands: Commands,
    input: Res<MenuInput>,
    mut sel: Query<&mut MenuSel>,
    mut items: Query<(&MenuItemText, &mut Text, &mut TextColor)>,
    help: Query<Entity, With<HelpOverlay>>,
    mut next: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Ok(mut s) = sel.single_mut() else { return };
    if let Ok(h) = help.single() {
        if input.confirm || input.back {
            commands.entity(h).despawn();
            sfx.write(Sfx::Click);
        }
        return;
    }
    if input.up {
        s.0 = (s.0 + MENU_ITEMS.len() - 1) % MENU_ITEMS.len();
        sfx.write(Sfx::Click);
    }
    if input.down {
        s.0 = (s.0 + 1) % MENU_ITEMS.len();
        sfx.write(Sfx::Click);
    }
    for (i, mut t, mut c) in &mut items {
        let on = i.0 == s.0;
        t.0 = if on { format!("> {} <", MENU_ITEMS[i.0]) } else { MENU_ITEMS[i.0].to_string() };
        c.0 = if on { UI_ACCENT } else { UI_TEXT };
    }
    if input.confirm {
        sfx.write(Sfx::Go);
        match s.0 {
            0 => {
                next.set(AppState::Lobby);
            }
            1 => {
                commands.spawn((root_center(), HelpOverlay, DespawnOnExit(AppState::Menu), GlobalZIndex(10))).with_children(|p| {
                    p.spawn(panel(820.0)).with_children(|p| {
                        p.spawn(text_center("Как играть", 32.0, UI_ACCENT));
                        p.spawn(text(HELP_TEXT, 16.0, UI_TEXT));
                        p.spawn(text_center("Enter — назад", 16.0, UI_DIM));
                    });
                });
            }
            _ => {
                exit.write(AppExit::Success);
            }
        }
    }
    if input.back && !WEB {
        exit.write(AppExit::Success);
    }
}

const HELP_TEXT: &str = "Одна ночь во дворе — цепочка коротких испытаний. Чем выше место, тем больше\n\
пивных крышечек. Последний попадает в нелепую беду, но остаётся в игре.\n\
Между испытаниями открыт ларёк: на крышечки покупаешь подлянки соседям.\n\
Последнее испытание — Рассвет, очки за него двойные. У кого к утру больше\n\
крышечек, тот и главный на районе.\n\n\
Управление:\n\
  Стрелки / WASD — бегать\n\
  Пробел / J / Z — действие\n\
  Shift / K / X — второе действие\n\
  Esc — пауза\n\
Геймпад: стик/крестовина, A — действие, X или правый курок — второе действие.";

// ================================================================= лобби (подвал)

const LOBBY_ROWS: usize = 6;

fn enter_lobby(mut commands: Commands, art: Res<Art>, lobby: Res<LobbySettings>, cfg: Res<Config>) {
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
    // большой зверёк-превью
    let e = spawn_critter_look(&mut commands, &art, lobby.character, lobby.hat, 0, None, Vec2::new(-100.0, -80.0));
    commands.entity(e).insert((LobbyPreview, scope.clone())).remove::<YSort>();
    commands.entity(e).entry::<Transform>().and_modify(|mut t| {
        t.scale = Vec3::splat(4.0);
        t.translation.z = 10.0;
    });
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect::all(Val::Px(30.0)),
                ..default()
            },
            scope.clone(),
        ))
        .with_children(|p| {
            p.spawn(Node { width: Val::Percent(42.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() }).with_children(|p| {
                p.spawn(text("ПОДВАЛ", 32.0, UI_ACCENT));
                p.spawn(text("Выбирай зверька и шапку. Умений нет,\nвсе в равных условиях.", 16.0, UI_DIM));
                // описание сразу под заголовком: ниже стоит большое превью зверька
                p.spawn(Node { height: Val::Px(12.0), ..default() });
                p.spawn((text("", 16.0, UI_TEXT), LobbyInfoText));
            });
            p.spawn(panel(520.0)).with_children(|p| {
                for i in 0..LOBBY_ROWS {
                    p.spawn((text("", 16.0, UI_TEXT), LobbyRowText(i)));
                }
                p.spawn(Node { height: Val::Px(10.0), ..default() });
                p.spawn(text_center("↑↓ — строка, ←→ — менять, Enter — начать ночь, Esc — назад", 16.0, UI_DIM));
            });
        });
    commands.spawn((MenuSel(LOBBY_ROWS - 1), scope.clone()));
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
    mut sel: Query<&mut MenuSel>,
    mut rows: Query<(&LobbyRowText, &mut Text, &mut TextColor), Without<LobbyInfoText>>,
    mut info: Query<&mut Text, (With<LobbyInfoText>, Without<LobbyRowText>)>,
    preview: Query<Entity, With<LobbyPreview>>,
    timer: Query<&StateTimer>,
    mut sfx: MessageWriter<Sfx>,
    mut start: StartMatch,
) {
    let Ok(mut s) = sel.single_mut() else { return };
    let auto_go = cfg.autoplay && timer.iter().any(|t| t.0 <= 0.0);
    if input.back && !cfg.autoplay {
        start.next.set(AppState::Menu);
        return;
    }
    if input.up {
        s.0 = (s.0 + LOBBY_ROWS - 1) % LOBBY_ROWS;
        sfx.write(Sfx::Click);
    }
    if input.down {
        s.0 = (s.0 + 1) % LOBBY_ROWS;
        sfx.write(Sfx::Click);
    }
    let d = input.right as i32 - input.left as i32;
    let mut look_changed = false;
    if d != 0 {
        sfx.write(Sfx::Click);
        match s.0 {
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
            4 => {
                let opts = [3usize, 5, 8];
                let i = opts.iter().position(|x| *x == lobby.rounds).unwrap_or(2) as i32;
                lobby.rounds = opts[(i + d).clamp(0, 2) as usize];
            }
            _ => {}
        }
    }
    if look_changed {
        for e in &preview {
            commands.entity(e).despawn();
        }
        let e = spawn_critter_look(&mut commands, &art, lobby.character, lobby.hat, 0, None, Vec2::new(-100.0, -80.0));
        commands.entity(e).insert((LobbyPreview, DespawnOnExit(AppState::Lobby))).remove::<YSort>();
        commands.entity(e).entry::<Transform>().and_modify(|mut t| {
            t.scale = Vec3::splat(4.0);
            t.translation.z = 10.0;
        });
    }
    let ch = &CHARACTERS[lobby.character];
    let labels = [
        format!("Зверёк:    < {} >", ch.name),
        format!("Шапка:     < {} >", HATS[lobby.hat].name),
        format!("Ботов:     < {} >   (всего {} игроков)", lobby.bots, lobby.bots + 1),
        format!("Боты:      < {} >", diff_name(lobby.difficulty)),
        format!("Испытаний: < {} >", lobby.rounds),
        "[ Начать ночь ]".to_string(),
    ];
    for (r, mut t, mut c) in &mut rows {
        let on = r.0 == s.0;
        t.0 = format!("{}{}", if on { "> " } else { "  " }, labels[r.0]);
        c.0 = if on { UI_ACCENT } else { UI_TEXT };
    }
    if let Ok(mut t) = info.single_mut() {
        t.0 = format!("{}, {}\nМанера: {}\nНеряшливость: {}\n{}", ch.name, ch.kind, ch.manner, ch.mess, ch.phrase);
    }
    if (input.confirm && s.0 == LOBBY_ROWS - 1) || auto_go {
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
        *self.mstate = MatchState { schedule, round: 0, last: None, matches_played: played, shop_log: vec![] };
        info!("Новый матч: {} игроков, испытания: {:?}", n, self.mstate.schedule);
        self.next.set(AppState::Intro);
    }
}

// ================================================================= заставка испытания

fn enter_intro(
    mut commands: Commands,
    mstate: Res<MatchState>,
    roster: Res<Roster>,
    mut clock: ResMut<RoundClock>,
    mut game: ResMut<NextState<Game>>,
    mut effects: ResMut<Effects>,
    mut pranks: ResMut<PendingPranks>,
    mut rng: ResMut<GameRng>,
    mut hud: ResMut<HudLine>,
    cfg: Res<Config>,
) {
    let g = mstate.current();
    let info = g.info();
    game.set(g);
    hud.0.clear();
    *clock = RoundClock { elapsed: 0.0, limit: info.limit, round: mstate.round, total_rounds: mstate.schedule.len(), is_final: mstate.is_final() };
    // подлянки из ларька начинают действовать
    for e in effects.0.iter_mut() {
        *e = PlayerEffects::default();
    }
    let mut notes = Vec::new();
    for (buyer, item, target) in pranks.0.drain(..) {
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
    let round_line = if mstate.is_final() {
        "РАССВЕТ — последнее испытание, крышечки ×2".to_string()
    } else {
        format!("Испытание {} из {}", mstate.round + 1, mstate.schedule.len())
    };
    commands.spawn((root_center(), scope.clone(), GlobalZIndex(5))).with_children(|p| {
        p.spawn(panel(760.0)).with_children(|p| {
            p.spawn(text_center(round_line, 16.0, if mstate.is_final() { palette::RED } else { UI_DIM }));
            p.spawn(text_center(info.title, 48.0, UI_ACCENT));
            p.spawn(text_center(format!("[{}]", info.mode.label()), 16.0, palette::SKY_BLUE));
            p.spawn(text_center(info.rules, 16.0, UI_TEXT));
            p.spawn(text_center(info.controls, 16.0, UI_DIM));
            p.spawn(text_center(format!("Последнего ждёт беда: {}", info.fail), 16.0, palette::PEACH));
            if !notes.is_empty() {
                p.spawn(text_center(notes.join("\n"), 16.0, palette::RED));
            }
            p.spawn((text_center("", 32.0, UI_ACCENT), IntroCountdown));
        });
    });
    commands.spawn((StateTimer(if cfg.autoplay { 1.0 } else { 6.0 }), scope));
}

fn intro_update(
    input: Res<MenuInput>,
    paused: Res<Paused>,
    mut timer: Query<&mut StateTimer>,
    mut cd: Query<&mut Text, With<IntroCountdown>>,
    mut next: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<Sfx>,
    mut last_sec: Local<i32>,
) {
    if paused.0 {
        return;
    }
    let Ok(mut t) = timer.single_mut() else { return };
    if input.confirm && t.0 > 3.0 {
        t.0 = 3.0;
    }
    let sec = t.0.ceil() as i32;
    if let Ok(mut txt) = cd.single_mut() {
        txt.0 = if sec <= 3 { format!("{}…", sec.max(1)) } else { "Пробел — поехали".to_string() };
    }
    if sec != *last_sec && sec <= 3 && sec >= 1 {
        sfx.write(Sfx::Beep);
    }
    *last_sec = sec;
    if t.0 <= 0.0 {
        sfx.write(Sfx::Go);
        next.set(AppState::MiniGame);
    }
}

// ================================================================= идёт испытание

fn enter_minigame(mut commands: Commands, mstate: Res<MatchState>) {
    let scope = DespawnOnExit(AppState::MiniGame);
    let title = mstate.current().info().title;
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                top: Val::Px(8.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect::horizontal(Val::Px(12.0)),
                ..default()
            },
            HudRoot,
            scope.clone(),
        ))
        .with_children(|p| {
            p.spawn((text(title, 16.0, UI_TEXT), Node { width: Val::Percent(33.0), ..default() }));
            p.spawn((text_center("", 32.0, UI_ACCENT), HudTimer, Node { width: Val::Percent(33.0), ..default() }));
            p.spawn((text("", 16.0, UI_TEXT), TextLayout::justify(Justify::Right), HudRight, Node { width: Val::Percent(33.0), ..default() }));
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

fn hud_update(clock: Res<RoundClock>, hud: Res<HudLine>, mut timer: Query<&mut Text, (With<HudTimer>, Without<HudRight>)>, mut right: Query<&mut Text, (With<HudRight>, Without<HudTimer>)>) {
    if let Ok(mut t) = timer.single_mut() {
        t.0 = format!("{}", clock.left().ceil() as i32);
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
    // сжимаем места: 0,0,2 → 0,0,1? Нет: оставляем «спортивные» места, крышечки по ним.
    let worst = *r.places.iter().max().unwrap_or(&0);
    let all_tied = r.places.iter().all(|&p| p == worst);
    let mult = if mstate.is_final() { 2 } else { 1 };
    let mut gained = vec![0i32; n];
    let mut losers = vec![];
    for i in 0..n {
        let place = r.places[i];
        let base = if all_tied { 1 } else if place == worst { 0 } else { (n as i32 - 1 - place as i32).max(1) };
        gained[i] = base * mult;
        if place == worst && !all_tied {
            losers.push(i);
        }
    }
    for (p, b) in &r.bonus {
        if *p < n {
            gained[*p] += *b;
        }
    }
    for i in 0..n {
        roster.players[i].caps = (roster.players[i].caps + gained[i]).max(0);
    }
    for &l in &losers {
        roster.players[l].mess += 1;
    }
    info!("Раунд {} ({:?}) места {:?} крышечки {:?}", mstate.round + 1, mstate.current(), r.places, gained);
    mstate.last = Some(RoundSummary { game: Some(mstate.current()), places: r.places.clone(), gained, losers, note: r.note.clone(), forced });
    sfx.write(Sfx::Fail);
    game.set(Game::None);
    next.set(AppState::Results);
}

fn pause_update(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    cfg: Res<Config>,
    mut paused: ResMut<Paused>,
    mut time: ResMut<Time<Virtual>>,
    roots: Query<Entity, With<PauseRoot>>,
    mut next: ResMut<NextState<AppState>>,
    mut game: ResMut<NextState<Game>>,
) {
    if cfg.autoplay {
        return;
    }
    let toggle = keys.just_pressed(KeyCode::Escape) || pads.iter().any(|p| p.just_pressed(GamepadButton::Start));
    if toggle {
        paused.0 = !paused.0;
        if paused.0 {
            time.pause();
            commands.spawn((root_center(), PauseRoot, GlobalZIndex(20), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)))).with_children(|p| {
                p.spawn(panel(500.0)).with_children(|p| {
                    p.spawn(text_center("Пауза", 48.0, UI_ACCENT));
                    p.spawn(text_center("Esc — продолжить\nQ — выйти в меню", 16.0, UI_TEXT));
                });
            });
        } else {
            time.unpause();
            for e in &roots {
                commands.entity(e).despawn();
            }
        }
    }
    if paused.0 && keys.just_pressed(KeyCode::KeyQ) {
        paused.0 = false;
        time.unpause();
        for e in &roots {
            commands.entity(e).despawn();
        }
        game.set(Game::None);
        next.set(AppState::Menu);
    }
}

// ================================================================= итоги раунда и беда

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
    // зверьки в ряд по местам
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| sum.places[i]);
    for (k, &i) in order.iter().enumerate() {
        let x = -140.0 + 280.0 * (k as f32 + 0.5) / n as f32;
        let loser = sum.losers.contains(&i);
        let y = if loser { -70.0 } else { -40.0 };
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, y));
        commands.entity(e).insert(scope.clone());
        let anim = if loser { Anim::Fail } else if sum.places[i] == 0 { Anim::Win } else { Anim::Idle };
        commands.entity(e).entry::<Critter>().and_modify(move |mut c| c.anim = anim);
    }
    let info = sum.game.unwrap_or(Game::None).info();
    let mut table = String::new();
    for &i in &order {
        let p = &roster.players[i];
        let you = if !p.is_bot { " (ты)" } else { "" };
        table.push_str(&format!("{}. {:<10}{:<6} +{:<3} всего {}\n", sum.places[i] + 1, p.name, you, sum.gained[i], p.caps));
    }
    let loser_line = if sum.losers.is_empty() {
        "Все справились одинаково, беды не случилось.".to_string()
    } else {
        let names: Vec<String> = sum.losers.iter().map(|&l| roster.players[l].name.clone()).collect();
        format!("Беда! {} {}", names.join(" и "), info.fail)
    };
    commands
        .spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::top(Val::Px(20.0)), ..default() }, scope.clone()))
        .with_children(|p| {
            p.spawn(panel(640.0)).with_children(|p| {
                p.spawn(text_center(format!("Итоги: {}", info.title), 32.0, UI_ACCENT));
                if let Some(note) = &sum.note {
                    p.spawn(text_center(note.clone(), 16.0, palette::SKY_BLUE));
                }
                p.spawn(text(table, 16.0, UI_TEXT));
                p.spawn(text_center(loser_line, 16.0, palette::PEACH));
                p.spawn(text_center("Enter — дальше", 16.0, UI_DIM));
            });
        });
    commands.spawn((StateTimer(if cfg.autoplay { 0.8 } else { 9.0 }), scope));
}

fn results_update(
    input: Res<MenuInput>,
    timer: Query<&StateTimer>,
    mut mstate: ResMut<MatchState>,
    mut next: ResMut<NextState<AppState>>,
    mut armed: Local<f32>,
    time: Res<Time>,
) {
    *armed += time.delta_secs();
    let done = timer.iter().any(|t| t.0 <= 0.0) || (input.confirm && *armed > 1.0);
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

#[derive(Resource, Default)]
struct ShopUi {
    item: usize,
    target: usize,
    bought: Vec<String>,
}

fn enter_shop(
    mut commands: Commands,
    art: Res<Art>,
    mut roster: ResMut<Roster>,
    mut pranks: ResMut<PendingPranks>,
    mut rng: ResMut<GameRng>,
    skill: Res<BotSkill>,
    mut ui: ResMut<ShopUi>,
    cfg: Res<Config>,
) {
    let scope = DespawnOnExit(AppState::Shop);
    let n = roster.len();
    *ui = ShopUi { item: 0, target: if n > 1 { 1 } else { 0 }, bought: vec![] };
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
        let x = 4.0 + i as f32 * 20.0;
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, -50.0 - (i % 2) as f32 * 10.0));
        commands.entity(e).insert(scope.clone());
    }
    // боты закупаются
    let lead = standings(&roster);
    for b in 0..n {
        if !roster.players[b].is_bot {
            continue;
        }
        let caps = roster.players[b].caps;
        if caps < 2 || !rng.chance(0.35 + 0.4 * skill.get(b)) {
            continue;
        }
        let affordable: Vec<ShopItem> = ShopItem::ALL.iter().copied().filter(|it| it.price() <= caps).collect();
        let Some(item) = rng.pick(&affordable) else { continue };
        // цель — лидер (кроме себя); иногда случайный, но красть у бедного нет смысла
        let leader = lead.iter().copied().find(|&t| t != b).unwrap_or(b);
        let target = if item != ShopItem::Steal && rng.chance(0.3) { rng.int(0, n as i32) as usize } else { leader };
        let target = if target == b { leader } else { target };
        roster.players[b].caps -= item.price();
        let line = apply_purchase(&mut roster, &mut pranks, b, item, target);
        ui.bought.push(line);
    }
    commands
        .spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart, padding: UiRect::all(Val::Px(24.0)), ..default() }, scope.clone()))
        .with_children(|p| {
            p.spawn(panel(560.0)).with_children(|p| {
                p.spawn(text_center("ЛАРЁК «У Сёмы»", 32.0, UI_ACCENT));
                p.spawn((text("", 16.0, UI_TEXT), ShopListText));
                p.spawn((text_center("", 16.0, UI_DIM), ShopTimerText));
            });
        });
    commands.spawn((StateTimer(if cfg.autoplay { 0.5 } else { 20.0 }), scope));
}

fn apply_purchase(roster: &mut Roster, pranks: &mut PendingPranks, buyer: usize, item: ShopItem, target: usize) -> String {
    let bn = roster.players[buyer].name.clone();
    let tn = roster.players[target].name.clone();
    if item == ShopItem::Steal {
        let take = roster.players[target].caps.min(2);
        roster.players[target].caps -= take;
        roster.players[buyer].caps += take;
        let w = match take {
            1 => "крышечку",
            2..=4 => "крышечки",
            _ => "крышечек",
        };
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
    timer: Query<&StateTimer>,
    mut list: Query<&mut Text, (With<ShopListText>, Without<ShopTimerText>)>,
    mut ttext: Query<&mut Text, (With<ShopTimerText>, Without<ShopListText>)>,
    mut next: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<Sfx>,
    mut armed: Local<f32>,
    time: Res<Time>,
) {
    *armed += time.delta_secs();
    let n = roster.len();
    let human = roster.players.iter().position(|p| !p.is_bot);
    let left = timer.iter().map(|t| t.0).next().unwrap_or(0.0);
    let rows = ShopItem::ALL.len() + 1; // + «Дальше»
    if let Some(h) = human {
        if input.up {
            ui.item = (ui.item + rows - 1) % rows;
            sfx.write(Sfx::Click);
        }
        if input.down {
            ui.item = (ui.item + 1) % rows;
            sfx.write(Sfx::Click);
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
        if ui.target == h && n > 1 {
            ui.target = (h + 1) % n;
        }
        if input.confirm && *armed > 0.3 {
            if ui.item == ShopItem::ALL.len() {
                *armed = 0.0;
                next.set(AppState::Intro);
                return;
            }
            let item = ShopItem::ALL[ui.item];
            if roster.players[h].caps >= item.price() {
                roster.players[h].caps -= item.price();
                let t = ui.target;
                let line = apply_purchase(&mut roster, &mut pranks, h, item, t);
                ui.bought.push(line);
                sfx.write(Sfx::Coin);
            } else {
                sfx.write(Sfx::Hit);
            }
        }
        if input.back {
            *armed = 0.0;
            next.set(AppState::Intro);
            return;
        }
    }
    if left <= 0.0 {
        *armed = 0.0;
        next.set(AppState::Intro);
        return;
    }
    let mut s = String::new();
    if let Some(h) = human {
        s.push_str(&format!("У тебя крышечек: {}\n\n", roster.players[h].caps));
        for (k, it) in ShopItem::ALL.iter().enumerate() {
            let on = ui.item == k;
            s.push_str(&format!("{}{} — {} кр.\n    {}\n", if on { "> " } else { "  " }, it.name(), it.price(), it.desc()));
        }
        s.push_str(&format!("{}[ Дальше ]\n\n", if ui.item == ShopItem::ALL.len() { "> " } else { "  " }));
        s.push_str(&format!("Цель: < {} > ({} кр.)\n", roster.players[ui.target].name, roster.players[ui.target].caps));
    }
    s.push_str("\nКрышечки:\n");
    for i in standings(&roster) {
        s.push_str(&format!("  {:<10} {}\n", roster.players[i].name, roster.players[i].caps));
    }
    if !ui.bought.is_empty() {
        s.push_str("\nПокупки:\n");
        for b in &ui.bought {
            s.push_str(&format!("  {b}\n"));
        }
    }
    if let Ok(mut t) = list.single_mut() {
        if t.0 != s {
            t.0 = s;
        }
    }
    if let Ok(mut t) = ttext.single_mut() {
        t.0 = format!("↑↓ товар, ←→ цель, Enter купить. Ларёк закроется через {}", left.ceil() as i32);
    }
}

// ================================================================= пьедестал

fn enter_podium(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut mstate: ResMut<MatchState>, cfg: Res<Config>, mut sfx: MessageWriter<Sfx>) {
    let scope = DespawnOnExit(AppState::Podium);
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
        .spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), position_type: PositionType::Absolute, flex_direction: FlexDirection::Row, justify_content: JustifyContent::SpaceBetween, padding: UiRect::all(Val::Px(24.0)), ..default() }, scope.clone()))
        .with_children(|p| {
            p.spawn(panel(380.0)).with_children(|p| {
                p.spawn(text_center("РАССВЕТ", 32.0, UI_ACCENT));
                p.spawn(text_center(format!("Главный на районе:\n{}!", winner.name), 16.0, UI_TEXT));
                p.spawn(text(table, 16.0, UI_TEXT));
                p.spawn(text_center("Enter — ещё ночь\nEsc — в меню", 16.0, UI_DIM));
            });
        });
    commands.spawn((StateTimer(if cfg.autoplay { 1.5 } else { 1.0e9 }), scope));
}

fn podium_update(
    input: Res<MenuInput>,
    cfg: Res<Config>,
    timer: Query<&StateTimer>,
    lobby: Res<LobbySettings>,
    mut start: StartMatch,
    mut exit: MessageWriter<AppExit>,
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
    if *armed < 1.0 {
        return;
    }
    if input.confirm {
        *armed = 0.0;
        start.start(&lobby);
    } else if input.back {
        *armed = 0.0;
        start.next.set(AppState::Menu);
    }
}
