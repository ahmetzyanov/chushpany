//! «Балкон». Один с винтовкой на балконе, остальные бегут к подъезду под ним от укрытия к укрытию.
//! Правила считаются на асфальте (x, y — вглубь двора) плюс высота; объём — только картинка (`space`).
use super::{Game, kit::*, playing};
use super::{moves::{SPEED, Footwork}, paintball::shove, hit::{History, Target, Trace}};
use crate::{audio::Sfx, clay::doll::Blow, common::*, flow::MatchState};
use bevy::prelude::*;

#[path = "balkon_view.rs"]
pub(crate) mod view;

const G: Game = Game::Balkon;
/// Дом стрелка: двор до него в длину и пополам в ширину.
const DEEP: f32 = 440.;
const HALF: f32 = 140.;
/// Глаз стрелка: над перилами балкона.
const EYE: Vec3 = Vec3::new(0., DEEP - 17.5, 67.5);
/// Где он стоит.
const NEST: Vec3 = Vec3::new(0., DEEP - 7.2, 54.5);
/// Подъезд: от и до по x. Рядом с ним — стена.
const DOOR: (f32, f32) = (-23., 25.);
/// Куда убраны отыгравшие.
const AWAY: f32 = 1000.;
// Оставшаяся работа в секундах базовой перезарядки. Кирпич может закончиться посреди неё.
fn reload_left(left: f32, dt: f32, held: &crate::effects::Held) -> f32 {
    (left - dt * held.item_pace()).max(0.)
}

/// Одному бегуну — передышка, на толпу стрелок успевает.
fn reload(runners: usize) -> f32 {
    0.72 + 1.68 / runners.max(1) as f32
}
pub(crate) const BODY: Vec2 = Vec2::new(5.5, 17.5);
/// Вприсядку: какого роста и во сколько раз медленнее.
const LOW: f32 = 11.;
const SNEAK: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Prop {
    Container,
    Blocks,
    Kiosk,
    Garage,
    Bus,
    Crates,
    Bins,
    Car,
    Tires,
    Carpet,
    Cabinet,
}

impl Prop {
    /// Ширина, толщина, высота.
    pub(super) const fn size(self) -> Vec3 {
        let (w, d, h) = match self {
            Prop::Container => (62., 23., 23.5),
            Prop::Blocks => (46., 9., 11.5),
            Prop::Kiosk => (56., 28., 29.),
            Prop::Garage => (64., 34., 27.),
            Prop::Bus => (68., 25., 25.),
            Prop::Crates => (48., 9., 19.5),
            Prop::Bins => (49., 13., 17.5),
            Prop::Car => (54., 21., 16.),
            Prop::Tires => (49.6, 5., 12.2),
            Prop::Carpet => (40., 1.6, 25.5),
            Prop::Cabinet => (24., 11., 20.),
        };
        Vec3::new(w, d, h)
    }

    /// Из чего сложено на самом деле: от и до по x, y, z от середины низа. О них бьётся пуля; картинка (`view::cover`)
    /// стоит на тех же размерах, что проверяет тест `bullet_stops_at_what_is_drawn`.
    #[rustfmt::skip]
    pub(super) const fn boxes(self) -> &'static [[f32; 6]] {
        match self {
            Prop::Container => &[[-31., 31., -11.5, 11.5, 0., 23.5]],
            Prop::Blocks => &[[-23., 23., -4.5, 4.5, 0., 11.5]],
            Prop::Cabinet => &[[-12., 12., -5.5, 5.5, 0., 20.]],
            Prop::Bins => &[[-24.5, 24.5, -6.5, 6.5, 0., 17.5]],
            // стены, крыша, козырьки двумя уступами
            Prop::Kiosk => &[
                [-28., 28., -14., 14., 0., 26.], [-29.5, 29.5, -15., 15., 26., 29.],
                [-16.4, 28.4, -17.2, -14., 21.5, 25.], [-16.4, 28.4, -20.5, -17.2, 18., 21.5],
                [-27.6, 17.2, 14., 17.2, 21.5, 25.], [-27.6, 17.2, 17.2, 20.5, 18., 21.5],
            ],
            // две стены и скаты уступами
            Prop::Garage => &[
                [-32.1, 0.9, -17., 17., 0., 21.], [2., 32., -17., 17., 0., 21.],
                [-29.6, -1.6, -18.6, 18.6, 21., 23.4], [-24., -7.2, -18.6, 18.6, 23.4, 26.2], [-18.4, -12.8, -18.6, 18.6, 26.2, 28.6],
                [4.5, 29.5, -18.6, 18.6, 21., 23.4], [9.5, 24.5, -18.6, 18.6, 23.4, 26.2], [14.5, 19.5, -18.6, 18.6, 26.2, 28.6],
            ],
            Prop::Bus => &[[-34., 34., -12.5, 12.5, 0., 23.6], [-33.2, 33.2, -11.3, 11.3, 23.6, 25.6]],
            // кузов и кабина
            Prop::Car => &[[-27., 27., -10.5, 10.5, 0., 9.8], [-10., 17., -9.9, 9.9, 9.8, 13.], [-6.3, 14.9, -8.8, 8.8, 13., 16.4]],
            Prop::Crates => &[
                [-23.9, -16., -5., 4., 0., 11.7], [-15.8, -7.4, -4.2, 4.2, 0., 6.1], [-15.8, -7.2, -3.1, 4.1, 6.1, 17.5],
                [-6.9, 0., -4.5, 3.5, 0., 13.3], [1.8, 8.9, -4.5, 4.5, 0., 6.8], [0.6, 7.8, -2.9, 3.9, 6.8, 14.3],
                [8.3, 19.7, -5., 4., 0., 16.4], [19.8, 23.9, -3.1, 3.1, 0., 9.2],
            ],
            // пять вкопанных шин: внизу впритык, кверху скругляются
            Prop::Tires => &[
                [-24.3, 24.3, -2.5, 2.5, 0., 8.4],
                [-22.4, -11.2, -2., 2., 8.4, 10.6], [-14.0, -2.8, -2., 2., 8.4, 10.6], [-5.6, 5.6, -2., 2., 8.4, 10.6], [2.8, 14.0, -2., 2., 8.4, 10.6], [11.2, 22.4, -2., 2., 8.4, 10.6],
                [-19.8, -13.8, -1.3, 1.3, 10.6, 12.], [-11.4, -5.4, -1.3, 1.3, 10.6, 12.], [-3.0, 3.0, -1.3, 1.3, 10.6, 12.], [5.4, 11.4, -1.3, 1.3, 10.6, 12.], [13.8, 19.8, -1.3, 1.3, 10.6, 12.],
            ],
            // ковёр, перекладина, столбы
            Prop::Carpet => &[[-15.9, 15.9, -0.8, 0.8, 3.2, 25.1], [-20., 20., -0.8, 0.8, 23.3, 25.], [-19.6, -17.4, -0.8, 0.8, 0., 24.6], [17.5, 19.6, -0.8, 0.8, 0., 24.6]],
        }
    }
}

/// Укрытия: что и где середина.
const COVERS: [(Prop, Vec2); 15] = [
    (Prop::Blocks, Vec2::new(-74., 65.)),
    (Prop::Crates, Vec2::new(46., 70.)),
    (Prop::Container, Vec2::new(-20., 128.)),
    (Prop::Bins, Vec2::new(96., 134.)),
    (Prop::Car, Vec2::new(-96., 186.)),
    (Prop::Tires, Vec2::new(42., 180.)),
    (Prop::Bus, Vec2::new(58., 240.)),
    (Prop::Carpet, Vec2::new(-44., 236.)),
    (Prop::Garage, Vec2::new(-102., 296.)),
    (Prop::Blocks, Vec2::new(10., 295.)),
    (Prop::Kiosk, Vec2::new(104., 310.)),
    (Prop::Crates, Vec2::new(-40., 346.)),
    (Prop::Cabinet, Vec2::new(48., 354.)),
    (Prop::Tires, Vec2::new(-94., 380.)),
    (Prop::Blocks, Vec2::new(86., 382.)),
];

#[derive(Clone, Default)]
struct Runner {
    history: History,
    facing: Vec2,
    gait: Footwork,
    /// Когда выбыл: хватает одного попадания. И как его толкнуло.
    out: Option<f32>,
    blow: Blow,
    /// Добежал: когда и каким по счёту.
    home: Option<(f32, usize)>,
    /// Скорость за прошлый такт: в какую сторону смотрит и куда упреждать.
    vel: Vec2,
    /// Присел: за низким укрытием не видно, пуля проходит выше.
    low: bool,
    // для ботов: куда бежит, сколько ещё сидит за укрытием
    goal: Option<Vec2>,
    wait: f32,
}

impl Runner {
    fn target(&self, at: Vec2) -> Target {
        Target::running(at, self.low as u8 as f32, self.facing.normalize_or(Vec2::Y), self.gait)
    }

    fn advance(&mut self, delta: Vec2, dt: f32) {
        self.vel = delta / dt.max(0.001);
        if self.vel.length() > 4. {
            let goal = self.vel.normalize();
            let now = self.facing.normalize_or(goal);
            let turn = now.perp_dot(goal).atan2_x(now.dot(goal)) * (1. - (-14. * dt).exp_x());
            self.facing = now.rotate(Vec2::new(turn.cos_x(), turn.sin_x()));
        }
        self.gait.advance(delta, self.vel.normalize_or(Vec2::Y), self.low as u8 as f32, dt);
    }

    fn tall(&self) -> f32 {
        if self.low { LOW } else { BODY.y }
    }
    fn done(&self) -> bool {
        self.out.is_some() || self.home.is_some()
    }
    /// Добежал или выбыл и уже убран со двора.
    fn gone(&self, now: f32) -> bool {
        self.out.map(|t| t + 2.).or(self.home.map(|h| h.0 + 0.5)).is_some_and(|t| now > t)
    }
}

/// Бот-стрелок: кого выцеливает, насколько мажет, когда передумает.
#[derive(Clone, Default)]
struct Sniper {
    target: Option<usize>,
    miss: Vec2,
    react: f32,
}

#[derive(Resource, Clone)]
struct Arena {
    shooter: usize,
    players: Vec<Runner>,
    /// Прицел стрелка, −1..1 по осям: см. `aim_dir`.
    aim: Vec2,
    load: f32,
    reload: f32,
    homes: usize,
    bot: Sniper,
    end: End,
}

pub fn plugin(app: &mut App) {
    view::plugin(app);
    app.add_systems(OnEnter(G), setup.before(view::setup))
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, view::display).chain().in_set(GameSet::Logic).run_if(playing(G)));
}

/// Глаз выступает за фасад: до углов у дома нужно повернуться чуть дальше прямого угла.
const YAW: f32 = 96_f32.to_radians();
/// Чувствительность по горизонтали в центре двора, в радианах на единицу ввода.
const FINE_YAW: f32 = 0.68;
const PITCH: (f32, f32) = (-0.46, 0.49);

/// Прицел → направление. Вправо на экране стрелка — это −x: он смотрит навстречу.
fn aim_dir(aim: Vec2) -> Vec3 {
    let (yaw, pitch) = (-aim.x * YAW, PITCH.0 + aim.y * PITCH.1);
    Vec3::new(yaw.sin_x() * pitch.cos_x(), -yaw.cos_x() * pitch.cos_x(), pitch.sin_x())
}

fn aim_at(p: Vec3) -> Vec2 {
    let v = p - EYE;
    let (yaw, pitch) = (v.x.atan2_x(-v.y), v.z.atan2_x(v.truncate().length()));
    Vec2::new(-yaw / YAW, (pitch - PITCH.0) / PITCH.1).clamp(Vec2::NEG_ONE, Vec2::ONE)
}

/// Во что упрётся луч длиной `far`: путь до асфальта или укрытия и попал ли в укрытие.
pub(crate) fn ray(from: Vec3, dir: Vec3, far: f32) -> (f32, bool) {
    strike(from, dir, far, &COVERS)
}

/// Коробки всех предметов: нижний и верхний угол.
pub(super) fn solids(things: &[(Prop, Vec2)]) -> impl Iterator<Item = [Vec3; 2]> {
    things.iter().flat_map(|&(p, at)| p.boxes().iter().map(move |b| [Vec3::new(b[0], b[2], b[4]) + at.extend(0.), Vec3::new(b[1], b[3], b[5]) + at.extend(0.)]))
}

pub(super) fn strike(from: Vec3, dir: Vec3, far: f32, covers: &[(Prop, Vec2)]) -> (f32, bool) {
    let mut best = (if dir.z < -1e-4 { (-from.z / dir.z).min(far) } else { far }, false);
    for [lo, hi] in solids(covers) {
        if let Some((near, _)) = pierce(from, dir, lo, hi, best.0) {
            best = (near, true);
        }
    }
    best
}

/// Где луч не длиннее `far` входит в коробку: путь и ось, поперёк которой стоит пробитая грань.
pub(crate) fn pierce(from: Vec3, dir: Vec3, lo: Vec3, hi: Vec3, far: f32) -> Option<(f32, usize)> {
    let (mut near, mut out, mut axis) = (0f32, far, 0);
    for k in 0..3 {
        if dir[k].abs() < 1e-6 {
            if from[k] < lo[k] || from[k] > hi[k] {
                return None;
            }
            continue;
        }
        let (m, n) = ((lo[k] - from[k]) / dir[k], (hi[k] - from[k]) / dir[k]);
        if m.min(n) > near {
            (near, axis) = (m.min(n), k);
        }
        out = out.min(m.max(n));
    }
    (near > 0. && near < out).then_some((near, axis))
}

#[cfg(test)]
fn touch(from: Vec3, dir: Vec3, p: Vec2, tall: f32) -> Option<f32> {
    Target::runner(p, (tall == LOW) as u8 as f32).intersect(from, dir).map(|h| h.t)
}

/// Видно ли с балкона бегуна такого роста: по грудь.
fn visible(p: Vec2, tall: f32) -> bool {
    let v = p.extend(tall * 0.66) - EYE;
    let far = v.length();
    ray(EYE, v / far, far).0 > far - 4.
}

/// Из укрытия — наружу, по короткой стороне.
fn push_out(mut p: Vec2) -> Vec2 {
    for (c, at) in COVERS {
        let half = c.size().truncate() * 0.5 + Vec2::new(4.2, 3.6);
        let d = p - at;
        let over = half - d.abs();
        if over.x > 0. && over.y > 0. {
            if over.x < over.y {
                p.x = at.x + half.x * if d.x < 0. { -1. } else { 1. };
            } else {
                p.y = at.y + half.y * if d.y > 0. { 1. } else { -1. };
            }
        }
    }
    p
}

/// Чья очередь на балкон: сначала у кого меньше крышечек, в каждом раунде испытания следующий.
/// При равенстве очередь сдвигается от испытания к испытанию, а не начинается всегда с хозяина подвала.
fn whose_turn(caps: &[i32], trial: usize, sub: usize) -> usize {
    let n = caps.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| (caps[i], (i + n - trial % n) % n));
    order[sub % n]
}

/// Кто в этом раунде на балконе.
pub fn on_duty(roster: &Roster, turn: &MatchState) -> usize {
    let caps: Vec<i32> = roster.players.iter().map(|p| p.caps).collect();
    whose_turn(&caps, turn.matches_played + turn.round, turn.sub)
}

fn setup(mut commands: Commands, roster: Res<Roster>, turn: Res<MatchState>, mut rng: ResMut<GameRng>) {
    // Базовая перезарядка до поправки на предметы.
    let reload = reload(roster.len() - 1).max(1.25);
    commands.insert_resource(Arena {
        shooter: on_duty(&roster, &turn),
        players: roster.ids().map(|_| Runner { wait: rng.range(0.1, 0.9), ..default() }).collect(),
        aim: Vec2::ZERO,
        load: reload * 0.75,
        reload,
        homes: 0,
        bot: Sniper { react: 0.5, ..default() },
        end: default(),
    });
}

/// Куда бежать боту: к следующему укрытию, пересидеть и дальше, а с последних — в подъезд.
fn think(arena: &mut Arena, i: usize, p: Vec2, now: f32, dt: f32, skill: f32, rng: &mut GameRng) -> Vec2 {
    let me = &arena.players[i];
    if me.goal.is_none_or(|g| g.distance(p) < 4.5) {
        if me.goal.is_some_and(|g| g.y > DEEP) {
            return Vec2::Y;
        }
        // стрелок перезаряжается или время на исходе — не сидим
        let hurry = if arena.load > 0.45 { 2.6 } else { 1. } * if now > G.info().limit - 14. { 2.5 } else { 1. };
        let me = &mut arena.players[i];
        me.wait -= dt * hurry;
        if me.wait > 0. {
            return Vec2::ZERO;
        }
        me.wait = rng.range(0.3, 2.2) * (1.2 - 0.6 * skill);
        let mut next: Option<(f32, Vec2)> = None;
        for (c, at) in COVERS {
            for side in [-1., 0., 1.] {
                let s = c.size();
                let spot = at + Vec2::new(side * (s.x * 0.5 - 7.), -s.y * 0.5 - 7.5);
                let cost = (spot.x - p.x).abs() + spot.y * 0.5 + rng.range(-15., 15.);
                let taken = arena.players.iter().any(|r| !r.done() && r.goal.is_some_and(|g| g.distance(spot) < 1.));
                if spot.y > p.y + 20. && spot.y < p.y + 110. && !taken && next.is_none_or(|n| cost < n.0) {
                    next = Some((cost, spot));
                }
            }
        }
        let door = Vec2::new(p.x.clamp(-12., 16.), DEEP + 10.);
        arena.players[i].goal = Some(next.filter(|_| p.y < DEEP - 100.).map_or(door, |n| n.1));
    }
    let mut to = arena.players[i].goal.unwrap_or(p);
    // укрытие на пути — в обход, с той стороны, где есть проход
    for (c, at) in COVERS {
        let s = c.size() * 0.5;
        let (wide, near) = (s.x + 7.5, at.y - s.y - 4.5);
        if p.y < at.y + s.y + 3. && to.y > near + 1. && (p.x - at.x).abs() < wide && near - p.y < 15. {
            let way = |side: f32| {
                let x = at.x + side * (wide + 2.5);
                ((p.x - x).abs() + (to.x - x).abs() + if x.abs() > HALF + 4. { 1000. } else { 0. }, x)
            };
            let (l, r) = (way(-1.), way(1.));
            let x = if l.0 < r.0 { l.1 } else { r.1 };
            to = if p.y < near {
                Vec2::new(x, if (p.x - x).abs() > 1.2 { p.y } else { near - 0.5 })
            } else if to.y > at.y + s.y {
                Vec2::new(x, p.y + 8.)
            } else {
                // сбоку от укрытия, а нужно на другую сторону: назад и низом
                Vec2::new(p.x, near - 3.)
            };
            break;
        }
    }
    (to - p).normalize_or_zero()
}

/// Бот на балконе: берёт на прицел видимого, кто ближе к дому, упреждает и мажет.
fn snipe(arena: &mut Arena, at: &[(usize, Vec2)], now: f32, dt: f32, skill: f32, rng: &mut GameRng) -> Intent {
    arena.bot.react -= dt;
    // по толпе бьёт собраннее, одинокого бегуна выцеливает не спеша
    let ease = reload(arena.players.len() - 1) / 1.2;
    let find = |i: usize| at.iter().find(|x| x.0 == i).map(|x| x.1).filter(|&p| visible(p, arena.players[i].tall()));
    let mut target = arena.bot.target.and_then(|i| Some((i, find(i)?)));
    if target.is_none() && arena.bot.react < 0. {
        let mut best = f32::MIN;
        for &(i, p) in at {
            let worth = p.y + rng.range(-45., 45.);
            if p.y > 10. && worth > best && visible(p, arena.players[i].tall()) {
                (best, target) = (worth, Some((i, p)));
            }
        }
        arena.bot.react = 0.25;
        arena.bot.miss = Vec2::new(rng.range(-10., 10.), rng.range(-6., 6.)) * (1.5 - skill) * ease;
    }
    arena.bot.target = target.map(|t| t.0);
    let point = match target {
        Some((i, p)) => {
            Vec3::new(p.x + arena.bot.miss.x, p.y, arena.players[i].tall() * 0.54 + arena.bot.miss.y)
        }
        // никого не видно — водит по двору
        None => Vec3::new((now * 0.7).sin_x() * 80., DEEP - 240. - (now * 0.43).sin_x() * 120., 4.),
    };
    let want = aim_at(point);
    let aim = arena.aim.lerp(want, 1. - (-5. * dt).exp_x());
    arena.bot.miss *= 1. - dt * 0.9;
    // Расширение сектора не должно увеличивать угловую ошибку, при которой бот уже стреляет.
    let error = (aim - want).abs().dot(Vec2::new(YAW / FINE_YAW, 1.));
    let action = target.is_some() && arena.load <= 0. && arena.bot.react < 0. && error < 0.03;
    if action {
        arena.bot.react = rng.range(0.25, 0.8) * (1.6 - skill) * ease * ease;
        arena.bot.miss = Vec2::new(rng.range(-15., 15.), rng.range(-7., 7.)) * (1.5 - skill) * ease;
    }
    Intent { aim, action, ..default() }
}

#[allow(clippy::too_many_arguments)]
fn bots(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    mut arena: ResMut<Arena>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    q: Query<(&Body, &Transform)>,
) {
    let (now, dt) = (clock.elapsed, time.delta_secs().min(0.1));
    let mut at: Vec<(usize, Vec2)> = q.iter().filter(|(b, _)| !b.out).map(|(b, t)| (b.i, pos(t))).collect();
    at.sort_by_key(|x| x.0);
    let s = arena.shooter;
    if roster.players[s].is_bot {
        let it = snipe(&mut arena, &at, now, dt, skill.get(s), &mut rng);
        intents.set(s, it);
    }
    for &(i, p) in at.iter().filter(|x| roster.players[x.0].is_bot) {
        let mv = think(&mut arena, i, p, now, dt, skill.get(i), &mut rng);
        // сосед под боком на виду у стрелка — подставить
        let rival = at.iter().any(|&(j, q)| j != i && q.distance(p) < 13. && visible(q, arena.players[j].tall()));
        // добежал до укрытия — пережидает, присев
        let low = mv == Vec2::ZERO && arena.players[i].goal.is_some();
        intents.set(i, Intent { mv, action: rival && rng.chance(0.03 * skill.get(i)), alt_held: low, ..default() });
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    mut effects: ResMut<Effects>,
    intents: Res<Intents>,
    art: Res<crate::art::Art>,
    mut arena: ResMut<Arena>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter)>,
    mut sfx: MessageWriter<Sfx>,
    mut out: MessageWriter<RoundOver>,
) {
    let arena = &mut *arena;
    let dt = time.delta_secs().min(0.1);
    let mut list = sorted(&mut q);
    if arena.end.due(&clock) {
        out.write(places(arena, &list.iter().map(|b| pos(&b.1).y).collect::<Vec<_>>()));
    }
    if arena.end.over() {
        return;
    }
    let before: Vec<Vec2> = list.iter().map(|b| pos(&b.1)).collect();
    for (b, tf, _) in &list {
        let r = &mut arena.players[b.i];
        r.history.record(r.target(pos(tf)));
        r.low = !b.out && intents.get(b.i).alt_held;
    }
    walk(&mut list, &effects, &intents, dt, SPEED, Vec2::new(-HALF - 5., -10.), Vec2::new(HALF + 5., DEEP - 7.), |i, _| if arena.players[i].low { SNEAK } else { 1. });
    for ((b, t, c), from) in list.iter_mut().zip(before) {
        let r = &mut arena.players[b.i];
        if b.out {
            // отыграл своё и пропал — чтобы не загораживал невидимкой дверь
            if r.gone(clock.elapsed) && t.translation.x < AWAY {
                t.translation.x += AWAY * 2.;
            }
            continue;
        }
        let p = push_out(pos(t));
        t.translation = p.extend(0.);
        r.advance(p - from, dt);
        if p.y >= DEEP - 7.01 && p.x > DOOR.0 && p.x < DOOR.1 {
            b.out = true;
            r.home = Some((clock.elapsed, arena.homes));
            arena.homes += 1;
            c.anim = Anim::Win;
            sfx.write(Sfx::Cap);
        }
    }
    if !pushes(&mut list, &mut effects, &intents, &[]).is_empty() {
        sfx.write(Sfx::Hit);
    }

    let s = arena.shooter;
    let it = intents.get(s);
    // оглушён подлянкой — ствол замер, где был
    if !effects.has(s, Effect::Stun) {
        arena.aim = it.aim.clamp(Vec2::NEG_ONE, Vec2::ONE);
        arena.load = reload_left(arena.load, dt, effects.of(s));
    }
    let shoot = arena.load <= 0. && (it.action || it.action_held);
    if shoot && effects.of_mut(s).is_some_and(|h| h.trip_on_shot()) {
        sfx.write(Sfx::Slip);
    } else if shoot {
        arena.load = arena.reload;
        let dir = aim_dir(arena.aim);
        let (mut t, _) = ray(EYE, dir, 1500.);
        let mut victim = None;
        let mut poses = vec![];
        for (k, (b, tf, _)) in list.iter().enumerate() {
            if b.out || b.i == s { continue; }
            let r = &arena.players[b.i];
            let target = r.history.seen(it.lag, r.target(pos(tf)));
            poses.push((k, target));
            if let Some(hit) = target.intersect(EYE, dir).filter(|h| h.t < t) {
                (t, victim) = (hit.t, Some((k, hit.head)));
            }
        }
        if let Some((k, head)) = victim {
            let (b, _, c) = &mut list[k];
            c.anim = Anim::Fail;
            let r = &mut arena.players[b.i];
            r.out = Some(clock.elapsed);
            r.blow = Blow { push: dir * shove(Weapon::Rifle), head };
            b.out = true;
            sfx.write(Sfx::Thud);
        }
        let trace = Trace::new(EYE, EYE + dir * t, victim.is_none() && t < 1500., victim.map(|v| v.0), poses.into_iter());
        view::bullet(&mut commands, &art, DespawnOnExit(G), s, trace);
        sfx.write(if roster.me() == Some(s) { Sfx::Shot(Weapon::Rifle) } else { Sfx::FarShot(Weapon::Rifle) });
    }
    let running = (0..arena.players.len()).any(|i| i != s && !arena.players[i].done());
    if !running || clock.time_up() {
        if arena.homes == 0 {
            list[s].2.anim = Anim::Win;
        }
        arena.end.mark(&clock);
    }
}

/// Добежавшие по порядку, за ними стрелок, за ним остальные: сначала уцелевшие, потом выбывшие,
/// кто дальше пробежал — выше.
fn places(arena: &Arena, deep: &[f32]) -> RoundOver {
    let score = |(i, r): (usize, &Runner)| match r.home {
        Some((_, k)) => 3000. - k as f32,
        None if i == arena.shooter => 2000.,
        None if r.out.is_none() => 1000. + deep[i],
        None => deep[i],
    };
    RoundOver::from_scores(&arena.players.iter().enumerate().map(score).collect::<Vec<_>>())
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Arena>();
    view::sim_types(r);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reload_progress_tracks_fire_rate_and_expiry() {
        let mut fx = Effects::new(1);
        let h = fx.of_mut(0).unwrap();
        assert_eq!(reload_left(2., 1., h), 1.);
        h.add(Effect::Fast, f32::INFINITY);
        assert_eq!(reload_left(2., 1., h), 0.75);
        h.clear(Effect::Fast);
        h.add(Effect::Slow, 5.);
        let left = reload_left(2., 1., h);
        assert_eq!(left, 1.3);
        h.tick(5.);
        assert_eq!(reload_left(left, 1., h), left - 1.);
    }

    #[test]
    fn stopped_runner_keeps_the_last_facing_and_a_gap_between_feet() {
        let mut runner = Runner::default();
        let dt = 1. / 60.;
        runner.advance(Vec2::X, dt);
        for _ in 0..60 { runner.advance(Vec2::ZERO, dt); }
        let target = runner.target(Vec2::ZERO);
        let shot = |y| target.intersect(Vec3::new(-40., y, 1.), Vec3::X);
        assert!(shot(0.).is_none());
        for y in [-3., 3.] { assert!(!shot(y).unwrap().head); }
    }

    #[test]
    fn aim_hits_what_it_points_at() {
        // навёл на грудь — пуля доходит, а за контейнером того же не достать
        for p in [Vec2::new(110., 20.), Vec2::new(-10., 200.), Vec2::new(0., 330.)] {
            let dir = aim_dir(aim_at(p.extend(9.)));
            let t = touch(EYE, dir, p, BODY.y).unwrap_or_else(|| panic!("мимо {p}"));
            assert!(visible(p, BODY.y) && t <= ray(EYE, dir, 2000.).0, "{p}");
            assert!(touch(EYE + dir * (t + 3.), dir, p, BODY.y).is_some(), "глаз внутри цели");
        }
        assert!(!visible(Vec2::new(-20., 110.), BODY.y));
        assert!(COVERS.iter().all(|(_, at)| push_out(*at) != *at));
        // подъезд свободен
        assert_eq!(push_out(Vec2::new(0., DEEP - 7.)), Vec2::new(0., DEEP - 7.));
    }

    #[test]
    fn sniper_can_track_both_fences_to_the_house() {
        for side in [-1., 1.] {
            for y in [DEEP - 60., EYE.y, DEEP - 7.] {
                let p = Vec2::new(side * HALF, y);
                let chest = p.extend(9.);
                let aim = aim_at(chest);
                let dir = aim_dir(aim);
                assert!(aim.x * side < 0. && aim.x.abs() < 1., "упёрся в край у {p}");
                assert!(dir.distance((chest - EYE).normalize()) < 1e-5, "прицел в стороне от {p}");
                assert!(touch(EYE, dir, p, BODY.y).is_some_and(|t| t < ray(EYE, dir, 1500.).0), "мимо {p}");
            }
        }
    }

    /// За любым укрытием, у самой стенки, присевшего не видно (под самым балконом низкое не спасёт); а в чистом поле
    /// пуля в голову стоящего проходит над присевшим.
    #[test]
    fn duck_hides_behind_any_cover() {
        for (c, at) in COVERS.into_iter().filter(|(c, at)| at.y < 370. || c.size().z > 13.) {
            let p = at - Vec2::Y * (c.size().y * 0.5 + 3.7);
            assert!(!visible(p, LOW), "{c:?} {at}");
        }
        let p = Vec2::new(-10., 200.);
        let dir = aim_dir(aim_at(p.extend(15.5)));
        assert!(touch(EYE, dir, p, BODY.y).is_some() && touch(EYE, dir, p, LOW).is_none());
    }

    /// Нарисовано — значит, пуля упрётся; нет — пролетит. Лучи с балкона по каждому укрытию и вокруг него.
    #[test]
    fn bullet_stops_at_what_is_drawn() {
        let mut bad = vec![];
        for (p, at) in COVERS {
            let drawn = view::Drawn::new(p, at);
            let s = p.size();
            let (mut ghost, mut hole, mut all) = (0, 0, 0);
            for (i, j) in (0..60).flat_map(|i| (0..40).map(move |j| (i, j))) {
                let to = Vec3::new(at.x + (i as f32 / 59. - 0.5) * (s.x + 8.), at.y - s.y * 0.5, j as f32 / 39. * (s.z + 4.));
                let dir = (to - EYE).normalize();
                let solid = strike(EYE, dir, 2000., &[(p, at)]).1;
                let seen = drawn.hit(EYE, dir);
                all += (solid || seen) as usize;
                ghost += (solid && !seen) as usize;
                hole += (seen && !solid) as usize;
            }
            if ghost + hole > all * 7 / 100 {
                bad.push(format!("{p:?}: лишнее {ghost}, дыры {hole} из {all}"));
            }
            // и бегун упирается в то же, что видит: у земли размеры совпадают
            let (lo, hi) = drawn.foot();
            if (hi - lo - s.truncate()).abs().max_element() >= 1.6 || ((hi + lo) * 0.5 - at).abs().max_element() >= 1. {
                bad.push(format!("{p:?}: у земли {lo} {hi}"));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn hypnosis_moves_the_balcony_trigger_to_the_other_button() {
        for (button, swap, fires) in [
            (MouseButton::Left, false, true), (MouseButton::Right, false, false),
            (MouseButton::Left, true, false), (MouseButton::Right, true, true),
        ] {
            let mut w = World::new();
            w.insert_resource(Arena { shooter: 0, players: vec![default(), default()], aim: Vec2::ZERO, load: 0., reload: 1., homes: 0, bot: default(), end: default() });
            let player = PlayerInfo { name: "x".into(), character: 0, hat: 0, is_bot: false, caps: 0, mess: 0, color: Color::NONE, slot: Some(0), you: true };
            w.insert_resource(Roster { players: vec![player] });
            let mut effects = Effects::new(1);
            effects.of_mut(0).unwrap().control = crate::effects::Control::Shooter;
            if swap { effects.add(0, Effect::Swap, 5.); }
            w.insert_resource(effects);
            let mut intents = Intents(vec![view::walk_once(&mut w, true, button)]);
            w.resource_mut::<Effects>().step(&mut intents, 0., 0.01);
            let it = intents.get(0);
            assert_eq!((it.action, it.action_held, it.alt), (fires, fires, !fires));
        }
    }

    /// Бегун из глаз идёт туда, куда смотрит; со спины и у выбывшего W прежняя. Левая кнопка мыши толкает в обоих видах.
    #[test]
    fn runner_walks_where_he_looks() {
        let run = |inside: bool, out: Option<f32>| {
            let player = |i: usize| PlayerInfo { name: "x".into(), character: 0, hat: 0, is_bot: false, caps: 0, mess: 0, color: Color::NONE, slot: None, you: i == 0 };
            let mut w = World::new();
            let players = vec![Runner { out, ..default() }, default()];
            w.insert_resource(Arena { shooter: 1, players, aim: Vec2::ZERO, load: 0., reload: 1., homes: 0, bot: default(), end: default() });
            w.insert_resource(Roster { players: vec![player(0), player(1)] });
            view::walk_once(&mut w, inside, MouseButton::Left)
        };
        // стрелкой повернулся на четверть влево: вперёд — это теперь −x
        let (eyes, back, out) = (run(true, None), run(false, None), run(true, Some(1.)));
        assert!(eyes.mv.distance(Vec2::NEG_X) < 0.01, "{}", eyes.mv);
        assert_eq!([back.mv, out.mv], [Vec2::Y; 2]);
        assert_eq!([eyes.action, back.action, out.action], [true, true, false]);
    }

    #[test]
    fn turns_and_places() {
        // за раунды испытания на балконе побывают разные; первым — у кого меньше крышечек
        assert_eq!([0, 1, 2, 3].map(|sub| whose_turn(&[5, 1, 5], 0, sub)), [1, 0, 2, 1]);
        assert_eq!([0, 1, 2].map(|trial| whose_turn(&[0, 0, 0], trial, 0)), [0, 1, 2]);
        let r = |home: Option<usize>, out: Option<f32>| Runner { home: home.map(|k| (1., k)), out, ..default() };
        let players = vec![r(None, None), r(Some(1), None), r(None, Some(9.)), r(Some(0), None), r(None, None)];
        let a = Arena { shooter: 0, players, aim: Vec2::ZERO, load: 0., reload: 1., homes: 2, bot: default(), end: default() };
        assert_eq!(places(&a, &[433., 433., 400., 433., 50.]).places, [2, 1, 4, 0, 3]);
    }
}
