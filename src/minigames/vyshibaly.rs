//! «Вышибалы»: вышибалы командами (как доджбол). Каждая команда на своей половине двора,
//! мяч подбирается сам, бросок — по направлению (с лёгким доводом на врага). Попал — враг выбыл.
//! Shift — рывок, Пробел без мяча — толчок.
use bevy::prelude::*;

use super::kit::*;
use super::{playing, Game};
use super::{court, yard::{self, Bits, Yard}};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;

#[path = "vyshibaly_view.rs"]
mod view;

const G: Game = Game::Vyshibaly;
const SPEED: f32 = 64.0;
const MIN: Vec2 = Vec2::new(-150.0, -84.0);
const MAX: Vec2 = Vec2::new(150.0, -20.0);
/// Своя половина: не ближе к линии, чем это.
const LINE_GAP: f32 = 8.0;
const THROW_V: f32 = 183.75;
/// Довод броска на врага: в пределах такого угла.
const AIM_CONE: f32 = 0.4;
const HIT_R: f32 = 8.0;
const PICK_R: f32 = 9.0;
const FLY_T: f32 = 1.3;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ball {
    Free,
    Held(usize),
    Fly { by: usize, t: f32 },
}

#[derive(Component, Clone)]
#[require(Rides)]
struct BallC {
    st: Ball,
    vel: Vec2,
    /// Сколько мяч лежит у линии (выкатим на случайную сторону).
    stuck: f32,
}

#[derive(Resource, Clone)]
struct St {
    team: Vec<u8>,
    face: Vec<Vec2>,
    /// Левая и правая граница действия для боковой камеры.
    span: Vec2,
    out_at: Vec<Option<f32>>,
    hits: Vec<u32>,
    /// Сколько держит мяч.
    hold: Vec<f32>,
    /// Бросок помнит нажатие отдельно от толчка: иначе одно нажатие и толкнёт, и бросит.
    throw: Vec<DashQueue>,
    winner: Option<u8>,
    end: End,
}

impl St {
    fn alive(&self, t: u8) -> usize {
        (0..self.team.len()).filter(|&i| self.team[i] == t && self.out_at[i].is_none()).count()
    }
}

fn side(t: u8) -> f32 {
    if t == 0 { -1.0 } else { 1.0 }
}

#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    home: Vec2,
    home_t: f32,
    aim_t: f32,
    think: f32,
    mv: Vec2,
    dodge: bool,
}

pub fn plugin(app: &mut App) {
    yard::plugin::<St, _>(app, view::paint);
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)));
}

fn setup(turn: Res<crate::flow::MatchState>, mut y: Yard, mut rng: ResMut<GameRng>) {
    let n = y.roster.len();
    court::build(&mut y, G, view::court_lines());
    y.faces(G);
    let team = turn.teams_for(G, n, &mut rng);
    y.commands.insert_resource(Teams(team.clone()));
    let face: Vec<_> = team.iter().map(|&t| Vec2::X * -side(t)).collect();
    for i in 0..n {
        let k = team[..i].iter().filter(|&&t| t == team[i]).count();
        let m = team.iter().filter(|&&t| t == team[i]).count();
        let at = Vec2::new(side(team[i]) * (70. + (k % 2) as f32 * 30.), -80. + 56. * (k as f32 + 0.5) / m as f32);
        let mut body = Body::new(i);
        body.face = face[i];
        y.critter(G, i, at.round(), body, Some(court::TEAM[team[i] as usize]));
    }
    for x in [-30., 30.].into_iter().take(if n <= 3 { 1 } else { 2 }) {
        y.commands.spawn((BallC { st: Ball::Free, vel: Vec2::ZERO, stuck: 0. }, Transform::from_xyz(x, -52., 0.), DespawnOnExit(G)));
    }
    y.commands.insert_resource(St { team, face, span: Vec2::new(-100., 100.), out_at: vec![None; n], hits: vec![0; n], hold: vec![0.; n], throw: vec![default(); n], winner: None, end: End::default() });
    y.commands.insert_resource(Brains(vec![Brain::default(); n]));
}

/// Бросок: по направлению, но если враг рядом с ним по углу — прямо в врага.
pub(super) fn aim(dir: Vec2, from: Vec2, enemies: &[Vec2]) -> Vec2 {
    enemies
        .iter()
        .map(|&e| (e - from).normalize_or(dir))
        .filter(|d| d.angle_to(dir).abs() < AIM_CONE)
        .min_by(|a, b| a.angle_to(dir).abs().total_cmp(&b.angle_to(dir).abs()))
        .unwrap_or(dir)
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut bits: ResMut<Bits>,
    time: Res<Time>,
    clock: Res<RoundClock>,
    (mut effects, intents): (ResMut<Effects>, Res<Intents>),
    roster: Res<Roster>,
    mut st: ResMut<St>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter), Without<BallC>>,
    mut balls: Query<(&mut BallC, &mut Transform, &mut Rides), Without<Body>>,
) {
    let dt = time.delta_secs().min(0.1);
    let mut list = sorted(&mut q);
    if st.end.over() {
        return;
    }
    let n = list.len();
    let mut bl: Vec<_> = balls.iter_mut().collect();
    bl.sort_by_key(|b| (b.1.translation.x.to_bits(), b.1.translation.y.to_bits()));
    let mut holding: Vec<bool> = (0..n).map(|i| bl.iter().any(|b| b.0.st == Ball::Held(i))).collect();
    let slow = holding.clone();
    for (b, _, _) in list.iter_mut() {
        if b.try_dash_alt(&intents) {
            sfx.write(Sfx::Whoosh);
        }
    }
    // Лапа с мячом — бросок, без мяча — толчок
    let mut push_in = intents.clone();
    for (i, it) in push_in.0.iter_mut().enumerate() {
        it.action &= !holding.get(i).copied().unwrap_or(false);
    }
    for (_, v) in pushes_facing(&mut list, &mut effects, &push_in, &st.team) {
        bits.stars(pos(&list[v].1));
        sfx.write(Sfx::Hit);
    }
    walk(&mut list, &effects, &intents, dt, SPEED, MIN, MAX, |i, _| if slow[i] { 0.85 } else { 1.0 });
    for (b, tf, _) in list.iter_mut() {
        if b.out {
            continue;
        }
        st.face[b.i] = b.face;
        let s = side(st.team[b.i]);
        tf.translation.x = if s < 0.0 { tf.translation.x.min(-LINE_GAP) } else { tf.translation.x.max(LINE_GAP) };
        st.hold[b.i] = if holding[b.i] { st.hold[b.i] + dt } else { 0.0 };
    }
    for (ball, btf, on) in bl.iter_mut() {
        let mut p = pos(btf);
        on.0 = None;
        match ball.st {
            Ball::Held(h) => {
                if list[h].0.out {
                    ball.st = Ball::Free;
                    ball.vel = Vec2::ZERO;
                    continue;
                }
                let it = intents.get(h);
                let hp = pos(&list[h].1);
                let ready = 0.2 - st.hold[h];
                if st.throw[h].take(it.action, Vec2::ZERO, ready, false).is_some() {
                    let t = st.team[h];
                    let base = if it.mv.length() > 0.3 { it.mv.normalize() } else { Vec2::X * -side(t) };
                    let enemies: Vec<Vec2> = (0..n).filter(|&j| st.team[j] != t && !list[j].0.out).map(|j| pos(&list[j].1)).collect();
                    let dir = aim(base, hp, &enemies);
                    list[h].2.shove(dir);
                    ball.st = Ball::Fly { by: h, t: 0.0 };
                    ball.vel = dir * THROW_V;
                    p = hp + dir * 6.0;
                    sfx.write(Sfx::Whoosh);
                } else {
                    let off = st.face[h] * 7.;
                    p = hp + off;
                    on.0 = Some((h, off));
                }
            }
            Ball::Fly { by, t } => {
                // На длинном кадре мяч проходит больше диаметра чушпана. Проверяем весь отрезок.
                let from = p;
                let step = ball.vel * dt;
                p += step;
                let bt = st.team[by];
                let target = (0..n).filter(|&j| st.team[j] != bt && !list[j].0.out).filter_map(|j| {
                    let d = pos(&list[j].1) - from;
                    let u = (d.dot(step) / step.length_squared().max(0.0001)).clamp(0., 1.);
                    (d.distance(step * u) < HIT_R).then_some((j, u))
                }).min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((j, u)) = target {
                    p = from + step * u;
                    st.hits[by] += 1;
                    knock_out(&mut st, &mut list, j, &clock);
                    ball.st = Ball::Free;
                    ball.vel = Vec2::new(-ball.vel.x * 0.2, rng.range(-40.0, 40.0));
                    bits.stars(p);
                    sfx.write(Sfx::Hit);
                } else if t + dt > FLY_T || p.x < MIN.x || p.x > MAX.x || p.y < MIN.y || p.y > MAX.y {
                    ball.st = Ball::Free;
                    ball.vel *= 0.35;
                } else {
                    ball.st = Ball::Fly { by, t: t + dt };
                }
            }
            Ball::Free => {
                p += ball.vel * dt;
                ball.vel *= (-3.0 * dt).exp_x();
                if p.x < MIN.x || p.x > MAX.x {
                    ball.vel.x = -ball.vel.x * 0.5;
                }
                if p.y < MIN.y || p.y > MAX.y {
                    ball.vel.y = -ball.vel.y * 0.5;
                }
                p = p.clamp(MIN, MAX);
                // у самой линии никто не достанет: выкатим
                ball.stuck = if p.x.abs() < LINE_GAP && ball.vel.length() < 5.0 { ball.stuck + dt } else { 0.0 };
                if ball.stuck > 1.0 {
                    ball.vel.x = if rng.chance(0.5) { 40.0 } else { -40.0 };
                    ball.stuck = 0.0;
                }
                if ball.vel.length() < 70.0 {
                    let taker = (0..n).filter(|&j| !list[j].0.out && !holding[j]).map(|j| (j, pos(&list[j].1).distance(p))).filter(|x| x.1 < PICK_R).min_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((j, _)) = taker {
                        holding[j] = true;
                        ball.st = Ball::Held(j);
                        ball.vel = Vec2::ZERO;
                        sfx.write(Sfx::Click);
                    }
                }
            }
        }
        btf.translation.x = p.x;
        btf.translation.y = p.y;
    }
    // Границы кадра по тем, кто ещё в игре, и по обоим мячам.
    st.span = Vec2::ZERO;
    for x in list.iter().filter(|b| !b.0.out).map(|b| b.1.translation.x).chain(bl.iter().map(|b| b.1.translation.x)) {
        st.span.x = st.span.x.min(x);
        st.span.y = st.span.y.max(x);
    }
    let (a0, a1) = (st.alive(0), st.alive(1));
    if a0 == 0 || a1 == 0 || clock.time_up() {
        st.winner = if a0 > a1 { Some(0) } else if a1 > a0 { Some(1) } else { None };
        st.end.mark(&clock);
        for (b, _, c) in list.iter_mut() {
            if Some(st.team[b.i]) == st.winner && !b.out {
                c.anim = Anim::Win;
            }
        }
        sfx.write(Sfx::Win);
    }
    hud.0 = match roster.me() {
        Some(m) => {
            let (us, them) = if st.team[m] == 0 { (a0, a1) } else { (a1, a0) };
            format!("Наших {us} · их {them}{}", if st.out_at[m].is_some() { " · ты выбит" } else { "" })
        }
        None => format!("Левые {a0} : {a1} правые"),
    };
}

fn knock_out(st: &mut St, list: &mut Bodies, j: usize, clock: &RoundClock) {
    st.out_at[j] = Some(clock.elapsed);
    let t = st.team[j];
    let k = st.out_at.iter().enumerate().filter(|(i, o)| o.is_some() && st.team[*i] == t).count() as f32;
    let (b, tf, c) = &mut list[j];
    b.out = true;
    b.dash = 0.0;
    c.anim = Anim::Fail;
    // на бордюр своей стороны
    tf.translation.x = side(t) * (152.0 - k * 12.0);
    tf.translation.y = -13.0;
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>) {
    if !st.end.due(&clock) {
        return;
    }
    let scores: Vec<f32> = (0..st.team.len())
        .map(|i| {
            let win = if Some(st.team[i]) == st.winner { 1000.0 } else { 0.0 };
            let alive = st.out_at[i].unwrap_or(200.0);
            win + alive + st.hits[i] as f32 * 30.0
        })
        .collect();
    let mut r = RoundOver::from_scores(&scores);
    r.note = Some(match st.winner {
        Some(w) => format!("Устояли: {}", names(&roster, (0..st.team.len()).filter(|&i| st.team[i] == w))),
        None => "Поровну — ничья".into(),
    });
    out.write(r);
}

/// Боты: с мячом подходят к линии и бросают в ближнего с ошибкой; без мяча — за свободным,
/// от летящего уворачиваются вбок, умелые — рывком.
#[allow(clippy::too_many_arguments)]
fn bots(
    time: Res<Time>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    st: Res<St>,
    mut brains: ResMut<Brains>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    q: Query<(&Body, &Transform)>,
    balls: Query<(&BallC, &Transform)>,
) {
    let dt = time.delta_secs();
    let mut all: Vec<(usize, Vec2, bool)> = q.iter().map(|(b, tf)| (b.i, pos(tf), b.out)).collect();
    all.sort_by_key(|x| x.0);
    let mut bs: Vec<(Ball, Vec2, Vec2)> = balls.iter().map(|(b, tf)| (b.st, pos(tf), b.vel)).collect();
    bs.sort_by(|a, b| a.1.x.total_cmp(&b.1.x).then(a.1.y.total_cmp(&b.1.y)));
    for &(i, p, out) in &all {
        if !roster.players[i].is_bot {
            continue;
        }
        if out || st.end.over() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let t = st.team[i];
        let s = side(t);
        let b = &mut brains.0[i];
        let mut it = Intent::default();
        b.home_t -= dt;
        if b.home_t <= 0.0 {
            b.home_t = rng.range(1.0, 2.5);
            b.home = Vec2::new(s * rng.range(50.0, 140.0), rng.range(MIN.y + 6.0, MAX.y - 6.0));
        }
        let enemies: Vec<Vec2> = all.iter().filter(|x| st.team[x.0] != t && !x.2).map(|x| x.1).collect();
        let held = bs.iter().any(|x| x.0 == Ball::Held(i));
        if held {
            let target = enemies.iter().copied().min_by(|a, c| a.distance(p).total_cmp(&c.distance(p)));
            b.aim_t -= dt;
            if let Some(e) = target {
                let spot = Vec2::new(s * 22.0, e.y.clamp(MIN.y + 4.0, MAX.y - 4.0));
                it.mv = bot_steer(&mut rng, p, spot, sk) * 0.8;
                if b.aim_t <= 0.0 && st.hold[i] > 0.25 {
                    let err = rng.range(-1.0, 1.0) * (0.06 + (1.0 - sk) * 0.5);
                    it.mv = Vec2::from_angle((e - p).to_angle() + err);
                    it.action = true;
                    b.aim_t = rng.range(0.4, 1.0) + (1.0 - sk) * 0.6;
                }
            }
            intents.set(i, it);
            continue;
        }
        if b.aim_t <= 0.0 {
            b.aim_t = rng.range(0.4, 1.0) + (1.0 - sk) * 0.6;
        }
        // летит в меня?
        let threat = bs.iter().filter_map(|&(bst, bp, bv)| {
            let Ball::Fly { by, .. } = bst else { return None };
            if st.team[by] == t {
                return None;
            }
            let rel = p - bp;
            let along = rel.dot(bv.normalize_or_zero());
            let miss = (rel - bv.normalize_or_zero() * along).length();
            (along > 0.0 && along < 70.0 && miss < 14.0).then_some((along, bv))
        }).min_by(|a, c| a.0.total_cmp(&c.0));
        b.think -= dt;
        if let Some((dist, bv)) = threat {
            if b.think <= 0.0 {
                b.think = 0.05 + (1.0 - sk) * 0.25;
                b.dodge = rng.chance(0.1 + 0.35 * sk);
                let perp = Vec2::new(-bv.y, bv.x).normalize_or_zero();
                b.mv = if rng.chance(0.5) { perp } else { -perp };
            }
            it.mv = b.mv;
            it.alt = b.dodge && dist < 30.0;
            intents.set(i, it);
            continue;
        }
        // свободный мяч на моей стороне: идёт ближайший из своих
        let free = bs.iter().filter(|x| x.0 == Ball::Free && x.1.x * s > 0.0).map(|x| x.1).min_by(|a, c| a.distance(p).total_cmp(&c.distance(p)));
        let fetch = free.filter(|&f| !all.iter().any(|x| x.0 != i && !x.2 && st.team[x.0] == t && x.1.distance(f) + 4.0 < p.distance(f)));
        it.mv = match fetch {
            Some(f) => bot_steer(&mut rng, p, f, sk),
            None => bot_steer(&mut rng, p, b.home, sk) * 0.6,
        };
        intents.set(i, it);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<BallC>();
    r.res::<St>();
    r.res::<Brains>();
}

#[test]
fn hit_is_centered_on_the_player_in_both_directions() {
    use bevy::ecs::system::RunSystemOnce;
    for offset in [-9., -6., 6., 9.] {
        let mut w = World::new();
        w.init_resource::<Time>();
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(0.1));
        w.init_resource::<Roster>();
        w.init_resource::<Bits>();
        w.init_resource::<GameRng>();
        w.init_resource::<Messages<Sfx>>();
        w.init_resource::<HudLine>();
        w.insert_resource(RoundClock { limit: 35., ..default() });
        w.insert_resource(Intents(vec![default(); 2]));
        w.insert_resource(Effects::new(2));
        w.insert_resource(St { team: vec![0, 1], face: vec![Vec2::X, -Vec2::X], span: Vec2::ZERO, out_at: vec![None; 2], hits: vec![0; 2], hold: vec![0.; 2], throw: vec![default(); 2], winner: None, end: default() });
        for (i, x) in [-32., 32.].into_iter().enumerate() {
            w.spawn((Body::new(i), Transform::from_xyz(x, -50., 0.), Critter::test(i)));
        }
        w.spawn((BallC { st: Ball::Fly { by: 0, t: 0.3 }, vel: Vec2::X * THROW_V, stuck: 0. }, Transform::from_xyz(23., -50. + offset, 0.)));
        w.run_system_once(logic).unwrap();
        assert_eq!(w.resource::<St>().out_at[1].is_some(), offset.abs() < HIT_R);
    }
}
