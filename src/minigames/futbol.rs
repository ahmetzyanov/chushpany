//! «Футбол»: две команды поровну, у кого больше голов к звонку — та и победила.
//! Мяч не ведут, только пинают: Пробел у мяча — удар туда, куда бежишь (с доводом в ворота), подальше — толчок.
//! Летящий мяч отскакивает от чушпанов, медленный прокатывается мимо ног. Shift — бег, с разбега Ctrl — подкат,
//! те же, что в «Стрелке» (`moves`): бьёт по мячу и валит всех на пути. Картинка — `view`.
use bevy::prelude::*;

use super::kit::*;
use super::moves::{Act, Beat, Ground, Moves, RAISE, SPEED, SPRINT};
use super::vyshibaly::aim;
use super::yard::Bits;
use super::zelenka::HALF_BODY;
use super::{on_screen, playing, Game};
use crate::audio::Sfx;
use crate::common::*;
use crate::palette;

#[path = "futbol_view.rs"]
pub(crate) mod view;

const G: Game = Game::Futbol;
/// Половина хоккейной коробки, просторной и для десятерых; лицевые борта — по линиям ворот.
const HALF: Vec2 = Vec2::new(204.0, 90.0);
/// Полуширина створа: ворота посередине борта.
const GOAL_H: f32 = 27.0;
const KICK_V: f32 = 225.0;
/// Мяч докатится примерно на `KICK_V / FRICTION`: с центра до ворот одним ударом не достать.
const FRICTION: f32 = 1.4;
/// Дотягивается до мяча ногой.
const KICK_R: f32 = 13.0;
/// Быстрый мяч отскакивает от тела, медленный тело не двигает: иначе его можно вести.
const BLOCK_R: f32 = 7.0;
const BLOCK_V: f32 = 50.0;
/// Подкатом достаёт мяч под собой, но не за спиной.
const BODY_BACK: f32 = 5.0;
/// Ударивший не мешает своему же мячу.
const KICK_CD: f32 = 0.35;
/// Подкат: до кого достаёт, как сильно толкает и сколько сбитый лежит — вдвое меньше, чем от толчка.
const TACKLE_R: f32 = 12.0;
const TACKLE_V: f32 = 100.0;
const TACKLE_STUN: f32 = STUN * 0.5;
/// Радуемся голу, потом заново с центра.
const CHEER: f32 = 1.2;
/// Цвет команды: круг под ногами, ворота, забитые мячи.
const TEAM: [Color; 2] = [palette::PLAYER_COLORS[8], palette::RED];

#[derive(Component, Clone)]
struct BallC {
    /// Кто пнул последним — ему и гол.
    last: Option<usize>,
    /// Сколько ещё мяч пролетает сквозь пнувшего.
    lock: f32,
    vel: Vec2,
}

#[derive(Resource, Clone)]
struct St {
    team: Vec<u8>,
    score: [u32; 2],
    goals: Vec<u32>,
    kicks: Vec<u32>,
    cheer: f32,
    /// Мяч и куда смотрит каждый: для камеры и фигур.
    ball: Vec2,
    face: Vec<Vec2>,
    on: Ground,
    moves: Vec<Moves>,
    /// Кого уже сбил этим подкатом, битами.
    felled: Vec<u16>,
    end: End,
}

/// Когда бот снова подумает об ударе или подкате.
#[derive(Resource, Clone)]
struct Brains(Vec<f32>);

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), (setup, view::setup).chain())
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)));
    view::plugin(app);
}

/// Команда 0 слева, её ворота тоже.
fn side(t: u8) -> f32 {
    if t == 0 { -1.0 } else { 1.0 }
}

/// Место игрока на розыгрыше: своя половина, по высоте поровну.
fn spot(team: &[u8], i: usize) -> Vec2 {
    let k = (0..i).filter(|&j| team[j] == team[i]).count();
    let m = team.iter().filter(|&&t| t == team[i]).count();
    Vec2::new(side(team[i]) * (68.0 + (k % 2) as f32 * 60.0), HALF.y * ((k as f32 * 2.0 + 1.0) / m as f32 - 1.0)).round()
}

/// Мяч в створе? Команда, которой засчитать.
fn scored(p: Vec2) -> Option<u8> {
    (p.x.abs() > HALF.x && p.y.abs() < GOAL_H).then_some((p.x < 0.0) as u8)
}

/// Мяч в центр, катится к пропустившим.
fn kickoff(rng: &mut GameRng, to: u8) -> BallC {
    BallC { last: None, lock: 0.0, vel: Vec2::new(side(to) * 20.0, rng.range(-25.0, 25.0)) }
}

impl St {
    fn new(team: Vec<u8>) -> Self {
        let n = team.len();
        let face = (0..n).map(|i| fresh(&team, i).face).collect();
        // стен нет: подкат упирается только в борта
        let on = Ground::new(vec![], |_| 0.0, vec![], HALF + HALF_BODY);
        St { team, score: [0; 2], goals: vec![0; n], kicks: vec![0; n], cheer: 0.0, ball: Vec2::ZERO, face, on, moves: vec![afoot(); n], felled: vec![0; n], end: End::default() }
    }

    /// Игра встала: никто не бежит и не катится.
    fn settle(&mut self, list: &mut Bodies) {
        self.moves.fill(afoot());
        for (_, tf, _) in list {
            tf.scale = Vec3::ONE;
        }
    }
}

/// Стоит на ногах.
fn afoot() -> Moves {
    Moves { ground: true, ..default() }
}

fn setup(mut commands: Commands, roster: Res<Roster>, mut rng: ResMut<GameRng>) {
    let n = roster.len();
    let team = split_teams(n, &mut rng);
    let to = rng.chance(0.5) as u8;
    commands.spawn((kickoff(&mut rng, to), Transform::default(), DespawnOnExit(G)));
    commands.insert_resource(St::new(team));
    commands.insert_resource(Brains(vec![0.0; n]));
}

/// Вышел на поле: лицом к мячу, он в центре.
fn fresh(team: &[u8], i: usize) -> Body {
    Body { face: -spot(team, i).normalize(), ..Body::new(i) }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    (mut effects, intents): (ResMut<Effects>, Res<Intents>),
    mut st: ResMut<St>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut bits: Option<ResMut<Bits>>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter), Without<BallC>>,
    ball: Single<(&mut BallC, &mut Transform), Without<Body>>,
) {
    if st.end.over() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let mut list = sorted(&mut q);
    let n = list.len();
    let (mut ball, mut btf) = ball.into_inner();
    let mut p = pos(&btf);

    if clock.time_up() {
        st.end.mark(&clock);
        st.settle(&mut list);
        let lead = st.score[0].cmp(&st.score[1]);
        for (b, _, c) in list.iter_mut() {
            let won = if st.team[b.i] == 0 { lead.is_gt() } else { lead.is_lt() };
            c.anim = if won { Anim::Win } else { Anim::Idle };
        }
        sfx.write(Sfx::Win);
        return;
    }
    if st.cheer > 0.0 {
        st.cheer -= dt;
        p += ball.vel * dt;
        p.x = p.x.clamp(-HALF.x - 10.0, HALF.x + 10.0);
        ball.vel *= (-4.0 * dt).exp_x();
        if st.cheer <= 0.0 {
            // начинают пропустившие: мяч сейчас в их воротах
            *ball = kickoff(&mut rng, (p.x > 0.0) as u8);
            p = Vec2::ZERO;
            for (b, tf, c) in list.iter_mut() {
                let at = spot(&st.team, b.i);
                (tf.translation.x, tf.translation.y) = (at.x, at.y);
                *b.as_mut() = fresh(&st.team, b.i);
                if let Some(h) = effects.of_mut(b.i) {
                    h.clear(Effect::Stun);
                }
                st.face[b.i] = b.face;
                c.anim = Anim::Idle;
            }
        }
        st.ball = p;
        btf.translation = p.extend(0.0);
        return;
    }

    // куда кого несёт: шагом, бегом или в подкате
    let mut feet = intents.clone();
    for (b, tf, _) in list.iter_mut() {
        let St { moves, on, felled, .. } = &mut *st;
        let (m, it, from) = (&mut moves[b.i], intents.get(b.i), pos(tf));
        if effects.has(b.i, Effect::Stun) {
            *m = Moves { duck: it.duck, ..afoot() };
        } else {
            let runs = it.alt_held && it.mv.length() > 0.3 && m.act == Act::Walk;
            m.run = (m.run + if runs { dt } else { -dt }).clamp(0.0, RAISE);
            // без разбега Ctrl ничего не делает: приседать на поле незачем
            let slide = it.duck && !m.duck && m.fast() && m.rest <= 0.0;
            let (to, beat) = m.step(on, from, Vec2::ZERO, b.face, &Intent { mv: it.mv, duck: slide, ..default() }, SPEED, dt);
            // нажал чуть раньше разбега — покатится, как разгонится; одно нажатие — один подкат
            m.duck = it.duck && (m.duck || beat == Some(Beat::Slide));
            let mv = if m.act == Act::Walk { it.mv * (1.0 + (SPRINT - 1.0) * m.run / RAISE) } else { (to - from) / (SPEED * dt.max(0.001)) };
            feet.set(b.i, Intent { mv, ..it });
            if beat == Some(Beat::Slide) {
                felled[b.i] = 0;
                sfx.write(Sfx::Whoosh);
            }
            if m.act == Act::Slide && let Some(d) = &mut bits {
                d.dust(from, 1);
            }
        }
        tf.scale.z = 1.0 + m.sink * 0.01;
    }
    // Пробел у мяча — удар, иначе толчок. Жмут двое — бьёт ближний, второй толкается. Подкат бьёт сам, если мяч не за спиной
    let slides = |st: &St, j: usize| (st.moves[j].act == Act::Slide).then_some(st.moves[j].dir);
    let kicker = (0..n)
        .filter(|&j| !effects.has(j, Effect::Stun))
        .filter(|&j| match slides(&st, j) {
            Some(dir) => !(ball.lock > 0.0 && ball.last == Some(j)) && (p - pos(&list[j].1)).dot(dir) > -BODY_BACK,
            None => intents.get(j).action && list[j].0.push_cd <= 0.0,
        })
        .map(|j| (j, pos(&list[j].1).distance(p)))
        .filter(|x| x.1 < KICK_R)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|x| x.0);
    let mut push_in = intents.clone();
    if let Some(h) = kicker {
        let (it, slide) = (intents.get(h), slides(&st, h));
        let dir = slide.or(it.facing()).unwrap_or(if it.mv.length() > 0.2 { it.mv.normalize() } else { list[h].0.face });
        let mouth = [-1.0, -0.5, 0.0, 0.5, 1.0].map(|k| Vec2::new(-side(st.team[h]) * HALF.x, k * (GOAL_H - 5.0)));
        ball.vel = aim(dir, p, &mouth) * KICK_V;
        ball.last = Some(h);
        ball.lock = KICK_CD;
        st.kicks[h] += 1;
        if slide.is_none() {
            push_in.0[h].action = false;
            list[h].0.push_cd = KICK_CD;
            list[h].2.shove(dir);
        }
        sfx.write(Sfx::Thud);
        if let Some(b) = &mut bits {
            b.dust(p, 5);
        }
    }
    let pushed = pushes(&mut list, &mut effects, &push_in, &st.team);
    let felled = tackles(&mut list, &mut effects, &mut st, &intents);
    for &(_, v) in pushed.iter().chain(&felled) {
        if let Some(b) = &mut bits {
            b.stars(pos(&list[v].1));
        }
        sfx.write(Sfx::Hit);
    }
    walk(&mut list, &effects, &feet, dt, SPEED, -HALF, HALF, |_, _| 1.0);
    for (b, tf, _) in list.iter_mut() {
        // в сетку не влезть
        tf.translation.x = tf.translation.x.clamp(5.0 - HALF.x, HALF.x - 5.0);
        st.face[b.i] = b.face;
    }
    ball.lock = (ball.lock - dt).max(0.0);

    p += ball.vel * dt;
    ball.vel *= (-FRICTION * dt).exp_x();
    if ball.vel.length() > BLOCK_V {
        // только навстречу: отскочивший мяч второй раз о того же не бьётся
        let wall = (0..n)
            .filter(|&j| !(ball.lock > 0.0 && ball.last == Some(j)))
            .map(|j| p - pos(&list[j].1))
            .filter(|d| d.length() < BLOCK_R && d.dot(ball.vel) < 0.0)
            .min_by(|a, b| a.length().total_cmp(&b.length()));
        if let Some(d) = wall {
            ball.vel = d.normalize_or(-ball.vel.normalize_or_zero()) * ball.vel.length() * 0.45;
            sfx.write(Sfx::Hit);
        }
    }

    if let Some(t) = scored(p) {
        st.score[t as usize] += 1;
        // автогол никому не в зачёт, команде — да
        if let Some(i) = ball.last.filter(|&i| st.team[i] == t) {
            st.goals[i] += 1;
        }
        ball.vel = Vec2::new(side(1 - t) * 40.0, 0.0);
        st.cheer = CHEER;
        st.settle(&mut list);
        for (b, _, c) in list.iter_mut() {
            c.anim = if st.team[b.i] == t { Anim::Win } else { Anim::Idle };
        }
        if let Some(b) = &mut bits {
            view::cheer(b, t);
        }
        sfx.write(Sfx::Win);
    } else {
        // мимо створа — борт
        if p.x.abs() > HALF.x {
            ball.vel.x = -p.x.signum() * ball.vel.x.abs() * 0.6;
        }
        if p.y.abs() > HALF.y {
            ball.vel.y = -p.y.signum() * ball.vel.y.abs() * 0.6;
        }
        p = p.clamp(-HALF, HALF);
    }
    st.ball = p;
    btf.translation = p.extend(0.0);
}

/// Подкаты валят всех на пути, каждого по разу; свой лежит ещё вдвое меньше. Возвращает пары (кто, кого).
fn tackles(list: &mut Bodies, effects: &mut Effects, st: &mut St, intents: &Intents) -> Vec<(usize, usize)> {
    let mut hits = vec![];
    for a in 0..list.len() {
        let (m, at, lag) = (&st.moves[a], pos(&list[a].1), intents.get(a).lag);
        if m.act != Act::Slide || effects.has(a, Effect::Stun) {
            continue;
        }
        let dir = m.dir;
        for v in (0..list.len()).filter(|&v| v != a) {
            let d = seen(list, v, lag) - at;
            if d.length() > TACKLE_R || st.felled[a] >> v & 1 == 1 {
                continue;
            }
            st.felled[a] |= 1 << v;
            if effects.guard(v) {
                continue;
            }
            let b = &mut list[v].0;
            b.knock = (dir * 0.6 + d.normalize_or(dir) * 0.4).normalize_or(dir) * TACKLE_V;
            effects.add(v, Effect::Stun, if st.team[a] == st.team[v] { TACKLE_STUN * 0.5 } else { TACKLE_STUN });
            hits.push((a, v));
        }
    }
    hits
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>) {
    if !st.end.due(&clock) {
        return;
    }
    let [a, b] = st.score;
    let winner = if a > b { Some(0) } else if b > a { Some(1) } else { None };
    // победители выше, внутри команды — по голам и ударам: беда самому ленивому из проигравших
    let scores: Vec<f32> = (0..st.team.len()).map(|i| if Some(st.team[i]) == winner { 100000.0 } else { 0.0 } + st.goals[i] as f32 * 100.0 + st.kicks[i] as f32).collect();
    let mut r = RoundOver::from_scores(&scores);
    r.note = Some(match winner {
        Some(w) => format!("{a} : {b} — {}", names(&roster, (0..st.team.len()).filter(|&i| st.team[i] == w))),
        None => format!("{a} : {b} — ничья"),
    });
    out.write(r);
}

/// Боты: ближний к мячу бежит к нему, самый задний стережёт ворота, остальные открываются впереди.
/// Любой, у кого мяч под ногой, бьёт в сторону чужих ворот.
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
    ball: Single<(&BallC, &Transform)>,
) {
    let dt = time.delta_secs();
    let mut at: Vec<(usize, Vec2)> = q.iter().map(|(b, tf)| (b.i, pos(tf))).collect();
    at.sort_by_key(|x| x.0);
    let (bc, bp) = (ball.0, pos(ball.1));
    for &(i, p) in &at {
        if !roster.players[i].is_bot {
            continue;
        }
        if st.end.over() || st.cheer > 0.0 {
            intents.set(i, Intent::default());
            continue;
        }
        let (sk, t) = (skill.get(i), st.team[i]);
        let s = side(t);
        let goal = Vec2::new(-s * HALF.x, 0.0);
        let think = &mut brains.0[i];
        *think -= dt;
        let mut it = Intent::default();
        let d = p.distance(bp);
        if *think <= 0.0 && d < KICK_R - 2.0 {
            *think = rng.range(0.3, 0.5) + (1.0 - sk) * 0.5;
            let corner = goal + Vec2::Y * rng.range(-1.0, 1.0) * GOAL_H;
            it.mv = Vec2::from_angle((corner - bp).to_angle() + rng.range(-1.0, 1.0) * (1.0 - sk) * 0.7);
            it.action = true;
            intents.set(i, it);
            continue;
        }
        let mates = || at.iter().filter(|x| x.0 != i && st.team[x.0] == t);
        let chaser = mates().all(|x| (x.1.distance(bp), x.0) > (d, i));
        let keeper = mates().count() > 0 && mates().all(|x| (x.1.x * s, x.0) < (p.x * s, i));
        if chaser {
            it.mv = bot_steer(&mut rng, p, bp + bc.vel * 0.25, sk);
            it.alt_held = d > 20.0;
            // подкат, если соперник к мячу ближе; к своим воротам — нет: мяч полетит туда же
            let late = at.iter().any(|x| st.team[x.0] != t && x.1.distance(bp) < d);
            if *think <= 0.0 && late && (18.0..50.0).contains(&d) && (bp.x - p.x) * s < 0.0 {
                *think = rng.range(0.3, 0.6) + (1.0 - sk) * 0.8;
                it.duck = rng.chance(0.3 + 0.4 * sk);
            }
        } else {
            let home = Vec2::new(s * HALF.x, 0.0);
            let to = if keeper {
                home + (bp - home).clamp_length_max(GOAL_H + 4.0)
            } else {
                // открыться: впереди мяча, свои по разным полосам
                let (lane, end) = (HALF.y * (((i * 3 % 5) as f32 * 2.0 + 1.0) / 5.0 - 1.0), HALF.x - 29.0);
                Vec2::new((bp.x - s * 68.0).clamp(-end, end), lane)
            };
            // у места не топчемся
            it.mv = if p.distance(to) > 5.0 { bot_steer(&mut rng, p, to, sk) * 0.85 } else { Vec2::ZERO };
            it.alt_held = p.distance(to) > 45.0;
        }
        intents.set(i, it);
    }
}

#[cfg(test)]
#[test]
fn goal_counts_for_attackers() {
    let line = HALF.x + 1.0;
    assert_eq!(scored(Vec2::new(line, 0.0)), Some(0), "в правые ворота забивает левая команда");
    assert_eq!(scored(Vec2::new(-line, 0.0)), Some(1));
    assert_eq!(scored(Vec2::new(line, GOAL_H + 1.0)), None, "мимо створа");
    assert_eq!(scored(Vec2::ZERO), None);
    assert!(KICK_V / FRICTION < HALF.x, "с центра до ворот одним ударом не достать");
    for n in 2..=10 {
        let team: Vec<u8> = (0..n).map(|i| (i % 2) as u8).collect();
        let at: Vec<Vec2> = (0..n).map(|i| spot(&team, i)).collect();
        for i in 0..n {
            assert!(at[i].x * side(team[i]) > 0.0 && at[i].abs().cmplt(HALF).all(), "{n}: на розыгрыше все на своей половине");
            assert!((0..i).all(|j| at[i].distance(at[j]) > 30.0), "{n}: на розыгрыше никто никому не мешает");
            assert!(fresh(&team, i).face.dot(-at[i].normalize()) > 0.999, "{n}: на розыгрыше все лицом к мячу");
        }
    }
}

#[cfg(test)]
#[test]
fn slide_kicks_the_ball_and_fells_for_half_as_long() {
    use bevy::ecs::system::RunSystemOnce;
    let mut w = World::new();
    w.init_resource::<Time>();
    w.init_resource::<Messages<Sfx>>();
    w.insert_resource(GameRng::default());
    w.insert_resource(Effects::new(3));
    w.insert_resource(RoundClock { limit: 35.0, ..default() });
    w.insert_resource(St::new(vec![0, 1, 0]));
    // бегун, соперник за мячом и тот, кто идёт рядом шагом
    for (i, at) in [(0, Vec2::ZERO), (1, Vec2::X * 78.0), (2, Vec2::Y * 50.0)] {
        w.spawn((fresh(&[0, 1, 0], i), Transform::from_translation(at.extend(0.0)), Critter::test(i)));
    }
    let ball = w.spawn((BallC { last: None, lock: 0.0, vel: Vec2::ZERO }, Transform::from_xyz(60.0, 0.0, 0.0))).id();
    let go = Intent { mv: Vec2::X, ..default() };
    let step = |w: &mut World, duck: bool| {
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
        let mut intents = Intents(vec![Intent { alt_held: true, duck, ..go }, default(), go]);
        w.resource_mut::<Effects>().step(&mut intents, 0.0, 1.0 / 60.0);
        w.insert_resource(intents);
        w.run_system_once(logic).unwrap();
        let mut at: Vec<(usize, f32, f32)> = w.query::<(&Body, &Transform)>().iter(w).map(|(b, t)| (b.i, t.translation.x, w.resource::<Effects>().of(b.i).secs(Effect::Stun))).collect();
        at.sort_by_key(|x| x.0);
        at
    };
    for _ in 0..24 {
        step(&mut w, false);
    }
    let at = step(&mut w, false);
    assert!(at[0].1 > at[2].1 * 1.2, "бег быстрее шага: {at:?}");
    assert_eq!(w.get::<BallC>(ball).unwrap().last, None, "бегом мяч не бьют");
    let mut stun = 0f32;
    for _ in 0..40 {
        stun = stun.max(step(&mut w, true)[1].2);
    }
    let b = w.get::<BallC>(ball).unwrap();
    assert_eq!(b.last, Some(0), "подкат бьёт по мячу");
    assert!((TACKLE_STUN - 0.03..=TACKLE_STUN).contains(&stun), "сбитый лежит вдвое меньше, чем от толчка: {stun}");
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<BallC>();
    r.res::<St>();
    r.res::<Brains>();
    view::sim_types(r);
}
