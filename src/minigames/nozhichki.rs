//! «Ножички». Круг поделён на куски земли. Вышел со своей — тянешь черту, вернулся — отрезал кусок.
//! Черту перерезали (лапой или ножом) — вылет, вся земля уходит обидчику.
//! Живой макет с теми же правилами: docs/NOZHICHKI.html.
use super::{
    Game,
    kit::{End, by_survival},
    playing,
};
use crate::{audio::Sfx, common::*, flow::HudLine};
use bevy::prelude::*;

const G: Game = Game::Nozhichki;
// Сетка земли, y вниз: первая строка — верх картинки.
const GW: usize = 300;
const GH: usize = 180;
const CELL: f32 = 4.;
const WORLD: Vec2 = Vec2::new(GW as f32 * CELL, GH as f32 * CELL);
const SPEED: f32 = 100.;
const DASH_V: f32 = 250.;
const DASH_T: f32 = 0.18;
const DASH_CD: f32 = 1.;
/// Насколько близко к чужой черте надо пробежать, чтобы её перерезать.
const FOOT: f32 = 5.;
/// Меньше клеток — не устоять, вылет.
const MIN_LAND: usize = 60;
/// Первые секунды черты не режутся.
const TRUCE: f32 = 3.;
const KNIFE_R: f32 = 100.;
const KNIFE_FLY: f32 = 0.5;
const KNIFE_BACK: f32 = 3.;
const KNIFE_CUT: f32 = 7.;
/// Полёт вылетевшего на бордюр.
const FLIGHT: f32 = 0.6;
const N4: [isize; 4] = [1, -1, GW as isize, -(GW as isize)];
const N8: [isize; 8] = [1, -1, GW as isize, -(GW as isize), GW as isize + 1, GW as isize - 1, 1 - GW as isize, -1 - GW as isize];

fn cell(p: Vec2) -> usize {
    let q = (Vec2::new(p.x, -p.y) + WORLD * 0.5) / CELL;
    q.y as usize * GW + q.x as usize
}

fn at(c: usize) -> Vec2 {
    let p = (Vec2::new((c % GW) as f32, (c / GW) as f32) + 0.5) * CELL - WORLD * 0.5;
    Vec2::new(p.x, -p.y)
}

fn near(c: usize, d: isize) -> usize {
    c.wrapping_add_signed(d)
}

/// Точка окружности на доле оборота. Ряд вместо sin/cos: у тех на разных системах расходятся последние биты.
fn turn(part: f64) -> Vec2 {
    let a = part * std::f64::consts::TAU;
    let (mut re, mut im, mut c, mut s) = (1., 0., 1., 0.);
    for k in 1..40 {
        (re, im) = (-im * a / k as f64, re * a / k as f64);
        c += re;
        s += im;
    }
    Vec2::new(c as f32, s as f32)
}

#[derive(Clone)]
struct Knife {
    from: Vec2,
    to: Vec2,
    at: f32,
    stuck: bool,
}

/// Память бота: куда идёт и по каким точкам режет.
#[derive(Clone, Default)]
struct Brain {
    plan: Vec<Vec2>,
    to: Option<Vec2>,
    think_at: f32,
    wait: f32,
}

#[derive(Clone, Default)]
struct Digger {
    pos: Vec2,
    face: Vec2,
    run: bool,
    dash: f32,
    queue: crate::common::DashQueue,
    cd: f32,
    /// Клетки черты по порядку.
    tail: Vec<usize>,
    area: usize,
    out: Option<f32>,
    knife: Option<Knife>,
    brain: Brain,
}

#[derive(Clone)]
enum Event {
    Out { who: usize, by: usize },
    Take(usize),
    Dash(usize),
    Throw(usize),
    Stick(Vec2),
}

#[derive(Resource, Clone)]
pub(super) struct Arena {
    /// Полуоси круга.
    r: Vec2,
    /// Хозяин клетки + 1, ноль — за бордюром.
    land: Vec<u8>,
    /// Чья черта + 1.
    tail: Vec<u8>,
    /// Клетки на краю земли каждого.
    edges: Vec<Vec<usize>>,
    players: Vec<Digger>,
    events: Vec<Event>,
    end: End,
}

impl Arena {
    pub(super) fn dash_left(&self, me: usize) -> Option<f32> {
        self.players.get(me).filter(|p| p.out.is_none() && !self.end.over()).map(|p| p.cd / DASH_CD)
    }

    fn new(n: usize, rng: &mut GameRng) -> Self {
        // Площадь растёт с числом чушпанов: вдвоём не ищем друг друга, вдесятером не толкаемся.
        let rx = (480. * (n as f32 / 8.).sqrt()).clamp(300., 540.);
        let r = Vec2::new(rx, rx * 0.57);
        // первый — снизу, дальше по кругу; равные углы в координатах эллипса дают равные площади
        let dirs: Vec<_> = (0..n).map(|i| turn(0.75 + i as f64 / n as f64)).collect();
        let owner = |c| {
            let p = at(c) / r;
            if p.length_squared() >= 1. {
                return 0;
            }
            (0..n).max_by(|&a, &b| p.dot(dirs[a]).total_cmp(&p.dot(dirs[b])).then(b.cmp(&a))).unwrap() as u8 + 1
        };
        let players = dirs.iter().map(|&d| Digger { pos: d * r * 0.62, face: -d, cd: 0.5, brain: Brain { think_at: rng.range(0., 0.2), wait: rng.range(0.3, 1.5), ..default() }, ..default() }).collect();
        let mut a = Self { r, land: (0..GW * GH).map(owner).collect(), tail: vec![0; GW * GH], edges: vec![], players, events: vec![], end: default() };
        a.count();
        a
    }

    fn inside(&self, p: Vec2, k: f32) -> bool {
        (p / self.r).length_squared() < k * k
    }

    fn foes(&self, me: usize) -> impl Iterator<Item = (usize, &Digger)> {
        self.players.iter().enumerate().filter(move |(i, p)| *i != me && p.out.is_none())
    }

    fn alive(&self) -> usize {
        self.players.iter().filter(|p| p.out.is_none()).count()
    }

    fn count(&mut self) {
        self.edges = vec![vec![]; self.players.len()];
        for p in &mut self.players {
            p.area = 0;
        }
        for (c, &o) in self.land.iter().enumerate().filter(|(_, o)| **o > 0) {
            self.players[o as usize - 1].area += 1;
            if N4.iter().any(|&d| self.land[near(c, d)] != o) {
                self.edges[o as usize - 1].push(c);
            }
        }
    }

    fn wipe(&mut self, i: usize) -> Vec<usize> {
        let cells = std::mem::take(&mut self.players[i].tail);
        for &c in &cells {
            if self.tail[c] == i as u8 + 1 {
                self.tail[c] = 0;
            }
        }
        cells
    }

    fn knock_out(&mut self, who: usize, by: usize, now: f32) {
        for o in self.land.iter_mut().filter(|o| **o == who as u8 + 1) {
            *o = by as u8 + 1;
        }
        self.wipe(who);
        let p = &mut self.players[who];
        p.out = Some(now);
        p.knife = None;
        p.run = false;
        self.events.push(Event::Out { who, by });
        self.count();
    }

    /// Черта и своя земля — стенки. Из кусков, которых касается черта, самый большой остаётся соседям.
    fn close_loop(&mut self, me: usize, now: f32) {
        let mine = me as u8 + 1;
        let mut seen = vec![0u16; GW * GH];
        let mut sizes = vec![];
        for start in self.players[me].tail.iter().flat_map(|&c| N8.map(|d| near(c, d))) {
            let free = |c: usize, seen: &[u16]| self.land[c] > 0 && self.land[c] != mine && self.tail[c] != mine && seen[c] == 0;
            if !free(start, &seen) {
                continue;
            }
            let id = sizes.len() as u16 + 1;
            seen[start] = id;
            let mut queue = vec![start];
            let mut size = 0;
            while let Some(c) = queue.pop() {
                size += 1;
                for c in N4.map(|d| near(c, d)) {
                    if free(c, &seen) {
                        seen[c] = id;
                        queue.push(c);
                    }
                }
            }
            sizes.push(size);
        }
        let tail = self.wipe(me);
        if sizes.len() < 2 {
            return;
        }
        // при равных больший — первый найденный
        let big = (0..sizes.len()).rev().max_by_key(|&i| sizes[i]).unwrap() as u16 + 1;
        for c in (0..seen.len()).filter(|&c| seen[c] > 0 && seen[c] != big).chain(tail) {
            self.land[c] = mine;
        }
        self.events.push(Event::Take(me));
        self.count();
        for i in 0..self.players.len() {
            if i != me && self.players[i].out.is_none() && self.players[i].area < MIN_LAND {
                self.knock_out(i, me, now);
            }
        }
    }

    fn touch(&mut self, me: usize, now: f32) {
        let mine = me as u8 + 1;
        let p = self.players[me].pos;
        let here = cell(p);
        if now >= TRUCE {
            for d in (-2..=2).flat_map(|y| (-2..=2).map(move |x| y * GW as isize + x)) {
                let c = near(here, d);
                let o = self.tail[c];
                if o > 0 && o != mine && at(c).distance_squared(p) < FOOT * FOOT {
                    self.knock_out(o as usize - 1, me, now);
                }
            }
        }
        if self.land[here] == mine {
            if !self.players[me].tail.is_empty() {
                self.close_loop(me, now);
            }
        } else if self.tail[here] != mine {
            self.tail[here] = mine;
            self.players[me].tail.push(here);
        }
    }

    /// Нож сам выбирает ближайшую чужую черту перед мордой: куда лететь и чья она.
    fn aim(&self, me: usize, now: f32) -> Option<(Vec2, usize)> {
        let p = &self.players[me];
        if now < TRUCE - KNIFE_FLY || p.knife.is_some() || p.out.is_some() {
            return None;
        }
        let mut best = (KNIFE_R, None);
        for (j, q) in self.foes(me) {
            for &c in &q.tail {
                let d = at(c) - p.pos;
                let l = d.length();
                if l < best.0 && d.dot(p.face) > l * 0.45 {
                    best = (l, Some((at(c), j)));
                }
            }
        }
        best.1
    }

    fn throw(&mut self, me: usize, now: f32) {
        let p = &self.players[me];
        if p.knife.is_some() {
            return;
        }
        let to = self.aim(me, now).map(|a| a.0).unwrap_or_else(|| {
            let ahead = |r: i32| p.pos + p.face * r as f32;
            ahead((0..=55).rev().find(|&r| self.inside(ahead(r), 0.97)).unwrap_or(0))
        });
        self.players[me].knife = Some(Knife { from: p.pos, to, at: now, stuck: false });
        self.events.push(Event::Throw(me));
    }

    fn advance(&mut self, now: f32, dt: f32, intents: &Intents) {
        for i in 0..self.players.len() {
            let p = &mut self.players[i];
            if p.out.is_some() {
                continue;
            }
            let it = intents.get(i);
            if it.mv.length() > 0.2 {
                p.face = it.mv.normalize();
            }
            p.cd -= dt;
            if let Some(dir) = p.queue.take(it.alt, p.face, p.cd, p.dash > 0.) {
                (p.face, p.dash, p.cd) = (dir, DASH_T, DASH_CD);
                self.events.push(Event::Dash(i));
            }
            let dash = crate::common::consume_time(&mut p.dash, dt);
            let v = (p.face * (dash * DASH_V) + it.mv * (SPEED * (dt - dash))) / dt.max(1e-6);
            p.run = v.length() > 6.;
            // шаг не длиннее единицы: черта без дыр, сквозь чужую не проскочить
            let steps = (v.length() * dt).ceil().max(1.);
            for _ in 0..steps as usize {
                let q = self.players[i].pos + v * dt / steps;
                self.players[i].pos = q / ((q / self.r).length() / 0.985).max(1.);
                self.touch(i, now);
            }
            if it.action {
                self.throw(i, now);
            }
        }
        for i in 0..self.players.len() {
            let pos = self.players[i].pos;
            let Some(k) = &mut self.players[i].knife else { continue };
            let to = k.to;
            if !k.stuck && now - k.at >= KNIFE_FLY {
                k.stuck = true;
                self.events.push(Event::Stick(to));
                let hit = |q: &Digger| q.tail.iter().any(|&c| at(c).distance_squared(to) < KNIFE_CUT * KNIFE_CUT);
                let cut: Vec<_> = self.foes(i).filter(|(_, q)| hit(q)).map(|(j, _)| j).collect();
                for j in cut {
                    self.knock_out(j, i, now);
                }
            } else if k.stuck && (pos.distance(to) < 11. || now - k.at > KNIFE_FLY + KNIFE_BACK) {
                self.players[i].knife = None;
            }
        }
    }

    fn result(&self) -> RoundOver {
        let outs: Vec<_> = self.players.iter().map(|p| p.out).collect();
        by_survival(&outs, |i| if outs[i].is_none() { self.players[i].area as f32 } else { 0. })
    }

    /// Сколько до своей земли и куда.
    fn home(&self, i: usize) -> (f32, Option<Vec2>) {
        let p = self.players[i].pos;
        if self.land[cell(p)] == i as u8 + 1 {
            return (0., Some(p));
        }
        let best = self.edges[i].iter().map(|&c| at(c)).min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)));
        (best.map_or(1e9, |q| q.distance(p)), best)
    }

    /// Точки будущей петли: край своей земли, вглубь соседа, вбок.
    fn plan_cut(&self, i: usize, skill: f32, rng: &mut GameRng) -> Vec<Vec2> {
        let foreign = |c: usize| self.land[c] > 0 && self.land[c] != i as u8 + 1;
        let edge: Vec<_> = self.edges[i].iter().copied().filter(|&c| N4.iter().any(|&d| foreign(near(c, d)))).collect();
        let mut best = (f32::MIN, vec![]);
        for _ in 0..16 {
            let Some(c) = rng.pick(&edge) else { break };
            let from = at(c);
            let around = (-4..=4).flat_map(|y| (-4..=4).map(move |x| near(c, y * GW as isize + x)));
            let normal = around.filter(|&c| foreign(c)).map(|c| at(c) - from).sum::<Vec2>().normalize_or(Vec2::Y);
            let deep = rng.range(35., 110.);
            let wide = rng.range(50., 140.) * if rng.chance(0.5) { -1. } else { 1. };
            let a = from + normal * deep;
            let b = a + normal.perp() * wide;
            if !self.inside(a, 0.96) || !self.inside(b, 0.96) {
                continue;
            }
            let danger = self.foes(i).map(|(_, q)| q.pos.distance(a).min(q.pos.distance(b))).fold(170., f32::min);
            let score = danger * (0.5 + skill) + wide.abs() * deep / 70. - from.distance(self.players[i].pos) * 0.6;
            if score > best.0 {
                best = (score, vec![from, a, b]);
            }
        }
        best.1
    }

    fn think(&mut self, i: usize, now: f32, skill: f32, rng: &mut GameRng) -> Intent {
        let mut it = Intent::default();
        let (home, Some(door)) = self.home(i) else { return it };
        let p = &self.players[i];
        let outside = !p.tail.is_empty();
        // Нож: хозяин черты не успеет домой, пока нож летит.
        if !outside && let Some((_, j)) = self.aim(i, now) {
            it.action = self.home(j).0 > SPEED * KNIFE_FLY && rng.chance(0.1 + 0.4 * skill);
        }
        // Чужая черта рядом: успеваю раньше хозяина — режу.
        let mut prey = (190., None);
        for (j, q) in self.foes(i).filter(|(_, q)| q.tail.len() > 3) {
            let reach = self.home(j).0 + 30. * skill;
            for &c in q.tail.iter().step_by(3) {
                let d = at(c).distance(p.pos);
                if d < prey.0 && d < reach {
                    prey = (d, Some(at(c)));
                }
            }
        }
        let danger = self.threat(i);
        let b = &mut self.players[i].brain;
        if outside {
            let late = now < TRUCE && TRUCE - now < home / SPEED + 0.3;
            if prey.1.is_some() && prey.0 < home * 0.6 {
                b.to = prey.1;
                b.plan.clear();
            } else if b.plan.is_empty() || late || now >= TRUCE && danger < home * (0.6 + 0.7 * skill) + 16. {
                b.plan.clear();
                b.to = Some(door);
                it.alt = danger < 60. && home > 30. && rng.chance(skill);
            }
        } else if prey.1.is_some() {
            b.plan.clear();
            b.to = prey.1;
            it.alt = prey.0 < 55. && rng.chance(0.4 * skill);
        } else if b.plan.is_empty() {
            b.to = None;
            if now > b.wait {
                b.wait = now + rng.range(0.2, 1.1);
                let plan = self.plan_cut(i, skill, rng);
                self.players[i].brain.plan = plan;
            }
        }
        it
    }

    /// Как близко чужие к черте игрока.
    fn threat(&self, i: usize) -> f32 {
        let tail = &self.players[i].tail;
        self.foes(i).flat_map(|(_, q)| tail.iter().step_by(3).map(|&c| at(c).distance(q.pos))).fold(1e9, f32::min)
    }

    fn bot(&mut self, i: usize, now: f32, skill: f32, rng: &mut GameRng) -> Intent {
        let mut it = Intent::default();
        if now >= self.players[i].brain.think_at {
            self.players[i].brain.think_at = now + 0.22 - skill * 0.12;
            it = self.think(i, now, skill, rng);
        }
        let (_, door) = self.home(i);
        let p = &mut self.players[i];
        let b = &mut p.brain;
        if let Some(&next) = b.plan.first() {
            b.to = Some(next);
            if next.distance(p.pos) < 5. {
                b.plan.remove(0);
                b.to = b.plan.first().copied().or(door);
            }
        }
        let d = b.to.map_or(Vec2::ZERO, |to| to - p.pos);
        it.mv = if d.length() < 2. { Vec2::ZERO } else { d.normalize() };
        it
    }
}

pub fn plugin(app: &mut App) {
    view::plugin(app);
    app.add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, view::display).chain().in_set(GameSet::Logic).run_if(playing(G)));
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Arena>();
    view::sim_types(r);
}

fn bots(
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    clock: Res<RoundClock>,
    mut arena: ResMut<Arena>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
) {
    if arena.end.over() {
        return;
    }
    for i in roster.ids().filter(|&i| roster.players[i].is_bot) {
        let it = if arena.players[i].out.is_none() { arena.bot(i, clock.elapsed, skill.get(i), &mut rng) } else { default() };
        intents.set(i, it);
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    roster: Res<Roster>,
    mut arena: ResMut<Arena>,
    mut fx: ResMut<FxRng>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut out: MessageWriter<RoundOver>,
) {
    hud.0.clear();
    if arena.end.due(&clock) {
        out.write(arena.result());
    }
    if arena.end.over() {
        return;
    }
    arena.advance(clock.elapsed, time.delta_secs().min(0.1), &intents);
    let me = roster.me().unwrap_or(0);
    for e in std::mem::take(&mut arena.events) {
        match e {
            Event::Out { who, by } => {
                burst(&mut commands, &mut fx.0, arena.players[who].pos, roster.players[who].color, 16, 70., 25.);
                sfx.write(if who == me {
                    Sfx::Fail
                } else if by == me {
                    Sfx::Cap
                } else {
                    Sfx::Hit
                });
            }
            Event::Take(i) if i == me => {
                sfx.write(Sfx::Coin);
            }
            Event::Dash(i) | Event::Throw(i) if i == me => {
                sfx.write(Sfx::Whoosh);
            }
            Event::Stick(p) => {
                burst(&mut commands, &mut fx.0, p, crate::palette::MUD, 5, 30., 9.);
                if p.distance(arena.players[me].pos) < HALF_W {
                    sfx.write(Sfx::Thud);
                }
            }
            _ => {}
        }
    }
    if arena.alive() < 2 || clock.time_up() {
        arena.end.mark(&clock);
        sfx.write(Sfx::Win);
    }
}

#[path = "nozhichki_view.rs"]
mod view;

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    const DT: f32 = 1. / 60.;

    fn arena(n: usize) -> Arena {
        Arena::new(n, &mut GameRng(rand::rngs::StdRng::seed_from_u64(1)))
    }

    fn walk(a: &mut Arena, now: f32, path: &[Vec2]) {
        for &to in path {
            while a.players[0].pos.distance(to) > 2. {
                let mut it = Intents::default();
                it.set(0, Intent { mv: (to - a.players[0].pos).normalize(), ..default() });
                a.advance(now, DT, &it);
            }
        }
    }

    #[test]
    fn sectors_are_equal_and_turn_is_a_circle() {
        assert!(turn(0.25).abs_diff_eq(Vec2::Y, 1e-6) && turn(0.75).abs_diff_eq(Vec2::NEG_Y, 1e-6) && turn(1.7).abs_diff_eq(turn(0.7), 1e-6));
        for n in 2..=10 {
            let a = arena(n);
            let mean = a.players.iter().map(|p| p.area).sum::<usize>() as f32 / n as f32;
            for (i, p) in a.players.iter().enumerate() {
                assert!((p.area as f32 / mean - 1.).abs() < 0.03, "{n}: {} из {mean}", p.area);
                assert_eq!(a.land[cell(p.pos)], i as u8 + 1);
            }
        }
    }

    /// Вдвоём: первому нижняя половина, второму верхняя.
    #[test]
    fn loop_takes_the_small_piece() {
        let mut a = arena(2);
        let before = a.players.iter().map(|p| p.area).collect::<Vec<_>>();
        walk(&mut a, 0., &[Vec2::new(-60., -20.), Vec2::new(-60., 40.)]);
        assert!(a.players[0].tail.len() > 5 && a.players[0].area == before[0]);
        walk(&mut a, 0., &[Vec2::new(0., 40.), Vec2::new(0., -20.)]);
        let got = a.players[0].area - before[0];
        assert!(a.players[0].tail.is_empty() && a.tail.iter().all(|&t| t == 0));
        assert!((150..200).contains(&got), "{got}");
        assert_eq!(a.players[1].area + got, before[1]);
        assert_eq!(a.land[cell(Vec2::new(-30., 20.))], 1);
    }

    #[test]
    fn cut_tail_knocks_out_after_truce() {
        let mut a = arena(3);
        let total: usize = a.players.iter().map(|p| p.area).sum();
        // хозяин черты гуляет по чужой земле
        a.players[1].pos = a.players[2].pos + Vec2::Y * 30.;
        let c = cell(a.players[0].pos);
        a.tail[c] = 2;
        a.players[1].tail.push(c);
        a.advance(TRUCE - 0.1, DT, &default());
        assert_eq!(a.alive(), 3);
        a.advance(TRUCE, DT, &default());
        assert_eq!((a.alive(), a.players[1].area), (2, 0));
        assert_eq!(a.players[0].area + a.players[2].area, total);
        assert_eq!(a.result().places, [0, 2, 1]);
    }

    #[test]
    fn knife_flies_then_cuts() {
        let mut a = arena(2);
        a.players[1].pos = a.players[0].pos + Vec2::X * 60.;
        let c = cell(a.players[0].pos + a.players[0].face * 60.);
        a.tail[c] = 2;
        a.players[1].tail.push(c);
        let mut it = Intents::default();
        it.set(0, Intent { action: true, ..default() });
        a.advance(5., DT, &it);
        assert_eq!(a.players[0].knife.as_ref().unwrap().to, at(c));
        a.advance(5.4, DT, &default());
        assert_eq!(a.alive(), 2);
        a.advance(5.5, DT, &default());
        assert_eq!(a.alive(), 1);
    }

    /// Раунды одних ботов: земля не теряется, за время раунда кто-то вылетает, но не все сразу.
    #[test]
    fn bots_play_whole_rounds() {
        for n in 2..=10 {
            let (mut outs, mut ends) = (vec![], vec![]);
            for seed in 0..6 {
                let mut rng = GameRng(rand::rngs::StdRng::seed_from_u64(seed));
                let mut a = Arena::new(n, &mut rng);
                let total: usize = a.players.iter().map(|p| p.area).sum();
                let mut now = 0.;
                while now < G.info().limit && a.alive() > 1 {
                    now += DT;
                    let mut it = Intents::default();
                    for i in (0..n).filter(|&i| a.players[i].out.is_none()).collect::<Vec<_>>() {
                        it.set(i, a.bot(i, now, 0.35 + 0.6 * i as f32 / n as f32, &mut rng));
                    }
                    a.advance(now, DT, &it);
                    a.events.clear();
                }
                assert_eq!(a.players.iter().map(|p| p.area).sum::<usize>(), total);
                assert!(a.players.iter().all(|p| p.out.is_none_or(|t| t >= TRUCE && p.area == 0)));
                outs.extend(a.players.iter().filter_map(|p| p.out));
                ends.push(now.round() as i32);
            }
            outs.sort_by(f32::total_cmp);
            println!("{n}: вылетов {} из {}, четверти {:?}, концы {ends:?}", outs.len(), n * 6, [1, 2, 3].map(|q| outs[outs.len() * q / 4].round()));
            assert!(outs.len() >= 3);
        }
    }
}
