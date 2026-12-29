//! Чушпаны «Не глуши»: кто где стоит, сидит и висит, что у кого в лапах, и свои лапы перед глазами.
//!
//! Чушпаны симуляции не рисуются: их место — в осях машины. Вместо них стоят куклы, по одной на каждого, и несколько на охрану.
use std::collections::HashMap;

use super::scene::Scene;
use super::*;
use crate::{
    art::HATS,
    car_entry::{Armed, DURATION, Entry, SEAT, Seat},
    minigames::{
        balkon::view::{aimed, bare, flat_off, recoil},
        moves::Moves,
        paintball::view::fiddle,
    },
    zhiguli_car::{
        van as hull,
        Body as Model,
        props::{BOTTLE_NECK, SPOUT},
        van::{KEY, NECK, RADIATOR},
    },
};

/// Сколько охраны рисуем разом: ближний пост.
pub(super) const GUARDS: usize = 6;
/// Дальше лапы не достают: предмет берут на том же луче зрения, но ближе.
const ARM: f32 = 11.5;

impl Run {
    /// Охранник в этом месте: рисуем только ближайший пост.
    pub(super) fn guard(&self, slot: usize) -> Option<&Foe> {
        let near = |c: &road::Checkpoint| c.at.distance_squared(self.van.pos);
        let (post, _) = self.road.posts.iter().enumerate().min_by(|a, b| near(a.1).total_cmp(&near(b.1)))?;
        self.foes.iter().filter(|f| f.post as usize == post).nth(slot)
    }
    /// Что держит в лапах вместо ствола. Пока рука занята другим делом, вещь убрана за спину.
    fn load(&self, i: usize) -> Option<Ware> {
        let busy = !matches!(self.crew[i].grip, None | Some(Hold::Filler | Hold::Radiator | Hold::Fit(_)));
        self.ware(i).filter(|w| !busy && !matches!(w, Ware::Gun(..)))
    }
}

impl Stage for Run {
    const GAME: Game = G;
    fn light(&self) -> Light {
        Light::new([], Vec2::new(900., 5200.))
    }
    fn figure(&self, id: usize) -> usize {
        id.checked_sub(self.crew.len()).unwrap_or(usize::MAX)
    }
    fn guise(&self, i: usize, _: &Roster) -> Option<(usize, usize)> {
        let k = i.checked_sub(self.crew.len())?;
        let post = self.guard(k).map_or(0, |f| f.post as usize);
        // охрана — в ушанках
        Some(((k * 2 + post * 3 + 1) % CHARACTERS.len(), HATS.iter().position(|h| h.key == "ush").unwrap_or(1)))
    }
    fn armed(&self, i: usize) -> bool {
        self.weapon(i).is_some() && match self.crew.get(i) {
            Some(m) => m.down <= 0. && m.grip.is_none() && !matches!(m.stand, Stand::Seat(_)),
            None => true,
        }
    }
    fn weapon(&self, i: usize) -> Option<Weapon> {
        let Some(m) = self.crew.get(i) else { return self.guard(i - self.crew.len()).map(|f| f.weapon) };
        match self.ware(i) {
            Some(Ware::Gun(gun, _)) => Some(gun),
            None if m.knife => Some(Weapon::Knife),
            _ => None,
        }
    }
    fn carries(&self, i: usize) -> Option<(usize, f32)> {
        let m = self.crew.get(i)?;
        (self.load(i).is_some() || m.grip.is_some() || matches!(m.stand, Stand::Hang(_) | Stand::Ladder)).then_some((clay::AIM, 0.))
    }
    fn aim(&self, i: usize) -> Option<Vec3> {
        let Some(m) = self.crew.get(i) else { return self.guard(i - self.crew.len()).filter(|f| f.dead.is_none()).map(|f| look_dir(f.look)) };
        if m.stand == Stand::Ladder && !self.armed(i) {
            return Some(turn(Vec2::Y, self.van.yaw).extend(0.));
        }
        // без ствола висит грудью к двери, а не туда, куда глядит
        if let Stand::Hang(k) = m.stand && !self.armed(i) {
            let f = &van::FRAMES[k as usize];
            return Some(turn(-f.swing(self.van.doors[k as usize].angle), self.van.yaw).extend(0.));
        }
        m.on.then(|| self.ray(i, m.look).1)
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.crew.get(i).map_or(Vec2::ZERO, |m| m.pace * METRE)
    }
    fn moves(&self, i: usize) -> Option<&Moves> {
        self.crew.get(i).map(|m| &m.m)
    }
    fn gait(&self, i: usize) -> Option<moves::Footwork> {
        self.crew.get(i).map(|m| m.m.gait)
    }
    fn run(&self, i: usize) -> f32 {
        self.crew.get(i).map_or(0., |m| m.m.run)
    }
    fn low(&self, i: usize) -> bool {
        i.checked_sub(self.crew.len()).and_then(|k| self.guard(k)).is_some_and(|f| f.up < 0.5)
    }
    fn fallen(&self, i: usize) -> Option<Blow> {
        let f = self.guard(i.checked_sub(self.crew.len())?)?;
        f.dead.map(|_| f.blow)
    }
    fn tint(&self, _: usize) -> LinearRgba {
        LinearRgba::WHITE
    }
}

/// Куклы вместо чушпанов симуляции.
pub(super) fn enlist(commands: &mut Commands, art: &Art, roster: &Roster, people: &Query<Entity, With<Body>>) {
    let n = roster.len();
    for e in people {
        commands.entity(e).queue(flat_off).remove::<YSort>();
    }
    for i in 0..n + GUARDS {
        let (who, hat, color) = roster.players.get(i).map_or((0, 0, Color::WHITE), |p| (p.character, p.hat, p.color));
        let e = spawn_critter_look(commands, art, who, hat, 0, Some((n + i, color)), Vec2::ZERO);
        commands.entity(e).queue(flat_off).remove::<YSort>().insert((Puppet, DespawnOnExit(G)));
    }
}

/// Каждый — на своё место, вещи — им в лапы.
pub(super) fn stand(
    (run, sight): (Res<Run>, Res<Sight>),
    mut scene: ResMut<Scene>,
    bodies: Query<(&Body, &Transform), Without<Puppet>>,
    mut puppets: Query<(&mut Critter, &mut Transform), With<Puppet>>,
) {
    let n = run.crew.len();
    let mut at = vec![Transform::default(); n];
    for (b, tf) in &bodies {
        at[b.i] = Transform { translation: scene.feet(tf), rotation: Quat::IDENTITY, scale: Vec3::new(1., tf.scale.y, tf.scale.z) };
    }
    for (mut c, mut tf) in &mut puppets {
        let i = c.player - n;
        let (place, anim) = if let Some(m) = run.crew.get(i) {
            let glad = run.won == Some(true) && !m.rides();
            let anim = match () {
                _ if !m.on => Anim::Hidden,
                _ if m.down > 0. => Anim::Fail,
                // отставший голосует у дороги
                _ if m.away || glad => Anim::Win,
                _ => Anim::Idle,
            };
            (at[i], anim)
        } else {
            match run.guard(i - n) {
                Some(f) => (Transform::from_translation(scene.on(f.at.extend(0.))), Anim::Idle),
                None => (Transform::default(), Anim::Hidden),
            }
        };
        *tf = place;
        c.anim = anim;
    }
    for i in 0..n {
        scene.held[i] = held(&run, &scene, &sight, i, at[i].translation);
    }
}

/// Оси вещи (вперёд x, вверх z) — в оси камеры.
fn upright() -> Quat {
    Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y))
}

/// Где вещь того, кто её несёт или льёт из неё.
fn held(run: &Run, scene: &Scene, sight: &Sight, i: usize, feet: Vec3) -> Option<Transform> {
    let (m, ware) = (&run.crew[i], run.load(i)?);
    let van = scene.van.tf;
    // льёт: носик над горловиной, донышко поднимается
    let pour = match m.grip {
        Some(Hold::Filler) => Some((NECK + Vec3::new(0., 0.07, 0.07), -FRAC_PI_2)),
        Some(Hold::Radiator) => Some((RADIATOR + Vec3::new(0.05, 0., 0.13), PI)),
        _ => None,
    };
    if let Some((goal, yaw)) = pour {
        let spout = if matches!(ware, Ware::Water(_)) { BOTTLE_NECK } else { SPOUT };
        let rot = van.rotation * Quat::from_rotation_z(yaw) * Quat::from_rotation_y(m.work * 1.75);
        return Some(Transform::from_translation(van.transform_point(goal * METRE) - rot * (spout * METRE)).with_rotation(rot));
    }
    if ware == Ware::Book {
        let own = sight.eyes && sight.who == i;
        let eye = if own { sight.cam.translation } else { van.transform_point(run.eye(i).0 * METRE) };
        let yaw = sight.pages.desk.filter(|_| own).map_or(if own { sight.soft.x } else { m.look.x }, |d| sight.base + d);
        return Some(manual::desk(eye, yaw));
    }
    if sight.eyes && sight.who == i {
        let at = match ware {
            Ware::Wheel(_) => Vec3::new(0.4, -8.8, -11.5),
            Ware::Door(..) => Vec3::new(0., -9.5, -11.5),
            Ware::Can(_) => Vec3::new(3.4, -10.6, -10.),
            Ware::Medkit => Vec3::new(0.6, -8.2, -10.),
            _ => Vec3::new(3.2, -8.6, -10.),
        };
        let (step, _) = sight.stride.hands(m.m.run);
        let sway = (step * 1.6 + sight.drag * Vec2::new(2.2, -1.6)).extend(0.);
        // запаску и аптечку несут боком к себе, а не ребром
        let turn = Quat::from_rotation_z(match ware { Ware::Wheel(_) => 1.2, Ware::Medkit => 1.35, _ => 0. });
        return Some(sight.cam * Transform::from_translation(at + sway).with_rotation(upright() * turn));
    }
    let yaw = run.aim(i).map_or(m.look.x, |a| a.truncate().to_angle());
    let up = match ware {
        Ware::Wheel(_) => 10.,
        Ware::Door(..) => 11.,
        _ => 6.,
    };
    let rot = Quat::from_rotation_z(yaw);
    Some(Transform::from_translation(feet + rot * Vec3::new(8., 0., up)).with_rotation(rot))
}

/// Какой по часовой и куда водить мышью, пока держишься: это же рисует подсказка.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Way {
    /// Кругом: 1 — против часовой.
    Circle(f32),
    /// Туда-сюда; в одну сторону.
    Shuttle(Vec2),
    Stroke(Vec2),
}

impl Run {
    pub(super) fn way_of(&self, h: Hold) -> Way {
        match h {
            Hold::Nuts(w) => {
                let w = &self.van.wheels[w as usize];
                Way::Circle(if w.tyre == Some(Tyre::Whole) { -1. } else { 1. })
            }
            Hold::Bolts(_) => Way::Circle(1.),
            Hold::Key => Way::Stroke(Vec2::X),
            Hold::Lamp(_) | Hold::Glass => Way::Shuttle(Vec2::X),
            Hold::Glove | Hold::Filler | Hold::Radiator => Way::Stroke(Vec2::NEG_Y),
            Hold::Hood => Way::Stroke(if self.van.hood > 0.7 { Vec2::NEG_Y } else { Vec2::Y }),
            Hold::Bar(_) => Way::Stroke(Vec2::Y),
            _ => Way::Shuttle(Vec2::Y),
        }
    }
    /// Точка, за которую держится, в осях машины, м.
    fn knob(&self, i: usize) -> Option<Vec3> {
        let h = self.crew[i].grip?;
        self.spots(i).into_iter().find(|s| s.0 == h).map(|s| s.1)
    }
}

/// Где лапы на книге: обе держат края, одна уходит за листом, который в воздухе.
fn leafing(sight: &Sight) -> [Vec3; 2] {
    let (at, curl) = sight.pages.shown(sight.look.x);
    let mut at_ = manual::GRIPS;
    if let Some((t, p)) = manual::edge(at, curl).filter(|e| (0.08..0.92).contains(&e.0)) {
        at_[(t > 0.5) as usize] = p;
    }
    at_
}

/// Лапы перед глазами: ствол, вещь, рукоятка или пусто.
#[allow(clippy::too_many_arguments)]
pub(super) fn paws(
    time: Res<Time>,
    (run, view, prefs): (Res<Run>, Res<Eyes>, Res<crate::settings::Settings>),
    scene: Res<Scene>,
    mut sight: ResMut<Sight>,
    mut troupe: ResMut<Troupe>,
    mut sfx: MessageWriter<Sfx>,
) {
    let (dt, t, n) = (time.delta_secs(), time.elapsed_secs(), run.crew.len());
    let over = run.end.over();
    for (i, g) in troupe.gait.iter_mut().enumerate() {
        let shot = run.crew.get(i).map_or_else(|| run.guard(i - n).and_then(|f| f.shot), |m| m.shot.filter(|_| !m.knife));
        g.kick = if over { 0. } else { shot.map_or(0., |at| recoil(run.t - at)) };
        let armed = i < n && run.armed(i);
        if g.look.is_none() || !armed {
            (g.flair, g.trick) = default();
            continue;
        }
        let m = &run.crew[i];
        if let Some(s) = fiddle(g, &m.arms, m.m.run > 0. || over || m.works, dt).filter(|_| i == sight.who) {
            sfx.write(s);
        }
    }
    sight.drag *= (-11. * dt).exp();
    let (i, cam) = (sight.who, sight.cam);
    let m = &run.crew[i];
    troupe.hide = sight.eyes.then_some(i);
    troupe.grip = None;
    if !sight.eyes || matches!(m.stand, Stand::Seat(_)) && m.down <= 0. || !prefs.on(crate::settings::Opt::Model) {
        sight.reach = 0.;
        return;
    }
    let (step, swing) = sight.stride.hands(m.m.run);
    if run.armed(i) {
        sight.reach = 0.;
        let g = &troupe.gait[i];
        let hands = Hands { weapon: run.weapon(i), pull: g.kick, run: m.m.run, swing, trick: g.trick, ..default() };
        troupe.grip = Some(aimed(&cam, &view, 0.41, t, hands, step, sight.drag));
        return;
    }
    // точка мира — в осях глаза и не дальше вытянутой лапы
    let eye = cam.compute_affine().inverse();
    let near = |p: Vec3| {
        let q = eye.transform_point3(p);
        // за спиной рука не видна
        if q.z > -1. { Vec3::new(4., -9., -5.) } else { q.clamp_length_max(ARM) }
    };
    let low = [Vec3::new(4.6, -9.6, -6.), Vec3::new(-4.6, -9.6, -6.)];
    let ware = run.load(i);
    let goal = if let Some(h) = scene.held[i].filter(|_| ware.is_some()) {
        let on = |x: f32, y: f32, z: f32| near(h.transform_point(Vec3::new(x, y, z) * METRE));
        Some(match ware {
            Some(Ware::Wheel(_)) => [on(-0.29, -0.03, 0.1), on(0.29, -0.03, 0.1)],
            Some(Ware::Medkit) => [on(-0.15, 0., 0.1), on(0.15, 0., 0.1)],
            Some(Ware::Door(..)) => [on(-0.06, -0.36, 0.3), on(-0.06, 0.36, 0.3)],
            Some(Ware::Can(_)) => [on(-0.02, 0., 0.49), on(-0.12, 0.1, 0.1)],
            Some(Ware::Book) => leafing(&sight).map(|p| near(h.transform_point(p * METRE))),
            _ => [on(0., -0.08, 0.2), on(0., 0.08, 0.1)],
        })
    } else if m.stand == Stand::Ladder && m.grip.is_none() {
        // перебирает ступеньки: рука держит свою, пока та не уйдёт к груди, и берёт через одну
        let eye = m.feet() + m.tall();
        Some([0., 1.].map(|n| {
            let z = ((eye - 0.1 - hull::STEP_LOW) / hull::STEP_GAP * 0.5 - n * 0.5).floor() + n * 0.5;
            near(scene.van.at(Vec3::new(super::crew::LADDER.x + 0.09 * (1. - 2. * n), hull::LADDER_OUT, hull::STEP_LOW + z * 2. * hull::STEP_GAP)))
        }))
    } else if let Some(Hold::Nuts(w)) = m.grip {
        // обе лапы на плечах ключа и ходят вместе с ним
        let (tf, side) = (scene.van.wrench(&run.van, w as usize), cam.right());
        let ends = [1., -1.].map(|k| tf.transform_point(Vec3::new(0., 0.2, 1.9 * k)));
        let right = (ends[0] - ends[1]).dot(*side) >= 0.;
        Some([ends[!right as usize], ends[right as usize]].map(near))
    } else {
        run.knob(i).map(|p| {
            // к лобовому — вокруг стойки, а не сквозь дверь
            let p = if m.grip == Some(Hold::Glass) { Vec3::new(1.42, 0.74 * p.y.signum(), 1.5) } else { p };
            let hand = near(scene.van.at(p));
            let both = matches!(m.grip, Some(Hold::Jack(_) | Hold::Hood | Hold::Bar(_) | Hold::Mate(_) | Hold::Pins(_) | Hold::Fit(_) | Hold::Nuts(_) | Hold::Bolts(_)));
            [hand + Vec3::X * if both { 0.9 } else { 0. }, if both { hand + Vec3::new(-2.4, -0.5, 0.3) } else { low[1] }]
        })
    };
    let ease = |rate: f32| 1. - (-rate * dt).exp();
    sight.reach += (goal.is_some() as u8 as f32 - sight.reach) * ease(if goal.is_some() { 15. } else { 9. });
    if let Some(goal) = goal {
        // только взялся — лапа идёт снизу, а не с прошлого места
        if sight.reach < 0.3 {
            sight.paws = goal;
        }
        for (p, g) in sight.paws.iter_mut().zip(goal) {
            *p += (g - *p) * ease(28.);
        }
    }
    let push = Vec3::new(-sight.hand.x, sight.hand.y, 0.) * if m.works { 1. } else { 0. };
    if sight.reach > 0.04 {
        let k = smooth(sight.reach);
        let grasp = std::array::from_fn(|n| low[n].lerp(sight.paws[n] + if n == 0 || ware.is_none() { push } else { Vec3::ZERO }, k));
        troupe.grip = Some(aimed(&cam, &view, 1., t, Hands { grasp: Some(grasp), ..default() }, Vec2::ZERO, Vec2::ZERO));
    } else {
        troupe.grip = Some(bare(&cam, &view, t, &sight.stride));
    }
}

/// Кто сидит в кабине: водитель держит руль, оба тянутся к ключу, бардачку и ручке двери.
#[allow(clippy::too_many_arguments)]
pub(super) fn ride(
    (time, run, cast): (Res<Time>, Res<Run>, Res<Cast>),
    (scene, mut sight, prefs): (Res<Scene>, ResMut<Sight>, Res<crate::settings::Settings>),
    mut mirrors: ResMut<crate::mirrors::Mirrors>,
    mut troupe: ResMut<Troupe>,
    mut clays: ResMut<Assets<Clay>>,
    (mut fit, mut arms): (Local<HashMap<(usize, usize), f32>>, Local<HashMap<usize, Armed>>),
    cams: Query<&Transform, (With<Camera2d>, Without<Skin>)>,
    mut skins: Query<(&Skin, &mut Mesh2d, &mut Transform, &mut Visibility)>,
) {
    let Ok(cam) = cams.single() else { return };
    // оглушённому глаза опустил `act`
    sight.cam = *cam;
    let dt = time.delta_secs();
    let ease = |rate: f32| 1. - (-rate * dt).exp();
    let (hide, van) = (troupe.hide, &scene.van);
    for (i, m) in run.crew.iter().enumerate() {
        // сидящий в кузове — тот же пассажир, развёрнутый лицом назад
        let Stand::Seat(at) = m.stand else {
            arms.remove(&i);
            continue;
        };
        let k = at.min(1);
        let (spin, back) = if at < 2 { (Quat::IDENTITY, 0.) } else { (Quat::from_rotation_z(PI), PI) };
        let shift = Transform::from_translation((super::crew::seat(at).extend(0.) - spin * super::crew::seat(k).extend(0.)) * METRE).with_rotation(spin);
        let g = &mut troupe.gait[i];
        let Some((who, cap, gun)) = g.look.filter(|_| m.on && m.down <= 0.) else { continue };
        let own = hide == Some(i);
        let mesh = if own {
            let Some(body) = cast.bodies.get(&(who, gun)).or_else(|| cast.bodies.get(&(who, None))) else { continue };
            body
        } else {
            &g.meshes[g.far as usize]
        };
        let model = &cast.models[CHARACTERS[who].key];
        let (cap, worn) = (if own { 0 } else { cap }, cap);
        let entry = Entry { body: Model::Gazelle, seat: Seat::BOTH[k as usize], front: false, from: Vec2::ZERO, time: DURATION, exiting: false, out: false };
        // высокая шапка прячется под крышу
        let mut fit = |cap: usize| {
            let hat = (cap > 0).then(|| (cap, &*cast.models[HATS[cap].key]));
            (hat, *fit.entry((who, cap)).or_insert_with(|| ((1.96 * METRE - SEAT.z - entry.cab().z) / model.crown(hat)).min(1.)))
        };
        let (hat, scale) = fit(cap);
        let look = if own {
            let way = van.tf.rotation.inverse() * *cam.forward();
            Vec2::new(wrap(way.y.atan2(way.x) - back), way.z.clamp(-1., 1.).asin())
        } else {
            Vec2::new(wrap(m.look.x - van.yaw - back), m.look.y)
        };
        // плечом к плечу с тем, кто читает: морду в чужую книгу не суёт
        let aside = hide.filter(|&h| !own && at >= 2 && run.reads(h)).and_then(|h| if let Stand::Seat(s @ 2..) = run.crew[h].stand { Some(if at > s { 1. } else { -1. }) } else { None });
        let shift = shift * Transform::from_xyz(0., aside.unwrap_or(0.) * 0.18 * METRE, 0.);
        let look = aside.map_or(look, |s| Vec2::new((look.x * s).max(0.45) * s, look.y));
        let arm = arms.entry(i).or_default();
        let gun = gun.filter(|g| *g != Weapon::Knife && m.grip.is_none());
        let covers = entry.covers(look.x);
        arm.gun = gun;
        arm.out += (gun.is_some() as u8 as f32 - arm.out) * ease(9.);
        arm.tip += (!covers as u8 as f32 - arm.tip) * ease(10.);
        (arm.look, arm.kick) = (look, g.kick);
        // правая — первая, как в `Entry::pose`
        let near = if k == 0 { 0 } else { 1 };
        let task = match m.grip {
            Some(Hold::Key) => Some((near, KEY + Vec3::new(-0.03, 0., 0.))),
            Some(Hold::Handle(_)) => run.knob(i).map(|p| (1 - near, p)),
            Some(_) => run.knob(i).map(|p| (near, p)),
            None if at == 0 && van.lever.grabbed() => Some((0, crate::zhiguli_car::brake_grip(Model::Gazelle, van.lever.up))),
            None => None,
        };
        // книгу держит за оба края, а лист ведёт той лапой, на чьей он стороне
        let book = scene.held[i].filter(|_| run.reads(i)).map(|h| {
            let back = van.tf.compute_affine().inverse();
            if own { leafing(&sight) } else { manual::GRIPS }.map(|p| back.transform_point3(h.transform_point(p * METRE)) / METRE)
        });
        for side in 0..2 {
            let to = book.map(|b| (side, b[side])).or(task.filter(|t| t.0 == side));
            if let Some((_, p)) = to {
                arm.reach[side].0 = shift.compute_affine().inverse().transform_point3(p * METRE) + Vec3::new(sight.hand.y, sight.hand.x, sight.hand.y) * if own && m.works { 0.5 } else { 0. };
            }
            arm.reach[side].1 += (to.is_some() as u8 as f32 - arm.reach[side].1) * ease(14.);
        }
        if own && crate::mirrors::real(&prefs) {
            let (hat, scale) = fit(worn);
            let (base, pose) = entry.pose(model, hat, look.x, time.elapsed_secs(), scale, van.helm, false, arm);
            mirrors.me = Some((van.tf * shift * base, pose));
        }
        let (base, mut pose) = entry.pose(model, hat, look.x, time.elapsed_secs(), scale, van.helm, own, arm);
        pose.slide = 0.92 * ((g.kick - 0.32) / 0.68).max(0.);
        g.nose = gun.map(|gun| (van.tf * shift * base).transform_point(model.nose(&pose, gun)));
        for skin in &g.skins {
            if let Some(m) = clays.get_mut(skin) {
                let (tint, open) = (m.tint, m.open);
                Clay::animate(m, &pose, tint, open);
            }
        }
        for (_, mut shape, mut tf, mut vis) in skins.iter_mut().filter(|x| x.0.0 == i) {
            shape.set_if_neq(Mesh2d(mesh.clone()));
            *tf = van.tf * shift * base;
            vis.set_if_neq(Visibility::Visible);
        }
    }
}
