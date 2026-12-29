//! Оснащение в локальных координатах кабины. Переносится вместе с рулём и местами.
use super::{Body, HANDLE, PULL, U, at, brick, pad};
use crate::{
    space::{Shape, mark::PLAIN},
    zhiguli_tune::{RUBBER, STEEL, rod, shiny, turned},
};
use bevy::prelude::*;

pub(super) fn door(s: &mut Shape, k: f32, model: Body, vinyl: Vec3, soot: Vec3, separate: bool) {
    let side = |a: f32, b: f32| [a * k, b * k];
    for ([x, h, z], c) in [(HANDLE, Vec3::splat(0.62)), (PULL, soot)] {
        if z == HANDLE[2] && !separate && model == Body::Zhiguli {
            continue;
        }
        brick(s, [x - 0.083, x + 0.083], [h - 0.017, h + 0.017], side(z - 0.02, z + 0.02), c, PLAIN);
        for end in [x - 0.07, x + 0.07] {
            brick(s, [end - 0.012, end + 0.012], [h - 0.017, h + 0.017], side(z.min(0.754), z.max(0.754)), c, PLAIN);
        }
    }
    // Подлокотник, защёлка, ручка стеклоподъёмника и флажок замка.
    brick(s, [-0.17, 0.265], [0.632, 0.677], side(0.648, 0.718), vinyl * 1.5, PLAIN);
    brick(s, [-0.195, -0.068], [0.816, 0.865], side(0.699, 0.72), soot, PLAIN);
    brick(s, [-0.174, -0.089], [0.838, 0.852], side(0.683, 0.70), Vec3::splat(0.5), PLAIN);
    rod(s, [0.36, 0.694, k * 0.708], [0.44, 0.635, k * 0.683], 0.013, STEEL);
    rod(s, [0.44, 0.635, k * 0.687], [0.44, 0.635, k * 0.647], 0.021, RUBBER);
    rod(s, [-0.248, 0.951, k * 0.734], [-0.248, 0.996, k * 0.734], 0.009, RUBBER);
}

pub(super) fn dashboard(s: &mut Shape, model: Body, wood: Vec3, soot: Vec3, cargo: bool) {
    brick(s, [0.29, 0.5], [0.83, 0.88], [0.335, 0.385], soot * 1.5, PLAIN);
    if model == Body::Bukhanka {
        // Плоская крашеная панель, раздельные ободки приборов, вытяжные ручки и поручень.
        brick(s, [0.45, 0.56], [0.752, 1.003], [-0.705, 0.705], wood, PLAIN);
        for (i, (_, r)) in super::DIALS.into_iter().enumerate() {
            let [x, h, z] = model.dial(i);
            turned(s, [0.455, h, z], [x, h, z], &[[r + 0.01, 0.], [r + 0.01, 0.014], [r, 0.018], [0., 0.018]], 24, STEEL, 0.04);
        }
        for z in [-0.34, -0.272, -0.204, -0.136, -0.068] {
            let c = if z == -0.34 { shiny(0.72, 0.03, 0.01) } else { RUBBER };
            turned(s, [0.455, 0.803, z], [0., 0.803, z], &[[0.012, 0.], [0.012, 0.021], [0.022, 0.026], [0.022, 0.037], [0., 0.037]], 10, c, 0.04);
        }
        for z in [-0.651, -0.443] {
            rod(s, [0.45, 0.9, z], [0.373, 0.9, z], 0.016, STEEL);
        }
        rod(s, [0.373, 0.9, -0.668], [0.373, 0.9, -0.426], 0.018, RUBBER);
        return;
    }
    // Щиток с козырьком, клавиши и контрольные лампы.
    let width = if model == Body::Gazelle { [0.159, 0.561] } else { [0.2, 0.52] };
    brick(s, [0.46, 0.62], [0.86, 1.005], width, soot * 1.4, PLAIN);
    brick(s, [0.425, 0.62], [1.0, 1.016], width, soot * 2., PLAIN);
    brick(s, [0.456, 0.55], [0.935, 0.985], [-0.19, -0.06], soot, PLAIN);
    for (i, c) in [Vec3::new(0.8, 0.12, 0.04), Vec3::new(0.16, 0.74, 0.29), Vec3::new(0.96, 0.58, 0.09)].into_iter().enumerate() {
        let z = -0.17 + i as f32 * 0.035;
        brick(s, [0.449, 0.466], [0.951, 0.969], [z, z + 0.019], c, PLAIN);
    }
    if !cargo {
        brick(s, [0.468, 0.48], [0.79, 0.855], [-0.662, -0.36], wood * 0.7, PLAIN);
        brick(s, [0.458, 0.47], [0.835, 0.845], [-0.55, -0.47], Vec3::splat(0.5), PLAIN);
    }
    for z in [-0.293, -0.416] {
        if model == Body::Niva {
            turned(s, [0.47, 0.9, z], [0., 0.9, z], &[[0.051, 0.], [0.051, 0.027], [0.043, 0.027], [0.039, 0.02], [0., 0.02]], 16, RUBBER, 0.04);
        } else {
            brick(s, [0.452, 0.48], [0.875, 0.925], [z - 0.05, z + 0.05], soot, PLAIN);
        }
        for h in [0.883, 0.899, 0.915] {
            brick(s, [0.444, 0.46], [h, h + 0.005], [z - 0.039, z + 0.039], Vec3::splat(0.16), PLAIN);
        }
    }
    if model == Body::Gazelle {
        // Блок управления печкой и табло маршрутки.
        brick(s, [0.428, 0.55], [0.679, 0.86], [-0.337, -0.037], soot * 2., PLAIN);
        for z in [-0.283, -0.187, -0.091] {
            turned(s, [0.43, 0.785, z], [0., 0.785, z], &[[0.037, 0.], [0.037, 0.021], [0.032, 0.025], [0., 0.025]], 14, RUBBER, 0.03);
            brick(s, [0.401, 0.407], [0.79, 0.811], [z - 0.004, z + 0.004], Vec3::splat(0.67), PLAIN);
        }
        brick(s, [0.438, 0.505], [0.909, 0.994], [-0.682, -0.491], soot, PLAIN);
        brick(s, [0.436, 0.44], [0.924, 0.98], [-0.661, -0.511], Vec3::new(0.025, 0.12, 0.073), PLAIN);
        // Две семисегментные цифры.
        let lit = Vec3::new(0.28, 1.28, 0.59);
        let mut segment = |h: f32, z: f32, dh: f32, dz: f32| {
            let v = |h, z| super::at([0.431, h, z]);
            s.plain([v(h + dh, z + dz), v(h + dh, z - dz), v(h - dh, z - dz), v(h - dh, z + dz)], lit);
        };
        for (z, k) in [(-0.559, 1.), (-0.613, -1.)] {
            for h in [0.931, 0.95, 0.969] {
                segment(h + 0.002, z, 0.0025, 0.015);
            }
            for side in [1., -1.] {
                let (h, d) = (0.95 + 0.009 * side, z + k * side * 0.013);
                segment(h + 0.002, d, 0.009, 0.003);
            }
        }
        return;
    }
    if model == Body::Niva {
        brick(s, [0.442, 0.545], [0.697, 0.845], [-0.337, -0.009], soot * 1.5, PLAIN);
        for i in 0..6 {
            let z = i as f32 * 0.052 - 0.303;
            let c = if i == 1 { Vec3::new(0.71, 0.04, 0.018) } else { Vec3::splat(0.106) };
            brick(s, [0.418, 0.445], [0.755, 0.825], [z - 0.02, z + 0.02], c, PLAIN);
            brick(s, [0.413, 0.421], [0.806, 0.812], [z - 0.01, z + 0.01], Vec3::splat(0.76), PLAIN);
        }
        return;
    }
    // Приёмник «Жигулей» с аналоговой шкалой и кнопками станций.
    brick(s, [0.466, 0.478], [0.778, 0.787], [-0.69, 0.69], Vec3::new(0.51, 0.33, 0.145), PLAIN);
    brick(s, [0.462, 0.5], [0.79, 0.85], [-0.292, -0.092], soot * 1.4, PLAIN);
    brick(s, [0.459, 0.47], [0.815, 0.838], [-0.262, -0.122], Vec3::new(1.9, 0.8, 0.16), PLAIN);
    for i in 0..11 {
        let z = 0.013 * i as f32 - 0.258;
        let h = if i % 2 == 0 { 0.83 } else { 0.824 };
        let v = |h, z| super::at([0.456, h, z]);
        s.plain([v(h, z), v(h, z + 0.003), v(0.816, z + 0.003), v(0.816, z)], soot);
    }
    for k in [-1., 1.] {
        let z = -0.192 + k * 0.085;
        turned(s, [0.462, 0.82, z], [0., 0.82, z], &[[0.018, 0.], [0.018, 0.019], [0.013, 0.022], [0., 0.022]], 10, STEEL, 0.04);
    }
    for i in 0..5 {
        let z = i as f32 * 0.028 - 0.258;
        brick(s, [0.45, 0.464], [0.794, 0.808], [z, z + 0.02], Vec3::splat(0.25), PLAIN);
    }
}

fn tunnel(model: Body) -> f32 {
    if model == Body::Bukhanka { 0.66 } else { 0.438 }
}

/// Рычаг ручника: ось сзади, в нуле. Место в кабине и подъём — `brake_at`.
pub fn brake() -> Shape {
    let mut s = Shape::new(super::CAR_LEAF);
    rod(&mut s, [0., 0.012, 0.], [0.13, 0.058, 0.], 0.011, STEEL);
    rod(&mut s, [0.1, 0.048, 0.], [0.225, 0.092, 0.], 0.019, RUBBER);
    rod(&mut s, [0.225, 0.092, 0.], [0.243, 0.098, 0.], 0.01, crate::zhiguli_tune::RED);
    s
}
/// За что его берут, в осях рычага.
const GRIP: [f32; 3] = [0.17, 0.095, 0.];

/// Где рычаг в кабине: `up` — 0 опущен, 1 — затянут.
pub fn brake_at(model: Body, up: f32) -> Transform {
    Transform::from_translation(at([0.02, tunnel(model), 0.093])).with_rotation(Quat::from_rotation_y(-0.8 * up))
}

/// Куда ложится лапа, метры, в осях машины.
pub fn brake_grip(model: Body, up: f32) -> Vec3 {
    model.cab() + brake_at(model, up).transform_point(at(GRIP)) / U
}

pub(super) fn details(s: &mut Shape, model: Body, ceiling: f32, cloth: Vec3, soot: Vec3, cargo: bool) {
    // Подрулевые переключатели.
    for k in [-1., 1.] {
        rod(s, [0.35, 0.864, 0.36], [0.323, 0.89, 0.36 + k * 0.147], 0.009, RUBBER);
        rod(s, [0.323, 0.89, 0.36 + k * 0.147], [0.32, 0.9, 0.36 + k * 0.19], 0.014, RUBBER);
    }
    // Резиновые накладки педалей и центральный тоннель с ручником.
    for z in [0.23, 0.365, 0.49] {
        rod(s, [0.64, 0.65, z], [0.506, 0.403, z], 0.01, STEEL);
        brick(s, [0.485, 0.515], [0.37, 0.44], [z - 0.036, z + 0.036], soot * 2., PLAIN);
    }
    let tunnel = tunnel(model);
    brick(s, [-0.36, 0.585], [0.3, tunnel], [-0.114, 0.114], soot * 1.9, PLAIN);
    // гнездо ручника; сам рычаг — `brake`
    brick(s, [-0.015, 0.09], [tunnel, tunnel + 0.022], [0.07, 0.112], soot, PLAIN);
    let lever = |s: &mut Shape, x, z, h| {
        let end = [x - 0.06, tunnel + h, z];
        turned(s, [x, tunnel, z], [x, 1., z], &[[0.069, 0.], [0.047, 0.035], [0.055, 0.042], [0.024, 0.082], [0., 0.082]], 10, RUBBER, 0.06);
        rod(s, [x, tunnel + 0.04, z], end, 0.012, STEEL);
        turned(s, end, [x, 1., z], &[[0.015, -0.03], [0.036, 0.], [0.031, 0.032], [0., 0.038]], 10, shiny(0.15, 0.084, 0.045), 0.07);
    };
    lever(s, 0.237, 0., if model == Body::Bukhanka { 0.158 } else { 0.275 });
    // Стойка зеркала, плафон и козырьки.
    rod(s, [0.21, 1.312, 0.], [0.063, ceiling, 0.], 0.011, RUBBER);
    brick(s, [-0.39, -0.214], [ceiling - 0.024, ceiling], [-0.065, 0.065], Vec3::new(0.74, 0.64, 0.416), PLAIN);
    for k in [-1., 1.] {
        brick(s, [0.021, 0.18], [ceiling - 0.044, ceiling - 0.026], [0.132 * k, 0.48 * k], Vec3::splat(0.28), PLAIN);
        let z = 0.36 * k;
        // Низкие подголовники остаются за камерой даже на кочках.
        for d in [-0.065, 0.065] {
            rod(s, [-0.424, 0.951, z + d], [-0.467, 1.065, z + d], 0.009, STEEL);
        }
        pad(s, [-0.467, 1.098, z], [0.058, 0.09, 0.14], 0.15, cloth);
        brick(s, [-0.254, 0.084], [0.3, 0.447], [z - 0.164, z + 0.164], soot, PLAIN);
    }
    match model {
        Body::Zhiguli => {
            // Пара динамиков в задней полке.
            for z in [-0.456, 0.456] {
                turned(s, [-1.257, 0.955, z], [-1.257, 1., z], &[[0.097, 0.], [0.097, 0.02], [0.078, 0.024], [0.065, 0.013], [0., 0.017]], 16, RUBBER, 0.06);
            }
        }
        Body::Niva => {
            // Раздатка и блокировка межосевого дифференциала.
            lever(s, 0.035, -0.043, 0.16);
            lever(s, -0.125, -0.043, 0.144);
            rod(s, [0.462, 0.89, -0.494], [0.462, 0.89, -0.63], 0.017, RUBBER);
        }
        Body::Bukhanka => {
            // Рифлёный кожух мотора между креслами, продольные лавки.
            for i in 0..6 {
                let x = -0.293 + i as f32 * 0.048;
                brick(s, [x, x + 0.023], [tunnel, tunnel + 0.009], [-0.092, 0.092], soot, PLAIN);
            }
            for k in [-1., 1.] {
                pad(s, [-2.11, 0.527, k * 0.49], [0.704, 0.075, 0.207], 0., cloth);
                pad(s, [-2.11, 0.767, k * 0.671], [0.704, 0.184, 0.042], 0., cloth);
            }
        }
        Body::Gazelle if cargo => {}
        Body::Gazelle => {
            // Ещё один ряд пассажирских мест и жёлтые поручни маршрутки.
            let yellow = shiny(0.93, 0.53, 0.034);
            for k in [-1., 1.] {
                pad(s, [-1.865, 0.512, k * 0.35], [0.23, 0.09, 0.262], 0., cloth);
                pad(s, [-2.107, 0.833, k * 0.35], [0.063, 0.312, 0.26], 0.145, cloth);
                rod(s, [-0.635, 0.32, k * 0.613], [-0.635, ceiling - 0.09, k * 0.519], 0.017, yellow);
                rod(s, [-0.635, ceiling - 0.09, k * 0.519], [-2.32, ceiling - 0.09, k * 0.519], 0.017, yellow);
            }
        }
    }
}
