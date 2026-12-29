//! Координаты двора в метрах от въездной арки. Филиал в конце старой дороги
//! и тот же филиал на новой используют один план, включая стены и прилавки.
use super::{
    road::{Road, What},
    *,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Desk {
    Receive,
    Dispatch,
    Shop(u8),
    Pickup,
    Table(u8),
    Exit,
}

pub(super) const BAY: Vec2 = Vec2::new(10., 0.);
pub(super) const HALF_BAY: Vec2 = Vec2::new(4., 2.4);
pub(super) const TABLE: Vec2 = Vec2::new(10., 8.8);
pub(super) const FELT: Vec2 = Vec2::new(3.6, 2.);
pub(super) const SHUT: f32 = 19.;
pub(super) const CLERKS: [(Desk, f32); 2] = [(Desk::Receive, 6.), (Desk::Dispatch, 15.6)];
pub(super) const EXIT: Vec2 = Vec2::new(15.6, -4.2);
pub(super) const PICKUP: Vec2 = Vec2::new(13.6, 12.25);

/// Точка товара и направление от прилавка к покупателю. Нумерация как у GOODS.
pub(super) fn shelf(i: u8) -> (Vec2, Vec2) {
    match i {
        0..=4 => (Vec2::new(1.65, 6.4 + 1.3 * i as f32), Vec2::X),
        5..=8 => (Vec2::new(5.2 + 1.35 * (i - 5) as f32, 12.25), Vec2::NEG_Y),
        _ => (Vec2::new(18.35, 6.4 + 1.3 * (i - 9) as f32), Vec2::NEG_X),
    }
}

/// Восемь мест по трём сторонам стола. За четвёртой стоит крупье.
pub(super) fn edge(i: u8) -> Vec2 {
    TABLE
        + match i {
            0..=3 => Vec2::new(-1.35 + 0.9 * i as f32, -0.94),
            _ => Vec2::new(if i < 6 { -1.74 } else { 1.74 }, if i % 2 == 0 { -0.47 } else { 0.47 }),
        }
}

/// Направление от игрока в сторону сукна.
pub(super) fn inward(i: u8) -> Vec2 {
    match i {
        0..=3 => Vec2::Y,
        4..=5 => Vec2::X,
        _ => Vec2::NEG_X,
    }
}

#[derive(Clone, Copy)]
pub(super) struct Yard {
    pub origin: Vec2,
    pub axis: Vec2,
}

impl Yard {
    pub fn finish(road: &Road) -> Self {
        let (origin, axis) = road.pose(0, road.len, 0.);
        Self { origin, axis }
    }

    pub fn start(road: &Road) -> Self {
        let (park, axis) = road.pose(0, START, 0.);
        Self { origin: park - axis * BAY.x, axis }
    }

    pub fn on(&self, x: f32, y: f32) -> Vec2 {
        self.origin + self.axis * x + self.axis.perp() * y
    }

    pub fn local(&self, p: Vec2) -> Vec2 {
        let q = p - self.origin;
        Vec2::new(self.axis.dot(q), self.axis.perp_dot(q))
    }

    pub fn crossed(&self, p: Vec2) -> bool {
        let q = self.local(p);
        q.x >= 0. && q.x <= 22. && (-7.0..=14.).contains(&q.y)
    }

    pub fn parked(&self, p: Vec2) -> bool {
        (self.local(p) - BAY).abs().cmple(HALF_BAY).all()
    }

    pub fn gather(&self, i: usize) -> Vec2 {
        self.on(CLERKS[1].1 + (i % 4) as f32 * 0.55 - 0.825, 3.25 - (i / 4) as f32 * 0.6)
    }

    pub fn facing(&self) -> f32 {
        let t = self.axis.perp();
        t.y.atan2_x(t.x)
    }

    pub fn points(&self) -> impl Iterator<Item = (Desk, Vec2, f32)> {
        let here = move |desk, p: Vec2, z| (desk, self.on(p.x, p.y), z);
        CLERKS
            .into_iter()
            .map(move |(desk, x)| here(desk, Vec2::new(x, 4.13), 0.57))
            .chain([here(Desk::Exit, EXIT, 0.89), here(Desk::Pickup, PICKUP, 0.72)])
            .chain((0..casino::GOODS.len() as u8).map(move |k| here(Desk::Shop(k), shelf(k).0, 0.68)))
            .chain((0..8).map(move |k| here(Desk::Table(k), edge(k), 0.54)))
    }

    fn fit(&self, road: &mut Road, departing: bool) {
        // В near() заложено не более 4,2 м от центра препятствия до края.
        let mut wall = |what, x, y, w: f32, d: f32, h| {
            let half = Vec2::new(w, d) * 0.5;
            debug_assert!(half.length() < 4.2);
            road.put(what, (self.on(x, y), self.axis), half, h, 0.);
        };
        for side in [-1., 1.] {
            wall(What::Pillar, 0., 4.4 * side, 0.82, 0.82, 5.);
            wall(What::Pillar, SHUT, 3.9 * side, 0.54, 0.54, 1.25);
            wall(What::Wall, 10. + 9. * side, 9., 0.2, 8., 3.5);
            wall(What::Wall, 10. + 5.25 * side, 5., 7.5, 0.2, 3.5);
            wall(What::Counter, 10. + 8.4 * side, 9., 1., 6.5, 0.54);
        }
        for x in [4., 10., 16.] {
            wall(What::Wall, x, 13., 6., 0.2, 3.5);
        }
        for (_, x) in CLERKS {
            wall(What::Counter, x, 4.42, 2.4, 1., 0.54);
        }
        wall(What::Counter, 7.225, 12.35, 5.4, 1.1, 0.54);
        wall(What::Counter, PICKUP.x, 12.35, 2.4, 1.1, 0.54);
        wall(What::Counter, EXIT.x, EXIT.y, 1.1, 0.55, 1.9);
        wall(What::Table, TABLE.x, TABLE.y, FELT.x, FELT.y, 0.55);
        wall(What::Pillar, TABLE.x, TABLE.y + 1.27, 0.48, 0.48, 1.5);
        if !departing {
            wall(What::Wall, SHUT, 0., 0.18, 7.8, 1.12);
        }
    }
}

pub(super) fn build(road: &mut Road, with_start: bool) {
    Yard::finish(road).fit(road, false);
    if with_start {
        Yard::start(road).fit(road, true);
    }
    road.solids.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn approach(desk: Desk) -> Vec2 {
        match desk {
            Desk::Receive | Desk::Dispatch | Desk::Pickup => Vec2::NEG_Y,
            Desk::Shop(i) => shelf(i).1,
            Desk::Table(i) => -inward(i),
            Desk::Exit => Vec2::Y,
        }
    }

    #[test]
    fn all_displays_match_the_players_aim() {
        let mut rng = GameRng(rand::rngs::StdRng::seed_from_u64(7));
        let mut run = Run::new(7, &[true], &mut rng);
        run.stage_casino("delivery");
        let yard = Yard::finish(&run.road);
        for (desk, p, z) in yard.points() {
            let from = yard.local(p) + approach(desk) * 1.05;
            run.crew[0].pos = yard.on(from.x, from.y);
            run.crew[0].look = run.gaze(0, run.off(p, z));
            assert_eq!(run.target(0), Some(Hold::Desk(desk)));
        }
    }

    #[test]
    fn yard_has_clear_lanes_and_all_counters_can_be_reached() {
        for seed in 0..6 {
            let mut road = Road::new(seed);
            build(&mut road, true);
            for (yard, departing) in [(Yard::start(&road), true), (Yard::finish(&road), false)] {
                let free = |p, r| !road.near(p, r).any(|s| s.hard() && s.push(p, r).is_some());
                assert!(yard.parked(yard.on(10., 0.)));
                assert!(!yard.crossed(yard.on(-0.1, 0.)));
                for x in -4..=17 {
                    assert!(free(yard.on(x as f32, 0.), 1.25));
                }
                assert_eq!(free(yard.on(SHUT, 0.), 1.), departing);
                for i in 0..8 {
                    assert!(free(yard.gather(i), crew::R));
                }
                assert_eq!(yard.points().count(), 26);
                for (desk, p, z) in yard.points() {
                    let local = yard.local(p);
                    let from = local + approach(desk) * 1.05;
                    let eye = yard.on(from.x, from.y);
                    assert!(free(eye, crew::R), "{desk:?} в {local:?} при seed {seed}");
                    assert!(eye.extend(crew::EYE).distance(p.extend(z)) < 1.6);
                    assert!((road.up(eye) - road.up(yard.origin)).abs() < 0.015);
                }
            }
        }
    }
}
