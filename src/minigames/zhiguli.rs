use super::{Game, kit::*, playing};
use crate::{art, audio::Sfx, common::*, flow::HudLine, palette, scenery};
use bevy::prelude::*;

const G: Game = Game::Zhiguli;
const LAP: f32 = 657.45;
const FINISH: f32 = LAP * 3.;
const CONES: [(f32, f32); 6] = [(65., -9.), (161., 6.), (257., -10.), (359., 9.), (460., -5.), (563., 10.)];

// Равноудалённые точки осевой на maps/zhiguli.webp, от клетчатой черты против часовой стрелки.
#[rustfmt::skip]
const LINE: [(f32,f32);64] = [
    (50.7, -52.6), (61.1, -52.6), (71.4, -52.6), (81.7, -52.6),
    (92.3, -51.8), (101.9, -48.8), (110.5, -43.4), (117.6, -35.6),
    (122.4, -26.9), (125.4, -16.7), (126.3, -6.7), (125.3, 3.2),
    (122.1, 13.2), (116.7, 22.1), (109.7, 28.9), (100.6, 33.8),
    (90.4, 36.2), (80.1, 36.3), (70.3, 34.0), (61.2, 29.1),
    (53.2, 22.9), (45.4, 16.3), (37.0, 10.4), (27.6, 6.4),
    (17.4, 5.0), (7.0, 6.0), (-2.4, 9.8), (-10.6, 16.1),
    (-17.3, 23.6), (-23.9, 31.9), (-30.5, 39.4), (-38.7, 45.9),
    (-48.0, 49.9), (-58.5, 51.1), (-68.3, 51.1), (-78.6, 51.1),
    (-88.9, 51.1), (-99.5, 50.5), (-109.3, 47.8), (-118.0, 42.8),
    (-125.1, 35.6), (-130.4, 26.4), (-133.0, 16.8), (-133.6, 6.2),
    (-131.9, -3.7), (-127.8, -13.4), (-121.8, -21.3), (-113.8, -27.4),
    (-103.7, -31.3), (-94.1, -32.5), (-83.7, -31.6), (-73.8, -28.9),
    (-64.2, -25.7), (-54.0, -23.8), (-44.0, -25.4), (-34.8, -30.3),
    (-27.0, -36.6), (-18.8, -43.0), (-10.2, -48.3), (-0.3, -51.6),
    (9.8, -52.6), (20.0, -52.6), (30.3, -52.6), (40.6, -52.6),
];

fn center(d: f32) -> Vec2 {
    let u = d.rem_euclid(LAP) * LINE.len() as f32 / LAP;
    let i = u as usize;
    let point = |k: usize| Vec2::from(LINE[k % LINE.len()]);
    point(i).lerp(point(i + 1), u.fract())
}

fn tangent(d: f32) -> Vec2 {
    (center(d + 6.) - center(d - 6.)).normalize()
}

fn pose(d: f32, lane: f32) -> (Vec2, f32) {
    let dir = tangent(d);
    (center(d) - dir.perp() * lane, dir.to_angle())
}

fn curvature(d: f32) -> f32 {
    tangent(d - 7.).perp_dot(tangent(d + 7.)) / 14.
}

#[derive(Clone, Default)]
struct Car {
    d: f32,
    lane: f32,
    speed: f32,
    heading: f32,
    skid: f32,
    finish: Option<f32>,
}

impl Car {
    fn advance(&mut self, it: Intent, dt: f32) -> bool {
        // Ввод по диагонали нормализован, но W+A даёт полный газ и полный поворот.
        let throttle = it.mv.y;
        let accel = if throttle > 0. {
            if self.speed < 0. { 160. } else { 75. }
        } else if throttle < 0. {
            if self.speed > 0. { -160. } else { -55. }
        } else {
            -self.speed.signum() * 40.
        };
        let speed = (self.speed + accel * dt).clamp(-38., 108.);
        self.speed = if throttle == 0. && self.speed * speed <= 0. { 0. } else { speed };
        self.skid = (self.skid - dt).max(0.);
        let steer = (it.mv.x / 0.7).clamp(-1., 1.);
        self.heading -= steer * 3.6 * (self.speed / 32.).clamp(-1., 1.) * dt;

        // Курс задаёт руль. Проекции на касательную и нормаль дают продвижение и снос.
        let axis = tangent(self.d);
        let delta = Vec2::from_angle(self.heading) * self.speed * dt;
        let before = self.d;
        self.d += delta.dot(axis) / (1. + curvature(before) * self.lane).clamp(0.7, 1.35);
        self.lane -= axis.perp_dot(delta);
        if self.lane.abs() > 13. {
            self.lane = self.lane.clamp(-13., 13.);
            self.speed = self.speed.clamp(-28., 32.);
        }
        if CONES.iter().any(|&(x, y)| {
            let to = (x - before).rem_euclid(LAP);
            to > 0. && to <= self.d - before && (self.lane - y).abs() < 7.
        }) {
            self.speed *= 0.32;
            self.skid = 0.42;
            return true;
        }
        false
    }

    fn pilot(&self, skill: f32, i: usize) -> Intent {
        let (to, y) = CONES
            .iter()
            .map(|&(x, y)| ((x - self.d).rem_euclid(LAP), y))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        let target = if to < 26. + skill * 48. {
            -y.signum() * 10.
        } else {
            -8. * skill * (curvature(self.d + 18.) * 35.).clamp(-1., 1.)
        };
        let error = (self.d * 0.052 + i as f32).sin_x() * (1. - skill) * 13.;
        let (pos, _) = pose(self.d, self.lane);
        let (goal, _) = pose(self.d + 23., (target + error).clamp(-10., 10.));
        let angle = Vec2::from_angle(self.heading).angle_to(goal - pos);
        let gas = self.speed < 76. + 29. * skill;
        Intent {
            mv: Vec2::new((-angle * 2.).clamp(-0.7, 0.7), if gas { 0.7 } else { 0. }),
            ..default()
        }
    }
}

#[derive(Resource, Clone)]
struct Race {
    cars: Vec<Car>,
    end: End,
}

#[derive(Component, Clone)]
struct Driver(usize);

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)));
}

fn setup(mut commands: Commands, art: Res<art::Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut hud: ResMut<HudLine>) {
    scenery::backdrop(&mut commands, "zhiguli", DespawnOnExit(G));
    let cone = art::make(
        &mut images,
        &["...k...", "..krk..", "..krk..", ".kwwwk.", ".krrrk.", "krrrrrk", "kkkkkkk"],
        &[('k', art::K), ('r', rgb(palette::RED)), ('w', rgb(palette::CREAM))],
    );
    for (x, y) in CONES {
        commands.spawn((
            Sprite::from_image(cone.clone()),
            Transform::from_translation(pose(x, y).0.extend(3.)),
            DespawnOnExit(G),
        ));
    }
    let mut cars = vec![];
    for i in roster.ids() {
        let start = -10. - 19. * (i / 3) as f32;
        let car = Car {
            d: start,
            heading: tangent(start).to_angle(),
            lane: ((i % 3) as f32 - 1.) * 11.,
            ..default()
        };
        let (pos, angle) = pose(car.d, car.lane);
        let mut e = commands.spawn((
            Driver(i),
            Sprite {
                image: art.sedan.clone(),
                color: roster.players[i].color,
                custom_size: Some(Vec2::new(19., 9.5)),
                ..default()
            },
            Transform::from_translation(pos.extend(5. + i as f32 * 0.01)).with_rotation(Quat::from_rotation_z(angle)),
            DespawnOnExit(G),
        ));
        if roster.me() == Some(i) {
            e.with_children(|p| {
                for side in [-1., 1.] {
                    p.spawn((
                        Sprite::from_color(palette::CREAM, Vec2::new(7., 1.4)),
                        Transform::from_xyz(-12., side * 2., 1.).with_rotation(Quat::from_rotation_z(-side * 0.65)),
                    ));
                }
            });
        }
        cars.push(car);
    }
    commands.insert_resource(Race { cars, end: default() });
    hud.0.clear();
}

fn bots(roster: Res<Roster>, skill: Res<BotSkill>, race: Res<Race>, mut intents: ResMut<Intents>) {
    for i in roster.ids().filter(|&i| roster.players[i].is_bot) {
        intents.set(i, race.cars[i].pilot(skill.get(i), i));
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    intents: Res<Intents>,
    mut race: ResMut<Race>,
    mut q: Query<(&Driver, &mut Transform)>,
    mut hud: ResMut<HudLine>,
    mut sfx: MessageWriter<Sfx>,
    mut out: MessageWriter<RoundOver>,
) {
    if race.end.due(&clock) {
        let scores: Vec<_> = race.cars.iter().map(|c| c.finish.map_or(c.d, |t| FINISH + 100. - t)).collect();
        out.write(RoundOver::from_scores(&scores));
    }
    if race.end.over() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    for (i, c) in race.cars.iter_mut().enumerate() {
        if c.finish.is_some() {
            continue;
        }
        let before = c.d;
        if c.advance(intents.get(i), dt) {
            sfx.write(Sfx::Thud);
        }
        if c.d >= FINISH {
            c.finish = Some(clock.elapsed - dt * (c.d - FINISH) / (c.d - before));
            sfx.write(Sfx::Win);
        } else if ((before / LAP) as i32) < (c.d / LAP) as i32 {
            sfx.write(Sfx::Coin);
        }
    }
    for (Driver(i), mut tf) in &mut q {
        let c = &race.cars[*i];
        let (p, _) = pose(c.d, c.lane);
        tf.translation = p.extend(if roster.me() == Some(*i) { 7. } else { 5. + *i as f32 * 0.01 });
        tf.rotation = Quat::from_rotation_z(c.heading + c.skid * 15.);
    }
    let c = roster
        .me()
        .map(|i| &race.cars[i])
        .or_else(|| race.cars.iter().max_by(|a, b| a.d.total_cmp(&b.d)))
        .unwrap();
    hud.0 = match c.finish {
        Some(t) => format!("Финиш {t:.2} с"),
        None => format!("Круг {}/3 · {:.0} км/ч", 1 + (c.d.max(0.) / LAP) as i32, c.speed.abs()),
    };
    if race.cars.iter().all(|c| c.finish.is_some()) || clock.time_up() {
        race.end.mark(&clock);
    }
}

pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Race>();
    r.comp::<Driver>();
}

#[test]
fn circuit_and_pilots() {
    assert!(curvature(97.) > 0. && curvature(247.) < 0.);
    assert!(pose(0., 9.).0.distance(pose(LAP, 9.).0) < 0.001);
    let mut car = Car {
        d: 64.,
        heading: tangent(64.).to_angle(),
        lane: -9.,
        speed: 100.,
        ..default()
    };
    assert!(car.advance(Intent::default(), 0.05));
    assert!(car.speed < 35.);
    for i in 0..10 {
        let mut c = Car { d: -67., ..default() };
        for _ in 0..35 * 60 {
            c.advance(c.pilot(0.1 + i as f32 * 0.1, i), 1. / 60.);
        }
        assert!(c.d >= FINISH, "{i}: {}", c.d);
    }
}

#[test]
fn manual_controls() {
    let mut car = Car::default();
    let input = |mv| Intent { mv, ..default() };
    car.advance(
        Intent {
            action_held: true,
            alt_held: true,
            ..default()
        },
        0.1,
    );
    assert_eq!(car.speed, 0.);
    for _ in 0..90 {
        car.advance(input(Vec2::Y), 1. / 60.);
    }
    assert!(car.d > 40. && car.speed > 0.);
    assert_eq!(car.heading, 0.);
    let mut right = car.clone();
    car.advance(input(Vec2::new(-1., 1.).normalize()), 0.05);
    right.advance(input(Vec2::new(1., 1.).normalize()), 0.05);
    assert!(car.heading > 0. && right.heading < 0.);
    let speed = car.speed;
    car.advance(input(-Vec2::Y), 0.1);
    assert!(car.speed < speed);
    for _ in 0..15 {
        car.advance(input(-Vec2::Y), 0.1);
    }
    assert!(car.speed < 0.);
}
