//! «Футбол»: две команды поровну, у кого больше голов к звонку — та и победила.
//! Мяч не ведут, только пинают: Пробел у мяча — удар туда, куда бежишь (с доводом в ворота), подальше — толчок.
//! Летящий мяч отскакивает от чушпанов, медленный прокатывается мимо ног. Shift — рывок.
use bevy::prelude::*;

use super::kit::*;
use super::vyshibaly::aim;
use super::{on_screen, playing, Game};
use crate::art::{Art, ArtLoader};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

const G: Game = Game::Futbol;
const SPEED: f32 = 64.0;
const MIN: Vec2 = Vec2::new(-146.0, -80.0);
const MAX: Vec2 = Vec2::new(146.0, 4.0);
/// Середина линии ворот и полуширина створа.
const GOAL_X: f32 = 132.0;
const GOAL_Y: f32 = -32.0;
const GOAL_H: f32 = 18.0;
/// Наклон линии ворот: дальний край поля уже ближнего. Под него нарисованы разметка и ворота.
const SLANT: f32 = 0.3;
/// Рисунок ворот; середина — от точки (GOAL_X, GOAL_Y): штанги рисунка встают на края створа.
const GOAL_SIZE: Vec2 = Vec2::new(32.0, 64.0);
const GOAL_AT: Vec2 = Vec2::new(8.0, 11.0);
/// Мяч поверх чушпанов и ворот: в толпе его должно быть видно. Тень остаётся на земле.
const BALL_Z: f32 = 15.0;
const KICK_V: f32 = 175.0;
/// Мяч докатится примерно на `KICK_V / FRICTION`: с центра до ворот одним ударом не достать.
const FRICTION: f32 = 1.4;
/// Дотягивается до мяча ногой.
const KICK_R: f32 = 13.0;
/// Быстрый мяч отскакивает от тела, медленный тело не двигает: иначе его можно вести.
const BLOCK_R: f32 = 7.0;
const BLOCK_V: f32 = 50.0;
/// Ударивший не мешает своему же мячу.
const KICK_CD: f32 = 0.35;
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
    roll: f32,
}

#[derive(Component, Clone)]
struct BallSprite;

#[derive(Resource, Clone)]
struct St {
    team: Vec<u8>,
    score: [u32; 2],
    goals: Vec<u32>,
    kicks: Vec<u32>,
    cheer: f32,
    ball: Handle<Image>,
    end: End,
}

/// Когда бот снова подумает об ударе или рывке.
#[derive(Resource, Clone)]
struct Brains(Vec<f32>);

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, (ball_look, stun_stars).in_set(GameSet::Visual).run_if(on_screen(G)));
}

/// Команда 0 слева, её ворота тоже.
fn side(t: u8) -> f32 {
    if t == 0 { -1.0 } else { 1.0 }
}

/// Место игрока на розыгрыше: своя половина, по высоте поровну.
fn spot(team: &[u8], i: usize) -> Vec2 {
    let k = (0..i).filter(|&j| team[j] == team[i]).count();
    let m = team.iter().filter(|&&t| t == team[i]).count();
    Vec2::new(side(team[i]) * (45.0 + (k % 2) as f32 * 40.0), MIN.y + (MAX.y - MIN.y) * (k as f32 + 0.5) / m as f32).round()
}

/// Линия ворот на высоте `y` (правая; левая — с минусом).
fn goal_x(y: f32) -> f32 {
    GOAL_X - (y - GOAL_Y) * SLANT
}

/// Мяч в створе? Команда, которой засчитать.
fn scored(p: Vec2) -> Option<u8> {
    (p.x.abs() > goal_x(p.y) && (p.y - GOAL_Y).abs() < GOAL_H).then_some((p.x < 0.0) as u8)
}

/// Мяч в центр, катится к пропустившим.
fn kickoff(rng: &mut GameRng, to: u8) -> BallC {
    BallC { last: None, lock: 0.0, vel: Vec2::new(side(to) * 20.0, rng.range(-25.0, 25.0)), roll: 0.0 }
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut ld: ResMut<ArtLoader>, mut rng: ResMut<GameRng>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    scenery::backdrop(&mut commands, G.info().key, scope.clone());
    let team = split_teams(n, &mut rng);
    for i in 0..n {
        let e = spawn_critter(&mut commands, &art, &roster, i, spot(&team, i));
        let mut b = Body::new(i);
        b.face = Vec2::X * -side(team[i]);
        let left = team[i] == 1;
        commands.entity(e).insert((b, scope.clone())).with_child((
            Sprite { image: art.soft_shadow.clone(), color: TEAM[team[i] as usize], custom_size: Some(Vec2::new(24.0, 9.0)), ..default() },
            Transform::from_xyz(0.0, 0.0, -0.3),
        ));
        add_stun_stars(&mut commands, &art, e);
        commands.entity(e).entry::<Critter>().and_modify(move |mut c| c.facing_left = left);
    }
    let goal = ld.load("futbol-goal.webp", true);
    for t in [0u8, 1] {
        commands.spawn((
            Sprite { image: goal.clone(), color: TEAM[t as usize].mix(&Color::WHITE, 0.6), flip_x: t == 1, custom_size: Some(GOAL_SIZE), ..default() },
            // глубина по ближней штанге: кто ближе к нам — поверх ворот
            Transform::from_xyz(side(t) * (GOAL_X + GOAL_AT.x), GOAL_Y + GOAL_AT.y, 10.0 + (100.0 - GOAL_Y + GOAL_H) * 0.01),
            scope.clone(),
        ));
    }
    let ball = ld.load("futbol-ball.webp", true);
    let to = rng.chance(0.5) as u8;
    commands.spawn((kickoff(&mut rng, to), Transform::from_xyz(0.0, GOAL_Y, BALL_Z), Visibility::default(), scope.clone())).with_children(|c| {
        c.spawn((Sprite { image: art.soft_shadow.clone(), color: Color::srgba(0.02, 0.05, 0.06, 0.55), custom_size: Some(Vec2::new(9.0, 3.2)), ..default() }, Transform::from_xyz(0.0, 0.0, 9.9 - BALL_Z)));
        c.spawn((BallSprite, Sprite { image: ball.clone(), custom_size: Some(Vec2::splat(11.0)), ..default() }, Transform::from_xyz(0.0, 4.0, 0.1)));
    });
    commands.insert_resource(St { team, score: [0; 2], goals: vec![0; n], kicks: vec![0; n], cheer: 0.0, ball, end: End::default() });
    commands.insert_resource(Brains(vec![0.0; n]));
    hud.0 = "0 : 0".into();
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    mut st: ResMut<St>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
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
        let net = goal_x(p.y) + 10.0;
        p.x = p.x.clamp(-net, net);
        ball.vel *= (-4.0 * dt).exp_x();
        if st.cheer <= 0.0 {
            // начинают пропустившие: мяч сейчас в их воротах
            *ball = kickoff(&mut rng, (p.x > 0.0) as u8);
            p = Vec2::new(0.0, GOAL_Y);
            for (b, tf, c) in list.iter_mut() {
                let at = spot(&st.team, b.i);
                (tf.translation.x, tf.translation.y) = (at.x, at.y);
                *b.as_mut() = Body { face: Vec2::X * -side(st.team[b.i]), ..Body::new(b.i) };
                c.facing_left = st.team[b.i] == 1;
                c.anim = Anim::Idle;
            }
        }
        place(&mut btf, p);
        return;
    }

    for (b, _, _) in list.iter_mut() {
        if b.try_dash_alt(&intents) {
            sfx.write(Sfx::Whoosh);
        }
    }
    // Пробел у мяча — удар, иначе толчок. Жмут двое — бьёт ближний, второй толкается
    let kicker = (0..n)
        .filter(|&j| intents.get(j).action && list[j].0.stun <= 0.0 && list[j].0.push_cd <= 0.0)
        .map(|j| (j, pos(&list[j].1).distance(p)))
        .filter(|x| x.1 < KICK_R)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|x| x.0);
    let mut push_in = intents.clone();
    if let Some(h) = kicker {
        push_in.0[h].action = false;
        let mv = intents.get(h).mv;
        let dir = if mv.length() > 0.2 { mv.normalize() } else { list[h].0.face };
        let mouth = [-1.0, -0.5, 0.0, 0.5, 1.0].map(|k| GOAL_Y + k * (GOAL_H - 5.0)).map(|y| Vec2::new(-side(st.team[h]) * goal_x(y), y));
        ball.vel = aim(dir, p, &mouth) * KICK_V;
        ball.last = Some(h);
        ball.lock = KICK_CD;
        st.kicks[h] += 1;
        list[h].0.push_cd = KICK_CD;
        list[h].2.shove(dir);
        sfx.write(Sfx::Thud);
    }
    let pushed = pushes(&mut list, &push_in);
    spare_mates(&mut list, &pushed, &st.team);
    let dashed = shoves(&mut list);
    for &(_, v) in pushed.iter().chain(&dashed) {
        burst(&mut commands, &mut rng, pos(&list[v].1) + Vec2::new(0.0, 14.0), palette::CREAM, 5, 40.0, 30.0);
        sfx.write(Sfx::Hit);
    }
    walk(&mut list, &intents, dt, SPEED, MIN, MAX, |_, _| 1.0);
    for (_, tf, _) in list.iter_mut() {
        // в сетку не влезть
        let x = goal_x(tf.translation.y) - 5.0;
        tf.translation.x = tf.translation.x.clamp(-x, x);
    }
    ball.lock = (ball.lock - dt).max(0.0);

    let before = p;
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
        for (b, _, c) in list.iter_mut() {
            c.anim = if st.team[b.i] == t { Anim::Win } else { Anim::Idle };
        }
        // счёт над полем: забитые мячи от середины в сторону забивших
        let k = st.score[t as usize] as f32;
        commands.spawn((
            Sprite { image: st.ball.clone(), color: TEAM[t as usize], custom_size: Some(Vec2::splat(9.0)), ..default() },
            Transform::from_xyz(side(t) * (k * 10.0), 26.0, 5.0),
            DespawnOnExit(G),
        ));
        burst(&mut commands, &mut rng, p, TEAM[t as usize], 24, 90.0, 30.0);
        sfx.write(Sfx::Win);
        hud.0 = format!("{} : {}", st.score[0], st.score[1]);
    } else {
        // мимо створа — борт
        let gx = goal_x(p.y);
        if p.x.abs() > gx {
            ball.vel.x = -p.x.signum() * ball.vel.x.abs() * 0.6;
        }
        if p.y < MIN.y || p.y > MAX.y {
            ball.vel.y = if p.y < MIN.y { 1.0 } else { -1.0 } * ball.vel.y.abs() * 0.6;
        }
        p = p.clamp(Vec2::new(-gx, MIN.y), Vec2::new(gx, MAX.y));
    }
    ball.roll -= (p.x - before.x) * 0.25;
    place(&mut btf, p);
}

fn place(tf: &mut Transform, p: Vec2) {
    tf.translation = p.extend(BALL_Z);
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

/// Мяч крутится, пока катится.
fn ball_look(ball: Single<(&BallC, &Children)>, mut q: Query<&mut Transform, With<BallSprite>>) {
    let (b, kids) = *ball;
    for &k in kids {
        if let Ok(mut tf) = q.get_mut(k) {
            tf.rotation = Quat::from_rotation_z(b.roll);
        }
    }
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
        let goal = Vec2::new(-s * GOAL_X, GOAL_Y);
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
            // рывок к мячу, если соперник к нему ближе
            let late = at.iter().any(|x| st.team[x.0] != t && x.1.distance(bp) < d);
            if *think <= 0.0 && late && d < 45.0 {
                *think = rng.range(0.3, 0.6) + (1.0 - sk) * 0.8;
                it.alt = rng.chance(0.3 + 0.4 * sk);
            }
        } else {
            let home = Vec2::new(s * GOAL_X, GOAL_Y);
            let to = if keeper {
                home + (bp - home).clamp_length_max(24.0)
            } else {
                // открыться: впереди мяча, свои по разным полосам
                let lane = MIN.y + (MAX.y - MIN.y) * ((i * 3 % 5) as f32 + 0.5) / 5.0;
                Vec2::new((bp.x - s * 45.0).clamp(-105.0, 105.0), lane)
            };
            // у места не топчемся
            it.mv = if p.distance(to) > 5.0 { bot_steer(&mut rng, p, to, sk) * 0.85 } else { Vec2::ZERO };
        }
        intents.set(i, it);
    }
}

#[cfg(test)]
#[test]
fn goal_counts_for_attackers() {
    assert_eq!(scored(Vec2::new(GOAL_X + 1.0, GOAL_Y)), Some(0), "в правые ворота забивает левая команда");
    assert_eq!(scored(Vec2::new(-GOAL_X - 1.0, GOAL_Y)), Some(1));
    assert_eq!(scored(Vec2::new(GOAL_X + 1.0, GOAL_Y + GOAL_H + 1.0)), None, "мимо створа");
    assert_eq!(scored(Vec2::new(0.0, GOAL_Y)), None);
    let near = GOAL_Y - GOAL_H + 1.0;
    assert_eq!(scored(Vec2::new(GOAL_X + 1.0, near)), None, "у ближней штанги линия дальше от центра");
    let team = [0, 1, 1, 0];
    assert!((0..4).all(|i| spot(&team, i).x * side(team[i]) > 0.0), "на розыгрыше все на своей половине");
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<BallC>();
    r.comp::<BallSprite>();
    r.res::<St>();
    r.res::<Brains>();
}
