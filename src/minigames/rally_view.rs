//! Лесное кольцо. Серые вставки — асфальт, самые тёмные места на грунте — глубокая грязь.
use super::*;
use rally::{Surface, surface};

pub(super) fn road(s: &mut Shape, t: &Track) {
    let steps = t.p.len() * 4;
    const ACROSS: usize = 32;
    let stripe = |i: usize| {
        let d = t.lap * i as f32 / steps as f32;
        let (p, way) = t.pose(d, 0.);
        let u = ((d / t.lap * 24. + 1.).rem_euclid(2.) - 1.).abs();
        let bend = 0.32 * (d * 0.20).sin() + 0.14 * (d * 0.51).cos();
        let edges = [1., -1.].map(|side| rally::edge(t, d, side));
        std::array::from_fn::<_, { ACROSS + 1 }, _>(|k| {
            let v = k as f32 / ACROSS as f32;
            // Изгибаем только обочину, колеи при этом остаются на месте.
            let edge = edges[(v > 0.5) as usize];
            let nominal = ROAD * (1. - v * 2.);
            let shoulder = ((nominal.abs() - ROAD + 2.2) / 2.2).clamp(0., 1.);
            let lane = nominal.signum() * (nominal.abs() + (edge - ROAD) * shoulder).min(edge);
            let at = ((p + way.perp() * lane) * U).extend(0.25);
            let mut uv = Vec2::new(u, 0.02 + v * 0.76);
            let shade = match surface(t, d, lane) {
                Surface::Asphalt => Vec3::splat(1.24),
                Surface::Mud(depth) => {
                    // На грунте берём с листа только зерно и камешки, без трещин асфальта.
                    uv = Vec2::new(0.16 + u * 0.48, 0.03 + v * 0.31);
                    let rut = (((lane - bend).abs() - 2.3).abs() - 0.7).abs();
                    let press = (1. - 2.7 * rut).max(0.);
                    let grain = 0.82 + 0.36 * chance(i * (ACROSS + 1) + k, 5.);
                    // На краях влажная глина перемешана с подсохшей землёй и травой.
                    let turf = (shoulder * (0.52 + 0.72 * chance(i + k * 317, 1.7))).clamp(0., 1.);
                    Vec3::new(4.3, 1.34, 0.38).lerp(Vec3::new(1.28, 1.26, 0.51), turf)
                        * grain * (1. - 0.74 * depth) * (1. - 0.42 * press)
                }
                Surface::Verge => Vec3::ONE,
            };
            (at, uv, shade)
        })
    };
    let mut prev = stripe(0);
    for i in 1..=steps {
        let next = stripe(i);
        for k in 0..ACROSS {
            let q = [prev[k], next[k], next[k + 1], prev[k + 1]];
            s.lit(q.map(|a| a.0), q.map(|a| a.1), Vec3::Z, q.map(|a| a.2), 1.);
        }
        prev = next;
    }
    // Язычки грязи и брызги за кромкой разбивают силуэт даже вблизи.
    for i in 0..steps * 2 {
        let side = if i % 2 == 0 { 1. } else { -1. };
        let d = (i / 2) as f32 * t.lap / steps as f32;
        if !matches!(surface(t, d, 0.), Surface::Mud(_)) {
            continue;
        }
        let edge = rally::edge(t, d, side);
        let (p, way) = t.pose(d, side * edge);
        let out = way.perp() * side;
        let spot = |x: f32, y: f32| ((p + way * x + out * y) * U).extend(0.26);
        // Мелкие пятна берут ту же текстуру, что и дорога, и светлеют к траве.
        let spread = 0.06 + 0.48 * chance(i, 4.);
        let brown = Vec3::new(3.5, 1.38, 0.56) * (0.54 + 0.49 * chance(i, 17.));
        let soil = brown.lerp(Vec3::new(1.24, 1.22, 0.42), 0.65);
        let uv = [Vec2::new(0.24, 0.11), Vec2::new(0.24, 0.18), Vec2::new(0.31, 0.18), Vec2::new(0.31, 0.11)];
        let len = 0.08 + 0.32 * chance(i, 8.);
        let tongue = [spot(-len, -0.12), spot(-len * 0.3, spread), spot(len * 0.5, spread * 0.78), spot(len, -0.14)];
        s.lit(tongue, uv, Vec3::Z, [brown, soil, soil, brown], 1.);
        for j in 0..3 {
            let seed = i * 3 + j;
            let x = chance(seed, 12.) * 0.54 - 0.27;
            let y = spread + chance(seed, 11.) * 0.63;
            let r = 0.025 + 0.08 * chance(seed, 2.);
            let drop = [spot(x - r, y), spot(x, y + r), spot(x + 1.6 * r, y), spot(x, y - r * 0.68)];
            s.lit(drop, uv, Vec3::Z, [brown, soil, brown, brown], 1.);
        }
    }
}

pub(super) fn woods(t: &Track, yard: &mut [Shape], shadows: &mut Vec<(Vec2, Vec2, f32)>) {
    for i in 0..t.p.len() {
        let [a, b] = [i, i + 1].map(|k| k as f32 * t.ds);
        let s = &mut yard[cell(t.spot(a, 0.).0)];
        let on = |d, l, z| t.spot(d, l).0.extend(z);
        let paint = |l: f32, w: f32| [on(a, l + w, 0.34), on(b, l + w, 0.34), on(b, l - w, 0.34), on(a, l - w, 0.34)];
        let paved = surface(t, a, 0.) == Surface::Asphalt && surface(t, b, 0.) == Surface::Asphalt;
        if paved && i % 3 == 0 {
            s.plain(paint(0., 0.08), CREAM);
        }
        for side in [-1., 1.] {
            if paved {
                s.plain(paint(side * (ROAD - 0.24), 0.064), CREAM);
            }
            // Отбойник в точности по границе столкновений.
            let at = |d, z| on(d, WALL * side, z);
            s.plain([at(a, 9.), at(b, 9.), at(b, 4.), at(a, 4.)], if i % 3 == 0 { RED } else { CREAM });
            s.plain([at(a, 4.), at(b, 4.), at(b, 2.8), at(a, 2.8)], DARK);
            if i % 2 == 0 {
                s.block(on(a, (WALL + 0.12) * side, 0.), Vec3::new(2., 2., 11.), 0., [leaf::CHIMNEY; 4], None, 0.86);
            }
            if i % 3 == 0 && side * t.curve(a) < -0.024 {
                chevron(s, t, a, side);
            }
        }
    }
    // На дне промоин блестит вода. Кромка лежит внутри самого вязкого участка.
    for (i, (at, side, length, width)) in rally::BOGS.into_iter().enumerate() {
        let (d, s) = (at * t.lap, &mut yard[cell(t.spot(at * t.lap, side).0)]);
        let rim = |j: usize| {
            let a = PI * j as f32 / 16.;
            let r = 0.48 + chance(i * 32 + j % 32, 11.) * 0.16;
            let along = d + a.cos() * length * r;
            let lane = side + a.sin() * width * r;
            t.spot(along, lane).0.extend(0.31)
        };
        let mid = t.spot(d, side).0.extend(0.31);
        for j in 0..32 {
            let (a, b) = (rim(j), rim(j + 1));
            let color = Vec3::new(0.073, 0.041, 0.023);
            s.skin([mid, a, b, mid], [Vec2::ZERO; 4], Vec3::Z, color, mark::GLOSS);
            if j % 4 < 2 {
                let edge = |v: Vec3| v.lerp(mid, 0.06).with_z(0.33);
                s.plain([a.with_z(0.33), b.with_z(0.33), edge(b), edge(a)], Vec3::new(0.63, 0.52, 0.39));
            }
        }
    }
    for i in 0..440 {
        let pos = Vec2::new(chance(i, 6.) * 236. - 118., chance(i, 3.) * 154. - 77.);
        if off_road(t, pos) < WALL + 4. {
            continue;
        }
        let at = pos * U;
        let h = 84. + chance(i, 19.) * 120.;
        let s = &mut yard[cell(at)];
        if i % 6 == 0 {
            tree(s, at, h * 0.72, i as f32, 4);
        } else {
            pine(s, at, h, i);
        }
        shadows.push((at, Vec2::splat(h * 0.62), 0.55));
    }
}

/// Знак на внешней стороне поворота смотрит навстречу гонщикам.
fn chevron(s: &mut Shape, t: &Track, d: f32, side: f32) {
    let (p, way) = t.pose(d, side * (WALL + 0.8));
    let right = way.rotate(Vec2::new(0.48 * side, -0.88));
    let at = |x: f32, z, offset: f32| (p * U + right * x - right.perp() * offset).extend(z);
    s.block(at(0., 0., 0.), Vec3::new(2., 2., 23.), 0., [leaf::CHIMNEY; 4], None, 1.);
    let panel = |x: f32, z: f32, h| [at(-x, z, h), at(x, z, h), at(x, 33. - z, h), at(-x, 33. - z, h)];
    s.plain(panel(12., 23., 1.1), DARK);
    s.plain(panel(11.4, 22.4, 1.2), CREAM);
    for x in [-6., 1.] {
        for end in [11., 22.] {
            let v = |x, z| at(x * side, z, 1.35);
            s.plain([v(x, end), v(x + 4., end), v(x + 8., 16.5), v(x + 4., 16.5)], RED);
        }
    }
}

fn pine(s: &mut Shape, at: Vec2, height: f32, i: usize) {
    s.block(at.extend(0.), Vec3::new(4., 4., height * 0.48), 0., [leaf::CHIMNEY; 4], None, 0.5);
    for k in 0..3 {
        let z = height * (0.17 + k as f32 * 0.20);
        let r = height * (0.22 - k as f32 * 0.035);
        let tip = at.extend(z + height * 0.45);
        let edge = |j: usize| {
            let a = j as f32 * PI * 0.25 + i as f32 + k as f32 * 0.35;
            (at + Vec2::from_angle(a) * r).extend(z - (j % 2) as f32 * 6.)
        };
        for j in 0..8 {
            let color = Vec3::new(0.15, 0.37, 0.29) * (0.67 + 0.15 * k as f32 + 0.26 * chance(i + j, 8.));
            s.plain([edge(j), edge(j + 1), tip, tip], color);
        }
    }
}
