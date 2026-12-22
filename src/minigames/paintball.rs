//! «Пейнтбол». Команды сходятся из углов случайного квартала в тумане, зона сжимается к середине.
use super::{
    Game,
    kit::*,
    playing,
    zelenka::{self, FEET, Foggy, HALF_BODY, START, Wall, ray, steer, view, visible, yard},
};
use crate::{
    art::{Art, ArtLoader, Sheet},
    audio::Sfx,
    common::*,
    flow::HudLine,
    palette,
};
use bevy::prelude::*;

const G: Game = Game::Paintball;
/// Дальше, чем в «Зелёнке»: в кого можно попасть, того видно.
const SIGHT: f32 = 140.;
const SPEED: f32 = 95.;
/// Забор: три четверти двора «Зелёнки» по каждой стороне.
const EDGE: Vec2 = Vec2::new(441., 222.);
/// Середина и полуразмер места старта в углу квартала.
const CAMP: Vec2 = Vec2::new(EDGE.x - 54., EDGE.y - 50.);
const CAMP_HALF: Vec2 = Vec2::new(45., 40.);
/// Углы старта команд и цвета команд (шарики и полоска здоровья).
/// Сколько команд — решает `Game::team_count` (4, 3 или 2, строго поровну).
const CORNERS: [Vec2; 4] = [Vec2::new(-1., 1.), Vec2::new(1., -1.), Vec2::new(1., 1.), Vec2::new(-1., -1.)];
const TEAM_COLORS: [Color; 4] = [palette::SKY_BLUE, palette::LAMP, palette::PLUM, palette::GRASS];

#[derive(Clone, Default)]
struct Fighter {
    hp: u8,
    immune: f32,
    out: Option<f32>,
    // для ботов: куда идёт, видит ли врага, когда думать снова
    dir: Vec2,
    aim: bool,
    think_at: f32,
}

#[derive(Resource, Clone)]
struct Arena {
    walls: Vec<Wall>,
    roads: Roads,
    players: Vec<Fighter>,
    team: Vec<u8>,
    end: End,
}

/// Под туманом: издалека шарики не выдают стрелка.
const SHOT_Z: f32 = 4.5;

#[derive(Component, Clone)]
struct Pellet {
    owner: usize,
    velocity: Vec2,
}

#[derive(Component, Clone)]
struct Edge(Vec2);
/// Край зоны виден и сквозь туман.
const ZONE_Z: f32 = 5.5;

#[derive(Component, Clone)]
struct Health(usize);

#[derive(Component, Clone)]
struct Gun;

impl Foggy for Arena {
    const SIGHT: f32 = SIGHT;
    const EDGE: Vec2 = EDGE;
    fn walls(&self) -> &[Wall] {
        &self.walls
    }
    /// Выбывший досматривает раунд глазами своих, а если их нет — любого, кто ещё в игре.
    fn eye(&self, me: usize) -> usize {
        let alive = |i: &usize| self.players[*i].out.is_none();
        let all = 0..self.players.len();
        if alive(&me) {
            return me;
        }
        all.clone().filter(alive).find(|&i| self.team[i] == self.team[me]).or_else(|| all.clone().find(alive)).unwrap_or(me)
    }
}

/// Середина тела: от неё взгляд, выстрел и стены.
fn body(t: &Transform) -> Vec2 {
    pos(t) - FEET
}

fn bounds(t: f32) -> Vec2 {
    EDGE * ((41. - t) / 33.).clamp(0., 1.)
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(OnExit(G), view::cleanup::<Arena>)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, display).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(EachFrame, view::camera::<Arena>.run_if(super::on_screen(G)));
}

/// Квартал со свободными углами для команд и кругом в середине для развязки.
fn quarter(rng: &mut GameRng) -> Vec<Wall> {
    let [a, b, c, d] = CORNERS.map(|c| Rect::from_center_half_size(c * CAMP, CAMP_HALF));
    yard(rng, EDGE, &[START, a, b, c, d])
}

fn setup(
    mut commands: Commands,
    art: Res<Art>,
    roster: Res<Roster>,
    mut ld: ResMut<ArtLoader>,
    mut images: ResMut<Assets<Image>>,
    mut rng: ResMut<GameRng>,
    mut hud: ResMut<HudLine>,
) {
    let walls = quarter(&mut rng);
    view::scenery(&mut commands, G, &mut ld, &mut images, EDGE, &walls);
    for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        commands.spawn((
            Edge(d),
            Sprite::from_color(palette::RED, d.abs() + d.perp().abs() * EDGE * 2.),
            Transform::from_translation((d * EDGE).extend(ZONE_Z)),
            DespawnOnExit(G),
        ));
    }
    let team = split_into(roster.len(), G.team_count(roster.len()).unwrap_or(2), &mut rng);
    for i in roster.ids() {
        let corner = CORNERS[team[i] as usize];
        let k = (0..i).filter(|&j| team[j] == team[i]).count();
        // кучкой в углу: два ряда, к центру
        let spot = corner * (CAMP + Vec2::new(26., 20.)) - corner * Vec2::new((k / 2) as f32 * 16., (k % 2) as f32 * 14.);
        let dir = -corner;
        let e = spawn_critter(&mut commands, &art, &roster, i, spot + FEET);
        commands.entity(e).insert((Body::new(i), DespawnOnExit(G))).with_children(|p| {
            p.spawn((
                Health(i),
                Sprite::from_color(TEAM_COLORS[team[i] as usize], Vec2::new(12., 1.5)),
                Transform::from_xyz(0., 20., 1.),
            ));
            let mut gun = art.prop(Sheet::Garden, 8, 12.);
            gun.flip_x = dir.x > 0.;
            p.spawn((Gun, gun, Transform::from_xyz(-dir.x.signum() * 6., 5., 0.5)));
        });
    }
    let players = team.iter().map(|&t| Fighter { hp: 3, dir: -CORNERS[t as usize] * std::f32::consts::FRAC_1_SQRT_2, ..default() }).collect();
    commands.insert_resource(Arena {
        roads: Roads::new(&walls),
        walls,
        players,
        team,
        end: default(),
    });
    hud.0.clear();
}

/// Дороги к середине для ботов: у каждой клетки — следующая по пути. Не меняется за раунд, копии дешёвые.
#[derive(Clone)]
struct Roads(std::sync::Arc<[usize]>);

const CELL: f32 = 8.;
const COLS: usize = (EDGE.x * 2. / CELL) as usize;
const ROWS: usize = (EDGE.y * 2. / CELL) as usize;

fn cell_at(i: usize) -> Vec2 {
    (Vec2::new((i % COLS) as f32, (i / COLS) as f32) + 0.5) * CELL - EDGE
}

impl Roads {
    fn new(walls: &[Wall]) -> Self {
        let mut next = vec![usize::MAX; COLS * ROWS];
        let middle = ROWS / 2 * COLS + COLS / 2;
        next[middle] = middle;
        let mut queue = std::collections::VecDeque::from([middle]);
        while let Some(i) = queue.pop_front() {
            let (x, y) = (i % COLS, i / COLS);
            for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < COLS, i + 1), (y > 0, i.wrapping_sub(COLS)), (y + 1 < ROWS, i + COLS)] {
                if ok && next[j] == usize::MAX {
                    next[j] = i;
                    // у самой стены тоже знаем, куда отойти, но сквозь неё пути нет
                    if walls.iter().all(|w| !w.rect.inflate(HALF_BODY).contains(cell_at(j))) {
                        queue.push_back(j);
                    }
                }
            }
        }
        Self(next.into())
    }

    /// Направление к самой дальней точке пути, до которой можно пробежать по прямой.
    fn home(&self, walls: &[Wall], p: Vec2) -> Vec2 {
        let c = ((p + EDGE) / CELL).as_uvec2().min(UVec2::new(COLS as u32 - 1, ROWS as u32 - 1));
        let mut i = c.y as usize * COLS + c.x as usize;
        let mut to = p;
        for step in 0..12 {
            i = self.0.get(i).copied().unwrap_or(i);
            if i == usize::MAX {
                break;
            }
            let q = cell_at(i);
            if step == 0 || ray(walls, p, q - p, HALF_BODY - 0.01).0 == 1. {
                to = q;
            }
        }
        (to - p).normalize_or_zero()
    }
}

/// Куда боту бежать: из-под края зоны, вокруг врага на расстоянии выстрела или на поиски.
fn plan(walls: &[Wall], roads: &Roads, p: Vec2, dir: Vec2, enemy: Option<Vec2>, now: f32, rng: &mut GameRng) -> Vec2 {
    if p.abs().cmpgt(bounds(now + 3.) - 20.).any() {
        return roads.home(walls, p);
    }
    let goal = if let Some(q) = enemy {
        let to = (q - p).normalize_or_zero();
        let side = to.perp() * if to.perp().dot(dir) < 0. { -1. } else { 1. };
        to * ((q.distance(p) - 80.) / 40.).clamp(-1., 1.) + side * 0.6
    } else {
        dir + dir.perp() * rng.range(-0.55, 0.55) - p.normalize_or_zero() * 0.5
    };
    steer(walls, EDGE, p, dir, goal)
}

fn bots(
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    clock: Res<RoundClock>,
    mut arena: ResMut<Arena>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    q: Query<(&Body, &Transform)>,
) {
    let now = clock.elapsed;
    let mut at: Vec<_> = q.iter().filter(|(b, _)| !b.out).map(|(b, t)| (b.i, body(t))).collect();
    at.sort_by_key(|x| x.0);
    let Arena { walls, roads, players, team, .. } = &mut *arena;
    for &(i, p) in at.iter().filter(|x| roster.players[x.0].is_bot) {
        let f = &mut players[i];
        if now >= f.think_at {
            let enemy = nearest(walls, p, at.iter().filter(|x| team[x.0] != team[i]).map(|x| x.1));
            f.dir = plan(walls, roads, p, f.dir, enemy, now, &mut rng);
            f.aim = enemy.is_some() && rng.chance(0.35 + 0.65 * skill.get(i));
            f.think_at = now + 0.35 - skill.get(i) * 0.15;
        }
        intents.set(i, Intent { mv: f.dir * (0.7 + 0.3 * skill.get(i)), action_held: f.aim, ..default() });
    }
}

/// Ближайший из тех, кого видно.
fn nearest(walls: &[Wall], from: Vec2, targets: impl Iterator<Item = Vec2>) -> Option<Vec2> {
    targets.filter(|&q| visible(walls, from, q, SIGHT)).min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from)))
}

// Ближайшая точка отрезка: быстрый шарик не пролетает сквозь цель между кадрами.
fn contact(start: Vec2, step: Vec2, target: Vec2, r: f32) -> Option<f32> {
    let t = ((target - start).dot(step) / step.length_squared().max(0.0001)).clamp(0., 1.);
    ((start + step * t).distance_squared(target) <= r * r).then_some(t)
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    intents: Res<Intents>,
    mut arena: ResMut<Arena>,
    mut q: Query<(&mut Body, &mut Transform, &mut Critter)>,
    mut shots: Query<(Entity, &Pellet, &mut Transform), Without<Body>>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut out: MessageWriter<RoundOver>,
) {
    if arena.end.due(&clock) {
        let winner = sole_team(&arena.team, &arena.players);
        out.write(by_survival(&arena.players.iter().map(|p| p.out).collect::<Vec<_>>(), |i| {
            if Some(arena.team[i]) == winner { 1.0e7 } else { 0. }
        }));
    }
    if arena.end.over() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let mut list = sorted(&mut q);
    let before: Vec<Vec2> = list.iter().map(|(_, t, _)| body(t)).collect();
    walk(&mut list, &intents, dt, SPEED, -EDGE, EDGE, |_, _| 1.);
    for ((_, t, _), from) in list.iter_mut().zip(before) {
        let p = zelenka::walk(&arena.walls, EDGE, from, body(t) - from) + FEET;
        t.translation = p.extend(t.translation.z);
    }
    let mut hits = vec![false; roster.len()];
    for (e, shot, mut tf) in &mut shots {
        let step = shot.velocity * dt;
        let victim = list
            .iter()
            .filter(|(b, _, _)| !b.out && arena.team[b.i] != arena.team[shot.owner])
            .filter_map(|(b, t, _)| contact(pos(&tf), step, body(t), 6.).map(|d| (b.i, d)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let wall = Some(ray(&arena.walls, pos(&tf), step, 0.).0).filter(|&d| d < 1.);
        let victim = victim.filter(|v| wall.is_none_or(|w| v.1 < w));
        tf.translation += step.extend(0.);
        if let Some((i, _)) = victim {
            hits[i] = true;
        }
        if victim.is_some() || wall.is_some() || pos(&tf).abs().cmpgt(EDGE).any() {
            commands.entity(e).despawn();
        }
    }
    let safe = bounds(clock.elapsed);
    for (b, t, c) in &mut list {
        if b.out {
            continue;
        }
        let f = &mut arena.players[b.i];
        f.immune -= dt;
        if f.immune <= 0. && (hits[b.i] || body(t).abs().cmpge(safe).any()) {
            f.hp -= 1;
            f.immune = 0.52;
            sfx.write(Sfx::Splat);
            if f.hp == 0 {
                b.out = true;
                f.out = Some(clock.elapsed);
                c.anim = Anim::Fail;
            }
        }
    }
    for k in 0..list.len() {
        let (b, t, _) = &list[k];
        if b.out {
            continue;
        }
        let p = body(t);
        let foes = list.iter().filter(|(o, _, _)| !o.out && arena.team[o.i] != arena.team[b.i]).map(|(_, t, _)| body(t));
        let target = nearest(&arena.walls, p, foes);
        let (b, _, c) = &mut list[k];
        // никого не видно — стреляет, куда бежит
        let dir = target.map_or(b.face, |q| (q - p).normalize_or(b.face));
        c.facing_left = dir.x < 0.;
        b.face = dir;
        let it = intents.get(b.i);
        if b.cd <= 0. && (it.action || it.action_held) {
            b.cd = 0.4;
            commands.spawn((
                Pellet {
                    owner: b.i,
                    velocity: dir * 240.,
                },
                Sprite::from_color(TEAM_COLORS[arena.team[b.i] as usize], Vec2::new(5., 2.6)),
                Transform::from_translation(p.extend(SHOT_Z)).with_rotation(Quat::from_rotation_z(dir.to_angle())),
                Shot(b.i),
                DespawnOnExit(G),
            ));
            if roster.me() == Some(b.i) {
                sfx.write(Sfx::Click);
            }
        }
    }
    let alive = list.iter().filter(|(b, _, _)| !b.out).count();
    hud.0 = format!("В игре {alive}");
    if sole_team(&arena.team, &arena.players).is_some() || alive == 0 || clock.time_up() {
        for (b, _, c) in &mut list {
            if !b.out {
                c.anim = Anim::Win;
            }
        }
        arena.end.mark(&clock);
    }
}

/// Команда, которая одна осталась в игре.
fn sole_team(team: &[u8], players: &[Fighter]) -> Option<u8> {
    let mut alive = (0..team.len()).filter(|&i| players[i].out.is_none()).map(|i| team[i]);
    let first = alive.next()?;
    alive.all(|t| t == first).then_some(first)
}

fn display(
    clock: Res<RoundClock>,
    arena: Res<Arena>,
    roster: Res<Roster>,
    bodies: Query<&Body>,
    mut critters: Query<(&mut Critter, &Transform), (With<Body>, Without<Gun>, Without<Edge>)>,
    mut guns: Query<(&ChildOf, &mut Transform, &mut Sprite), With<Gun>>,
    mut edges: Query<(&Edge, &mut Transform, &mut Sprite), Without<Gun>>,
    mut bars: Query<(&Health, &mut Sprite), (Without<Edge>, Without<Gun>)>,
) {
    let me = roster.me().unwrap_or(0);
    let eye = arena.eye(me);
    let from = critters.iter().find(|(c, _)| c.player == eye).map(|(_, t)| body(t));
    for (mut c, t) in &mut critters {
        let out = arena.players[c.player].out.is_some();
        let seen = arena.team[c.player] == arena.team[me] || from.is_some_and(|f| visible(&arena.walls, f, body(t), SIGHT));
        if !seen {
            c.anim = Anim::Hidden;
        } else if out && c.anim == Anim::Hidden {
            // вышел из тумана уже лежачим
            (c.anim, c.last_anim, c.t) = (Anim::Fail, Anim::Fail, 1.);
        } else if !out && arena.end.over() {
            c.anim = Anim::Win;
        }
    }
    for (parent, mut tf, mut sprite) in &mut guns {
        let Ok(body) = bodies.get(parent.parent()) else { continue };
        let dir = body.face;
        tf.translation = (Vec2::Y * 6. + dir * 6.).extend(0.5);
        tf.rotation = Quat::from_rotation_z(dir.to_angle());
        sprite.flip_x = false;
        sprite.flip_y = dir.x < 0.;
        tf.scale = Vec3::splat(if body.out { 0. } else { 1. });
    }
    let safe = bounds(arena.end.at.unwrap_or(clock.elapsed));
    for (Edge(d), mut tf, mut sprite) in &mut edges {
        tf.translation = (*d * safe).extend(ZONE_Z);
        sprite.custom_size = Some(d.abs() * 2.5 + d.perp().abs() * safe * 2.);
    }
    for (Health(i), mut sprite) in &mut bars {
        let f = &arena.players[*i];
        sprite.custom_size = Some(Vec2::new(f.hp as f32 * 4., if f.immune > 0. { 3. } else { 1.5 }));
    }
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Arena>();
    r.comp::<Pellet>();
    r.comp::<Edge>();
    r.comp::<Health>();
    r.comp::<Gun>();
}

#[test]
fn swept_hit_and_closing_arena() {
    assert!(contact(Vec2::ZERO, Vec2::X * 17., Vec2::X * 9., 6.).is_some());
    assert!(contact(Vec2::ZERO, Vec2::X * 17., Vec2::Y * 7., 6.).is_none());
    assert_eq!(bounds(0.), EDGE);
    assert_eq!(bounds(41.), Vec2::ZERO);
    let p = |out: Option<f32>| Fighter { out, ..default() };
    assert_eq!(sole_team(&[0, 1, 0], &[p(None), p(Some(1.)), p(None)]), Some(0));
    assert_eq!(sole_team(&[0, 1, 2], &[p(None), p(None), p(Some(1.))]), None);
}

/// Из любого угла бот добегает до середины раньше края зоны, а места старта свободны.
#[test]
fn bots_outrun_the_zone() {
    let (mut late, mut all) = (0, 0);
    for seed in 0..32 {
        let mut rng = GameRng(rand::SeedableRng::seed_from_u64(seed));
        let walls = quarter(&mut rng);
        let roads = Roads::new(&walls);
        for c in CORNERS {
            let camp = Rect::from_center_half_size(c * CAMP, CAMP_HALF);
            assert!(walls.iter().all(|w| w.rect.intersect(camp).is_empty()));
            let (mut p, mut dir, mut hurt) = (c * CAMP, -c * std::f32::consts::FRAC_1_SQRT_2, 0);
            for tick in 0..36 * 60 {
                let now = tick as f32 / 60.;
                if tick % 15 == 0 {
                    dir = plan(&walls, &roads, p, dir, None, now, &mut rng);
                }
                p = zelenka::walk(&walls, EDGE, p, dir * SPEED * 0.85 / 60.);
                hurt += p.abs().cmpge(bounds(now)).any() as u32;
            }
            all += 1;
            late += (hurt > 60) as u32;
        }
    }
    assert!(late * 100 <= all, "зона догнала {late} из {all}");
}
