//! «Зелёнка». Весь квартал и все чушпаны живут в мировых координатах.
//! Свой обзор и камера влияют только на картинку.
//! Двор, взгляд, камера и туман общие с «Пейнтболом».
use super::{Game, kit::End, playing};
use crate::{audio::Sfx, common::*, flow::HudLine};
use bevy::prelude::*;

const G: Game = Game::Zelenka;
pub(super) const EDGE: Vec2 = Vec2::new(588., 296.);
const TAG_DISTANCE: f32 = 12.;
// В симуляции — центр тела. У общего спрайта точка привязки находится у лап.
pub(super) const HALF_BODY: f32 = 8.;
pub(super) const FEET: Vec2 = Vec2::new(0., -HALF_BODY);
const SIGHT: f32 = 96.;
const SCATTER: f32 = 5.;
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
pub(super) struct Wall {
    pub(super) rect: Rect,
    sprite: Rect,
    cell: usize,
    vertical: bool,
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

/// Круг в середине, где стартует «Зелёнка» и кончается «Пейнтбол».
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
    visible(walls, from, to, SIGHT)
}

pub(super) fn visible(walls: &[Wall], from: Vec2, to: Vec2, sight: f32) -> bool {
    from.distance_squared(to) <= sight * sight && ray(walls, from, to - from, 0.).0 == 1.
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

/// Игра в тумане: по ней рисуются камера и обзор.
pub(super) trait Foggy: Resource {
    const SIGHT: f32;
    /// Забор: полуразмер двора.
    const EDGE: Vec2;
    fn walls(&self) -> &[Wall];
    /// Чьими глазами смотрит игрок `me`.
    fn eye(&self, me: usize) -> usize {
        me
    }
}

#[derive(Clone, Default)]
struct Runner {
    pos: Vec2,
    dir: Vec2,
    moving: bool,
    zombie: bool,
    frozen_until: f32,
    tags: u32,
    hint: Vec2,
    hint_until: f32,
    think_at: f32,
    memory: Option<(Vec2, f32)>,
    trail: Trail,
}

impl Runner {
    fn infect(&mut self, until: f32) {
        self.zombie = true;
        self.frozen_until = until;
        self.moving = false;
        self.memory = None;
        self.think_at = 0.;
    }
}

#[derive(Resource, Clone)]
struct Arena {
    walls: Vec<Wall>,
    players: Vec<Runner>,
    next_signal: usize,
    end: End,
}

// Фиксированные направления без платформенных sin/cos в сетевой симуляции.
const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
const DIRS: [Vec2; 8] = [Vec2::X, Vec2::new(D, D), Vec2::Y, Vec2::new(-D, D), Vec2::NEG_X, Vec2::new(-D, -D), Vec2::NEG_Y, Vec2::new(D, -D)];

impl Foggy for Arena {
    const SIGHT: f32 = SIGHT;
    const EDGE: Vec2 = EDGE;
    fn walls(&self) -> &[Wall] {
        &self.walls
    }
}

impl Arena {
    fn new(n: usize, rng: &mut GameRng) -> Self {
        let players = (0..n)
            .map(|i| {
                let dir = if i < 8 { DIRS[i * 8 / n.min(8)] } else { Vec2::new(0.9238795, 0.38268343) * if i == 8 { 1. } else { -1. } };
                Runner { pos: dir * 34., dir, ..default() }
            })
            .collect();
        Self { walls: yard(rng, EDGE, &[START]), players, next_signal: 0, end: default() }
    }

    fn clean(&self) -> usize {
        self.players.iter().filter(|p| !p.zombie).count()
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

    fn advance(&mut self, now: f32, dt: f32, intents: &Intents, rng: &mut GameRng) {
        if now + EPS >= SCATTER && self.players.iter().all(|p| !p.zombie) {
            let first = rng.int(0, self.players.len() as i32) as usize;
            self.players[first].infect(SCATTER + 1.);
        }
        if SIGNALS.get(self.next_signal).is_some_and(|&at| now + EPS >= at) {
            self.signal(now);
        }
        for (i, p) in self.players.iter_mut().enumerate() {
            p.trail.record(p.pos);
            if now + EPS < p.frozen_until {
                continue;
            }
            let speed = if p.zombie { 115. } else { 100. };
            let old = p.pos;
            p.pos = walk(&self.walls, EDGE, old, intents.get(i).mv * speed * dt);
            p.moving = old.distance_squared(p.pos) > 0.0001;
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
                .filter(|(_, q)| q.zombie && q.frozen_until <= now + EPS)
                .map(|(j, q)| (j, q.pos.distance_squared(p.trail.seen(intents.get(j).lag, p.pos))))
                .filter(|&(j, d)| d <= TAG_DISTANCE * TAG_DISTANCE && sees(&self.walls, self.players[j].pos, p.pos))
                .min_by_key(|&(_, d)| d.to_bits());
            if let Some((j, _)) = hunter {
                self.players[j].tags += 1;
                self.players[i].infect(now + 0.6);
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), view::setup)
        .add_systems(OnExit(G), view::cleanup::<Arena>)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, view::display).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(EachFrame, view::camera::<Arena>.run_if(super::on_screen(G)));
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
    intents: Res<Intents>,
    mut arena: ResMut<Arena>,
    mut rng: ResMut<GameRng>,
    roster: Res<Roster>,
    mut hud: ResMut<HudLine>,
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
        arena.advance(clock.elapsed, time.delta_secs().min(0.1), &intents, &mut rng);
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
    hud.0 = if p.zombie { format!("Зомби · Заразил {} · Чистых {clean}", p.tags) } else { format!("Чистых {clean}") };
    if clean == 0 || clock.elapsed + EPS >= clock.limit {
        arena.end.mark(&clock);
    }
}

pub(super) mod view {
    use super::*;
    use crate::{
        art::{self, Art, ArtLoader},
        palette, ui,
    };
    use bevy::image::ImageSampler;
    use std::f32::consts::{FRAC_PI_2, TAU};

    const LIME: Color = Color::srgb(0.69, 1., 0.28);
    const MAP: Vec2 = Vec2::new(1280., 720.);
    const SCREEN: Vec2 = Vec2::new(W, H);

    #[derive(Component, Clone)]
    pub(in crate::minigames) struct Fog;
    #[derive(Component, Clone)]
    pub(in crate::minigames) struct Reflection(Vec2);
    #[derive(Component, Clone)]
    pub(super) struct Banner;
    #[derive(Component, Clone)]
    pub(super) struct Mark(usize);
    #[derive(Component, Clone)]
    pub(super) struct Signal;

    pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
        r.comp::<Fog>();
        r.comp::<Reflection>();
        r.comp::<Banner>();
        r.comp::<Mark>();
        r.comp::<Signal>();
    }

    fn disc(images: &mut Assets<Image>, n: u32, alpha: impl Fn(f32) -> f32) -> Handle<Image> {
        let mut data = Vec::with_capacity((n * n * 4) as usize);
        for y in 0..n {
            for x in 0..n {
                let d = (Vec2::new(x as f32, y as f32) + 0.5) * (2. / n as f32) - Vec2::ONE;
                data.extend([255, 255, 255, (255. * alpha(d.length())) as u8]);
            }
        }
        let mut image = art::rgba_image(n, n, data);
        image.sampler = ImageSampler::linear();
        images.add(image)
    }

    fn soft(glow: &Handle<Image>, color: Color, size: Vec2) -> Sprite {
        Sprite { image: glow.clone(), color, custom_size: Some(size), ..default() }
    }

    fn icon(art: &Art, icon: ui::Icon, color: Color) -> Sprite {
        Sprite {
            image: art.icons.clone(),
            texture_atlas: Some(TextureAtlas { layout: art.icons_grid.clone(), index: icon as usize }),
            color,
            custom_size: Some(Vec2::splat(10.)),
            ..default()
        }
    }

    pub(in crate::minigames) fn scenery(commands: &mut Commands, game: Game, ld: &mut ArtLoader, images: &mut Assets<Image>, edge: Vec2, walls: &[Wall]) -> Handle<Image> {
        let scope = DespawnOnExit(game);
        let glow = &disc(images, 128, |r| (1. - r * r).max(0.).powi(4));
        commands.spawn((Sprite { image: ld.map(G.info().key), custom_size: Some(MAP * (edge.x / EDGE.x)), ..default() }, scope.clone()));
        // Общий фон даёт окна и фонари по краям. Для асфальта вблизи — шесть
        // отражённых участков одной текстуры, почти пиксель в пиксель при 720p.
        let asphalt = ld.load("zelenka-asphalt.webp", false);
        let tile = edge * Vec2::new(2. / 3., 1.);
        for x in -1..=1 {
            for y in [-0.5, 0.5] {
                let sprite = Sprite {
                    image: asphalt.clone(),
                    custom_size: Some(tile),
                    flip_x: x != 0,
                    flip_y: y < 0.,
                    color: Color::WHITE.with_alpha(0.82),
                    ..default()
                };
                commands.spawn((sprite, Transform::from_xyz(x as f32 * tile.x, y * tile.y, 0.05), scope.clone()));
            }
        }
        let chalk = disc(images, 432, |r| (1. - ((54. * r - 52.).abs() - 0.65) * 4.).clamp(0., 1.));
        commands.spawn((
            Sprite { image: chalk, custom_size: Some(Vec2::splat(108.)), color: palette::CREAM.with_alpha(0.27), ..default() },
            Transform::from_xyz(0., 0., 0.1),
            scope.clone(),
        ));
        commands.spawn((Sprite::from_color(palette::CREAM.with_alpha(0.36), Vec2::new(208., 1.5)), Transform::from_xyz(0., 0., 0.1), scope.clone()));
        for normal in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let length = (normal.perp().abs().dot(edge) * 2.) as u32 + 16;
            // При тройном разрешении даже длинный бордюр укладывается в 4096 пикселей.
            let mut bytes = Vec::with_capacity(length as usize * 3 * 24 * 4);
            for y in 0..24 {
                for x in 0..length * 3 {
                    let rgb = if y >= 21 {
                        [255, 218, 133]
                    } else if y >= 3 && (x + y) % 42 < 18 {
                        [212, 154, 68]
                    } else {
                        [10, 18, 20]
                    };
                    bytes.extend([rgb[0], rgb[1], rgb[2], 255]);
                }
            }
            let angle = normal.to_angle() - FRAC_PI_2;
            let mut curb = art::rgba_image(length * 3, 24, bytes);
            curb.sampler = ImageSampler::linear();
            commands.spawn((
                Sprite { image: images.add(curb), custom_size: Some(Vec2::new(length as f32, 8.)), ..default() },
                Transform::from_translation((normal * (edge + 4.)).extend(2.)).with_rotation(Quat::from_rotation_z(angle)),
                scope.clone(),
            ));
            commands.spawn((
                Reflection(normal),
                soft(glow, palette::LAMP, Vec2::new(85., 8.)),
                Transform::from_rotation(Quat::from_rotation_z(angle)),
                scope.clone(),
            ));
        }
        let atlas = ld.load("zelenka-props.webp", true);
        for b in walls {
            let pos = b.sprite.center();
            let size = b.sprite.size();
            let (x, y, w, h) = CELLS[b.cell];
            let sprite = Sprite {
                image: atlas.clone(),
                rect: Some(Rect::new(x as f32, y as f32, (x + w) as f32, (y + h) as f32)),
                custom_size: Some(if b.vertical { Vec2::new(size.y, size.x) } else { size }),
                ..default()
            };
            let angle = if b.vertical { -FRAC_PI_2 } else { 0. };
            if matches!(b.cell, 1 | 3) {
                commands.spawn((
                    soft(glow, Color::srgba(1., 0.55, 0.07, 0.53), Vec2::new(178., 138.)),
                    Transform::from_xyz(pos.x, b.rect.min.y, 0.4),
                    scope.clone(),
                ));
            }
            commands.spawn((soft(glow, Color::BLACK.with_alpha(0.86), size * 1.45), Transform::from_xyz(pos.x, pos.y - 5., 1.), scope.clone()));
            commands.spawn((sprite, Transform::from_translation(pos.extend(3.)).with_rotation(Quat::from_rotation_z(angle)), scope.clone()));
        }
        let mut fog = art::rgba_image(160, 90, vec![0; 160 * 90 * 4]);
        fog.sampler = ImageSampler::linear();
        commands.spawn((Fog, Sprite { image: images.add(fog), custom_size: Some(SCREEN), ..default() }, Transform::from_xyz(0., 0., 5.), scope));
        glow.clone()
    }

    pub(super) fn setup(
        mut commands: Commands,
        roster: Res<Roster>,
        art: Res<Art>,
        mut ld: ResMut<ArtLoader>,
        mut images: ResMut<Assets<Image>>,
        mut rng: ResMut<GameRng>,
    ) {
        let arena = Arena::new(roster.len(), &mut rng);
        let glow = scenery(&mut commands, G, &mut ld, &mut images, EDGE, &arena.walls);
        let me = roster.me().unwrap_or(0);
        for (i, p) in arena.players.iter().enumerate() {
            let e = spawn_critter(&mut commands, &art, &roster, i, p.pos + FEET);
            commands.entity(e).insert(DespawnOnExit(G)).with_children(|c| {
                c.spawn((Mark(i), soft(&glow, LIME.with_alpha(0.43), Vec2::new(51., 48.)), Transform::from_xyz(0., 8., -3.), Visibility::Hidden));
                c.spawn((
                    Mark(i),
                    icon(&art, ui::Icon::Skull, LIME),
                    Transform::from_xyz(if i == me { 12. } else { 0. }, 24., 2.),
                    Visibility::Hidden,
                ));
                if i == me {
                    c.spawn((Signal, icon(&art, ui::Icon::Next, palette::LAMP), Transform::default(), Visibility::Hidden));
                }
            });
        }
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(76.),
                    width: Val::Percent(100.),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                DespawnOnExit(G),
            ))
            .with_child((Banner, ui::hud_title("", 42., palette::LAMP)));
        commands.insert_resource(arena);
    }

    pub(in crate::minigames) fn cleanup<A: Foggy>(mut commands: Commands, mut cameras: Query<&mut Transform, With<Camera2d>>) {
        for mut t in &mut cameras {
            t.translation.x = 0.;
            t.translation.y = 0.;
        }
        commands.remove_resource::<A>();
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn display(
        clock: Res<RoundClock>,
        arena: Res<Arena>,
        roster: Res<Roster>,
        mut critters: Query<(&mut Critter, &mut Transform)>,
        mut body: Query<(&ChildOf, &mut Sprite), With<CritterBody>>,
        mut marks: Query<(&Mark, &mut Visibility)>,
        mut signal: Query<(&mut Transform, &mut Visibility), (With<Signal>, Without<Mark>, Without<Critter>)>,
        mut banner: Query<&mut Text, With<Banner>>,
    ) {
        let me = roster.me().unwrap_or(0);
        let mine = &arena.players[me];
        let now = arena.end.at.unwrap_or(clock.elapsed);
        for (mut c, mut t) in &mut critters {
            let p = &arena.players[c.player];
            if p.moving && p.pos.x != t.translation.x {
                c.facing_left = p.pos.x < t.translation.x;
            }
            t.translation.x = p.pos.x;
            t.translation.y = p.pos.y + FEET.y;

            c.anim = if c.player != me && !sees(&arena.walls, mine.pos, p.pos) {
                Anim::Hidden
            } else if arena.end.over() || !p.moving {
                Anim::Idle
            } else {
                Anim::Run
            };
        }
        for (parent, mut sprite) in &mut body {
            if let Ok((c, _)) = critters.get(parent.parent())
                && arena.players[c.player].zombie
            {
                sprite.color = Color::srgb(0.48, 1.8, 0.23);
            }
        }
        for (mark, mut v) in &mut marks {
            v.set_if_neq(if arena.players[mark.0].zombie { Visibility::Inherited } else { Visibility::Hidden });
        }
        for (mut t, mut v) in &mut signal {
            *v = if now < mine.hint_until && !arena.end.over() { Visibility::Inherited } else { Visibility::Hidden };
            t.translation = (mine.hint * 31. + Vec2::Y * 8.).extend(3.);
            t.rotation = Quat::from_rotation_z(mine.hint.to_angle());
        }
        let message = if arena.end.over() {
            if arena.clean() == 0 {
                "ВСЕ ПОЗЕЛЕНЕЛИ!"
            } else if !mine.zombie {
                "ТЫ ВЫЖИЛ!"
            } else {
                "ЗВОНОК!"
            }
        } else if now + EPS < SCATTER {
            "РАЗБЕГ, ЧУШПАНЫ!"
        } else if now < SCATTER + 1. {
            if mine.zombie { "ТЫ ПЕРВЫЙ ЗОМБИ!" } else { "ЗЕЛЁНКА ВО ДВОРЕ!" }
        } else if now < mine.frozen_until {
            "ТЕПЕРЬ ТЫ ЗОМБИ!"
        } else {
            ""
        };
        for mut t in &mut banner {
            if t.0 != message {
                t.0 = message.to_owned();
            }
        }
    }

    pub(in crate::minigames) fn camera<A: Foggy>(
        roster: Res<Roster>,
        arena: Res<A>,
        mut images: ResMut<Assets<Image>>,
        critters: Query<(&Critter, &Transform)>,
        mut cameras: Query<&mut Transform, (With<Camera2d>, Without<Critter>)>,
        mut fog: Query<(&Sprite, &mut Transform), (With<Fog>, Without<Camera2d>, Without<Critter>)>,
        mut edges: Query<(&Reflection, &mut Sprite, &mut Transform), (Without<Fog>, Without<Camera2d>, Without<Critter>)>,
    ) {
        let eye = arena.eye(roster.me().unwrap_or(0));
        let Some((_, tf)) = critters.iter().find(|(c, _)| c.player == eye) else { return };
        let pos = tf.translation.truncate() - FEET;
        let max = (MAP * (A::EDGE.x / EDGE.x) - SCREEN) * 0.5;
        let center = pos.clamp(-max, max);
        for mut t in &mut cameras {
            t.translation = center.extend(t.translation.z);
        }
        for (Reflection(n), mut sprite, mut t) in &mut edges {
            let at = pos * n.perp().abs() + *n * A::EDGE;
            t.translation = at.extend(4.);
            sprite.color = palette::LAMP.with_alpha(((18. - at.distance(pos)) / 12.).clamp(0., 1.));
        }
        for (sprite, mut t) in &mut fog {
            t.translation = center.extend(5.);
            if let Some(mut img) = images.get_mut(&sprite.image)
                && let Some(data) = img.data.as_mut()
            {
                shade(data, pos, center, arena.walls(), A::SIGHT);
            }
        }
    }

    // Маска в полразрешения. Два луча на градус, линейная фильтрация смягчает край.
    fn shade(data: &mut [u8], pos: Vec2, center: Vec2, walls: &[Wall], sight: f32) {
        // Свет гаснет на последних 60 единицах и кончается чуть дальше взгляда.
        let far = sight + 16.;
        let nearby: Vec<_> = walls.iter().filter(|w| w.rect.inflate(far).contains(pos)).cloned().collect();
        let mut reach = [0.; 720];
        for (i, d) in reach.iter_mut().enumerate() {
            let delta = Vec2::from_angle(i as f32 * TAU / 720.) * far;
            *d = ray(&nearby, pos, delta, 0.).1 * far;
        }
        for (i, px) in data.chunks_exact_mut(4).enumerate() {
            let d = center - pos + Vec2::new((i % 160) as f32 * 2. - 159., 89. - (i / 160) as f32 * 2.);
            let r = d.length();
            let t = ((r - far + 60.) / 60.).clamp(0., 1.);
            let mut alpha = t * t * (3. - 2. * t) * 0.97;
            if r < far {
                let index = (d.to_angle().to_degrees() * 2. + 720.).round() as usize % 720;
                let shadow = ((r - reach[index] + 2.) / 6.).clamp(0., 1.) * 0.76 * (1. - t * t);
                alpha += (1. - alpha) * shadow;
            }
            px.copy_from_slice(&[4, 16, 21, (alpha * 255.) as u8]);
        }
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
            assert_eq!(a.walls, yard(&mut rng(seed), EDGE, &[START]));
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
        let mut now = 0.;
        for tick in 1..=360 {
            now += 1. / 60.;
            for p in &mut a.players {
                p.pos = Vec2::ZERO
            }
            a.advance(now, 1. / 60., &Intents::default(), &mut rng);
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
        a.players[0].infect(0.);
        a.players[1].infect(0.);
        let mut step = |a: &mut Arena, t| a.advance(t, 0., &Intents::default(), &mut rng);
        step(&mut a, 8.);
        assert_eq!(a.players[0].tags, 1);
        assert_eq!(a.result().places, [1, 2, 2, 0]);
        step(&mut a, 8.59);
        assert_eq!(a.clean(), 1);
        step(&mut a, 8.6);
        assert_eq!(a.clean(), 0);
        assert_eq!(a.result().places, [0, 2, 0, 2]);
    }

    #[test]
    fn four_short_hints_only_for_zombies() {
        let mut rng = rng(2);
        let mut a = Arena::new(2, &mut rng);
        a.players[0].infect(0.);
        let mut times = vec![];
        let mut now = 0.;
        for tick in 1..2700 {
            now += 1. / 60.;
            let prev = a.players[0].hint_until;
            a.advance(now, 1. / 60., &Intents::default(), &mut rng);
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
