//! «Стометровка»: бег с барьерами (как «Track & Field»). Две кнопки по очереди — разгон,
//! одна дважды — сбился с шага. Перед бордюром — прыжок вверх, иначе споткнулся.
use bevy::prelude::*;

use super::kit::*;
use super::{on_screen, playing, Game};
use crate::art::{self, Art};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

const G: Game = Game::Stometrovka;
const START_X: f32 = -140.0;
const FINISH_X: f32 = 120.0;
const DIST: f32 = 100.0;
const HURDLES: [f32; 4] = [20.0, 40.0, 60.0, 80.0];
const STEP_V: f32 = 0.9;
const V_MAX: f32 = 11.0;
const JUMP_V: f32 = 90.0;
const GRAVITY: f32 = 420.0;
const CLEAR: f32 = 3.0;
const TRIP: f32 = 0.6;

#[derive(Component, Clone)]
struct Runner {
    i: usize,
    lane_y: f32,
    d: f32,
    v: f32,
    /// Последняя кнопка: 0 — никакой, 1 — действие, 2 — второе.
    last: u8,
    h: f32,
    vy: f32,
    up_armed: bool,
    trip: f32,
    next: usize,
    finish: Option<f32>,
}

#[derive(Component, Clone)]
struct Hurdle {
    i: usize,
    k: usize,
}

#[derive(Resource, Clone)]
struct St {
    knocked: Vec<[bool; 4]>,
    finished: u32,
    end: End,
}

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    t: f32,
    foot: u8,
    jump_err: Option<f32>,
    jumped: usize,
}

fn x_of(d: f32) -> f32 {
    START_X + d.clamp(0.0, DIST) / DIST * (FINISH_X - START_X)
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, hurdles.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    let lane = (72.0 / n as f32).min(14.0);
    // ларёк у финиша
    commands.spawn((Sprite::from_color(palette::BIN_GREEN, Vec2::new(30.0, 30.0)), Transform::from_xyz(144.0, -4.0, 1.5), scope.clone()));
    commands.spawn((Sprite::from_color(palette::RED, Vec2::new(34.0, 5.0)), Transform::from_xyz(144.0, 12.0, 1.6), scope.clone()));
    commands.spawn((Sprite::from_color(palette::LAMP, Vec2::new(20.0, 10.0)), Transform::from_xyz(144.0, -2.0, 1.6), scope.clone()));
    // старт и финиш мелом
    for x in [START_X, FINISH_X] {
        commands.spawn((Sprite::from_color(palette::CREAM, Vec2::new(2.0, lane * n as f32 + 4.0)), Transform::from_xyz(x, -86.0 + lane * n as f32 / 2.0, 1.6), scope.clone()));
    }
    let hurdle = art::make(&mut images, &["kkkkk", "kwwwk", "kkkkk", "k...k", "k...k"], &[('k', art::K), ('w', [0xf0, 0xec, 0xe6])]);
    for i in 0..n {
        let y = (-84.0 + lane * (n - 1 - i) as f32).round();
        commands.spawn((Sprite::from_color(palette::ASPHALT_DARK, Vec2::new(FINISH_X - START_X + 20.0, 1.0)), Transform::from_xyz((START_X + FINISH_X) / 2.0, y - 2.0, 1.55), scope.clone()));
        for (k, &d) in HURDLES.iter().enumerate() {
            commands.spawn((Hurdle { i, k }, Sprite { image: hurdle.clone(), ..default() }, Transform::from_xyz(x_of(d), y + 2.0, 10.0 + (n - i) as f32 * 0.1 - 0.05), scope.clone()));
        }
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(START_X, y));
        commands
            .entity(e)
            .insert((Runner { i, lane_y: y, d: 0.0, v: 0.0, last: 0, h: 0.0, vy: 0.0, up_armed: true, trip: 0.0, next: 0, finish: None }, scope.clone()))
            .remove::<YSort>();
        commands.entity(e).entry::<Transform>().and_modify(move |mut t| t.translation.z = 10.0 + (n - i) as f32 * 0.1);
    }
    commands.insert_resource(St { knocked: vec![[false; 4]; n], finished: 0, end: End::default() });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = String::new();
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    roster: Res<Roster>,
    mut st: ResMut<St>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut q: Query<(&mut Runner, &mut Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    let mut list: Vec<_> = q.iter_mut().collect();
    list.sort_by_key(|x| x.0.i);
    if st.end.over() {
        return;
    }
    for (r, tf, c) in list.iter_mut() {
        if r.finish.is_some() {
            c.anim = Anim::Win;
            continue;
        }
        let it = intents.get(r.i);
        r.trip = (r.trip - dt).max(0.0);
        if r.trip <= 0.0 {
            for (pressed, foot) in [(it.action, 1u8), (it.alt, 2u8)] {
                if !pressed {
                    continue;
                }
                if r.last == foot {
                    r.v *= 0.6;
                    sfx.write(Sfx::Slip);
                } else {
                    r.v = (r.v + STEP_V).min(V_MAX);
                }
                r.last = foot;
            }
            if it.mv.y < 0.3 {
                r.up_armed = true;
            }
            if it.mv.y > 0.6 && r.up_armed && r.h <= 0.0 {
                r.up_armed = false;
                r.vy = JUMP_V;
                sfx.write(Sfx::Jump);
            }
        }
        r.v = (r.v - (0.9 * r.v + 0.6) * dt).max(0.0);
        if r.h > 0.0 || r.vy > 0.0 {
            r.vy -= GRAVITY * dt;
            r.h = (r.h + r.vy * dt).max(0.0);
            if r.h <= 0.0 {
                r.vy = 0.0;
            }
        }
        let before = r.d;
        r.d += r.v * dt;
        if r.next < HURDLES.len() && before < HURDLES[r.next] && r.d >= HURDLES[r.next] {
            if r.h < CLEAR {
                r.v *= 0.25;
                r.trip = TRIP;
                st.knocked[r.i][r.next] = true;
                sfx.write(Sfx::Thud);
            }
            r.next += 1;
        }
        if r.d >= DIST {
            r.finish = Some(clock.elapsed);
            sfx.write(if st.finished == 0 { Sfx::Win } else { Sfx::Coin });
            st.finished += 1;
        }
        tf.translation.x = x_of(r.d).round();
        tf.translation.y = (r.lane_y + r.h).round();
        c.anim = if r.trip > 0.0 { Anim::Fail } else if r.v > 0.5 || r.h > 0.0 { Anim::Run } else { Anim::Idle };
        c.facing_left = false;
    }
    let all_done = list.iter().all(|(r, _, _)| r.finish.is_some());
    if all_done || clock.time_up() {
        st.end.mark(&clock);
    }
    let me = roster.me().and_then(|m| list.iter().find(|x| x.0.i == m));
    hud.0 = match me {
        Some((r, _, _)) => match r.finish {
            Some(t) => format!("Финиш! {:.1} с", t),
            None => format!("{:.0} м · {:.1} м/с", r.d, r.v),
        },
        None => {
            let lead = list.iter().map(|x| x.0.d).fold(0.0, f32::max);
            format!("Лидер: {lead:.0} м")
        }
    };
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, q: Query<&Runner>, mut out: MessageWriter<RoundOver>) {
    if !st.end.due(&clock) {
        return;
    }
    let mut scores = vec![0.0f32; roster.len()];
    for r in &q {
        scores[r.i] = match r.finish {
            Some(t) => 10000.0 - t * 10.0,
            None => r.d,
        };
    }
    let mut r = RoundOver::from_scores(&scores);
    let best: Vec<usize> = roster.ids().filter(|&i| r.places[i] == 0).collect();
    r.note = Some(format!("Первым у ларька: {}", names(&roster, best)));
    out.write(r);
}

/// Сбитый бордюр лежит.
fn hurdles(st: Option<Res<St>>, mut q: Query<(&Hurdle, &mut Transform)>) {
    let Some(st) = st else { return };
    for (h, mut tf) in &mut q {
        let down = st.knocked.get(h.i).is_some_and(|k| k[h.k]);
        tf.rotation = if down { Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2) } else { Quat::IDENTITY };
    }
}

/// Боты жмут по очереди с частотой по умению, иногда сбиваются, прыгают перед бордюром.
fn bots(time: Res<Time>, roster: Res<Roster>, skill: Res<BotSkill>, mut brains: ResMut<Brains>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>, q: Query<&Runner>) {
    let dt = time.delta_secs();
    let air = 2.0 * JUMP_V / GRAVITY;
    let mut rs: Vec<&Runner> = q.iter().collect();
    rs.sort_by_key(|r| r.i);
    for r in rs {
        let i = r.i;
        if !roster.players[i].is_bot {
            continue;
        }
        let mut it = Intent::default();
        if r.finish.is_none() {
            let sk = skill.get(i);
            let b = &mut brains.0[i];
            b.t -= dt;
            if b.t <= 0.0 && r.trip <= 0.0 {
                let hz = 5.0 + 4.0 * sk;
                b.t = rng.range(0.85, 1.15) / hz;
                b.foot = if rng.chance((1.0 - sk) * 0.06) { b.foot.max(1) } else if b.foot == 1 { 2 } else { 1 };
                if b.foot == 1 {
                    it.action = true;
                } else {
                    it.alt = true;
                }
            }
            if r.next < HURDLES.len() && b.jumped <= r.next {
                let to = (HURDLES[r.next] - r.d) / r.v.max(0.5);
                // ошибка на этот бордюр; иногда прыгает слишком рано
                let err = *b.jump_err.get_or_insert_with(|| if rng.chance(0.02 + (1.0 - sk) * 0.12) { 0.35 } else { rng.range(-1.0, 1.0) * (0.02 + (1.0 - sk) * 0.08) });
                if to <= air * 0.5 + err && r.h <= 0.0 {
                    it.mv = Vec2::Y;
                    b.jumped = r.next + 1;
                    b.jump_err = None;
                }
            }
        }
        intents.set(i, it);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Runner>();
    r.comp::<Hurdle>();
    r.res::<St>();
    r.res::<Brains>();
}
