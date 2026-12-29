//! «Стометровка»: бег с барьерами (как «Track & Field»). Две кнопки по очереди — разгон,
//! одна дважды — сбился с шага. Перед бордюром — прыжок вверх, иначе споткнулся.
use bevy::prelude::*;

use super::kit::*;
use super::{on_screen, playing, Game};
use crate::art::{Art, Sheet};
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
/// Шаг даёт скорость, трение `DRAG·v` её съедает: при f шагов/с ровная скорость 2f м/с.
const STEP_V: f32 = 1.6;
const DRAG: f32 = 0.8;
const V_MAX: f32 = 13.0;
/// Прыжок ~0,62 с, вершина ~15 px: перелетает бордюр по-настоящему.
const JUMP_V: f32 = 100.0;
const GRAVITY: f32 = 320.0;
/// Бордюр на экране: размер спрайта, высота верха над ногами (px) и полуширина зоны удара (м).
const CURB: f32 = 11.0;
const CLEAR: f32 = 4.0;
const CURB_HALF: f32 = 2.0;
const TRIP: f32 = 0.6;

#[derive(Component, Clone)]
struct Runner {
    i: usize,
    lane_y: f32,
    d: f32,
    v: f32,
    /// Последняя кнопка: 0 — никакой, 1 — влево, 2 — вправо.
    last: u8,
    h: f32,
    vy: f32,
    hop: Early,
    held: u8,
    trip: f32,
    next: usize,
    finish: Option<f32>,
}

/// Чем шагать дальше: стрелка влево или вправо у своих лап.
#[derive(Component, Clone)]
struct Foot(u8);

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
        .add_systems(Update, (hurdles, pace, feet).in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::backdrop(&mut commands, G.info().key, scope.clone());
    let lane = (72.0 / n as f32).min(14.0);
    // ларёк у финиша
    commands.spawn((art.prop(Sheet::Garden, 7, 42.0), Transform::from_xyz(140.0, 8.0, 1.5), scope.clone()));
    // старт и финиш мелом
    for x in [START_X, FINISH_X] {
        commands.spawn((Sprite::from_color(palette::CREAM, Vec2::new(2.0, lane * n as f32 + 4.0)), Transform::from_xyz(x, -86.0 + lane * n as f32 / 2.0, 1.6), scope.clone()));
    }
    for i in 0..n {
        let y = (-84.0 + lane * (n - 1 - i) as f32).round();
        commands.spawn((Sprite::from_color(palette::INK.with_alpha(0.45), Vec2::new(FINISH_X - START_X + 20.0, 0.8)), Transform::from_xyz((START_X + FINISH_X) / 2.0, y - 2.0, 1.55), scope.clone()));
        for (k, &d) in HURDLES.iter().enumerate() {
            commands.spawn((Hurdle { i, k }, art.prop(Sheet::Garden, 6, CURB), Transform::from_xyz(x_of(d), y + 2.0, 10.0 + (n - i) as f32 * 0.1 - 0.05), scope.clone()));
        }
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(START_X, y));
        commands
            .entity(e)
            .insert((Runner { i, lane_y: y, d: 0.0, v: 0.0, last: 0, h: 0.0, vy: 0.0, hop: default(), held: 0, trip: 0.0, next: 0, finish: None }, scope.clone()))
            .remove::<YSort>();
        if roster.me() == Some(i) {
            for foot in [1, 2] {
                let side = if foot == 1 { -1. } else { 1. };
                commands.entity(e).with_children(|c| {
                    c.spawn((Foot(foot), Transform::from_xyz(side * 13., 5., 1.), Visibility::Hidden)).with_children(|c| {
                        for up in [-1., 1.] {
                            let tf = Transform::from_xyz(0., up * 1.7, 0.).with_rotation(Quat::from_rotation_z(-side * up * 0.75));
                            c.spawn((Sprite::from_color(palette::LAMP, Vec2::new(5.5, 1.8)), tf));
                        }
                    });
                });
            }
        }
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
    effects: Res<Effects>,
    mut st: ResMut<St>,
    mut sfx: MessageWriter<Sfx>,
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
            let foot = if it.mv.x < -0.3 { 1 } else if it.mv.x > 0.3 { 2 } else { 0 };
            if foot != 0 && foot != r.held {
                if r.last == foot {
                    r.v *= 0.6;
                    sfx.write(Sfx::Slip);
                } else {
                    r.v = (r.v + STEP_V).min(V_MAX);
                }
                r.last = foot;
            }
            r.held = foot;
            let r = &mut **r;
            if r.hop.take(it.jump, r.h <= 0.0, dt) {
                r.vy = JUMP_V;
                sfx.write(Sfx::Jump);
            }
        }
        // в полёте скорость не теряется
        if r.h <= 0.0 && r.vy <= 0.0 {
            r.v = (r.v - DRAG * r.v * dt).max(0.0);
        }
        if r.h > 0.0 || r.vy > 0.0 {
            r.vy -= GRAVITY * dt;
            r.h = (r.h + r.vy * dt).max(0.0);
            if r.h <= 0.0 {
                r.vy = 0.0;
            }
        }
        r.d += r.v * dt * effects.of(r.i).pace();
        // честная зона: ноги над бордюром на всём его протяжении, а не в одной точке
        if let Some(&hd) = HURDLES.get(r.next) {
            if r.d >= hd - CURB_HALF && r.h < CLEAR {
                r.v *= 0.25;
                r.trip = TRIP;
                st.knocked[r.i][r.next] = true;
                sfx.write(Sfx::Thud);
                r.next += 1;
            } else if r.d > hd + CURB_HALF {
                r.next += 1;
            }
        }
        if r.d >= DIST {
            r.finish = Some(clock.elapsed);
            sfx.write(if st.finished == 0 { Sfx::Win } else { Sfx::Coin });
            st.finished += 1;
        }
        tf.translation.x = x_of(r.d);
        tf.translation.y = r.lane_y + r.h;
        c.anim = if r.trip > 0.0 { Anim::Fail } else if r.v > 0.5 || r.h > 0.0 { Anim::Run } else { Anim::Idle };
        c.facing_left = false;
    }
    let all_done = list.iter().all(|(r, _, _)| r.finish.is_some());
    if all_done || clock.time_up() {
        st.end.mark(&clock);
    }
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

/// До первого бордюра показывает, какой лапой шагать: левая и правая вспыхивают по очереди.
fn feet(q: Query<&Runner>, mut marks: Query<(&Foot, &ChildOf, &mut Visibility)>) {
    for (foot, up, mut vis) in &mut marks {
        let on = q.get(up.parent()).is_ok_and(|r| r.next == 0 && r.trip <= 0. && r.finish.is_none() && r.last != foot.0 && (r.last != 0 || foot.0 == 2));
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Ноги перебирают в темпе скорости, на разгоне из-под них летит пыль.
fn pace(mut commands: Commands, time: Res<Time>, mut acc: Local<f32>, mut q: Query<(&Runner, &Transform, &mut Critter)>) {
    let dt = time.delta_secs();
    *acc += dt;
    let puff = *acc >= 0.05;
    if puff {
        *acc = 0.0;
    }
    for (r, tf, mut c) in &mut q {
        if c.anim != Anim::Run {
            continue;
        }
        // ponytail: общая анимация крутит кадры бега с постоянной частотой — подкручиваем её время здесь
        c.t += dt * ((r.v / 8.0).clamp(0.35, 1.6) - 1.0);
        if puff && r.h <= 0.0 && r.v > 8.0 {
            let p = tf.translation;
            spawn_particle(&mut commands, Vec2::new(p.x - 6.0, p.y + 1.0), Vec2::new(-r.v * 2.0, 5.0), palette::CURB, 0.3, 0.0, p.z - 0.5, 1.5);
        }
    }
}

/// Боты жмут по очереди с частотой по умению, иногда сбиваются, прыгают перед бордюром.
fn bots(effects: Res<Effects>, time: Res<Time>, roster: Res<Roster>, skill: Res<BotSkill>, mut brains: ResMut<Brains>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>, q: Query<&Runner>) {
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
                it.mv.x = if b.foot == 1 { -1.0 } else { 1.0 };
            }
            if r.next < HURDLES.len() && b.jumped <= r.next {
                let to = (HURDLES[r.next] - r.d) / (r.v * effects.of(i).pace()).max(0.5);
                // ошибка на этот бордюр; иногда прыгает слишком рано
                let err = *b.jump_err.get_or_insert_with(|| if rng.chance(0.02 + (1.0 - sk) * 0.12) { 0.35 } else { rng.range(-1.0, 1.0) * (0.02 + (1.0 - sk) * 0.08) });
                if to <= air * 0.5 + err && r.h <= 0.0 {
                    it.jump = true;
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
    r.comp::<Foot>();
    r.res::<St>();
    r.res::<Brains>();
}

#[test]
fn same_step_covers_more_or_less_ground_with_speed_items() {
    use bevy::ecs::system::RunSystemOnce;
    let mut w = World::new();
    w.init_resource::<Time>();
    w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(0.05));
    w.init_resource::<Messages<Sfx>>();
    w.insert_resource(RoundClock { limit: 35., ..default() });
    w.insert_resource(St { knocked: vec![[false; 4]; 3], finished: 0, end: default() });
    let mut effects = Effects::new(3);
    effects.add(1, Effect::Fast, f32::INFINITY);
    effects.add(2, Effect::Slow, 5.);
    let mut intents = Intents(vec![Intent { mv: Vec2::X * 0.31, ..default() }; 3]);
    let ids = [0, 1, 2].map(|i| {
        effects.of_mut(i).unwrap().control = crate::effects::Control::Stride;
        let runner = Runner { i, lane_y: 0., d: 0., v: 0., last: 0, h: 0., vy: 0., hop: default(), held: 0, trip: 0., next: 0, finish: None };
        w.spawn((runner, Transform::default(), Critter::test(i))).id()
    });
    effects.step(&mut intents, 0., 0.05);
    w.insert_resource(effects);
    w.insert_resource(intents);
    w.run_system_once(logic).unwrap();
    let [normal, fast, slow] = ids.map(|id| w.get::<Runner>(id).unwrap().d);
    assert!(normal > 0.);
    assert!((fast / normal - 1.25).abs() < 1e-5);
    assert!((slow / normal - 0.7).abs() < 1e-5);
}
