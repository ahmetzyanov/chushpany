//! Картинка «Футбола»: дворовая коробка под прожекторами, ворота с сеткой, мяч, который и правда катится.
use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::camera::visibility::NoFrustumCulling;

use super::*;
use crate::{
    art::Art,
    minigames::{
        balkon::{
            Prop,
            view::{Stage, cover, eyes, hedge, lay, leaf, part, sprite},
        },
        yard::{self, CREAM, GOLD, INK, Painted, Scene, Sight, STEEL, Yard, canvas, fence, hoop, lawn, pin, quarter, rgb, show},
    },
    space::{Cut, Ghost3d, Lay, Light, Shape, mark},
    ui,
};

/// Мяч; высота ворот и глубина сетки по верху и по земле.
const BALL_R: f32 = 3.7;
const BAR: f32 = 23.;
const NET: (f32, f32) = (5., 14.);
/// Борта: отступ от поля и высота; с нашей стороны низкие, чтобы не закрывали поле.
const GAP: f32 = 5.;
const BOARD: f32 = 12.;
const LOW: f32 = 4.;
/// Ниша за воротами.
const NICHE: Vec2 = Vec2::new(HALF.x + 18., GOAL_H + 3.5);
/// Прожекторы; ближние — у самого забора, чтобы не торчали перед камерой.
const MASTS: [Vec2; 4] = [Vec2::new(-234., 110.), Vec2::new(234., 110.), Vec2::new(-270., -172.), Vec2::new(270., -172.)];
const YARD: [Vec2; 2] = [Vec2::new(-284., -186.), Vec2::new(284., 164.)];
/// Крупное за бортом: по нему же ложатся тени.
const AROUND: [(Prop, Vec2); 6] = [
    (Prop::Kiosk, Vec2::new(-84., 140.)),
    (Prop::Bins, Vec2::new(-30., 148.)),
    (Prop::Bins, Vec2::new(214., 146.)),
    (Prop::Tires, Vec2::new(-90., -148.)),
    (Prop::Car, Vec2::new(96., -154.)),
    (Prop::Car, Vec2::new(-196., -150.)),
];

impl Stage for St {
    const GAME: Game = G;
    fn light(&self) -> Light {
        Light::new([(-150., 0., 160.), (-50., 6., 150.), (50., 6., 150.), (150., 0., 160.), (-84., 140., 46.), (236., 142., 50.)].map(Vec3::from), Vec2::new(460., 1300.))
    }
    fn armed(&self, _i: usize) -> bool {
        false
    }
    fn aim(&self, _i: usize) -> Option<Vec3> {
        None
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.face[i]
    }
    fn face(&self, i: usize) -> Vec2 {
        self.face[i]
    }
    fn moves(&self, i: usize) -> Option<&Moves> {
        Some(&self.moves[i])
    }
    fn tint(&self, _i: usize) -> LinearRgba {
        LinearRgba::WHITE
    }
}

impl Scene for St {
    /// Держится за меня и косится на мяч; разбежались — камера дальше, но я всегда в кадре.
    fn shot(&self, p: Vec2) -> (Vec3, Vec3) {
        let to = self.ball - p;
        let far = (100. + to.x.abs() * 0.42 + to.y.abs() * 0.4).clamp(112., 190.);
        let reach = Vec2::new(far * 0.38, far * 0.2);
        let edge = HALF - Vec2::new(46., 40.);
        let mid = (p + (to * 0.45).clamp(-reach, reach)).clamp(-edge, edge);
        // поле чуть ниже середины экрана: сверху — счёт
        let to = (mid + Vec2::Y * far * 0.07).extend(4.);
        (to + Vec3::new(0., -0.85, 0.53) * far, to)
    }
    fn over(&self) -> bool {
        self.end.over()
    }
    fn best(&self) -> Option<usize> {
        let [a, b] = self.score;
        (0..self.team.len()).filter(|&i| a != b && self.team[i] == (b > a) as u8).max_by_key(|&i| (self.goals[i], self.kicks[i]))
    }
    fn team(&self, i: usize) -> Option<Color> {
        Some(TEAM[self.team[i] as usize])
    }
}

/// Мяч на экране: как повёрнут, где был, подскок и прошлая скорость.
#[derive(Resource, Clone, Default)]
struct Roll {
    turn: Quat,
    at: Vec2,
    up: f32,
    vz: f32,
    fast: f32,
    /// Радуются голу.
    cheer: bool,
}
/// При мяче: светлый круг и тень под ним, силуэт сквозь тех, кто его закрыл.
#[derive(Component, Clone, PartialEq)]
enum Spot {
    Ring,
    Shade,
    Ghost,
}
/// Счёт команды: плашка и цифра на ней.
#[derive(Component, Clone)]
struct Chip(u8, f32);
#[derive(Component, Clone)]
struct Digit(u8);

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Roll>();
    r.comp::<Spot>();
    r.comp::<Chip>();
    r.comp::<Digit>();
}

pub(super) fn plugin(app: &mut App) {
    yard::plugin::<St, _>(app, paint);
    app.add_systems(EachFrame, score.run_if(on_screen(G)));
}

/// Гол команды `t`: конфетти от обеих штанг.
pub(super) fn cheer(bits: &mut Bits, t: u8) {
    for y in [-GOAL_H, GOAL_H] {
        bits.paper(Vec3::new(-side(t) * HALF.x, y, BAR), 36, &[rgb(TEAM[t as usize]), CREAM, GOLD, rgb(TEAM[t as usize])]);
    }
}

/// Дощатый борт от `a` до `b`, лицом вправо по ходу.
fn plank(s: &mut Shape, a: Vec2, b: Vec2, high: f32, cut: Cut) {
    let n = (a.distance(b) / 52.).ceil();
    let (step, yaw) = ((b - a) / n, (b - a).to_angle());
    let long = (step.length() / 48.).min(1.);
    let face = part(cut, (0., long), (0., (high / BOARD).min(1.)));
    for i in 0..n as usize {
        s.solid((a + step * (i as f32 + 0.5)).extend(0.), Vec3::new(step.length(), 2.2, high), yaw, [face; 4], Some(part(cut, (0., long), (0., 0.1))), 1.08);
    }
}

fn scenery() -> Shape {
    let mut yard = Shape::new(leaf::LEAF);
    let s = &mut yard;
    // газон полосами, как после косилки
    let (out, n) = (Vec2::new(NICHE.x, HALF.y + GAP), 16);
    let wide = HALF.x * 2. / n as f32;
    for i in 0..n {
        let x = -HALF.x + i as f32 * wide;
        let (l, r) = (if i == 0 { -out.x } else { x }, if i == n - 1 { out.x } else { x + wide });
        lay(s, (l, r), (-out.y, out.y), 0., leaf::TURF, Vec2::splat(60.), if i % 2 == 0 { 1.12 } else { 0.94 });
    }
    lines(s);
    for t in [0u8, 1] {
        let (k, cut) = (side(t), [leaf::BOARD_BLUE, leaf::BOARD_RED][t as usize]);
        let mut run = |a: Vec2, b: Vec2, high: f32| {
            // слева всё то же зеркально: лицом всё равно к полю
            let [a, b] = [a, b].map(|p| Vec2::new(p.x * k, p.y));
            if k > 0. { plank(s, a, b, high, cut) } else { plank(s, b, a, high, cut) }
        };
        let (x, y) = (HALF.x + GAP, HALF.y + GAP);
        run(Vec2::new(0., y), Vec2::new(x, y), BOARD);
        run(Vec2::new(x, y), Vec2::new(x, NICHE.y), BOARD);
        run(Vec2::new(x, NICHE.y), NICHE, BOARD);
        run(NICHE, Vec2::new(NICHE.x, -NICHE.y), BOARD);
        run(Vec2::new(NICHE.x, -NICHE.y), Vec2::new(x, -NICHE.y), LOW);
        run(Vec2::new(x, -NICHE.y), Vec2::new(x, -y), LOW);
        run(Vec2::new(x, -y), Vec2::new(0., -y), LOW);
    }
    // за бортом: дорожка с лавками, ларёк, площадка
    let [a, b] = YARD;
    lay(s, (a.x, b.x), (98., 116.), 0.06, leaf::SLABS, Vec2::new(48., 32.), 1.);
    lawn(s, -out, out, 0.);
    for x in [-190., -142., -12., 36., 84., 132., 180.] {
        s.board(Vec3::new(x, 120., 0.), Vec3::new(40., 5., 23.), 0., leaf::BENCH, 1.1);
    }
    for (p, at) in AROUND {
        cover(s, p, at);
    }
    s.board(Vec3::new(-246., 136., 0.), Vec3::new(40., 2.4, 50.), 0.1, leaf::ROCKET, 1.1);
    s.board(Vec3::new(238., 142., 0.), Vec3::new(60., 2.4, 40.), -0.1, leaf::SWING, 1.1);
    for x in [-190., -138., 12., 66., 120., 174.] {
        hedge(s, Vec3::new(x, 154., 0.), Vec3::new(52., 6., 19.), 0.);
    }
    for (k, y) in [-1., 1.].into_iter().flat_map(|k| [-64., 40.].map(|y| (k, y))) {
        s.board(Vec3::new(k * 264., y, 0.), Vec3::new(40., 5., 23.), -k * FRAC_PI_2, leaf::BENCH, 1.1);
    }
    for (p, q) in [(Vec2::new(a.x, b.y), b), (b, Vec2::new(b.x, a.y)), (Vec2::new(b.x, a.y), a), (a, Vec2::new(a.x, b.y))] {
        fence(s, p, q);
    }
    quarter(s, a, b);
    yard
}

/// Разметка побелкой.
fn lines(s: &mut Shape) {
    let white = Vec3::new(0.93, 0.92, 0.84);
    let mut line = |a: Vec2, b: Vec2| {
        let side = (b - a).perp().normalize_or(Vec2::Y) * 0.75;
        s.plain([a + side, b + side, b - side, a - side].map(|p| p.extend(0.1)), white);
    };
    let c = Vec2::new(HALF.x, HALF.y);
    for (a, b) in [((-c.x, c.y), (c.x, c.y)), ((-c.x, -c.y), (c.x, -c.y)), ((-c.x, -c.y), (-c.x, c.y)), ((c.x, -c.y), (c.x, c.y)), ((0., -c.y), (0., c.y))] {
        line(a.into(), b.into());
    }
    for k in [-1., 1.] {
        let (x, y) = (k * (c.x - 42.), GOAL_H + 17.);
        for (a, b) in [((k * c.x, y), (x, y)), ((x, y), (x, -y)), ((x, -y), (k * c.x, -y))] {
            line(a.into(), b.into());
        }
    }
    let mut round = |at: Vec2, r: f32, from: f32, to: f32| {
        for i in 0..36 {
            let [a, b] = [i, i + 1].map(|i| at + Vec2::from_angle(from + (to - from) * i as f32 / 36.) * r);
            line(a, b);
        }
    };
    round(Vec2::ZERO, 34., 0., TAU);
    round(Vec2::ZERO, 1.2, 0., TAU);
    for k in [-1., 1.] {
        let mid = if k > 0. { TAU * 0.5 } else { 0. };
        round(Vec2::new(k * (c.x - 34.), 0.), 28., mid - 1.28, mid + 1.28);
    }
}

/// Штанги полосками цвета команды, прожекторы по углам.
fn posts() -> Shape {
    let mut s = canvas();
    for t in [0u8, 1] {
        let (x, k, y) = (side(t) * HALF.x, side(t), GOAL_H + 1.);
        let mut stripes = |a: Vec3, b: Vec3, n: usize| {
            for i in 0..n {
                let [p, q] = [i, i + 1].map(|i| a.lerp(b, i as f32 / n as f32));
                s.rod(p, q, (1.15, 1.15), 10, if i % 2 == 0 { Vec3::splat(0.82) } else { rgb(TEAM[t as usize]) }, mark::GLOSS, 0.35);
            }
        };
        for y in [-y, y] {
            stripes(Vec3::new(x, y, 0.), Vec3::new(x, y, BAR + 1.1), 5);
        }
        stripes(Vec3::new(x, -y, BAR), Vec3::new(x, y, BAR), 9);
        for y in [-y, y] {
            let (up, down) = (Vec3::new(x + k * NET.0, y, BAR), Vec3::new(x + k * NET.1, y, 0.));
            s.rod(Vec3::new(x, y, BAR), up, (0.6, 0.6), 7, Vec3::splat(0.6), mark::SOLID, 0.3);
            s.rod(up, down, (0.6, 0.6), 7, Vec3::splat(0.6), mark::SOLID, 0.3);
        }
        s.rod(Vec3::new(x + k * NET.1, -y, 0.6), Vec3::new(x + k * NET.1, y, 0.6), (0.6, 0.6), 7, Vec3::splat(0.6), mark::SOLID, 0.3);
    }
    for at in MASTS {
        let top = at.extend(88.);
        s.rod(at.extend(0.), top, (2., 1.3), 10, STEEL, mark::SOLID, 0.4);
        // щит с лампами смотрит на поле и вниз
        let to = (-at).normalize();
        let tf = Transform::from_translation(top).with_rotation(Quat::from_rotation_z(to.to_angle() + FRAC_PI_2) * Quat::from_rotation_x(0.45));
        s.bar(&tf, Vec3::new(25., 2., 14.), STEEL * 0.6, mark::SOLID, 0.4);
        for (i, j) in (0..3).flat_map(|i| [-1., 1.].map(|j| (i as f32 - 1., j))) {
            s.orb(tf.transform_point(Vec3::new(i * 7.6, -1.6, j * 3.3)), Vec3::splat(2.7), 6, Vec3::new(1., 0.84, 0.5), mark::HELD, 0.3);
        }
    }
    s
}

pub(super) fn setup(mut y: Yard, st: Res<St>, art: Res<Art>, mut ghosts: ResMut<Assets<Ghost3d>>) {
    let leaves = y.enter();
    let light = st.light();
    y.build(G, scenery(), &leaves.0, light, Lay::Whole);
    let mut heaven = Shape::new(Vec2::ONE);
    heaven.sky();
    y.build(G, heaven, &leaves.1, light, Lay::Solid);
    y.paint(G, posts(), light);
    let boards = Vec2::new(0., HALF.y + GAP);
    let walls = [(boards, Vec3::new(NICHE.x * 2., 2., BOARD)), (Vec2::new(-NICHE.x, 0.), Vec3::new(2., NICHE.y * 2., BOARD)), (Vec2::new(NICHE.x, 0.), Vec3::new(2., NICHE.y * 2., BOARD))];
    y.shade(G, YARD, AROUND.map(|(p, at)| (at, p.size())).into_iter().chain(walls), &[]);
    for i in 0..st.team.len() {
        y.critter(G, i, spot(&st.team, i), fresh(&st.team, i), st.team(i));
    }
    let hidden = || (Transform::from_xyz(0., 0., -9.), DespawnOnExit(G));
    y.commands.spawn((Spot::Shade, sprite(&art.soft_shadow, Vec2::splat(9.5), Color::BLACK.with_alpha(0.6)), hidden()));
    y.commands.spawn((Spot::Ring, sprite(&art.ring_hd, Vec2::splat(15.), Color::WHITE), hidden()));
    let mut twin = canvas();
    ball(&mut twin, Vec3::ZERO, Quat::IDENTITY);
    let twin = y.meshes.add(twin.mesh());
    y.commands.spawn((Spot::Ghost, Mesh2d(twin), MeshMaterial2d(ghosts.add(Ghost3d::default())), NoFrustumCulling, hidden()));
    y.commands.insert_resource(Roll::default());

    // счёт: плашки цветов команд, между ними мяч; своя — в светлом ободке
    let (mine, ball) = (st.team[eyes(&y.roster)], y.ld.load("futbol-ball.webp", true));
    let row = Node { position_type: PositionType::Absolute, width: Val::Percent(100.), top: Val::Px(80.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: Val::Px(10.), ..default() };
    y.commands.spawn((row, ZIndex(-1), DespawnOnExit(G))).with_children(|c| {
        for t in [0u8, 1] {
            if t == 1 {
                c.spawn(ui::icon(ball.clone(), 40., 40.));
            }
            let node = Node { width: Val::Px(66.), height: Val::Px(54.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(Val::Px(4.)), border_radius: BorderRadius::all(Val::Px(12.)), ..default() };
            let edge = if t == mine { palette::CREAM } else { palette::INK };
            c.spawn((Chip(t, 0.), node, BackgroundColor(TEAM[t as usize]), BorderColor::all(edge), UiTransform::default())).with_child((Digit(t), ui::hud_title("0", 38., palette::CREAM)));
        }
    });
}

/// Цифры счёта; новый гол — плашка подпрыгивает.
fn score(time: Res<Time>, st: Res<St>, mut chips: Query<(&mut Chip, &mut UiTransform)>, mut digits: Query<(&Digit, &mut Text)>) {
    for (Digit(t), mut text) in &mut digits {
        let now = st.score[*t as usize].to_string();
        if text.0 != now {
            text.0 = now;
            for (mut c, _) in chips.iter_mut().filter(|c| c.0.0 == *t) {
                c.1 = 1.;
            }
        }
    }
    for (mut c, mut tf) in &mut chips {
        if c.1 > 0. {
            c.1 = (c.1 - time.delta_secs() * 1.6).max(0.);
            tf.scale = Vec2::splat(1. + 0.7 * c.1 * (c.1 * 14.).cos().abs());
        }
    }
}

/// Сетка ворот `k`; мяч её продавливает.
fn net(s: &mut Shape, k: f32, ball: Vec3, cam: Vec3) {
    let y = GOAL_H + 1.;
    // насколько сетка уходит назад на высоте z
    let deep = |z: f32| NET.1 + (NET.0 - NET.1) * z / BAR;
    let node = |x: f32, y: f32, z: f32| {
        let p = Vec3::new(k * (HALF.x + x), y, z);
        let d = p - ball;
        p + d.normalize_or_zero() * (9. - d.length()).max(0.) * 0.75
    };
    let mut rope = |a: Vec3, b: Vec3| {
        let side = (b - a).cross(cam - a).normalize_or_zero() * 0.17;
        s.skin([a + side, b + side, b - side, a - side], [Vec2::ZERO; 4], cam - a, Vec3::new(0.74, 0.76, 0.70), mark::PLAIN);
    };
    let mut cloth = |n: usize, m: usize, f: &dyn Fn(f32, f32) -> Vec3| {
        let p = |i: usize, j: usize| f(i as f32 / n as f32, j as f32 / m as f32);
        for (i, j) in (0..=n).flat_map(|i| (0..=m).map(move |j| (i, j))) {
            if i < n {
                rope(p(i, j), p(i + 1, j));
            }
            if j < m {
                rope(p(i, j), p(i, j + 1));
            }
        }
    };
    cloth(17, 7, &|u, v| node(deep(BAR * (1. - v)), (u * 2. - 1.) * y, BAR * (1. - v)));
    cloth(17, 1, &|u, v| node(NET.0 * v, (u * 2. - 1.) * y, BAR));
    for y in [-y, y] {
        cloth(3, 7, &|u, v| node(deep(BAR * (1. - v)) * u, y, BAR * (1. - v)));
    }
}

/// Мяч: светлый, двенадцать чёрных пятиугольников и швы между ними — усечённый икосаэдр.
pub(crate) fn ball(s: &mut Shape, at: Vec3, turn: Quat) {
    s.orb(at, Vec3::splat(BALL_R), 10, Vec3::new(0.93, 0.90, 0.80), mark::GLOSS, 0.4);
    let g = (1. + 5f32.sqrt()) * 0.5;
    let mut tops = vec![];
    for (a, b) in [(-1., -g), (-1., g), (1., -g), (1., g)] {
        tops.extend([Vec3::new(0., a, b), Vec3::new(a, b, 0.), Vec3::new(b, 0., a)].map(|p| turn * p.normalize()));
    }
    let near = |p: Vec3| tops.iter().copied().filter(move |q| (0.1..0.9).contains(&p.dot(*q)));
    let on = |p: Vec3, r: f32| at + p.normalize() * BALL_R * r;
    for &p in &tops {
        // углы пятиугольника — на трети пути к соседям, по кругу
        let (x, y) = p.any_orthonormal_pair();
        let mut rim: Vec<Vec3> = near(p).collect();
        rim.sort_by(|a, b| a.dot(y).atan2(a.dot(x)).total_cmp(&b.dot(y).atan2(b.dot(x))));
        for i in 0..rim.len() {
            let [a, b] = [rim[i], rim[(i + 1) % rim.len()]].map(|q| on(p.lerp(q, 0.33), 1.03));
            s.skin([on(p, 1.045), a, b, b], [Vec2::ZERO; 4], p, INK, mark::GLOSS);
        }
        for q in near(p) {
            let (a, b) = (p.lerp(q, 0.33), p.lerp(q, 0.5));
            let side = p.cross(q).normalize_or_zero() * 0.035;
            s.skin([on(a + side, 1.028), on(b + side, 1.022), on(b - side, 1.022), on(a - side, 1.028)], [Vec2::ZERO; 4], a, INK, mark::GLOSS);
        }
    }
}

/// Под своим чушпаном: золотое кольцо, острый клин на нём показывает на мяч.
fn mine(s: &mut Shape, at: Vec2, ball: Vec2, t: f32) {
    let (r, to) = (11.2 + 0.5 * (t * 5.).sin(), ball - at);
    let mut flat = |v: [Vec2; 4], z: f32, color: Vec3| s.skin(v.map(|p| (at + p).extend(z)), [Vec2::ZERO; 4], Vec3::Z, color, mark::HELD);
    // тушь чуть шире золота и под ним
    for (grow, z, color) in [(0.55, 0.2, INK), (0., 0.3, GOLD)] {
        if to.length() > r + 9. {
            let (d, w) = (to.normalize(), 3.4 + grow * 1.6);
            let (root, tip) = (d * (r + 1.6 - grow), d * (r + 7.6 + grow * 2.));
            flat([root - d.perp() * w, tip, tip, root + d.perp() * w], z, color);
        }
    }
    hoop(s, at, r, 1.8, 1., GOLD);
}

#[allow(clippy::too_many_arguments)]
fn paint(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    (st, mut sight): (Res<St>, ResMut<Sight>),
    (mut roll, mut bits, mut meshes): (ResMut<Roll>, ResMut<Bits>, ResMut<Assets<Mesh>>),
    balls: Single<(&BallC, &Transform), (Without<Critter>, Without<Spot>)>,
    critters: Query<(&Critter, &Transform), (Without<BallC>, Without<Spot>)>,
    cams: Single<&Transform, (With<Camera2d>, Without<Spot>)>,
    mut spots: Query<(&Spot, &mut Transform), (Without<Critter>, Without<BallC>, Without<Camera2d>)>,
    canvases: Query<&Mesh2d, With<Painted>>,
) {
    let (cam, dt) = (*cams, time.delta_secs());
    bits.step(dt, |_| false);
    // розыгрыш после гола: и из глаз смотрим на мяч
    if std::mem::replace(&mut roll.cheer, st.cheer > 0.) && !roll.cheer {
        sight.look = Vec2::new((-spot(&st.team, eyes(&roster))).to_angle(), -0.12);
    }
    let p = balls.1.translation.truncate();
    // катится без проскальзывания; с центра начинает заново
    let d = p - roll.at;
    if d.length() < 40. && d != Vec2::ZERO {
        roll.turn = (Quat::from_axis_angle(d.perp().normalize().extend(0.), d.length() / BALL_R) * roll.turn).normalize();
    }
    // от удара подскакивает
    let fast = balls.0.vel.length();
    if fast > roll.fast + 60. {
        roll.vz = 42.;
    }
    roll.vz -= 170. * dt;
    roll.up += roll.vz * dt;
    if roll.up <= 0. {
        (roll.up, roll.vz) = (0., if roll.vz < -18. { roll.vz * -0.45 } else { 0. });
    }
    (roll.at, roll.fast) = (p, fast);
    let at = p.extend(BALL_R + roll.up);
    for (spot, mut tf) in &mut spots {
        *tf = match spot {
            Spot::Ring => Transform::from_translation(p.extend(0.45)),
            Spot::Shade => Transform::from_translation(p.extend(0.42)).with_scale(Vec3::splat(1. / (1. + roll.up * 0.1))),
            Spot::Ghost => Transform::from_translation(at + (cam.translation - at).normalize_or_zero() * 0.3).with_rotation(roll.turn),
        };
    }

    let mut s = canvas();
    ball(&mut s, at, roll.turn);
    for k in [-1., 1.] {
        net(&mut s, k, at, cam.translation);
    }
    let t = time.elapsed_secs();
    let from = |i: usize| critters.iter().filter(move |c| c.0.player == i).map(|c| c.1.translation);
    // из глаз далёкий мяч мал: над ним белая стрелка
    if sight.eyes.is_some_and(|me| from(me).any(|q| q.truncate().distance(p) > 55.)) {
        pin(&mut s, at + Vec3::Z * 17., 0.55, Vec3::splat(1.1), t);
    }
    if sight.eyes.is_none() {
        for q in from(eyes(&roster)) {
            // на старте стрелка крупнее: сразу видно, кто здесь я
            let big = 1.25 + 0.9 * (1. - clock.elapsed / 2.5).clamp(0., 1.);
            pin(&mut s, q + Vec3::Z * 25.5, big, GOLD, t);
            mine(&mut s, q.truncate(), p, t);
        }
    }
    bits.draw(&mut s, cam);
    show(s, &mut meshes, &canvases);
}
