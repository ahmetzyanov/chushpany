//! Ралли за городом. Трасса, карта, бот и контакт каждого колеса используют одну карту грунта.
use super::*;
use crate::zhiguli_car::Body;

/// Игровые настройки. Удельная мощность (Вт/кг), высота центра масс и доля тяги спереди.
#[derive(Clone, Copy)]
pub(super) struct Spec {
    pub body: Body,
    pub name: &'static str,
    power: f32,
    height: f32,
    front: f32,
}

const POOL: [Spec; 3] = [
    Spec { body: Body::Niva, name: "Нива", power: 68., height: 0.61, front: 0.50 },
    Spec { body: Body::Gazelle, name: "Газель", power: 61., height: 0.85, front: 0. },
    Spec { body: Body::Bukhanka, name: "Буханка", power: 53., height: 0.79, front: 0.44 },
];

pub(super) fn grid(n: usize, laps: i32, rng: &mut GameRng) -> Race {
    let mut race = Race::rally(n, laps, rng.pick(&POOL).unwrap());
    // Один кузов и один комплект на весь заезд. У фургонов заводских красок меньше,
    // чем гонщиков, так что для ралли берём общую палитру без повторов.
    let mut colors = [18, 7, 9, 0, 11, 5, 4, 12, 3, 10];
    rng.shuffle(&mut colors);
    race.paints = colors[..n].to_vec();
    race
}

pub(super) fn course() -> &'static Track {
    // Старт на прямой, две связки поворотов в лесу и шпилька на западе.
    #[rustfmt::skip]
    const PATH: &[(f32, f32)] = &[
        (-27.,-35.), (-15.,-35.), (-3.,-35.), (9.,-35.), (21.,-30.), (31.,-21.),
        (42.,-21.), (53.,-29.), (64.,-34.), (76.,-31.), (85.,-22.), (86.,-10.),
        (79.,0.), (69.,8.), (66.,20.), (60.,31.), (49.,37.), (36.,36.),
        (24.,30.), (13.,27.), (1.,31.), (-11.,37.), (-24.,36.), (-33.,29.),
        (-38.,18.), (-45.,9.), (-56.,10.), (-65.,19.), (-75.,22.), (-85.,17.),
        (-90.,7.), (-90.,-5.), (-86.,-16.), (-77.,-25.), (-65.,-31.), (-52.,-35.), (-39.,-35.),
    ];
    static T: OnceLock<Track> = OnceLock::new();
    T.get_or_init(|| Track::new(Game::Rally, PATH, 1.))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Surface {
    Asphalt,
    /// Насколько колесо проваливается в размокшую колею, 0..1.
    Mud(f32),
    Verge,
}

impl Surface {
    pub(super) fn grip(self) -> f32 {
        match self {
            Self::Asphalt => 1.04,
            Self::Mud(depth) => 0.73 - 0.39 * depth,
            Self::Verge => 0.48,
        }
    }

    // Сопротивление качению и выдавливанию грязи из-под шины в долях нагрузки.
    fn resistance(self, speed: f32) -> f32 {
        match self {
            Self::Asphalt => 0.015,
            Self::Mud(depth) => 0.041 + depth * (0.067 + 0.007 * speed),
            Self::Verge => 0.109 + 0.006 * speed,
        }
    }
}

/// Центр по длине круга, смещение влево, полуоси в метрах.
pub(super) const BOGS: [(f32, f32, f32, f32); 6] =
    [(0.084, 2.7, 9., 3.1), (0.193, -2.1, 12., 3.7), (0.355, 1.5, 11., 4.1), (0.456, -3.5, 8., 2.9), (0.675, -1.1, 12., 3.8), (0.801, 2.3, 10., 3.7)];

const DIRT: [(f32, f32); 3] = [(0.035, 0.212), (0.302, 0.495), (0.607, 0.961)];
const WAVES: [(f32, f32); 3] = [(0.56, 0.47), (0.33, 1.72), (0.16, 4.53)];
const MIN_WIDTH: f32 = ROAD - (WAVES[0].0 + WAVES[1].0 + WAVES[2].0);

/// Полуширина дороги в метрах. Слева и справа грунт размыт независимо.
/// Последние два метра каждого грунтового участка сходятся к краям асфальта.
pub(super) fn edge(road: &Track, d: f32, side: f32) -> f32 {
    let d = d.rem_euclid(road.lap);
    let t = d / road.lap;
    let Some((start, end)) = DIRT.into_iter().find(|&(a, b)| (a..b).contains(&t)) else { return ROAD };
    let fade = ((t - start).min(end - t) * road.lap * 0.5).min(1.);
    let x = d + side * 37.;
    ROAD + fade * WAVES.iter().map(|(amp, freq)| amp * (x * freq).sin_x()).sum::<f32>()
}

pub(super) fn surface(road: &Track, d: f32, lane: f32) -> Surface {
    let d = d.rem_euclid(road.lap);
    let t = d / road.lap;
    if lane.abs() > MIN_WIDTH && lane.abs() > edge(road, d, lane.signum()) {
        return Surface::Verge;
    }
    if !DIRT.iter().any(|&(a, b)| (a..b).contains(&t)) {
        return Surface::Asphalt;
    }
    let mut depth = 0.14;
    for (at, side, length, width) in BOGS {
        let x = (d - at * road.lap) / length;
        if x.abs() < 1. {
            let y = (lane - side) / width;
            depth += 0.86 * ((1. - x * x - y * y) * 2.).clamp(0., 1.);
        }
    }
    Surface::Mud(depth)
}

/// Бот видит лужу заранее и объезжает её по более сухому краю.
pub(super) fn line(road: &Track, d: f32, lane: f32, skill: f32) -> f32 {
    let d = d.rem_euclid(road.lap);
    for (at, side, length, width) in BOGS {
        let gap = (d - at * road.lap).abs();
        if gap < length + 10. {
            let weight = ((length + 10. - gap) / 12.).clamp(0., 1.);
            return mix(lane, side - sign(side) * (width + 1.4), weight * (0.25 + 0.65 * skill));
        }
    }
    lane
}

/// Силы в системе кузова на единицу массы. Инерция, рулевое и подвеска зависят от шасси.
pub(super) fn drive(c: &mut Car, road: &Track, spec: &Spec, u: Pedals, h: f32) {
    let (nose, f, l, v, assist) = c.steer(u.wheel, h);
    let turn = dir(c.steer);
    let braking = u.gas * sign(f) < 0. && f.abs() > 0.4;
    let thrust = if braking {
        0.
    } else if u.gas < 0. {
        u.gas * 3.2
    } else {
        u.gas * (spec.power / f.abs().max(1.)).min(6.7)
    };
    let pitch = (c.acc.x * spec.height / physics::BASE).clamp(-2., 2.);
    let roll = (c.acc.y * spec.height / 1.4).clamp(-3.5, 3.5);
    let mut force = -Vec2::new(f, l) * (0.00135 * v);
    let mut moment = 0.;
    let mut burn = Vec2::ZERO;
    c.slip = 0.;
    c.skid = 0.;
    for (axle, front) in [true, false].into_iter().enumerate() {
        let (x, axis, load, driven) = if front { (1.21, turn, 4.905 - pitch, spec.front) } else { (-1.21, Vec2::X, 4.905 + pitch, 1. - spec.front) };
        for (wheel, side) in [1., -1.].into_iter().enumerate() {
            let k = axle * 2 + wheel;
            let arm = Vec2::new(x, side * 0.70);
            let (d, lane, _) = road.locate(c.pos + nose.rotate(arm), c.d);
            let ground = surface(road, d, lane);
            let normal = load * (0.5 - side * roll / 9.81);
            c.mud[k] = match ground {
                Surface::Mud(depth) => depth,
                _ => 0.,
            };
            // Протектор забивается в луже. На твёрдой дороге сцепление возвращается
            // постепенно, по мере того как колесо проходит первые несколько метров.
            let dirt = &mut c.tread[k];
            if c.mud[k] > *dirt {
                *dirt += (c.mud[k] - *dirt) * (h * 9.).min(1.);
            } else {
                *dirt = (*dirt - h * v / 8.).max(c.mud[k]);
            }
            let cap = ground.grip() * normal * (1. - 0.22 * (*dirt - c.mud[k]).max(0.));
            let flow = Vec2::new(f, l) + arm.perp() * c.spin;
            let (along, across) = (axis.dot(flow), axis.perp_dot(flow));
            let locked = !front && u.hand;
            let tire = if locked {
                -flow.normalize_or_zero() * (0.72 * cap).min(flow.length() * 0.2 / h)
            } else {
                let brake = if braking {
                    u.gas.abs().min(1.) * if front { 3.1 } else { 1.9 }
                } else if u.gas == 0. {
                    0.18 * driven
                } else {
                    0.
                };
                let push = thrust * driven * 0.5 - sign(along) * brake.min(along.abs() * 0.2 / h);
                let angle = across.atan2_x(along.abs().max(1.5));
                let corner = -physics::tyre(angle) * cap;
                let corner = sign(corner) * corner.abs().min(across.abs() * 0.18 / h);
                // Боковая и продольная силы делят круг сцепления. Сорванная
                // шина скользит, лишний момент мотора уходит в пробуксовку.
                if !braking && u.gas != 0. {
                    burn[axle] = burn[axle].max(push.abs() / cap - 1.);
                }
                axis.rotate(Vec2::new(push, corner).clamp_length_max(cap))
            };
            let drag = normal * ground.resistance(flow.length());
            let tire = tire - flow * (drag / flow.length().max(0.8));
            force += tire;
            moment += arm.perp_dot(tire);
            let slide = ((across.abs() - 0.9) / 3.).clamp(0., 1.);
            if front {
                c.skid = c.skid.max(slide);
            } else {
                c.slip = c.slip.max(slide).max(if locked { (v / 3.).min(1.) } else { 0. });
            }
        }
    }
    c.burn = burn.max_element();
    let spin = burn.min(Vec2::ONE);
    c.rally_burn = Some(spin);
    c.skid = c.skid.max(spin.x);
    c.slip = c.slip.max(spin.y);
    c.advance(nose, force, moment * c.handling().mass, assist, u.gas == 0., h);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{SeedableRng, rngs::StdRng};

    #[test]
    fn rally_draw_is_shared_and_reproducible() {
        let mut host = GameRng(StdRng::seed_from_u64(2026));
        let mut client = host.clone();
        let mut seen = [false; 3];
        for n in (2..=crate::net::proto::MAX_PLAYERS).cycle().take(60) {
            let a = Race::grid(Game::Rally, n, 2, &mut host);
            let b = Race::grid(Game::Rally, n, 2, &mut client);
            assert_eq!(a.laps, 2);
            assert_eq!(a.cars, b.cars);
            assert_eq!(a.paints, b.paints);
            assert_eq!(a.cars.len(), n);
            assert!(a.cars.iter().all(|car| car.kit == a.cars[0].kit));
            assert!((0..n).all(|i| !a.paints[..i].contains(&a.paints[i])));
            let model = a.cars[0].body();
            assert_eq!(a.rally.unwrap().body, model);
            seen[[Body::Niva, Body::Gazelle, Body::Bukhanka].iter().position(|&b| b == model).unwrap()] = true;
        }
        assert!(seen.into_iter().all(|ok| ok));
    }

    #[test]
    fn rally_wheels_spin_only_on_driven_axles_in_mud() {
        let road = course();
        let (at, side, _, _) = BOGS[0];
        for spec in POOL {
            let mut car = Car::new(road, spec.body.with_seed(0), at * road.lap, side);
            let gas = Pedals { gas: 1., ..default() };
            drive(&mut car, road, &spec, gas, 1. / 120.);
            let rates = car.wheel_rates();
            assert_eq!(rates.x > 1., spec.body != Body::Gazelle, "{}", spec.name);
            assert!(rates.y > 1., "{}", spec.name);
            car.pedals.hand = true;
            assert_eq!(car.wheel_rates().y, 0.);
        }
    }

    #[test]
    fn rally_mud_slows_and_pulls_the_wheel_that_enters_it() {
        let road = course();
        let spec = POOL[0];
        let trial = |at: f32, lane: f32, v: f32, gas: f32| {
            let mut c = Car::new(road, spec.body.with_seed(0), at * road.lap, lane);
            c.vel = dir(c.yaw) * v;
            for _ in 0..36 {
                drive(&mut c, road, &spec, Pedals { gas, ..default() }, 1. / 120.);
                c.place(road);
            }
            c
        };
        let (at, side, _, _) = BOGS[0];
        for (v, gas) in [(0., 1.), (12., 0.)] {
            let dry = trial(0., 0., v, gas);
            let wet = trial(at, side, v, gas);
            assert!(wet.vel.length() + 0.25 < dry.vel.length());
            if gas > 0. {
                assert!(wet.burn > dry.burn);
            }
        }
        // Справа сухо, слева вязнет. При торможении преимущество у асфальта.
        assert!(trial(at, 0., 7., 0.).spin > 0.01);
        assert!(trial(0., 0., 12., -1.).vel.length() + 0.5 < trial(at, side, 12., -1.).vel.length());
    }

    #[test]
    fn rally_edges_follow_the_visible_shoulder_on_both_sides() {
        let road = course();
        for side in [-1., 1.] {
            let mut widths = vec![];
            for i in 0..1000 {
                let d = road.lap * i as f32 / 1000.;
                let width = edge(road, d, side);
                assert!(width < WALL - 1.);
                assert_ne!(surface(road, d, side * (width - 0.01)), Surface::Verge);
                assert_eq!(surface(road, d, side * (width + 0.01)), Surface::Verge);
                if surface(road, d, 0.) == Surface::Asphalt {
                    assert_eq!(width, ROAD);
                } else {
                    widths.push(width);
                }
            }
            assert!(widths.iter().any(|&w| w < ROAD - 0.7) && widths.iter().any(|&w| w > ROAD + 0.7));
        }
    }

    #[test]
    fn rally_asphalt_is_in_three_pieces_and_cleans_the_tread() {
        let road = course();
        let paved = |d| surface(road, d, 0.) == Surface::Asphalt;
        let mut joins = 0;
        for i in 0..1000 {
            let d = (i as f32 + 0.5) * road.lap / 1000.;
            assert_eq!(paved(d), paved(d - road.lap));
            joins += (paved(d) && !paved(d - road.lap / 1000.)) as usize;
        }
        assert_eq!(joins, 3);
        // На стыке передние уже катятся по асфальту, задние ещё в грязи.
        let spec = POOL[2];
        let mut c = Car::new(road, spec.body.with_seed(0), 0.212 * road.lap, -2.1);
        c.vel = dir(c.yaw) * 10.;
        c.tread = [0.9; 4];
        drive(&mut c, road, &spec, Pedals::default(), 1. / 120.);
        assert_eq!(&c.mud[..2], &[0., 0.]);
        assert!(c.mud[2..].iter().all(|&d| d > 0.5));
        assert!(c.tread[0] > 0.8);
        for _ in 0..120 {
            drive(&mut c, road, &spec, Pedals::default(), 1. / 120.);
            c.place(road);
        }
        assert_eq!(c.tread, [0.; 4]);
    }

    #[test]
    fn rally_finish_uses_the_last_lap_and_interpolates_close_times() {
        let mut race = Race::rally(3, 2, POOL[1]);
        let t = race.road;
        for (i, (lap, speed)) in [(2., 9.), (1., 12.), (2., 15.)].into_iter().enumerate() {
            let car = &mut race.cars[i];
            *car = Car::new(t, car.kit, t.lap * lap - 0.09, (i as f32 - 1.) * 3.);
            car.vel = dir(car.yaw) * speed;
        }
        race.tick(59., 1. / 60., 130., |_, _| Pedals::default());
        assert!(race.cars[1].done.is_none());
        assert!(race.cars[2].done.unwrap() < race.cars[0].done.unwrap());
        assert_eq!(RoundOver::from_scores(&race.scores()).places, [1, 2, 0]);
    }

    #[test]
    fn rally_packs_finish_all_three_cars() {
        let road = course();
        let limit = Game::Rally.info().limit;
        let h = 1. / 60.;
        for spec in POOL {
            let model = spec.body;
            for n in [2, 3, 5, 8, 10] {
                let mut r = Race::rally(n, 1, spec);
                for k in 1..=(limit / h) as usize {
                    r.tick(k as f32 * h, h, limit, |i, r| r.cars[i].pilot(road, i, 0.1 + 0.9 * i as f32 / (n - 1) as f32, &r.cars));
                    assert!(r.cars.iter().all(|c| c.pos.is_finite() && c.lane.abs() < WALL + 0.3));
                    if r.cars.iter().all(|c| c.done.is_some()) {
                        break;
                    }
                }
                let times: Vec<_> = r.cars.iter().map(|c| c.done.unwrap_or(-c.d)).collect();
                println!("{model:?} {n}: {times:?}");
                assert!(r.cars.iter().all(|c| c.done.is_some()), "{model:?} {n}: {times:?}");
            }
        }
    }
}
