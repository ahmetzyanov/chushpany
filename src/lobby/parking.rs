//! --parking: одна машина, без ботов, доски, оружия и перехода в ночь.
//! Хозяин выбирает локацию, остальные получают её обычным снимком лобби.
use std::sync::LazyLock;

use super::*;
use crate::{
    car_entry::{DURATION, Entry, HANDLE, HINGE, METRE, SCALE, SEAT},
    clay::Clay,
    zhiguli_car as car,
    art::ArtLoader,
    minigames::{
        balkon::view::{Cast, Skin, Troupe, sprite},
        moves::Ground,
        zelenka::Wall,
    },
    space::{Light, Shape, Sheet3d, mark::SOLID},
};
use bevy::camera::visibility::NoFrustumCulling;

const CAR: [[Vec3; 2]; 1] = [[Vec3::new(-41., -16., 0.), Vec3::new(41., 16., 27.)]];
static LOT: LazyLock<Ground> = LazyLock::new(|| {
    let rect = Rect { min: CAR[0][0].truncate(), max: CAR[0][1].truncate() };
    let wall = Wall { rect, sprite: rect, cell: 0, vertical: false };
    Ground::new(vec![wall], |_| CAR[0][1].z, CAR.to_vec(), Vec2::new(112., 92.))
});

impl LobbySim {
    pub fn open_parking(&mut self) {
        self.parking = Some(Lot::default());
    }

    pub(super) fn obstacles(&self) -> &[[Vec3; 2]] {
        if self.parking.is_some() { &CAR } else { &SOLIDS }
    }
}

pub(super) const LOOK: Vec2 = Vec2::new(-1.33, -0.16);

pub(super) fn spawn(p: &mut LPlayer, k: usize) {
    // Первый сразу у ручки, зрители чуть в стороне.
    p.pos = Vec2::new(-7. + k.div_ceil(2) as f32 * if k.is_multiple_of(2) { 14. } else { -14. }, if k == 0 { 29. } else { 53. });
    p.look = if k == 0 { LOOK } else { Vec2::new((-p.pos.y).atan2_x(-p.pos.x), -0.16) };
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Lot {
    driver: Option<(u8, Entry)>,
}

impl Lot {
    pub fn entry(self, slot: u8) -> Option<Entry> {
        self.driver.filter(|d| d.0 == slot).map(|d| d.1)
    }

    pub fn leave(&mut self, slot: u8) {
        if self.entry(slot).is_some() {
            self.driver = None;
        }
    }

    fn can_enter(self, p: &LPlayer) -> bool {
        let near = (HINGE + HANDLE).truncate() - p.pos;
        self.driver.is_none() && p.pos.y > HINGE.y && near.length() <= 16. && p.m.ground && p.m.act == Gait::Walk
    }

    pub fn hint(self, p: &LPlayer) -> Option<Icon> {
        // В салоне подсказка по центру закрывала бы приборы.
        self.can_enter(p).then_some(Icon::Next)
    }

    pub fn step(&mut self, players: &mut [LPlayer], input: impl Fn(u8) -> Intent, dt: f32) {
        // Порядок игроков общий: если двое нажали одновременно, место займёт первый.
        for p in players {
            let mut it = input(p.slot);
            let (look, way) = unpack(it.aim).unwrap_or((p.look, Vec2::ZERO));
            if it.alt && self.can_enter(p) {
                self.driver = Some((p.slot, Entry::new(p.pos)));
                p.m = Moves { ground: true, ..default() };
                p.go = Vec2::ZERO;
                p.moving = false;
            }
            if let Some(mut entry) = self.entry(p.slot) {
                let done = entry.advance(it.alt, dt);
                p.pos = entry.position().truncate();
                self.driver = (!done).then_some((p.slot, entry));
                continue;
            }
            p.look = look;
            let ahead = p.ahead();
            it.mv = ahead * way.y - ahead.perp() * way.x;
            let stride = it.mv * SPEED * p.m.pace() * dt;
            let (next, _) = p.m.step(&LOT, p.pos, stride, ahead, &it, SPEED, dt);
            p.go = (next - p.pos) / dt.max(0.001);
            p.moving = p.go.length_squared() > 0.01;
            p.pos = next;
        }
    }

    pub fn save(self, w: &mut W) {
        w.u8(b'P').bool(self.driver.is_some());
        if let Some((slot, e)) = self.driver {
            w.u8(slot).f32(e.from.x).f32(e.from.y).f32(e.time).bool(e.exiting);
        }
    }

    pub fn load(r: &mut R, players: &[LPlayer]) -> Option<Self> {
        if r.u8()? != b'P' {
            return None;
        }
        let driver = if r.bool()? {
            let slot = r.u8()?;
            let e = Entry { from: Vec2::new(r.f32()?, r.f32()?), time: r.f32()?, exiting: r.bool()? };
            if !(0.0..=DURATION).contains(&e.time) || !e.from.is_finite() || !players.iter().any(|p| p.slot == slot) {
                return None;
            }
            Some((slot, e))
        } else {
            None
        };
        Some(Self { driver })
    }
}

pub(super) fn light() -> Light {
    Light::new([Vec3::new(12., 26., 100.), Vec3::new(-30., -26., 82.)], Vec2::new(110., 380.))
}

#[derive(Component)]
pub(super) struct Door;

#[derive(Component)]
pub(super) struct Glass;

pub(super) fn setup(commands: &mut Commands, meshes: &mut Assets<Mesh>, sheets: &mut Assets<Sheet3d>, ld: &mut ArtLoader, images: &mut Assets<Image>, shadow: &Handle<Image>) {
    let scope = DespawnOnExit(AppState::Lobby);
    let sheet = sheets.add(Sheet3d { light: light(), tint: car::enamel(8).into(), ..Sheet3d::new(ld.load("zhiguli-car.webp", true)) });
    let put = |mesh: Handle<Mesh>| (Mesh2d(mesh), MeshMaterial2d(sheet.clone()), NoFrustumCulling, scope.clone());
    commands.spawn(put(meshes.add(ground().mesh())));
    commands.spawn((sprite(shadow, Vec2::new(110., 56.), Color::BLACK), Transform::from_xyz(0., 0., 0.12), scope.clone()));

    let body = Transform::from_scale(Vec3::splat(SCALE));
    let mut door = car::Door::new();
    let [shell, glass] = car::shell(Some(&mut door));
    let cabin = car::cabin(Some(&mut door));
    commands.spawn((put(meshes.add(shell.mesh())), body));
    commands.spawn((put(meshes.add(glass.mesh())), body, Glass));
    commands.spawn((put(meshes.add(cabin.mesh())), body));
    commands.spawn((put(meshes.add(car::helm().mesh())), body * car::wheel_at()));
    commands.spawn((put(meshes.add(car::pine().mesh())), body * Transform::from_translation(car::at([0.19, 1.245, 0.]))));
    let tire = meshes.add(car::wheel().mesh());
    for hub in car::WHEELS {
        commands.spawn((put(tire.clone()), body.with_translation(hub.extend(car::RIM) * METRE)));
    }
    for (mut part, pane) in [(door.panel, false), (door.glass, true)] {
        part.place(0, &body.with_translation(-HINGE));
        let mut entity = commands.spawn((put(meshes.add(part.mesh())), Transform::from_translation(HINGE), Door));
        if pane {
            entity.insert(Glass);
        }
    }

    let dial = ld.load("zhiguli-dial.webp", true);
    let needle = ld.load("zhiguli-needle.webp", true);
    let blank = images.add(car::gauge());
    let face = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Y, Vec3::Z, Vec3::NEG_X));
    for (k, (p, r)) in car::DIALS.into_iter().enumerate() {
        let size = Vec2::splat(2. * r * METRE);
        let tf = Transform::from_translation(car::at(p) * SCALE).with_rotation(face);
        commands.spawn((sprite(if k == 0 { &dial } else { &blank }, size, Color::WHITE), tf, scope.clone()));
        let angle = std::f32::consts::PI * [-0.75, -0.75, 0.18, 0.][k];
        let hand = tf.with_translation(tf.translation - Vec3::X * 0.12).with_rotation(face * Quat::from_rotation_z(angle));
        commands.spawn((sprite(&needle, size, Color::WHITE), hand, scope.clone()));
    }
}

/// У общей труппы уже есть шапка, контур и сетка одних лап для вида из глаз.
/// Меняем только позу и место водителя, остальные ходят как обычно.
pub(super) fn animate(
    sim: Res<LobbySim>,
    cast: Res<Cast>,
    troupe: Res<Troupe>,
    mut clays: ResMut<Assets<Clay>>,
    mut fit: Local<Option<(usize, usize, f32)>>,
    mut doors: Query<&mut Transform, With<Door>>,
    mut glass: Query<&mut Visibility, (With<Glass>, Without<Skin>)>,
    mut skins: Query<(&Skin, &mut Mesh2d, &mut Transform, &mut Visibility), Without<Door>>,
) {
    let Some(lot) = sim.parking else { return };
    for mut tf in &mut doors {
        *tf = lot.driver.map_or(Transform::from_translation(HINGE), |(_, e)| e.door());
    }
    // Из салона убираем растр стёкол только у самого водителя, как в гонке.
    let eyes = troupe.hide.and_then(|i| sim.players.get(i)).and_then(|p| lot.entry(p.slot));
    let inside = eyes.is_some_and(|e| e.position().y < HINGE.y);
    for mut vis in &mut glass {
        vis.set_if_neq(if inside { Visibility::Hidden } else { Visibility::Visible });
    }
    let Some((slot, e)) = lot.driver else { return };
    let Some(i) = sim.players.iter().position(|p| p.slot == slot) else { return };
    let Some(g) = troupe.gait.get(i) else { return };
    let Some((who, cap, _)) = g.look else { return };
    let mesh = if troupe.hide == Some(i) {
        let Some(paws) = cast.paws.get(&(who, None)) else { return };
        paws
    } else {
        &g.meshes[g.far as usize]
    };
    let model = &cast.models[CHARACTERS[who].key];
    let hat = (cap > 0).then(|| (cap, &*cast.models[HATS[cap].key]));
    // Высокую шапку прячем под крышу. Макушка ищется по всей сетке, поэтому один раз на образ.
    let scale = match *fit {
        Some((c, h, scale)) if (c, h) == (who, cap) => scale,
        _ => {
            let scale = ((1.385 * METRE - SEAT.z) / model.crown(hat)).min(1.);
            *fit = Some((who, cap, scale));
            scale
        }
    };
    let (base, pose) = e.pose(model, hat, sim.players[i].look.x, sim.clock, scale);
    for skin in &g.skins {
        if let Some(mut s) = clays.get_mut(skin) {
            s.pose = pose.clone();
        }
    }
    for (skin, mut shape, mut tf, mut vis) in &mut skins {
        if skin.0 == i {
            shape.set_if_neq(Mesh2d(mesh.clone()));
            *tf = base;
            *vis = Visibility::Visible;
        }
    }
}

fn ground() -> Shape {
    let mut lot = Shape::new(Vec2::ONE);
    let trim = Vec3::new(0.55, 0.61, 0.65);
    let asphalt = Vec3::new(0.11, 0.14, 0.18);
    let bar = |s: &mut Shape, at, size, color| s.bar(&Transform::from_translation(at), size, color, SOLID, 0.);
    let v = Vec3::new;
    lot.sky();
    bar(&mut lot, v(0., 0., -1.), v(480., 480., 2.), asphalt);
    for i in -2..=2 {
        let y = i as f32 * 54.;
        bar(&mut lot, v(0., y + 27., 0.), v(88., 1., 0.2), trim);
        bar(&mut lot, v(45., y, 1.), v(4., 34., 2.), trim);
    }
    lot
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minigames::paintball::pack;

    const DT: f32 = 1. / 60.;

    fn pair() -> LobbySim {
        let mut sim = LobbySim::new(Night::default(), 9);
        sim.open_parking();
        for slot in [3, 7] {
            sim.join(&Joined { slot, name: format!("чушпан {slot}"), character: 0, hat: 0 });
        }
        assert_eq!(sim.players.len(), 2);
        sim
    }

    fn take(_: u8) -> Intent {
        Intent { alt: true, ..default() }
    }

    fn idle(_: u8) -> Intent {
        Intent::default()
    }

    #[test]
    fn parking_snapshot_keeps_door_and_driver_in_step() {
        let mut sim = pair();
        let from = sim.players[0].pos;
        assert_eq!(LobbySim::decode(&sim.encode()), Some(sim.clone()));
        sim.step(take, DT);
        for _ in 0..85 {
            sim.step(idle, DT);
        }
        let entry = sim.parking.unwrap().entry(3).unwrap();
        assert!(entry.door().transform_point(HANDLE).y > 28.);
        let mut guest = LobbySim::decode(&sim.encode()).unwrap();
        // Вошёл посреди посадки. Даже при зажатом ходе и прыжках посадка не прерывается.
        for tick in 0..360 {
            let input = |slot| Intent {
                alt: slot == 3 && (tick == 1 || tick == 140),
                jump: slot == 3 && tick < 130,
                aim: pack(LOOK, if slot == 3 && tick < 130 { Vec2::Y } else { Vec2::ZERO }),
                ..default()
            };
            sim.step(input, DT);
            guest.step(input, DT);
            assert_eq!(sim.encode(), guest.encode());
            assert!(!sim.go);
            if tick == 130 {
                assert_eq!(sim.players[0].pos, SEAT.truncate());
                assert!(sim.parking.unwrap().entry(3).unwrap().seated());
                assert_eq!(LobbySim::decode(&sim.encode()), Some(sim.clone()));
            }
        }
        assert!(sim.parking.unwrap().driver.is_none());
        assert_eq!(sim.players[0].pos, from);
        sim.step(take, DT);
        assert!(sim.parking.unwrap().entry(3).is_some());
    }

    #[test]
    fn parking_one_driver_and_disconnect_releases_seat() {
        let mut sim = pair();
        sim.step(|slot| if slot == 7 { take(slot) } else { idle(slot) }, DT);
        assert!(sim.parking.unwrap().driver.is_none());
        sim.players[1].pos = Vec2::new(3., 25.);
        sim.step(take, DT);
        let lot = sim.parking.unwrap();
        assert!(lot.entry(3).is_some());
        assert!(lot.entry(7).is_none());
        assert!(lot.hint(&sim.players[1]).is_none());
        for _ in 0..200 {
            sim.step(idle, DT);
        }
        let seated = sim.parking.unwrap();
        assert!(seated.entry(3).unwrap().seated());
        assert!(sim.players.iter().all(|p| seated.hint(p).is_none()));
        let mut snapshot = sim.encode();
        snapshot.pop();
        assert!(LobbySim::decode(&snapshot).is_none());
        sim.leave(3);
        sim.step(take, DT);
        assert!(sim.parking.unwrap().entry(7).is_some());
    }
}
