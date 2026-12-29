//! Вещи «Не глуши»: каждая от своей середины и стоит на z = 0, метры × `U`. Колёса — как на машине: ось вдоль y, середина в нуле.
use super::*;
use zhiguli_tune::{RED, RUBBER, STEEL, Stuff, brick, face, hexa, matte, rod, shiny, turned};

/// Радиус голого диска: на нём ось ниже, чем на шине `RIM`.
pub(crate) const BARE_RIM: f32 = 0.195;
/// Высота оси на спущенной шине.
pub(crate) const FLAT: f32 = 0.24;
/// Колесо лежит на боку — поворот и высота середины.
pub(crate) const THICK: f32 = 0.1;
/// Конец носика канистры, пока стоит, и куда смотрит струя.
pub(crate) const SPOUT: Vec3 = Vec3::new(0.265, 0., 0.5);
/// Горлышко бутылки.
pub(crate) const BOTTLE_NECK: Vec3 = Vec3::new(0., 0., 0.345);
/// Домкрат: высота площадки при 0 и при 1.
pub(crate) const JACK: [f32; 2] = [0.115, 0.36];

fn new() -> Shape {
    Shape::new(CAR_LEAF)
}

/// Канистра на 20 литров: носик вперёд, три ручки сверху.
pub(crate) fn jerrycan() -> Shape {
    let mut s = new();
    let paint = shiny(0.5, 0.045, 0.02);
    let dark = shiny(0.33, 0.03, 0.014);
    let plate = |x: f32, h: [f32; 2], z: f32| [[x, h[0], -z], [x, h[1], -z], [x, h[1], z], [x, h[0], z]];
    // бока завалены, шов по кругу
    hexa(&mut s, plate(-0.165, [0.015, 0.41], 0.062), plate(0.165, [0.015, 0.36], 0.062), paint);
    for k in [1., -1.] {
        let side = |a: f32, b: f32| [a * k, b * k];
        hexa(&mut s, [[-0.14, 0.035, 0.062 * k], [-0.14, 0.375, 0.062 * k], [0.14, 0.335, 0.062 * k], [0.14, 0.035, 0.062 * k]],
            [[-0.12, 0.055, 0.082 * k], [-0.12, 0.35, 0.082 * k], [0.12, 0.315, 0.082 * k], [0.12, 0.055, 0.082 * k]], paint);
        // выштампованный крест
        for (a, b) in [([-0.1, 0.08], [0.1, 0.29]), ([-0.1, 0.32], [0.1, 0.08])] {
            rod(&mut s, [a[0], a[1], 0.081 * k], [b[0], b[1], 0.081 * k], 0.008, dark);
        }
        brick(&mut s, [-0.16, 0.16], [0., 0.018], side(0.03, 0.06), dark);
    }
    brick(&mut s, [-0.169, 0.169], [0.012, 0.03], [-0.066, 0.066], dark);
    for z in [-0.045, 0., 0.045] {
        let (a, b) = ([-0.13, 0.4, z], [0.04, 0.375, z]);
        let (c, d) = ([-0.105, 0.452, z], [0.02, 0.437, z]);
        for (p, q) in [(a, c), (c, d), (d, b)] {
            rod(&mut s, p, q, 0.0085, dark);
        }
    }
    // горловина с зажимом и носик
    rod(&mut s, [0.118, 0.35, 0.], [0.148, 0.415, 0.], 0.03, STEEL);
    let (a, b) = ([0.146, 0.41, 0.], [0.2, 0.47, 0.]);
    rod(&mut s, a, b, 0.017, RUBBER);
    rod(&mut s, b, [SPOUT.x, SPOUT.z, 0.], 0.0125, RUBBER);
    s
}

/// Пластиковая бутыль с водой, пять литров.
pub(crate) fn water() -> Shape {
    let mut s = new();
    let (skin, dark) = (shiny(0.2, 0.42, 0.55), shiny(0.13, 0.31, 0.43));
    let up = |s: &mut Shape, profile: &[[f32; 2]], n: usize, c: Stuff| turned(s, [0.; 3], [0., 1., 0.], profile, n, c, 0.08);
    up(&mut s, &[[0., 0.], [0.07, 0.], [0.084, 0.012], [0.084, 0.06], [0.079, 0.066], [0.079, 0.07], [0.084, 0.076], [0.084, 0.1]], 20, skin);
    up(&mut s, &[[0.084, 0.21], [0.079, 0.216], [0.079, 0.22], [0.084, 0.226], [0.082, 0.25], [0.06, 0.29], [0.026, 0.312], [0.022, 0.32]], 20, skin);
    // этикетка
    up(&mut s, &[[0.084, 0.1], [0.0855, 0.1], [0.0855, 0.21], [0.084, 0.21]], 20, shiny(0.75, 0.77, 0.78));
    up(&mut s, &[[0.0862, 0.135], [0.0862, 0.165]], 20, dark);
    up(&mut s, &[[0.028, 0.318], [0.028, 0.342], [0.024, 0.345], [0., 0.345]], 14, shiny(0.03, 0.14, 0.62));
    // ручка петлёй на горлышке
    for (p, q) in [([0., 0.316, 0.02], [0., 0.325, 0.09]), ([0., 0.325, 0.09], [0., 0.285, 0.1]), ([0., 0.285, 0.1], [0., 0.262, 0.07])] {
        rod(&mut s, p, q, 0.008, shiny(0.03, 0.14, 0.62));
    }
    s
}

/// Колесо фургона: оно же запаска.
pub(crate) fn spare() -> Shape {
    zhiguli_tune::wheel(&van::kit())
}

/// Голый штампованный диск: он и на машине после пятисот метров на спущенной, и внутри `flat`.
pub(crate) fn rim() -> Shape {
    let mut s = new();
    let (steel, dark) = (shiny(0.36, 0.36, 0.33), shiny(0.23, 0.23, 0.215));
    let axis = |s: &mut Shape, profile: &[[f32; 2]], n: usize, c: Stuff, ink: f32| turned(s, [0.; 3], [0., 0., 1.], profile, n, c, ink);
    // обод: закраины и ручей
    axis(&mut s, &[[0.172, -0.078], [BARE_RIM, -0.086], [BARE_RIM, -0.078], [0.178, -0.066], [0.162, -0.03], [0.162, 0.03], [0.178, 0.066], [BARE_RIM, 0.078], [BARE_RIM, 0.086], [0.172, 0.078]], 28, steel, 0.12);
    axis(&mut s, &[[0.172, 0.078], [0.156, 0.03], [0.156, -0.03], [0.172, -0.078]], 28, dark, 0.);
    for k in [1., -1.] {
        // чашка, окна и гайки — с обеих сторон, как у колеса
        turned(&mut s, [0.; 3], [0., 0., k], &[[0.158, 0.02], [0.13, 0.045], [0.075, 0.05], [0.066, 0.036], [0.032, 0.036], [0.03, 0.062], [0., 0.064]], 28, steel, 0.);
        for i in 0..8 {
            let a = i as f32 / 8. * 2. * PI;
            let v = |r: f32, da: f32, y: f32| [r * (a + da).cos(), r * (a + da).sin(), y * k];
            face(&mut s, [v(0.127, 0.09, 0.0485), v(0.127, -0.09, 0.0485), v(0.09, -0.11, 0.0505), v(0.09, 0.11, 0.0505)], Vec3::Y * k, matte(0.008, 0.009, 0.01));
        }
    }
    s
}

/// Сколько гаек на колесе и по какому кругу.
pub(crate) const NUTS: usize = 5;
const CIRCLE: f32 = 0.078;
/// Сколько положений у каждой гайки.
pub(crate) const TURNS: usize = 5;

/// Где гайка `i`: крутят через одну, как положено. Ось колеса — y.
pub(crate) fn nut_at(i: usize) -> Vec3 {
    let a = ((i * 2 % NUTS) as f32 + 0.25) / NUTS as f32 * 2. * PI;
    Vec3::new(a.cos() * CIRCLE, 0., a.sin() * CIRCLE)
}

/// Пять шпилек с гайками, наружу — y: `tight` из `NUTS * TURNS`. Затянутая сидит вплотную и блестит, отпущенная — рыжая
/// и торчит на резьбе, снятой нет вовсе: сколько осталось, видно с пары шагов.
pub(crate) fn nuts(tight: usize) -> Shape {
    let mut s = new();
    for i in 0..NUTS {
        let c = nut_at(i);
        let at = |y: f32| [c.x, c.z, y];
        rod(&mut s, at(0.03), at(0.15), 0.0085, shiny(0.5, 0.42, 0.2));
        let on = tight.saturating_sub(i * TURNS).min(TURNS);
        if on > 0 {
            let done = on == TURNS;
            let y = 0.082 + 0.045 * (1. - on as f32 / TURNS as f32);
            let paint = if done { shiny(0.62, 0.63, 0.64) } else { shiny(0.95, 0.2, 0.02) };
            turned(&mut s, at(y), at(1.), &[[0.033, 0.], [0.033, 0.006], [0.025, 0.008], [0.025, 0.028], [0.019, 0.034], [0., 0.034]], 6, paint, 0.09);
        }
    }
    s
}

/// Спущенная шина без диска: внизу смята, борта выпучило. Она не крутится, крутится `rim` внутри; ось — на высоте `FLAT`.
pub(crate) fn flat() -> Shape {
    let mut s = new();
    let tyre = [[0.176, -0.07], [0.2, -0.098], [0.262, -0.104], [0.3, -0.088], [RIM, -0.066], [RIM, 0.066], [0.3, 0.088], [0.262, 0.104], [0.2, 0.098], [0.176, 0.07], [0.176, -0.07]];
    turned(&mut s, [0.; 3], [0., 0., 1.], &tyre, 36, matte(0.024, 0.025, 0.027), 0.15);
    s.warp(0, |p| {
        let p = p / U;
        // под осью: лишнее по высоте уходит в стороны
        let r = Vec2::new(p.x, p.z).length();
        let down = (-p.z / r.max(0.01) - 0.55).max(0.) / 0.45;
        let soft = ((r - 0.176) / (RIM - 0.176)).clamp(0., 1.);
        let z = if p.z < 0. { p.z * (1. - (1. - FLAT / RIM) * down.min(1.).powf(0.7) * soft.powf(0.8)) } else { p.z };
        let bulge = 1. + 0.42 * down * (soft * (1.2 - soft) * 2.6).min(1.);
        Vec3::new(p.x * (1. + 0.05 * down * soft), p.y * bulge, z.max(-FLAT)) * U
    });
    s
}

/// Домкрат-ромб: 0 — сложен, 1 — поднят. Крутят за рукоятку спереди.
pub(crate) fn jack(lift: f32) -> Shape {
    let mut s = new();
    let (paint, dark) = (shiny(0.42, 0.05, 0.02), matte(0.03, 0.032, 0.035));
    let top = f32::lerp(JACK[0], JACK[1], lift.clamp(0., 1.)) - 0.02;
    brick(&mut s, [-0.075, 0.075], [0., 0.012], [-0.045, 0.045], dark);
    // плечи: длина постоянна, чем выше площадка, тем ýже ромб
    let (low, long) = (0.022, 0.185);
    let mid = (low + top) * 0.5;
    let out = (long * long - (mid - low) * (mid - low)).sqrt();
    for k in [1., -1.] {
        for (h, x0) in [(low, 0.022), (top, 0.022)] {
            for z in [-0.026, 0.026] {
                let (a, b) = (Vec2::new(x0 * k, h), Vec2::new(out * k, mid));
                let n = (b - a).normalize().perp() * 0.012;
                let q = |p: Vec2, z: f32| [[p.x + n.x, p.y + n.y, z - 0.004], [p.x + n.x, p.y + n.y, z + 0.004], [p.x - n.x, p.y - n.y, z + 0.004], [p.x - n.x, p.y - n.y, z - 0.004]];
                hexa(&mut s, q(a, z), q(b, z), paint);
            }
        }
        rod(&mut s, [out * k, mid, -0.036], [out * k, mid, 0.036], 0.014, STEEL);
    }
    for (h, z) in [(low, 0.034), (top, 0.034)] {
        for x in [-0.022, 0.022] {
            rod(&mut s, [x, h, -z], [x, h, z], 0.008, STEEL);
        }
    }
    brick(&mut s, [-0.034, 0.034], [top - 0.004, top + 0.02], [-0.032, 0.032], dark);
    // винт и рукоятка
    rod(&mut s, [-out - 0.02, mid, 0.], [out + 0.05, mid, 0.], 0.008, STEEL);
    let x = out + 0.05;
    rod(&mut s, [x, mid, 0.], [x + 0.012, mid + 0.05, 0.], 0.007, STEEL);
    rod(&mut s, [x + 0.012, mid + 0.05, 0.], [x + 0.085, mid + 0.05, 0.], 0.009, RED);
    s
}

/// Коробка патронов: крышка откинута, сверху видно ряды.
pub(crate) fn cartridges() -> Shape {
    let mut s = new();
    let (card, inner) = (matte(0.24, 0.27, 0.13), matte(0.05, 0.045, 0.03));
    let (x, z, h) = (0.1, 0.065, 0.075);
    for k in [1., -1.] {
        brick(&mut s, if k > 0. { [x - 0.006, x] } else { [-x, -x + 0.006] }, [0., h], [-z, z], card);
        brick(&mut s, [-x, x], [0., h], if k > 0. { [z - 0.006, z] } else { [-z, -z + 0.006] }, card);
    }
    brick(&mut s, [-x, x], [0., 0.048], [-z + 0.004, z - 0.004], inner);
    hexa(&mut s, [[-x, h, -z], [x, h, -z], [x, h, -z - 0.005], [-x, h, -z - 0.005]], [[-x, h + 0.07, -z - 0.09], [x, h + 0.07, -z - 0.09], [x, h + 0.065, -z - 0.095], [-x, h + 0.065, -z - 0.095]], card);
    for (i, j) in (0..6).flat_map(|i| (0..4).map(move |j| (i, j))) {
        let p = [-0.077 + i as f32 * 0.0308, 0.046, -0.044 + j as f32 * 0.0293];
        turned(&mut s, p, [p[0], 1., p[2]], &[[0.0115, 0.], [0.0115, 0.018], [0.0085, 0.028], [0., 0.036]], 8, shiny(0.72, 0.42, 0.11), 0.);
    }
    // красная полоса сбоку: видно, что патроны, а не гвозди
    brick(&mut s, [-x - 0.0015, x + 0.0015], [0.026, 0.044], [-z - 0.0015, z + 0.0015], RED);
    s
}

/// Аптечка: белый чемоданчик с ручкой и зелёным крестом с обеих сторон.
pub(crate) fn medkit() -> Shape {
    let mut s = new();
    let (case, trim, cross) = (shiny(0.78, 0.77, 0.72), shiny(0.05, 0.2, 0.1), matte(0.01, 0.34, 0.1));
    let (x, z, h) = (0.15, 0.055, 0.21);
    brick(&mut s, [-x, x], [0., h], [-z, z], case);
    // разъём половинок, уголки и защёлки
    brick(&mut s, [-x - 0.003, x + 0.003], [0.004, h + 0.003], [-0.005, 0.005], trim);
    for k in [-0.1, 0.1] {
        brick(&mut s, [k - 0.014, k + 0.014], [h - 0.004, h + 0.008], [-0.018, 0.018], STEEL);
    }
    for (p, q) in [([-0.05, h, 0.], [-0.045, h + 0.045, 0.]), ([-0.045, h + 0.045, 0.], [0.045, h + 0.045, 0.]), ([0.045, h + 0.045, 0.], [0.05, h, 0.])] {
        rod(&mut s, p, q, 0.009, trim);
    }
    for k in [1., -1.] {
        let side = if k > 0. { [z, z + 0.003] } else { [-z - 0.003, -z] };
        brick(&mut s, [-0.066, 0.066], [0.083, 0.127], side, cross);
        brick(&mut s, [-0.022, 0.022], [0.039, 0.083], side, cross);
        brick(&mut s, [-0.022, 0.022], [0.127, 0.171], side, cross);
    }
    s
}

/// Пособие: жёлтая книжка с красным ромбом, стоит корешком вниз, обложкой вбок.
pub(crate) fn manual() -> Shape {
    let mut s = new();
    let cover = matte(0.62, 0.42, 0.05);
    brick(&mut s, [-0.105, 0.105], [0.003, 0.297], [-0.009, 0.009], matte(0.6, 0.57, 0.48));
    for z in [[-0.013, -0.009], [0.009, 0.013]] {
        brick(&mut s, [-0.11, 0.11], [0., 0.3], z, cover);
    }
    brick(&mut s, [-0.11, 0.11], [-0.003, 0.], [-0.013, 0.013], cover);
    for k in [1., -1.] {
        let z = 0.0145 * k;
        face(&mut s, [[0., 0.265, z], [0.055, 0.205, z], [0., 0.145, z], [-0.055, 0.205, z]], Vec3::Y * k, RED);
        brick(&mut s, [-0.065, 0.065], [0.05, 0.066], if k > 0. { [0.013, 0.0145] } else { [-0.0145, -0.013] }, matte(0.03, 0.03, 0.03));
    }
    s
}

/// Баллонный ключ-крест, лежит плашмя.
pub(crate) fn wrench() -> Shape {
    let mut s = new();
    let r = 0.018;
    for a in [0., PI / 2.] {
        let (sin, cos) = a.sin_cos();
        let v = |d: f32| [d * cos, r, d * sin];
        rod(&mut s, v(-0.2), v(0.2), 0.0095, STEEL);
        for k in [1., -1.] {
            turned(&mut s, v(0.165 * k), v(k), &[[0.0095, 0.], [r, 0.012], [r, 0.045], [0.011, 0.045], [0.011, 0.02], [0., 0.02]], 10, STEEL, 0.05);
        }
    }
    s
}

/// Для стенда `CHUSHPANY_VAN`: все вещи в ряд у левого борта.
pub(super) fn show(lift: f32) -> Vec<(Shape, Vec3)> {
    let lying = |mut s: Shape| {
        s.place(0, &Transform::from_rotation(Quat::from_rotation_x(PI / 2.)));
        s
    };
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, 1.9 + y, z);
    vec![
        (jerrycan(), at(1.5, 0., 0.)),
        (water(), at(1.05, 0., 0.)),
        (spare(), at(0.55, 0.1, RIM)),
        (lying(spare()), at(0.55, 0.8, THICK)),
        (rim(), at(0., 0.1, BARE_RIM)),
        (flat(), at(-0.55, 0.1, FLAT)),
        (rim(), at(-0.55, 0.1, FLAT)),
        (jack(lift), at(-1.1, 0.1, 0.)),
        (cartridges(), at(-1.55, 0.1, 0.)),
        (medkit(), at(-1.95, 0.1, 0.)),
        (wrench(), at(-0.1, 0.7, 0.)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn van_props_stand_on_the_ground() {
        let low = |s: &Shape| s.faces().flatten().map(|p| p.z / U).fold(f32::MAX, f32::min);
        let high = |s: &Shape| s.faces().flatten().map(|p| p.z / U).fold(f32::MIN, f32::max);
        for (name, s) in [("канистра", jerrycan()), ("вода", water()), ("домкрат", jack(0.)), ("поднят", jack(1.)), ("патроны", cartridges()), ("аптечка", medkit()), ("ключ", wrench())] {
            println!("{name}: {} вершин", s.len());
            assert!(low(&s).abs() < 0.02 && s.len() < 6000, "{name}: низ {}", low(&s));
        }
        for (name, s, r) in [("колесо", spare(), RIM), ("диск", rim(), BARE_RIM), ("спущенная", flat(), FLAT)] {
            println!("{name}: {} вершин", s.len());
            assert!((low(&s) + r).abs() < 0.03, "{name}: низ {}", low(&s));
        }
        for (k, h) in JACK.into_iter().enumerate() {
            assert!((high(&jack(k as f32)) - h).abs() < 0.03 || k == 0, "{}", high(&jack(k as f32)));
        }
    }
}
