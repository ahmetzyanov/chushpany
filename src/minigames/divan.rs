//! «Тащим диван»: две команды несут диваны по лестнице на 7-й этаж.
//! Жми действие в такт. Удержи второе действие ~1 с — отпустишь угол:
//! диван с командой едет на два этажа вниз, а тебе +3 крышечки (но место хуже).
use bevy::prelude::*;

use super::{on_screen, playing, Game};
use crate::art::{self, Art};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette::*;
use crate::scenery;

const G: Game = Game::Divan;
const FLOORS: usize = 7;
/// Ступеней в одном пролёте (пролёт = этаж).
const STEPS: f32 = 6.0;
/// Сколько ступеней до верхнего этажа.
const TOP: f32 = (FLOORS - 1) as f32 * STEPS;
/// Высота этажа.
const FH: f32 = 60.0;
/// Ширина пролёта и его начало (в локальных координатах половины 0..160).
const SPAN: f32 = 100.0;
const LX0: f32 = 30.0;
/// Где на экране стоит лестница под диваном.
const ANCHOR: f32 = -58.0;
/// Период такта и полуширина окна попадания.
const BEAT: f32 = 0.62;
const WIN: f32 = 0.16;
/// Первый такт.
const LEAD: f32 = 1.2;
const HOLD_BETRAY: f32 = 1.0;
/// На сколько ступеней уезжает диван при подставе (2 этажа).
const DROP: f32 = 12.0;
const BONUS: i32 = 3;

#[derive(Default, Clone)]
struct Team {
    members: Vec<usize>,
    /// Прогресс в ступенях (0..TOP).
    prog: f32,
    /// Плавный прогресс для рисования.
    shown: f32,
    wob: f32,
    wob_v: f32,
    /// Сколько ещё ехать вниз (ступеней).
    ride: f32,
    /// Отходят после поездки.
    stun: f32,
    cam: f32,
    finished: bool,
    /// Поездки и подъёмы для частиц.
    flash: f32,
}

#[derive(Default, Clone)]
struct Pl {
    team: usize,
    hit: bool,
    fumble: bool,
    hits: u32,
    traitor: bool,
    hold: f32,
    ride_dist: f32,
    lift: f32,
    /// Ноги предателя (локально в половине).
    stay: Vec2,
    stay_facing_left: bool,
    betray_t: f32,
    bot_press: Option<f32>,
    bot_hold: f32,
}

#[derive(Resource, Default, Clone)]
struct Divan {
    teams: [Team; 2],
    ps: Vec<Pl>,
    t: f32,
    /// Центр ближайшего неразрешённого такта.
    next_beat: f32,
    beeped: bool,
    box_flash: f32,
    winner: Option<usize>,
    end_at: Option<f32>,
    done: bool,
    note: Option<String>,
    places: Vec<u32>,
}

#[derive(Resource, Clone)]
struct DivanArt {
    digits: Vec<Handle<Image>>,
    slash: Handle<Image>,
    sofa: Handle<Image>,
    /// Строка шахматки 160×1 для дизеринга.
    dither: Handle<Image>,
}

#[derive(Component, Clone)]
struct HalfRoot(usize);
#[derive(Component, Clone)]
struct Sofa(usize);
#[derive(Component, Clone)]
struct Carrier(usize);
#[derive(Component, Clone)]
struct HoldBar(usize);
#[derive(Component, Clone)]
struct BeatMark(usize, f32);
#[derive(Component, Clone)]
struct BeatBox(usize);
#[derive(Component, Clone)]
struct FloorDigit(usize);

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, visuals.in_set(GameSet::Logic).after(logic).run_if(on_screen(G)));
}

// ---------------------------------------------------------------- геометрия

/// Точка пути дивана (локально в половине) и направление пролёта.
fn path(p: f32) -> (Vec2, f32, f32) {
    let p = p.clamp(0.0, TOP);
    let fl = (p / STEPS).floor().min((FLOORS - 2) as f32);
    let frac = p / STEPS - fl;
    let dir = if (fl as i32) % 2 == 0 { 1.0 } else { -1.0 };
    let x = if dir > 0.0 { LX0 + frac * SPAN } else { LX0 + SPAN - frac * SPAN };
    (Vec2::new(x, fl * FH + frac * FH), dir, frac)
}

/// Высота пола (ступени или площадки) под точкой x на пролёте этажа fl.
fn stair_y(fl: f32, dir: f32, x: f32) -> f32 {
    let u = if dir > 0.0 { x - LX0 } else { LX0 + SPAN - x };
    let sw = SPAN / STEPS;
    let sh = FH / STEPS;
    if u < 0.0 {
        fl * FH
    } else if u >= SPAN {
        (fl + 1.0) * FH
    } else {
        fl * FH + ((u / sw).floor() + 1.0) * sh
    }
}

fn half_x(team: usize) -> f32 {
    if team == 0 { -160.0 } else { 0.0 }
}

fn floor_of(prog: f32) -> usize {
    ((prog / STEPS + 1e-3).floor() as usize + 1).min(FLOORS)
}

// ---------------------------------------------------------------- сцена

fn build_art(images: &mut Assets<Image>) -> DivanArt {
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
    let slash = art::make(images, &["..w", "..w", ".w.", "w..", "w.."], &[('w', w)]);
    let sofa = art::make(
        images,
        &[
            "....kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk....",
            "....krrrrrrrrrrrrrrrrrrrrrrrrrrrrrrk....",
            "....khhhhhhhhhhhhhhhhhhhhhhhhhhhhhhk....",
            "....krrrrrrrrrrrrrrrrrrrrrrrrrrrrrrk....",
            "kkkkkkkrrrrrrrrrrrrrrrrrrrrrrrrrrkkkkkkk",
            "khrrrrkrrrrrrrrrrrrrrrrrrrrrrrrrrkhrrrrk",
            "khrrrrkkkkkkkkkkkkkkkkkkkkkkkkkkkkhrrrrk",
            "khrrrrkhhhhhhhhdhhhhhhhhdhhhhhhhhkhrrrrk",
            "khrrrrkrrrrrrrrdrrrrrrrrdrrrrrrrrkhrrrrk",
            "khrrrrkrrrrrrrrdrrrrrrrrdrrrrrrrrkhrrrrk",
            "kdddddkddddddddddddddddddddddddddkdddddk",
            "kddddddddddddddddddddddddddddddddddddddk",
            "kkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkk",
            "..kk................................kk..",
            "..kk................................kk..",
        ],
        &[('k', art::K), ('r', [0xb3, 0x47, 0x4f]), ('h', [0xd9, 0x74, 0x6a]), ('d', [0x7a, 0x2e, 0x36])],
    );
    let row: String = (0..160).map(|x| if x % 2 == 0 { 'w' } else { '.' }).collect();
    let dither = art::make(images, &[row.as_str()], &[('w', w)]);
    DivanArt { digits, slash, sofa, dither }
}

fn lrect(p: &mut ChildSpawnerCommands, x: f32, y: f32, w: f32, h: f32, col: Color, z: f32) {
    // x,y — левый нижний угол в локальных координатах половины
    p.spawn((Sprite::from_color(col, Vec2::new(w, h)), Transform::from_xyz(x + w / 2.0, y + h / 2.0, z)));
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    art: Res<Art>,
    roster: Res<Roster>,
    mut images: ResMut<Assets<Image>>,
    dart: Option<Res<DivanArt>>,
    mut rng: ResMut<GameRng>,
) {
    let dart = match dart {
        Some(d) => d.clone(),
        None => {
            let d = build_art(&mut images);
            commands.insert_resource(d.clone());
            d
        }
    };
    let n = roster.len();
    let scope = DespawnOnExit(G);

    // команды: перемешиваем, большая команда достаётся случайной стороне
    let mut order: Vec<usize> = roster.ids().collect();
    rng.shuffle(&mut order);
    let a = if n % 2 == 1 && rng.chance(0.5) { n / 2 + 1 } else { n / 2 };
    let mut st = Divan { ps: vec![Pl::default(); n], next_beat: LEAD, ..default() };
    for (k, &p) in order.iter().enumerate() {
        let t = if k < a { 0 } else { 1 };
        st.teams[t].members.push(p);
        st.ps[p].team = t;
    }
    for t in 0..2 {
        st.teams[t].members.sort();
    }

    // небо за домом (видно над крышей)
    scenery::sky(&mut commands, scope.clone(), 320.0, 180.0, &[NIGHT, NIGHT, DUSK, DUSK, PLUM], -1.0);
    scenery::stars(&mut commands, scope.clone(), 5, 30, 90.0, -0.9);

    for t in 0..2 {
        let mut lcg = scenery::Lcg(31 + t as u64 * 17);
        commands
            .spawn((HalfRoot(t), Transform::from_xyz(half_x(t), ANCHOR, 0.0), Visibility::default(), scope.clone()))
            .with_children(|p| {
                let roof = (FLOORS - 1) as f32 * FH + 52.0;
                // подвал
                lrect(p, 0.0, -80.0, 160.0, 80.0, Color::srgb(0.17, 0.14, 0.19), 0.5);
                // стены: внизу краска, сверху побелка
                for f in 0..FLOORS {
                    let y = f as f32 * FH;
                    let h = if f + 1 == FLOORS { roof - y } else { FH };
                    lrect(p, 0.0, y, 160.0, h, Color::srgb(0.74, 0.72, 0.76), 1.0);
                    let paint = if t == 0 { Color::srgb(0.30, 0.47, 0.42) } else { Color::srgb(0.31, 0.43, 0.54) };
                    lrect(p, 0.0, y, 160.0, 26.0, paint, 1.01);
                    // дизеринг на границе краски
                    p.spawn((
                        Sprite { image: dart.dither.clone(), color: paint, flip_x: f % 2 == 1, ..default() },
                        Transform::from_xyz(80.0, y + 26.5, 1.02),
                    ));
                    // окно на пролёте
                    lrect(p, 68.0, y + 30.0, 24.0, 18.0, Color::srgb(0.36, 0.33, 0.4), 1.1);
                    let lit = lcg.next() < 0.3;
                    lrect(p, 70.0, y + 32.0, 9.0, 14.0, if lit { DUSK } else { NIGHT }, 1.11);
                    lrect(p, 81.0, y + 32.0, 9.0, 14.0, if lit { DUSK } else { NIGHT }, 1.11);
                    // двери квартир на площадках
                    for &dx in &[6.0, 138.0] {
                        lrect(p, dx, y, 16.0, 26.0, Color::srgb(0.29, 0.23, 0.23), 1.2);
                        lrect(p, dx + 1.0, y, 14.0, 25.0, RUST, 1.21);
                        lrect(p, dx + if dx < 80.0 { 11.0 } else { 2.0 }, y + 12.0, 2.0, 2.0, LAMP, 1.22);
                    }
                    // табличка с номером этажа
                    lrect(p, 26.0, y + 36.0, 9.0, 9.0, INK, 1.3);
                    lrect(p, 27.0, y + 37.0, 7.0, 7.0, CREAM, 1.31);
                    p.spawn((
                        Sprite { image: dart.digits[(f + 1) % 10].clone(), color: INK, ..default() },
                        Transform::from_xyz(30.5, y + 40.5, 1.32),
                    ));
                    // плиты площадок (кроме пролёта)
                    lrect(p, 0.0, y - 5.0, LX0, 5.0, CURB, 2.0);
                    lrect(p, LX0 + SPAN, y - 5.0, 160.0 - LX0 - SPAN, 5.0, CURB, 2.0);
                    lrect(p, 0.0, y - 5.0, LX0, 1.0, ASPHALT, 2.01);
                    lrect(p, LX0 + SPAN, y - 5.0, 160.0 - LX0 - SPAN, 1.0, ASPHALT, 2.01);
                    // пролёт
                    if f + 1 < FLOORS {
                        let dir = if f % 2 == 0 { 1.0 } else { -1.0 };
                        let sw = SPAN / STEPS;
                        let sh = FH / STEPS;
                        // дальний марш (влево) темнее, чтобы марши не путались
                        let far = dir < 0.0;
                        let (c_step, c_edge, c_under, c_rail) = if far {
                            (Color::srgb(0.55, 0.53, 0.6), Color::srgb(0.7, 0.68, 0.72), Color::srgb(0.4, 0.38, 0.45), Color::srgb(0.3, 0.2, 0.2))
                        } else {
                            (CURB, CREAM, Color::srgb(0.48, 0.45, 0.52), Color::srgb(0.42, 0.22, 0.2))
                        };
                        let zf = if far { -0.5 } else { 0.0 };
                        for j in 0..STEPS as usize {
                            let x = if dir > 0.0 { LX0 + j as f32 * sw } else { LX0 + SPAN - (j as f32 + 1.0) * sw };
                            let top = y + (j as f32 + 1.0) * sh;
                            lrect(p, x, top - sh - 6.0, sw, sh + 6.0, c_step, 2.0 + zf);
                            lrect(p, x, top - 1.0, sw, 1.0, c_edge, 2.02 + zf);
                            lrect(p, x, top - sh - 6.0, sw, 2.0, c_under, 2.01 + zf);
                            // перила: стойки и поручень ступеньками (у дальнего марша — за спиной)
                            let px = if dir > 0.0 { x + 2.0 } else { x + sw - 3.0 };
                            let zr = if far { 1.5 } else { 9.0 };
                            lrect(p, px, top, 1.0, 22.0, if far { Color::srgb(0.35, 0.32, 0.4) } else { INK }, zr);
                            lrect(p, x, top + 22.0, sw, 2.0, c_rail, zr + 0.01);
                        }
                    }
                }
                // крыша
                lrect(p, 0.0, roof, 160.0, 6.0, PANEL_DARK, 2.0);
                lrect(p, 0.0, roof + 6.0, 160.0, 2.0, INK, 2.0);
            });
    }
    // стена между подъездами
    commands.spawn((Sprite::from_color(INK, Vec2::new(4.0, 180.0)), Transform::from_xyz(0.0, 0.0, 30.0), scope.clone()));

    // индикатор такта и номер этажа внизу каждой половины
    for t in 0..2 {
        let cx = half_x(t) + 80.0;
        commands.spawn((Sprite::from_color(INK, Vec2::new(84.0, 9.0)), Transform::from_xyz(cx, -83.5, 40.0), scope.clone()));
        commands.spawn((Sprite::from_color(Color::srgb(0.24, 0.22, 0.33), Vec2::new(82.0, 7.0)), Transform::from_xyz(cx, -83.5, 40.1), scope.clone()));
        commands.spawn((BeatBox(t), Sprite::from_color(PANEL_DARK, Vec2::new(8.0, 7.0)), Transform::from_xyz(cx, -83.5, 40.2), scope.clone()));
        for side in [-1.0, 1.0] {
            commands.spawn((BeatMark(t, side), Sprite::from_color(LAMP, Vec2::new(3.0, 5.0)), Transform::from_xyz(cx, -83.5, 40.3), scope.clone()));
        }
        // плашка «N/FLOORS»
        let px = half_x(t) + 16.0;
        commands.spawn((Sprite::from_color(INK, Vec2::new(25.0, 11.0)), Transform::from_xyz(px + 1.5, -83.5, 40.0), scope.clone()));
        commands.spawn((FloorDigit(t), Sprite { image: dart.digits[1].clone(), color: LAMP, ..default() }, Transform::from_xyz(px - 6.0, -83.5, 40.2).with_scale(Vec3::splat(1.0)), scope.clone()));
        commands.spawn((Sprite { image: dart.slash.clone(), color: CREAM, ..default() }, Transform::from_xyz(px + 1.5, -83.5, 40.2), scope.clone()));
        commands.spawn((Sprite { image: dart.digits[FLOORS].clone(), color: CREAM, ..default() }, Transform::from_xyz(px + 9.0, -83.5, 40.2), scope.clone()));
    }

    for t in 0..2 {
        commands.spawn((Sofa(t), Sprite { image: dart.sofa.clone(), ..default() }, Transform::from_xyz(0.0, 0.0, 11.0), scope.clone()));
    }
    for i in 0..n {
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(half_x(st.ps[i].team) + 20.0, ANCHOR));
        commands.entity(e).remove::<YSort>().insert((Carrier(i), scope.clone()));
        commands.spawn((HoldBar(i), Sprite::from_color(RED, Vec2::new(1.0, 2.0)), Transform::from_xyz(0.0, 0.0, 45.0), Visibility::Hidden, scope.clone()));
    }
    commands.insert_resource(st);
}

// ---------------------------------------------------------------- боты

fn bots(
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    mut st: ResMut<Divan>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    time: Res<Time>,
) {
    let dt = time.delta_secs();
    let t = st.t;
    let next = st.next_beat;
    let n = roster.len().min(st.ps.len());
    for i in 0..n {
        if !roster.players[i].is_bot {
            continue;
        }
        let team = st.ps[i].team;
        let mut it = Intent::default();
        if st.ps[i].traitor || st.end_at.is_some() {
            intents.set(i, it);
            continue;
        }
        // держит Shift, чтобы отпустить угол
        if st.ps[i].bot_hold > 0.0 {
            st.ps[i].bot_hold -= dt;
            it.alt_held = true;
            intents.set(i, it);
            continue;
        }
        let tm = &st.teams[team];
        if tm.ride > 0.0 || tm.stun > 0.0 || tm.finished {
            st.ps[i].bot_press = None;
            intents.set(i, it);
            continue;
        }
        // план нажатия на ближайший такт
        if st.ps[i].bot_press.is_none() {
            let s = skill.get(i);
            let sigma = 0.04 + (1.0 - s) * 0.17;
            st.ps[i].bot_press = Some(next + rng.range(-1.0, 1.0) * sigma * 1.6);
        }
        if let Some(pt) = st.ps[i].bot_press {
            if t >= pt {
                it.action = true;
                it.action_held = true;
                // следующее нажатие спланируем после разрешения такта
                st.ps[i].bot_press = Some(f32::INFINITY);
            }
        }
        intents.set(i, it);
    }
}

/// После такта: боты планируют новое нажатие, а иногда решают подставить команду.
fn bots_after_beat(st: &mut Divan, roster: &Roster, rng: &mut GameRng) {
    for i in 0..st.ps.len().min(roster.len()) {
        if !roster.players[i].is_bot {
            continue;
        }
        st.ps[i].bot_press = None;
        if st.ps[i].traitor || st.ps[i].bot_hold > 0.0 {
            continue;
        }
        let team = st.ps[i].team;
        let other = 1 - team;
        let tm = &st.teams[team];
        let active = tm.members.iter().filter(|&&m| !st.ps[m].traitor).count();
        if active < 2 || tm.ride > 0.0 || tm.stun > 0.0 || tm.finished || tm.prog < STEPS {
            continue;
        }
        // кто-то в команде уже держит
        if tm.members.iter().any(|&m| st.ps[m].bot_hold > 0.0) {
            continue;
        }
        let behind = st.teams[other].prog - tm.prog;
        let mut p = 0.0022;
        if behind > 3.0 {
            p *= 3.0;
        }
        if st.teams[other].finished {
            p = 0.0;
        }
        if rng.chance(p) {
            st.ps[i].bot_hold = HOLD_BETRAY + 0.15;
        }
    }
}

// ---------------------------------------------------------------- логика

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    intents: Res<Intents>,
    mut st: ResMut<Divan>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut out: MessageWriter<RoundOver>,
    mut hud: ResMut<HudLine>,
    mut commands: Commands,
) {
    let dt = time.delta_secs().min(0.1);
    if st.done {
        return;
    }
    let n = roster.len().min(st.ps.len());
    st.t += dt;
    let t = st.t;

    // конец раунда с паузой
    if let Some(at) = st.end_at {
        if t >= at {
            st.done = true;
            let mut r = RoundOver { places: st.places.clone(), ..default() };
            r.bonus = (0..n).filter(|&i| st.ps[i].traitor).map(|i| (i, BONUS)).collect();
            r.note = st.note.clone();
            out.write(r);
        }
        return;
    }

    // ввод: нажатия в такт и удержание «отпустить угол»
    let mut betray: Vec<usize> = Vec::new();
    for i in 0..n {
        let it = intents.get(i);
        let team = st.ps[i].team;
        let busy = {
            let tm = &st.teams[team];
            tm.ride > 0.0 || tm.stun > 0.0 || tm.finished
        };
        if st.ps[i].traitor || busy {
            st.ps[i].hold = 0.0;
            continue;
        }
        if it.action {
            let c = st.next_beat;
            if (t - c).abs() <= WIN {
                if !st.ps[i].fumble && !st.ps[i].hit {
                    st.ps[i].hit = true;
                    st.ps[i].lift = 1.0;
                } else {
                    // двойное нажатие — сбил ритм
                    st.ps[i].hit = false;
                    st.ps[i].fumble = true;
                }
            } else if t < c - WIN && t > c - BEAT + WIN + 0.12 {
                // рано (поздние нажатия сразу после окна прощаем)
                st.ps[i].fumble = true;
                st.ps[i].hit = false;
            }
        }
        let active = st.teams[team].members.iter().filter(|&&m| !st.ps[m].traitor).count();
        if it.alt_held && active >= 2 {
            st.ps[i].hold += dt;
            if st.ps[i].hold >= HOLD_BETRAY {
                betray.push(i);
            }
        } else {
            st.ps[i].hold = 0.0;
        }
        st.ps[i].lift = (st.ps[i].lift - dt * 4.0).max(0.0);
    }
    for i in betray {
        let team = st.ps[i].team;
        if st.teams[team].ride > 0.0 || st.ps[i].traitor {
            continue;
        }
        let active = st.teams[team].members.iter().filter(|&&m| !st.ps[m].traitor).count();
        if active < 2 {
            continue;
        }
        // где он стоит сейчас
        let (pos, dir, _) = path(st.teams[team].shown);
        let slot = st.teams[team].members.iter().filter(|&&m| !st.ps[m].traitor).position(|&m| m == i).unwrap_or(0);
        let off = slot_offset(slot, active) * dir;
        let fl = (st.teams[team].shown.clamp(0.0, TOP) / STEPS).floor().min((FLOORS - 2) as f32);
        let x = (pos.x + off).clamp(4.0, 156.0);
        st.ps[i].stay = Vec2::new(x, stair_y(fl, dir, x));
        st.ps[i].stay_facing_left = dir > 0.0;
        st.ps[i].traitor = true;
        st.ps[i].hold = 0.0;
        st.ps[i].betray_t = t;
        st.ps[i].hit = false;
        let drop = DROP.min(st.teams[team].prog);
        st.teams[team].ride = drop.max(0.01);
        for &m in &st.teams[team].members.clone() {
            if !st.ps[m].traitor {
                st.ps[m].ride_dist += drop;
                st.ps[m].hit = false;
                st.ps[m].fumble = false;
            }
        }
        let name = roster.players[i].name.clone();
        st.note = Some(format!("{name} отпустил угол!"));
        sfx.write(Sfx::Whoosh);
        sfx.write(Sfx::Coin);
        let w = Vec2::new(half_x(team), ANCHOR - st.teams[team].cam) + st.ps[i].stay + Vec2::new(0.0, 18.0);
        burst(&mut commands, &mut rng, w, LAMP, 14, 50.0, 46.0);
    }

    // поездка вниз и отходняк
    for tm in st.teams.iter_mut() {
        if tm.ride > 0.0 {
            let d = (dt * 22.0).min(tm.ride);
            tm.ride -= d;
            tm.prog = (tm.prog - d).max(0.0);
            tm.wob = (t * 30.0).sin() * 1.5;
            if tm.ride <= 1e-4 {
                tm.ride = 0.0;
                tm.stun = 1.3;
                tm.prog = tm.prog.round();
            }
        } else if tm.stun > 0.0 {
            tm.stun = (tm.stun - dt).max(0.0);
        }
    }
    if st.teams.iter().any(|tm| tm.ride > 0.0) && (t * 8.0).fract() < dt * 8.0 {
        sfx.write(Sfx::Thud);
    }

    // такт: бип в центре, разрешение после окна
    if !st.beeped && t >= st.next_beat {
        st.beeped = true;
        st.box_flash = 0.14;
        sfx.write(Sfx::Beep);
    }
    st.box_flash = (st.box_flash - dt).max(0.0);
    if t > st.next_beat + WIN {
        let mut stepped = false;
        let mut slipped = false;
        for k in 0..2 {
            let busy = st.teams[k].ride > 0.0 || st.teams[k].stun > 0.0 || st.teams[k].finished;
            let active: Vec<usize> = st.teams[k].members.iter().copied().filter(|&m| !st.ps[m].traitor).collect();
            if busy || active.is_empty() {
                continue;
            }
            let hits = active.iter().filter(|&&m| st.ps[m].hit && !st.ps[m].fumble).count();
            let na = active.len();
            for &m in &active {
                if st.ps[m].hit && !st.ps[m].fumble {
                    st.ps[m].hits += 1;
                }
            }
            let tm = &mut st.teams[k];
            if hits == na {
                tm.prog += 1.0;
                tm.flash = 0.2;
                stepped = true;
            } else if hits * 2 >= na {
                tm.prog += hits as f32 / na as f32;
                tm.wob_v += if rng.chance(0.5) { 2.0 } else { -2.0 };
                stepped = true;
            } else {
                tm.prog = (tm.prog - 0.4).max(0.0);
                tm.wob_v += if rng.chance(0.5) { 6.0 } else { -6.0 };
                slipped = true;
            }
            if tm.prog >= TOP - 1e-3 {
                tm.prog = TOP;
                tm.finished = true;
                if st.winner.is_none() {
                    st.winner = Some(k);
                }
            }
        }
        if slipped {
            sfx.write(Sfx::Thud);
        } else if stepped {
            sfx.write(Sfx::Click);
        }
        for p in st.ps.iter_mut() {
            p.hit = false;
            p.fumble = false;
        }
        st.next_beat += BEAT;
        st.beeped = false;
        bots_after_beat(&mut st, &roster, &mut rng);
    }

    // качание дивана
    for tm in st.teams.iter_mut() {
        tm.wob_v += (-40.0 * tm.wob - 5.0 * tm.wob_v) * dt;
        tm.wob += tm.wob_v * dt;
        tm.flash = (tm.flash - dt).max(0.0);
        if tm.ride <= 0.0 {
            tm.shown += (tm.prog - tm.shown) * (dt * 8.0).min(1.0);
        } else {
            tm.shown = tm.prog;
        }
    }

    // HUD
    let human = roster.me();
    let f0 = floor_of(st.teams[0].prog);
    let f1 = floor_of(st.teams[1].prog);
    hud.0 = match human {
        Some(h) if h < n => {
            let my = st.ps[h].team;
            let (a, b) = if my == 0 { (f0, f1) } else { (f1, f0) };
            if st.ps[h].traitor {
                format!("Ты сбросил диван (+{BONUS}). Этаж {a}/{FLOORS}")
            } else {
                format!("Этаж {a}/{FLOORS} · соседи {b}/{FLOORS}")
            }
        }
        _ => format!("Этаж {f0}/{FLOORS} · {f1}/{FLOORS}"),
    };

    // решающее событие или время вышло
    let finished = st.winner.is_some();
    if finished || clock.time_up() {
        st.places = compute_places(&st, n);
        if finished {
            sfx.write(Sfx::Win);
        }
        st.end_at = Some(t + 1.3);
    }
}

/// Места: команда выше → внутри по вкладу; предатели ниже; ниже всех — тот, кто больше всех проехал вниз.
fn compute_places(st: &Divan, n: usize) -> Vec<u32> {
    let mut teams = [0usize, 1usize];
    let key = |k: usize| -> f32 {
        let tm = &st.teams[k];
        let mut v = tm.prog;
        if st.winner == Some(k) {
            v += 1000.0;
        }
        v
    };
    teams.sort_by(|a, b| key(*b).partial_cmp(&key(*a)).unwrap_or(std::cmp::Ordering::Equal));
    // жертва: больше всех проехал вниз
    let victim = (0..n)
        .filter(|&i| !st.ps[i].traitor && st.ps[i].ride_dist > 0.0)
        .max_by(|&a, &b| st.ps[a].ride_dist.partial_cmp(&st.ps[b].ride_dist).unwrap_or(std::cmp::Ordering::Equal));
    let mut order: Vec<usize> = Vec::new();
    for &k in &teams {
        let mut ms: Vec<usize> = st.teams[k].members.iter().copied().filter(|&m| m < n && !st.ps[m].traitor && Some(m) != victim).collect();
        ms.sort_by(|a, b| st.ps[*b].hits.cmp(&st.ps[*a].hits));
        order.extend(ms);
    }
    let mut tr: Vec<usize> = (0..n).filter(|&i| st.ps[i].traitor).collect();
    tr.sort_by(|a, b| st.ps[*b].hits.cmp(&st.ps[*a].hits));
    order.extend(tr);
    if let Some(v) = victim {
        order.push(v);
    }
    let mut places = RoundOver::from_order(&order, n).places;
    // равные команды при равном прогрессе — общие места по вкладу не ломаем, но ничьи не нужны
    places.truncate(n);
    places
}

/// Смещение носильщика вдоль дивана.
fn slot_offset(slot: usize, count: usize) -> f32 {
    if count <= 1 {
        return 0.0;
    }
    -16.0 + 32.0 * slot as f32 / (count - 1) as f32
}

// ---------------------------------------------------------------- картинка

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn visuals(
    time: Res<Time>,
    st: Option<ResMut<Divan>>,
    dart: Option<Res<DivanArt>>,
    mut roots: Query<(&HalfRoot, &mut Transform), (Without<Sofa>, Without<Carrier>, Without<HoldBar>, Without<BeatMark>)>,
    mut sofas: Query<(&Sofa, &mut Transform), (Without<HalfRoot>, Without<Carrier>, Without<HoldBar>, Without<BeatMark>)>,
    mut carriers: Query<(&Carrier, &mut Transform, &mut Critter), (Without<HalfRoot>, Without<Sofa>, Without<HoldBar>, Without<BeatMark>)>,
    mut bars: Query<(&HoldBar, &mut Transform, &mut Sprite, &mut Visibility), (Without<HalfRoot>, Without<Sofa>, Without<Carrier>, Without<BeatMark>)>,
    mut marks: Query<(&BeatMark, &mut Transform), (Without<HalfRoot>, Without<Sofa>, Without<Carrier>, Without<HoldBar>)>,
    mut boxes: Query<(&BeatBox, &mut Sprite), (Without<HoldBar>, Without<FloorDigit>)>,
    mut digits: Query<(&FloorDigit, &mut Sprite), (Without<HoldBar>, Without<BeatBox>)>,
) {
    let Some(mut st) = st else { return };
    let Some(dart) = dart else { return };
    let dt = time.delta_secs().min(0.1);
    let ending = st.end_at.is_some();

    // камеры половин
    for k in 0..2 {
        let (pos, _, _) = path(st.teams[k].shown);
        let target = pos.y;
        let tm = &mut st.teams[k];
        tm.cam += (target - tm.cam) * (dt * 6.0).min(1.0);
    }
    for (r, mut tf) in &mut roots {
        if let Some(tm) = st.teams.get(r.0) {
            tf.translation.y = (ANCHOR - tm.cam).round();
        }
    }

    let sh = FH / STEPS;
    // диваны
    let mut sofa_pose = [(Vec2::ZERO, 0.0f32, 1.0f32); 2];
    for k in 0..2 {
        let tm = &st.teams[k];
        let (pos, dir, frac) = path(tm.shown);
        let ease = (frac * 3.0).min((1.0 - frac) * 3.0).clamp(0.35, 1.0);
        let base = Vec2::new(half_x(k), ANCHOR - tm.cam);
        let tilt = dir * (FH / SPAN).atan() * ease + tm.wob * 0.05;
        let riding = tm.ride > 0.0;
        let lift = if riding { 2.0 } else { 18.0 + sh * 0.5 };
        let c = base + pos + Vec2::new(0.0, lift);
        sofa_pose[k] = (c, tilt, dir);
    }
    for (s, mut tf) in &mut sofas {
        let Some(&(c, tilt, dir)) = sofa_pose.get(s.0) else { continue };
        tf.translation.x = c.x.round();
        tf.translation.y = c.y.round();
        tf.rotation = Quat::from_rotation_z(tilt);
        tf.scale.x = if dir < 0.0 { -1.0 } else { 1.0 };
    }

    // носильщики
    let now = st.t;
    let places = st.places.clone();
    let worst = places.iter().copied().max().unwrap_or(0);
    // команда-победитель для анимации (или лидер, если время вышло)
    let win_team = st.winner.or_else(|| places.iter().position(|&p| p == 0).and_then(|i| st.ps.get(i)).map(|p| p.team));
    for (cr, mut tf, mut c) in &mut carriers {
        let i = cr.0;
        let Some(p) = st.ps.get(i) else { continue };
        let k = p.team;
        let tm = &st.teams[k];
        let base = Vec2::new(half_x(k), ANCHOR - tm.cam);
        if p.traitor {
            let w = base + p.stay;
            tf.translation = Vec3::new(w.x.round(), w.y.round(), 10.5);
            c.facing_left = p.stay_facing_left;
            c.anim = if now - p.betray_t < 1.6 { Anim::Win } else { Anim::Idle };
        } else {
            let active: Vec<usize> = tm.members.iter().copied().filter(|&m| !st.ps[m].traitor).collect();
            let slot = active.iter().position(|&m| m == i).unwrap_or(0);
            let (pos, dir, _) = path(tm.shown);
            let off = slot_offset(slot, active.len()) * dir;
            let (sc, tilt, _) = sofa_pose[k];
            if tm.ride > 0.0 {
                // едут вниз верхом на диване
                let along = Vec2::new(tilt.cos(), tilt.sin()) * slot_offset(slot, active.len()) * 0.8;
                let w = sc + along + Vec2::new(0.0, 6.0);
                tf.translation = Vec3::new(w.x.round(), w.y.round(), 11.5 + slot as f32 * 0.01);
                c.anim = Anim::Fail;
            } else {
                let fl = (tm.shown.clamp(0.0, TOP) / STEPS).floor().min((FLOORS - 2) as f32);
                let x = (pos.x + off).clamp(2.0, 158.0);
                let y = stair_y(fl, dir, x) + p.lift * 2.0;
                let w = base + Vec2::new(x, y);
                tf.translation = Vec3::new(w.x.round(), w.y.round(), 10.0 + slot as f32 * 0.01);
                c.facing_left = dir < 0.0;
                c.carry_prop = false;
                c.anim = if tm.stun > 0.0 { Anim::Fail } else { Anim::Carry };
            }
        }
        if ending && !places.is_empty() {
            let pl = places.get(i).copied().unwrap_or(0);
            if Some(p.team) == win_team && !p.traitor && pl != worst {
                c.anim = Anim::Win;
            } else if pl == worst {
                c.anim = Anim::Fail;
            } else if !p.traitor && c.anim == Anim::Carry {
                c.anim = Anim::Idle;
            }
        }
    }

    // полоски «отпускаю угол»
    let carriers_pos: Vec<(usize, Vec3)> = carriers.iter().map(|(cr, tf, _)| (cr.0, tf.translation)).collect();
    for (hb, mut tf, mut sp, mut vis) in &mut bars {
        let hold = st.ps.get(hb.0).map(|p| p.hold).unwrap_or(0.0);
        if hold > 0.05 {
            if let Some((_, pos)) = carriers_pos.iter().find(|(i, _)| *i == hb.0) {
                let w = (hold / HOLD_BETRAY).min(1.0) * 14.0;
                sp.custom_size = Some(Vec2::new(w.max(1.0), 2.0));
                tf.translation = Vec3::new((pos.x - 7.0 + w / 2.0).round(), pos.y - 4.0, 45.0);
                *vis = Visibility::Visible;
                continue;
            }
        }
        *vis = Visibility::Hidden;
    }

    // такт
    let phase = ((st.next_beat - st.t) / BEAT).clamp(0.0, 1.0);
    for (m, mut tf) in &mut marks {
        let cx = half_x(m.0) + 80.0;
        tf.translation.x = (cx + m.1 * (4.0 + 36.0 * phase)).round();
    }
    for (b, mut sp) in &mut boxes {
        let tm = &st.teams[b.0];
        sp.color = if st.box_flash > 0.0 {
            LAMP
        } else if tm.ride > 0.0 || tm.stun > 0.0 {
            RED
        } else if tm.flash > 0.0 {
            GRASS
        } else {
            PANEL_DARK
        };
    }
    for (d, mut sp) in &mut digits {
        let f = floor_of(st.teams[d.0].prog);
        sp.image = dart.digits[f % 10].clone();
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<HalfRoot>();
    r.comp::<Sofa>();
    r.comp::<Carrier>();
    r.comp::<HoldBar>();
    r.comp::<BeatMark>();
    r.comp::<BeatBox>();
    r.comp::<FloorDigit>();
    r.res::<Divan>();
    r.res::<DivanArt>();
}
