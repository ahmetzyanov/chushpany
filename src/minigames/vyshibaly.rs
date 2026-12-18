//! «Вышибалы»: вышибалы командами (как доджбол). Каждая команда на своей половине двора,
//! мяч подбирается сам, бросок — по направлению (с лёгким доводом на врага). Попал — враг выбыл,
//! поймал летящий мяч — выбыл бросивший.
use bevy::prelude::*;

use super::kit::*;
use super::{on_screen, playing, Game};
use crate::art::{self, Art};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

const G: Game = Game::Vyshibaly;
const SPEED: f32 = 64.0;
const MIN: Vec2 = Vec2::new(-150.0, -84.0);
const MAX: Vec2 = Vec2::new(150.0, -20.0);
/// Своя половина: не ближе к линии, чем это.
const LINE_GAP: f32 = 8.0;
const THROW_V: f32 = 175.0;
/// Довод броска на врага: в пределах такого угла.
const AIM_CONE: f32 = 0.4;
const HIT_R: f32 = 8.0;
const PICK_R: f32 = 9.0;
const CATCH_WINDOW: f32 = 0.3;
const CATCH_CD: f32 = 0.9;
const FLY_T: f32 = 1.3;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ball {
    Free,
    Held(usize),
    Fly { by: usize, t: f32 },
}

#[derive(Component, Clone)]
struct BallC {
    st: Ball,
    vel: Vec2,
    /// Сколько мяч лежит у линии (выкатим на случайную сторону).
    stuck: f32,
}

#[derive(Component, Clone)]
struct BallSprite;

#[derive(Resource, Clone)]
struct St {
    team: Vec<u8>,
    out_at: Vec<Option<f32>>,
    hits: Vec<u32>,
    catches: Vec<u32>,
    /// Окно ловли и перезарядка.
    catch: Vec<(f32, f32)>,
    /// Сколько держит мяч.
    hold: Vec<f32>,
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
    catch_try: bool,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, ball_look.in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut rng: ResMut<GameRng>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::spawn_yard_backdrop(&mut commands, scope.clone());
    // линия посередине мелом
    for y in (-84..-18).step_by(4) {
        commands.spawn((Sprite::from_color(palette::CREAM, Vec2::new(1.0, 2.0)), Transform::from_xyz(0.0, y as f32, 2.0), scope.clone()));
    }
    let team = split_teams(n, &mut rng);
    for i in 0..n {
        let k = (0..i).filter(|&j| team[j] == team[i]).count();
        let m = (0..n).filter(|&j| team[j] == team[i]).count();
        let y = -80.0 + 56.0 * (k as f32 + 0.5) / m as f32;
        let x = side(team[i]) * (70.0 + (k % 2) as f32 * 30.0);
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, y).round());
        let mut b = Body::new(i);
        b.face = Vec2::X * -side(team[i]);
        let left = team[i] == 1;
        commands.entity(e).insert((b, scope.clone()));
        commands.entity(e).entry::<Critter>().and_modify(move |mut c| c.facing_left = left);
    }
    let ball = art::make(&mut images, &[".kkk.", "krrwk", "krrrk", "krrrk", ".kkk."], &[('k', art::K), ('r', [0xd8, 0x40, 0x40]), ('w', [0xff, 0xf1, 0xc4])]);
    let balls: &[Vec2] = if n <= 3 { &[Vec2::new(-30.0, -52.0)] } else { &[Vec2::new(-30.0, -52.0), Vec2::new(30.0, -52.0)] };
    for &p in balls {
        commands
            .spawn((BallC { st: Ball::Free, vel: Vec2::ZERO, stuck: 0.0 }, Transform::from_translation(p.extend(9.0)), Visibility::default(), scope.clone()))
            .with_children(|c| {
                c.spawn((Sprite { image: art.shadow.clone(), color: Color::srgba(1.0, 1.0, 1.0, 0.3), custom_size: Some(Vec2::new(6.0, 2.0)), ..default() }, Transform::from_xyz(0.0, -1.0, -0.1)));
                c.spawn((BallSprite, Sprite { image: ball.clone(), ..default() }, Transform::from_xyz(0.0, 3.0, 0.1)));
            });
    }
    commands.insert_resource(St { team, out_at: vec![None; n], hits: vec![0; n], catches: vec![0; n], catch: vec![(0.0, 0.0); n], hold: vec![0.0; n], winner: None, end: End::default() });
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = String::new();
}

/// Бросок: по направлению, но если враг рядом с ним по углу — прямо в врага.
fn aim(dir: Vec2, from: Vec2, enemies: &[Vec2]) -> Vec2 {
    enemies
        .iter()
        .map(|&e| (e - from).normalize_or(dir))
        .filter(|d| d.angle_to(dir).abs() < AIM_CONE)
        .min_by(|a, b| a.angle_to(dir).abs().total_cmp(&b.angle_to(dir).abs()))
        .unwrap_or(dir)
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    roster: Res<Roster>,
    mut st: ResMut<St>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter), Without<BallC>>,
    mut balls: Query<(&mut BallC, &mut Transform), Without<Body>>,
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
    walk(&mut list, &intents, dt, SPEED, MIN, MAX, |i, _| if slow[i] { 0.85 } else { 1.0 });
    for (b, tf, _) in list.iter_mut() {
        if b.out {
            continue;
        }
        let s = side(st.team[b.i]);
        tf.translation.x = if s < 0.0 { tf.translation.x.min(-LINE_GAP) } else { tf.translation.x.max(LINE_GAP) };
        let (w, cd) = st.catch[b.i];
        st.catch[b.i] = ((w - dt).max(0.0), (cd - dt).max(0.0));
        let it = intents.get(b.i);
        if it.alt && cd <= 0.0 && !holding[b.i] {
            st.catch[b.i] = (CATCH_WINDOW, CATCH_CD);
        }
        st.hold[b.i] = if holding[b.i] { st.hold[b.i] + dt } else { 0.0 };
    }
    let body_at = |list: &Bodies, i: usize| pos(&list[i].1) + Vec2::new(0.0, 6.0);
    for (ball, btf) in bl.iter_mut() {
        let mut p = pos(btf);
        match ball.st {
            Ball::Held(h) => {
                if list[h].0.out {
                    ball.st = Ball::Free;
                    ball.vel = Vec2::ZERO;
                    continue;
                }
                let it = intents.get(h);
                let hp = pos(&list[h].1);
                if it.action && st.hold[h] > 0.2 {
                    let t = st.team[h];
                    let base = if it.mv.length() > 0.3 { it.mv.normalize() } else { Vec2::X * -side(t) };
                    let enemies: Vec<Vec2> = (0..n).filter(|&j| st.team[j] != t && !list[j].0.out).map(|j| pos(&list[j].1)).collect();
                    let dir = aim(base, hp, &enemies);
                    ball.st = Ball::Fly { by: h, t: 0.0 };
                    ball.vel = dir * THROW_V;
                    p = hp + dir * 6.0;
                    sfx.write(Sfx::Whoosh);
                } else {
                    p = hp + Vec2::new(if list[h].2.facing_left { -5.0 } else { 5.0 }, 0.0);
                }
            }
            Ball::Fly { by, t } => {
                p += ball.vel * dt;
                let bt = st.team[by];
                let target = (0..n).filter(|&j| st.team[j] != bt && !list[j].0.out).map(|j| (j, body_at(&list, j).distance(p))).filter(|x| x.1 < HIT_R).min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((j, _)) = target {
                    if st.catch[j].0 > 0.0 && !holding[j] {
                        // поймал: выбыл бросивший
                        st.catches[j] += 1;
                        holding[j] = true;
                        ball.st = Ball::Held(j);
                        ball.vel = Vec2::ZERO;
                        sfx.write(Sfx::Coin);
                        if !list[by].0.out {
                            knock_out(&mut st, &mut list, by, &clock);
                        }
                    } else {
                        st.hits[by] += 1;
                        knock_out(&mut st, &mut list, j, &clock);
                        ball.st = Ball::Free;
                        ball.vel = Vec2::new(-ball.vel.x * 0.2, rng.range(-40.0, 40.0));
                        burst(&mut commands, &mut rng, p, palette::CREAM, 8, 50.0, 25.0);
                        sfx.write(Sfx::Hit);
                    }
                } else if t + dt > FLY_T || p.x < MIN.x || p.x > MAX.x || p.y < MIN.y || p.y > MAX.y {
                    ball.st = Ball::Free;
                    ball.vel *= 0.35;
                } else {
                    ball.st = Ball::Fly { by, t: t + dt };
                }
            }
            Ball::Free => {
                p += ball.vel * dt;
                ball.vel *= (-3.0 * dt).exp();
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
        btf.translation.z = 9.0 + (100.0 - p.y) * 0.01 + 0.5;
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
            win + alive + (st.hits[i] + st.catches[i]) as f32 * 30.0
        })
        .collect();
    let mut r = RoundOver::from_scores(&scores);
    r.note = Some(match st.winner {
        Some(w) => format!("Устояли: {}", names(&roster, (0..st.team.len()).filter(|&i| st.team[i] == w))),
        None => "Поровну — ничья".into(),
    });
    out.write(r);
}

/// Мяч в полёте подпрыгивает над тенью.
fn ball_look(balls: Query<(&BallC, &Children)>, mut q: Query<&mut Transform, With<BallSprite>>) {
    for (b, children) in &balls {
        let h = match b.st {
            Ball::Fly { t, .. } => 5.0 + (t / FLY_T * std::f32::consts::PI).sin() * 6.0,
            Ball::Held(_) => 8.0,
            Ball::Free => 2.0,
        };
        for c in children.iter() {
            if let Ok(mut tf) = q.get_mut(c) {
                tf.translation.y = h.round();
            }
        }
    }
}

/// Боты: с мячом подходят к линии и бросают в ближнего с ошибкой; без мяча — за свободным,
/// от летящего уворачиваются вбок или ловят (умелые чаще).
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
            let rel = p + Vec2::new(0.0, 6.0) - bp;
            let along = rel.dot(bv.normalize_or_zero());
            let miss = (rel - bv.normalize_or_zero() * along).length();
            (along > 0.0 && along < 70.0 && miss < 14.0).then_some((along, bv))
        }).min_by(|a, c| a.0.total_cmp(&c.0));
        b.think -= dt;
        if let Some((dist, bv)) = threat {
            if b.think <= 0.0 {
                b.think = 0.05 + (1.0 - sk) * 0.25;
                b.catch_try = rng.chance(0.1 + 0.35 * sk);
                let perp = Vec2::new(-bv.y, bv.x).normalize_or_zero();
                b.mv = if rng.chance(0.5) { perp } else { -perp };
            }
            it.mv = b.mv;
            if b.catch_try && dist < 18.0 {
                it.alt = true;
                it.mv = Vec2::ZERO;
            }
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
    r.comp::<BallSprite>();
    r.res::<St>();
    r.res::<Brains>();
}
