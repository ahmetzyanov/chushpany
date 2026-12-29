//! «Ночной привоз» — прятки на вещевом рынке. Вверх Z. Одна раскладка для
//! декораций, прыжков, камеры, теней и предметов, облик которых можно принять.
use std::sync::Arc;

use bevy::prelude::*;

use super::{
    Game,
    balkon::view::{Stage, Troupe, lay},
    playing,
    yard::{self, Painted, Scene, Yard},
};
use crate::{
    audio::Sfx,
    common::*,
    effects::{Effect, Effects},
    flow::{HudLine, MatchState},
    space::{Lay, Light, Shape, Sheet3d, mark},
};

#[path = "shukher_hunt.rs"]
mod hunt;
#[path = "shukher_market.rs"]
mod market;
#[path = "shukher_models.rs"]
mod models;
#[path = "shukher_view.rs"]
mod view;

use models::Prop;
const G: Game = Game::Shukher;
const EDGE: Vec2 = Vec2::new(280., 206.);
const STEP: f32 = 1. / 120.;
const BODY: Vec3 = Vec3::new(8., 8., 19.);

#[derive(Clone, Copy)]
struct Block {
    lo: Vec3,
    hi: Vec3,
}

impl Block {
    fn overlaps(self, p: Vec3, size: Vec3) -> bool {
        let r = size.with_z(0.) * 0.5;
        (p + r.with_z(size.z)).cmpgt(self.lo).all() && (p - r).cmplt(self.hi).all()
    }

    // Отрезок от затылка до камеры, с запасом у стен на ближнюю плоскость.
    fn shorten(self, from: Vec3, delta: Vec3, end: f32) -> f32 {
        self.intersect(from, delta, end, 1.5)
    }

    fn intersect(self, from: Vec3, delta: Vec3, end: f32, margin: f32) -> f32 {
        let (mut start, mut exit) = (0_f32, end);
        for k in 0..3 {
            let a = self.lo[k] - from[k] - margin;
            let b = self.hi[k] - from[k] + margin;
            if delta[k].abs() < 0.0001 {
                if a > 0. || b < 0. {
                    return end;
                }
            } else {
                let (a, b) = (a / delta[k], b / delta[k]);
                start = start.max(a.min(b));
                exit = exit.min(a.max(b));
                if start > exit {
                    return end;
                }
            }
        }
        start
    }
}

#[derive(Clone, Default)]
struct Market {
    parked: (usize, usize, usize),
    open: Vec<bool>,
    blocks: Vec<Block>,
    goods: Vec<(Vec3, Prop)>,
    lamps: Vec<Vec3>,
    steam: Vec<Vec3>,
}

impl Market {
    fn free(&self, p: Vec3, size: Vec3) -> bool {
        (p.truncate().abs() + size.truncate() * 0.5).cmple(EDGE).all() && !self.blocks.iter().any(|b| b.overlaps(p, size))
    }

    fn nearest(&self, p: Vec3) -> Prop {
        self.model(p).map_or(Prop::Pot, |(_, kind)| kind)
    }

    /// В какую вещь превратится, стоя в `p`.
    fn model(&self, p: Vec3) -> Option<(Vec3, Prop)> {
        self.goods
            .iter()
            .filter(|x| x.0.distance_squared(p) <= 27. * 27.)
            .min_by(|a, b| a.0.distance_squared(p).total_cmp(&b.0.distance_squared(p)))
            .copied()
    }
}

impl Walk {
    pub(crate) fn hunts(&self) -> bool {
        self.visitors[self.local].role.hunter
    }
    /// Нужна ли сейчас эта кнопка: искатель вещью не станет, а прячущийся без фонаря.
    pub(crate) fn uses(&self, c: crate::settings::Ctl) -> bool {
        use crate::settings::Ctl;
        let hunter = self.hunts();
        match c {
            Ctl::Mask => !hunter,
            Ctl::Aim => hunter && self.time >= self.hide,
            Ctl::Paw => if hunter { self.time >= self.hide } else { self.visitors[self.local].mask.is_some() },
            _ => !hunter || self.time >= self.hide,
        }
    }
}

#[derive(Clone)]
struct Visitor {
    at: Vec3,
    face: Vec2,
    up: f32,
    grounded: bool,
    hop: Early,
    mask: Option<Prop>,
    role: hunt::Role,
    waypoint: Vec2,
    think: f32,
}

impl Visitor {
    fn new(i: usize) -> Self {
        let x = [0., -18., 18., -36., 36.][i % 5];
        Self {
            at: Vec3::new(x, -144. - 19. * (i / 5) as f32, 0.),
            face: Vec2::Y,
            up: 0.,
            grounded: true,
            hop: default(),
            mask: None,
            role: default(),
            waypoint: Vec2::ZERO,
            think: 0.,
        }
    }

    fn size(&self) -> Vec3 {
        self.mask.map_or(BODY, Prop::size)
    }

    fn input(&mut self, map: &Market, it: Intent) {
        if it.alt {
            let next = self.mask.is_none().then(|| map.nearest(self.at));
            if map.free(self.at, next.map_or(BODY, Prop::size)) {
                self.mask = next;
            }
        }
        if self.grounded && it.jump {
            self.up = 87.;
            self.grounded = false;
        }
        self.face = it.facing().or_else(|| it.mv.try_normalize()).unwrap_or(self.face);
    }

    fn step(&mut self, map: &Market, mv: Vec2) {
        let size = self.size();
        let shift = mv * STEP * if self.mask.is_some() { 68. } else { 92. };
        // На шаг приходится меньше единицы пути, даже когда он быстрый. На углу скользим вдоль свободной оси.
        for k in 0..2 {
            if shift[k] == 0. {
                continue;
            }
            let mut dest = self.at;
            dest[k] += shift[k];
            if map.free(dest, size) {
                self.at = dest;
            }
        }
        self.up = (self.up - 224. * STEP).max(-170.);
        let mut z = self.at.z + self.up * STEP;
        self.grounded = false;
        for b in &map.blocks {
            if !b.overlaps(self.at.with_z(z), size) {
                continue;
            }
            if self.up <= 0. {
                z = b.hi.z;
                self.grounded = true;
            } else {
                z = b.lo.z - size.z;
            }
            self.up = 0.;
        }
        if z <= 0. {
            self.up = 0.;
            self.grounded = true;
        }
        self.at.z = z.max(0.);
    }
}

#[derive(Component, Clone)]
struct Van;

#[derive(Resource, Clone)]
pub(crate) struct Walk {
    map: Arc<Market>,
    visitors: Vec<Visitor>,
    time: f32,
    flush: f32,
    remainder: f32,
    tour: bool,
    watching: bool,
    practice: bool,
    hide: f32,
    departure: f32,
    sheets: [Handle<Sheet3d>; 3],
    first: usize,
    pulse: Option<(f32, Vec<Vec3>)>,
    local: usize,
    done: bool,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(EachFrame, view::countdown.run_if(playing(G)))
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)));
    yard::plugin::<Walk, _>(app, view::paint);
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Walk>();
    r.comp::<Van>();
}

fn setup(mut y: Yard, clock: Res<RoundClock>, series: Res<MatchState>) {
    let leaves = y.enter();
    let (mut map, goods, mut city, van) = market::build();
    map.streets();
    let local = super::balkon::view::eyes(&y.roster);
    let practice = !clock.limit.is_finite() || y.roster.len() < 2;
    let first = (series.round + series.sub) % y.roster.len();
    let hide = (clock.limit / 6.).min(12.);
    let mut walk = Walk {
        map: Arc::new(map),
        visitors: y.roster.ids().map(Visitor::new).collect(),
        time: 0.,
        flush: 0.,
        remainder: 0.,
        done: false,
        local,
        tour: practice && y.roster.players[local].is_bot,
        watching: y.roster.players[local].is_bot,
        practice,
        hide,
        first,
        pulse: None,
        departure: if practice { f32::INFINITY } else { (clock.limit + hide) * 0.5 },
        sheets: default(),
    };
    if !practice {
        walk.visitors[first].role.hunter = true;
    }
    if walk.waiting() {
        crate::ui::hud_countdown(&mut y.commands, DespawnOnExit(G), "Ты искатель", "Подожди, пока все спрячутся");
    }
    let light = walk.light();
    yard::quarter(&mut city, -EDGE, EDGE);
    yard::lawn(&mut city, -EDGE, EDGE, -0.15);
    let [x, ymax] = EDGE.to_array();
    let corners = [Vec2::new(-x, -ymax), Vec2::new(x, -ymax), EDGE, Vec2::new(-x, ymax)];
    for i in 0..4 {
        if i == 1 {
            yard::fence(&mut city, corners[i], Vec2::new(x, -24.));
            yard::fence(&mut city, Vec2::new(x, 24.), corners[i + 1]);
        } else {
            yard::fence(&mut city, corners[i], corners[(i + 1) % 4]);
        }
    }
    let (_, city) = y.build(G, city, &leaves.0, light, Lay::Whole);
    let mut road = Shape::new(Vec2::ONE);
    lay(&mut road, (-x, x), (-ymax, ymax), 0., [0., 0., 1., 1.], Vec2::new(240., 180.), 1.);
    road.sky();
    let (_, road) = y.build(G, road, &leaves.1, light, Lay::Solid);
    let shadows = walk.map.blocks[..walk.map.parked.0].iter().filter(|b| b.lo.z < 1.).map(|b| ((b.lo + b.hi).truncate() * 0.5, b.hi - b.lo));
    y.shade(G, [-EDGE, EDGE], shadows, &[]);
    let sheet = y.clay(G, goods, light, Lay::Solid);
    y.commands.spawn((Van, Mesh2d(y.meshes.add(van.mesh())), MeshMaterial2d(sheet.clone()), bevy::camera::visibility::NoFrustumCulling, DespawnOnExit(G)));
    walk.sheets = [city, road, sheet];
    for (i, v) in walk.visitors.iter().enumerate() {
        let p = &y.roster.players[i];
        y.figure(G, i, i, (p.character, p.hat), v.at.truncate(), Disguised, None);
    }
    y.commands.insert_resource(walk);
}

fn bots(mut walk: ResMut<Walk>, roster: Res<Roster>, mut effects: ResMut<Effects>, mut input: ResMut<Intents>) {
    for i in roster.ids() {
        effects.set_paused(i, walk.visitors[i].role.hunter && walk.time < walk.hide);
        if !roster.players[i].is_bot { continue; }
        if !walk.practice {
            input.set(i, walk.bot(i, &effects));
            continue;
        }
        let v = &walk.visitors[i];
        let t = walk.time + (i * 3) as f32;
        let goal = market::ROUTE[((t / 3.) as usize + i) % market::ROUTE.len()];
        let mv = (goal - v.at.truncate()).clamp_length_max(1.);
        input.set(
            i,
            Intent { mv, jump: v.grounded && !walk.map.free(v.at + mv.extend(0.) * 3., v.size()), alt: (t % 9. > 6.) != v.mask.is_some(), ..default() },
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    (input, mut effects): (Res<Intents>, ResMut<Effects>),
    mut walk: ResMut<Walk>,
    mut actors: Query<(&mut Critter, &mut Transform)>,
    mut hud: ResMut<HudLine>,
    mut out: MessageWriter<RoundOver>,
    mut sound: MessageWriter<Sfx>,
) {
    let walk = &mut *walk;
    if walk.done {
        return;
    }
    let last = walk.time;
    walk.time = clock.elapsed;
    if !walk.practice {
        walk.events(last, &mut sound);
    }
    for (i, v) in walk.visitors.iter_mut().enumerate() {
        let mut it = input.get(i);
        if v.role.hunter {
            it.alt = false;
            it.jump &= walk.time >= walk.hide;
        }
        it.jump = v.hop.take(it.jump, v.grounded, time.delta_secs());
        v.input(&walk.map, it);
    }
    walk.remainder += time.delta_secs();
    while walk.remainder >= STEP {
        walk.remainder -= STEP;
        for (i, v) in walk.visitors.iter_mut().enumerate() {
            let held = v.role.hunter && walk.time < walk.hide;
            v.step(&walk.map, if held { Vec2::ZERO } else { input.get(i).mv });
        }
    }
    if !walk.practice {
        walk.clear_lane();
        for i in 0..walk.visitors.len() {
            if let Some(s) = walk.play(i, input.get(i), &mut effects) {
                sound.write(s);
            }
        }
    }
    walk.flush = (walk.flush - time.delta_secs()).max(0.);
    if walk.flush == 0. && walk.visitors.iter().any(|v| v.at.distance_squared(Vec3::new(190., -153., 71.)) < 35. * 35.) {
        walk.flush = 4.;
    }
    for (mut c, mut tf) in &mut actors {
        let v = &walk.visitors[c.player];
        tf.translation = v.at;
        c.anim = if v.mask.is_some() {
            Anim::Hidden
        } else if effects.has(c.player, Effect::Stun) {
            Anim::Fail
        } else if input.get(c.player).mv != Vec2::ZERO && (!v.role.hunter || walk.time >= walk.hide) {
            Anim::Run
        } else {
            Anim::Idle
        };
    }
    hud.0 = walk.status();
    if clock.time_up() || (!walk.practice && walk.remaining() == 0) {
        walk.done = true;
        out.write(walk.result());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_and_spawns() {
        let (map, models, city, van) = market::build();
        assert!(map.lamps.len() <= 24);
        assert!(map.goods.len() >= 250);
        let mut clashes = vec![];
        for &(at, p) in &map.goods {
            let touching = map.blocks.iter().filter(|b| b.overlaps(at, p.size())).count();
            if touching != 1 {
                clashes.push((at, p, touching));
            }
        }
        assert!(clashes.is_empty(), "{clashes:?}");
        assert!(map.blocks.iter().all(|b| b.lo.cmplt(b.hi).all()));
        for i in 0..10 {
            assert!(map.free(Visitor::new(i).at, BODY));
        }
        let mut kinds = Vec::new();
        for &(_, p) in &map.goods {
            if !kinds.contains(&p) {
                kinds.push(p);
            }
        }
        assert_eq!(kinds.len(), 32);
        assert!(models.faces().chain(city.faces()).chain(van.faces()).flatten().all(|v| v.is_finite()));
        println!("{} props, {} solids, {} lights, {} vertices", map.goods.len(), map.blocks.len(), map.lamps.len(), models.len() + city.len() + van.len());
    }

    #[test]
    fn no_standing_up_under_van_or_table() {
        let map = market::build().0;
        let alt = Intent { alt: true, ..default() };
        let mut v = Visitor::new(0);
        v.at = Vec3::new(-15., -32., 0.);
        v.input(&map, alt);
        assert_eq!(v.mask, Some(Prop::Pot));
        for _ in 0..56 {
            v.step(&map, Vec2::Y);
        }
        assert!(v.at.y.abs() < 1.);
        v.input(&map, alt);
        assert_eq!(v.mask, Some(Prop::Pot));
        for _ in 0..56 {
            v.step(&map, Vec2::Y);
        }
        v.input(&map, alt);
        assert_eq!(v.mask, None);
        let under = Vec3::new(146., 58., 0.);
        assert!(!map.free(under, BODY));
        assert!(map.free(under, Prop::Pot.size()));
    }

    fn jumps(map: &Market, start: [f32; 2], goals: &[[f32; 3]]) {
        let mut v = Visitor::new(0);
        v.at = Vec2::from(start).extend(0.);
        assert!(map.free(v.at, BODY));
        for &goal in goals {
            let goal = Vec3::from(goal);
            v.input(map, Intent { jump: true, ..default() });
            for _ in 0..110 {
                let mv = (goal - v.at).truncate().clamp_length_max(1.);
                v.step(map, mv);
                assert!(map.free(v.at, BODY), "пересечение в {:?}", v.at);
            }
            assert!(v.grounded && v.at.distance(goal) < 1.0, "цель {goal:?}, пришли в {:?}", v.at);
        }
    }

    #[test]
    fn reach_roofs_and_cargo_hold() {
        let map = market::build().0;
        jumps(&map, [-261., 99.], &[[-238., 99., 12.], [-218., 99., 24.], [-198., 99., 36.], [-228., 136., 41.]]);
        jumps(&map, [126., -152.], &[[126., -126., 12.], [126., -106., 24.], [126., -86., 36.], [126., -66., 48.], [147., -66., 60.], [162., -99., 71.]]);
        jumps(&map, [-34., -40.], &[[-34., -3., 13.]]);
        jumps(&map, [90., 68.], &[[70., 68., 12.], [51., 68., 24.], [31., 68., 36.], [11., 68., 48.], [-19., 85., 48.], [-20., 130., 52.]]);
    }

    #[test]
    fn can_cross_the_courtyard_and_hide_in_the_wardrobe() {
        let map = market::build().0;
        let mut v = Visitor::new(0);
        for _ in 0..145 {
            v.step(&map, Vec2::Y);
        }
        assert!(v.at.y > -35.);
        v.at = Vec3::new(-165., -108., 0.);
        for _ in 0..97 {
            v.step(&map, Vec2::NEG_X);
        }
        for _ in 0..14 {
            v.step(&map, Vec2::NEG_Y);
        }
        for _ in 0..48 {
            v.step(&map, Vec2::NEG_X);
        }
        assert!(v.at.x < -250.);
        assert!(map.free(v.at, BODY));
        assert!(!map.free(v.at + Vec3::Z * 7., BODY));
    }

    #[test]
    fn camera_stops_at_walls_but_sees_under_a_shelf() {
        let b = Block { lo: Vec3::new(-8., 10., 10.), hi: Vec3::new(8., 12., 14.) };
        assert_eq!(b.shorten(Vec3::Z * 12., Vec3::Y * 20., 1.), 8.5 / 20.);
        assert_eq!(b.shorten(Vec3::Z * 5., Vec3::Y * 20., 1.), 1.);
        assert_eq!(b.shorten(Vec3::Z * 12., -Vec3::Y * 20., 1.), 1.);
    }
}
