//! Как выглядят дома у дороги: стены и мебель лепятся по тем же прямоугольникам, что и в правилах (`neglushi_sites.rs`),
//! а крыши, полы, вывески и навес добавлены только для глаз.
use super::super::super::road::{BOARD, Place, Site, WALL};
use super::*;

/// Верх проёма и окна, м: чушпан в шапке проходит.
const HEAD: f32 = 1.75;
const DARK: Vec3 = Vec3::new(0.030, 0.028, 0.026);
const GOLD: Vec3 = Vec3::new(0.62, 0.36, 0.05);

/// Краски дома: снаружи, отделка, обои и пол двух тонов.
fn coat(p: Place) -> [Vec3; 5] {
    let v = Vec3::new;
    match p {
        Place::Fuel => [v(0.50, 0.50, 0.46), v(0.42, 0.045, 0.03), v(0.36, 0.42, 0.40), v(0.26, 0.26, 0.24), v(0.11, 0.12, 0.12)],
        Place::Shop => [v(0.40, 0.44, 0.24), v(0.05, 0.20, 0.09), v(0.46, 0.42, 0.30), v(0.32, 0.25, 0.17), v(0.17, 0.10, 0.06)],
        Place::Garage => [v(0.27, 0.105, 0.065), v(0.10, 0.11, 0.12), v(0.24, 0.24, 0.23), v(0.115, 0.11, 0.105), v(0.09, 0.087, 0.083)],
        Place::Cafe => [v(0.52, 0.27, 0.08), v(0.14, 0.05, 0.03), v(0.42, 0.29, 0.16), v(0.40, 0.36, 0.28), v(0.22, 0.05, 0.035)],
        Place::Pharmacy => [v(0.65, 0.72, 0.65), v(0.03, 0.31, 0.17), v(0.47, 0.62, 0.48), v(0.29, 0.44, 0.39), v(0.58, 0.66, 0.63)],
        Place::Police => [v(0.21, 0.25, 0.30), v(0.02, 0.10, 0.32), v(0.26, 0.34, 0.37), v(0.14, 0.15, 0.17), v(0.19, 0.21, 0.23)],
        Place::House => [v(0.075, 0.19, 0.27), v(0.52, 0.50, 0.44), v(0.36, 0.30, 0.16), v(0.21, 0.12, 0.06), v(0.17, 0.095, 0.05)],
    }
}

/// Где в доме лампочка, м: из неё и свет (`scene::shine`).
pub(in super::super) fn bulb(o: &Site) -> (Vec2, f32) {
    (o.on(0.8, o.place.size().0.y * 0.45), o.place.size().0.z - 0.22)
}
/// Барабан `j` в осях автомата: лицом к +x, м.
pub(in super::super) fn reel(j: usize) -> Vec3 {
    Vec3::new(0.322, (j as f32 - 1.) * 0.165, 0.84)
}
/// Рычаг автомата: где ось.
pub(in super::super) const LEVER: Vec3 = Vec3::new(0.08, 0.37, 0.72);

pub(in super::super) fn lever() -> Shape {
    let mut s = Shape::new(leaf::LEAF);
    s.rod(Vec3::ZERO, Vec3::Z * 7.4, (0.55, 0.45), 6, Vec3::splat(0.42), mark::SOLID, 0.);
    s.orb(Vec3::Z * 8., Vec3::splat(1.35), 5, Vec3::new(0.62, 0.03, 0.02), mark::GLOSS, 0.);
    s
}

/// Стопки монет: `n` штук вразвалку.
pub(in super::super) fn coins(n: u8) -> Shape {
    let mut s = Shape::new(leaf::LEAF);
    for i in 0..(n as i32).min(8) {
        let pile = i % 3;
        let at = (Vec2::from_angle(pile as f32 * 2.2 + 0.4) * if n > 1 { 1.5 } else { 0. } + Vec2::new(dice(i, 3) - 0.5, dice(i, 4) - 0.5) * 0.6).extend((i / 3) as f32 * 0.5);
        s.rod(at, at + Vec3::Z * 0.46, (1.45, 1.45), 12, GOLD * (0.85 + 0.3 * dice(i, 5)), mark::GLOSS, 0.);
        s.rod(at + Vec3::Z * 0.44, at + Vec3::Z * 0.5, (1.05, 1.05), 10, GOLD * 1.35, mark::GLOSS, 0.);
    }
    s
}

/// Кисть в осях дома: вдоль дороги, вглубь и вверх, м.
struct Brush<'a> {
    s: &'a mut Shape,
    org: Vec3,
    t: Vec3,
    out: Vec3,
}
impl Brush<'_> {
    fn on(&self, u: f32, v: f32, z: f32) -> Vec3 {
        self.org + (self.t * u + self.out * v + Vec3::Z * z) * METRE
    }
    /// Брусок серединой в точке, размеры в метрах.
    fn bar(&mut self, u: f32, v: f32, z: f32, size: Vec3, c: Vec3, m: f32) {
        let tf = Transform::from_translation(self.on(u, v, z)).with_rotation(Quat::from_rotation_z(self.t.truncate().to_angle()));
        self.s.bar(&tf, size * METRE, c, m, 0.);
    }
    fn solid(&mut self, u: f32, v: f32, z: f32, size: Vec3, c: Vec3) {
        self.bar(u, v, z, size, c, mark::SOLID);
    }
    /// Плашка лицом к дороге (`face` < 0) или внутрь: картинка с листа.
    fn picture(&mut self, (u, v, z): (f32, f32, f32), (w, h): (f32, f32), face: f32, r: space::Cut, k: f32) {
        let q = |x: f32, y: f32| self.on(u + x * w * 0.5, v, z + y * h * 0.5);
        let flip = self.t.cross(self.out).z * face;
        let q = if flip > 0. { [q(-1., 1.), q(1., 1.), q(1., -1.), q(-1., -1.)] } else { [q(1., 1.), q(-1., 1.), q(-1., -1.), q(1., -1.)] };
        self.s.quad(q, r, Vec3::splat(k));
    }
    fn orb(&mut self, u: f32, v: f32, z: f32, r: f32, c: Vec3, m: f32) {
        let at = self.on(u, v, z);
        self.s.orb(at, Vec3::splat(r * METRE), 5, c, m, 0.);
    }
    fn rod(&mut self, a: Vec3, b: Vec3, r: f32, c: Vec3) {
        let (a, b) = (self.on(a.x, a.y, a.z), self.on(b.x, b.y, b.z));
        self.s.rod(a, b, (r * METRE, r * METRE), 7, c, mark::SOLID, 0.);
    }

    /// Служебная легковушка. У работающего аккумулятора видны зелёный глазок и клеммы.
    fn donor(&mut self, u: f32, v: f32, place: Place) {
        let lifted = place == Place::Garage;
        let police = place == Place::Police;
        let z = if lifted { 0.9 } else { 0. };
        let body = match place {
            Place::Police => Vec3::splat(0.82),
            Place::Garage => Vec3::new(0.53, 0.08, 0.04),
            _ => Vec3::new(0.21, 0.36, 0.21),
        };
        let blue = Vec3::new(0.02, 0.09, 0.5);
        let chrome = Vec3::splat(0.47);
        let glass = Vec3::new(0.035, 0.075, 0.10);
        if lifted {
            // Стойки подъёмника, лапы под порогами, полосы на подвижных частях.
            for sign in [-1., 1.] {
                let y = v + sign * 0.95;
                self.solid(u, y, 1.3, Vec3::new(0.21, 0.18, 2.6), blue);
                for i in -1..=1 {
                    self.solid(u, y, 1. + i as f32 * 0.17, Vec3::new(0.24, 0.20, 0.08), GOLD);
                }
                self.solid(u, y, 0.09, Vec3::new(0.68, 0.45, 0.18), DARK);
                for x in [-0.85, 0.85] {
                    self.rod(Vec3::new(u, y, 1.09), Vec3::new(u + x, v + sign * 0.45, 1.09), 0.075, GOLD);
                }
            }
        }
        self.bar(u, v, z + 0.55, Vec3::new(4., 1.62, 0.53), body, mark::GLOSS);
        self.bar(u - 0.14, v, z + 1.04, Vec3::new(2.15, 1.48, 0.51), glass, mark::GLOSS);
        self.solid(u - 0.14, v, z + 1.34, Vec3::new(2.22, 1.53, 0.10), body);
        for sign in [-1., 1.] {
            let y = v + sign * 0.75;
            self.solid(u + 1.99 * sign, v, z + 0.35, Vec3::new(0.13, 1.7, 0.12), chrome);
            for x in [-1.2, -0.1, 0.92] {
                self.solid(u + x, y, z + 1.05, Vec3::new(0.072, 0.065, 0.53), body);
            }
            self.solid(u, v + sign * 0.815, z + 0.61, Vec3::new(3.95, 0.026, if police { 0.24 } else { 0.04 }), if police { blue } else { chrome });
            self.bar(u + 2.01, v + 0.54 * sign, z + 0.65, Vec3::new(0.05, 0.35, 0.16), Vec3::new(1.25, 1., 0.68), mark::LAMP);
            self.bar(u - 2.01, v + 0.61 * sign, z + 0.65, Vec3::new(0.05, 0.26, 0.16), Vec3::new(0.8, 0.05, 0.02), mark::LAMP);
            for x in [-1.27, 1.27] {
                let axis = |r: f32| Vec3::new(u + x, v + r * sign, z + 0.31);
                self.rod(axis(0.64), axis(0.86), 0.31, DARK);
                self.rod(axis(0.86), axis(0.88), 0.17, chrome);
            }
            for x in [-1.03, 0.09] {
                self.solid(u + x, v + sign * 0.828, z + 0.75, Vec3::new(0.16, 0.035, 0.035), DARK);
            }
        }
        self.solid(u + 2.01, v, z + 0.63, Vec3::new(0.04, 0.66, 0.22), DARK);
        self.solid(u + 1.35, v, z + 0.85, Vec3::new(0.34, 0.35, 0.12), DARK);
        self.bar(u + 1.35, v, z + 0.92, Vec3::new(0.14, 0.08, 0.03), Vec3::new(0.16, 2., 0.21), mark::LAMP);
        for sign in [-1., 1.] {
            self.solid(u + 1.35, v + 0.13 * sign, z + 0.93, Vec3::splat(0.06), if sign > 0. { Vec3::X } else { chrome });
        }
        if police {
            self.solid(u - 0.1, v, z + 1.43, Vec3::new(0.24, 1.05, 0.08), DARK);
            for sign in [-1., 1.] {
                self.bar(u - 0.1, v + sign * 0.27, z + 1.54, Vec3::new(0.24, 0.48, 0.14), if sign > 0. { Vec3::new(4., 0.09, 0.02) } else { Vec3::new(0.02, 0.6, 4.) }, mark::LAMP);
            }
            self.rod(Vec3::new(u - 1.6, v, 0.8), Vec3::new(u - 1.87, v, 2.15), 0.015, DARK);
        }
    }
}

impl Land<'_> {
    fn brush<'a>(&self, s: &'a mut Shape, o: &Site) -> Brush<'a> {
        Brush { s, org: self.at(o.org, 0.), t: o.t.extend(0.), out: o.out.extend(0.) }
    }

    /// Пол, крыша, вывеска и всё, обо что не бьются.
    pub(super) fn houses(&self, s: &mut Shape) {
        for (n, o) in self.road.sites.iter().enumerate().filter(|(_, o)| self.mine(o.at)) {
            let mut b = self.brush(s, o);
            let (size, _) = o.place.size();
            let (w, deep, h) = (size.x, size.y, size.z);
            let [wall, trim, paper, floor, tile] = coat(o.place);
            // пол плиткой, у дома — досками
            let (nu, nv) = if o.place == Place::House { (1, (deep / 0.3) as i32) } else { ((w * 2. / 0.6) as i32, (deep / 0.6) as i32) };
            for (i, j) in (0..nu).flat_map(|i| (0..nv).map(move |j| (i, j))) {
                let (du, dv) = (w * 2. / nu as f32, deep / nv as f32);
                let (u, v) = (-w + i as f32 * du, j as f32 * dv);
                let c = if (i + j) % 2 == 0 { floor } else { tile } * (0.85 + 0.3 * dice(i + n as i32 * 7, j));
                let q = [b.on(u, v, 0.03), b.on(u + du, v, 0.03), b.on(u + du, v + dv, 0.03), b.on(u, v + dv, 0.03)];
                b.s.skin(q, [Vec2::ZERO; 4], Vec3::Z, c, mark::SOLID);
            }
            // крыльцо и притолока
            let (a, z) = o.door;
            let (mid, wide) = ((a + z) * 0.5, z - a);
            let head = if o.place == Place::Garage { 2.45 } else { HEAD };
            b.solid(mid, -0.35, 0.01, Vec3::new(wide + 0.5, 0.7, 0.06), Vec3::splat(0.16));
            b.solid(mid, 0., (head + h) * 0.5, Vec3::new(wide + 0.02, WALL * 2., h - head), wall);
            for (u, long, z, tall) in [(mid, wide + 0.24, head + 0.05, 0.12), (a - 0.05, 0.12, head * 0.5, head), (z + 0.05, 0.12, head * 0.5, head)] {
                b.solid(u, 0., z, Vec3::new(long, 0.27, tall), trim);
            }
            // дверь распахнута внутрь и прижата к стене; у мастерской ворота подняты под потолок
            if o.place == Place::Garage {
                b.picture((mid, 0.9, h - 0.12), (wide, 0.01), 1., leaf::GATE_BLUE, 0.8);
                b.solid(mid, 1.05, h - 0.2, Vec3::new(wide, 1.9, 0.05), Vec3::new(0.06, 0.11, 0.16));
            } else {
                b.solid(a - 0.04, wide * 0.42, head * 0.5, Vec3::new(0.05, wide * 0.8, head - 0.04), trim * 0.8);
                b.orb(a + 0.01, wide * 0.74, 0.72, 0.035, GOLD, mark::GLOSS);
            }
            self.roof(&mut b, o, n as i32);
            // лампочка на шнуре
            let (at, z) = bulb(o);
            let q = at - o.org;
            let (u, v) = (q.dot(o.t), q.dot(o.out));
            b.rod(Vec3::new(u, v, z), Vec3::new(u, v, h), 0.012, DARK);
            b.orb(u, v, z, 0.075, Vec3::new(4.2, 3., 1.5), mark::LAMP);
            // стены внутри: плинтус и то, что на них висит
            for (u0, v0, su, sv) in [(0., deep - WALL - 0.015, w * 2., 0.03), (-w + WALL + 0.015, deep * 0.5, 0.03, deep), (w - WALL - 0.015, deep * 0.5, 0.03, deep)] {
                b.solid(u0, v0, 0.07, Vec3::new(su, sv, 0.12), paper * 0.35);
            }
            let back = deep - WALL - 0.02;
            match o.place {
                Place::House => {
                    // Свет в окнах, на верёвке у крыльца сушатся полотенца и рубахи.
                    b.bar(-2.4, back - 0.06, 2.06, Vec3::new(1.25, 0.13, 0.08), Vec3::new(1.9, 1.1, 0.34), mark::LAMP);
                    for u in [-4.1, -0.45] {
                        b.rod(Vec3::new(u, -1.6, 0.), Vec3::new(u, -1.6, 1.86), 0.04, WOOD);
                    }
                    b.rod(Vec3::new(-4.1, -1.6, 1.8), Vec3::new(-0.45, -1.6, 1.8), 0.012, DARK);
                    for (i, c) in [Vec3::new(0.62, 0.13, 0.12), Vec3::splat(0.69), Vec3::new(0.15, 0.25, 0.55), Vec3::splat(0.62)].into_iter().enumerate() {
                        let u = -3.6 + i as f32 * 0.85;
                        b.solid(u, -1.6, 1.49, Vec3::new(0.44, 0.025, 0.62), c);
                        if i % 2 == 0 {
                            b.solid(u, -1.6, 1.68, Vec3::new(0.75, 0.03, 0.22), c);
                        }
                        for side in [-1., 1.] {
                            b.solid(u + side * 0.17, -1.6, 1.8, Vec3::new(0.04, 0.04, 0.1), GOLD);
                        }
                    }
                    // ковёр на стене — над лежанкой, другой на полу
                    b.picture((-2.6, back, 1.35), (1.9, 1.1), -1., leaf::CARPET, 1.);
                    let q = [b.on(1.2, 2., 0.045), b.on(3.2, 2., 0.045), b.on(3.2, 3.2, 0.045), b.on(1.2, 3.2, 0.045)];
                    b.s.quad(q, leaf::RUG, Vec3::splat(0.95));
                }
                Place::Shop | Place::Fuel => {
                    // холодильник с бутылками светится
                    let u = if o.place == Place::Shop { w - 0.75 } else { -1.9 };
                    b.solid(u, back - 0.2, 0.75, Vec3::new(0.9, 0.36, 1.5), Vec3::splat(0.34));
                    b.bar(u, back - 0.385, 0.78, Vec3::new(0.76, 0.01, 1.2), Vec3::new(0.55, 0.85, 1.05), mark::LAMP);
                    for i in 0..12 {
                        let (x, z) = (u - 0.3 + (i % 4) as f32 * 0.2, 0.36 + (i / 4) as f32 * 0.4);
                        let c = [Vec3::new(0.5, 0.05, 0.02), Vec3::new(0.05, 0.3, 0.06), Vec3::new(0.6, 0.35, 0.03)][(dice(i, n as i32) * 3.) as usize % 3];
                        b.rod(Vec3::new(x, back - 0.41, z - 0.12), Vec3::new(x, back - 0.41, z + 0.1), 0.045, c);
                    }
                }
                Place::Garage => {
                    // инструмент на щите и шины стопкой
                    b.solid(-0.6, back, 1.35, Vec3::new(3.4, 0.03, 0.9), Vec3::new(0.15, 0.09, 0.045));
                    for i in 0..9 {
                        let (u, long) = (-2. + i as f32 * 0.35, 0.22 + 0.3 * dice(i, 71));
                        b.rod(Vec3::new(u, back - 0.05, 1.68), Vec3::new(u, back - 0.05, 1.68 - long), 0.018, Vec3::splat(0.35));
                        b.solid(u, back - 0.05, 1.68 - long, Vec3::new(0.09, 0.03, 0.06), if i % 3 == 0 { Vec3::new(0.5, 0.05, 0.03) } else { Vec3::splat(0.3) });
                    }
                    for i in 0..4 {
                        let z = 0.12 + i as f32 * 0.21;
                        b.rod(Vec3::new(w - 0.55, 7.2, z - 0.09), Vec3::new(w - 0.55, 7.2, z + 0.09), 0.36, Vec3::splat(0.022));
                        b.rod(Vec3::new(w - 0.55, 7.2, z - 0.1), Vec3::new(w - 0.55, 7.2, z + 0.1), 0.2, Vec3::splat(0.07));
                    }
                }
                Place::Pharmacy => {
                    // Крест на козырьке и на месте, где медик принимает лежачих.
                    let neon = Vec3::new(0.12, 2.4, 0.49);
                    b.solid(0., -0.5, 2.12, Vec3::new(3.5, 1.1, 0.14), trim);
                    for (a, c) in [(1.4, 0.42), (0.42, 1.4)] {
                        b.bar(0., -1.15, 0.048, Vec3::new(a, c, 0.012), neon * 0.68, mark::LAMP);
                    }
                    for i in 0..8 {
                        let u = (i as f32 - 3.5) * 0.5;
                        for z in [0.19, 0.41] {
                            b.solid(u, 2.303, z, Vec3::new(0.475, 0.03, 0.20), wall);
                            b.solid(u, 2.274, z, Vec3::new(0.19, 0.03, 0.04), trim);
                        }
                    }
                    for u in [-2.5, 0., 2.5] {
                        b.bar(u, back - 0.13, 2.05, Vec3::new(1.42, 0.11, 0.1), Vec3::new(2.3, 2.8, 2.7), mark::LAMP);
                    }
                }
                Place::Police => {
                    // Оружейная за решёткой по бокам стойки и рация дежурного.
                    for side in [-1., 1.] {
                        for k in 0..6 {
                            let x = side * (1.1 + k as f32 * 0.55);
                            b.rod(Vec3::new(x, 3.18, 1.23), Vec3::new(x, 3.18, 2.42), 0.027, DARK);
                        }
                        for z in [1.23, 2.42] {
                            b.solid(2.49 * side, 3.18, z, Vec3::new(2.88, 0.08, 0.08), trim);
                        }
                        b.solid(1.12 * side, 3.1, 0.93, Vec3::new(0.08, 0.08, 0.68), trim);
                    }
                    b.solid(1.8, 3., 0.74, Vec3::new(0.27, 0.17, 0.28), DARK);
                    b.rod(Vec3::new(1.9, 3., 0.86), Vec3::new(1.94, 3., 1.21), 0.014, DARK);
                    b.bar(1.8, 2.91, 0.8, Vec3::new(0.15, 0.03, 0.06), Vec3::new(0.13, 1.3, 0.39), mark::LAMP);
                }
                Place::Cafe => {
                    // меню мелом и самовар
                    b.solid(-1.9, back, 1.4, Vec3::new(1.5, 0.04, 0.9), Vec3::new(0.02, 0.035, 0.028));
                    for i in 0..5 {
                        b.bar(-2.05 + 0.1 * dice(i, 3), back - 0.03, 1.7 - i as f32 * 0.15, Vec3::new(0.5 + 0.5 * dice(i, 9), 0.01, 0.035), Vec3::splat(0.5), mark::SOLID);
                    }
                    b.orb(3.2, 5.6, 0.86, 0.17, GOLD, mark::GLOSS);
                    b.rod(Vec3::new(3.2, 5.6, 0.62), Vec3::new(3.2, 5.6, 1.14), 0.06, GOLD);
                }
            }
        }
    }

    /// Площадка от дороги до крыльца: рваный по бокам, со стёртой разметкой стоянки.
    pub(super) fn lots(&self, s: &mut Shape) {
        for o in self.road.sites.iter().filter(|o| self.mine(o.at)) {
            let ((a, b), dirt) = (o.lot(), o.place == Place::House);
            // откуда начинается: чуть под полотном дороги, она здесь может и поворачивать
            let edge = |u: f32| {
                let mut v = -o.place.size().1;
                for _ in 0..2 {
                    let spot = self.road.find(o.on(u, v));
                    v += spot.half - 0.5 - spot.lane.abs();
                }
                v
            };
            let fold = |x: f32| (x.rem_euclid(2.) - 1.).abs();
            const DEEP: usize = 12;
            let many = ((b - a) / 0.9) as usize;
            let row = |i: usize| -> Vec<(Vec3, Vec2, Vec3)> {
                let k = i as f32 / many as f32;
                let u0 = a + (b - a) * k;
                let from = edge(u0);
                (0..=DEEP)
                    .map(|j| {
                        let h = j as f32 / DEEP as f32;
                        let v = from + (0.1 - from) * h;
                        // бока выкрошены, а к дороге съезд расходится
                        let side = if i < 2 { -1. } else if i + 2 > many { 1. } else { 0. };
                        let u = u0 + side * (1.3 * (1. - h).powi(3) + 0.9 * (noise(Vec2::new(v * 0.9, u0)) - 0.5));
                        let rim = i == 0 || i == many;
                        let p = o.on(u, v);
                        let worn = 0.86 + 0.3 * noise(p / 2.3) + 0.12 * dice(i as i32, j as i32);
                        // грунт — той же глиной, что и просёлок
                        let clay = Vec3::new(3.1, 1.52, 0.72) * 0.85;
                        let tone = if dirt { clay } else if rim { Vec3::new(1.05, 0.86, 0.5) * 0.7 } else { Vec3::splat(1.05) } * worn;
                        (self.at(p, if rim { -1.1 } else { 0.14 }), if dirt { Vec2::new(0.16 + 0.48 * fold(u / 15.), 0.03 + 0.31 * fold(v / 7.)) } else { Vec2::new(fold(u / 15.), 0.1 + 0.6 * fold(v / 7.)) }, tone)
                    })
                    .collect()
            };
            let mut was = row(0);
            for i in 1..=many {
                let now = row(i);
                for j in 0..DEEP {
                    let q = [was[j], now[j], now[j + 1], was[j + 1]];
                    s.lit(q.map(|p| p.0), q.map(|p| p.1), Vec3::Z, q.map(|p| p.2), 1.);
                }
                was = now;
            }
            if dirt || o.place == Place::Fuel {
                continue;
            }
            if o.place == Place::Garage {
                // Жёлтые уголки очерчивают именно ту площадку, где берутся за кузов.
                let mut b = self.brush(s, o);
                let yellow = Vec3::new(1.1, 0.71, 0.09);
                let mut stripe = |u: f32, v: f32, x: f32, y: f32| {
                    b.bar(u, Site::BAY + v, 0.023, Vec3::new(x, y, 0.006), yellow, mark::PLAIN);
                };
                for x in [-1., 1.] {
                    for y in [-1., 1.] {
                        stripe(x * (Site::BAY_HALF.x - 0.57), y * Site::BAY_HALF.y, 1.28, 0.14);
                        stripe(x * Site::BAY_HALF.x, y * (Site::BAY_HALF.y - 0.5), 0.14, 1.);
                    }
                }
                // Ключ и буква P рядом напоминают про ручник.
                stripe(0.65, 0., 0.23, 1.38);
                for side in [-1., 1.] {
                    stripe(0.65, 0.57 * side, 0.7, 0.18);
                    for x in [0.38, 0.92] {
                        stripe(x, 0.76 * side, 0.16, 0.36);
                    }
                }
                let sign = o.t.perp_dot(o.out);
                stripe(-0.95 - sign * 0.38, 0., 0.18, 1.72);
                stripe(-0.95 + sign * 0.38, 0.39, 0.18, 0.83);
                for y in [0., 0.77] {
                    stripe(-0.95, y, 0.83, 0.18);
                }
                continue;
            }
            // места для машин — справа от двери, носом к стене
            let n = ((b - 0.6 - o.door.1 - 0.6) / 2.7) as i32;
            for i in 0..=n {
                let u = o.door.1 + 0.6 + i as f32 * 2.7;
                for m in 0..6 {
                    let (v0, v1) = (-0.9 - m as f32 * 0.65, -0.9 - (m + 1) as f32 * 0.65);
                    let fade = noise(o.on(u, v0) / 1.4);
                    if fade > 0.2 {
                        let on = |du: f32, v: f32| self.at(o.on(u + du, v), 0.5);
                        s.skin([on(-0.09, v0), on(0.09, v0), on(0.09, v1), on(-0.09, v1)], [Vec2::ZERO; 4], Vec3::Z, CREAM * (0.8 + 0.7 * fade), mark::PLAIN);
                    }
                }
            }
        }
    }

    fn roof(&self, b: &mut Brush, o: &Site, n: i32) {
        let (size, _) = o.place.size();
        let (w, deep, h) = (size.x, size.y, size.z);
        let [wall, trim, paper, ..] = coat(o.place);
        b.solid(0., deep * 0.5, h + 0.05, Vec3::new(w * 2. + 0.2, deep + 0.2, 0.1), paper * 0.7);
        if o.place == Place::House {
            // двускатная, коньком вдоль дороги
            let (top, e) = (h + 1.7, 0.45);
            let v = |b: &Brush, u: f32, k: f32| b.on(u * (w + 0.4), deep * 0.5 + k * (deep * 0.5 + e), if k == 0. { top } else { h - 0.05 });
            for k in [-1., 1.] {
                let q = [v(b, -1., 0.), v(b, 1., 0.), v(b, 1., k), v(b, -1., k)];
                let out = b.out * k + Vec3::Z;
                b.s.skin(q, [Vec2::ZERO; 4], out, Vec3::new(0.23, 0.075, 0.045), mark::SOLID);
                for i in 0..8 {
                    // листы внахлёст
                    let u = (i as f32 + 0.5) / 4. - 1.;
                    let (a, z) = (v(b, u, 0.) + Vec3::Z * 0.6, v(b, u, k) + Vec3::Z * 0.6);
                    b.s.rod(a, z, (0.5, 0.5), 4, Vec3::new(0.17, 0.055, 0.035), mark::SOLID, 0.);
                }
            }
            for u in [-w, w] {
                let q = [b.on(u, deep * 0.5, top - 0.1), b.on(u, deep * 0.5, top - 0.1), b.on(u, deep + 0.1, h), b.on(u, -0.1, h)];
                b.s.skin(q, [Vec2::ZERO; 4], b.t * u, wall * 0.9, mark::SOLID);
                b.solid(u + 0.03 * u.signum(), deep * 0.5, h + 0.55, Vec3::new(0.06, 0.6, 0.6), trim);
                b.solid(u + 0.05 * u.signum(), deep * 0.5, h + 0.55, Vec3::new(0.06, 0.42, 0.42), DARK);
            }
            b.solid(0.4, 6.2, h + 1.7, Vec3::new(0.55, 0.55, 1.6), Vec3::new(0.30, 0.10, 0.06));
            return;
        }
        // карниз
        for (u, v, su, sv) in [(0., -0.12, w * 2. + 0.5, 0.14), (0., deep + 0.12, w * 2. + 0.5, 0.14), (-w - 0.17, deep * 0.5, 0.14, deep + 0.3), (w + 0.17, deep * 0.5, 0.14, deep + 0.3)] {
            b.solid(u, v, h + 0.14, Vec3::new(su, sv, 0.4), trim);
        }
        b.solid(0., deep * 0.5, h + 0.16, Vec3::new(w * 2. + 0.2, deep + 0.2, 0.1), Vec3::splat(0.07));
        // вывеска: сама вещь, а не слово; в сумерках горит
        let (u, v, z) = (if o.place == Place::Fuel { 1.2 } else { 0. }, -0.25, h + 0.95);
        let glow = |c: Vec3| c * c * 1.5;
        b.solid(u, v + 0.1, z, Vec3::new(2.4, 0.1, 1.3), DARK);
        for (du, dz, su, sz) in [(0., 0.66, 2.5, 0.07), (0., -0.66, 2.5, 0.07), (-1.22, 0., 0.07, 1.3), (1.22, 0., 0.07, 1.3)] {
            b.bar(u + du, v + 0.05, z + dz, Vec3::new(su, 0.08, sz), glow(Vec3::new(0.9, 0.55, 0.16)), mark::LAMP);
        }
        let mut lamp = |du: f32, dz: f32, su: f32, sz: f32, c: Vec3| b.bar(u + du, v + 0.03, z + dz, Vec3::new(su, 0.06, sz), glow(c), mark::LAMP);
        match o.place {
            Place::Fuel => {
                // колонка со шлангом
                let c = Vec3::new(1., 0.22, 0.10);
                lamp(-0.25, 0., 0.5, 0.95, c);
                lamp(-0.25, 0.2, 0.32, 0.26, Vec3::new(0.02, 0.02, 0.02));
                for (x, y, a, b) in [(0.2, 0.2, 0.4, 0.07), (0.4, -0.05, 0.07, 0.56), (0.5, -0.32, 0.26, 0.07), (0.62, 0., 0.07, 0.7)] {
                    lamp(x, y, a, b, c);
                }
            }
            Place::Shop => {
                // бутылка, батон и банка
                let c = Vec3::new(0.25, 1., 0.35);
                lamp(-0.7, -0.12, 0.28, 0.68, c);
                lamp(-0.7, 0.36, 0.11, 0.3, c);
                for i in 0..4 {
                    lamp(-0.16 + i as f32 * 0.19, -0.26 + 0.03 * (i % 3) as f32, 0.17, 0.32, Vec3::new(1., 0.6, 0.15));
                }
                lamp(0.8, -0.18, 0.36, 0.5, Vec3::new(1., 0.25, 0.15));
            }
            Place::Garage => {
                // колесо
                for i in 0..14 {
                    let p = Vec2::from_angle(i as f32 * TAU / 14.) * 0.47;
                    lamp(p.x - 0.5, p.y, 0.17, 0.17, Vec3::new(0.35, 0.75, 1.));
                    if i % 3 == 0 {
                        lamp(p.x * 0.42 - 0.5, p.y * 0.42, 0.1, 0.1, Vec3::new(1., 0.9, 0.6));
                    }
                }
                // и ключ
                lamp(0.55, 0., 0.13, 0.75, Vec3::new(1., 0.9, 0.6));
                for (x, y) in [(0.42, 0.42), (0.68, 0.42), (0.42, -0.42), (0.68, -0.42)] {
                    lamp(x, y, 0.13, 0.2, Vec3::new(1., 0.9, 0.6));
                }
            }
            Place::Pharmacy => {
                let green = Vec3::new(0.25, 1.45, 0.62);
                lamp(0., 0., 1.14, 0.38, green);
                lamp(0., 0., 0.38, 1.14, green);
            }
            Place::Police => {
                for side in [-1., 1.] {
                    let c = if side > 0. { Vec3::new(1.5, 0.19, 0.12) } else { Vec3::new(0.14, 0.64, 1.55) };
                    lamp(side * 0.42, -0.07, 0.68, 0.46, c);
                    lamp(side * 0.42, 0.22, 0.52, 0.15, c);
                    lamp(side * 0.97, 0.18, 0.14, 0.08, c);
                    lamp(side * 0.82, 0.37, 0.09, 0.14, c);
                }
                lamp(0., -0.40, 1.94, 0.11, Vec3::splat(1.));
            }
            _ => {
                // чашка с паром
                let c = Vec3::new(1., 0.62, 0.20);
                lamp(-0.1, -0.2, 0.9, 0.5, c);
                for (x, y, a, b) in [(0.5, -0.05, 0.3, 0.08), (0.62, -0.18, 0.08, 0.3), (0.5, -0.32, 0.3, 0.08), (-0.1, -0.52, 1.2, 0.07)] {
                    lamp(x, y, a, b, c);
                }
                for i in 0..3 {
                    for j in 0..3 {
                        lamp(-0.4 + i as f32 * 0.3 + 0.05 * (j % 2) as f32, 0.17 + j as f32 * 0.13, 0.07, 0.12, Vec3::splat(0.8));
                    }
                }
            }
        }
        if o.place == Place::Fuel {
            // навес над колонками
            b.solid(0., -6.2, 3.3, Vec3::new(9.8, 4.2, 0.3), Vec3::splat(0.42));
            b.solid(0., -6.2, 3.32, Vec3::new(9.9, 4.3, 0.12), trim);
            for u in [-2.6, 0., 2.6] {
                b.bar(u, -6.2, 3.13, Vec3::new(1.2, 0.35, 0.04), Vec3::new(3.6, 3.2, 2.3), mark::LAMP);
            }
            b.solid(0., -6.2, 0.05, Vec3::new(4.2, 1., 0.1), Vec3::splat(0.2));
        }
        // вентиляция на крыше
        b.solid(w * 0.5 - dice(n, 5), deep * 0.7, h + 0.4, Vec3::new(0.7, 0.5, 0.5), Vec3::splat(0.2));
    }

    /// Одна вещь из `neglushi_sites.rs`, у которой есть бока.
    pub(super) fn furniture(&self, s: &mut Shape, o: &Solid, site: &Site, base: Vec3, n: i32) {
        let place = site.place;
        let (size, _) = place.size();
        let [wall, trim, paper, ..] = coat(place);
        let q = o.at - site.org;
        let (u, v) = (q.dot(site.t), q.dot(site.out));
        let (half, tall) = (o.half, o.tall);
        let full = Vec3::new(half.x * 2., half.y * 2., tall);
        if o.what == What::Slot {
            return machine(s, base, o.t, n);
        }
        let mut b = self.brush(s, site);
        match o.what {
            What::Wall | What::Sill => {
                b.solid(u, v, tall * 0.5, full, wall);
                let front = v < 0.2;
                let inner = !front && v < size.y - 0.3 && u.abs() < size.x - 0.3;
                // обои с той стороны, что внутри
                let (du, dv) = if inner { (0., 0.) } else if front { (0., 1.) } else if u.abs() > size.x - 0.3 { (-u.signum(), 0.) } else { (0., -1.) };
                let skin = if inner { Vec3::new(0.02, 0., 0.) } else { Vec3::ZERO };
                b.solid(u + du * 0.012, v + dv * 0.012, tall * 0.5, full + skin - Vec3::Z * 0.01, paper);
                if !inner {
                    // цоколь снаружи
                    b.solid(u - du * 0.03, v - dv * 0.03, 0.12, Vec3::new(full.x, full.y, 0.4), wall * 0.4);
                }
                if o.what == What::Sill {
                    // окно: подоконник, рама с переплётом, перемычка
                    b.solid(u, v, tall + 0.02, Vec3::new(full.x, 0.36, 0.05), trim);
                    b.solid(u, v, (HEAD + size.z) * 0.5, Vec3::new(full.x + 0.02, full.y, size.z - HEAD), wall);
                    b.solid(u, v + 0.012, (HEAD + size.z) * 0.5, Vec3::new(full.x, full.y, size.z - HEAD - 0.02), paper);
                    let (a, z) = (tall, HEAD);
                    for k in [-1., 1.] {
                        b.solid(u + k * (half.x - 0.03), v, (a + z) * 0.5, Vec3::new(0.07, 0.12, z - a), trim);
                    }
                    b.solid(u, v, z - 0.03, Vec3::new(full.x, 0.12, 0.07), trim);
                    b.solid(u, v, (a + z) * 0.5, Vec3::new(0.05, 0.06, z - a), trim);
                }
            }
            What::Shelf => {
                let long = half.x >= half.y;
                let at = |x: f32, y: f32| if long { (u + x, v + y) } else { (u + y, v + x) };
                let (l, d) = (half.max_element(), half.min_element());
                let dim = |x: f32, y: f32, z: f32| if long { Vec3::new(x, y, z) } else { Vec3::new(y, x, z) };
                let wood = if place == Place::House { WOOD * 1.4 } else { Vec3::splat(0.22) };
                for z in [0.1, BOARD - 0.02, 0.92, tall] {
                    b.solid(u, v, z, dim(l * 2., d * 2., 0.035), wood);
                }
                for k in [-1., 1.] {
                    let (x, y) = at(k * l, 0.);
                    b.solid(x, y, tall * 0.5, dim(0.04, d * 2., tall), wood * 0.8);
                }
                // чем полки забиты: добыча лежит посередине, на высоте лап
                let many = (l * 2. / 0.17) as i32;
                for (row, z) in [0.12, 0.94, tall + 0.02].into_iter().enumerate() {
                    for i in 0..many {
                        let r = |k: i32| dice(n * 9 + row as i32, i * 5 + k);
                        if r(0) < 0.3 {
                            continue;
                        }
                        let (x, y) = at((i as f32 + 0.5) / many as f32 * l * 2. - l, (r(1) - 0.5) * d);
                        let h = 0.1 + 0.14 * r(2);
                        let c = [Vec3::new(0.45, 0.08, 0.04), Vec3::new(0.08, 0.20, 0.32), Vec3::new(0.50, 0.36, 0.08), Vec3::new(0.12, 0.28, 0.10), Vec3::new(0.42, 0.40, 0.34)][(r(3) * 5.) as usize % 5];
                        if r(4) < 0.5 {
                            b.rod(Vec3::new(x, y, z), Vec3::new(x, y, z + h), 0.05, c);
                        } else {
                            b.solid(x, y, z + h * 0.5, Vec3::new(0.12, 0.1, h), c);
                        }
                    }
                }
            }
            What::Counter => {
                b.solid(u, v, tall * 0.47, Vec3::new(full.x - 0.08, full.y - 0.08, tall * 0.94), if place == Place::Garage { WOOD } else { trim });
                b.solid(u, v, tall - 0.02, full.with_z(0.05), if place == Place::Garage { WOOD * 1.5 } else { paper });
                match place {
                    Place::Garage => {
                        // тиски
                        b.solid(u + half.x - 0.3, v, tall + 0.1, Vec3::new(0.22, 0.14, 0.18), Vec3::new(0.05, 0.13, 0.20));
                        b.rod(Vec3::new(u + half.x - 0.3, v - 0.25, tall + 0.1), Vec3::new(u + half.x - 0.3, v + 0.1, tall + 0.1), 0.02, Vec3::splat(0.4));
                    }
                    _ => {
                        // касса
                        let (x, y) = if half.x > half.y { (u - half.x + 0.25, v) } else { (u, v) };
                        b.solid(x, y, tall + 0.08, Vec3::new(0.3, 0.3, 0.13), Vec3::splat(0.12));
                        b.bar(x, y, tall + 0.22, Vec3::new(0.24, 0.1, 0.12), Vec3::new(0.2, 0.9, 0.35), mark::LAMP);
                    }
                }
            }
            What::Table => {
                b.solid(u, v, tall - 0.025, full.with_z(0.05), if place == Place::House { WOOD * 1.5 } else { Vec3::new(0.42, 0.05, 0.03) });
                b.rod(Vec3::new(u, v, 0.), Vec3::new(u, v, tall), 0.05, Vec3::splat(0.1));
                b.rod(Vec3::new(u, v, 0.03), Vec3::new(u, v, 0.06), 0.24, Vec3::splat(0.1));
                // тарелка и кружка с краю
                b.rod(Vec3::new(u + 0.24, v + 0.2, tall), Vec3::new(u + 0.24, v + 0.2, tall + 0.015), 0.12, Vec3::splat(0.5));
                b.rod(Vec3::new(u - 0.28, v + 0.22, tall), Vec3::new(u - 0.28, v + 0.22, tall + 0.1), 0.045, Vec3::new(0.06, 0.22, 0.34));
            }
            What::Bed => {
                b.solid(u, v, 0.14, full.with_z(0.14), WOOD);
                b.solid(u, v, 0.26, Vec3::new(full.x - 0.06, full.y - 0.06, 0.14), Vec3::new(0.45, 0.42, 0.34));
                b.solid(u, v - 0.3, 0.29, Vec3::new(full.x - 0.02, full.y - 0.64, 0.12), Vec3::new(0.30, 0.055, 0.05));
                b.solid(u, v + half.y - 0.25, 0.36, Vec3::new(full.x - 0.3, 0.34, 0.12), Vec3::splat(0.55));
                b.solid(u, v + half.y, 0.36, Vec3::new(full.x, 0.06, 0.72), WOOD * 1.3);
            }
            What::Stove => {
                b.solid(u, v, tall * 0.5, full, Vec3::splat(0.46));
                b.solid(u, v, tall, full * Vec3::new(1.1, 1.1, 0.) + Vec3::Z * 0.08, Vec3::splat(0.36));
                b.solid(u, v, tall + (size.z - tall) * 0.5, Vec3::new(0.4, 0.4, size.z - tall), Vec3::splat(0.42));
                // топка тлеет
                b.solid(u, v - half.y - 0.005, 0.42, Vec3::new(0.46, 0.03, 0.4), DARK);
                b.bar(u, v - half.y - 0.02, 0.29, Vec3::new(0.36, 0.02, 0.1), Vec3::new(3.2, 0.8, 0.12), mark::LAMP);
            }
            What::Donor => b.donor(u, v, place),
            What::Pump => {
                b.solid(u, v, tall * 0.5, full, Vec3::new(0.48, 0.06, 0.03));
                b.solid(u, v, tall * 0.9, full * Vec3::new(1.08, 1.12, 0.) + Vec3::Z * 0.3, Vec3::splat(0.5));
                b.bar(u, v, tall * 0.64, Vec3::new(full.x * 0.7, full.y + 0.03, 0.2), Vec3::new(0.55, 0.9, 0.5), mark::LAMP);
                let (hook, low, tip) = (Vec3::new(u + half.x + 0.04, v, 0.85), Vec3::new(u + half.x + 0.22, v, 0.18), Vec3::new(u + half.x + 0.06, v, 0.62));
                b.rod(hook, low, 0.025, DARK);
                b.rod(low, tip, 0.025, DARK);
                b.solid(tip.x, tip.y, tip.z + 0.05, Vec3::new(0.08, 0.06, 0.2), Vec3::splat(0.2));
            }
            _ => {
                b.rod(Vec3::new(u, v, 0.), Vec3::new(u, v, tall), half.x, Vec3::splat(0.42));
                b.rod(Vec3::new(u, v, 0.), Vec3::new(u, v, 0.9), half.x + 0.02, Vec3::new(0.48, 0.30, 0.02));
            }
        }
    }
}

/// Игровой автомат: лицом туда, куда `face`. Барабаны и рычаг живые — их ставит `scene`.
fn machine(s: &mut Shape, base: Vec3, face: Vec2, n: i32) {
    let from = s.len();
    let red = Vec3::new(0.40, 0.025, 0.03);
    let mut bar = |x: f32, y: f32, z: f32, size: Vec3, c: Vec3, m: f32| s.bar(&Transform::from_translation(Vec3::new(x, y, z) * METRE), size * METRE, c, m, 0.);
    bar(0., 0., 0.62, Vec3::new(0.56, 0.62, 1.24), red, mark::GLOSS);
    bar(0., 0., 0.04, Vec3::new(0.6, 0.66, 0.08), DARK, mark::SOLID);
    // окно с барабанами в золотой раме
    bar(0.285, 0., 0.84, Vec3::new(0.03, 0.56, 0.27), GOLD, mark::GLOSS);
    bar(0.295, 0., 0.84, Vec3::new(0.03, 0.5, 0.2), Vec3::new(1.05, 0.98, 0.8), mark::LAMP);
    for y in [-0.083, 0.083] {
        bar(0.313, y, 0.84, Vec3::new(0.01, 0.012, 0.2), DARK, mark::SOLID);
    }
    // пульт со щелью и лоток
    bar(0.32, 0., 0.62, Vec3::new(0.14, 0.56, 0.05), GOLD, mark::GLOSS);
    bar(0.33, -0.18, 0.655, Vec3::new(0.06, 0.02, 0.03), DARK, mark::SOLID);
    for (y, c) in [(0.0, Vec3::new(1.4, 0.05, 0.03)), (0.11, Vec3::new(1.4, 0.6, 0.03)), (0.22, Vec3::new(0.05, 1.0, 0.12))] {
        bar(0.34, y, 0.655, Vec3::new(0.06, 0.07, 0.03), c, mark::LAMP);
    }
    bar(0.29, 0., 0.33, Vec3::new(0.03, 0.44, 0.24), DARK, mark::SOLID);
    bar(0.35, 0., 0.24, Vec3::new(0.14, 0.44, 0.04), GOLD, mark::GLOSS);
    bar(0.42, 0., 0.27, Vec3::new(0.02, 0.44, 0.09), GOLD, mark::GLOSS);
    // шапка: три семёрки и бегущие огоньки по краю
    bar(0.02, 0., 1.26, Vec3::new(0.5, 0.7, 0.34), red * 1.2, mark::GLOSS);
    bar(0.275, 0., 1.26, Vec3::new(0.02, 0.58, 0.24), Vec3::new(0.8, 0.02, 0.015), mark::LAMP);
    bar(0., 0.32, LEVER.z, Vec3::new(0.12, 0.08, 0.12), GOLD, mark::GLOSS);
    for i in 0..18 {
        let p = if i < 6 { Vec2::new(-1. + i as f32 * 0.4, 1.) } else if i < 9 { Vec2::new(1., 1. - (i - 6) as f32 * 0.66) } else if i < 15 { Vec2::new(1. - (i - 9) as f32 * 0.4, -1.) } else { Vec2::new(-1., -1. + (i - 15) as f32 * 0.66) };
        let c = if (i + n) % 2 == 0 { Vec3::new(2.4, 1.3, 0.25) } else { Vec3::new(1.8, 0.10, 0.05) };
        s.orb(Vec3::new(0.285, p.x * 0.325, 1.26 + p.y * 0.145) * METRE, Vec3::splat(0.42), 3, c, mark::LAMP, 0.);
    }
    for j in -1..=1 {
        digit(s, 7, |y, z| Vec3::new(0.29, j as f32 * 0.17 + y * 0.055, 1.26 + z * 0.075) * METRE, Vec3::X);
    }
    s.turn(from, base, face.to_angle());
}
