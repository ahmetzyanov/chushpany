//! «Форточка»: звери строят пирамиду под открытой форточкой, верхний достаёт колбасу
//! и решает: поделиться (все в пирамиде получают очки) или зажать (пирамида рушится).
use bevy::prelude::*;

use super::{on_screen, playing, Game};
use crate::art::{self, Art};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette::*;
use crate::scenery;
use crate::ui;

const G: Game = Game::Fortochka;
/// Уровень асфальта (ноги).
const GROUND: f32 = -62.0;
/// Высота одного «этажа» пирамиды.
const LV: f32 = 13.0;
const STACK_X: f32 = 0.0;
const SPEED: f32 = 72.0;
const JUMP_RANGE: f32 = 18.0;
const JUMP_TIME: f32 = 0.35;
/// Пауза до новой колбасы после дележа/зажима/падения.
const REFILL_SHARE: f32 = 3.5;
const REFILL_KEEP: f32 = 3.5;
const REFILL_FALL: f32 = 1.6;
const HUMAN_DECIDE: f32 = 4.0;
const SHARE_TOP: i32 = 3;
const SHARE_OTHER: i32 = 2;
const KEEP_TOP: i32 = 6;
const PICKUP: i32 = 2;
const STUCK_CHANCE: f32 = 0.4;

#[derive(Clone, Copy, PartialEq, Debug)]
enum PS {
    Ground,
    /// Прыгает на пирамиду.
    Jump { t: f32, from: Vec2 },
    /// Стоит в пирамиде.
    Stack,
    /// Падает.
    Fall { vel: Vec2 },
    /// Спрыгивает аккуратно.
    Hop { t: f32, from: Vec2, to: Vec2 },
    /// Застрял в форточке.
    Stuck { t: f32 },
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Build,
    Grab,
    Wait,
}

#[derive(Clone, Default)]
struct BotMem {
    home_x: f32,
    jitter_t: f32,
    jitter_dir: f32,
    /// Для какого захода уже решено, трясти/толкать ли.
    grab_seen: u32,
    shake_t: f32,
    bump_t: f32,
    decide_at: Option<f32>,
    retarget: f32,
}

#[derive(Clone)]
struct Pl {
    st: PS,
    pos: Vec2,
    down: f32,
    score: i32,
    keeps: u32,
    climbs: u32,
    facing_left: bool,
    win_t: f32,
    /// Бежит в этом кадре.
    moving: bool,
    bot: BotMem,
}

#[derive(Resource, Clone)]
struct Fort {
    ps: Vec<Pl>,
    stack: Vec<usize>,
    need: usize,
    phase: Phase,
    phase_t: f32,
    wait_for: f32,
    top: Option<usize>,
    decide_left: f32,
    sway: f32,
    sway_v: f32,
    taken: u32,
    /// Колбас за раунд.
    total: u32,
    in_window: bool,
    dropped: Option<(Vec2, Vec2)>,
    grab_id: u32,
    t: f32,
    end_at: Option<f32>,
    done: bool,
    note: Option<String>,
    places: Vec<u32>,
}

#[derive(Resource, Clone)]
struct FortArt {
    digits: Vec<Handle<Image>>,
    plus: Handle<Image>,
    sausage: Handle<Image>,
    legs: [Handle<Image>; 2],
    warn: Handle<Image>,
}

#[derive(Component, Clone)]
struct Beast(usize);
#[derive(Component, Clone)]
struct SausageSprite;
#[derive(Component, Clone)]
struct Legs(usize);
#[derive(Component, Clone)]
struct Warn;
#[derive(Component, Clone)]
struct Prompt;
#[derive(Component, Clone)]
struct WindowSausage;

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, visuals.in_set(GameSet::Logic).after(logic).run_if(on_screen(G)));
}

/// Низ проёма форточки.
fn fort_bottom(need: usize) -> f32 {
    GROUND + (need as f32 - 1.0) * LV + 14.0
}

fn slot_pos(level: usize, sway: f32) -> Vec2 {
    Vec2::new(STACK_X + sway * 5.0 * level as f32, GROUND + level as f32 * LV)
}

// ---------------------------------------------------------------- сцена

fn build_art(images: &mut Assets<Image>) -> FortArt {
    let w = [255u8, 255, 255];
    let d: [[&str; 5]; 10] = [
        ["www", "w.w", "w.w", "w.w", "www"],
        [".w.", "ww.", ".w.", ".w.", "www"],
        ["www", "..w", "www", "w..", "www"],
        ["www", "..w", ".ww", "..w", "www"],
        ["w.w", "w.w", "www", "..w", "..w"],
        ["www", "w..", "www", "..w", "www"],
        ["www", "w..", "www", "w.w", "www"],
        ["www", "..w", "..w", ".w.", ".w."],
        ["www", "w.w", "www", "w.w", "www"],
        ["www", "w.w", "www", "..w", "www"],
    ];
    let digits = d.iter().map(|g| art::make(images, g, &[('w', w)])).collect();
    let plus = art::make(images, &["...", ".w.", "www", ".w.", "..."], &[('w', w)]);
    let sausage = art::make(
        images,
        &["..kkkkkkkkkk..", ".krrwrrrrwrrk.", "tkrrrrwrrrrrkt", ".krrrrrrrwrrk.", "..kkkkkkkkkk.."],
        &[('k', art::K), ('r', [0xc0, 0x5a, 0x5a]), ('w', [0xf2, 0xd0, 0xc0]), ('t', [0xe0, 0xd0, 0xa0])],
    );
    let pal: &[(char, [u8; 3])] = &[('k', art::K), ('w', w)];
    // застрявший: зад с хвостом в форточке, задние лапы болтаются наружу
    let legs_a = art::make(
        images,
        &[
            "....kk......",
            ".....kwk....",
            "......kwk...",
            ".kkkkkkwkkk.",
            "kwwwwwwwwwwk",
            "kwwwwwwwwwwk",
            "kwwwwkwwwwwk",
            "kwwwwkwwwwwk",
            ".kwwwwwwwwk.",
            "..kwk..kwk..",
            "..kwk..kwk..",
            "..kwk..kwk..",
            ".kwwk..kwwk.",
            ".kkk....kkk.",
        ],
        pal,
    );
    let legs_b = art::make(
        images,
        &[
            "...kk.......",
            "....kwk.....",
            "......kwk...",
            ".kkkkkkwkkk.",
            "kwwwwwwwwwwk",
            "kwwwwwwwwwwk",
            "kwwwwkwwwwwk",
            "kwwwwkwwwwwk",
            ".kwwwwwwwwk.",
            "..kwk..kwk..",
            "..kwk...kwk.",
            "..kwk....kwk",
            ".kwwk...kwwk",
            ".kkk.....kkk",
        ],
        pal,
    );
    let warn = art::make(images, &["kkk", "kyk", "kyk", "kyk", "kkk", "kyk", "kkk"], &[('k', art::K), ('y', [0xff, 0x6f, 0x59])]);
    FortArt { digits, plus, sausage, legs: [legs_a, legs_b], warn }
}

/// Окно хрущёвки: рама, стёкла. (x,y) — левый нижний угол в мировых координатах.
fn window(commands: &mut Commands, x: f32, y: f32, lit: bool) {
    let s = DespawnOnExit(G);
    let r = |commands: &mut Commands, x: f32, y: f32, w: f32, h: f32, c: Color, z: f32| {
        commands.spawn((Sprite::from_color(c, Vec2::new(w, h)), Transform::from_xyz(x + w / 2.0, y + h / 2.0, z), s.clone()));
    };
    let frame = Color::srgb(0.86, 0.84, 0.80);
    let glass = if lit { LAMP } else { Color::srgb(0.23, 0.25, 0.33) };
    r(commands, x - 1.0, y - 3.0, 32.0, 3.0, CURB, 1.5); // отлив
    r(commands, x, y, 30.0, 38.0, frame, 1.5);
    r(commands, x + 2.0, y + 2.0, 12.0, 22.0, glass, 1.6);
    r(commands, x + 16.0, y + 2.0, 12.0, 22.0, glass, 1.6);
    r(commands, x + 2.0, y + 26.0, 12.0, 10.0, glass, 1.6);
    r(commands, x + 16.0, y + 26.0, 12.0, 10.0, glass, 1.6);
    if lit {
        // занавеска
        r(commands, x + 2.0, y + 2.0, 3.0, 22.0, CORAL, 1.61);
        r(commands, x + 25.0, y + 2.0, 3.0, 22.0, CORAL, 1.61);
    }
}

fn setup(
    mut commands: Commands,
    art: Res<Art>,
    roster: Res<Roster>,
    mut images: ResMut<Assets<Image>>,
    fart: Option<Res<FortArt>>,
    mut rng: ResMut<GameRng>,
) {
    let fart = match fart {
        Some(f) => f.clone(),
        None => {
            let f = build_art(&mut images);
            commands.insert_resource(f.clone());
            f
        }
    };
    let n = roster.len();
    let need = n.clamp(2, 4);
    let s = DespawnOnExit(G);

    // небо и стена хрущёвки
    scenery::sky(&mut commands, s.clone(), 320.0, 30.0, &[NIGHT, DUSK, PLUM], 0.0);
    scenery::stars(&mut commands, s.clone(), 3, 14, 18.0, 0.1);
    let wall = Color::srgb(0.62, 0.60, 0.66);
    scenery::rect(&mut commands, s.clone(), 0.0, 14.0, 320.0, 140.0, wall, 1.0);
    scenery::rect(&mut commands, s.clone(), 0.0, 12.0, 320.0, 3.0, PANEL_DARK, 1.05);
    // швы панелей
    let mut x = 0.0;
    while x < 320.0 {
        scenery::rect(&mut commands, s.clone(), x, 15.0, 1.0, 138.0, PANEL_DARK, 1.05);
        x += 64.0;
    }
    for &yy in &[46.0, 100.0] {
        scenery::rect(&mut commands, s.clone(), 0.0, yy, 320.0, 1.0, PANEL_DARK, 1.05);
    }
    // пятна сырости дизерингом
    let mut lcg = scenery::Lcg(19);
    for _ in 0..6 {
        let cx = (lcg.next() * 300.0).floor();
        let cy = 20.0 + (lcg.next() * 110.0).floor();
        for k in 0..20 {
            let dx = (k % 5) as f32 * 2.0 + ((k / 5) % 2) as f32;
            let dy = (k / 5) as f32;
            scenery::rect(&mut commands, s.clone(), cx + dx, cy + dy, 1.0, 1.0, Color::srgb(0.55, 0.53, 0.6), 1.06);
        }
    }
    // цоколь и асфальт
    let gy = 90.0 - GROUND; // экранный y земли
    scenery::rect(&mut commands, s.clone(), 0.0, gy - 10.0, 320.0, 10.0, Color::srgb(0.45, 0.40, 0.42), 1.65);
    scenery::rect(&mut commands, s.clone(), 0.0, gy - 10.0, 320.0, 1.0, PANEL_DARK, 1.66);
    scenery::rect(&mut commands, s.clone(), 0.0, gy, 320.0, 180.0 - gy, ASPHALT, 1.3);
    scenery::rect(&mut commands, s.clone(), 0.0, gy, 320.0, 1.0, CURB, 1.31);
    for _ in 0..30 {
        let x = (lcg.next() * 320.0).floor();
        let y = gy + 3.0 + (lcg.next() * (176.0 - gy)).floor();
        scenery::rect(&mut commands, s.clone(), x, y, 2.0, 1.0, ASPHALT_DARK, 1.31);
    }

    // окна: нижний ряд на уровне форточки, верхний ряд над ним
    let fb = fort_bottom(need);
    let wy = fb - 26.0; // низ рамы целевого окна
    for &cx in &[-128.0, -72.0, 44.0, 100.0] {
        window(&mut commands, cx, wy, lcg.next() < 0.4);
    }
    for &cx in &[-128.0, -72.0, -8.0, 44.0, 100.0] {
        window(&mut commands, cx, wy + 64.0, lcg.next() < 0.4);
    }
    // целевое окно с открытой форточкой (левая верхняя створка)
    window(&mut commands, STACK_X - 8.0, wy, false);
    let r = |commands: &mut Commands, x: f32, y: f32, w: f32, h: f32, c: Color, z: f32| {
        commands.spawn((Sprite::from_color(c, Vec2::new(w, h)), Transform::from_xyz(x + w / 2.0, y + h / 2.0, z), DespawnOnExit(G)));
    };
    // проём форточки: тёплая кухня внутри
    r(&mut commands, STACK_X - 7.0, fb - 1.0, 14.0, 12.0, INK, 1.69);
    r(&mut commands, STACK_X - 6.0, fb, 12.0, 10.0, LAMP, 1.7);
    r(&mut commands, STACK_X - 6.0, fb, 12.0, 2.0, AMBER, 1.71);
    // открытая створка торчит наружу (видна ребром)
    r(&mut commands, STACK_X - 12.0, fb - 1.0, 5.0, 13.0, INK, 1.72);
    r(&mut commands, STACK_X - 11.0, fb, 3.0, 11.0, Color::srgb(0.86, 0.84, 0.80), 1.73);
    r(&mut commands, STACK_X - 10.0, fb + 1.0, 1.0, 9.0, SKY_BLUE, 1.74);
    // колбаса в окне
    commands.spawn((WindowSausage, Sprite { image: fart.sausage.clone(), ..default() }, Transform::from_xyz(STACK_X, fb + 4.5, 1.8), s.clone()));
    // колбаса в лапах / на земле
    commands.spawn((SausageSprite, Sprite { image: fart.sausage.clone(), ..default() }, Transform::from_xyz(0.0, 0.0, 14.0), Visibility::Hidden, s.clone()));
    commands.spawn((Warn, Sprite { image: fart.warn.clone(), ..default() }, Transform::from_xyz(0.0, 0.0, 40.0), Visibility::Hidden, s.clone()));

    // звери
    let mut ps = Vec::new();
    for i in 0..n {
        let home = -140.0 + 280.0 * (i as f32 + 0.5) / n as f32;
        let home = if home.abs() < 24.0 { home.signum() * 24.0 + home } else { home };
        let x = home.clamp(-150.0, 150.0);
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, GROUND));
        commands.entity(e).remove::<YSort>().insert((Beast(i), s.clone()));
        commands.spawn((Legs(i), Sprite { image: fart.legs[0].clone(), color: roster.players[i].color, ..default() }, Transform::from_xyz(STACK_X, fb + 6.0, 1.9), Visibility::Hidden, s.clone()));
        ps.push(Pl {
            st: PS::Ground,
            pos: Vec2::new(x, GROUND),
            down: 0.0,
            score: 0,
            keeps: 0,
            climbs: 0,
            facing_left: x > 0.0,
            win_t: 0.0,
            moving: false,
            bot: BotMem { home_x: x, retarget: rng.range(0.0, 2.0), ..default() },
        });
    }
    // подсказка человеку
    commands.spawn((
        Prompt,
        Text::new(""),
        ui::font(16.0),
        TextColor(ui::HUD_ACCENT),
        TextLayout::justify(Justify::Center),
        Node { position_type: PositionType::Absolute, bottom: Val::Px(28.0), width: Val::Percent(100.0), ..default() },
        s.clone(),
    ));

    commands.insert_resource(Fort {
        ps,
        stack: Vec::new(),
        need,
        phase: Phase::Wait,
        phase_t: 0.0,
        wait_for: 1.2,
        top: None,
        decide_left: 0.0,
        sway: 0.0,
        sway_v: 0.0,
        taken: 0,
        total: if n >= 5 { 5 } else { 4 },
        in_window: false,
        dropped: None,
        grab_id: 0,
        t: 0.0,
        end_at: None,
        done: false,
        note: None,
        places: Vec::new(),
    });
}

// ---------------------------------------------------------------- боты

fn bots(
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    time: Res<Time>,
    st: Option<ResMut<Fort>>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
) {
    let Some(mut st) = st else { return };
    let dt = time.delta_secs().min(0.1);
    let n = roster.len().min(st.ps.len());
    let leader = st.ps.iter().map(|p| p.score).max().unwrap_or(0);
    for i in 0..n {
        if !roster.players[i].is_bot {
            continue;
        }
        let sk = skill.get(i);
        let mut it = Intent::default();
        if st.end_at.is_some() {
            intents.set(i, it);
            continue;
        }
        let pos = st.ps[i].pos;
        let grab_id = st.grab_id;
        match st.ps[i].st {
            PS::Ground if st.ps[i].down <= 0.0 => {
                let mut target = st.ps[i].bot.home_x;
                let near = (pos.x - STACK_X).abs() < JUMP_RANGE - 2.0;
                if let Some((dp, _)) = st.dropped {
                    // колбаса на земле — бегом!
                    target = dp.x;
                } else if st.phase == Phase::Build && st.in_window && st.stack.len() < st.need {
                    let side = if pos.x < STACK_X { -1.0 } else { 1.0 };
                    target = STACK_X + side * 12.0;
                    if near {
                        let slots = st.need - st.stack.len();
                        // нижние места занимают не сразу (все хотят быть наверху), верхнее — наперегонки
                        let rate = if slots == 1 { 0.8 + sk * 2.5 } else { rng.range(0.25, 0.8) };
                        if rng.chance(rate * dt) {
                            it.action = true;
                        }
                    }
                } else if st.phase == Phase::Grab && st.stack.len() >= 2 {
                    // иногда толкнуть чужую пирамиду, пока верхний решает
                    if st.ps[i].bot.grab_seen != grab_id {
                        st.ps[i].bot.grab_seen = grab_id;
                        let behind = leader - st.ps[i].score;
                        let p = 0.08 + if behind >= 4 { 0.12 } else { 0.0 };
                        if rng.chance(p) {
                            st.ps[i].bot.bump_t = 1.2;
                        }
                    }
                    if st.ps[i].bot.bump_t > 0.0 {
                        st.ps[i].bot.bump_t -= dt;
                        target = STACK_X;
                    }
                } else {
                    // бродим возле своего места
                    st.ps[i].bot.retarget -= dt;
                    if st.ps[i].bot.retarget <= 0.0 {
                        st.ps[i].bot.retarget = rng.range(1.0, 3.0);
                        let h = st.ps[i].bot.home_x + rng.range(-14.0, 14.0);
                        st.ps[i].bot.home_x = if h.abs() < 22.0 { h.signum() * 22.0 } else { h.clamp(-150.0, 150.0) };
                    }
                }
                let dx = target - pos.x;
                if dx.abs() > 2.0 {
                    let wob = (1.0 - sk) * 0.4;
                    it.mv.x = (dx.signum() + rng.range(-wob, wob)).clamp(-1.0, 1.0) * if dx.abs() < 8.0 { 0.6 } else { 1.0 };
                }
            }
            PS::Stack => {
                let is_top = st.phase == Phase::Grab && st.top == Some(i);
                if is_top {
                    // решение: делиться или зажать
                    if st.ps[i].bot.decide_at.is_none() {
                        st.ps[i].bot.decide_at = Some(st.t + rng.range(0.5, 1.3));
                    }
                    if st.t >= st.ps[i].bot.decide_at.unwrap_or(0.0) {
                        st.ps[i].bot.decide_at = None;
                        let my = st.ps[i].score;
                        let mut p = 0.12 + (1.0 - sk) * 0.08;
                        if leader - my >= 4 {
                            p += 0.25;
                        }
                        if st.taken + 1 >= st.total {
                            p += 0.25;
                        }
                        if my >= leader && my > 0 {
                            p -= 0.08;
                        }
                        if rng.chance(p.clamp(0.04, 0.7)) {
                            it.alt = true;
                        } else {
                            it.action = true;
                        }
                    }
                } else {
                    // месть жадине: трясти пирамиду
                    if st.phase == Phase::Grab && st.ps[i].bot.grab_seen != grab_id {
                        st.ps[i].bot.grab_seen = grab_id;
                        let greedy = st.top.map(|t| st.ps[t].keeps > 0).unwrap_or(false);
                        if greedy && rng.chance(0.35) {
                            st.ps[i].bot.shake_t = 0.8;
                            st.ps[i].bot.jitter_dir = if rng.chance(0.5) { 1.0 } else { -1.0 };
                        }
                    }
                    if st.ps[i].bot.shake_t > 0.0 {
                        st.ps[i].bot.shake_t -= dt;
                        it.mv.x = st.ps[i].bot.jitter_dir;
                    } else {
                        // сонные переминаются
                        if st.ps[i].bot.jitter_t > 0.0 {
                            st.ps[i].bot.jitter_t -= dt;
                            it.mv.x = st.ps[i].bot.jitter_dir * 0.5;
                        } else if rng.chance((1.0 - sk) * 0.5 * dt) {
                            st.ps[i].bot.jitter_t = rng.range(0.1, 0.3);
                            st.ps[i].bot.jitter_dir = if rng.chance(0.5) { 1.0 } else { -1.0 };
                        }
                    }
                }
            }
            _ => {}
        }
        intents.set(i, it);
    }
}

// ---------------------------------------------------------------- логика

fn collapse(st: &mut Fort, rng: &mut GameRng, commands: &mut Commands) {
    for &m in &st.stack.clone() {
        if let Some(p) = st.ps.get_mut(m) {
            if matches!(p.st, PS::Stack | PS::Jump { .. }) {
                p.st = PS::Fall { vel: Vec2::new(rng.range(-70.0, 70.0), rng.range(20.0, 60.0)) };
            }
        }
    }
    burst(commands, rng, Vec2::new(STACK_X, GROUND + 4.0), CURB, 12, 40.0, 20.0);
    st.stack.clear();
    st.sway = 0.0;
    st.sway_v = 0.0;
}

fn plus_label(commands: &mut Commands, fart: &FortArt, pos: Vec2, v: i32, color: Color) {
    let d = (v.unsigned_abs() as usize).min(9);
    let vel = Vec2::new(0.0, 16.0);
    commands.spawn((Particle { vel, life: 1.1, gravity: 0.0 }, Sprite { image: fart.plus.clone(), color, ..default() }, Transform::from_xyz(pos.x.round() - 2.0, pos.y.round(), 50.0)));
    commands.spawn((Particle { vel, life: 1.1, gravity: 0.0 }, Sprite { image: fart.digits[d].clone(), color, ..default() }, Transform::from_xyz(pos.x.round() + 2.0, pos.y.round(), 50.0)));
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    intents: Res<Intents>,
    st: Option<ResMut<Fort>>,
    fart: Option<Res<FortArt>>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut out: MessageWriter<RoundOver>,
    mut hud: ResMut<HudLine>,
    mut commands: Commands,
) {
    let (Some(mut st), Some(fart)) = (st, fart) else { return };
    if st.done {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let n = roster.len().min(st.ps.len());
    st.t += dt;
    st.phase_t += dt;
    let t = st.t;
    let ending = st.end_at.is_some();
    if let Some(at) = st.end_at {
        if t >= at {
            st.done = true;
            out.write(RoundOver { places: st.places.clone(), bonus: vec![], note: st.note.clone() });
            return;
        }
    }

    // --- ввод на земле
    let mut sway_push = 0.0f32;
    let stack_has_base = st.stack.first().map(|&b| st.ps[b].st == PS::Stack).unwrap_or(false);
    for i in 0..n {
        let it = if ending { Intent::default() } else { intents.get(i) };
        let p = &mut st.ps[i];
        p.down = (p.down - dt).max(0.0);
        p.win_t = (p.win_t - dt).max(0.0);
        p.moving = false;
        if p.st != PS::Ground || p.down > 0.0 {
            continue;
        }
        p.pos.x = (p.pos.x + it.mv.x * SPEED * dt).clamp(-150.0, 150.0);
        if it.mv.x.abs() > 0.1 {
            p.facing_left = it.mv.x < 0.0;
            p.moving = true;
        }
        // нельзя пройти сквозь низ пирамиды, толчок её раскачивает
        if stack_has_base {
            let dx = p.pos.x - STACK_X;
            if dx.abs() < 8.0 {
                let side = if dx < 0.0 { -1.0 } else { 1.0 };
                p.pos.x = STACK_X + side * 8.0;
                if it.mv.x * side < -0.2 {
                    sway_push += it.mv.x * 1.6;
                }
            }
        }
    }
    // стоящие на земле не налезают друг на друга
    {
        let ids: Vec<usize> = (0..n).filter(|&i| st.ps[i].st == PS::Ground).collect();
        let mut pts: Vec<(Vec2, f32)> = ids.iter().map(|&i| (Vec2::new(st.ps[i].pos.x, 0.0), 4.5)).collect();
        separate(&mut pts);
        for (k, &i) in ids.iter().enumerate() {
            st.ps[i].pos.x = pts[k].0.x.clamp(-150.0, 150.0);
        }
    }
    // прыжки на пирамиду
    if !ending && st.phase == Phase::Build && st.in_window {
        for i in 0..n {
            let it = intents.get(i);
            if !it.action || st.stack.len() >= st.need {
                continue;
            }
            let p = &st.ps[i];
            if p.st == PS::Ground && p.down <= 0.0 && (p.pos.x - STACK_X).abs() < JUMP_RANGE {
                let from = p.pos;
                st.ps[i].st = PS::Jump { t: 0.0, from };
                st.ps[i].climbs += 1;
                st.stack.push(i);
                sfx.write(Sfx::Jump);
            }
        }
    }

    // --- пирамида: кто стоит, тот раскачивает, двигаясь
    let len = st.stack.len();
    for (lvl, &m) in st.stack.iter().enumerate() {
        if m >= n || st.ps[m].st != PS::Stack || ending {
            continue;
        }
        let it = intents.get(m);
        let is_top_grab = st.phase == Phase::Grab && st.top == Some(m);
        if is_top_grab {
            continue;
        }
        let weight = 1.0 + (len - 1 - lvl) as f32 * 0.5;
        sway_push += it.mv.x * weight;
    }
    // спрыгнуть со стопки (Shift) — если не верхний, всё рушится
    if !ending && st.phase == Phase::Build {
        let mut leave: Option<(usize, usize)> = None;
        for (lvl, &m) in st.stack.iter().enumerate() {
            if m < n && st.ps[m].st == PS::Stack && intents.get(m).alt {
                leave = Some((lvl, m));
                break;
            }
        }
        if let Some((lvl, m)) = leave {
            if lvl + 1 == st.stack.len() {
                st.stack.pop();
                let from = st.ps[m].pos;
                let side = if from.x < STACK_X { -1.0 } else { 1.0 };
                st.ps[m].st = PS::Hop { t: 0.0, from, to: Vec2::new(STACK_X + side * 22.0, GROUND) };
            } else {
                collapse(&mut st, &mut rng, &mut commands);
                sfx.write(Sfx::Thud);
                st.phase = Phase::Wait;
                st.phase_t = 0.0;
                st.wait_for = REFILL_FALL;
            }
        }
    }
    if st.stack.len() >= 2 {
        st.sway_v += (sway_push * 4.0 - 9.0 * st.sway - 2.2 * st.sway_v) * dt;
        st.sway += st.sway_v * dt;
        if st.sway.abs() > 1.0 {
            // пирамида рухнула
            let had = st.phase == Phase::Grab;
            if had {
                if let Some(top) = st.top {
                    let tp = st.ps[top].pos + Vec2::new(0.0, 20.0);
                    st.dropped = Some((tp, Vec2::new(rng.range(-40.0, 40.0), 30.0)));
                }
                st.note = Some("Пирамида рухнула вместе с колбасой!".into());
            }
            collapse(&mut st, &mut rng, &mut commands);
            sfx.write(Sfx::Thud);
            sfx.write(Sfx::Fail);
            st.phase = Phase::Wait;
            st.phase_t = 0.0;
            st.wait_for = REFILL_FALL;
            st.top = None;
        }
    } else {
        st.sway *= (1.0 - dt * 4.0).max(0.0);
        st.sway_v = 0.0;
    }

    // --- движение по состояниям
    let sway = st.sway;
    let stack = st.stack.clone();
    let need = st.need;
    let mut kick = 0.0f32;
    for i in 0..n {
        let level = stack.iter().position(|&m| m == i);
        let p = &mut st.ps[i];
        match p.st {
            PS::Jump { t: jt, from } => {
                let nt = jt + dt / JUMP_TIME;
                let to = slot_pos(level.unwrap_or(0), sway);
                if nt >= 1.0 {
                    p.st = PS::Stack;
                    p.pos = to;
                    kick += rng.range(-1.1, 1.1);
                } else {
                    p.st = PS::Jump { t: nt, from };
                    p.pos = from.lerp(to, nt) + Vec2::new(0.0, 16.0 * (nt * std::f32::consts::PI).sin());
                }
            }
            PS::Stack => {
                p.pos = slot_pos(level.unwrap_or(0), sway);
            }
            PS::Fall { mut vel } => {
                vel.y -= 300.0 * dt;
                p.pos += vel * dt;
                p.pos.x = p.pos.x.clamp(-150.0, 150.0);
                if p.pos.y <= GROUND && vel.y < 0.0 {
                    p.pos.y = GROUND;
                    p.st = PS::Ground;
                    p.down = 1.3;
                    if (p.pos.x - STACK_X).abs() < 9.0 {
                        p.pos.x = STACK_X + if p.pos.x < STACK_X { -9.0 } else { 9.0 };
                    }
                } else {
                    p.st = PS::Fall { vel };
                }
            }
            PS::Hop { t: ht, from, to } => {
                let nt = ht + dt / 0.45;
                if nt >= 1.0 {
                    p.st = PS::Ground;
                    p.pos = to;
                } else {
                    p.st = PS::Hop { t: nt, from, to };
                    p.pos = from.lerp(to, nt) + Vec2::new(0.0, 12.0 * (nt * std::f32::consts::PI).sin());
                }
            }
            PS::Stuck { t: tt } => {
                let nt = tt - dt;
                if nt <= 0.0 {
                    p.st = PS::Fall { vel: Vec2::new(rng.range(-30.0, 30.0), 10.0) };
                    p.pos = Vec2::new(STACK_X, fort_bottom(need));
                } else {
                    p.st = PS::Stuck { t: nt };
                }
            }
            PS::Ground => {}
        }
    }
    st.sway_v += kick;

    // --- фазы
    match st.phase {
        Phase::Build => {
            let full = st.stack.len() >= st.need && st.stack.iter().all(|&m| st.ps[m].st == PS::Stack);
            if full && !ending {
                let top = *st.stack.last().unwrap_or(&0);
                st.phase = Phase::Grab;
                st.phase_t = 0.0;
                st.top = Some(top);
                st.in_window = false;
                st.decide_left = HUMAN_DECIDE;
                st.grab_id += 1;
                st.ps[top].bot.decide_at = None;
                sfx.write(Sfx::Cap);
            }
        }
        Phase::Grab => {
            let Some(top) = st.top else {
                st.phase = Phase::Wait;
                st.phase_t = 0.0;
                return;
            };
            st.decide_left -= dt;
            let it = if ending { Intent::default() } else { intents.get(top) };
            let keep = it.alt;
            let share = it.action || st.decide_left <= 0.0;
            if keep || share {
                let members = st.stack.clone();
                st.taken += 1;
                let tpos = st.ps[top].pos;
                if keep {
                    st.ps[top].score += KEEP_TOP;
                    st.ps[top].keeps += 1;
                    plus_label(&mut commands, &fart, tpos + Vec2::new(0.0, 30.0), KEEP_TOP, LAMP);
                    st.note = Some(format!("{} зажал колбасу!", roster.players[top].name));
                    // все, кроме верхнего, падают
                    st.stack.retain(|&m| m != top);
                    collapse(&mut st, &mut rng, &mut commands);
                    sfx.write(Sfx::Coin);
                    sfx.write(Sfx::Thud);
                    if rng.chance(STUCK_CHANCE) {
                        st.ps[top].st = PS::Stuck { t: 3.2 };
                        sfx.write(Sfx::Slip);
                    } else {
                        let side = if rng.chance(0.5) { -1.0 } else { 1.0 };
                        st.ps[top].st = PS::Hop { t: 0.0, from: tpos, to: Vec2::new(STACK_X + side * 30.0, GROUND) };
                        st.ps[top].win_t = 1.2;
                    }
                    st.wait_for = REFILL_KEEP;
                } else {
                    for (lvl, &m) in members.iter().enumerate() {
                        let v = if m == top { SHARE_TOP } else { SHARE_OTHER };
                        st.ps[m].score += v;
                        let pp = st.ps[m].pos;
                        plus_label(&mut commands, &fart, pp + Vec2::new(if lvl % 2 == 0 { -9.0 } else { 9.0 }, 12.0), v, GRASS);
                        let side = if lvl % 2 == 0 { -1.0 } else { 1.0 };
                        let to = Vec2::new(STACK_X + side * (18.0 + lvl as f32 * 9.0), GROUND);
                        st.ps[m].st = PS::Hop { t: 0.0, from: pp, to };
                        st.ps[m].win_t = 1.0;
                    }
                    burst(&mut commands, &mut rng, tpos + Vec2::new(0.0, 20.0), Color::srgb(0.75, 0.35, 0.35), 10, 40.0, 30.0);
                    st.stack.clear();
                    st.sway = 0.0;
                    st.sway_v = 0.0;
                    sfx.write(Sfx::Coin);
                    st.wait_for = REFILL_SHARE;
                }
                st.top = None;
                st.phase = Phase::Wait;
                st.phase_t = 0.0;
            }
        }
        Phase::Wait => {
            // колбаса на земле: кто первый добежит
            if let Some((mut dp, mut dv)) = st.dropped {
                if dp.y > GROUND + 2.0 || dv.y > 0.0 {
                    dv.y -= 300.0 * dt;
                    dp += dv * dt;
                    if dp.y <= GROUND + 2.0 {
                        dp.y = GROUND + 2.0;
                        dv = Vec2::ZERO;
                        sfx.write(Sfx::Splat);
                    }
                    dp.x = dp.x.clamp(-145.0, 145.0);
                    st.dropped = Some((dp, dv));
                } else if !ending {
                    let taker = (0..n).find(|&i| st.ps[i].st == PS::Ground && st.ps[i].down <= 0.0 && (st.ps[i].pos.x - dp.x).abs() < 7.0);
                    if let Some(i) = taker {
                        st.ps[i].score += PICKUP;
                        st.ps[i].win_t = 0.8;
                        plus_label(&mut commands, &fart, dp + Vec2::new(0.0, 20.0), PICKUP, LAMP);
                        st.dropped = None;
                        st.taken += 1;
                        sfx.write(Sfx::Coin);
                    }
                }
            }
            let stuck = st.ps.iter().any(|p| matches!(p.st, PS::Stuck { .. }));
            if st.phase_t >= st.wait_for && st.dropped.is_none() && !stuck && st.taken < st.total {
                st.phase = Phase::Build;
                st.phase_t = 0.0;
                if !st.in_window {
                    st.in_window = true;
                    sfx.write(Sfx::Click);
                }
            }
        }
    }

    // --- HUD
    let cur = (st.taken + 1).min(st.total);
    let human = roster.me().filter(|&h| h < n);
    hud.0 = match human {
        Some(h) => format!("Колбаса {cur}/{} · Ты: {}", st.total, st.ps[h].score),
        None => {
            let (li, ls) = st.ps.iter().enumerate().map(|(i, p)| (i, p.score)).max_by_key(|x| x.1).unwrap_or((0, 0));
            format!("Колбаса {cur}/{} · {} {}", st.total, roster.players[li].name, ls)
        }
    };

    // --- конец
    if !ending {
        let all_done = st.taken >= st.total && st.dropped.is_none();
        if all_done || clock.time_up() {
            // при равных очках выше тот, кто чаще лез в пирамиду
            let scores: Vec<f32> = st.ps.iter().take(n).map(|p| p.score as f32 + p.climbs.min(9) as f32 * 0.01).collect();
            st.places = RoundOver::from_scores(&scores).places;
            st.end_at = Some(t + if all_done { 1.6 } else { 1.2 });
            sfx.write(Sfx::Win);
        }
    }
}

// ---------------------------------------------------------------- картинка

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn visuals(
    st: Option<Res<Fort>>,
    fart: Option<Res<FortArt>>,
    roster: Res<Roster>,
    time: Res<Time>,
    mut beasts: Query<(&Beast, &mut Transform, &mut Critter), (Without<SausageSprite>, Without<Legs>, Without<Warn>)>,
    mut sausage: Query<(&mut Transform, &mut Visibility), (With<SausageSprite>, Without<Beast>, Without<Legs>, Without<Warn>, Without<WindowSausage>)>,
    mut wsausage: Query<&mut Visibility, (With<WindowSausage>, Without<SausageSprite>, Without<Legs>, Without<Warn>)>,
    mut legs: Query<(&Legs, &mut Sprite, &mut Transform, &mut Visibility), (Without<Beast>, Without<SausageSprite>, Without<Warn>, Without<WindowSausage>)>,
    mut warn: Query<(&mut Transform, &mut Visibility), (With<Warn>, Without<Beast>, Without<SausageSprite>, Without<Legs>, Without<WindowSausage>)>,
    mut prompt: Query<&mut Text, With<Prompt>>,
) {
    let (Some(st), Some(fart)) = (st, fart) else { return };
    let now = time.elapsed_secs();
    let ending = st.end_at.is_some();
    let worst = st.places.iter().copied().max().unwrap_or(0);
    for (b, mut tf, mut c) in &mut beasts {
        let Some(p) = st.ps.get(b.0) else { continue };
        let level = st.stack.iter().position(|&m| m == b.0);
        let z = match p.st {
            PS::Stack | PS::Jump { .. } => 10.0 + level.unwrap_or(0) as f32 * 0.3,
            _ => 12.0 + b.0 as f32 * 0.01,
        };
        tf.translation = Vec3::new(p.pos.x.round(), p.pos.y.round(), z);
        tf.rotation = if p.st == PS::Stack { Quat::from_rotation_z(-st.sway * 0.12) } else { Quat::IDENTITY };
        c.carry_prop = false;
        c.facing_left = p.facing_left;
        c.anim = match p.st {
            PS::Stuck { .. } => Anim::Hidden,
            PS::Fall { .. } => Anim::Fail,
            PS::Jump { .. } | PS::Hop { .. } => Anim::Run,
            PS::Stack => {
                if st.stack.len() > 1 || st.phase == Phase::Grab {
                    Anim::Carry
                } else {
                    Anim::Idle
                }
            }
            PS::Ground => {
                if p.down > 0.0 {
                    Anim::Fail
                } else if p.win_t > 0.0 {
                    Anim::Win
                } else if p.moving {
                    Anim::Run
                } else {
                    Anim::Idle
                }
            }
        };
        if ending && !st.places.is_empty() && p.st == PS::Ground {
            let pl = st.places.get(b.0).copied().unwrap_or(0);
            if pl == 0 && worst > 0 {
                c.anim = Anim::Win;
            } else if pl == worst && worst > 0 {
                c.anim = Anim::Fail;
            }
        }
    }

    // колбаса в окне / в лапах / на земле
    for mut v in &mut wsausage {
        *v = if st.in_window { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let Ok((mut tf, mut vis)) = sausage.single_mut() {
        if let Some((dp, _)) = st.dropped {
            tf.translation = Vec3::new(dp.x.round(), dp.y.round(), 14.0);
            tf.rotation = Quat::IDENTITY;
            *vis = Visibility::Inherited;
        } else if let (Phase::Grab, Some(top)) = (st.phase, st.top) {
            let pp = st.ps.get(top).map(|p| p.pos).unwrap_or_default();
            tf.translation = Vec3::new(pp.x.round(), (pp.y + 19.0).round(), 14.0);
            tf.rotation = Quat::from_rotation_z(-st.sway * 0.12);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }
    // ноги застрявшего
    let fb = fort_bottom(st.need);
    for (l, mut sp, mut tf, mut vis) in &mut legs {
        let stuck = st.ps.get(l.0).map(|p| matches!(p.st, PS::Stuck { .. })).unwrap_or(false);
        *vis = if stuck { Visibility::Inherited } else { Visibility::Hidden };
        if stuck {
            let f = ((now * 7.0) as i32 % 2) as usize;
            sp.image = fart.legs[f].clone();
            sp.color = roster.players.get(l.0).map(|p| p.color).unwrap_or(Color::WHITE);
            tf.translation = Vec3::new(STACK_X, fb + 4.0, 1.9);
        }
    }
    // предупреждение о падении
    if let Ok((mut tf, mut vis)) = warn.single_mut() {
        let top = st.stack.last().and_then(|&m| st.ps.get(m)).map(|p| p.pos);
        let danger = st.sway.abs() > 0.5 && st.stack.len() >= 2;
        if let (true, Some(tp)) = (danger, top) {
            let blink = (now * 10.0) as i32 % 2 == 0;
            *vis = if blink { Visibility::Inherited } else { Visibility::Hidden };
            tf.translation = Vec3::new((tp.x + 10.0).round(), (tp.y + 22.0).round(), 40.0);
        } else {
            *vis = Visibility::Hidden;
        }
    }
    // подсказка человеку
    if let Ok(mut text) = prompt.single_mut() {
        let human = roster.me();
        let mut s = String::new();
        if let Some(h) = human {
            if st.phase == Phase::Grab && st.top == Some(h) && !ending {
                s = format!("Колбаса твоя!  ПРОБЕЛ: поделиться   SHIFT: зажать  ({})", st.decide_left.ceil().max(0.0) as i32);
            } else if st.ps.get(h).map(|p| p.st == PS::Stack).unwrap_or(false) && st.phase == Phase::Build {
                s = "Стой смирно! SHIFT: спрыгнуть".into();
            } else if let Some(p) = st.ps.get(h) {
                if p.st == PS::Ground && st.phase == Phase::Build && st.in_window && st.stack.len() < st.need && (p.pos.x - STACK_X).abs() < JUMP_RANGE {
                    s = "ПРОБЕЛ: залезть на пирамиду".into();
                }
            }
        }
        if text.0 != s {
            text.0 = s;
        }
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Beast>();
    r.comp::<SausageSprite>();
    r.comp::<Legs>();
    r.comp::<Warn>();
    r.comp::<Prompt>();
    r.comp::<WindowSausage>();
    r.res::<Fort>();
    r.res::<FortArt>();
}
