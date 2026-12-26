//! Подвал, тир и паркинг за стенами: где стены, мебель, оружие и мишени. По одним и тем же коробкам ходят, стреляют и рисуют.
//! Меры — как в «Стрелке»: чушпан ростом 17,5, глаза на высоте 14,5. x вправо, y вглубь, z вверх.
use std::sync::LazyLock;

use bevy::prelude::*;

use crate::common::{Exact, Weapon};
use crate::minigames::{moves::Ground, zelenka::Wall};

pub const CEIL: f32 = 46.;
/// Подвал: от стены с проёмом в тир до стены с мебелью.
pub const CELLAR: Rect = Rect { min: Vec2::new(-90., -110.), max: Vec2::new(90., 10.) };
pub const RANGE: Rect = Rect { min: Vec2::new(-62., -330.), max: Vec2::new(62., -122.) };
/// Проём между ними: половина ширины и высота.
pub const GATE: Vec2 = Vec2::new(17., 29.);
/// Лестница во двор: от и до по x, высота проёма.
pub const EXIT: (f32, f32, f32) = (60., 84., 31.);
/// Ворота на левой и правой стене: от и до по y, высота.
pub const GOAL: (f32, f32, f32) = (-78., -42., 17.);
/// Шина-батут: середина, радиус, высота.
pub const TYRE: (Vec2, f32, f32) = (Vec2::new(-70., -92.), 12.5, 5.);
/// Прилавок, за которым стреляют: ближний и дальний край, правый конец, высота.
pub const COUNTER: (f32, f32, f32, f32) = (-170., -177., 38., 9.5);
/// Перегородки между дорожками тира.
pub const LANES: [f32; 2] = [-26., 8.];
pub const MIRROR: Vec3 = Vec3::new(-20., 10., 13.);
/// Половина ширины зеркала и верхний край.
pub const PANE: Vec2 = Vec2::new(6.5, 24.);
/// Видно ли из `eye` в зеркале того, кто стоит в `at`: взгляд на его отражение должен пройти сквозь раму.
pub fn reflected(eye: Vec3, at: Vec3) -> bool {
    if eye.y > MIRROR.y - 0.5 || eye.y < CELLAR.min.y || at.y < CELLAR.min.y || at.y > MIRROR.y {
        return false;
    }
    let k = (MIRROR.y - eye.y) / (2. * MIRROR.y - at.y - eye.y);
    // чушпан не точка: с хвостом и шапкой он шире
    (eye.x + (at.x - eye.x) * k - MIRROR.x).abs() < PANE.x + 20. * k
}

/// У зеркала видно себя, у лестницы — нет: двойник стоял за стеной и вылезал из ступеней.
#[cfg(test)]
#[test]
fn only_the_mirror_reflects() {
    let me = |x: f32, y: f32| reflected(Vec3::new(x, y, 14.5), Vec3::new(x, y, 0.));
    assert!(me(MIRROR.x, 0.) && me(MIRROR.x, -90.) && me(MIRROR.x + 5., -20.));
    for x in [EXIT.0, 72., EXIT.1] {
        assert!((-20..10).all(|y| !me(x, y as f32)));
    }
    // чужого в зеркале видно и сбоку
    assert!(reflected(Vec3::new(20., -30., 14.5), Vec3::new(-60., -30., 0.)));
}
pub const SOFA: Vec2 = Vec2::new(-64., -32.);
pub const FRIDGE: Vec2 = Vec2::new(-5., 9.);
/// Стенд с оружием — на левой стене тира.
pub const RACK: (f32, f32) = (-167., -126.);
const WALL: f32 = 8.;

const fn b(x: (f32, f32), y: (f32, f32), z: (f32, f32)) -> [Vec3; 2] {
    [Vec3::new(x.0, y.0, z.0), Vec3::new(x.1, y.1, z.1)]
}

/// Первые `SHELL` — стены, проёмы и потолок, дальше — мебель: её тень ложится на пол.
pub const SHELL: usize = 11;
#[rustfmt::skip]
pub const SOLIDS: [[Vec3; 2]; 31] = [
    b((CELLAR.min.x - WALL, CELLAR.max.x + WALL), (CELLAR.max.y, CELLAR.max.y + WALL), (0., CEIL)),
    b((CELLAR.min.x - WALL, CELLAR.min.x), (RANGE.max.y, DOOR.0), (0., CEIL)),
    b((CELLAR.max.x, CELLAR.max.x + WALL), (RANGE.max.y, CELLAR.max.y), (0., CEIL)),
    b((CELLAR.min.x, -GATE.x), (RANGE.max.y, CELLAR.min.y), (0., CEIL)),
    b((GATE.x, CELLAR.max.x), (RANGE.max.y, CELLAR.min.y), (0., CEIL)),
    b((-GATE.x, GATE.x), (RANGE.max.y, CELLAR.min.y), (GATE.y, CEIL)),
    b((RANGE.min.x - WALL, RANGE.min.x), (RANGE.min.y, RANGE.max.y), (0., CEIL)),
    b((RANGE.max.x, RANGE.max.x + WALL), (RANGE.min.y, RANGE.max.y), (0., CEIL)),
    b((RANGE.min.x - WALL, RANGE.max.x + WALL), (RANGE.min.y - WALL, RANGE.min.y), (0., CEIL)),
    b((CELLAR.min.x, CELLAR.max.x), (RANGE.max.y, CELLAR.max.y), (CEIL, CEIL + WALL)),
    b((RANGE.min.x, RANGE.max.x), (RANGE.min.y, RANGE.max.y), (CEIL, CEIL + WALL)),
    // трубы, диван (сиденье и спинка с подлокотниками), холодильник, створка двери
    b((-87., -72.), (2., 10.), (0., CEIL)),
    b((SOFA.x, SOFA.y), (-6., 10.), (0., 6.5)),
    b((SOFA.x, SOFA.y), (4., 10.), (0., 14.)),
    b((SOFA.x, SOFA.x + 4.5), (-6., 4.), (0., 9.5)),
    b((SOFA.y - 4.5, SOFA.y), (-6., 4.), (0., 9.5)),
    b((FRIDGE.x, FRIDGE.y), (-1., 10.), (0., 24.)),
    b((85.5, 88.), (-13., 10.), (0., EXIT.2 - 1.)),
    // штанги из ящиков
    b((-90., -81.), (GOAL.1, GOAL.1 + 9.), (0., 9.)),
    b((-90., -81.), (GOAL.0 - 9., GOAL.0), (0., 9.)),
    b((81., 90.), (GOAL.1, GOAL.1 + 9.), (0., 9.)),
    b((81., 90.), (GOAL.0 - 9., GOAL.0), (0., 9.)),
    // магнитофон на ящике, полка с банками
    b((28., 38.), (-110., -100.), (0., 9.)),
    b((46., 88.), (-110., -101.), (0., 32.)),
    // тир: прилавок, перегородки, полка с банками, мешки у дальней стены
    b((RANGE.min.x, COUNTER.2), (COUNTER.1, COUNTER.0), (0., COUNTER.3)),
    b((LANES[0] - 0.8, LANES[0] + 0.8), (COUNTER.1 - 8., COUNTER.0 + 3.), (0., 22.)),
    b((LANES[1] - 0.8, LANES[1] + 0.8), (COUNTER.1 - 8., COUNTER.0 + 3.), (0., 22.)),
    b((COUNTER.2 - 0.8, COUNTER.2 + 0.8), (COUNTER.1 - 8., COUNTER.0 + 3.), (0., 22.)),
    b((-54., -14.), (-238., -232.), (0., 9.)),
    b((RANGE.min.x, RANGE.max.x), (RANGE.min.y, RANGE.min.y + 9.), (0., 7.)),
    b((RANGE.min.x, RANGE.max.x), (RANGE.min.y, RANGE.min.y + 5.), (7., 13.)),
];

// ---------------------------------------------------------------- подземный паркинг

/// Проём из подвала в паркинг, на левой стене: от и до по y, высота. Чушпан проходит, машина — нет.
pub const DOOR: (f32, f32, f32) = (-30.5, -1.5, 29.);
/// Паркинг: места у обеих длинных стен и двумя рядами посередине, вокруг — проезд кольцом.
pub const PARK: Rect = Rect { min: Vec2::new(-802., -484.), max: Vec2::new(-98., 148.) };
/// Ширина и глубина места, сколько их в ряду, ширина проезда.
pub const BAY: Vec2 = Vec2::new(57., 96.);
pub const BAYS: usize = 8;
pub const LANE: f32 = 124.;
/// Середины рядов по y.
pub const ROWS: [f32; 4] = [PARK.max.y - BAY.y * 0.5, PARK.max.y - LANE - BAY.y * 1.5, PARK.min.y + LANE + BAY.y * 1.5, PARK.min.y + BAY.y * 0.5];
/// Выезд на левой стене, против проёма: от и до по y, высота. За ним — подъём на улицу, но проезд закрыт шлагбаумом.
pub const RAMP: (f32, f32, f32) = (-44., 24., 38.);
/// Стрела шлагбаума: где стоит по x, низ и верх. Ниже чушпан не пролезет, выше не перепрыгнет.
pub const ARM: (f32, f32, f32) = (PARK.min.x + 7., 15., 19.5);

/// Середина места `k` в ряду `row`.
pub fn bay(row: usize, k: usize) -> Vec2 {
    Vec2::new(PARK.max.x - LANE - BAY.x * (k as f32 + 0.5), ROWS[row])
}

/// Столбы: у стен и посередине, через место.
pub fn pillars() -> impl Iterator<Item = Vec2> {
    let mid = (PARK.min.y + PARK.max.y) * 0.5;
    [PARK.max.y - 5., mid, PARK.min.y + 5.].into_iter().flat_map(|y| (0..=BAYS / 2).map(move |k| Vec2::new(PARK.max.x - LANE - BAY.x * 2. * k as f32, y)))
}
pub const PILLAR: f32 = 5.;

/// Сколько первых коробок `PARKING` — стены и потолок.
pub const HULL: usize = 9;
pub static PARKING: LazyLock<Vec<[Vec3; 2]>> = LazyLock::new(|| {
    let (lo, hi, tall) = (PARK.min, PARK.max, (0., CEIL));
    let (left, right) = ((lo.x - WALL, lo.x), (hi.x, hi.x + WALL));
    let mut v = vec![
        // к подвалу: по бокам проёма и над ним
        b(right, (lo.y - WALL, RANGE.max.y), tall),
        b(right, (DOOR.1, hi.y + WALL), tall),
        b(right, (DOOR.0, DOOR.1), (DOOR.2, CEIL)),
        b((lo.x - WALL, hi.x), (hi.y, hi.y + WALL), tall),
        b((lo.x - WALL, hi.x), (lo.y - WALL, lo.y), tall),
        // к выезду
        b(left, (lo.y, RAMP.0), tall),
        b(left, (RAMP.1, hi.y), tall),
        b(left, (RAMP.0, RAMP.1), (RAMP.2, CEIL)),
        b((lo.x, hi.x), (lo.y, hi.y), (CEIL, CEIL + WALL)),
        // шлагбаум: тумба, стрела, упор
        b((ARM.0 - 4., ARM.0 + 4.), (RAMP.1 + 3., RAMP.1 + 11.), (0., 22.)),
        b((ARM.0 - 1.4, ARM.0 + 1.4), (RAMP.0 - 3., RAMP.1 + 3.), (ARM.1, ARM.2)),
        b((ARM.0 - 1.4, ARM.0 + 1.4), (RAMP.0 - 6., RAMP.0 - 3.), (0., ARM.2)),
    ];
    v.extend(pillars().map(|p| b((p.x - PILLAR, p.x + PILLAR), (p.y - PILLAR, p.y + PILLAR), tall)));
    v
});

/// Все коробки: о них бьются пули, взгляд и камера.
pub static ALL: LazyLock<Vec<[Vec3; 2]>> = LazyLock::new(|| SOLIDS.iter().chain(PARKING.iter()).copied().collect());

/// Стены для ходьбы: всё, что стоит на полу, и стрела шлагбаума.
pub static GROUND: LazyLock<Ground> = LazyLock::new(|| {
    let on_floor = |b: &&[Vec3; 2]| b[0].z < 2. || b[0].z == ARM.1;
    let mut walls: Vec<Wall> = vec![];
    let mut tops = vec![];
    let tyre = Rect::from_center_half_size(TYRE.0, Vec2::splat(TYRE.1 * 0.8));
    for (rect, top) in ALL.iter().filter(on_floor).map(|b| (Rect { min: b[0].truncate(), max: b[1].truncate() }, b[1].z)).chain([(tyre, TYRE.2)]) {
        walls.push(Wall { rect, sprite: rect, cell: tops.len(), vertical: false });
        tops.push(top);
    }
    Ground::new(walls, |w| tops[w.cell], ALL.clone(), Vec2::splat(900.))
});

/// Где бродят боты: сам подвал и тир до прилавка.
pub const STROLL: [Rect; 2] = [Rect { min: Vec2::new(-83., -103.), max: Vec2::new(83., 3.) }, Rect { min: Vec2::new(-55., -163.), max: Vec2::new(55., -129.) }];

/// Пройдёт ли чушпан напрямик: ни стены, ни мебели, ни шины.
pub fn clear(a: Vec2, b: Vec2) -> bool {
    let (dir, far) = ((b - a).normalize_or_zero(), a.distance(b));
    // чуть у́же чушпана: стоящий у стены лучами в неё не попадает
    let free = |side: f32| super::strike(&ALL, (a + dir.perp() * side).extend(2.), dir.extend(0.), far + 5.).is_none();
    let near = a + dir * (TYRE.0 - a).dot(dir).clamp(0., far);
    let round = TYRE.1 + 5.;
    free(4.5) && free(-4.5) && (near.distance(TYRE.0) > round || a.distance(TYRE.0) < round)
}

// ---------------------------------------------------------------- чем пользуются

/// Чем можно воспользоваться, если стоишь рядом и смотришь на это.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Mirror,
    Board,
    Door,
    Fridge,
    Valve,
    Gun(Weapon),
}
/// Докуда дотягивается лапа и насколько в сторону от взгляда (косинус).
const REACH: f32 = 29.;
const NEAR: f32 = 0.8;
#[rustfmt::skip]
pub const SPOTS: [(Spot, Vec3); 9] = [
    (Spot::Mirror, MIRROR),
    (Spot::Board, Vec3::new(34., 10., 19.)),
    (Spot::Door, Vec3::new(72., 10., 14.)),
    (Spot::Fridge, Vec3::new(2., -1., 13.)),
    (Spot::Valve, Vec3::new(-75.5, 1., 15.)),
    (Spot::Gun(Weapon::Ak), Vec3::new(RANGE.min.x + 2.5, -139., 22.)),
    (Spot::Gun(Weapon::Rifle), Vec3::new(RANGE.min.x + 2.5, -139., 12.5)),
    (Spot::Gun(Weapon::Pistol), Vec3::new(RANGE.min.x + 2.5, -157., 22.)),
    (Spot::Gun(Weapon::Knife), Vec3::new(RANGE.min.x + 2.5, -157., 12.5)),
];

/// Стрела шлагбаума: на неё смотрят, чтобы отметиться, — то же самое, что дверь.
const BAR: [Vec3; 3] = {
    let z = (ARM.1 + ARM.2) * 0.5;
    [Vec3::new(ARM.0, RAMP.0 + 12., z), Vec3::new(ARM.0, (RAMP.0 + RAMP.1) * 0.5, z), Vec3::new(ARM.0, RAMP.1 - 12., z)]
};

/// На что смотрит тот, чьи глаза в `eye`: из того, до чего дотянется, — ближе всего к взгляду.
pub fn spot(eye: Vec3, dir: Vec3) -> Option<Spot> {
    let near = |at: Vec3| {
        let d = at - eye;
        (d.truncate().length() < REACH).then(|| d.normalize_or_zero().dot(dir)).filter(|&k| k > NEAR)
    };
    SPOTS.into_iter().chain(BAR.map(|at| (Spot::Door, at))).filter_map(|(s, at)| Some((s, near(at)?))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|h| h.0)
}

// ---------------------------------------------------------------- мишени

/// Банки на полке, стальные фигуры и одна бегучая: сбил — поднимется через `BACK` секунд.
pub const TARGETS: usize = 9;
pub const BACK: f32 = 2.5;
pub const JARS: usize = 5;
/// Коробка мишени `k`; `t` — часы подвала.
pub fn target(k: usize, t: f32) -> [Vec3; 2] {
    let (at, half) = if k < JARS {
        (Vec3::new(-50. + k as f32 * 8., -235., 9.), Vec3::new(1.9, 1.9, 5.6))
    } else if k < TARGETS - 1 {
        (Vec3::new([14., 32., -6.][k - JARS], [-262., -284., -296.][k - JARS], 2.), Vec3::new(4.4, 0.8, 15.))
    } else {
        (Vec3::new((t * 0.9).sin_x() * 46., -311., 3.), Vec3::new(4.4, 0.8, 15.))
    };
    [at - half.with_z(0.), at + half]
}
