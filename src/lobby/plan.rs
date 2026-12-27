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
/// Два крытых яруса и открытая крыша. На торцах по 280 единиц для разворота.
pub const PARK: Rect = Rect { min: Vec2::new(-1318., -690.), max: Vec2::new(-98., 362.) };
pub const DECK: f32 = 86.;
pub const CLEAR: f32 = DECK - WALL;
pub const LEVELS: [f32; 3] = [0., DECK, DECK * 2.];
pub const BAY: Vec2 = Vec2::new(66., 96.);
pub const BAYS: usize = 10;
pub const ROWS: [f32; 4] = [108., -116., -212., -436.];
pub const RAMP: (f32, f32, f32) = (-62., 42., 52.);
pub const ARM: (f32, f32, f32) = (PARK.min.x + 7., 15., 19.5);

pub fn bay(row: usize, k: usize) -> Vec2 {
    Vec2::new(PARK.center().x + BAY.x * (BAYS as f32 * 0.5 - k as f32 - 0.5), ROWS[row])
}

pub const PILLAR: f32 = 6.;
pub fn pillars() -> impl Iterator<Item = Vec2> {
    (0..=BAYS / 2).map(|k| Vec2::new(bay(0, 2 * k).x + BAY.x * 0.5, PARK.center().y))
}

/// Первый подъём идёт вдоль южной стены на запад, второй вдоль северной на восток.
#[derive(Clone, Copy)]
pub struct Slope {
    pub lane: Rect,
    pub bottom: f32,
    pub sign: f32,
    pub divider: f32,
}
pub const SLOPES: [Slope; 2] = [
    Slope { lane: Rect { min: Vec2::new(-1038., PARK.min.y), max: Vec2::new(-378., -490.) }, bottom: 0., sign: -1., divider: -490. },
    Slope { lane: Rect { min: Vec2::new(-1038., 162.), max: Vec2::new(-378., PARK.max.y) }, bottom: DECK, sign: 1., divider: 162. },
];

impl Slope {
    pub fn height(self, x: f32) -> f32 {
        let t = (0.5 + self.sign * (x - self.lane.center().x) / self.lane.width()).clamp(0., 1.);
        self.bottom + DECK * t * t * (3. - 2. * t)
    }
    pub fn joins(self, z: f32) -> bool {
        (self.bottom..=self.bottom + DECK).contains(&z)
    }
    pub fn end(self, top: bool) -> f32 {
        if top == (self.sign > 0.) { self.lane.max.x } else { self.lane.min.x }
    }
}

pub fn level(z: f32) -> usize {
    (z / DECK).round().clamp(0., 2.) as usize
}

/// Под колёсами и под ногами. Высота с прошлого шага отличает пандус от проезда над ним или под ним.
pub fn road(p: Vec2, z: f32) -> f32 {
    let floor = LEVELS[level(z)];
    SLOPES.iter().find(|s| s.joins(floor) && s.lane.contains(p)).map_or(floor, |s| s.height(p.x))
}

pub fn tilt(p: Vec2, z: f32) -> f32 {
    let Some(s) = SLOPES.iter().find(|s| s.joins(LEVELS[level(z)]) && s.lane.contains(p)) else { return 0. };
    (s.height(p.x + 20.) - s.height(p.x - 20.)) / 40.
}

pub const BARRIER: [[Vec3; 2]; 3] = [
    b((ARM.0 - 4., ARM.0 + 4.), (RAMP.1 + 3., RAMP.1 + 11.), (0., 22.)),
    b((ARM.0 - 1.4, ARM.0 + 1.4), (RAMP.0 - 3., RAMP.1 + 3.), (ARM.1, ARM.2)),
    b((ARM.0 - 1.4, ARM.0 + 1.4), (RAMP.0 - 6., RAMP.0 - 3.), (0., ARM.2)),
];

/// Стены и ограждения каждого этажа, без перекрытий. У пандуса доступен только свой конец.
pub static PARKING: LazyLock<[Vec<[Vec3; 2]>; 3]> = LazyLock::new(|| LEVELS.map(|z| {
    let (lo, hi) = (PARK.min, PARK.max);
    let (left, right) = ((lo.x - WALL, lo.x), (hi.x, hi.x + WALL));
    let rail = (z, z + 21.);
    let mut v = vec![
        b((lo.x - WALL, hi.x + WALL), (hi.y, hi.y + WALL), rail),
        b((lo.x - WALL, hi.x + WALL), (lo.y - WALL, lo.y), rail),
    ];
    if z == 0. {
        v.extend([
            b(right, (lo.y, DOOR.0), (0., CLEAR)),
            b(right, (DOOR.1, hi.y), (0., CLEAR)),
            b(right, (DOOR.0, DOOR.1), (DOOR.2, CLEAR)),
            b(left, (lo.y, RAMP.0), rail),
            b(left, (RAMP.0 - 10., RAMP.0), (rail.1, CLEAR)),
            b(left, (RAMP.1, RAMP.1 + 10.), (rail.1, CLEAR)),
            b(left, (RAMP.1, hi.y), rail),
            b(left, (RAMP.0, RAMP.1), (RAMP.2, CLEAR)),
        ]);
        v.extend(BARRIER);
    } else {
        v.extend([b(left, (lo.y, hi.y), rail), b(right, (lo.y, hi.y), rail)]);
    }
    if z < LEVELS[2] {
        for edge in [left, right] {
            if edge == right && z == 0. { continue; }
            for y in [-542., -302., -62., 178., 348.] {
                if edge == left && z == 0. && y == RAMP.0 { continue; }
                v.push(b(edge, (y - 9., y), (rail.1, z + CLEAR)));
            }
        }
        v.extend(pillars().map(|p| b((p.x - PILLAR, p.x + PILLAR), (p.y - PILLAR, p.y + PILLAR), (z, z + CLEAR))));
    }
    for s in SLOPES.into_iter().filter(|s| s.joins(z)) {
        let (a, bnd) = (s.lane.min, s.lane.max);
        let end = s.end(z == s.bottom);
        v.push(b((a.x, bnd.x), (s.divider - 4., s.divider + 4.), (z, z + if z == s.bottom { DECK } else { 22. })));
        v.push(b((end - 4., end + 4.), (a.y, bnd.y), (z, z + if z == s.bottom { CLEAR } else { 22. })));
    }
    v
}));

/// Проёмы в перекрытиях точно над подъёмами. Для лучей наклонную плиту разбиваем на короткие ступени.
pub static ALL: LazyLock<Vec<[Vec3; 2]>> = LazyLock::new(|| {
    let mut all: Vec<_> = SOLIDS.iter().chain(PARKING.iter().flatten()).copied().collect();
    for s in SLOPES {
        let (a, d) = (s.lane.min, s.lane.max);
        let slab = (s.bottom + CLEAR, s.bottom + DECK);
        all.extend([
            b((PARK.min.x, a.x), (PARK.min.y, PARK.max.y), slab),
            b((d.x, PARK.max.x), (PARK.min.y, PARK.max.y), slab),
            b((a.x, d.x), if s.sign < 0. { (d.y, PARK.max.y) } else { (PARK.min.y, a.y) }, slab),
        ]);
        for k in 0..40 {
            let x = a.x + k as f32 * s.lane.width() / 40.;
            let next = x + s.lane.width() / 40.;
            let z = s.height((x + next) * 0.5);
            all.push(b((x, next), (a.y, d.y), (z - WALL, z)));
        }
    }
    all
});

pub static GROUND: LazyLock<[Ground; 3]> = LazyLock::new(|| LEVELS.map(|z| {
    let mut walls = vec![];
    let mut tops = vec![];
    let mut boxes = PARKING[level(z)].clone();
    for pair in &mut boxes {
        for p in pair { p.z -= z; }
    }
    if z == 0. {
        boxes.extend(SOLIDS);
        let tyre = Rect::from_center_half_size(TYRE.0, Vec2::splat(TYRE.1 * 0.8));
        boxes.push([tyre.min.extend(0.), tyre.max.extend(TYRE.2)]);
    }
    for [lo, hi] in &boxes {
        if lo.z < 2. || lo.z == ARM.1 {
            let rect = Rect { min: lo.truncate(), max: hi.truncate() };
            walls.push(Wall { rect, sprite: rect, cell: tops.len(), vertical: false });
            tops.push(hi.z);
        }
    }
    Ground::new(walls, |w| tops[w.cell], boxes, Vec2::splat(1500.))
}));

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
        (d.truncate().length() < REACH && d.z.abs() < REACH).then(|| d.normalize_or_zero().dot(dir)).filter(|&k| k > NEAR)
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
