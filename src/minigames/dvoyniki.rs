//! «Двойники»: прятки в толпе (как Hidden in Plain Sight). По двору бродят одинаковые болванчики, среди них
//! игроки в той же маске. Стукнул настоящего — он выбыл, стукнул болванчика — над тобой «!» на весь двор.
//! Толпа по колокольчику собирается на площадке и понемногу расходится по домам; под конец остаются
//! только настоящие, и все они видны.
//!
//! Двор — в `dvoyniki_town.rs`. Кто где, решает `Yard`, показывает `view` в `dvoyniki_view.rs`.
use super::{Game, kit::End, moves::{SPEED, SPRINT}, playing};
use crate::{
    art::{CHARACTERS, HATS},
    audio::Sfx,
    clay::doll::Blow,
    common::*,
};
use bevy::prelude::*;
use std::sync::Arc;

#[cfg(all(feature = "dvoyniki-bench", target_arch = "wasm32"))]
#[path = "dvoyniki_bench.rs"]
pub(crate) mod bench;
#[path = "dvoyniki_town.rs"]
mod town;
#[path = "dvoyniki_view.rs"]
mod view;
use town::{C, HALF, Kind, Theme, Town};

const G: Game = Game::Dvoyniki;
/// Номера болванчиков в `Critter::player`: с сотни, чтобы не спутать с игроками.
const CROWD_ID: usize = 100;
/// Сколько всего фигур на старте вместе с игроками.
const DOLLS: usize = 28;
const GHOST: f32 = 230.;
/// Первые секунды не стукаемся: дать разойтись.
const PEACE: f32 = 3.;
const REACH: f32 = 18.;
/// Вплотную достаём и того, кто сбоку.
const CLOSE: f32 = 9.;
/// Промах или болванчик: столько не стукнуть. После верного удара бьём сразу.
const HIT_CD: f32 = 1.2;
/// Ошибся: столько над тобой «!».
const EXPOSED: f32 = 5.;
/// И столько от скорости остаётся, пока он горит.
const DOWN: f32 = 2.4;
/// Колокольчик: толпа тянется на одну площадку.
const BELLS: [f32; 3] = [9., 23., 37.];
const GATHER: f32 = 10.;
/// Толпа расходится по домам между этими секундами.
const LEAVE: (f32, f32) = (17., 43.);
/// Все настоящие на виду.
const FINAL: f32 = 50.;
const EPS: f32 = 0.001;

const D: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Направление с клавиатуры, ближайшее к `d`: болванчик ходит ровно так же, как игрок.
fn eight(d: Vec2) -> Vec2 {
    let a = d.abs();
    let s = Vec2::new(d.x.signum(), d.y.signum());
    if a.max_element() < 0.01 {
        Vec2::ZERO
    } else if a.y < a.x * 0.414 {
        Vec2::new(s.x, 0.)
    } else if a.x < a.y * 0.414 {
        Vec2::new(0., s.y)
    } else {
        s * D
    }
}

/// Походка болванчика: от места к месту, там постоял — и дальше. Ею же притворяются боты.
#[derive(Clone, Default)]
struct Walker {
    spot: Option<usize>,
    /// Остановиться, не доходя столько (цена пути): толпа стоит вокруг места, а не в одной точке.
    near: u16,
    wait: f32,
    next: Option<(Vec2, f32)>,
    dir: Vec2,
    /// Свой ряд на дорожке: не ходят след в след.
    lane: Vec2,
    /// На какой по счёту колокольчик уже откликнулся.
    bell: usize,
}

impl Walker {
    fn new(rng: &mut GameRng) -> Self {
        Walker { wait: rng.range(0., 4.), dir: Vec2::X, lane: Vec2::new(rng.int(-2, 3) as f32, rng.int(-2, 3) as f32), ..default() }
    }

    /// Шаг по полю расстояний. `None` — пришли.
    fn follow(&mut self, town: &Town, field: &[u16], near: u16, p: Vec2, now: f32) -> Option<Vec2> {
        if let Some((to, until)) = self.next
            && now < until
            && (to - p).dot(self.dir) > 0.8
        {
            return Some(self.dir);
        }
        self.next = None;
        if town.cost(field, p) <= near {
            return None;
        }
        let to = town::center(town.next(field, p, self.dir)?) + self.lane;
        self.dir = eight(to - p);
        self.next = Some((to, now + 0.8));
        Some(self.dir)
    }

    fn think(&mut self, town: &Town, p: Vec2, now: f32, bell: Option<(usize, usize)>, home: bool, rng: &mut GameRng) -> Vec2 {
        // колокольчик слышат не все сразу, а кто-то и вовсе не идёт
        if let Some((count, lot)) = bell
            && self.bell < count
            && !home
        {
            self.bell = count;
            if rng.chance(0.88) {
                self.spot = pick_spot(town, p, Some(lot), rng);
                self.near = rng.int(0, 26) as u16;
                self.wait = now + rng.range(0.2, 1.8);
                self.next = None;
            }
        }
        if now < self.wait {
            return Vec2::ZERO;
        }
        if home {
            return self.follow(town, &town.home, 0, p, now).unwrap_or_default();
        }
        let Some(spot) = self.spot else {
            // кто пришёл на сбор, топчется там до конца
            let here = bell.map(|b| b.1).filter(|&l| town.lots[l].rect().inflate(3. * C).contains(p));
            self.spot = pick_spot(town, p, here, rng);
            self.near = 0;
            return Vec2::ZERO;
        };
        let fresh = self.next.is_none();
        match self.follow(town, &town.spots[spot].field, self.near, p, now) {
            None => {
                self.spot = None;
                self.wait = now + rng.range(1.2, 5.);
                Vec2::ZERO
            }
            // иногда встаёт посреди дороги: замерший игрок не выдаёт себя сразу
            Some(_) if fresh && rng.chance(0.12) => {
                self.wait = now + rng.range(0.3, 1.4);
                self.next = None;
                Vec2::ZERO
            }
            Some(d) => d,
        }
    }
}

/// Куда теперь: на площадку по колокольчику или к одному из мест, чаще к ближнему.
fn pick_spot(town: &Town, p: Vec2, lot: Option<usize>, rng: &mut GameRng) -> Option<usize> {
    let all: Vec<usize> = (0..town.spots.len()).filter(|&i| lot.is_none() || town.spots[i].lot == lot).collect();
    let (a, b) = (rng.pick(&all)?, rng.pick(&all)?);
    let cost = |i: usize| town.cost(&town.spots[i].field, p);
    Some(if lot.is_none() && cost(b) < cost(a) { b } else { a })
}

/// Фигура в маске: игрок (номера 0..n) или болванчик.
#[derive(Clone, Default)]
struct Doll {
    pos: Vec2,
    face: Vec2,
    moving: bool,
    running: bool,
    down_until: f32,
    /// Ушёл домой или выбыл.
    gone: bool,
    leave_at: f32,
    walker: Walker,
    /// Замахнулся в этом такте — для показа.
    swing: bool,
    trail: Trail,
}

/// То, что есть только у настоящих.
#[derive(Clone, Default)]
struct Real {
    out: Option<f32>,
    found: u32,
    /// Где упал и куда его толкнули.
    fell: Vec2,
    blow: Blow,
    ready: f32,
    paw: DashQueue,
    /// Насколько ведёт себя не как болванчик. Копится у всех одинаково, боты смотрят только на тех, кого видят.
    odd: f32,
    still: f32,
    turned: f32,
    last: Vec2,
    bot: Bot,
}

#[derive(Clone, Default)]
struct Bot {
    prey: Option<(usize, f32)>,
    path: Vec<u16>,
    path_at: f32,
    look_at: f32,
    /// Рука уже занесена: стукнет в этот миг.
    strike_at: Option<f32>,
    /// Промах мимо роли: побежал или застыл.
    slip_at: f32,
    dash_until: f32,
    freeze_until: f32,
}

#[derive(Resource, Clone)]
struct Yard {
    town: Arc<Town>,
    dolls: Vec<Doll>,
    reals: Vec<Real>,
    /// Площадки трёх колокольчиков.
    hot: [usize; 3],
    /// Чушпан и шапка, под которыми все.
    mask: (usize, usize),
    end: End,
}

/// Что случилось за такт — для звуков.
#[derive(Default)]
struct News {
    found: Vec<usize>,
    fooled: Vec<Vec2>,
    swings: Vec<Vec2>,
}

fn sees(a: Vec2, b: Vec2) -> bool {
    let d = (a - b).abs();
    d.x < W * 0.5 && d.y < H * 0.5
}

impl Yard {
    fn new(n: usize, rng: &mut GameRng) -> Self {
        Self::with_count(n, DOLLS, rng)
    }

    fn with_count(n: usize, total: usize, rng: &mut GameRng) -> Self {
        let town = Town::new(rng);
        let mut hot: Vec<usize> = (0..town.lots.len()).collect();
        rng.shuffle(&mut hot);
        // Все начинают у случайных мест вперемешку: по старту игрока не отличить.
        let mut start: Vec<usize> = (0..town.spots.len()).collect();
        rng.shuffle(&mut start);
        let crowd = total.saturating_sub(n);
        let dolls = (0..n + crowd)
            .map(|i| {
                let walker = Walker::new(rng);
                let spot = &town.spots[start[i % start.len()]];
                let k = (i + 1).saturating_sub(n) as f32 / crowd.max(1) as f32;
                Doll {
                    pos: town::center(spot.cell) + walker.lane,
                    face: if spot.left { Vec2::NEG_X } else { Vec2::X },
                    leave_at: LEAVE.0 + (LEAVE.1 - LEAVE.0) * k,
                    walker,
                    ..default()
                }
            })
            .collect();
        let reals = (0..n)
            .map(|_| Real { bot: Bot { slip_at: rng.range(7., 16.), look_at: PEACE + rng.range(3., 8.), ..default() }, ..default() })
            .collect();
        Yard { town: Arc::new(town), dolls, reals, hot: [hot[0], hot[1], hot[2]], mask: (0, 0), end: default() }
    }

    fn alive(&self) -> usize {
        self.reals.iter().filter(|r| r.out.is_none()).count()
    }

    /// Который колокольчик прозвенел и куда зовёт, пока сбор не кончился.
    fn bell(&self, now: f32) -> Option<(usize, usize)> {
        let k = BELLS.iter().rposition(|&t| now + EPS >= t)?;
        (now < BELLS[k] + GATHER).then_some((k + 1, self.hot[k]))
    }

    /// Кого достанет `i`: ближайший перед мордой, вплотную — любой. `lag` — насколько в прошлом он видит других.
    fn target(&self, i: usize, now: f32, lag: u8) -> Option<usize> {
        let me = &self.dolls[i];
        self.dolls
            .iter()
            .enumerate()
            .filter(|&(j, d)| j != i && !d.gone && now >= d.down_until)
            .map(|(j, d)| (j, d.trail.seen(lag, d.pos) - me.pos))
            .filter(|(_, d)| d.length_squared() < REACH * REACH && (d.length_squared() < CLOSE * CLOSE || d.dot(me.face) > 0.))
            .min_by(|a, b| a.1.length_squared().total_cmp(&b.1.length_squared()))
            .map(|(j, _)| j)
    }

    fn result(&self) -> RoundOver {
        let scores: Vec<f32> = self.reals.iter().map(|r| r.out.unwrap_or(1000. + r.found as f32)).collect();
        RoundOver::from_scores(&scores)
    }

    fn advance(&mut self, now: f32, dt: f32, effects: &mut Effects, intents: &Intents, rng: &mut GameRng) -> News {
        let mut news = News::default();
        let n = self.reals.len();
        if now + EPS >= FINAL {
            for i in (0..n).filter(|&i| self.reals[i].out.is_none()) {
                effects.add(i, Effect::Marked, f32::INFINITY);
            }
        }
        let bell = self.bell(now);
        let town = self.town.clone();
        for (i, d) in self.dolls.iter_mut().enumerate() {
            d.swing = false;
            d.trail.record(d.pos);
            let out = i < n && self.reals[i].out.is_some();
            if out {
                // призрак летает сквозь стены
                let mv = intents.get(i).mv;
                d.pos = (d.pos + mv * GHOST * dt).clamp(-HALF, HALF);
                d.moving = mv.length_squared() > 0.04;
                if d.moving {
                    d.face = mv.normalize();
                }
                continue;
            }
            if d.gone || now < d.down_until {
                d.moving = false;
                continue;
            }
            let (mv, run) = if i < n {
                // из глаз и со стиком ходят под любым углом, а болванчик — только на восемь сторон: такого раскусили бы сразу
                let it = intents.get(i);
                (if it.mv.length_squared() > 0.04 { eight(it.mv) } else { Vec2::ZERO }, it.alt_held)
            } else {
                let home = now >= d.leave_at;
                if home && town.cost(&town.home, d.pos) == 0 {
                    d.gone = true;
                    continue;
                }
                (d.walker.think(&town, d.pos, now, bell, home, rng), false)
            };
            let old = d.pos;
            // Восемь направлений стёрли и длину шага — возвращаем её вместе с бегом.
            let pace = effects.of(i).pace_with(if run { SPRINT - 1. } else { 0. });
            d.pos = town.walk(old, mv * SPEED * pace * dt);
            d.moving = old.distance_squared(d.pos) > 0.0001;
            d.running = run && d.moving;
            if mv.length_squared() > 0.04 {
                d.face = mv.normalize();
            }
        }
        self.strikes(now, effects, intents, &mut news);
        for i in 0..n {
            self.watch(i, now, dt, bell, effects.has(i, Effect::Marked));
        }
        news
    }

    /// Все замахи такта сразу: двое могут стукнуть друг друга.
    fn strikes(&mut self, now: f32, effects: &mut Effects, intents: &Intents, news: &mut News) {
        if now < PEACE {
            return;
        }
        let n = self.reals.len();
        let ready: Vec<usize> = (0..n)
            .filter(|&i| {
                let r = &mut self.reals[i];
                r.paw.take(intents.get(i).action, Vec2::ZERO, r.ready - now, r.out.is_some()).is_some()
            })
            .collect();
        // из глаз бьёт туда, куда смотрит; до удара взгляд не видно: болванчики головой не крутят
        for &i in &ready {
            self.dolls[i].face = intents.get(i).facing().unwrap_or(self.dolls[i].face);
        }
        let hits: Vec<(usize, Option<usize>)> = ready
            .into_iter()
            .map(|i| (i, self.target(i, now, intents.get(i).lag)))
            .collect();
        for &(i, target) in &hits {
            if target.is_none_or(|j| j >= n) {
                self.reals[i].ready = now + HIT_CD;
            }
            self.reals[i].odd += 1.6;
            self.dolls[i].swing = true;
            let Some(j) = target else {
                news.swings.push(self.dolls[i].pos);
                continue;
            };
            let toward = self.dolls[j].pos - self.dolls[i].pos;
            self.dolls[i].face = toward.normalize_or(self.dolls[i].face);
            if j >= n {
                self.dolls[j].down_until = now + DOWN;
                effects.add(i, Effect::Marked, EXPOSED);
                effects.add(i, Effect::Slow, EXPOSED);
                news.fooled.push(self.dolls[j].pos);
                continue;
            }
            self.reals[i].found += 1;
            if self.reals[j].out.is_none() {
                self.reals[j].out = Some(now);
                self.reals[j].fell = self.dolls[j].pos;
                self.reals[j].blow = Blow { push: (toward.normalize_or_zero() * 70.).extend(20.), head: true };
                self.dolls[j].gone = true;
                news.found.push(j);
            }
        }
    }

    /// Приметы живого: бежит, машет, дёргается, стоит посреди дороги, не пошёл на колокольчик.
    fn watch(&mut self, i: usize, now: f32, dt: f32, bell: Option<(usize, usize)>, marked: bool) {
        let d = &self.dolls[i];
        let r = &mut self.reals[i];
        r.odd = (r.odd - 0.25 * dt).max(0.);
        if d.running {
            r.odd += 2. * dt;
        }
        let dir = if d.moving { d.face } else { Vec2::ZERO };
        if dir.distance_squared(r.last) > 0.01 {
            if now - r.turned < 0.3 {
                r.odd += 0.3;
            }
            r.turned = now;
            r.last = dir;
        }
        r.still = if d.moving { 0. } else { r.still + dt };
        if r.still > 3. && self.town.spots.iter().all(|s| town::center(s.cell).distance_squared(d.pos) > 26. * 26.) {
            r.odd += 0.8 * dt;
        }
        if let Some((k, lot)) = bell
            && now > BELLS[k - 1] + 7.
            && !self.town.lots[lot].rect().inflate(3. * C).contains(d.pos)
        {
            r.odd += 0.35 * dt;
        }
        if marked {
            r.odd = r.odd.max(6.);
        }
        r.odd = r.odd.min(8.);
    }

    /// Бот: ходит, как болванчик, присматривается, подкрадывается к подозрительному. И сам иногда прокалывается.
    fn bot(&mut self, i: usize, now: f32, skill: f32, effects: &Effects, rng: &mut GameRng) -> Intent {
        if self.reals[i].out.is_some() {
            return Intent::default();
        }
        let town = self.town.clone();
        let p = self.dolls[i].pos;
        let last = now + EPS >= FINAL;
        if now >= self.reals[i].bot.look_at {
            self.reals[i].bot.look_at = now + 0.3 + rng.range(0., 0.3);
            let doubt = if last { 0. } else { 4.4 - skill * 1.6 };
            let seen = (0..self.reals.len())
                .filter(|&j| j != i && self.reals[j].out.is_none() && (last || sees(p, self.dolls[j].pos)))
                .filter(|&j| self.reals[j].odd >= doubt)
                .min_by_key(|&j| self.dolls[j].pos.distance_squared(p).to_bits());
            if self.reals[i].bot.prey.is_none() || last {
                self.reals[i].bot.prey = seen.map(|j| (j, now + 7.));
            }
            // слабый бот хватает первого попавшегося
            if self.reals[i].bot.prey.is_none() && rng.chance((1. - skill) * 0.03) {
                let near: Vec<usize> =
                    (0..self.dolls.len()).filter(|&j| j != i && !self.dolls[j].gone && self.dolls[j].pos.distance_squared(p) < 60. * 60.).collect();
                self.reals[i].bot.prey = rng.pick(&near).map(|j| (j, now + 4.));
            }
        }
        if now >= self.reals[i].bot.slip_at {
            let b = &mut self.reals[i].bot;
            b.slip_at = now + rng.range(8., 18.) * (0.6 + skill);
            if rng.chance(0.55) {
                b.dash_until = now + rng.range(0.5, 1.3);
            } else {
                b.freeze_until = now + rng.range(3., 6.);
            }
        }
        // засветился — удирает и снова прячется
        if effects.has(i, Effect::Marked) && !last {
            let b = &mut self.reals[i].bot;
            b.prey = None;
            b.freeze_until = 0.;
            b.dash_until = b.dash_until.max(now + 0.1);
        }
        if let Some((j, until)) = self.reals[i].bot.prey {
            let lost = self.dolls[j].gone || now >= until || now < self.dolls[j].down_until;
            if !lost {
                return self.hunt(i, j, now, skill, last, effects.has(j, Effect::Marked), rng);
            }
            let b = &mut self.reals[i].bot;
            b.prey = None;
            b.strike_at = None;
            // после погони выжидает: кто спешит, того и находят
            b.look_at = now + if last { 0.2 } else { rng.range(3., 7.) };
            self.dolls[i].walker.next = None;
        }
        if now < self.reals[i].bot.freeze_until {
            return Intent::default();
        }
        let bell = self.bell(now);
        let run = now < self.reals[i].bot.dash_until;
        let mut walker = std::mem::take(&mut self.dolls[i].walker);
        if run {
            walker.wait = walker.wait.min(now);
        }
        let mv = walker.think(&town, p, now, bell, false, rng);
        self.dolls[i].walker = walker;
        Intent { mv, alt_held: run && mv != Vec2::ZERO, ..default() }
    }

    #[allow(clippy::too_many_arguments)]
    fn hunt(&mut self, i: usize, j: usize, now: f32, skill: f32, last: bool, marked: bool, rng: &mut GameRng) -> Intent {
        let (p, q) = (self.dolls[i].pos, self.dolls[j].pos);
        let near = p.distance_squared(q) < (REACH - 4.) * (REACH - 4.);
        let b = &mut self.reals[i].bot;
        let mut action = false;
        if near {
            let at = *b.strike_at.get_or_insert(now + 0.12 + (1. - skill) * rng.range(0.2, 0.7));
            action = now >= at && now >= self.reals[i].ready && now >= PEACE;
        } else {
            b.strike_at = None;
        }
        let b = &mut self.reals[i].bot;
        if now >= b.path_at {
            b.path_at = now + 0.3;
            b.path = self.town.field(&[town::cell(q)]);
            self.dolls[i].walker.next = None;
        }
        let path = std::mem::take(&mut self.reals[i].bot.path);
        let town = self.town.clone();
        // в одной клетке с добычей поле кончилось — прямо на неё
        let mv = match self.dolls[i].walker.follow(&town, &path, 0, p, now) {
            _ if near => eight(q - p),
            Some(d) => d,
            None => eight(q - p),
        };
        self.reals[i].bot.path = path;
        // бежит, только если добыча уже раскрыта: иначе выдаст себя
        let run = !near && (last || self.dolls[j].running || marked && skill > 0.5);
        Intent { mv, action, alt_held: run, ..default() }
    }
}

pub fn plugin(app: &mut App) {
    #[cfg(all(feature = "dvoyniki-bench", target_arch = "wasm32"))]
    bench::install(app);
    view::plugin(app);
    app.add_systems(OnEnter(G), (setup, view::setup).chain())
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, stand).chain().in_set(GameSet::Logic).run_if(playing(G)));
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Yard>();
    view::sim_types(r);
}

fn bots(roster: Res<Roster>, skill: Res<BotSkill>, clock: Res<RoundClock>, mut yard: ResMut<Yard>, effects: Res<Effects>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>) {
    #[cfg(all(feature = "dvoyniki-bench", target_arch = "wasm32"))]
    let _timer = bench::Timer::new("bots");
    if yard.end.over() {
        return;
    }
    for i in roster.ids().filter(|&i| roster.players[i].is_bot) {
        let it = yard.bot(i, clock.elapsed, skill.get(i), &effects, &mut rng);
        intents.set(i, it);
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    (mut effects, intents): (ResMut<Effects>, Res<Intents>),
    roster: Res<Roster>,
    mut yard: ResMut<Yard>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut out: MessageWriter<RoundOver>,
) {
    #[cfg(all(feature = "dvoyniki-bench", target_arch = "wasm32"))]
    let _timer = bench::Timer::new("logic");
    if yard.end.due(&clock) {
        out.write(yard.result());
    }
    if yard.end.over() {
        return;
    }
    let (now, dt) = (clock.elapsed, time.delta_secs().min(0.1));
    let me = roster.me().unwrap_or(0);
    let news = if now + EPS < clock.limit { yard.advance(now, dt, &mut effects, &intents, &mut rng) } else { News::default() };
    let ear = yard.dolls[me].pos;
    if news.found.contains(&me) {
        sfx.write(Sfx::Fail);
    } else if !news.found.is_empty() {
        sfx.write(Sfx::Hit);
    } else if news.fooled.iter().any(|&p| sees(ear, p)) {
        sfx.write(Sfx::Thud);
    } else if news.swings.iter().any(|&p| sees(ear, p)) {
        sfx.write(Sfx::Whoosh);
    }
    if BELLS.iter().any(|&t| now + EPS >= t && now + EPS - dt < t) {
        sfx.write(Sfx::Beep);
    }
    if now + EPS >= FINAL && now + EPS - dt < FINAL {
        sfx.write(Sfx::Go);
    }
    if yard.alive() <= 1 || now + EPS >= clock.limit {
        yard.end.mark(&clock);
    }
}

fn setup(mut commands: Commands, roster: Res<Roster>, mut rng: ResMut<GameRng>) {
    #[cfg(all(feature = "dvoyniki-bench", target_arch = "wasm32"))]
    if let Some(yard) = bench::scenario(roster.len(), &mut rng) {
        commands.insert_resource(yard);
        return;
    }
    let mut yard = Yard::new(roster.len(), &mut rng);
    // маска одна на всех, каждый раунд другая
    yard.mask = (rng.int(0, CHARACTERS.len() as i32) as usize, rng.int(1, HATS.len() as i32) as usize);
    commands.insert_resource(yard);
}

/// Чушпаны встают на свои места. Маска слетает, когда нашли и когда всё кончилось: вместо неё — настоящее лицо.
fn stand(clock: Res<RoundClock>, yard: Res<Yard>, roster: Res<Roster>, mut critters: Query<(&mut Critter, &mut Transform)>) {
    let (now, over) = (clock.elapsed, yard.end.over());
    let me = roster.me().unwrap_or(0);
    for (mut c, mut t) in &mut critters {
        let k = c.player.checked_sub(CROWD_ID).unwrap_or(c.player);
        let real = k.checked_sub(yard.dolls.len());
        let i = real.unwrap_or(k);
        let d = &yard.dolls[i];
        let out = yard.reals.get(i).is_some_and(|r| r.out.is_some());
        let p = if real.is_some() && out { yard.reals[i].fell } else { d.pos };
        (t.translation.x, t.translation.y) = (p.x, p.y);
        if d.moving && d.face.x.abs() > 0.1 {
            c.facing_left = d.face.x < 0.;
        }
        if d.swing && real.is_none() {
            c.shove(d.face);
        }
        c.anim = match real {
            Some(_) if out => Anim::Fail,
            Some(_) if over => Anim::Win,
            Some(_) => Anim::Hidden,
            // свой призрак видит только сам игрок
            None if out && i == me && !over => if d.moving { Anim::Run } else { Anim::Idle },
            None if d.gone || over && i < yard.reals.len() => Anim::Hidden,
            None if now < d.down_until => Anim::Fail,
            None if d.moving && !over => Anim::Run,
            None => Anim::Idle,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    const DT: f32 = 1. / 60.;

    fn rng(seed: u64) -> GameRng {
        GameRng(rand::rngs::StdRng::seed_from_u64(seed))
    }

    /// Раунд одних ботов. Возвращает двор и время конца.
    fn play(n: usize, seed: u64) -> (Yard, f32) {
        let mut rng = rng(seed);
        let mut y = Yard::new(n, &mut rng);
        let (mut intents, mut fx) = (Intents::default(), Effects::new(n));
        let mut now = 0.;
        while now < 60. && y.alive() > 1 {
            now += DT;
            for i in 0..n {
                let it = y.bot(i, now, 0.35 + 0.5 * i as f32 / n as f32, &fx, &mut rng);
                intents.set(i, it);
            }
            fx.step(&mut intents, now, DT);
            y.advance(now, DT, &mut fx, &intents, &mut rng);
        }
        (y, now)
    }

    fn hit(i: usize) -> Intents {
        let mut it = Intents::default();
        it.set(i, Intent { action: true, ..default() });
        it
    }

    #[test]
    fn striking_real_and_fake() {
        let mut rng = rng(1);
        let mut y = Yard::new(3, &mut rng);
        for (k, d) in y.dolls.iter_mut().enumerate() {
            d.gone = k > 3;
        }
        let at = town::center(y.town.spots[0].cell);
        for (k, dx) in [0., 6., 200., 12.].into_iter().enumerate() {
            y.dolls[k].pos = at + Vec2::X * dx;
            y.dolls[k].face = Vec2::X;
        }
        let (mut news, mut fx) = (News::default(), Effects::new(3));
        // первые секунды мирные
        y.strikes(PEACE - 0.1, &mut fx, &hit(0), &mut news);
        assert!(news.found.is_empty() && y.reals[0].ready == 0.);
        // ближний — настоящий: выбыл, «!» нет
        y.strikes(5., &mut fx, &hit(0), &mut news);
        assert_eq!((news.found.as_slice(), y.reals[0].found, y.alive()), (&[1][..], 1, 2));
        assert!(!fx.has(0, Effect::Marked));
        // за верный удар штрафа нет
        assert_eq!(y.reals[0].ready, 0.);
        // болванчик: лежит и встанет, обидчик ждёт, и над ним «!»
        y.strikes(7., &mut fx, &hit(0), &mut news);
        assert_eq!(y.reals[0].ready, 7. + HIT_CD);
        assert_eq!(y.dolls[3].down_until, 7. + DOWN);
        assert_eq!((fx.of(0).secs(Effect::Marked), fx.of(0).secs(Effect::Slow)), (EXPOSED, EXPOSED));
        assert_eq!(y.result().places, [0, 2, 1]);
        // пока горит «!», он ещё и хромает
        let mut step = |fx: &mut Effects, now: f32| {
            y.dolls[0].pos = at;
            let mut go = Intents::default();
            go.set(0, Intent { mv: Vec2::X, ..default() });
            y.advance(now, 0.01, fx, &go, &mut rng);
            y.dolls[0].pos.x - at.x
        };
        let slow = step(&mut fx, 7.1);
        fx.step(&mut Intents::default(), 0., EXPOSED);
        let usual = step(&mut fx, 7. + EXPOSED + 0.1);
        assert!((slow / usual - crate::effects::SLOW).abs() < 0.01, "{slow} {usual}");
        step(&mut fx, FINAL);
        assert!(fx.has(2, Effect::Marked) && !fx.has(2, Effect::Slow) && !fx.has(1, Effect::Marked));
    }

    #[test]
    fn two_can_find_each_other() {
        let mut y = Yard::new(2, &mut rng(4));
        for d in &mut y.dolls[2..] {
            d.gone = true;
        }
        let at = town::center(y.town.spots[0].cell);
        (y.dolls[0].pos, y.dolls[1].pos) = (at, at + Vec2::X * 5.);
        let mut both = hit(0);
        both.set(1, Intent { action: true, ..default() });
        y.strikes(8., &mut Effects::new(2), &both, &mut News::default());
        assert_eq!(y.alive(), 0);
        assert_eq!(y.result().places, [0, 0]);
    }

    #[test]
    fn browser_crowds_walk_the_same_town() {
        let reference = Yard::new(2, &mut rng(42));
        assert_eq!(reference.dolls.len(), 28);
        for bots in [10, 27, 50, 100] {
            let mut rng = rng(42);
            let mut y = Yard::with_count(2, bots + 1, &mut rng);
            let mut fx = Effects::new(2);
            assert_eq!(y.dolls.len(), bots + 1);
            assert_eq!(y.hot, reference.hot);
            assert_eq!(y.town, reference.town);
            let start: Vec<_> = y.dolls.iter().map(|d| d.pos).collect();
            for frame in 1..=600 {
                let now = frame as f32 * DT;
                let mut intents = Intents::default();
                for i in 0..2 {
                    intents.set(i, y.bot(i, now, 0.6, &fx, &mut rng));
                }
                y.advance(now, DT, &mut fx, &intents, &mut rng);
            }
            assert!(y.dolls.iter().all(|d| d.pos.is_finite() && !d.gone));
            assert!(y.dolls[2..].iter().zip(&start[2..]).any(|(d, p)| d.pos != *p));
        }
    }

    #[test]
    fn crowd_gathers_then_goes_home() {
        for seed in 0..12 {
            let mut rng = rng(seed);
            let mut y = Yard::new(2, &mut rng);
            let mut now = 0.;
            let mut came = 0;
            while now < FINAL {
                now += DT;
                y.advance(now, DT, &mut Effects::new(2), &Intents::default(), &mut rng);
                if (now - BELLS[0] - GATHER + 0.5).abs() < DT * 0.5 {
                    let hot = y.town.lots[y.hot[0]].rect().inflate(2.5 * C);
                    came = y.dolls[2..].iter().filter(|d| hot.contains(d.pos)).count();
                }
            }
            assert!(came * 5 > (y.dolls.len() - 2) * 2, "{seed}: на площадку пришли {came}");
            let late = y.dolls[2..].iter().filter(|d| !d.gone).count();
            assert!(late <= 2, "{seed}: к финалу не ушли {late}");
        }
    }

    #[test]
    fn dummies_never_look_alive() {
        // болванчик в роли игрока: по приметам бота его не поймать
        let mut rng = rng(9);
        let mut y = Yard::new(6, &mut rng);
        let (mut now, mut worst) = (0., 0f32);
        let mut intents = Intents::default();
        while now < 45. {
            now += DT;
            let bell = y.bell(now);
            for i in 0..6 {
                let town = y.town.clone();
                let d = &mut y.dolls[i];
                let mv = d.walker.think(&town, d.pos, now, bell, false, &mut rng);
                intents.set(i, Intent { mv, ..default() });
            }
            y.advance(now, DT, &mut Effects::new(6), &intents, &mut rng);
            worst = y.reals.iter().fold(worst, |w, r| w.max(r.odd));
        }
        assert!(worst < 2.6, "болванчик подозрителен на {worst}");
    }

    #[test]
    fn bot_rounds_end_and_repeat() {
        let (mut early, mut total) = (0., 0.);
        for n in [2, 3, 5, 8, 10] {
            for seed in 0..12 {
                let (y, t) = play(n, seed);
                assert_eq!(y.result().places, play(n, seed).0.result().places);
                let outs: Vec<i32> = y.reals.iter().filter_map(|r| r.out).map(|t| t as i32).collect();
                println!("{n} {seed}: {t:.0} с, живых {}, выбыли {outs:?}", y.alive());
                early += outs.iter().filter(|&&t| t < 15).count() as f32;
                total += outs.len() as f32;
                assert!(y.alive() < n, "{n}/{seed}: никого не нашли");
            }
        }
        assert!(early / total < 0.35, "слишком многих находят сразу: {early} из {total}");
    }
}
