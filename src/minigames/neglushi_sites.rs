//! Дома у дороги: заправка, магазин, мастерская, кафе и жилой дом. Здесь — стены, мебель и что где лежит,
//! а выглядит это по тем же прямоугольникам: `neglushi_land_view.rs`. В каждом доме стоит игровой автомат.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in super::super) enum Place {
    Fuel,
    Shop,
    Garage,
    Cafe,
    House,
}

impl Place {
    pub const ALL: [Place; 5] = [Place::Fuel, Place::Shop, Place::Garage, Place::Cafe, Place::House];
    /// Первая — заправка, дальше по кругу вразнобой: подряд одинаковых нет.
    pub(super) fn pick(n: usize, rng: &mut GameRng) -> Place {
        if n == 1 { Place::Fuel } else { Place::ALL[(n * 2 + rng.chance(0.5) as usize) % 5] }
    }
    /// Половина ширины, глубина и высота стен; сколько от осевой до крыльца.
    pub fn size(self) -> (Vec3, f32) {
        match self {
            Place::Fuel => (Vec3::new(3.2, 5., 2.5), 16.),
            Place::Shop => (Vec3::new(4.6, 7., 2.6), 11.),
            Place::Garage => (Vec3::new(4.4, 8., 3.1), 11.),
            Place::Cafe => (Vec3::new(5., 7., 2.6), 11.),
            Place::House => (Vec3::new(4.2, 7., 2.4), 11.5),
        }
    }
}

/// Дом: середина переднего края, вдоль дороги и от неё.
#[derive(Clone, Copy, Debug)]
pub(in super::super) struct Site {
    pub place: Place,
    pub org: Vec2,
    pub t: Vec2,
    pub out: Vec2,
    pub at: Vec2,
    /// Проём в передней стене: от и до.
    pub door: (f32, f32),
}

impl Site {
    /// `u` — вдоль дороги, `v` — вглубь от крыльца.
    pub fn on(&self, u: f32, v: f32) -> Vec2 {
        self.org + self.t * u + self.out * v
    }
    /// Площадка перед домом, от и до вдоль дороги: асфальт, а у жилого дома — накатанный грунт.
    pub fn lot(&self) -> (f32, f32) {
        let w = self.place.size().0.x;
        match self.place {
            Place::House => (-w - 8.5, w + 1.5),
            Place::Fuel => (-w - 6., w + 6.),
            // слева ржавеет чужая машина, справа стоянка
            _ => (-w - 8.5, w + 4.),
        }
    }
    pub fn ground(&self) -> Ground {
        if self.place == Place::House { Ground::Dirt } else { Ground::Asphalt }
    }
    /// На сколько метров точка внутри площадки; меньше нуля — снаружи.
    pub fn paved(&self, q: Vec2) -> f32 {
        let (a, b) = self.lot();
        let d = q - self.org;
        let (u, v) = (d.dot(self.t), d.dot(self.out));
        (u - a).min(b - u).min(-v).min(v + self.place.size().1)
    }
    /// Внутри ли точка.
    pub fn holds(&self, q: Vec2) -> bool {
        let (d, size) = (q - self.org, self.place.size().0);
        d.dot(self.t).abs() < size.x && (0. ..size.y).contains(&d.dot(self.out))
    }
}

/// Толщина стены пополам.
pub(in super::super) const WALL: f32 = 0.1;
/// Окно начинается отсюда: чушпан заглядывает, стоя на земле.
pub(in super::super) const SILL: f32 = 0.55;
/// Столешницы и средняя доска полки.
const DESK: f32 = 0.6;
pub(in super::super) const BOARD: f32 = 0.52;

impl Road {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn site(&mut self, place: Place, path: u8, d: f32, side: f32, n: usize, rng: &mut GameRng) {
        use What::*;
        let (size, back) = place.size();
        let (w, deep) = (size.x, size.y);
        let (org, t) = self.pose(path, d, side * back);
        let out = t.perp() * side;
        let door = match place {
            Place::Fuel => (-2.4, -0.9),
            Place::Shop => (-3.1, -1.5),
            Place::Garage => (-2., 1.6),
            Place::Cafe => (-0.8, 0.8),
            Place::House => (0.9, 2.3),
        };
        let site = Site { place, org, t, out, at: org + out * deep * 0.4, door };
        // прямоугольник от угла до угла; длинные стены — кусками, чтобы искать соседей недалеко (`near`)
        let mut list: Vec<Solid> = vec![];
        let mut span = |what: What, (u0, v0): (f32, f32), (u1, v1): (f32, f32), tall: f32| {
            let n = (((u1 - u0).max(v1 - v0)) / 4.).ceil().max(1.);
            for k in 0..n as usize {
                let at = |a: f32, b: f32, k: f32| if b - a > 4. { a + (b - a) * k / n } else { a };
                let end = |a: f32, b: f32, k: f32| if b - a > 4. { a + (b - a) * (k + 1.) / n } else { b };
                let k = k as f32;
                let (a, b) = (Vec2::new(at(u0, u1, k), at(v0, v1, k)), Vec2::new(end(u0, u1, k), end(v0, v1, k)));
                let mid = (a + b) * 0.5;
                list.push(Solid { what, at: site.on(mid.x, mid.y), t, half: (b - a) * 0.5, tall, seed: 0.5 });
            }
        };
        let h = size.z;
        // задняя и боковые стены
        span(Wall, (-w, deep - WALL), (w, deep + WALL), h);
        for u in [-w, w] {
            span(Wall, (u - WALL, -WALL), (u + WALL, deep - WALL), h);
        }
        // передняя: простенки, окно и проём
        let mut front = |a: f32, b: f32, glass: bool| {
            if glass && b - a > 1.4 {
                span(Wall, (a, -WALL), (a + 0.4, WALL), h);
                span(Sill, (a + 0.4, -WALL), (b - 0.4, WALL), SILL);
                span(Wall, (b - 0.4, -WALL), (b, WALL), h);
            } else {
                span(Wall, (a, -WALL), (b, WALL), h);
            }
        };
        front(-w + WALL, door.0, place != Place::Garage);
        front(door.1, w - WALL, place != Place::Garage);
        // мебель и куда класть: на пол и на столы с полками
        let (mut floor, mut desk): (Vec<(f32, f32)>, Vec<(f32, f32, f32)>) = (vec![], vec![]);
        let mut piece = |what: What, u: f32, v: f32, hu: f32, hv: f32, tall: f32| span(what, (u - hu, v - hv), (u + hu, v + hv), tall);
        let slot = match place {
            Place::Fuel => {
                piece(Counter, 1.4, 2.7, 1.3, 0.25, DESK);
                piece(Shelf, 0.7, 4.65, 2.2, 0.22, 1.3);
                for u in [-2.6, 2.6] {
                    // навес: две опоры, между ними колонки
                    piece(Pillar, u * 1.6, -6.2, 0.14, 0.14, 3.2);
                    piece(Pump, u * 0.5, -6.2, 0.3, 0.2, 1.25);
                }
                desk.extend([(0.7, 2.7, DESK), (2., 2.7, DESK), (-0.7, 4.6, BOARD), (0.6, 4.6, BOARD), (2., 4.6, BOARD)]);
                floor.extend([(-0.4, 1.4), (2.5, 1.3), (-1.4, 3.9)]);
                (-2.75, 2.9, Vec2::X)
            }
            Place::Shop => {
                piece(Shelf, 0.9, 2.9, 1.5, 0.24, 1.3);
                piece(Shelf, 0.9, 4.7, 1.5, 0.24, 1.3);
                piece(Shelf, 0., 6.65, 3., 0.22, 1.3);
                piece(Counter, 3.6, 3.4, 0.25, 1.5, DESK);
                desk.extend([(0.1, 2.9, BOARD), (1.6, 2.9, BOARD), (0.1, 4.7, BOARD), (1.6, 4.7, BOARD), (-1.6, 6.6, BOARD), (1.4, 6.6, BOARD), (3.6, 2.6, DESK), (3.6, 4.2, DESK)]);
                floor.extend([(-1.4, 2.2), (-1.6, 5.4), (2.9, 5.9)]);
                (-4.15, 4.2, Vec2::X)
            }
            Place::Garage => {
                piece(Counter, -0.6, 7.6, 2.4, 0.28, DESK);
                piece(Shelf, 4., 4., 0.24, 2., 1.3);
                desk.extend([(-2.2, 7.6, DESK), (-0.6, 7.6, DESK), (1., 7.6, DESK), (3.95, 2.8, BOARD), (3.95, 5.2, BOARD)]);
                floor.extend([(3., 1.), (-3.2, 1.2), (3.2, 7.1)]);
                (-3.95, 5., Vec2::X)
            }
            Place::Cafe => {
                for (u, v) in [(-3.4, 1.9), (3.4, 1.9), (0., 3.6)] {
                    piece(Table, u, v, 0.45, 0.45, 0.5);
                    desk.push((u, v, 0.5));
                }
                piece(Counter, 1., 5.6, 2.6, 0.25, DESK);
                piece(Shelf, 1., 6.7, 2.6, 0.2, 1.3);
                desk.extend([(-0.8, 5.6, DESK), (2.6, 5.6, DESK), (0., 6.65, BOARD), (2.4, 6.65, BOARD)]);
                floor.extend([(-2., 3.4), (4.4, 4.4), (4.4, 6.2)]);
                (-4.55, 5., Vec2::X)
            }
            Place::House => {
                // две комнаты, между ними проём
                piece(Wall, -0.4, 1.7, WALL, 1.6, h);
                piece(Wall, -0.4, 6., WALL, 0.9, h);
                piece(Bed, -3.4, 5.9, 0.6, 1., 0.34);
                piece(Stove, 0.4, 6.2, 0.5, 0.6, 1.5);
                piece(Table, 2.6, 4., 0.6, 0.45, 0.5);
                piece(Shelf, 3.8, 6., 0.22, 0.8, 1.3);
                desk.extend([(2.35, 4., 0.5), (2.9, 4.1, 0.5), (3.75, 5.6, BOARD), (3.75, 6.4, BOARD), (-3.4, 5.4, 0.36)]);
                floor.extend([(-1.4, 6.2), (-1.2, 1.2), (3.4, 1.4)]);
                (-3.75, 2.6, Vec2::X)
            }
        };
        let (u, v, face) = slot;
        piece(Slot, u, v, 0.3, 0.32, 1.35);
        let face = t * face.x + out * face.y;
        list.last_mut().unwrap().t = face;
        self.slots.push((site.on(u, v), face));
        self.solids.extend(list);

        rng.shuffle(&mut desk);
        rng.shuffle(&mut floor);
        // канистра и колесо есть в каждом доме: дальше бака до следующей не бывает, а запаска нужна всем
        let mut low = vec![Ware::Wheel(Tyre::Whole), Ware::Can(1.)];
        // свой домкрат легко забыть на обочине, а без него колёс не менять
        if n % 2 == 0 {
            low.push(Ware::Jack);
        }
        let mut high = vec![if n % 2 == 1 { Ware::Water(1.) } else { Ware::Ammo }];
        if rng.chance(0.35) {
            high.push(rng.pick(&[Ware::Gun(Weapon::Ak, 30), Ware::Gun(Weapon::Rifle, 10)]).unwrap());
        }
        // аптечка — удача: за заезд их попадается две-четыре
        if rng.chance(0.4) {
            high.push(Ware::Medkit);
        }
        for _ in 0..3 {
            high.push(Ware::Coins(rng.int(1, 5) as u8));
        }
        for (w, (u, v)) in low.into_iter().zip(floor) {
            self.loot.push((w, site.on(u, v), 0.));
        }
        for (w, (u, v, z)) in high.into_iter().zip(desk) {
            self.loot.push((w, site.on(u, v), z));
        }
        // перед домом ржавеет чужая машина: и с неё можно снять колесо
        if path == 0 && place != Place::Fuel {
            let lean = rng.range(-0.4, 0.4);
            let (at, way) = self.pose(path, d - w - 5.5, side * rng.range(8.5, 10.));
            self.put(Wreck, (at, dir(lean).rotate(way)), Vec2::new(2.1, 0.85), 1.4, rng.f());
        }
        self.sites.push(site);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Перед магазинами и заправками — асфальт, у домов грунт — до самой дороги, и на нём ничего не растёт.
    #[test]
    fn lots_are_paved_and_clear() {
        for k in 0..12 {
            let r = Road::new(k * 101 + 7);
            for s in &r.sites {
                let back = s.place.size().1;
                for v in 1..(back - 4.5) as i32 {
                    assert_eq!(r.find(s.on(1., -v as f32)).ground, s.ground(), "{:?} {v}", s.place);
                }
                assert!(!r.solids.iter().any(|o| matches!(o.what, What::Tree | What::Marker | What::Pole) && s.paved(o.at) > 0.), "{:?}", s.place);
            }
        }
    }

    /// Внутрь каждого дома можно войти и дойти до каждой вещи и до автомата, а сквозь стены — нельзя.
    #[test]
    fn houses_can_be_searched() {
        let mut seen = vec![];
        for k in 0..12 {
            let r = Road::new(k * 101 + 7);
            assert!(r.sites.len() >= 7 && r.slots.len() == r.sites.len(), "{}", r.sites.len());
            for (s, slot) in r.sites.iter().zip(&r.slots) {
                seen.push(s.place);
                let (size, _) = s.place.size();
                let free = |q: Vec2| r.near(q, 0.6).all(|o| o.push(q, 0.2).is_none());
                // разлив по клеткам от крыльца
                let cell = 0.2;
                let key = |i: i32, j: i32| s.on(i as f32 * cell, j as f32 * cell);
                let start = (((s.door.0 + s.door.1) * 0.5 / cell) as i32, -6);
                let mut been = std::collections::HashSet::from([start]);
                let mut todo = vec![start];
                while let Some((i, j)) = todo.pop() {
                    for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let n = (i + a, j + b);
                        let p = Vec2::new(n.0 as f32, n.1 as f32) * cell;
                        if p.x.abs() < size.x + 0.5 && (-1.4..size.y + 1.).contains(&p.y) && free(key(n.0, n.1)) && been.insert(n) {
                            todo.push(n);
                        }
                    }
                }
                let near = |q: Vec2| been.iter().map(|&(i, j)| key(i, j)).filter(|p| s.holds(*p)).map(|p| p.distance(q)).fold(f32::MAX, f32::min);
                for l in r.loot.iter().filter(|l| s.holds(l.1)) {
                    assert!(near(l.1) < 1., "{:?}: до {:?} не дотянуться: {}", s.place, l.0, near(l.1));
                }
                assert!(near(slot.0 + slot.1 * 0.8) < 0.3, "{:?}: к автомату не подойти", s.place);
                let has = |f: fn(&Ware) -> bool| r.loot.iter().any(|l| s.holds(l.1) && f(&l.0));
                assert!(has(|w| matches!(w, Ware::Can(_))) && has(|w| matches!(w, Ware::Wheel(_))) && has(|w| matches!(w, Ware::Coins(_))));
                // пол ровный, и дом не стоит на дороге
                for (u, v) in [(-size.x, 0.), (size.x, 0.), (-size.x, size.y), (size.x, size.y), (0., -4.)] {
                    assert!((r.up(s.on(u, v)) - r.up(s.at)).abs() < 0.03, "{:?}: пол косой", s.place);
                }
            }
        }
        assert!(Place::ALL.iter().all(|p| seen.contains(p)));
    }
}
