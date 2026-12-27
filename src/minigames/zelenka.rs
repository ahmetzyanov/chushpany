//! «Зелёнка». Лопнул пузырёк, кто-то позеленел и заражает касанием. Весь квартал и все чушпаны живут в мировых
//! координатах, свой обзор влияет только на картинку (`view`). Ходьба вдоль стен и взгляд общие со «Стрелкой».
use super::{Game, kit::End, moves::SPEED, paintball, playing};
use crate::{audio::Sfx, common::*};
use bevy::prelude::*;

#[path = "zelenka_view.rs"]
mod view;

const G: Game = Game::Zelenka;
pub(super) const EDGE: Vec2 = Vec2::new(588., 296.);
const TAG_DISTANCE: f32 = 12.;
pub(super) const HALF_BODY: f32 = 8.;
const SIGHT: f32 = 96.;
const SCATTER: f32 = 5.;
/// Сколько первый зелёный ещё стоит столбом.
const HEADSTART: f32 = 1.;
const SIGNALS: [f32; 4] = [12., 24., 36., 42.];
// RoundClock накапливает время в f32. Погрешность меньше десятой доли такта.
const EPS: f32 = 0.001;

// Границы рисунков на листе zelenka-props.webp, включая крыши и колёса.
#[rustfmt::skip]
pub(super) const CELLS: [(u32,u32,u32,u32);16] = [
    (10,72,367,222),(405,54,342,238),(781,26,356,266),(1160,6,368,294),
    (18,359,347,182),(386,349,378,196),(789,350,352,198),(1157,354,375,191),
    (8,606,357,169),(389,604,373,168),(780,619,360,151),(1153,636,381,119),
    (9,856,368,145),(391,838,368,167),(775,881,368,105),(1157,862,377,136)
];

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wall {
    pub(crate) rect: Rect,
    pub(crate) sprite: Rect,
    pub(crate) cell: usize,
    pub(crate) vertical: bool,
}

impl Wall {
    fn new(sprite: Rect, cell: usize, vertical: bool) -> Self {
        // Отступы до корпуса в пикселях исходной ячейки: слева, сверху, справа, снизу.
        // Не упираемся в пустоту рядом с трубой котельной, антеннами или травой.
        #[rustfmt::skip]
        const INSETS: [[u32; 4]; 16] = [
            [13,13,12,11], [14,30,12,7], [11,29,9,4], [23,73,17,9],
            [10,12,10,17], [7,8,8,15], [11,9,11,17], [7,13,8,23],
            [19,11,12,15], [10,26,9,12], [11,29,10,13], [17,43,10,15],
            [9,13,10,9], [12,12,10,10], [8,17,7,11], [13,11,15,20],
        ];
        let [l, t, r, b] = INSETS[cell].map(|v| v as f32);
        let (_, _, w, h) = CELLS[cell];
        let (w, h) = (w as f32, h as f32);
        // При повороте по часовой стрелке низ рисунка становится левым краем.
        let (min, max) =
            if vertical { (Vec2::new(b / h, r / w), Vec2::new(t / h, l / w)) } else { (Vec2::new(l / w, b / h), Vec2::new(r / w, t / h)) };
        let rect = Rect { min: sprite.min + min * sprite.size(), max: sprite.max - max * sprite.size() };
        Self { rect, sprite, cell, vertical }
    }
}

/// Круг в середине, где стартует «Зелёнка» и кончается «Стрелка».
pub(super) const START: Rect = Rect { min: Vec2::new(-101., -74.), max: Vec2::new(101., 74.) };

/// Случайный квартал до забора `edge` (пропорции как у `EDGE`). `clear` — места, где ничего не ставим.
pub(super) fn yard(rng: &mut GameRng, edge: Vec2, clear: &[Rect]) -> Vec<Wall> {
    let k = edge.x / EDGE.x;
    // Построек столько же на единицу площади.
    let count = |n: f32| (n * k * k).round() as i32;
    let along = |v: f32| (v * k) as i32;
    let mut walls = Vec::new();
    let mut groups = Vec::new();
    // Шесть заграждений примыкают к забору, чтобы нельзя было бегать кругами по краю.
    for i in 0..6 {
        let vertical = i < 4;
        let (at, size) = if vertical {
            let x = rng.int(along(125.), along(426.)) as f32 * if i % 2 == 0 { 1. } else { -1. };
            (Vec2::new(x, (edge.y - 45.) * if i < 2 { 1. } else { -1. }), Vec2::new(24., 90.))
        } else {
            (Vec2::new((edge.x - 45.) * if i == 4 { 1. } else { -1. }, rng.int(-along(140.), along(140.) + 1) as f32), Vec2::new(90., 24.))
        };
        let rect = Rect::from_center_size(at, size);
        groups.push(rect);
        walls.push(Wall::new(rect, rng.pick(&[11, 12, 14, 15]).unwrap(), vertical));
    }
    // Целые группы разделены проходом шириной 32. Внутри — П- и Г-образные дворы.
    for i in 0..count(68.) {
        let corner = i < count(11.);
        let vertical = !corner && rng.chance(0.32);
        let cell = if corner {
            rng.pick(&[0, 1, 2, 3, 5, 13]).unwrap()
        } else if vertical {
            rng.pick(&[4, 9, 11, 12, 13, 14, 15]).unwrap()
        } else {
            rng.int(0, 16) as usize
        };
        let width = if corner {
            104
        } else if cell < 4 {
            98
        } else if cell == 4 {
            66
        } else {
            84
        };
        let w = (width * rng.int(83, 128) / 100) as f32;
        let (_, _, sw, sh) = CELLS[cell];
        let h = (w * sh as f32 / sw as f32).round();
        let arm = if corner { rng.pick(&[62., 81., 98.]).unwrap() } else { 0. };
        let size = if vertical { Vec2::new(h, w) } else { Vec2::new(w, h + arm) };
        for _ in 0..95 {
            let limit = (edge - Vec2::splat(32.) - size * 0.5).as_ivec2();
            let at = Vec2::new(rng.int(-limit.x, limit.x + 1) as f32, rng.int(-limit.y, limit.y + 1) as f32);
            let group = Rect::from_center_size(at, size);
            if clear.iter().any(|c| !c.intersect(group).is_empty()) || groups.iter().any(|b| !b.inflate(32.).intersect(group).is_empty()) {
                continue;
            }
            groups.push(group);
            if !corner {
                walls.push(Wall::new(group, cell, vertical));
                break;
            }
            let sign = if rng.chance(0.5) { 1. } else { -1. };
            let rect = Rect::from_center_size(at + Vec2::Y * sign * arm * 0.5, Vec2::new(w, h));
            let base = Wall::new(rect, cell, false);
            // Доводим боковые стенки до корпуса, в том числе со стороны крыши.
            let joint = if sign > 0. { base.rect.min.y } else { base.rect.max.y };
            walls.push(base);
            let side = if rng.chance(0.5) { 1. } else { -1. };
            for dx in [side, -side] {
                let end = at.y - sign * size.y * 0.5;
                let mid = Vec2::new(at.x + dx * (w - 23.) * 0.5, (joint + end) * 0.5);
                let rect = Rect::from_center_size(mid, Vec2::new(23., (joint - end).abs()));
                walls.push(Wall::new(rect, rng.pick(&[9, 12, 13, 15]).unwrap(), true));
                if i >= count(4.) {
                    break;
                }
            }
            break;
        }
    }
    walls
}

// Доли отрезка до ближнего и дальнего края первого препятствия.
// Взгляд останавливается у ближнего края, тень начинается за дальним.
pub(super) fn ray(walls: &[Wall], from: Vec2, delta: Vec2, pad: f32) -> (f32, f32) {
    let inv = Vec2::new(if delta.x == 0. { 1e8 } else { delta.x.recip() }, if delta.y == 0. { 1e8 } else { delta.y.recip() });
    let mut hit = (1., 1.);
    for b in walls {
        let a = (b.rect.min - pad - from) * inv;
        let z = (b.rect.max + pad - from) * inv;
        let near = a.min(z).max_element().max(0.);
        let far = a.max(z).min_element();
        if near < hit.0 && near < far {
            hit = (near, far.min(1.));
        }
    }
    hit
}

fn sees(walls: &[Wall], from: Vec2, to: Vec2) -> bool {
    from.distance_squared(to) <= SIGHT * SIGHT && ray(walls, from, to - from, 0.).0 == 1.
}

pub(super) fn walk(walls: &[Wall], edge: Vec2, mut p: Vec2, delta: Vec2) -> Vec2 {
    // Раздельно по осям: вдоль стены скользим, поперёк останавливаемся у самой грани.
    for axis in 0..2 {
        let other = 1 - axis;
        let limit = edge[axis] - HALF_BODY;
        let mut next = (p[axis] + delta[axis]).clamp(-limit, limit);
        for wall in walls {
            let b = wall.rect.inflate(HALF_BODY);
            if p[other] <= b.min[other] || p[other] >= b.max[other] {
                continue;
            }
            if p[axis] <= b.min[axis] {
                next = next.min(b.min[axis]);
            } else if p[axis] >= b.max[axis] {
                next = next.max(b.max[axis]);
            }
        }
        p[axis] = next;
    }
    p
}

/// Куда свернуть: свободное направление из восьми, ближайшее к `goal` и к прежнему ходу.
pub(super) fn steer(walls: &[Wall], edge: Vec2, pos: Vec2, dir: Vec2, goal: Vec2) -> Vec2 {
    let score = |d: Vec2| {
        let end = walk(walls, edge, pos, d * 45.);
        let space = ((end - pos).dot(d) / 45.).min(ray(walls, pos, d * 45., HALF_BODY - 0.01).0);
        space * 3. + d.dot(goal) + 0.3 * d.dot(dir)
    };
    DIRS.into_iter().map(|d| (d, score(d))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0
}

#[derive(Clone, Default)]
struct Runner {
    pos: Vec2,
    dir: Vec2,
    /// Куда бежал последним: туда и смотрит.
    face: Vec2,
    moving: bool,
    zombie: bool,
    /// Сколько он уже зелёный: краска растекается не сразу.
    sick: f32,
    tags: u32,
    hint: Vec2,
    hint_until: f32,
    think_at: f32,
    memory: Option<(Vec2, f32)>,
    trail: Trail,
}

impl Runner {
    fn infect(&mut self) {
        self.zombie = true;
        self.moving = false;
        self.memory = None;
        self.think_at = 0.;
    }
}

#[derive(Resource, Clone)]
struct Arena {
    walls: Vec<Wall>,
    /// Из чего сложены стены: то же, что видно.
    things: Vec<paintball::Thing>,
    players: Vec<Runner>,
    next_signal: usize,
    end: End,
}

// Фиксированные направления без платформенных sin/cos в сетевой симуляции.
const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
const DIRS: [Vec2; 8] = [Vec2::X, Vec2::new(D, D), Vec2::Y, Vec2::new(-D, D), Vec2::NEG_X, Vec2::new(-D, -D), Vec2::NEG_Y, Vec2::new(D, -D)];

impl Arena {
    fn new(n: usize, rng: &mut GameRng) -> Self {
        let players = (0..n)
            .map(|i| {
                let dir = if i < 8 { DIRS[i * 8 / n.min(8)] } else { Vec2::new(0.9238795, 0.38268343) * if i == 8 { 1. } else { -1. } };
                Runner { pos: dir * 34., dir, face: dir, ..default() }
            })
            .collect();
        let mut walls = yard(rng, EDGE, &[START]);
        let things = walls.iter_mut().flat_map(paintball::build).collect();
        Self { walls, things, players, next_signal: 0, end: default() }
    }

    fn clean(&self) -> usize {
        self.players.iter().filter(|p| !p.zombie).count()
    }

    /// Уцелел; а если позеленели все — заразил больше всех.
    fn wins(&self, i: usize) -> bool {
        let (p, most) = (&self.players[i], self.players.iter().map(|p| p.tags).max());
        !p.zombie || self.clean() == 0 && Some(p.tags) == most
    }

    fn result(&self) -> RoundOver {
        let scores: Vec<_> = self.players.iter().map(|p| if p.zombie { p.tags as f32 } else { self.players.len() as f32 }).collect();
        RoundOver::from_scores(&scores)
    }

    fn signal(&mut self, now: f32) {
        self.next_signal += 1;
        for i in 0..self.players.len() {
            let p = &self.players[i];
            if !p.zombie {
                continue;
            }
            let nearest = self.players.iter().filter(|q| !q.zombie).min_by_key(|q| q.pos.distance_squared(p.pos).to_bits());
            if let Some(q) = nearest {
                let delta = q.pos - p.pos;
                let dir = DIRS.into_iter().max_by(|a, b| a.dot(delta).total_cmp(&b.dot(delta))).unwrap();
                self.players[i].hint = dir;
                self.players[i].hint_until = now + 0.8;
            }
        }
    }

    fn advance(&mut self, now: f32, dt: f32, effects: &mut Effects, intents: &Intents, rng: &mut GameRng) {
        if now + EPS >= SCATTER && self.players.iter().all(|p| !p.zombie) {
            let first = rng.int(0, self.players.len() as i32) as usize;
            self.players[first].infect();
            effects.add(first, Effect::Stun, HEADSTART);
        }
        if SIGNALS.get(self.next_signal).is_some_and(|&at| now + EPS >= at) {
            self.signal(now);
        }
        for (i, p) in self.players.iter_mut().enumerate() {
            p.trail.record(p.pos);
            p.sick += if p.zombie { dt } else { 0. };
            if effects.has(i, Effect::Stun) {
                continue;
            }
            let speed = SPEED * if p.zombie { effects.of(i).extra(0.15) } else { 1. };
            let old = p.pos;
            p.pos = walk(&self.walls, EDGE, old, intents.get(i).mv * speed * dt);
            p.moving = old.distance_squared(p.pos) > 0.0001;
            p.face = intents.get(i).mv.try_normalize().unwrap_or(p.face);
        }
        for i in 0..self.players.len() {
            let p = &self.players[i];
            if p.zombie {
                continue;
            }
            // min_by_key оставляет первый слот при равных дистанциях.
            let hunter = self
                .players
                .iter()
                .enumerate()
                // фора не зависит от того, взял ли первого стан: он мог быть в домике
                .filter(|&(j, q)| q.zombie && !effects.has(j, Effect::Stun) && now + EPS >= SCATTER + HEADSTART)
                .map(|(j, q)| (j, q.pos.distance_squared(p.trail.seen(intents.get(j).lag, p.pos))))
                .filter(|&(j, d)| d <= TAG_DISTANCE * TAG_DISTANCE && sees(&self.walls, self.players[j].pos, p.pos))
                .min_by_key(|&(_, d)| d.to_bits());
            if let Some((j, _)) = hunter {
                self.players[j].tags += 1;
                self.players[i].infect();
                effects.add(i, Effect::Stun, 0.6);
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    view::plugin(app);
    app.add_systems(OnEnter(G), (setup, view::setup).chain())
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, stand).chain().in_set(GameSet::Logic).run_if(playing(G)));
}

fn setup(mut commands: Commands, roster: Res<Roster>, mut rng: ResMut<GameRng>) {
    commands.insert_resource(Arena::new(roster.len(), &mut rng));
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
    let now = clock.elapsed;
    let Arena { walls, players, .. } = &mut *arena;
    for i in roster.ids().filter(|&i| roster.players[i].is_bot) {
        let p = &players[i];
        if now >= p.think_at {
            let enemy = players
                .iter()
                .filter(|q| q.zombie != p.zombie && sees(walls, p.pos, q.pos))
                .min_by_key(|q| q.pos.distance_squared(p.pos).to_bits())
                .map(|q| q.pos);
            let p = &mut players[i];
            p.think_at = now + 0.2 - skill.get(i) * 0.13;
            if let Some(pos) = enemy {
                p.memory = Some((pos, now + 0.85))
            }
            let goal = if let Some((pos, _)) = p.memory.filter(|&(_, t)| t > now) {
                (pos - p.pos).normalize_or_zero() * if p.zombie { 1. } else { -1. }
            } else if now < p.hint_until {
                p.hint
            } else {
                p.dir + p.dir.perp() * rng.range(-0.55, 0.55)
            };
            // На прямой догоняем точно. У стен выбираем свободный поворот.
            p.dir = if p.zombie && enemy.is_some_and(|q| ray(walls, p.pos, q - p.pos, HALF_BODY - 0.01).0 == 1.) {
                goal
            } else {
                steer(walls, EDGE, p.pos, p.dir, goal)
            };
        }
        intents.set(i, Intent { mv: players[i].dir, ..default() });
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    (mut effects, intents): (ResMut<Effects>, Res<Intents>),
    mut arena: ResMut<Arena>,
    mut rng: ResMut<GameRng>,
    roster: Res<Roster>,
    mut sfx: MessageWriter<Sfx>,
    mut out: MessageWriter<RoundOver>,
) {
    if arena.end.due(&clock) {
        out.write(arena.result());
    }
    if arena.end.over() {
        return;
    }
    let me = roster.me().unwrap_or(0);
    let was_zombie = arena.players[me].zombie;
    let first = arena.clean() == arena.players.len();
    let signal = arena.next_signal;
    if clock.elapsed + EPS < clock.limit {
        arena.advance(clock.elapsed, time.delta_secs().min(0.1), &mut effects, &intents, &mut rng);
    }
    let clean = arena.clean();
    let p = &arena.players[me];
    if !was_zombie && p.zombie {
        sfx.write(Sfx::Splat);
    } else if first && clean < arena.players.len() {
        sfx.write(Sfx::Go);
    } else if signal != arena.next_signal && p.zombie {
        sfx.write(Sfx::Whoosh);
    }
    if clean == 0 || clock.elapsed + EPS >= clock.limit {
        arena.end.mark(&clock);
    }
}

/// Чушпаны встают на свои места; кого я не вижу, того не видно. После звонка свет горит везде.
fn stand(roster: Res<Roster>, effects: Res<Effects>, arena: Res<Arena>, mut critters: Query<(&mut Critter, &mut Transform)>) {
    let mine = arena.players[roster.me().unwrap_or(0)].pos;
    let over = arena.end.over();
    for (mut c, mut t) in &mut critters {
        let p = &arena.players[c.player];
        if p.moving && p.pos.x != t.translation.x {
            c.facing_left = p.pos.x < t.translation.x;
        }
        (t.translation.x, t.translation.y) = (p.pos.x, p.pos.y);
        c.anim = if !over && p.pos != mine && !sees(&arena.walls, mine, p.pos) {
            Anim::Hidden
        } else if over {
            if arena.wins(c.player) { Anim::Win } else { Anim::Idle }
        } else if effects.has(c.player, Effect::Stun) {
            Anim::Fail
        } else if p.moving {
            Anim::Run
        } else {
            Anim::Idle
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn rng(seed: u64) -> GameRng {
        GameRng(rand::rngs::StdRng::seed_from_u64(seed))
    }

    #[test]
    fn yards_are_reproducible_and_start_is_clear() {
        assert_ne!(yard(&mut rng(1), EDGE, &[START]), yard(&mut rng(2), EDGE, &[START]));
        for seed in 0..32 {
            let a = Arena::new(10, &mut rng(seed));
            let drawn = yard(&mut rng(seed), EDGE, &[START]);
            assert!(a.walls.len() == drawn.len() && a.walls.iter().zip(&drawn).all(|(a, b)| a.rect.center().abs_diff_eq(b.rect.center(), EPS) && a.rect.size().cmple(b.rect.size() + EPS).all()));
            assert!(a.walls.len() > 20);
            for w in &a.walls {
                assert!(w.rect.min.cmpge(-EDGE).all() && w.rect.max.cmple(EDGE).all());
                assert!(!w.rect.inflate(52.).contains(Vec2::ZERO));
            }
            for (i, p) in a.players.iter().enumerate() {
                assert!(a.players[..i].iter().all(|q| p.pos.distance(q.pos) > TAG_DISTANCE));
            }
        }
    }

    #[test]
    fn body_stops_at_painted_edges_from_all_four_sides() {
        // Бетонная стенка с полями 9/13/10/9 на листе 368×145.
        for (size, min, max) in
            [(Vec2::new(368., 145.), Vec2::new(9., 9.), Vec2::new(358., 132.)), (Vec2::new(145., 368.), Vec2::new(9., 10.), Vec2::new(132., 359.))]
        {
            let sprite = Rect::from_center_size(Vec2::ZERO, size);
            let wall = Wall::new(sprite, 12, size.y > size.x);
            assert!(wall.rect.min.abs_diff_eq(sprite.min + min, EPS));
            assert!(wall.rect.max.abs_diff_eq(sprite.min + max, EPS));
            for dir in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                let from = dir * 240.;
                let stop = walk(std::slice::from_ref(&wall), EDGE, from, -from);
                let edge = dir.abs() * if dir.max_element() > 0. { wall.rect.max } else { wall.rect.min };
                assert!((stop - dir * HALF_BODY).abs_diff_eq(edge, EPS));
            }
        }
    }

    #[test]
    fn wall_blocks_sight_but_receives_light_and_allows_sliding() {
        let rect = Rect::new(20., -15., 40., 15.);
        let walls = [Wall { rect, sprite: rect, cell: 0, vertical: false }];
        let origin = Vec2::ZERO;
        assert_eq!(ray(&walls, origin, Vec2::X * 80., 0.), (0.25, 0.5));
        assert!(!sees(&walls, origin, Vec2::X * 70.));
        assert!(sees(&walls, origin, Vec2::Y * SIGHT));
        assert!(!sees(&walls, origin, Vec2::Y * (SIGHT + 1.)));
        assert_eq!(walk(&walls, EDGE, origin, Vec2::new(100., 10.)), Vec2::new(12., 10.));
        for dir in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let edge = dir * (EDGE - HALF_BODY);
            assert_eq!(walk(&[], EDGE, origin, dir * 1000.), edge);
            assert_eq!(walk(&[], EDGE, edge, dir), edge);
        }
    }

    #[test]
    fn first_turns_at_tick_300_then_waits_one_second() {
        let mut rng = rng(1);
        let mut a = Arena::new(8, &mut rng);
        let (mut now, mut fx) = (0., Effects::new(8));
        for tick in 1..=360 {
            now += 1. / 60.;
            for p in &mut a.players {
                p.pos = Vec2::ZERO
            }
            fx.step(&mut Intents::default(), now, 1. / 60.);
            a.advance(now, 1. / 60., &mut fx, &Intents::default(), &mut rng);
            assert_eq!(
                a.clean(),
                match tick {
                    1..300 => 8,
                    300..360 => 7,
                    _ => 0,
                }
            );
        }
        assert_eq!(a.players.iter().filter(|p| p.tags == 7).count(), 1);
    }

    #[test]
    fn simultaneous_touches_and_secondary_freeze() {
        let mut rng = rng(5);
        let mut a = Arena::new(4, &mut rng);
        for (p, x) in a.players.iter_mut().zip([-10., 10., 0., 0.]) {
            p.pos.x = x;
            p.pos.y = 0.;
        }
        a.players[3].pos.y = 11.;
        a.players[0].infect();
        a.players[1].infect();
        let mut fx = Effects::new(4);
        let mut step = |a: &mut Arena, t, dt| {
            fx.step(&mut Intents::default(), t, dt);
            a.advance(t, 0., &mut fx, &Intents::default(), &mut rng);
        };
        step(&mut a, 8., 0.);
        assert_eq!(a.players[0].tags, 1);
        assert_eq!(a.result().places, [1, 2, 2, 0]);
        step(&mut a, 8.59, 0.59);
        assert_eq!(a.clean(), 1);
        step(&mut a, 8.6, 0.01);
        assert_eq!(a.clean(), 0);
        assert_eq!(a.result().places, [0, 2, 0, 2]);
    }

    #[test]
    fn four_short_hints_only_for_zombies() {
        let mut rng = rng(2);
        let mut a = Arena::new(2, &mut rng);
        a.players[0].infect();
        let mut times = vec![];
        let mut now = 0.;
        for tick in 1..2700 {
            now += 1. / 60.;
            let prev = a.players[0].hint_until;
            a.advance(now, 1. / 60., &mut Effects::new(2), &Intents::default(), &mut rng);
            if a.players[0].hint_until != prev {
                assert_eq!(a.players[0].hint, Vec2::NEG_X);
                assert_eq!(a.players[0].hint_until, now + 0.8);
                times.push(tick);
            }
            assert_eq!(a.players[1].hint_until, 0.);
        }
        assert_eq!(times, [720, 1440, 2160, 2520]);
    }
}
