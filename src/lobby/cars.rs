//! Машины паркинга на экране: кузова, огни, седоки, камера в салоне и моторы. Где они стоят и как едут — `parking.rs`,
//! как лезут внутрь — `car_entry.rs`, сама модель и её огни — `zhiguli_car.rs`, те же, что в «Жигулях».
use std::collections::{HashMap, VecDeque};

use bevy::{
    audio::{AudioPlayer, AudioSink, AudioSinkPlayback, PlaybackSettings, Volume},
    camera::visibility::NoFrustumCulling,
};

use super::{parking::clear, plan::*, view::{Scene, Sight}, *};
use crate::{
    art::ArtLoader,
    audio::AudioSettings,
    car_entry::{Armed, CLOSE, DURATION, Entry, HINGE, LOW, METRE, SCALE, SEAT as CUSHION, SILL, Seat},
    clay::Clay,
    flow::Paused,
    minigames::{
        balkon::view::{Cast, LENS, Skin, Stage, Troupe, smooth, sprite},
        weapons::SWAP,
        zhiguli::dir,
    },
    motor::{Gearbox, Mix, Motors, Tone},
    space::{Light, Sheet3d},
    zhiguli_car::{self as car, Fire},
    zhiguli_tune::{self, Kit},
};

/// Машина, какой она видна в этом кадре.
#[derive(Clone, Default)]
struct Seen {
    tf: Transform,
    /// Насколько повернулись передние и задние колёса; руль — в радианах, плюс — влево.
    roll: Vec2,
    helm: f32,
    lever: crate::car_entry::Lever,
    /// Крен кузова от толчков в зажатую дверь.
    rock: f32,
    motor: Gearbox,
    /// Оружие в левом и правом окне.
    arms: [Armed; 2],
    track: [Option<Vec3>; 4],
}

#[derive(Resource, Default)]
pub(super) struct Fleet {
    cars: Vec<Seen>,
    marks: VecDeque<[Vec3; 4]>,
    paint: Vec<Handle<Sheet3d>>,
    /// Что на машинах навешано и сетки под это: кузов, стёкла, две двери с их стёклами, колесо, салон и руль.
    kits: Vec<(Option<u16>, Kit, [Handle<Mesh>; 9])>,
    /// Во сколько раз ужать чушпана в шапке, чтобы влез под крышу: считается по всем вершинам, поэтому один раз на образ.
    fit: HashMap<(usize, usize), f32>,
}

/// Деталь машины с этим номером.
#[derive(Component)]
pub(super) struct Piece(usize, What);
#[derive(Clone, Copy, PartialEq)]
enum What {
    Shell,
    Glass,
    Cabin,
    Helm,
    Brake,
    Wheel(usize),
    /// Передняя дверь и стекло в ней.
    Door(Seat),
    Pane(Seat),
    Shadow,
    Fire(Fire),
    /// Приборы, стрелки и ёлочка — одни на всех, в той машине, где сижу я.
    Dial(usize),
    Hand(usize),
    Pine,
}

pub(super) fn setup(commands: &mut Commands, meshes: &mut Assets<Mesh>, sheets: &mut Assets<Sheet3d>, ld: &mut ArtLoader, images: &mut Assets<Image>, (dot, motors): (&Handle<Image>, Option<&mut Assets<Motors>>)) {
    let scope = DespawnOnExit(AppState::Lobby);
    let image = ld.load("zhiguli-car.webp", true);
    let fires = Fire::ALL.map(|f| (f, f.image(images)));
    let hidden = || (Transform::default(), Visibility::Hidden, scope.clone());
    let (mut paint, mut kits) = (vec![], vec![]);
    let lever = meshes.add(car::brake().mesh());
    for k in 0..parking::MOST {
        let sheet = sheets.add(Sheet3d { light: garage::light(), ..Sheet3d::new(image.clone()) });
        // сетки пока пустые: что навешано, скажет подвал (`outfit`)
        let own: [Handle<Mesh>; 9] = std::array::from_fn(|_| meshes.reserve_handle());
        let [shell, glass, left, lp, right, rp, tire, cabin, helm] = &own;
        let solid = [(What::Shell, shell), (What::Glass, glass), (What::Door(Seat::Driver), left), (What::Pane(Seat::Driver), lp),
            (What::Door(Seat::Passenger), right), (What::Pane(Seat::Passenger), rp), (What::Cabin, cabin), (What::Helm, helm), (What::Brake, &lever)];
        for (what, mesh) in solid.into_iter().chain((0..4).map(|w| (What::Wheel(w), tire))) {
            commands.spawn((Piece(k, what), Mesh2d(mesh.clone()), MeshMaterial2d(sheet.clone()), NoFrustumCulling, hidden()));
        }
        commands.spawn((Piece(k, What::Shadow), sprite(dot, Vec2::new(74., 38.), Color::BLACK.with_alpha(0.85)), hidden()));
        for (fire, image) in &fires {
            let (size, color) = fire.look(&Kit::default());
            commands.spawn((Piece(k, What::Fire(*fire)), sprite(image, size, color), hidden()));
        }
        kits.push((None, Kit::default(), own));
        paint.push(sheet);
    }
    if std::env::var_os("CHUSHPANY_VAN").is_some() {
        let stand = sheets.add(Sheet3d { light: garage::light(), ..Sheet3d::new(image.clone()) });
        car::van::stage(commands, meshes, stand, scope.clone());
    }
    commands.spawn((Piece(0, What::Pine), Mesh2d(meshes.add(car::pine().mesh())), MeshMaterial2d(paint[0].clone()), NoFrustumCulling, hidden()));
    let (dial, needle, blank) = (ld.load("zhiguli-dial.webp", true), ld.load("zhiguli-needle.webp", true), images.add(car::gauge()));
    for (k, (_, r)) in car::DIALS.into_iter().enumerate() {
        let size = Vec2::splat(2. * r * car::U);
        commands.spawn((Piece(0, What::Dial(k)), sprite(if k == 0 { &dial } else { &blank }, size, Color::WHITE), hidden()));
        commands.spawn((Piece(0, What::Hand(k)), sprite(&needle, size, Color::WHITE), hidden()));
    }
    if let Some(motors) = motors {
        commands.spawn((AudioPlayer(motors.add(Motors::default())), PlaybackSettings::ONCE.with_volume(Volume::SILENT), scope));
    }
    commands.insert_resource(Fleet { paint, kits, ..default() });
}

/// Машины расставили заново или в подвал зашёл гость: собрать кузова под их наборы.
pub(super) fn outfit(sim: Res<LobbySim>, mut fleet: ResMut<Fleet>, mut meshes: ResMut<Assets<Mesh>>) {
    for (c, (seed, kit, own)) in sim.cars.iter().zip(&mut fleet.kits).filter(|(c, k)| k.0 != Some(c.car.kit)) {
        (*seed, *kit) = (Some(c.car.kit), Kit::roll(c.car.kit));
        let mut doors = car::Door::pair();
        let [shell, glass] = car::shell(Some(&mut doors), kit);
        let cabin = car::cabin(Some(&mut doors), kit.body);
        for (door, seat) in doors.iter_mut().zip(Seat::BOTH) {
            let hinge = Transform::from_translation(-seat.mirror(HINGE + kit.body.cab() * METRE) / SCALE);
            door.panel.place(0, &hinge);
            door.glass.place(0, &hinge);
        }
        let [left, right] = doors;
        for (h, s) in own.iter().zip([shell, glass, left.panel, left.glass, right.panel, right.glass, zhiguli_tune::wheel(kit), cabin, car::helm(kit.body)]) {
            let _ = meshes.insert(h.id(), s.mesh());
        }
    }
}

/// Место сглаживает сеть, поворот, колёса и руль — мы.
pub(super) fn watch(time: Res<Time>, (sim, net): (Res<LobbySim>, Res<crate::net::Net>), mut fleet: ResMut<Fleet>, at: Query<(&CarAt, &Transform)>, mut out: MessageWriter<Sfx>) {
    let dt = time.delta_secs();
    // машины расставили заново — старые повороты ни к чему
    let fresh = fleet.cars.len() != sim.cars.len();
    let Fleet { cars, kits, marks, .. } = &mut *fleet;
    cars.resize(sim.cars.len(), default());
    for (CarAt(k), tf) in &at {
        let (Some(c), Some(s)) = (sim.cars.get(*k), cars.get_mut(*k)) else { continue };
        let far = s.tf.translation.distance(tf.translation) > 60.;
        // крен от толчков в дверь — поверх сглаженного поворота
        let was = s.tf.rotation * Quat::from_rotation_x(-s.rock);
        let rot = if fresh || far { tf.rotation } else { was.slerp(tf.rotation, 1. - (-35. * dt).exp()) };
        s.rock = c.occupants().map(|(_, e)| e.rock()).sum();
        s.tf = Transform::from_translation(tf.translation).with_rotation(rot * Quat::from_rotation_x(s.rock));
        s.tf.translation.z -= LOW;
        let (u, along) = (c.car.pedals, c.car.vel.dot(dir(c.car.yaw)));
        let turn = along * dt / car::RIM;
        let burnout = c.both && c.car.burn >= 1.;
        s.roll += if burnout {
            Vec2::new(if c.car.drives_front() { 1. } else { 0. }, 1.) * (dt * 53.)
        } else {
            c.car.wheel_rates() * turn
        };
        // Следы сохраняются при отпускании тормоза. Не соединяем телепорты и разные этажи.
        for (i, last) in s.track.iter_mut().enumerate() {
            let slip = if i < 2 { c.car.skid } else { c.car.slip };
            if far || slip <= 0.38 || !burnout && c.car.vel.length() <= 2. {
                *last = None;
                continue;
            }
            let (wheel, _) = kits[*k].1.wheel(i);
            let p = tf.transform_point((wheel * METRE).extend(0.));
            let prev = last.unwrap_or(p - tf.rotation * Vec3::X * 5.);
            if p.distance(prev) < 3. { continue; }
            *last = Some(p);
            if p.distance(prev) > 45. { continue; }
            let side = (p - prev).truncate().normalize_or_zero().perp().extend(0.) * 1.75;
            let q = [prev + side, p + side, p - side, prev - side].map(|q| q.with_z(road(q.truncate(), q.z) + 0.44));
            marks.push_back(q);
            if marks.len() > 480 { marks.pop_front(); }
        }
        s.helm += (c.car.steer * 3.4 - s.helm) * (1. - (-16. * dt).exp());
        if s.lever.step(u.hand, dt) && c.driver.is_some_and(|(slot, e)| slot == net.slot && e.seated()) {
            out.write(Sfx::Van(crate::van_sound::VanSfx::Latch));
        }
        s.motor.step(dt, along, u.gas, u.hand || burnout, c.car.burn.min(1.));
        let still = c.car.vel.length() < 2. && u.gas == 0. && u.wheel == 0.;
        for (a, rider) in s.arms.iter_mut().zip([c.driver, c.passenger]) {
            let Some((i, e)) = rider.and_then(|(slot, e)| Some((sim.players.iter().position(|p| p.slot == slot)?, e))) else {
                *a = default();
                continue;
            };
            let p = &sim.players[i];
            // берётся за свою дверь ближней к ней лапой
            let (side, d) = (e.seat.side(), c.doors[e.seat as usize]);
            let grip = &mut a.reach[(e.seat == Seat::Driver) as usize];
            let on = d.hand.is_some_and(|h| h.slot == p.slot);
            if on {
                grip.0 = c.door(e.seat).transform_point(e.seat.mirror(crate::car_entry::PULL)) - Vec3::Y * side;
            }
            grip.1 += (on as u8 as f32 - grip.1) * (1. - (-14. * dt).exp());
            if e.seat == Seat::Driver {
                a.reach[0] = (car::brake_grip(c.body(), s.lever.up) * METRE, if e.seated() { s.lever.hold } else { 0. });
            }
            let go = |v: &mut f32, to: f32, secs: f32| *v += (to - *v).clamp(-dt / secs, dt / secs);
            // меняет ствол — прячет один и достаёт другой
            let gun = sim.weapon(i).filter(|_| e.seated());
            go(&mut a.out, (gun.is_some() && p.arms.swap <= SWAP * 0.5) as u8 as f32, 0.26);
            go(&mut a.lean, if gun.is_some() { smooth(p.arms.ads) } else { 0. }, 0.12);
            let to = Vec2::new(wrap(p.look.x - c.car.yaw), p.look.y);
            // только достал — уже смотрит куда надо
            a.look = if a.gun.is_none() { to } else { a.look + Vec2::new(wrap(to.x - a.look.x), to.y - a.look.y) * (1. - (-20. * dt).exp()) };
            let load = p.arms.loading().map_or(0., |(_, k)| smooth((0.5 - (k - 0.5).abs()) * 8.));
            go(&mut a.tip, load.max(!e.covers(to.x) as u8 as f32), 0.18);
            a.gun = gun;
            let calm = still && gun.is_none() && e.seated() && e.seat == Seat::Driver;
            a.still = if calm { a.still + dt } else { 0. };
            // ложится вразвалку, а к рулю возвращается вдвое быстрее
            go(&mut a.rest, (a.still > 0.8) as u8 as f32, if calm { 0.9 } else { 0.45 });
        }
    }
}

pub(super) fn tracks(s: &mut crate::space::Shape, fleet: &Fleet) {
    for &q in &fleet.marks {
        s.plain(q, Vec3::new(0.105, 0.10, 0.11));
    }
}

impl Fleet {
    /// Взгляд из `cam` ровно назад от машины `k` — туда же, куда её зеркала.
    pub(super) fn astern(&self, k: usize, cam: Transform) -> Transform {
        self.cars.get(k).map_or(cam, |s| cam.looking_to(s.tf.rotation * Vec3::NEG_X, Vec3::Z))
    }
}

/// Видно ли паркинг (`true`) или подвал с тиром сквозь проём между ними.
pub(super) fn seen(cam: &Transform, garage: bool) -> bool {
    let door = Vec3::new(PARK.max.x, (DOOR.0 + DOOR.1) * 0.5, DOOR.2 * 0.5) - cam.translation;
    (cam.translation.x < PARK.max.x + 4.) == garage || door.length() < 40. || cam.forward().dot(door.normalize_or_zero()) > 0.2
}

/// Видно ли из подвала в проём то, что стоит в `at` и не шире `r`.
fn through(cam: Vec3, at: Vec2, r: f32) -> bool {
    if cam.x < PARK.max.x + 4. {
        return true;
    }
    let (d, edge) = (at - cam.truncate(), |y: f32| (Vec2::new(PARK.max.x, y) - cam.truncate()).normalize());
    edge(DOOR.1).perp_dot(d) > -r && edge(DOOR.0).perp_dot(d) < r
}

/// Свет паркинга с фарами трёх ближайших к камере машин.
pub(super) fn light(sim: &LobbySim, fleet: &Fleet, cam: Vec3) -> Light {
    let mut l = garage::light();
    let mut lit: Vec<&Transform> = sim.cars.iter().zip(&fleet.cars).filter(|(c, _)| c.lit()).map(|(_, s)| &s.tf).collect();
    lit.sort_by(|a, b| a.translation.distance(cam).total_cmp(&b.translation.distance(cam)));
    for (i, (beam, tf)) in l.beam.iter_mut().zip(lit).enumerate() {
        l.decks[i] = tf.translation.z + LOW;
        let nose = (tf.rotation * Vec3::X).truncate().normalize_or(Vec2::X);
        *beam = (tf.translation.truncate() + nose * 2. * METRE).extend(nose.x).extend(nose.y);
    }
    l
}

/// Камера того, кто в машине `k`. Посадка — как снято в `car_entry`; за рулём голову поворачивает мышь, а на ходу она сама
/// возвращается к дороге; со спины — сперва сбоку, потом за кормой.
pub(super) fn camera(sim: &LobbySim, fleet: &Fleet, sight: &mut Sight, (k, e): (usize, Entry), walking: Transform, dt: f32) -> Transform {
    let Some(seen) = fleet.cars.get(k) else { return walking };
    // для снимков: `CHUSHPANY_GAZE=поворот,наклон[,прицел];…` — по секунде на взгляд
    let shots = staged("CHUSHPANY_GAZE");
    if let Some(&[x, y, ref ads @ ..]) = shots.get(sim.clock as usize % shots.len().max(1)).map(|v| &v[..]) {
        (sight.gaze, sight.rest, sight.ads) = (Vec2::new(x, y), 0., ads.first().copied().unwrap_or(0.));
    }
    let (car, v) = (seen.tf, sim.cars[k].car.vel.length());
    let ease = |rate: f32| 1. - (-rate * dt).exp();
    if sight.rest > 0.8 {
        sight.gaze *= 1. - ease(2.5 * (v / 4.).min(1.));
    }
    let back = car.rotation.inverse();
    let walking = Transform::from_translation(back * (walking.translation - car.translation)).with_rotation(back * walking.rotation);
    let mut own = e.camera(walking, sight.behind);
    if !sight.behind {
        own.translation.x += CLOSE * e.sat();
        // перелезает или дёргает дверь — смотрит туда, а не куда вертел головой
        if e.time > DURATION {
            sight.gaze *= 1. - ease(9.);
        }
        let k = smooth((e.time - 2.6) / 0.6);
        // целится — глаз за окном; у самой стены — насколько пускает
        let out = clear(car.transform_point(own.translation), car.transform_point(e.muzzle(1., 0.)));
        own.translation = own.translation.lerp(back * (out - car.translation), smooth(sight.ads));
        own.rotation = Quat::from_rotation_z(sight.gaze.x * k) * own.rotation * Quat::from_rotation_x(sight.gaze.y * k);
        return car.mul_transform(own);
    }
    // стена, столб и соседняя машина придвигают камеру
    let pull = |from: Vec3, to: Vec3| {
        let (way, far) = ((to - from).normalize_or(Vec3::Z), to.distance(from));
        let wall = strike(&ALL, from, way, far).map_or(far, |h| h.0);
        from + way * (wall.min(sim.camera_hit(from, way, far, Some(k)).unwrap_or(far)) - 2.).max(6.)
    };
    // Не поднимаемся до труб под потолком. В коррекцию у стены входим плавно вместе с поворотом.
    let base = car.translation.z + LOW;
    let limit = base + CLEAR - 13.;
    let mut side = car.mul_transform(own);
    let focus = e.focus();
    let goal = side.translation.with_z(side.translation.z.min(limit));
    let safe = pull(car.transform_point(focus.with_z(29. + e.cab().z)), goal);
    side.translation = side.translation.lerp(safe, e.turn());
    let aim = side.looking_at(car.transform_point(focus.with_z(11. + e.cab().z)), Vec3::Z);
    side.rotation = side.rotation.slerp(aim.rotation, e.turn());
    sight.chase += ((e.time > 3.) as u8 as f32 - sight.chase) * ease(if e.exiting { 9. } else { 3. });
    let nose = (car.rotation * Vec3::X).truncate().to_angle();
    sight.yaw = if sight.chase < 0.01 { nose } else { sight.yaw + wrap(nose - sight.yaw) * ease(5.5) };
    let a = Vec2::from_angle(sight.yaw + sight.gaze.x);
    let lift = (e.body.roof() - car::Body::Zhiguli.roof()) * METRE;
    let mid = car.translation + Vec3::Z * (21. + lift);
    let grade = tilt(car.translation.truncate(), base) * a.x;
    let way = (-a).extend((0.22 - sight.gaze.y - grade).clamp(-0.1, 1.)).normalize();
    let distance = 122. + (v * 1.5).min(24.);
    let far = strike(&ALL, mid, way, distance).map_or(distance, |h| (h.0 - 3.).max(6.));
    let mut eye = mid + way * far;
    // прижало кормой к стене — камера поднимается над крышей; крыши чужих машин и так ниже
    eye.z = eye.z.lerp(eye.z.max(base + 43. + lift), smooth((84. - far) / 30.));
    eye.z = eye.z.min(limit);
    let chase = Transform::from_translation(eye).looking_at(mid + (a * 40.).extend((grade + sight.gaze.y.max(0.)) * 40.), Vec3::Z);
    let k = smooth(sight.chase);
    Transform::from_translation(side.translation.lerp(chase.translation, k)).with_rotation(side.rotation.slerp(chase.rotation, k))
}

/// Расставить детали, тени и огни.
#[allow(clippy::type_complexity)]
pub(super) fn place(
    (sim, net, fleet, troupe, sight): (Res<LobbySim>, Res<Net>, Res<Fleet>, Res<Troupe>, Res<Sight>),
    mut mirrors: ResMut<crate::mirrors::Mirrors>,
    mut sheets: ResMut<Assets<Sheet3d>>,
    mut pieces: Query<(&Piece, &mut Transform, &mut Visibility, Option<&mut Sprite>)>,
) {
    let cam = &sight.cam;
    let mine = sim.ride(net.slot);
    for (c, h) in sim.cars.iter().zip(&fleet.paint) {
        let color = LinearRgba::from(car::enamel(c.paint));
        if sheets.get(h).is_some_and(|s| s.tint != color)
            && let Some(mut s) = sheets.get_mut(h)
        {
            s.tint = color;
        }
    }
    // изнутри своих стёкол не видно, а высунулся — видно, но своё опущено
    let inside = mine.filter(|(_, e)| troupe.hide.is_some() && e.position().y.abs() < HINGE.y).map(|m| m.0);
    if let Some((c, s)) = inside.and_then(|k| sim.cars.get(k).zip(fleet.cars.get(k))) {
        mirrors.sat = true;
        for (k, (mid, size)) in c.body().mirrors().into_iter().enumerate() {
            let at = if k == 0 {
                Transform::from_translation(mid * METRE)
            } else {
                // боковые едут вместе с дверью
                let seat = Seat::BOTH[k - 1];
                let hinge = seat.mirror(HINGE + c.body().cab() * METRE);
                c.door(seat) * Transform::from_translation(mid * METRE - hinge)
            };
            mirrors.set(k, s.tf * at, size * METRE, 1.);
        }
    }
    for (Piece(k, what), mut tf, mut vis, sprite) in &mut pieces {
        let k = if matches!(what, What::Dial(_) | What::Hand(_) | What::Pine) { mine.map_or(usize::MAX, |m| m.0) } else { *k };
        let one = sim.cars.get(k).zip(fleet.cars.get(k)).filter(|(c, _)| match what {
            What::Fire(f) => c.lit() && f.on(&fleet.kits[k].1) && (*f != Fire::Beam || mine.is_none_or(|m| m.0 != k)),
            What::Glass | What::Pane(_) => inside != Some(k),
            _ => true,
        });
        let Some((c, s)) = one.filter(|(_, s)| through(cam.translation, s.tf.translation.truncate(), 50.)) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Visible);
        let body = s.tf.with_scale(Vec3::splat(SCALE));
        let cab = body * Transform::from_translation(c.body().cab() * car::U);
        let on_road = |mut tf: Transform| {
            let p = tf.translation.truncate();
            let z = road(p, c.z);
            tf.translation.z += z;
            tf.rotation = Quat::from_rotation_y(-tilt(p, z).atan()) * tf.rotation;
            tf
        };
        *tf = match *what {
            What::Shell | What::Glass | What::Cabin => body,
            What::Helm => cab * car::wheel_at() * Transform::from_rotation(Quat::from_rotation_x(-s.helm)),
            What::Brake => cab * car::brake_at(c.body(), s.lever.up),
            What::Door(seat) | What::Pane(seat) => {
                let door = c.door(seat);
                // достал оружие или кладёт лапу на окно — стекло уходит вниз, под обшивку
                let up = if matches!(what, What::Pane(_)) { 1. - 0.98 * smooth(s.arms[seat as usize].out.max(s.arms[seat as usize].rest * 2.).min(1.)) } else { 1. };
                s.tf * door * Transform { translation: seat.mirror(SILL) * (1. - up), rotation: Quat::IDENTITY, scale: Vec3::new(1., up, up) * SCALE }
            }
            What::Wheel(w) => {
                let (steer, roll) = if w < 2 { (c.car.steer, s.roll.x) } else { (0., s.roll.y) };
                body * car::wheel_on(&fleet.kits[k].1, w, steer, roll)
            }
            What::Shadow => {
                let nose = (s.tf.rotation * Vec3::X).truncate().to_angle();
                on_road(body.with_translation(s.tf.translation.with_z(0.62)).with_rotation(Quat::from_rotation_z(nose)))
            }
            What::Fire(f) => {
                let kit = &fleet.kits[k].1;
                let (place, bright) = f.burn(&body, cam, c.both || c.car.stop(), kit, sim.clock);
                if let Some(mut s) = sprite {
                    s.color = f.look(kit).1.with_alpha(bright);
                }
                if matches!(f, Fire::Beam | Fire::Glow | Fire::Neon) { on_road(place) } else { place }
            }
            What::Dial(d) | What::Hand(d) => {
                let hand = matches!(what, What::Hand(_));
                let on = c.lit() as u8 as f32;
                let to = [c.car.vel.length() * 3.6 / 120., s.motor.rpm / 7000. * on, 0.62 * on, 0.5 * on][d];
                let turn = if hand { -std::f32::consts::PI * (0.75 + 1.5 * to.clamp(-0.02, 1.03)) } else { 0. };
                // лицом к водителю
                let face = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Y, Vec3::Z, Vec3::NEG_X));
                cab * Transform::from_translation(car::at(c.body().dial(d)) - Vec3::X * if hand { 0.12 } else { 0. }).with_rotation(face * Quat::from_rotation_z(turn))
            }
            What::Pine => {
                let sway = (c.car.acc * 0.05).clamp(Vec2::splat(-0.6), Vec2::splat(0.6));
                cab * Transform::from_translation(car::at([0.19, 1.245, 0.])).with_rotation(Quat::from_rotation_x(-sway.y) * Quat::from_rotation_y(sway.x))
            }
        };
    }
}

/// Водитель и пассажир берут у общей труппы готовые сетки, в том числе тело с лапами для вида из глаз.
pub(super) fn seat(
    (sim, cast, sight, prefs): (Res<LobbySim>, Res<Cast>, Res<Sight>, Res<crate::settings::Settings>),
    mut mirrors: ResMut<crate::mirrors::Mirrors>,
    mut troupe: ResMut<Troupe>,
    mut clays: ResMut<Assets<Clay>>,
    mut fleet: ResMut<Fleet>,
    mut skins: Query<(&Skin, &mut Mesh2d, &mut Transform, &mut Visibility)>,
) {
    let (fleet, hide) = (&mut *fleet, troupe.hide);
    for (c, s, (slot, e)) in sim.cars.iter().zip(&fleet.cars).flat_map(|(c, s)| c.occupants().map(move |r| (c, s, r))) {
        let Some(i) = sim.players.iter().position(|p| p.slot == slot) else { continue };
        let Some(g) = troupe.gait.get_mut(i) else { continue };
        let Some((who, cap, gun)) = g.look else { continue };
        let own = hide == Some(i);
        let mesh = if own {
            // тело с этим стволом ещё не собрано — пока без него
            let Some(body) = cast.bodies.get(&(who, gun)).or_else(|| cast.bodies.get(&(who, None))) else { continue };
            body
        } else {
            &g.meshes[g.far as usize]
        };
        let model = &cast.models[CHARACTERS[who].key];
        // своими глазами шапки не видно, и ужиматься под неё незачем
        let (cap, worn) = (if own { 0 } else { cap }, cap);
        // высокую шапку прячем под крышу
        let fit = |fit: &mut HashMap<(usize, usize), f32>, cap: usize| {
            let hat = (cap > 0).then(|| (cap, &*cast.models[HATS[cap].key]));
            (hat, *fit.entry((who, cap)).or_insert_with(|| ((1.385 * METRE - CUSHION.z) / model.crown(hat)).min(1.)))
        };
        let (hat, scale) = fit(&mut fleet.fit, cap);
        let mut arm = Armed { gun: s.arms[e.seat as usize].gun.and(gun), kick: g.kick, ..s.arms[e.seat as usize] };
        if own && crate::mirrors::real(&prefs) {
            let (hat, scale) = fit(&mut fleet.fit, worn);
            let (base, mut pose) = e.pose(model, hat, sim.players[i].look.x - c.car.yaw, sim.clock, scale, s.helm, false, &arm);
            model.stow(CHARACTERS[who].key, &mut pose, g.inventory, arm.gun);
            mirrors.me = Some((s.tf * base, pose));
        }
        if own {
            // своё — ровно туда, куда смотрит камера этого кадра
            let way = s.tf.rotation.inverse() * *sight.cam.forward();
            (arm.lean, arm.look) = (smooth(sight.ads), Vec2::new(way.y.atan2(way.x), way.z.clamp(-1., 1.).asin()));
        }
        let (base, mut pose) = e.pose(model, hat, sim.players[i].look.x - c.car.yaw, sim.clock, scale, s.helm, own, &arm);
        if !own {
            model.stow(CHARACTERS[who].key, &mut pose, g.inventory, arm.gun);
        }
        pose.slide = 0.92 * ((g.kick - 0.32) / 0.68).max(0.);
        g.nose = arm.gun.map(|gun| (s.tf * base).transform_point(model.nose(&pose, gun)));
        // глаз в трубе драгуновки: ни ствола, ни лап не видно
        let lens = own && gun == Some(Weapon::Rifle) && sight.ads >= LENS;
        for skin in &g.skins {
            if let Some(m) = clays.get_mut(skin) {
                let (tint, open) = (m.tint, m.open);
                Clay::animate(m, &pose, tint, open);
            }
        }
        let on = through(sight.cam.translation, c.at(), 40.) && !lens;
        for (_, mut shape, mut tf, mut vis) in skins.iter_mut().filter(|x| x.0.0 == i) {
            shape.set_if_neq(Mesh2d(mesh.clone()));
            *tf = s.tf * base;
            vis.set_if_neq(if on { Visibility::Visible } else { Visibility::Hidden });
        }
    }
}

/// Моторы: свой — в полный голос, чужие — по расстоянию и стороне.
pub(super) fn hum(
    (sim, net, fleet, sight): (Res<LobbySim>, Res<Net>, Res<Fleet>, Res<Sight>),
    (settings, paused): (Option<Res<AudioSettings>>, Res<Paused>),
    motors: Option<Res<Assets<Motors>>>,
    mut q: Query<(&AudioPlayer<Motors>, &mut AudioSink)>,
) {
    let (Some(settings), Some(motors), Ok((player, mut sink))) = (settings, motors, q.single_mut()) else { return };
    let Some(motors) = motors.get(&player.0) else { return };
    let mine = sim.ride(net.slot).map(|m| m.0);
    let right = (sight.cam.rotation * Vec3::X).truncate();
    let cars = sim.cars.iter().zip(&fleet.cars).enumerate().filter(|(_, (c, _))| c.lit()).map(|(i, (_, s))| {
        let gap = (s.tf.translation - sight.cam.translation).truncate() / METRE;
        let far = gap.length().hypot((s.tf.translation.z - sight.cam.translation.z) / METRE);
        let (vol, side) = if mine == Some(i) { (0.62, 0.) } else { (0.34 / (1. + (far / 8.).powi(2)), (gap.dot(right) / (far + 4.)).clamp(-0.8, 0.8)) };
        // у каждой машины свой голос
        Tone { rpm: s.motor.rpm * (1. + 0.013 * ((i * 3 % 8) as f32 - 3.5)), load: s.motor.load, vol, side }
    });
    let (speed, squeal) = mine.map_or((0., 0.), |k| {
        let c = &sim.cars[k].car;
        (c.vel.length(), c.slip.max(c.skid * 0.7) * (c.vel.length() / 5. + c.burn).min(1.))
    });
    let mix = Mix { cars: cars.collect(), speed, squeal, vol: 0.8 };
    let quiet = mix.cars.is_empty() || paused.0;
    if let Ok(mut m) = motors.0.lock() {
        *m = mix;
    }
    sink.set_volume(Volume::Linear(if quiet { 0. } else { settings.gain(settings.sfx * settings.ambient) }));
}

/// Свет сменился (фары едут, лампы погасли, кто-то вышел на паркинг) — сказать всем, кого он освещает.
pub(super) fn shine(fleet: &Fleet, scene: &Scene, garage: Light, sheets: &mut Assets<Sheet3d>) {
    for h in fleet.paint.iter().chain(&scene.garage) {
        if let Some(mut s) = sheets.get_mut(h) {
            s.light = garage;
        }
    }
}

#[derive(Component)]
pub(super) struct Rubber(f32, f32);

/// По клубку дыма от каждого буксующего колеса. Клубок остаётся над дорогой, когда машина уходит.
pub(super) fn rubber(
    mut commands: Commands, time: Res<Time>, art: Res<Art>, sight: Res<Sight>,
    sim: Res<LobbySim>, fleet: Res<Fleet>, mut elapsed: Local<f32>,
    mut smoke: Query<(&Rubber, &Particle, &mut Transform, &mut Sprite)>,
) {
    let face = crate::space::face(&sight.cam, 1.);
    for (Rubber(z, life), particle, mut tf, mut sprite) in &mut smoke {
        let age = 1. - (particle.life / life).clamp(0., 1.);
        tf.rotation = face;
        tf.translation.z = z + 4. + age * 20.;
        sprite.custom_size = Some(Vec2::splat(13. + age * 36.));
        sprite.color.set_alpha((1. - age).powi(2) * 0.65);
    }
    *elapsed += time.delta_secs();
    if *elapsed < 0.065 || smoke.iter().len() >= 100 { return; }
    *elapsed = 0.;
    for ((c, seen), (_, kit, _)) in sim.cars.iter().zip(&fleet.cars).zip(&fleet.kits) {
        let burnout = c.both && c.car.burn >= 1.;
        if !c.lit() || !burnout && c.car.vel.length() <= 4. { continue; }
        let life = if burnout { 1.15 } else { 0.62 };
        for wheel in 0..4 {
            let slip = if wheel < 2 { c.car.skid } else { c.car.slip };
            if slip <= 0.5 { continue; }
            let (at, _) = kit.wheel(wheel);
            let p = seen.tf.transform_point((at * METRE).extend(LOW));
            let drift = Vec2::from_angle(sim.clock * 31. + wheel as f32 * 2.7) * 12.;
            let vel = c.car.vel * METRE * 0.14 + drift - dir(c.car.yaw) * 16.;
            let mut sprite = art.prop(Sheet::Fx, 2, 13.);
            sprite.color = Color::srgba(0.82, 0.87, 0.93, 0.6);
            commands.spawn((
                Rubber(p.z, life), Particle { vel, life, gravity: 0. }, sprite,
                Transform::from_translation(p + Vec3::Z * 4.).with_rotation(face), DespawnOnExit(AppState::Lobby),
            ));
        }
    }
}
