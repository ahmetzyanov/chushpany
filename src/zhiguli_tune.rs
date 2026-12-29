//! Тюнинг машин в духе JDM: что навешано на машину, решает одно число — по сети едет только оно.
//! Новая деталь — строка в `Part` и `PARTS` и её геометрия ниже. Наклейки нарисованы в `tools/zhiguli.html`.
//! Посмотреть нужное: `CHUSHPANY_KIT="wing3 rims2;roof4 tint3"` — машины берут наборы отсюда по кругу.
use crate::{
    space::{Shape, mark},
    zhiguli_car::{self, BARE, Body, CAR_LEAF, Doors, HINGE_X, NOSE, POST, RIM, TAIL, U, at, wide},
};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// Стенс — у всех: насколько кузов ниже заводского и как завалены колёса, метры и радианы.
pub const DROP: f32 = 0.07;
const CAMBER: [f32; 2] = [0.09, 0.13];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    /// Утиный хвост, дуга, антикрыло, двухэтажка.
    Wing,
    Lip,
    Skirt,
    /// Простой и гоночный с красным фонарём.
    Diffuser,
    /// Расширители арок: в цвет и чёрные.
    Flares,
    /// Карбон, ноздря, всё сразу.
    Hood,
    /// Реснички: злой взгляд.
    Lashes,
    /// Жалюзи на заднем стекле.
    Louvers,
    /// Банка, четыре ствола, бамбук до крыши.
    Pipe,
    /// Восьмилучёвые, сетка, шестилучёвые, глубокие пятилучёвые, турбофаны.
    Rims,
    /// Цвет дисков: 0 — хром, дальше `METALS`.
    Metal,
    /// Чемоданы с ковром, запаски с канистрой, холодильник, люстра, ведёрко.
    Roof,
    /// Зад, все, кроме лобового, хамелеон в круг.
    Tint,
    /// Верх лобового: чёрная полоса, две с надписью, «ШЛЮХОВОЗКА» белыми буквами.
    Banner,
    /// ФСО — стробоскопы в решётке.
    Fso,
    /// Подсветка днища: цвета `NEONS`.
    Neon,
    /// Буксировочная петля.
    Strap,
    /// Номер на дверях.
    Number,
    /// Наклейки: пара или вся машина.
    Ads,
    /// С какого спонсора начинать.
    Brand,
    /// «#ОТВЕРНИСЬ» на передних боковых стёклах.
    Away,
    /// На заднем стекле: «#СЕЛАДАЛА», «DOLBIT NORMAL'NO», обе.
    Back,
}
use Part::*;

/// Как деталь зовут в `CHUSHPANY_KIT`, сколько у неё видов и на скольких машинах из ста она бывает.
const PARTS: [(&str, u8, u32); Back as usize + 1] = [
    ("wing", 4, 60),
    ("lip", 1, 50),
    ("skirt", 1, 50),
    ("diffuser", 2, 45),
    ("flares", 2, 40),
    ("hood", 3, 40),
    ("lashes", 1, 30),
    ("louvers", 1, 20),
    ("pipe", 3, 60),
    ("rims", 5, 85),
    ("metal", 5, 70),
    ("roof", 5, 45),
    ("tint", 3, 50),
    ("banner", 4, 60),
    ("fso", 1, 25),
    ("neon", 4, 25),
    ("strap", 1, 30),
    ("number", 4, 30),
    ("ads", 2, 60),
    ("brand", 11, 100),
    ("away", 1, 25),
    ("back", 3, 35),
];

/// Вид каждой детали; 0 — её нет.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kit {
    pub body: Body,
    parts: [u8; PARTS.len()],
}

impl std::ops::Index<Part> for Kit {
    type Output = u8;
    fn index(&self, p: Part) -> &u8 {
        &self.parts[p as usize]
    }
}

impl Kit {
    /// В ралли у всех одинаковые диски, запаски с канистрой и стартовая наклейка.
    pub fn rally(body: Body) -> Kit {
        let mut kit = Kit { body, ..default() };
        for (part, kind) in [(Rims, 3), (Roof, 2), (Number, 1), (Strap, 1)] {
            kit.parts[part as usize] = kind;
        }
        kit
    }

    /// У одного числа набор всегда один и тот же.
    pub fn roll(seed: u16) -> Kit {
        if let Ok(s) = std::env::var("CHUSHPANY_KIT") {
            let all: Vec<&str> = s.split(';').collect();
            return Kit { body: Body::of(seed), ..Kit::parse(all[seed as usize % all.len()]) }.official();
        }
        let mut x = (seed as u32 + 1).wrapping_mul(0x9E37_79B9);
        let mut next = |n: u32| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 8) % n
        };
        // азарт хозяина: от почти заводской до «всё и сразу»
        let zeal = [40, 80, 110, 150][next(4) as usize];
        let parts = PARTS.map(|(_, kinds, odds)| {
            let (on, kind) = (next(100) * 100 < odds * zeal, next(kinds as u32) as u8 + 1);
            if on { kind } else { 0 }
        });
        Kit { body: Body::of(seed), parts }.official()
    }

    /// Под мигалкой машина служебная: наклеек на ней нет, а кузов белый — `zhiguli_car::deal`.
    fn official(mut self) -> Kit {
        if self.beacon(1.).is_some() {
            for p in [Banner, Number, Ads, Away, Back] {
                self.parts[p as usize] = 0;
            }
        }
        self
    }

    /// «wing3 rims2»: чего не назвали, того нет.
    fn parse(s: &str) -> Kit {
        let mut kit = Kit::default();
        for word in s.split_whitespace() {
            let (name, kind) = word.split_at(word.trim_end_matches(|c: char| c.is_ascii_digit()).len());
            match PARTS.iter().position(|p| p.0 == name) {
                Some(k) => kit.parts[k] = kind.parse().unwrap_or(1).min(PARTS[k].1),
                None => eprintln!("CHUSHPANY_KIT: нет детали {name:?}"),
            }
        }
        kit
    }

    fn has(&self, p: Part) -> bool {
        self[p] > 0
    }

    /// Где колесо относительно машины, стоящей на заводской высоте, и его завал.
    pub fn wheel(&self, k: usize) -> (Vec2, Quat) {
        let (front, side) = (k < 2, if k % 2 == 0 { 1. } else { -1. });
        let out = 0.7 + if self.has(Flares) { 0.055 } else { 0. };
        (Vec2::new(if front { 1.21 } else { -1.21 }, side * out), Quat::from_rotation_x(CAMBER[!front as usize] * side))
    }

    /// Мигалка: люстра с двух сторон или ведёрко над водителем. Где горит и каким цветом.
    pub fn beacon(&self, side: f32) -> Option<([f32; 3], Color)> {
        // ярче единицы: середина добела, цвет — в ореоле
        let (red, blue) = (Color::srgb(2.6, 0.5, 0.3), Color::srgb(0.6, 1., 2.6));
        let h = self.body.roof() + 0.105;
        match self[Roof] {
            4 => Some(([-0.3, h, side * 0.33], if side > 0. { blue } else { red })),
            5 if side > 0. => Some(([-0.32, h, 0.3], blue)),
            _ => None,
        }
    }

    fn strobe_height(&self) -> f32 {
        match self.body {
            Body::Zhiguli => 0.6,
            Body::Bukhanka => 0.83,
            Body::Gazelle | Body::Niva => 0.68,
        }
    }

    pub fn strobe(&self, side: f32) -> Option<([f32; 3], Color)> {
        self.has(Fso).then(|| ([2.05, self.strobe_height(), side * 0.22], if side > 0. { Color::srgb(0.2, 0.4, 1.) } else { Color::srgb(1., 0.12, 0.08) }))
    }

    pub fn neon(&self) -> Option<Color> {
        const NEONS: [Color; 4] = [Color::srgb(0.62, 0.12, 1.), Color::srgb(0.05, 0.75, 1.), Color::srgb(0.2, 1., 0.25), Color::srgb(1., 0.1, 0.4)];
        self.has(Neon).then(|| NEONS[self[Neon] as usize - 1])
    }
}

/// Вспышки: стороны по очереди, каждая — тремя короткими. 0 или 1.
pub fn flash(t: f32, side: f32) -> f32 {
    let p = (t * 1.5 + if side > 0. { 0.5 } else { 0. }).rem_euclid(1.);
    (p < 0.42 && (p * 7.2).fract() < 0.55) as u8 as f32
}

// ---------------------------------------------------------------- из чего сделано

/// Точка листа, цвет, метка поверхности.
#[derive(Clone, Copy)]
pub struct Stuff(Vec2, Vec3, f32);
const fn paint(c: f32) -> Stuff {
    // точка крыши: чистая краска
    Stuff(Vec2::new(560., 790.), Vec3::splat(c), mark::CAR)
}
pub const fn matte(r: f32, g: f32, b: f32) -> Stuff {
    Stuff(BARE, Vec3::new(r, g, b), mark::SOLID)
}
/// Лак, хром и стекло: гладкие, в них видно лампы.
pub const fn shiny(r: f32, g: f32, b: f32) -> Stuff {
    Stuff(BARE, Vec3::new(r, g, b), mark::CAR)
}
/// Светится само: стрелки и шкалы ночью.
pub const fn glow(r: f32, g: f32, b: f32) -> Stuff {
    Stuff(Vec2::new(560., 790.), Vec3::new(r, g, b), mark::SIGN)
}
pub const BODY: Stuff = paint(1.);
pub const RUBBER: Stuff = matte(0.018, 0.019, 0.021);
const BLACK: Stuff = shiny(0.02, 0.021, 0.024);
pub const STEEL: Stuff = shiny(0.55, 0.56, 0.58);
pub const RED: Stuff = shiny(0.6, 0.03, 0.02);

type P = [f32; 3];

/// Одна грань; `out` — куда смотрит, оси мира.
pub fn face(s: &mut Shape, v: [P; 4], out: Vec3, Stuff(uv, c, m): Stuff) {
    s.skin(v.map(at), [uv; 4], out, c, m);
}

/// Гранёная деталь между двумя четырёхугольниками; углы у них в одном порядке.
pub fn hexa(s: &mut Shape, a: [P; 4], b: [P; 4], Stuff(uv, c, m): Stuff) {
    let (a, b, from) = (a.map(at), b.map(at), s.len());
    let mid = a.iter().chain(&b).sum::<Vec3>() / 8.;
    let sides = [0, 1, 2, 3].map(|i| [a[i], a[(i + 1) % 4], b[(i + 1) % 4], b[i]]);
    for f in [a, b].into_iter().chain(sides) {
        s.skin(f, [uv; 4], f.iter().sum::<Vec3>() * 0.25 - mid, c, m);
    }
    s.outline(from, 0.13);
}

/// Кирпич по осям машины.
pub fn brick(s: &mut Shape, x: [f32; 2], h: [f32; 2], z: [f32; 2], stuff: Stuff) {
    let face = |x: f32| [[x, h[0], z[0]], [x, h[1], z[0]], [x, h[1], z[1]], [x, h[0], z[1]]];
    hexa(s, face(x[0]), face(x[1]), stuff);
}

/// Поперёк машины: сечение (вдоль, высота) от борта до борта.
fn beam(s: &mut Shape, cut: [[f32; 2]; 4], z: [f32; 2], stuff: Stuff) {
    let face = |z: f32| cut.map(|[x, h]| [x, h, z]);
    hexa(s, face(z[0]), face(z[1]), stuff);
}

pub fn rod(s: &mut Shape, a: P, b: P, r: f32, Stuff(uv, c, m): Stuff) {
    let from = s.len();
    s.rod(at(a), at(b), (r * U, r * U), 8, c, m, 0.1);
    s.blank(from, uv);
}

fn ball(s: &mut Shape, p: P, r: f32, Stuff(uv, c, m): Stuff, ink: f32) {
    let from = s.len();
    s.orb(at(p), Vec3::splat(r * U), 5, c, m, ink);
    s.blank(from, uv);
}

/// Точёное вокруг оси от `a` к `b`: `profile` — радиус и место вдоль оси, метры.
pub fn turned(s: &mut Shape, a: P, b: P, profile: &[[f32; 2]], sides: usize, Stuff(uv, c, m): Stuff, ink: f32) {
    let from = s.len();
    let tf = Transform::from_translation(at(a)).with_rotation(Quat::from_rotation_arc(Vec3::Z, (at(b) - at(a)).normalize()));
    s.lathe(&tf, &profile.iter().map(|p| Vec2::from(*p) * U).collect::<Vec<_>>(), sides, c, m, ink);
    s.blank(from, uv);
}

// ---------------------------------------------------------------- наклейки

/// Кусок листа в точках: левый верх и размер.
type Cell = [f32; 4];
fn sponsor(k: usize) -> Cell {
    [(k % 4) as f32 * 512., 1344. + (k / 4) as f32 * 160., 512., 160.]
}
/// Номера — 0..4, значки — 4..8. Края с запасом: издали просвечивал бы сосед.
fn badge(k: usize) -> Cell {
    [k as f32 * 160. + 3., 1827., 154., 154.]
}
const CARBON: Cell = [1290., 1830., 748., 148.];
/// Белые буквы на стёкла; тоже с запасом от соседей.
const GAVE: Cell = [300., 1146., 650., 86.];
const RIDE: Cell = [245., 1243., 758., 92.];
const DOLBIT: Cell = [1027., 1145., 474., 187.];
const AWAY: Cell = [1540., 1146., 480., 56.];

/// Наклейка на гладком месте: углы — левый верх, правый верх, правый низ, левый низ, как её читают.
fn sticker(s: &mut Shape, v: [P; 4], out: Vec3, [x, y, w, h]: Cell) {
    let lift = out.normalize() * 0.06;
    let uv = [Vec2::new(x, y), Vec2::new(x + w, y), Vec2::new(x + w, y + h), Vec2::new(x, y + h)];
    s.skin(v.map(|p| at(p) + lift), uv, out, Vec3::ONE, mark::CAR);
}

/// На борту `k`: борт гранёный, поэтому режем по изломам. `x` — от начала строки к концу.
fn flank(s: &mut Shape, k: f32, mid: [f32; 2], w: f32, [u, v, cw, ch]: Cell) {
    let h = w * ch / cw;
    let (top, low) = (mid[1] + h * 0.5, mid[1] - h * 0.5);
    // слева нос — слева от читающего, справа — справа
    let [a, b] = [mid[0] + k * w * 0.5, mid[0] - k * w * 0.5];
    let mut cuts = vec![top];
    cuts.extend([0.66, 0.5].into_iter().filter(|c| (low..top).contains(c)));
    cuts.push(low);
    for c in cuts.windows(2) {
        let row = |y: f32| v + (top - y) / h * ch;
        let to = |x: f32, y: f32| [x, y, k * wide(y)];
        sticker(s, [to(a, c[0]), to(b, c[0]), to(b, c[1]), to(a, c[1])], Vec3::Y * k, [u, row(c[0]), cw, row(c[1]) - row(c[0])]);
    }
}

// ---------------------------------------------------------------- навесить

/// Стёкла: тёмные шейдер узнаёт по зелёному меньше половины.
pub fn tinted(glass: &mut Shape, kit: &Kit) {
    let (dark, violet) = (Vec3::new(0.5, 0.35, 0.4), Vec3::new(9., 0.45, 3.4));
    glass.dye(|p| {
        let p = p / U;
        let front = if kit.body == Body::Zhiguli {
            p.x > 0.72 - (p.z - 0.955) * 1.4
        } else {
            let f = kit.body.profile();
            p.x > f.pane(true, (p.z - f.belt) / (f.rail - f.belt), 0.)[0] - 0.04
        };
        match kit[Tint] {
            1 if p.x < kit.body.cab().x - 0.35 => dark,
            2 if !front => dark,
            3 => violet,
            _ => Vec3::ONE,
        }
    });
}

/// Всё, что навешано на кузов. На передних дверях — то, что должно открываться вместе с ней.
pub fn dress(s: &mut Shape, mut doors: Option<&mut Doors>, kit: &Kit) {
    front(s, kit);
    sides(s, kit);
    rear(s, kit);
    let rack = s.len();
    match kit[Roof] {
        0 => {}
        4 | 5 => siren(s, kit[Roof] == 5),
        k => luggage(s, k),
    }

    if kit.body != Body::Zhiguli {
        s.turn(rack, Vec3::Z * (kit.body.roof() - Body::Zhiguli.roof()) * U, 0.);
        utility_trim(s, doors, kit);
        return;
    }
    let ad = |i: usize| sponsor((kit[Brand] as usize + i * 5) % 12);
    for k in [1., -1.] {
        let mut put = |x: f32, h: f32, w: f32, cell: Cell| {
            let on_door = x < HINGE_X && x > POST;
            flank(doors.as_deref_mut().filter(|_| on_door).map_or(&mut *s, |pair| &mut pair[(k < 0.) as usize].panel), k, [x, h], w, cell);
        };
        if kit.has(Number) {
            put(0.17, 0.6, 0.37, badge(kit[Number] as usize - 1));
        }
        if kit.has(Ads) {
            put(1.08, 0.857, 0.29, ad(0));
            put(-1.7, 0.78, 0.44, ad(1));
        }
        if kit[Ads] > 1 {
            for (i, h) in [0.57, 0.47, 0.37].into_iter().enumerate() {
                put(0.52, h, 0.28, ad(2 + i));
                put(-0.52, h, 0.28, ad(5 + i));
            }
            put(1.72, 0.58, 0.17, badge(4 + (kit[Brand] as usize + 1) % 4));
        }
    }
    if kit.has(Away) {
        for k in [1., -1.] {
            // низ стекла у стойки, как в `shell`; вместе с дверью
            let to = |x: f32, h: f32| [x, h, k * f32::lerp(0.735, 0.59, (h - 0.955) / 0.415)];
            let (a, b) = if k > 0. { (0.27, -0.25) } else { (-0.25, 0.27) };
            let v = [to(a, 1.066), to(b, 1.066), to(b, 1.002), to(a, 1.002)];
            sticker(doors.as_deref_mut().map_or(&mut *s, |pair| &mut pair[(k < 0.) as usize].panel), v, Vec3::new(0., k, 0.35), AWAY);
        }
    }
    // под жалюзи надписей не видно
    if kit.has(Back) && !kit.has(Louvers) {
        let to = |h: f32, z: f32| [f32::lerp(-1.42, -0.96, (h - 0.955) / 0.415), h, z];
        for (kind, cell, low, high, half) in [(1, GAVE, 1.232, 1.318, 0.51), (2, DOLBIT, 1.02, 1.176, 0.285)] {
            if kit[Back] & kind > 0 {
                sticker(s, [to(high, half), to(high, -half), to(low, -half), to(low, half)], Vec3::new(-0.67, 0., 0.74), cell);
            }
        }
    }
    if kit.has(Ads) {
        // на крышке багажника: читают сзади
        let lid = |x: f32, z: f32| [x, 0.92 + 0.0625 * (x + 1.98), z];
        let flat = |s: &mut Shape, [x, z]: [f32; 2], w: f32, cell: Cell| {
            let d = w * cell[3] / cell[2];
            sticker(s, [lid(x + d, z + w * 0.5), lid(x + d, z - w * 0.5), lid(x, z - w * 0.5), lid(x, z + w * 0.5)], Vec3::Z, cell);
        };
        flat(s, [-1.77, 0.32], 0.42, ad(3));
        flat(s, [-1.76, -0.42], 0.17, badge(4 + kit[Brand] as usize % 4));
    }
}

fn banner(kit: &Kit) -> Cell {
    [[300., 1986., 4., 4.], [0., 1984., 1024., 64.], [1024., 1984., 1024., 64.], RIDE][kit[Banner] as usize - 1]
}

/// Короткий капот и высокий пояс: свои точки крепления у оптики, воздухозаборника и наклеек.
fn utility_trim(s: &mut Shape, mut doors: Option<&mut Doors>, kit: &Kit) {
    let f = kit.body.profile();
    let cab = kit.body.cab().x;
    let ad = |i: usize| sponsor((kit[Brand] as usize + i * 5) % 12);
    for k in [1., -1.] {
        if kit.has(Lashes) {
            let (h, z) = kit.body.headlight();
            let w = if kit.body == Body::Gazelle { 0.18 } else { 0.134 };
            let face = |x| [[x, h + 0.134, (z - w) * k], [x, h + 0.134, (z + w) * k], [x, h + 0.086, (z + w) * k], [x, h + 0.014, (z - w) * k]];
            hexa(s, face(NOSE), face(NOSE + 0.079), BODY);
        }
        if kit.has(Fso) {
            let h = kit.strobe_height();
            brick(s, [2.03, 2.058], [h - 0.026, h + 0.026], [k * 0.16, k * 0.28], if k > 0. { shiny(0.04, 0.12, 0.7) } else { RED });
        }
        let put = |s: &mut Shape, x, h, width: f32, cell: Cell| {
            let (w, r) = (width * k * 0.5, width * cell[3] / cell[2] * 0.5);
            let to = |d, y| [x + d, h + y, k * 0.814];
            sticker(s, [to(w, r), to(-w, r), to(-w, -r), to(w, -r)], Vec3::Y * k, cell);
        };
        if kit.has(Ads) {
            put(s, -1.12, f.belt - 0.21, 0.42, ad(0));
            if kit[Ads] > 1 {
                for (i, h) in [0.68, 0.565, 0.45].into_iter().enumerate() {
                    put(s, -0.596, h, 0.29, ad(4 + i));
                }
            }
        }
        let door = doors.as_deref_mut().map_or(&mut *s, |d| &mut d[(k < 0.) as usize].panel);
        let h = (f.belt + f.sill) * 0.5;
        if kit.has(Number) {
            put(door, cab + 0.14, h, 0.34, badge(kit[Number] as usize - 1));
        }
        if kit.has(Ads) {
            put(door, cab + 0.49, h + 0.087, 0.264, ad(1));
            if kit[Ads] > 1 {
                put(door, cab + 0.49, h - 0.009, 0.264, ad(2));
                put(door, cab + 0.49, h - 0.105, 0.264, ad(3));
            }
        }
        if kit.has(Away) {
            let to = |d, t| f.side(cab + 0.018 + k * d, t, k);
            sticker(door, [to(0.246, 0.31), to(-0.246, 0.31), to(-0.246, 0.17), to(0.246, 0.17)], Vec3::Y * k, AWAY);
        }
    }
    if kit.has(Hood) {
        // У бескапотного УАЗа карбоновая панель и забор воздуха над лобовым.
        let hood = |t: f32, z: f32| if kit.body == Body::Bukhanka { [1.61 - 0.54 * t, kit.body.roof(), z] } else { f.hood_at(0.05 + 0.88 * t, z) };
        if kit[Hood] != 2 {
            sticker(s, [hood(1., -0.578), hood(1., 0.578), hood(0., 0.578), hood(0., -0.578)], Vec3::Z, CARBON);
        }
        if kit[Hood] > 1 {
            let v = |t, z, raise| {
                let [x, h, z] = hood(t, z);
                [x, h + raise, z]
            };
            let cut = |t, w: f32, h| [v(t, -w, 0.), v(t, w, 0.), v(t, w * 0.88, h), v(t, -w * 0.88, h)];
            hexa(s, cut(0.24, 0.214, 0.093), cut(0.86, 0.24, 0.016), BODY);
            let [x, h, _] = hood(0.24, 0.);
            brick(s, [x, x + 0.012], [h + 0.016, h + 0.074], [-0.168, 0.168], RUBBER);
        }
    }
    let glass = |front, high, low, left, right| [f.pane(front, high, left), f.pane(front, high, right), f.pane(front, low, right), f.pane(front, low, left)];
    if kit.has(Banner) {
        let w = f.width - 0.072;
        sticker(s, glass(true, 0.895, 0.722, -w, w), Vec3::X, banner(kit));
    }
    if kit.has(Louvers) {
        for i in 0..6 {
            let [x, h, _] = f.pane(false, 0.15 + 0.137 * i as f32, 0.);
            let w = f.width - 0.04;
            beam(s, [[x + 0.006, h], [x, h + 0.026], [x - 0.095, h + 0.01], [x - 0.09, h - 0.009]], [-w, w], RUBBER);
        }
    } else if kit.has(Back) {
        for (bit, cell, lo, hi, w) in [(1, GAVE, 0.675, 0.835, 0.52), (2, DOLBIT, 0.2, 0.54, 0.285)] {
            if kit[Back] & bit != 0 {
                sticker(s, glass(false, hi, lo, w, -w), Vec3::NEG_X, cell);
            }
        }
    }
}

fn front(s: &mut Shape, kit: &Kit) {
    if kit.has(Lip) {
        // юбка бампера лентой вокруг носа, под ней — полка
        let ring = [[1.62, 0.8], [1.92, 0.81], [2.1, 0.68], [2.1, -0.68], [1.92, -0.81], [1.62, -0.8]];
        for w in ring.windows(2) {
            let face = |[x, z]: [f32; 2]| [[x - 0.03, 0.36, z * 0.97], [x, 0.36, z], [x + 0.02, 0.16, z * 1.01], [x - 0.03, 0.16, z * 0.97]];
            hexa(s, face(w[0]), face(w[1]), BODY);
        }
        brick(s, [2.09, 2.122], [0.185, 0.335], [-0.52, 0.52], RUBBER);
        // интеркулер в окне бампера
        brick(s, [2.1, 2.13], [0.205, 0.315], [-0.4, 0.4], shiny(0.34, 0.35, 0.37));
        for i in 0..4 {
            let h = 0.222 + i as f32 * 0.024;
            brick(s, [2.128, 2.133], [h, h + 0.009], [-0.38, 0.38], RUBBER);
        }
        for k in [1., -1.] {
            for shelf in [[[2.0, 0.], [2.0, 0.86], [2.2, 0.7], [2.2, 0.]], [[1.62, 0.6], [1.62, 0.86], [2.0, 0.86], [2.0, 0.6]]] {
                hexa(s, shelf.map(|[x, z]| [x, 0.16, z * k]), shelf.map(|[x, z]| [x, 0.138, z * k]), BLACK);
            }
            rod(s, [2.0, 0.37, 0.56 * k], [2.17, 0.16, 0.6 * k], 0.007, STEEL);
        }
    }
    if kit.body != Body::Zhiguli { return; }
    if kit.has(Lashes) {
        for k in [1., -1.] {
            let face = |x: f32| [[x, 0.812, 0.3 * k], [x, 0.812, 0.775 * k], [x, 0.742, 0.775 * k], [x, 0.688, 0.3 * k]];
            hexa(s, face(NOSE - 0.02), face(NOSE + 0.05), BODY);
        }
    }
    if kit.has(Fso) {
        for k in [1., -1.] {
            brick(s, [NOSE, 2.03], [0.575, 0.625], [0.22 * k - 0.06, 0.22 * k + 0.06], if k > 0. { shiny(0.04, 0.12, 0.7) } else { shiny(0.7, 0.03, 0.02) });
        }
    }
    // капот: от решётки до стекла чуть поднимается
    let hood = |x: f32, z: f32| [x, 0.86 + (1.95 - x) * 0.0826, z];
    if matches!(kit[Hood], 1 | 3) {
        let sheet = [hood(1.93, 0.71), hood(1.93, -0.71), hood(0.88, -0.71), hood(0.88, 0.71)];
        let [x, y, w, h] = CARBON;
        let uv = [Vec2::new(x, y), Vec2::new(x, y + h), Vec2::new(x + w, y + h), Vec2::new(x + w, y)];
        s.skin(sheet.map(|p| at(p) + Vec3::Z * 0.07), uv, Vec3::Z, Vec3::splat(0.9), mark::CAR);
        // замки
        for z in [0.52, -0.52] {
            let [x, h, z] = hood(1.82, z);
            turned(s, [x, h, z], [x, h + 1., z], &[[0.026, 0.], [0.026, 0.012], [0.01, 0.016], [0.01, 0.03], [0., 0.032]], 10, STEEL, 0.08);
        }
    }
    if kit[Hood] > 1 {
        // ноздря: рот к носу
        let lay = |x: f32, z: f32, up: f32| {
            let [x, h, z] = hood(x, z);
            [x, h + up, z]
        };
        hexa(s, [lay(1.5, 0.2, 0.), lay(1.5, -0.2, 0.), lay(0.98, -0.24, 0.), lay(0.98, 0.24, 0.)], [lay(1.46, 0.17, 0.085), lay(1.46, -0.17, 0.085), lay(1.02, -0.2, 0.012), lay(1.02, 0.2, 0.012)], BODY);
        let [a, b] = [lay(1.485, 0., 0.018), lay(1.465, 0., 0.07)];
        hexa(s, [[a[0], a[1], 0.165], [a[0], a[1], -0.165], [b[0], b[1], -0.15], [b[0], b[1], 0.15]], [[a[0] + 0.012, a[1], 0.165], [a[0] + 0.012, a[1], -0.165], [b[0] + 0.012, b[1], -0.15], [b[0] + 0.012, b[1], 0.15]], RUBBER);
    }
    if kit.has(Banner) {
        // верх лобового: та же плоскость, что у стекла в `shell`
        let up = |h: f32| (h - 0.955) / 0.415;
        let pane = |h: f32, k: f32| [f32::lerp(0.8, 0.22, up(h)), h, k * (f32::lerp(0.735, 0.59, up(h)) - 0.066)];
        let (low, high) = (1.243, 1.325);
        let v = [pane(high, -1.), pane(high, 1.), pane(low, 1.), pane(low, -1.)];
        // без надписи — пустое место полосы
        let cell = banner(kit);
        sticker(s, v, Vec3::new(0.58, 0., 0.81), cell);
    }
}

fn sides(s: &mut Shape, kit: &Kit) {
    let width = |h: f32| if kit.body == Body::Zhiguli { wide(h.max(0.22)) } else { 0.808 };
    for k in [1., -1.] {
        if kit.has(Skirt) {
            // всё ниже двери: ей открываться
            let cut = |x: f32, out: f32| [[x, 0.222, 0.74 * k], [x, 0.222, (0.815 + out) * k], [x, 0.14, (0.835 + out) * k], [x, 0.14, 0.74 * k]];
            hexa(s, cut(-0.8, 0.02), cut(0.8, 0.), BODY);
            let cut = |x: f32| [[x, 0.142, 0.74 * k], [x, 0.142, 0.868 * k], [x, 0.126, 0.868 * k], [x, 0.126, 0.74 * k]];
            hexa(s, cut(-0.8), cut(0.8), BLACK);
        }
        if !kit.has(Flares) {
            continue;
        }
        let Stuff(uv, c, m) = if kit[Flares] == 1 { BODY } else { RUBBER };
        for x in [1.21, -1.21] {
            let (from, n) = (s.len(), 16);
            // сечение: от борта наружу и внутрь арки
            let cut = |i: usize| {
                let a = (-9. + 198. * i as f32 / n as f32).to_radians();
                [(0.478, 0.), (0.462, 0.045), (0.418, 0.088), (0.392, 0.09), (0.383, 0.)].map(|(r, out)| {
                    let h = RIM + r * a.sin();
                    at([x + r * a.cos(), h, k * (width(h) - 0.004 + out)])
                })
            };
            for i in 0..n {
                let (p, q) = (cut(i), cut(i + 1));
                let core = (p[0] + q[4]) * 0.5;
                for j in 0..4 {
                    let v = [p[j], q[j], q[j + 1], p[j + 1]];
                    s.skin(v, [uv; 4], v.iter().sum::<Vec3>() * 0.25 - core, c, m);
                }
            }
            s.outline(from, 0.13);
            for i in 0..5 {
                let a = (18. + 36. * i as f32).to_radians();
                let h = RIM + 0.447 * a.sin();
                ball(s, [x + 0.447 * a.cos(), h, k * (width(h) + 0.056)], 0.011, STEEL, 0.);
            }
        }
    }
}

fn rear(s: &mut Shape, kit: &Kit) {
    let z = [-0.74, 0.74];
    let wing = s.len();
    match kit[Wing] {
        1 => beam(s, [[-1.76, 0.93], [-1.92, 0.955], [-2.08, 1.02], [-2.03, 0.87]], z, BODY),
        2 => {
            beam(s, [[-1.8, 1.085], [-2.04, 1.105], [-2.06, 1.08], [-1.8, 1.06]], z, BODY);
            for k in [1., -1.] {
                hexa(s, [[-1.8, 0.92, 0.75 * k], [-2.0, 0.9, 0.75 * k], [-2.06, 1.1, 0.75 * k], [-1.8, 1.085, 0.75 * k]], [[-1.8, 0.92, 0.69 * k], [-2.0, 0.9, 0.69 * k], [-2.06, 1.1, 0.69 * k], [-1.8, 1.085, 0.69 * k]], BODY);
            }
            brick(s, [-2.066, -2.05], [1.082, 1.1], [-0.24, 0.24], RED);
        }
        kind @ (3 | 4) => {
            let foils: &[f32] = if kind == 3 { &[1.24] } else { &[1.16, 1.4] };
            for &h in foils {
                // профиль: толстый нос, хвост задран
                beam(s, [[-1.84, h], [-1.95, h + 0.012], [-2.16, h + 0.055], [-1.95, h - 0.02]], [-0.8, 0.8], shiny(0.07, 0.073, 0.08));
            }
            let top = foils[foils.len() - 1] + 0.1;
            for k in [1., -1.] {
                let plate = |z: f32| [[-1.8, foils[0] - 0.06, z * k], [-1.8, top - 0.06, z * k], [-2.2, top, z * k], [-2.2, foils[0] - 0.1, z * k]];
                hexa(s, plate(0.8), plate(0.818), BODY);
                let leg = |z: f32| [[-1.76, 0.92, z * k], [-1.9, 0.91, z * k], [-2.0, foils[0] + 0.01, z * k], [-1.9, foils[0] + 0.005, z * k]];
                hexa(s, leg(0.4), leg(0.418), shiny(0.3, 0.31, 0.33));
            }
        }
        _ => {}
    }
    if kit.body != Body::Zhiguli {
        // На хетчбэке и автобусах опоры стоят на задней кромке крыши.
        let f = kit.body.profile();
        s.turn(wing, at([f.rear[1] + 2.02, kit.body.roof() - 0.93, 0.]), 0.);
    } else if kit.has(Louvers) {
        let glass = |t: f32| [f32::lerp(-1.42, -0.96, t), f32::lerp(0.955, 1.37, t)];
        for i in 0..6 {
            let t = 0.16 + i as f32 * 0.135;
            let ([x, h], half) = (glass(t), f32::lerp(0.735, 0.59, t) - 0.07);
            beam(s, [[x, h + 0.01], [x - 0.012, h + 0.024], [x - 0.095, h + 0.012], [x - 0.09, h]], [-half, half], RUBBER);
        }
        for k in [1., -1.] {
            let ([a, b], [c, d]) = (glass(0.1), glass(0.9));
            rod(s, [a - 0.05, b + 0.01, 0.62 * k], [c - 0.05, d + 0.01, 0.5 * k], 0.012, RUBBER);
        }
    }
    if kit.has(Diffuser) {
        let (half, back, fins) = if kit[Diffuser] == 1 { (0.4, -2.14, 4) } else { (0.62, -2.24, 7) };
        beam(s, [[TAIL + 0.02, 0.36], [-2.09, 0.36], [-2.07, 0.24], [TAIL + 0.02, 0.24]], [-0.8, 0.8], BODY);
        beam(s, [[-1.66, 0.185], [back, 0.3], [back, 0.285], [-1.66, 0.165]], [-half, half], BLACK);
        for i in 0..fins {
            let z = -half + 2. * half * i as f32 / (fins - 1) as f32;
            beam(s, [[-1.72, 0.18], [back, 0.3], [back - 0.02, 0.15], [-1.74, 0.14]], [z - 0.007, z + 0.007], BLACK);
        }
        if kit[Diffuser] == 2 {
            brick(s, [-2.1, -2.085], [0.3, 0.345], [-0.045, 0.045], RED);
        }
    }
    let (dark, burnt) = (matte(0.006, 0.006, 0.007), shiny(0.12, 0.16, 0.42));
    // труба от `a` до `b`: у конца — цвета побежалости и чёрное нутро
    let tip = |s: &mut Shape, a: P, b: P, r: f32| {
        let long = Vec3::from(a).distance(Vec3::from(b));
        turned(s, a, b, &[[0., 0.], [r * 0.7, 0.], [r, 0.05], [r, long - 0.07]], 14, STEEL, 0.1);
        turned(s, a, b, &[[r, long - 0.07], [r * 1.05, long], [r * 0.86, long], [r * 0.8, long - 0.05]], 14, burnt, 0.1);
        turned(s, a, b, &[[r * 0.82, long - 0.04], [0., long - 0.04]], 14, dark, 0.);
    };
    match kit[Pipe] {
        1 => tip(s, [-1.8, 0.235, -0.51], [-2.27, 0.285, -0.51], 0.072),
        2 => {
            for z in [0.62, 0.51, -0.51, -0.62] {
                tip(s, [-1.85, 0.25, z], [-2.2, 0.26, z], 0.045);
            }
        }
        3 => {
            for z in [-0.42, -0.54] {
                rod(s, [-1.8, 0.24, z], [-2.24, 0.27, z], 0.03, STEEL);
                ball(s, [-2.24, 0.27, z], 0.031, STEEL, 0.1);
                let top = kit.body.roof() + if z > -0.5 { 0.195 } else { 0.035 };
                tip(s, [-2.24, 0.27, z], [-2.52, top, z], 0.03);
            }
        }
        _ => {}
    }
    if kit.has(Strap) {
        let z = [0.55, 0.61];
        beam(s, [[-2.12, 0.42], [-2.15, 0.41], [-2.2, 0.27], [-2.185, 0.27]], z, RED);
        beam(s, [[-2.185, 0.27], [-2.2, 0.27], [-2.14, 0.17], [-2.13, 0.18]], z, RED);
    }
}

/// Мигалка: ведёрко на магните или люстра во всю крышу.
fn siren(s: &mut Shape, bucket: bool) {
    let (blue, red) = (shiny(0.02, 0.1, 0.75), shiny(0.75, 0.03, 0.02));
    if bucket {
        turned(s, [-0.32, 1.428, 0.3], [-0.32, 2., 0.3], &[[0., 0.], [0.085, 0.], [0.085, 0.025], [0.07, 0.03]], 14, BLACK, 0.12);
        turned(s, [-0.32, 1.428, 0.3], [-0.32, 2., 0.3], &[[0.07, 0.03], [0.06, 0.13], [0.045, 0.155], [0., 0.165]], 14, blue, 0.12);
        return;
    }
    for z in [0.36, -0.36] {
        brick(s, [-0.36, -0.24], [1.42, 1.465], [z - 0.03, z + 0.03], BLACK);
    }
    brick(s, [-0.38, -0.22], [1.462, 1.485], [-0.52, 0.52], BLACK);
    let dome = |s: &mut Shape, a: f32, b: f32, c: Stuff| beam(s, [[-0.37, 1.485], [-0.35, 1.57], [-0.25, 1.57], [-0.23, 1.485]], [a, b], c);
    dome(s, 0.14, 0.51, blue);
    dome(s, -0.51, -0.14, red);
    dome(s, -0.13, 0.13, shiny(0.62, 0.62, 0.6));
}

/// Багажник на крыше и что на нём.
fn luggage(s: &mut Shape, kind: u8) {
    let (x0, x1, floor) = (-0.86, 0.1, 1.5);
    for z in [0.5, -0.5] {
        rod(s, [x0, floor, z], [x1, floor, z], 0.012, STEEL);
        rod(s, [x0, floor + 0.07, z], [x1, floor + 0.07, z], 0.009, STEEL);
        for x in [x0, -0.38, x1] {
            rod(s, [x, 1.4, z * 1.08], [x, floor + 0.07, z], 0.011, STEEL);
        }
    }
    for i in 0..6 {
        let x = f32::lerp(x0, x1, i as f32 / 5.);
        rod(s, [x, floor, -0.5], [x, floor, 0.5], 0.01, STEEL);
    }
    for x in [x0, x1] {
        rod(s, [x, floor + 0.07, -0.5], [x, floor + 0.07, 0.5], 0.009, STEEL);
    }
    let h = floor + 0.012;
    let rope = matte(0.42, 0.33, 0.18);
    match kind {
        1 => {
            // чемоданы стопкой и ковёр
            for (x, y, z, c) in [([-0.8, -0.2], [h, h + 0.17], [-0.42, 0.12], matte(0.2, 0.085, 0.035)), ([-0.72, -0.24], [h + 0.172, h + 0.3], [-0.36, 0.06], matte(0.06, 0.12, 0.1))] {
                brick(s, x, y, z, c);
                for at in [0.22, 0.78] {
                    let x = f32::lerp(x[0], x[1], at);
                    brick(s, [x - 0.018, x + 0.018], [y[0] - 0.002, y[1] + 0.004], [z[0] - 0.004, z[1] + 0.004], matte(0.45, 0.3, 0.12));
                }
            }
            brick(s, [-0.12, 0.06], [h, h + 0.2], [-0.4, 0.05], matte(0.32, 0.05, 0.04));
            let roll = |r: f32, a: f32, b: f32, c: Stuff, s: &mut Shape| turned(s, [-0.98, h + 0.1, 0.3], [1., h + 0.1, 0.3], &[[0., a], [r, a], [r, b], [0., b]], 14, c, 0.12);
            roll(0.1, 0., 1.2, matte(0.36, 0.03, 0.035), s);
            for x in [0.05, 0.3, 0.84, 1.09] {
                roll(0.103, x, x + 0.05, matte(0.62, 0.42, 0.14), s);
            }
        }
        2 => {
            // две стопкой, третья привалена к ним лицом назад
            for (x, y, tilt) in [(0., h, 0.), (0., h + 0.19, 0.), (-0.62, h + 0.17, -0.75)] {
                let z = -0.14;
                let b = [x + tilt, y + 1., z];
                turned(s, [x, y, z], b, &[[0.16, 0.], [0.29, 0.], [0.31, 0.04], [0.31, 0.14], [0.29, 0.18], [0.17, 0.18]], 18, RUBBER, 0.14);
                turned(s, [x, y, z], b, &[[0.18, 0.02], [0.18, 0.165], [0.1, 0.1], [0.05, 0.13], [0., 0.13]], 14, STEEL, 0.1);
            }
            brick(s, [-0.12, 0.04], [h, h + 0.3], [0.2, 0.44], matte(0.09, 0.13, 0.05));
            brick(s, [-0.06, -0.02], [h + 0.3, h + 0.335], [0.24, 0.3], RUBBER);
        }
        _ => {
            // холодильник лёжа, дверцей вбок
            brick(s, [-1.0, 0.2], [h, h + 0.4], [-0.3, 0.3], shiny(0.72, 0.72, 0.68));
            brick(s, [-0.665, -0.655], [h - 0.002, h + 0.404], [-0.304, 0.304], RUBBER);
            brick(s, [-0.58, -0.3], [h + 0.31, h + 0.345], [-0.33, -0.3], STEEL);
            brick(s, [-0.94, -0.76], [h + 0.27, h + 0.34], [-0.31, -0.3], RED);
        }
    }
    let top = [0.31, 0.38, 0.42][kind as usize - 1] + h;
    for x in [-0.6, -0.16] {
        for (a, b) in [([-0.5, floor], [-0.3, top]), ([-0.3, top], [0.3, top]), ([0.3, top], [0.5, floor])] {
            rod(s, [x, a[1], a[0]], [x, b[1], b[0]], 0.007, rope);
        }
    }
}

// ---------------------------------------------------------------- колесо

/// Диски `rims` в растянутой резине: ось вдоль y, середина в нуле, лицо с обеих сторон — одно на все четыре.
pub fn wheel(kit: &Kit) -> Shape {
    const METALS: [Stuff; 6] = [STEEL, shiny(0.66, 0.4, 0.09), shiny(0.3, 0.15, 0.06), shiny(0.8, 0.8, 0.76), shiny(0.05, 0.053, 0.06), shiny(0.55, 0.03, 0.03)];
    if !kit.has(Rims) {
        return zhiguli_car::wheel();
    }
    let mut s = Shape::new(CAR_LEAF);
    let mut lathe = |profile: &[[f32; 2]], sides: usize, stuff: Stuff, ink: f32| turned(&mut s, [0.; 3], [0., 0., 1.], profile, sides, stuff, ink);
    // резина уже диска: бок завален
    lathe(&[[0.236, -0.104], [0.262, -0.106], [0.304, -0.088], [RIM, -0.07], [RIM, 0.07], [0.304, 0.088], [0.262, 0.106], [0.236, 0.104]], 28, RUBBER, 0.2);
    let metal = METALS[kit[Metal] as usize];
    // полка полированная, глубина чёрная
    let depth = 0.03;
    lathe(&[[0.206, -depth], [0.226, -0.112], [0.24, -0.112], [0.24, 0.112], [0.226, 0.112], [0.206, depth]], 28, STEEL, 0.);
    lathe(&[[0., -depth], [0.207, -depth], [0.207, depth], [0., depth]], 28, matte(0.012, 0.012, 0.014), 0.);
    let kind = kit[Rims];
    let nut = if kind == 2 || kind == 4 { shiny(0.6, 0.38, 0.08) } else { RED };
    let hub = [0.075, 0.07, 0.062, 0.05, 0.085][kind as usize - 1];
    lathe(&[[0., -hub - 0.012], [0.028, -hub - 0.01], [0.034, -hub], [0.034, hub], [0.028, hub + 0.01], [0., hub + 0.012]], 12, nut, 0.08);
    if kind == 5 {
        // турбофан: колпак с лопатками
        lathe(&[[0.05, -0.088], [0.2, -0.066], [0.2, 0.066], [0.05, 0.088]], 28, metal, 0.1);
    }
    // луч: от `r0` к `r1`, со сдвигом по кругу `twist`; ширина и лицевая плоскость на концах
    let mut spoke = |a: f32, twist: f32, r: [f32; 2], w: [f32; 2], y: [f32; 2], thick: f32, Stuff(uv, c, m): Stuff| {
        let from = s.len();
        for k in [1., -1.] {
            let v = |i: usize, side: f32, up: f32| {
                let (dir, across) = (Vec2::from_angle(a + twist * i as f32), Vec2::from_angle(a + twist * 0.5 + FRAC_PI_2));
                let p = dir * r[i] + across * w[i] * 0.5 * side;
                Vec3::new(p.x, (y[i] - up) * k, p.y) * U
            };
            let mid = (v(0, 0., thick * 0.5) + v(1, 0., thick * 0.5)) * 0.5;
            let (p, q) = ([v(0, -1., 0.), v(0, 1., 0.), v(1, 1., 0.), v(1, -1., 0.)], [v(0, -1., thick), v(0, 1., thick), v(1, 1., thick), v(1, -1., thick)]);
            s.skin(p, [uv; 4], Vec3::Y * k, c, m);
            for i in [1, 3] {
                let j = (i + 1) % 4;
                let f = [p[i], p[j], q[j], q[i]];
                s.skin(f, [uv; 4], f.iter().sum::<Vec3>() * 0.25 - mid, c, m);
            }
        }
        s.outline(from, 0.07);
    };
    let turn = |i: usize, n: usize| i as f32 / n as f32 * 2. * PI;
    match kind {
        1 => (0..8).for_each(|i| spoke(turn(i, 8), 0., [0.028, 0.212], [0.036, 0.05], [0.075, 0.052], 0.035, metal)),
        2 => (0..14).for_each(|i| {
            for twist in [0.34, -0.34] {
                spoke(turn(i, 14), twist, [0.04, 0.214], [0.013, 0.012], [0.07, 0.062], 0.02, metal);
            }
        }),
        3 => (0..6).for_each(|i| spoke(turn(i, 6), 0., [0.028, 0.212], [0.034, 0.078], [0.062, 0.074], 0.04, metal)),
        4 => (0..5).for_each(|i| spoke(turn(i, 5), 0., [0.02, 0.208], [0.07, 0.062], [0.05, 0.036], 0.02, metal)),
        _ => (0..12).for_each(|i| spoke(turn(i, 12), 0.25, [0.06, 0.196], [0.008, 0.02], [0.092, 0.074], 0.02, BLACK)),
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каждая деталь бывает во всех видах, но не на каждой машине; одно число — одна и та же машина.
    #[test]
    fn zhiguli_kits_cover_every_part() {
        for model in Body::ALL {
            check_parts(model);
        }
    }

    fn check_parts(model: Body) {
        let kits: Vec<Kit> = (0..4000).map(|n| Kit::roll(model.with_seed(n))).collect();
        assert!(kits.iter().all(|kit| kit.body == model));
        for (i, (name, kinds, _)) in PARTS.iter().enumerate() {
            for kind in 1..=*kinds {
                assert!(kits.iter().any(|k| k.parts[i] == kind), "{name}{kind} не выпадает");
            }
            assert!(*name == "brand" || kits.iter().any(|k| k.parts[i] == 0), "{name} — на каждой машине");
        }
        assert_eq!(Kit::roll(777), Kit::roll(777));
        // с мигалкой — без наклеек
        assert!(kits.iter().filter(|k| k[Roof] > 3).all(|k| [Banner, Number, Ads, Away, Back].iter().all(|p| !k.has(*p))));
        let full = Kit::parse("wing4 roof9 lip");
        assert_eq!([full[Wing], full[Roof], full[Lip], full[Rims]], [4, 5, 1, 0]);
    }

    #[test]
    fn zhiguli_shell_with_every_attachment_fits_each_body() {
        for body in Body::ALL {
            let mut kit = Kit { body, ..Kit::default() };
            for (i, &(_, kinds, _)) in PARTS.iter().enumerate() {
                kit.parts[i] = kinds;
            }
            for roof in 0..=5 {
                kit.parts[Roof as usize] = roof;
                let mut doors = zhiguli_car::Door::pair();
                let [shell, glass] = zhiguli_car::shell(Some(&mut doors), &kit.official());
                let cabin = zhiguli_car::cabin(Some(&mut doors), body);
                let [left, right] = doors;
                for shape in [shell, glass, cabin, left.panel, left.glass, right.panel, right.glass] {
                    assert!(shape.len() > 0);
                    assert!(shape.faces().flatten().all(|p| p.is_finite() && p.z > 0. && p.z < (body.roof() + 0.65) * U), "{body:?}, roof {roof}");
                }
                if let Some(([_, h, _], _)) = kit.beacon(1.) {
                    assert!(h > body.roof() && h < body.roof() + 0.17);
                }
            }
        }
    }

    /// С водительской двери ничего не остаётся на кузове: иначе наклейка повисла бы в проёме.
    #[test]
    fn zhiguli_door_takes_its_stickers() {
        for model in Body::ALL {
            let kit = Kit { body: model, ..Kit::parse("number1 ads2 skirt flares away back3") };
            check_doors(kit);
        }
    }

    fn check_doors(kit: Kit) {
        let (mut whole, mut body, mut door) = (Shape::new(CAR_LEAF), Shape::new(CAR_LEAF), zhiguli_car::Door::pair());
        dress(&mut whole, None, &kit);
        dress(&mut body, Some(&mut door), &kit);
        assert!(door.iter().all(|d| d.panel.len() > 0) && body.len() + door.iter().map(|d| d.panel.len()).sum::<usize>() == whole.len());
    }
}
