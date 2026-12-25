//! Лепные чушпаны: сетки, краска и движения делает `tools/cast` (в игру их кладёт `tools/cast-game.mjs`),
//! здесь — шапка на голову, поза из запечённых кадров и материал; кости гнёт видеокарта (`space.wesl`, `CLAY`).
use std::f32::consts::PI;

use bevy::{
    asset::{RenderAssetUsages, embedded_path},
    camera::{primitives::Aabb, visibility::NoAutoAabb},
    mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, ColorWrites, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureFormat},
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline},
};

use crate::{common::Weapon, space::Light};

pub mod doll;

/// Движения в том порядке, в каком их кладёт `cast-game.mjs`.
pub const IDLE: usize = 0;
pub const RUN: usize = 1;
pub const SIT: usize = 2;
pub const SNEAK: usize = 3;
pub const PUSH: usize = 4;
pub const JUMP: usize = 5;
pub const AIM: usize = 6;
/// Плечо правой и левой лапы, следом локоть и кисть: порядок костей — из `skeleton` в `tools/cast/kit.mjs`.
const ARMS: [usize; 2] = [6, 22];
/// Хват перед глазами, правая и левая: правая на рукояти, как в `AIM`, левая обнимает ствол снизу. Предплечье продолжает кисть и
/// гнётся в запястье не больше `BEND`: сломанной лапы не бывает. Подобран на всех двенадцати сразу; единицы — лепные.
const HOLD: [Hold; 2] = [
    Hold { turn: [0.; 3], shift: Vec3::new(0., 0., -0.27), twist: 0., shoulder: [Vec3::new(8., -9., 1.), Vec3::new(7., -14., 1.)] },
    Hold { turn: [-0.35, 0.5, 0.5], shift: Vec3::new(-0.44, -1.56, -1.26), twist: -0.6, shoulder: [Vec3::new(-6., -11., 1.), Vec3::new(-5., -12., 2.)] },
];
const BEND: f32 = 0.35;
/// Дальше от ствола левая со стороны не тянется: за новым магазином — к животу, а не за край экрана.
const REACH: f32 = 4.5;
/// Сдвиг от позы AIM в осях оружия. Левой обхватываем рукоять снизу или держим цевьё перед магазином.
fn seat(gun: Weapon, arm: usize, wrist: Vec3) -> (Vec3, Quat) {
    if arm == ARMS[0] {
        (Vec3::new(0.14, -0.18, -0.53), Quat::from_rotation_x(-0.09))
    } else if matches!(gun, Weapon::Pistol | Weapon::Knife) {
        let to = Vec3::new((wrist.x - 0.38).max(-1.96), -0.58, -1.59);
        (to - wrist, Quat::from_euler(EulerRot::ZXY, -0.25, 0.21, 0.18))
    } else {
        // У коротколапых в AIM локоть не даёт запястью дотянуться до ствола.
        let to = Vec3::new((wrist.x - 0.32).max(-1.92), 4.98, (wrist.z - 0.71).clamp(-0.82, -0.55));
        (to - wrist, Quat::from_euler(EulerRot::ZXY, -0.16, 0.13, 0.14))
    }
}
/// Мах левой на бегу, сзади и спереди: где запястье, куда пальцы и куда большой. В осях глаза: x вправо, y вверх, вперёд — −z.
const SWING: [[Vec3; 3]; 2] = [
    [Vec3::new(-5.2, -5.6, -7.), Vec3::new(0.15, 0., -0.97), Vec3::new(0.1, 1., 0.1)],
    [Vec3::new(-3.6, -3.6, -9.), Vec3::new(0.3, 0.6, -0.7), Vec3::new(0.3, 0.7, 0.6)],
];
/// Левая, пока в правой нож: так же, как в `SWING`. Раскрыта перед собой, как в CS; `OPEN` — сколько от кулака осталось.
const GUARD: [Vec3; 3] = [Vec3::new(-5.8, -5.6, -12.), Vec3::new(0.6, 0.45, -0.65), Vec3::new(0.7, 0.1, 0.7)];
const OPEN: f32 = 0.2;
/// Трюк со стволом (`minigames::tricks`): чем лапы и ствол отличаются от обычной стойки.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Trick {
    /// Всё вместе в осях глаза: вправо, вверх, назад; рыскание, задир, завал.
    pub at: Vec3,
    pub turn: Vec3,
    /// Левая в осях ствола: сдвиг кисти, доворот ладони к стволу сбоку, 0..1 — отпустила.
    pub palm: Vec3,
    pub curl: f32,
    pub free: f32,
    /// Ствол сам по себе, без лап: сдвиг и обороты (вокруг верха, на пальце, вокруг себя).
    pub air: Vec3,
    pub spin: Vec3,
    /// Затвор назад; магазин — сдвиг и наклон.
    pub bolt: f32,
    pub mag: Vec4,
}
impl Trick {
    pub fn lerp(self, b: Self, k: f32) -> Self {
        Trick {
            at: self.at.lerp(b.at, k),
            turn: self.turn.lerp(b.turn, k),
            palm: self.palm.lerp(b.palm, k),
            curl: self.curl.lerp(b.curl, k),
            free: self.free.lerp(b.free, k),
            air: self.air.lerp(b.air, k),
            spin: self.spin.lerp(b.spin, k),
            bolt: self.bolt.lerp(b.bolt, k),
            mag: self.mag.lerp(b.mag, k),
        }
    }
}
/// Что делают лапы на пистолете, 0..1: нажат ли спуск, бежит ли — тогда пистолет в одной правой,
/// а левая машет; `swing` — мах: −1 сзади, 1 спереди; `ads` — насколько вскинут к глазу.
#[derive(Clone, Copy, Default)]
pub struct Hands {
    pub weapon: Option<Weapon>,
    pub pull: f32,
    pub run: f32,
    pub swing: f32,
    pub ads: f32,
    pub trick: Trick,
}
/// Середина рукояти пистолета в его осях: её обхватывает кулак, а за рулём на её месте — обод.
const HANDLE: Vec3 = Vec3::new(0., -0.17, -0.61);
/// Чушпан за рулём, всё в его осях (вперёд — y, вверх — z): правая и левая кисть — где обод и как повёрнут кулак (z — вдоль обода,
/// y — от водителя), наклон туловища, поворот головы, насколько ветер прижал уши (0..1).
pub struct Drive {
    pub hands: [(Vec3, Quat); 2],
    pub lean: Quat,
    pub look: Quat,
    pub wind: f32,
}
struct Hold {
    /// Доворот кисти и сдвиг запястья от `AIM`, в осях пистолета; скрутка предплечья.
    turn: [f32; 3],
    shift: Vec3,
    twist: f32,
    /// Где плечо в осях глаза, на месте и на бегу: за краем экрана.
    shoulder: [Vec3; 2],
}
/// Костей не больше стольких: столько места в шейдере.
const BONES: usize = 64;
/// Точек на единицу мира в готовой сетке: так влезает и самая высокая шапка.
const GRAIN: f32 = 1000.;

struct Bone {
    up: usize,
    /// Растёт на ухе: под шапкой отогнётся вместе с ним.
    ear: bool,
    rest: Vec3,
}

struct Clip {
    first: usize,
    len: usize,
    fps: f32,
    looped: bool,
}

/// Как шапка сидит на этой голове: поворот, место от кости головы, растяжка; что под ней — примято (`room`), уши отогнуты.
struct Seat {
    q: Quat,
    at: Vec3,
    fit: Vec3,
    room: Vec4,
    ears: bool,
    folds: Vec<(usize, Quat, Vec3)>,
}

/// Чушпан или шапка, как их выгрузил `cast-game.mjs`.
pub struct Model {
    grain: f32,
    /// Место и открытость, нормаль, цвет и прядь, (контур, блеск, без света, шерсть), кости, веса.
    pos: Vec<[i16; 4]>,
    nor: Vec<[i8; 4]>,
    color: Vec<[u8; 4]>,
    extra: Vec<[u8; 4]>,
    /// Цвет с закрытыми глазами: у всего, кроме глаз, он тот же.
    lid: Vec<[u8; 4]>,
    bone: Vec<[u8; 4]>,
    weight: Vec<[u8; 4]>,
    /// Во что вершина слипается издали.
    far: Vec<u32>,
    /// Треугольники: тело, то, чего под шапкой нет, стволы (они только в `guns.png`).
    index: [Vec<u32>; 3],
    head: usize,
    gun: usize,
    /// Сколько земли проходит за круг бегом и вприсядку.
    pub stride: [f32; 2],
    bones: Vec<Bone>,
    clips: Vec<Clip>,
    seats: Vec<Seat>,
    anim: Vec<i16>,
}

/// Поза на видеокарте: у кости два четырёхмерных вектора (двойной кватернион), потом сжатие и опора над землёй.
#[derive(ShaderType, Clone)]
pub struct Pose {
    bones: [Vec4; BONES * 2],
    squash: Vec4,
    /// Закрыты ли глаза, 0..1.
    pub lid: f32,
    /// Откат затвора вдоль ствола в лепных единицах.
    pub slide: f32,
    /// Индекс кватерниона оружия для посадки пальцев. У пистолета отрицательный, без оружия ноль.
    pub gun: i32,
    /// Левая лапа отпустила ствол, 0..1.
    pub free: f32,
    /// Магазин: сдвиг в осях ствола и наклон.
    pub mag: Vec4,
}

/// Рамка, из которой чушпан не вылезает ни в одной позе и шапке: по ней Bevy не рисует тех, кто за кадром
/// (сам он её не посчитает: места вершин лежат по-своему).
pub fn bounds() -> impl Bundle {
    (Aabb::from_min_max(LOW, HIGH), NoAutoAabb)
}
const LOW: Vec3 = Vec3::new(-30., -30., -8.);
const HIGH: Vec3 = Vec3::new(30., 30., 40.);

/// Моргает раз в две-четыре секунды, каждый раз не в такт.
pub fn blink(t: f32) -> f32 {
    let n = (t / 3.).floor();
    (((t - n * 3. - (n * 7.7).sin().abs() * 2.5) / 0.17).clamp(0., 1.) * PI).sin()
}

/// Что на шапке болтается (помпон, уши ушанки, дужка ведра): пружина отстаёт от головы, на бегу треплет.
#[derive(Clone, Default)]
pub struct Sway {
    head: Option<Vec3>,
    speed: Vec3,
    /// Кивок и наклон, их скорость.
    lag: Vec2,
    rush: Vec2,
    run: f32,
    beat: f32,
}

impl Sway {
    /// `head` — место головы, `spin` — как быстро чушпан разворачивается, `run` — доля бега.
    pub fn step(&mut self, head: Vec3, spin: f32, run: f32, dt: f32) {
        let dt = dt.clamp(0.001, 0.04);
        let v = (head - self.head.unwrap_or(head)) / dt;
        let a = ((v - self.speed) / dt).clamp(Vec3::splat(-260.), Vec3::splat(260.));
        let pull = Vec2::new(a.z * 0.16 + a.y * 0.12, spin.clamp(-9., 9.) * -5. - a.x * 0.16);
        self.rush += (pull - self.lag * Vec2::new(170., 150.) - self.rush * 8.) * dt;
        self.lag = (self.lag + self.rush * dt).clamp(Vec2::splat(-0.7), Vec2::splat(0.7));
        self.beat += dt * (3. + 14. * run);
        (self.head, self.speed, self.run) = (Some(head), v, run);
    }

    /// Поворот висячего на шапке `hat` у чушпана `who`; `side` — с какой оно стороны (числа — из `swing` в `tools/cast/hats`).
    pub fn swing(&self, hat: &str, who: &str, side: f32) -> Quat {
        let (d, run, beat) = (self.lag, self.run, (self.beat + side.max(0.) * 0.7).sin());
        let (pitch, roll) = match hat {
            "pom" => (d.x * 0.75 + 0.12 * run + beat * (0.02 + 0.09 * run), d.y * 0.8),
            "bucket" => (-d.x.abs() * 1.3 - run * (0.16 + 0.1 * beat), (d.y * 0.12).clamp(-0.06, 0.06)),
            "ush" => {
                // у щекастых ушанка и в покое чуть врозь
                let wide = match who {
                    "enot" => 0.36,
                    "lisa" => 0.34,
                    "blokha" => 0.3,
                    "krot" => 0.2,
                    _ => 0.,
                };
                let lift = (-d.x).max(0.) * if who == "mol" { 0.2 } else { 0.9 };
                let out = 0.05 + 0.18 * run + beat * (0.015 + 0.1 * run) + lift + wide - side * d.y * 0.35;
                (-0.3 * run + d.x * 0.25, -side * out.max(-0.04))
            }
            _ => (0., 0.),
        };
        Quat::from_rotation_x(pitch) * Quat::from_rotation_y(roll)
    }
}

impl Pose {
    /// Куда кость `b` унесла точку `p`.
    fn spot(&self, b: usize, p: Vec3) -> Vec3 {
        let (q, u) = (Quat::from_vec4(self.bones[b * 2]), self.bones[b * 2 + 1]);
        // место кости: 2 · u · q⁻¹
        q * p + (Quat::from_vec4(u * 2.) * q.inverse()).xyz()
    }
    /// Кость `b` повёрнута на `q` и сдвинута на `t`.
    fn set(&mut self, b: usize, q: Quat, t: Vec3) {
        self.bones[b * 2] = q.into();
        self.bones[b * 2 + 1] = Vec4::from(Quat::from_vec4(t.extend(0.)) * q) * 0.5;
    }
}

struct Reader(Vec<u8>, usize);
impl Reader {
    fn word(&mut self) -> [u8; 4] {
        self.1 += 4;
        self.0[self.1 - 4..self.1].try_into().unwrap()
    }
    fn int(&mut self) -> i32 {
        i32::from_le_bytes(self.word())
    }
    fn real(&mut self) -> f32 {
        f32::from_le_bytes(self.word())
    }
    fn vec3(&mut self) -> Vec3 {
        Vec3::from([(); 3].map(|_| self.real()))
    }
    fn vec4(&mut self) -> Vec4 {
        Vec4::from([(); 4].map(|_| self.real()))
    }
    /// Столбцы разностями, байты врозь: обратное `squeeze` из `cast-game.mjs`.
    fn columns(&mut self, rows: usize, wide: usize, size: usize) -> Vec<i32> {
        let mut out = vec![0; rows * wide];
        for c in 0..wide {
            let mut was = 0i32;
            for i in 0..rows {
                let d = (0..size).fold(0u32, |d, b| d | (self.0[self.1 + b * rows + i] as u32) << (8 * b));
                was = was.wrapping_add(d as i32);
                out[i * wide + c] = was;
            }
            self.1 += rows * size;
        }
        out
    }
    fn four<T>(&mut self, rows: usize, size: usize, to: impl Fn(i32) -> T) -> Vec<[T; 4]> {
        self.columns(rows, 4, size).chunks_exact(4).map(|c| [to(c[0]), to(c[1]), to(c[2]), to(c[3])]).collect()
    }
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Model {
    /// Из точек картинки RGBA: прозрачность не в счёт.
    pub fn new(pixels: &[u8]) -> Self {
        let mut r = Reader(pixels.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect(), 0);
        let [verts, body, bare, gun, bones, clips, seats, head, muzzle] = [(); 9].map(|_| r.int() as usize);
        let (grain, stride) = (r.real(), [r.real(), r.real()]);
        let bones: Vec<Bone> = (0..bones).map(|_| Bone { up: r.int().max(0) as usize, ear: r.int() > 0, rest: r.vec3() }).collect();
        let mut first = 0;
        let clips: Vec<Clip> = (0..clips)
            .map(|_| {
                let c = Clip { first, len: r.int() as usize, looped: r.int() > 0, fps: r.real() };
                first += c.len;
                c
            })
            .collect();
        let seats = (0..seats)
            .map(|_| {
                let (q, at, fit, room, ears, n) = (Quat::from_vec4(r.vec4()), r.vec3(), r.vec3(), r.vec4(), r.int() > 0, r.int() as usize);
                let folds: Vec<_> = [(); 2].map(|_| (r.int() as usize, Quat::from_vec4(r.vec4()), r.vec3())).into_iter().take(n).collect();
                Seat { q, at, fit, room, ears, folds }
            })
            .collect();
        let (pos, nor) = (r.four(verts, 2, |x| x as i16), r.four(verts, 1, |x| x as i8));
        let [color, extra] = [(); 2].map(|_| r.four(verts, 1, |x| x as u8));
        // разница с открытыми глазами: почти всюду ноль
        let lid = r.columns(verts, 3, 1).chunks_exact(3).zip(&color).map(|(d, c)| [0, 1, 2, 3].map(|k| c[k].wrapping_add(d.get(k).map_or(0, |&d| d as u8)))).collect();
        let [bone, weight] = [(); 2].map(|_| r.four(verts, 1, |x| x as u8));
        let far = r.columns(verts, 1, 4).into_iter().map(|x| x as u32).collect();
        let mut index: Vec<u32> = r.columns(body + bare + gun, 1, 4).into_iter().map(|x| x as u32).collect();
        let gun = index.split_off(body + bare);
        let bare = index.split_off(body);
        let anim = if first > 0 { r.columns(first, bones.len() * 7 + 3, 2).into_iter().map(|x| x as i16).collect() } else { vec![] };
        Model { grain, pos, nor, color, extra, lid, bone, weight, far, index: [index, bare, gun], head, gun: muzzle, stride, bones, clips, seats, anim }
    }

    /// Сетка целиком: чушпан, на нём шапка (номер в `HATS`), в лапах оружие (`guns.png`). Вблизи и издали.
    pub fn mesh(&self, hat: Option<(usize, &Model)>, weapon: Option<(Weapon, &Model)>) -> [Mesh; 2] {
        let head = self.bones[self.head].rest;
        let seat = hat.map(|(h, _)| &self.seats[h - 1]);
        let (mut pos, mut nor, mut color, mut extra, mut lid) = (vec![], self.nor.clone(), self.color.clone(), self.extra.clone(), self.lid.clone());
        let (mut bone, mut weight, mut far) = (self.bone.clone(), self.weight.clone(), self.far.clone());
        // Вспомогательные кости перьев не идут подряд с пальцами. Отмечаем всю ветку
        // каждой лапы, чтобы в шейдере и рукав, и маховые перья огибали магазин.
        if weapon.is_some() {
            let mut side = [0; BONES];
            for (b, mark) in side.iter_mut().enumerate().take(self.bones.len()) {
                if self.under(b, ARMS[0]) {
                    *mark = -1;
                } else if self.under(b, ARMS[1]) {
                    *mark = -2;
                }
            }
            for (n, b) in nor.iter_mut().zip(&bone) {
                let mark = side[b[0] as usize];
                if mark != 0 {
                    n[3] = mark;
                }
            }
        }
        let mut index = self.index[0].clone();
        let put = |p: Vec3, ao: i16| {
            let q = (p * GRAIN).round();
            [q.x as i16, q.y as i16, q.z as i16, ao]
        };
        let at = |v: usize| Vec3::new(self.pos[v][0] as f32, self.pos[v][1] as f32, self.pos[v][2] as f32) / self.grain;
        let ear = |v: usize| (0..4).filter(|&k| self.bones[self.bone[v][k] as usize].ear).map(|k| self.weight[v][k] as f32 / 255.).sum::<f32>();
        // что на голове выше края шапки — примято внутрь; `hid` — спрятано совсем
        let tuck = |s: &Seat, p: Vec3, w: f32, hid: f32| {
            let l = s.q.inverse() * (p - head - s.at) / s.fit;
            let (z, r) = (l.z.max(0.), s.room);
            let k = ((l.truncate().length() / r.x).powf(r.z) + (z / r.y).powf(r.z)).powf(1. / r.z);
            let mut g = if k > 1. { l.truncate().extend(z) / k + Vec3::Z * l.z.min(0.) } else { l };
            let mut w = ss(0.05, 0.5, w) * ss(-0.7, 0.05, l.z);
            if r.w > 0. {
                w *= ss(r.w + 1.4, r.w, l.z);
                g.z *= 1. - 0.65 * hid;
            }
            (g.x, g.y) = (g.x * (1. - 0.15 * hid), g.y * (1. - 0.15 * hid));
            head + s.at + s.q * (l.lerp(g, w.max(hid)) * s.fit)
        };
        let on_head = |v: usize, bone: &[u8; 4]| (0..4).filter(|&k| bone[k] as usize == self.head).map(|k| self.weight[v][k] as f32 / 255.).sum::<f32>();
        for v in 0..self.pos.len() {
            let mut p = at(v);
            if let Some(s) = seat {
                // уши — часть головы: торчать им больше нечем, отогнутые рисуются отдельно
                let hid = ss(0.02, 0.3, ear(v));
                for b in &mut bone[v] {
                    if self.bones[*b as usize].ear {
                        *b = self.head as u8;
                    }
                }
                p = tuck(s, p, on_head(v, &bone[v]), hid);
            }
            pos.push(put(p, self.pos[v][3]));
        }
        if let (Some(s), Some((_, hat))) = (seat, hat) {
            if s.ears {
                // те же уши ещё раз, уже отогнутые: кожа между ними и головой сквозь шапку не тянется
                let mut copy = vec![0u32; self.pos.len()];
                let torn = |v: usize| ss(0.4, 0.65, ear(v));
                for t in self.index[0].chunks_exact(3).filter(|t| t.iter().all(|&v| torn(v as usize) > 0.9)) {
                    for &v in t {
                        let v = v as usize;
                        if copy[v] == 0 {
                            copy[v] = pos.len() as u32;
                            pos.push(put(tuck(s, at(v), on_head(v, &self.bone[v]), 0.), self.pos[v][3]));
                            nor.push(self.nor[v]);
                            color.push(self.color[v]);
                            extra.push(self.extra[v]);
                            lid.push(self.lid[v]);
                            bone.push(self.bone[v]);
                            weight.push(self.weight[v]);
                        }
                        index.push(copy[v]);
                    }
                }
                far.extend((self.pos.len() as u32..).take(pos.len() - self.pos.len()));
                for (v, &c) in copy.iter().enumerate().filter(|c| *c.1 > 0) {
                    let to = copy[self.far[v] as usize];
                    far[c as usize] = if to > 0 { to } else { c };
                }
            }
            let base = pos.len() as u32;
            for v in 0..hat.pos.len() {
                let [x, y, z, ao] = hat.pos[v];
                pos.push(put(head + s.at + s.q * (Vec3::new(x as f32, y as f32, z as f32) / hat.grain * s.fit), ao));
                let n = hat.nor[v];
                let q = (s.q * (Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32) / s.fit)).normalize_or(Vec3::Z) * 127.;
                nor.push([q.x as i8, q.y as i8, q.z as i8, n[3]]);
                // сама шапка — на кости головы, висячее — на своих, они в позе идут за костями чушпана
                bone.push(hat.bone[v].map(|b| if b == 0 { self.head as u8 } else { self.bones.len() as u8 + b - 1 }));
                weight.push(hat.weight[v]);
            }
            color.extend(&hat.color);
            extra.extend(&hat.extra);
            lid.extend(&hat.lid);
            index.extend(hat.index[0].iter().map(|i| i + base));
            far.extend(hat.far.iter().map(|i| i + base));
        } else {
            index.extend(&self.index[1]);
        }
        if let Some((gun, guns)) = weapon {
            // стволы у всех одни; берём вершины только своего
            let base = pos.len() as u32;
            let mut own = vec![u32::MAX; guns.pos.len()];
            for v in guns.gun_indices(gun) {
                let at = &mut own[v as usize];
                let v = v as usize;
                if *at == u32::MAX {
                    *at = pos.len() as u32;
                    let [x, y, z, ao] = guns.pos[v];
                    // мелочь издали стягивается в одну точку и пропадает
                    far.push(if guns.far[v] == v as u32 { *at } else { base });
                    pos.push(put(Vec3::new(x as f32, y as f32, z as f32) / guns.grain, ao));
                    nor.push(guns.nor[v]);
                    color.push(guns.color[v]);
                    extra.push(guns.extra[v]);
                    lid.push(guns.color[v]);
                    bone.push([self.gun as u8; 4]);
                    weight.push(guns.weight[v]);
                }
                index.push(*at);
            }
        }
        // издали: слипшееся выпало, вершин осталось сколько нужно
        let mut thin: Vec<u32> = index.chunks_exact(3).map(|t| [0, 1, 2].map(|k| far[t[k] as usize])).filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).flatten().collect();
        let (mut place, mut keep) = (vec![u32::MAX; pos.len()], vec![]);
        for i in &mut thin {
            let at = &mut place[*i as usize];
            if *at == u32::MAX {
                *at = keep.len() as u32;
                keep.push(*i as usize);
            }
            *i = *at;
        }
        fn pick<T: Copy>(all: &[T], keep: &[usize]) -> Vec<T> {
            keep.iter().map(|&v| all[v]).collect()
        }
        let build = |pos, nor, [color, extra, bone, weight, lid]: [Vec<[u8; 4]>; 5], index| {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(POS, VertexAttributeValues::Snorm16x4(pos))
                .with_inserted_attribute(NOR, VertexAttributeValues::Snorm8x4(nor))
                .with_inserted_attribute(COLOR, VertexAttributeValues::Unorm8x4(color))
                .with_inserted_attribute(EXTRA, VertexAttributeValues::Unorm8x4(extra))
                .with_inserted_attribute(BONE, VertexAttributeValues::Uint8x4(bone))
                .with_inserted_attribute(WEIGHT, VertexAttributeValues::Unorm8x4(weight))
                .with_inserted_attribute(LID, VertexAttributeValues::Unorm8x4(lid))
                .with_inserted_indices(Indices::U32(index))
        };
        let far = build(pick(&pos, &keep), pick(&nor, &keep), [&color, &extra, &bone, &weight, &lid].map(|a| pick(a, &keep)), thin);
        [build(pos, nor, [color, extra, bone, weight, lid], index), far]
    }

    /// Треугольники одного ствола: номер в четвёртом байте нормали — из `tools/guns.mjs`.
    fn gun_indices(&self, gun: Weapon) -> impl Iterator<Item = u32> + '_ {
        self.index[2].chunks_exact(3).filter(move |t| (self.nor[t[0] as usize][3] as usize - 32) / 27 == gun as usize).flatten().copied()
    }

    /// Лапы перед глазами. За рулём и с петардой пистолет не нужен.
    pub fn paws(&self, weapon: Option<(Weapon, &Model)>) -> Mesh {
        let arm = |v: &u32| {
            let v = *v as usize;
            (0..4).filter(|&k| ARMS.iter().any(|&a| self.under(self.bone[v][k] as usize, a))).map(|k| self.weight[v][k] as u32).sum::<u32>() > 250
        };
        let mut index: Vec<_> = self.index[0].chunks_exact(3).filter(|t| t.iter().all(arm)).flatten().copied().collect();
        let [mut mesh, _] = self.mesh(None, weapon);
        if let (Some((gun, guns)), Some(Indices::U32(all))) = (weapon, mesh.indices()) {
            index.extend(&all[all.len() - guns.gun_indices(gun).count()..]);
        }
        mesh.insert_indices(Indices::U32(index));
        mesh
    }

    pub fn gun_index(&self) -> i32 {
        (self.gun * 2) as i32
    }

    pub fn nose(&self, pose: &Pose, gun: Weapon) -> Vec3 {
        let muzzle = match gun {
            Weapon::Pistol => Vec3::new(0., 7., 1.04),
            Weapon::Ak => Vec3::new(0., 17.15, 1.12),
            Weapon::Rifle => Vec3::new(0., 18.85, 1.12),
            Weapon::Knife => Vec3::new(0., 3.03, 6.28),
        };
        pose.spot(self.gun, muzzle)
    }
    /// Между плеч в разгар толчка: сюда ставят глаз, чтобы своими глазами были видны вылетающие лапы, а не их обрез.
    pub fn lunge(&self) -> Vec3 {
        let pose = self.pose(None, |_| Quat::IDENTITY, &[(PUSH, self.frame(PUSH, 0.4), 1.)], None);
        let [a, b] = ARMS.map(|arm| pose.spot(arm, self.bones[arm].rest));
        (a + b) * 0.5
    }
    pub fn head(&self, pose: &Pose) -> Vec3 {
        pose.spot(self.head, self.bones[self.head].rest)
    }

    /// Сколько кадров прошло за `t` секунд (незамкнутое движение замирает в конце).
    pub fn frame(&self, clip: usize, t: f32) -> f32 {
        t * self.clips[clip].fps
    }
    pub fn len(&self, clip: usize) -> f32 {
        self.clips[clip].len as f32
    }

    /// Растёт ли кость из `root` (или это она сама).
    fn under(&self, mut b: usize, root: usize) -> bool {
        while b > root {
            b = self.bones[b].up;
        }
        b == root
    }
    /// Выше ли пояса (поясница вторая, сразу за тазом): голова, лапы, пистолет, но не ноги и не хвост.
    fn above(&self, b: usize) -> bool {
        b == self.gun || self.under(b, 1)
    }

    /// Смесь движений: повороты и места костей, сжатие.
    fn blend(&self, mix: &[(usize, f32, f32)]) -> (Vec<Quat>, Vec<Vec3>, Vec3) {
        let (n, wide) = (self.bones.len(), self.bones.len() * 7 + 3);
        let mut q = vec![Vec4::ZERO; n];
        let mut p = vec![Vec3::ZERO; n];
        let mut s = Vec3::ZERO;
        let total: f32 = mix.iter().map(|m| m.2).sum();
        for &(clip, at, w) in mix {
            let c = &self.clips[clip];
            let at = if c.looped { at.rem_euclid(c.len as f32) } else { at.clamp(0., c.len as f32 - 1.) };
            let i = (at as usize).min(c.len - 1);
            let next = if c.looped { (i + 1) % c.len } else { (i + 1).min(c.len - 1) };
            let k = at - i as f32;
            for (row, w) in [(i, w / total * (1. - k)), (next, w / total * k)] {
                let a = &self.anim[(c.first + row) * wide..][..wide];
                let v = |o: usize| Vec3::new(a[o] as f32, a[o + 1] as f32, a[o + 2] as f32) * 0.001;
                for b in 0..n {
                    let r = Vec4::new(a[b * 7] as f32, a[b * 7 + 1] as f32, a[b * 7 + 2] as f32, a[b * 7 + 3] as f32) / 32767.;
                    let w = if r.dot(q[b]) < 0. { -w } else { w };
                    q[b] += r * w;
                    p[b] += v(b * 7 + 4) * w.abs();
                }
                s += v(n * 7) * w;
            }
        }
        (q.iter().map(|q| Quat::from_vec4(q.normalize())).collect(), p, s)
    }

    /// Поза из смеси движений: какое, на каком кадре, с каким весом. `arms` — выше пояса держит оружие (кадр `AIM`),
    /// что бы ни делали ноги; второе число — насколько вскинул его на бегу, 0..1, третье — что держит. `swing` — как повёрнуто висячее на шапке (слева −1, справа 1).
    pub fn pose(&self, hat: Option<(usize, &Model)>, swing: impl Fn(f32) -> Quat, mix: &[(usize, f32, f32)], arms: Option<((usize, f32), f32, Option<Weapon>)>) -> Pose {
        self.posed(hat, swing, mix, arms, [Vec2::ZERO; 2], default())
    }

    /// То же, а ноги согнуты ещё на `legs`: бедро и голень, правая и левая (подкат, нырок, прыжок); `trick` — что лапы делают
    /// со стволом: те же движения, что от первого лица, но мельче — лапы короткие.
    pub fn posed(&self, hat: Option<(usize, &Model)>, swing: impl Fn(f32) -> Quat, mix: &[(usize, f32, f32)], arms: Option<((usize, f32), f32, Option<Weapon>)>, legs: [Vec2; 2], trick: Trick) -> Pose {
        let (mut raw, mut p, s) = self.blend(mix);
        for (arm, leg) in ARMS.into_iter().zip(legs).filter(|l| l.1 != Vec2::ZERO) {
            // колено гнётся следом за бедром
            let side = raw[arm + 11] * Vec3::X;
            for (b, a) in [(arm + 11, leg.x), (arm + 12, leg.y)] {
                let pin = p[b];
                self.carry(&mut raw, &mut p, b, usize::MAX, pin, pin, Quat::from_axis_angle(side, a));
            }
        }
        if let Some(((clip, at), run, weapon)) = arms {
            let (mut q, mut up, _) = self.blend(&[(clip, at, 1.)]);
            let run = if matches!(weapon, Some(Weapon::Ak | Weapon::Rifle)) { 0. } else { run };
            if let Some(gun) = weapon {
                // Оставляем место между прикладом и корпусом.
                let offset = if matches!(gun, Weapon::Pistol | Weapon::Knife) { Vec3::ZERO } else { q[self.gun] * Vec3::new(0.46, 2.25, 0.93) };
                // трюк — в осях глаза: вправо, вверх, назад
                let eye = Quat::from_rotation_x(PI * 0.5);
                let (axis, grip) = (q[self.gun], up[self.gun]);
                let own = eye * Quat::from_euler(EulerRot::YXZ, trick.turn.x, trick.turn.y, trick.turn.z) * eye.inverse() * axis;
                let at = grip + offset + eye * trick.at * 0.5;
                // с ножом левая остаётся свободной
                for arm in ARMS.into_iter().take(if gun == Weapon::Knife { 1 } else { 2 }) {
                    let (fore, hand) = (arm + 1, arm + 2);
                    let (pin, was) = (up[fore], up[hand]);
                    let place = axis.inverse() * (was - grip);
                    let (shift, turn) = seat(gun, arm, place);
                    let palm = if arm == ARMS[1] { trick.palm.clamp_length_max(REACH) } else { Vec3::ZERO };
                    let wrist = at + own * (place + shift + palm);
                    let pivot = Quat::from_rotation_arc((was - pin).normalize(), (wrist - pin).normalize());
                    self.carry(&mut q, &mut up, fore, hand, pin, pin.lerp(wrist - pivot * (was - pin), 0.6), pivot);
                    self.carry(&mut q, &mut up, hand, usize::MAX, was, wrist, own * turn * axis.inverse());
                }
                (q[self.gun], up[self.gun]) = (own, at);
            }
            let lift = p[1] - up[1];
            if run > 0. {
                self.tote(&mut raw, &mut p, &q, &up);
            }
            for b in (0..raw.len()).filter(|&b| self.above(b)) {
                (raw[b], p[b]) = (q[b].slerp(raw[b], run), (up[b] + lift).lerp(p[b], run));
            }
        }
        Pose { slide: trick.bolt, free: trick.free, mag: trick.mag, ..self.wear(raw, p, s, hat, swing) }
    }

    /// Бежит с пистолетом в одной правой, стволом вверх; остальное тело бежит, как бежало. `aim`, `spot` — поза `AIM`: из неё кулак.
    fn tote(&self, q: &mut [Quat], p: &mut [Vec3], aim: &[Quat], spot: &[Vec3]) {
        let (arm, fore, hand) = (ARMS[0], ARMS[0] + 1, ARMS[0] + 2);
        let [a, b, c] = [arm, fore, hand].map(|b| self.bones[b].rest);
        // ствол вверх и чуть наружу, мимо головы; качается вместе с грудью, но втрое слабее
        let own = Quat::IDENTITY.slerp(q[2], 0.3) * Quat::from_euler(EulerRot::ZXY, -0.9, 1.05, -0.3) * aim[self.gun].inverse();
        let palm = own * aim[hand];
        let elbow = p[arm] + q[2] * Vec3::new(0.9, 0.4, -0.35).normalize() * a.distance(b);
        // предплечье продолжает кисть
        let wrist = elbow + palm * (c - b);
        for b in (0..q.len()).filter(|&b| b == self.gun || self.under(b, hand)) {
            (q[b], p[b]) = (own * aim[b], wrist + own * (spot[b] - spot[hand]));
        }
        let (pin, was) = (p[arm], q[arm]);
        self.carry(q, p, arm, fore, pin, pin, Quat::from_rotation_arc((was * (b - a)).normalize(), (elbow - pin).normalize()));
        let (pin, was) = (p[fore], q[fore]);
        self.carry(q, p, fore, hand, pin, elbow, palm * was.inverse());
    }

    /// На готовую позу — шапка с отогнутыми под ней ушами и сжатие.
    fn wear(&self, raw: Vec<Quat>, mut p: Vec<Vec3>, s: Vec3, hat: Option<(usize, &Model)>, swing: impl Fn(f32) -> Quat) -> Pose {
        let mut q = raw.clone();
        let mut rest: Vec<Vec3> = self.bones.iter().map(|b| b.rest).collect();
        if let Some((seat, hat)) = hat.map(|(h, hat)| (&self.seats[h - 1], hat)) {
            for (b, bone) in self.bones.iter().enumerate().filter(|(_, b)| b.ear) {
                let (up, own) = (bone.up, raw[bone.up].inverse() * raw[b]);
                let arm = bone.rest - self.bones[up].rest;
                // под шапкой уши прижаты и качаются слабее
                let (turn, place) = match seat.folds.iter().find(|f| f.0 == b) {
                    Some((_, fold, at)) => (q[up] * *fold * Quat::IDENTITY.slerp(own, 0.35), p[up] + q[up] * (arm + *at)),
                    None => (q[up] * own, p[up] + q[up] * arm),
                };
                (q[b], p[b]) = (turn, place);
            }
            let (h, up) = (self.head, self.bones[self.head].rest);
            for b in &hat.bones[1..] {
                let arm = seat.at + seat.q * (b.rest * seat.fit);
                rest.push(up + arm);
                p.push(p[h] + q[h] * arm);
                q.push(q[h] * seat.q * swing(b.rest.x.signum() * (b.rest.x != 0.) as u8 as f32) * seat.q.inverse());
            }
        }
        // сжатие (`sq`, `long`) от опоры: присел — раздался вширь
        let side = 1. / (s.x * s.y).sqrt();
        pack(&q, &p, rest, Vec4::new(side, side * s.y * s.y, s.x, s.z))
    }

    /// Унести кость `root` с её ветками, кроме `but`: точка `pin` встаёт в `put`, вокруг неё — поворот `r`.
    #[allow(clippy::too_many_arguments)]
    fn carry(&self, q: &mut [Quat], p: &mut [Vec3], root: usize, but: usize, pin: Vec3, put: Vec3, r: Quat) {
        for b in (0..q.len()).filter(|&b| self.under(b, root) && !self.under(b, but)) {
            (q[b], p[b]) = (r * q[b], put + r * (p[b] - pin));
        }
    }

    /// Встаёт: `from` лежала в `lay`, `to` стоит в `stand`, `k` — насколько поднялся. Гнутся суставы, лапы не тянутся.
    pub fn rise(&self, from: &Pose, lay: &Transform, to: &Pose, stand: &Transform, k: f32) -> Pose {
        let ends = [from, to].map(|s| self.bones.iter().enumerate().map(|(b, bone)| (Quat::from_vec4(s.bones[b * 2]), s.spot(b, bone.rest))).collect::<Vec<_>>());
        let mut now: Vec<(Quat, Vec3)> = vec![];
        let mut pose = Pose { squash: from.squash.lerp(to.squash, k), lid: from.lid.lerp(to.lid, k), ..to.clone() };
        for (b, bone) in self.bones.iter().enumerate() {
            let back = stand.rotation.inverse();
            let [a, z] = if b == 0 {
                let (q, p) = ends[0][0];
                [(back * lay.rotation * q, back * (lay.transform_point(p) - stand.translation)), ends[1][0]]
            } else {
                [0, 1].map(|e| {
                    let ((q, p), (up, at)) = (ends[e][b], ends[e][bone.up]);
                    (up.inverse() * q, up.inverse() * (p - at))
                })
            };
            let (up, at) = if b == 0 { default() } else { now[bone.up] };
            let (q, p) = ((up * a.0.slerp(z.0, k)).normalize(), at + up * a.1.lerp(z.1, k));
            now.push((q, p));
            pose.set(b, q, p - q * bone.rest);
        }
        // шапка сидит на голове как сидела
        let ((q, p), (was, at)) = (now[self.head], ends[1][self.head]);
        let turn = q * was.inverse();
        for b in self.bones.len()..BONES {
            pose.set(b, turn * Quat::from_vec4(to.bones[b * 2]), p + turn * (to.spot(b, Vec3::ZERO) - at));
        }
        pose
    }

    /// Макушка стоящего, уши не в счёт; в шапке — её верх. По ней водителя сажают под крышу.
    pub fn crown(&self, hat: Option<(usize, &Model)>) -> f32 {
        let on = |v: usize| (0..4).any(|k| self.bone[v][k] as usize == self.head && self.weight[v][k] > 200);
        let own = (0..self.pos.len()).filter(|&v| on(v)).map(|v| self.pos[v][2] as f32 / self.grain).fold(0., f32::max);
        hat.map_or(own, |(h, hat)| {
            let s = &self.seats[h - 1];
            let up = |p: &[i16; 4]| (s.at + s.q * (Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / hat.grain * s.fit)).z;
            hat.pos.iter().map(up).fold(0., f32::max) + self.bones[self.head].rest.z
        })
    }

    /// Поза за рулём: ноги вперёд, кулаки на ободе — сжаты, как правая на рукояти (`AIM`), левый — её отражение.
    /// До обода лапы дотягиваются растяжкой: у чушпана они короткие. `at` — кадр покоя: водитель дышит.
    pub fn drive(&self, hat: Option<(usize, &Model)>, swing: impl Fn(f32) -> Quat, at: f32, d: &Drive) -> Pose {
        self.board(hat, swing, at, d, [1.; 2])
    }

    /// При посадке ноги перебираются через порог по очереди: сначала правая, затем левая.
    pub fn board(&self, hat: Option<(usize, &Model)>, swing: impl Fn(f32) -> Quat, at: f32, d: &Drive, knees: [f32; 2]) -> Pose {
        let (mut turn, mut place, _) = self.blend(&[(IDLE, at, 1.)]);
        let (aim, spot, _) = self.blend(&[(AIM, 0., 1.)]);
        let (q, p) = (&mut turn[..], &mut place[..]);
        let bend = |q: &mut [Quat], p: &mut [Vec3], b: usize, r: Quat| {
            let pin = p[b];
            self.carry(q, p, b, usize::MAX, pin, pin, r);
        };
        for (leg, k) in ARMS.map(|a| a + 11).into_iter().zip(knees) {
            bend(q, p, leg, Quat::from_rotation_x(1.35 * k));
            bend(q, p, leg + 1, Quat::from_rotation_x(-1.1 * k));
        }
        // крылья и усики — назад: салон узкий, двери рядом
        for b in (39..q.len()).filter(|&b| self.bones[b].up < 39) {
            bend(q, p, b, Quat::from_rotation_z(-self.bones[b].rest.x.signum()));
        }
        bend(q, p, 1, d.lean);
        bend(q, p, 3, d.look);
        if hat.is_none() {
            let side = q[self.head] * Vec3::X;
            ARMS.map(|a| a - 1).into_iter().for_each(|ear| bend(q, p, ear, Quat::from_axis_angle(side, d.wind)));
        }
        let (back, fist) = (aim[self.gun].inverse(), ARMS[0] + 2);
        for (k, arm) in ARMS.into_iter().enumerate() {
            let (fore, hand, left) = (arm + 1, arm + 2, k == 1);
            let (rim, roll) = d.hands[k];
            // кость правого кулака относительно обода; у левого — в зеркале
            let held = |b: usize| {
                let (r, o) = (back * aim[b], back * (spot[b] - spot[self.gun]) - HANDLE);
                let (r, o) = if left { (Quat::from_xyzw(r.x, -r.y, -r.z, r.w), o * Vec3::new(-1., 1., 1.)) } else { (r, o) };
                (roll * r, rim + roll * o)
            };
            let (palm, wrist) = held(fist);
            let own = palm * aim[hand].inverse();
            for b in (0..q.len()).filter(|&b| self.under(b, hand)) {
                (q[b], p[b]) = (own * aim[b], wrist + own * (spot[b] - spot[hand]));
            }
            for j in 0..9 {
                (q[hand + j], p[hand + j]) = held(fist + j);
            }
            // плечо подаётся вперёд, остальное — локоть
            let [a, b, c] = [arm, fore, hand].map(|b| self.bones[b].rest);
            let (up, low) = (a.distance(b), b.distance(c));
            let gap = wrist - p[arm];
            let from = p[arm] + gap * 0.4 * (1. - (up + low) * 0.97 / gap.length()).max(0.);
            let (way, far) = ((wrist - from).normalize(), wrist.distance(from));
            let k = (far / (up + low) / 0.97).max(1.);
            let along = ((up * up - low * low) * k * k + far * far) / (2. * far);
            let out = Vec3::new(if left { -0.8 } else { 0.8 }, -0.3, -0.7).reject_from(way).normalize();
            let elbow = from + way * along + out * (up * up * k * k - along * along).max(0.).sqrt();
            let (upper, lower) = (Quat::from_rotation_arc((b - a).normalize(), (elbow - from).normalize()), Quat::from_rotation_arc((c - b).normalize(), (wrist - elbow).normalize()));
            let (pin, was) = (p[arm], q[arm]);
            self.carry(q, p, arm, fore, pin, from, upper * was.inverse());
            let (pin, was) = (p[fore], q[fore]);
            self.carry(q, p, fore, hand, pin, wrist - (wrist - elbow).normalize() * low, lower * was.inverse());
        }
        self.wear(turn, place, Vec3::new(1., 1., 0.), hat, swing)
    }

    /// Поза для `paws` в осях пистолета: пальцы сжаты, как в `AIM` (кадр `at`), кисти лежат по `HOLD`, а на бегу левая машет по `SWING`.
    /// Плечи — под глазом, за краем экрана: у локтя лапа растягивается, зато обрезанного конца не видно при любом обзоре.
    /// `eye` — из осей глаза в оси пистолета.
    pub fn grip(&self, at: f32, eye: Mat4, h: Hands) -> Pose {
        let (mut q, mut p, _) = self.blend(&[(AIM, at, 1.)]);
        let (turn, from) = (q[self.gun].inverse(), p[self.gun]);
        for (q, p) in q.iter_mut().zip(&mut p) {
            (*q, *p) = (turn * *q, turn * (*p - from));
        }
        let (q, p) = (&mut q[..], &mut p[..]);
        let rest = |b: usize| self.bones[b].rest;
        for (arm, hold) in ARMS.into_iter().zip(&HOLD) {
            let (fore, hand, right) = (arm + 1, arm + 2, arm == ARMS[0]);
            let was = (q[hand], p[hand]);
            let (shift, turn) = h.weapon.map_or_else(|| (hold.shift, Quat::from_euler(EulerRot::ZXY, hold.turn[0], hold.turn[1], hold.turn[2])), |gun| seat(gun, arm, was.1));
            let mut palm = turn * was.0;
            let mut wrist = was.1 + shift;
            if !right && !matches!(h.weapon, Some(Weapon::Ak | Weapon::Rifle)) {
                let knife = h.weapon == Some(Weapon::Knife);
                let [place, tips, thumb] = [0, 1, 2].map(|k| {
                    let swing = SWING[0][k].lerp(SWING[1][k], h.swing * 0.5 + 0.5);
                    if !knife { return swing }
                    // достаёт нож — и левая поднимается следом
                    let low = if k == 0 { Vec3::Y * (h.trick.at.y + 1.).min(0.) } else { Vec3::ZERO };
                    GUARD[k] + (swing - SWING[0][k]) * 0.35 * h.run + low
                });
                // кисть по двум направлениям: куда пальцы и куда большой (от мизинца к указательному)
                let axes = |tips: Vec3, thumb: Vec3| {
                    let (y, z) = (tips.normalize(), tips.cross(thumb).normalize());
                    Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))
                };
                let free = Quat::from_mat4(&eye) * axes(tips, thumb) * axes(rest(hand + 3) - rest(hand), rest(hand + 1) - rest(hand + 5)).inverse();
                let k = if knife { 1. } else { h.run };
                (palm, wrist) = (palm.slerp(free, k), wrist.lerp(eye.transform_point3(place), k));
            }
            if !right {
                (palm, wrist) = (Quat::from_rotation_y(h.trick.curl) * palm, wrist + h.trick.palm);
            }
            self.carry(q, p, hand, usize::MAX, was.1, wrist, palm * was.0.inverse());
            if !right && h.weapon == Some(Weapon::Knife) {
                // разжать: каждая фаланга ближе к раскрытой ладони
                let (was, spot) = (q.to_vec(), p[hand]);
                for b in (hand + 1..q.len()).filter(|&b| self.under(b, hand)) {
                    let up = self.bones[b].up;
                    q[b] = q[up] * Quat::IDENTITY.slerp(was[up].inverse() * was[b], OPEN);
                    p[b] = p[up] + q[up] * (rest(b) - rest(up));
                }
                p[hand] = spot;
            }
            if right {
                // указательный растёт из кисти первым
                let knuckle = p[hand + 1];
                self.carry(q, p, hand + 1, usize::MAX, knuckle, knuckle, Quat::from_rotation_z(h.pull * 0.4));
            }
            let to = eye.transform_point3(hold.shoulder[0].lerp(hold.shoulder[1], h.run));
            let (calm, want) = (palm * (rest(fore) - rest(hand)).normalize(), (to - wrist).normalize());
            let bend = Quat::IDENTITY.slerp(Quat::from_rotation_arc(calm, want), (BEND / calm.angle_between(want).max(BEND)).min(1.));
            let way = bend * calm;
            let lower = Quat::from_axis_angle(way, hold.twist * (1. - h.run)) * bend * palm;
            let elbow = wrist + way * rest(fore).distance(rest(hand));
            let upper = Quat::from_rotation_arc(lower * (rest(arm) - rest(fore)).normalize(), (to - elbow).normalize()) * lower;
            let (pin, was) = (p[fore], q[fore]);
            self.carry(q, p, fore, hand, pin, elbow, lower * was.inverse());
            let (pin, was) = (p[arm], q[arm]);
            self.carry(q, p, arm, fore, pin, to, upper * was.inverse());
        }
        if h.trick.spin != Vec3::ZERO || h.trick.air != Vec3::ZERO {
            // на пальце крутится у спуска, длинный — у середины
            let pin = match h.weapon {
                Some(Weapon::Pistol) => Vec3::new(0., 1.75, -0.45),
                Some(Weapon::Knife) => Vec3::new(0., -0.2, -1.),
                _ => Vec3::new(0., 3.5, 0.5),
            };
            // нож лежит поперёк, вверх подлетает в осях глаза
            let air = if h.weapon == Some(Weapon::Knife) { Quat::from_mat4(&eye) * h.trick.air } else { h.trick.air };
            let r = Quat::from_euler(EulerRot::ZXY, h.trick.spin.x, h.trick.spin.y, -h.trick.spin.z);
            (q[self.gun], p[self.gun]) = (r, pin - r * pin + air);
        }
        let pose = pack(q, p, self.bones.iter().map(|b| b.rest), Vec4::new(1., 1., 1., 0.));
        Pose { slide: h.trick.bolt, free: if h.weapon == Some(Weapon::Knife) { 1. } else { h.trick.free }, mag: h.trick.mag, ..pose }
    }
}

/// Повороты и места костей → то, что понимает шейдер.
fn pack(q: &[Quat], p: &[Vec3], rest: impl IntoIterator<Item = Vec3>, squash: Vec4) -> Pose {
    let mut pose = Pose { bones: [Vec4::ZERO; BONES * 2], squash, lid: 0., slide: 0., gun: 0, free: 0., mag: Vec4::ZERO };
    for (b, rest) in rest.into_iter().enumerate() {
        pose.set(b, q[b], p[b] - q[b] * rest);
    }
    pose
}

/// Одна точка трижды, одна кость на месте.
fn speck() -> Model {
    Model { grain: 1., pos: vec![[0; 4]], nor: vec![[0, 0, 127, 0]], color: vec![[0; 4]], extra: vec![[0; 4]], lid: vec![[0; 4]], bone: vec![[0; 4]], weight: vec![[255, 0, 0, 0]], far: vec![0], index: [vec![0; 3], vec![], vec![]], head: 0, gun: 0, stride: [1.; 2], bones: vec![Bone { up: 0, ear: false, rest: Vec3::ZERO }], clips: vec![], seats: vec![], anim: vec![] }
}

/// Пустышка для прогрева шейдера.
pub fn blank() -> (Mesh, Pose) {
    let mut bones = [Vec4::ZERO; BONES * 2];
    bones[0] = Vec4::W;
    (speck().mesh(None, None)[0].clone(), Pose { bones, squash: Vec4::new(1., 1., 1., 0.), lid: 0., slide: 0., gun: 0, free: 0., mag: Vec4::ZERO })
}

/// Ствол сам по себе, без лап: висит на стенде. Поза — из `blank`; с ним — углы его коробки в осях ствола (вперёд — y).
pub fn alone(gun: Weapon, guns: &Model) -> (Mesh, [Vec3; 2]) {
    let [mesh, _] = speck().mesh(None, Some((gun, guns)));
    let at = |v: u32| Vec3::from_slice(&guns.pos[v as usize].map(|x| x as f32)) / guns.grain;
    let size = guns.gun_indices(gun).fold([Vec3::MAX, Vec3::MIN], |[lo, hi], v| [lo.min(at(v)), hi.max(at(v))]);
    (mesh, size)
}

const POS: MeshVertexAttribute = MeshVertexAttribute::new("ClayPos", 0xC1A7_0001, VertexFormat::Snorm16x4);
const NOR: MeshVertexAttribute = MeshVertexAttribute::new("ClayNor", 0xC1A7_0002, VertexFormat::Snorm8x4);
const COLOR: MeshVertexAttribute = MeshVertexAttribute::new("ClayColor", 0xC1A7_0003, VertexFormat::Unorm8x4);
const EXTRA: MeshVertexAttribute = MeshVertexAttribute::new("ClayExtra", 0xC1A7_0004, VertexFormat::Unorm8x4);
const BONE: MeshVertexAttribute = MeshVertexAttribute::new("ClayBone", 0xC1A7_0005, VertexFormat::Uint8x4);
const WEIGHT: MeshVertexAttribute = MeshVertexAttribute::new("ClayWeight", 0xC1A7_0006, VertexFormat::Unorm8x4);
const LID: MeshVertexAttribute = MeshVertexAttribute::new("ClayLid", 0xC1A7_0007, VertexFormat::Unorm8x4);

/// Материал лепного чушпана; `ink` — его контур: та же сетка, раздутая и вывернутая.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(Ink)]
pub struct Clay {
    /// Во что окрашен целиком: мокрый синеет; прозрачность — четвертями, как у `Sheet3d`.
    #[uniform(2)]
    pub tint: LinearRgba,
    #[uniform(3)]
    pub light: Light,
    #[uniform(4)]
    pub pose: Pose,
    pub ink: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ink(bool);
impl From<&Clay> for Ink {
    fn from(c: &Clay) -> Self {
        Ink(c.ink)
    }
}

impl Material2d for Clay {
    fn vertex_shader() -> ShaderRef {
        Self::fragment_shader()
    }
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(bevy::asset::AssetPath::from_path_buf(embedded_path!("space.wesl")).with_source("embedded"))
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Opaque
    }
    fn specialize(_: &Material2dPipeline, d: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, key: Material2dKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        let ink = key.bind_group_data.0;
        d.vertex.buffers = vec![layout.0.get_layout(&[
            POS.at_shader_location(0),
            NOR.at_shader_location(1),
            COLOR.at_shader_location(2),
            EXTRA.at_shader_location(3),
            BONE.at_shader_location(4),
            WEIGHT.at_shader_location(5),
            LID.at_shader_location(6),
        ])?];
        for defs in [Some(&mut d.vertex.shader_defs), d.fragment.as_mut().map(|f| &mut f.shader_defs)].into_iter().flatten() {
            defs.push("CLAY".into());
            if ink {
                defs.push("INK".into());
            }
        }
        // тушь заодно закрывает дыры: сквозь рукав видна она, а не двор. В картинке без туши (`look.rs`, только ей нужен
        // запас яркости) вместо неё — изнанка самого чушпана
        let real = key.mesh_key.target_format() == TextureFormat::Rgba16Float;
        d.primitive.cull_mode = if ink { Some(Face::Front) } else if real { None } else { Some(Face::Back) };
        d.multisample.alpha_to_coverage_enabled = d.multisample.count > 1;
        for t in d.fragment.iter_mut().flat_map(|f| f.targets.iter_mut().flatten()) {
            t.write_mask = ColorWrites::COLOR;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::{CHARACTERS, HATS};

    #[test]
    fn parking_grips_follow_the_door_and_wheel() {
        use crate::car_entry::{DURATION, Entry, HANDLE, PULL, RADIUS, WHEEL};
        for c in CHARACTERS {
            let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
            let mut e = Entry::new(Vec2::new(-7., 29.));
            for t in [0., 0.2, 0.5, 0.71, 1.3, 1.8, 2.3, 2.6, 2.85, DURATION] {
                e.time = t;
                let (base, pose) = e.pose(&m, None, -1.33, t, 1.);
                assert!(pose.bones.iter().all(|q| q.is_finite()), "{} at {t}", c.key);
                let wrist = |b: usize| base.transform_point(pose.spot(b, m.bones[b].rest));
                if (0.5..=0.71).contains(&t) || (2.3..=2.85).contains(&t) {
                    let handle = e.door().transform_point(if t < 1. { HANDLE } else { PULL });
                    assert!(wrist(24).distance(handle) < 3., "{} at {t}", c.key);
                }
                if e.seated() {
                    for (b, side) in [(8, -1.), (24, 1.)] {
                        let rim = WHEEL + Vec3::new(0., side * 0.9165151, 0.4) * RADIUS;
                        assert!(wrist(b).distance(rim) < 3., "{} at {t}", c.key);
                    }
                }
            }
        }
    }

    /// Все движения на всех и под каждой шапкой: числа целы, стоит на земле, приседает заметно, шапка едет с головой.
    #[test]
    fn everyone_moves_in_every_hat() {
        let guns = Model::new(&crate::art::raw("clay/guns.png"));
        let hats: Vec<Model> = HATS[1..].iter().map(|h| Model::new(&crate::art::raw(&format!("clay/{}.png", h.key)))).collect();
        for c in CHARACTERS {
            let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
            assert!(m.bones.len() + 2 <= BONES && m.clips.len() == 7 && m.seats.len() == hats.len(), "{}", c.key);
            // высота макушки и самой низкой точки
            let span = |mesh: &Mesh, pose: &Pose| {
                let Some(VertexAttributeValues::Snorm16x4(pos)) = mesh.attribute(POS) else { panic!() };
                let Some(VertexAttributeValues::Uint8x4(bone)) = mesh.attribute(BONE) else { panic!() };
                mesh.indices().unwrap().iter().map(|i| (&pos[i], &bone[i])).fold((f32::MAX, f32::MIN), |(lo, hi), (p, b)| {
                    let p = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / GRAIN;
                    let p = pose.spot(b[0] as usize, p);
                    // единица — запас на контур и сжатие
                    assert!(p.cmpgt(LOW + 1.).all() && p.cmplt(HIGH - 1.).all(), "{} за рамкой: {p}", c.key);
                    (lo.min(p.z), hi.max(p.z))
                })
            };
            assert!(m.lid.iter().zip(&m.color).filter(|(a, b)| a != b).count() > 100, "{} не моргает", c.key);
            let [bare, far] = m.mesh(None, Some((Weapon::Rifle, &guns)));
            let size = |m: &Mesh| (m.indices().unwrap().len() / 3, m.count_vertices());
            assert!(size(&far).0 <= 18_400 && size(&far).1 < size(&bare).1 / 3, "{} издали не проще: {:?}", c.key, size(&far));
            for clip in 0..m.clips.len() {
                for k in 0..6 {
                    let pose = m.pose(None, |_| Quat::IDENTITY, &[(clip, m.len(clip) * k as f32 / 6., 1.)], None);
                    span(&bare, &pose);
                    span(&far, &pose);
                }
            }
            let (lo, tall) = span(&bare, &m.pose(None, |_| Quat::IDENTITY, &[(IDLE, 3., 1.)], None));
            let (_, low) = span(&bare, &m.pose(None, |_| Quat::IDENTITY, &[(SIT, 3., 1.)], None));
            assert!(lo.abs() < 1.2 && tall > 13. && tall < 24. && low < tall - 1.5, "{}: {lo} {tall} {low}", c.key);
            // бежит и целится: пистолет в лапах, а не там, где он на бегу; перед глазами правая на рукояти, левая у ствола, плечи за кадром
            let at = |pose: &Pose, b: usize| pose.spot(b, m.bones[b].rest);
            let (aim, run) = (m.pose(None, |_| Quat::IDENTITY, &[(AIM, 0., 1.)], None), m.pose(None, |_| Quat::IDENTITY, &[(RUN, 5., 1.)], Some(((AIM, 0.), 0., None))));
            // глаз сзади-сверху-слева от пистолета, как в игре
            let eye = Mat4::from_translation(Vec3::new(-5., -10., 4.)) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
            let grip = m.grip(0., eye, default());
            for (hand, h) in ARMS.map(|a| a + 2).into_iter().zip(&HOLD) {
                let far = |pose: &Pose| at(pose, hand).distance(at(pose, m.gun));
                assert!(far(&aim) < 3.5 && (far(&run) - far(&aim)).abs() < 0.02 && at(&grip, hand).distance(at(&grip, m.gun)) < 3.5, "{}: пистолет не в лапах", c.key);
                assert!(at(&grip, hand - 2).distance(eye.transform_point3(h.shoulder[0])) < 0.02, "{}: лапа не тянется к плечу", c.key);
            }
            // запястье не ломается ни на месте, ни на бегу, ни посередине; на бегу пистолет в правой и смотрит вверх, левая от него далеко
            let bone = |pose: &Pose, a: usize, b: usize| (pose.spot(a, m.bones[b].rest) - pose.spot(a, m.bones[a].rest)).normalize();
            for run in [0., 0.5, 1.] {
                for swing in [-1., 0., 1.] {
                    let grip = m.grip(0., eye, Hands { run, swing, ..default() });
                    for fore in ARMS.map(|a| a + 1) {
                        // куда глядело бы предплечье, продолжай оно кисть, — и куда глядит
                        let calm = (grip.spot(fore + 1, m.bones[fore + 1].rest) - grip.spot(fore + 1, m.bones[fore].rest)).normalize();
                        assert!(calm.angle_between(bone(&grip, fore, fore + 1)) < BEND + 0.02, "{}: запястье сломано на {run}", c.key);
                    }
                }
            }
            for k in 0..6 {
                let mix = [(RUN, m.len(RUN) * k as f32 / 6., 1.)];
                let (dash, free) = (m.pose(None, |_| Quat::IDENTITY, &mix, Some(((AIM, 0.), 1., None))), m.pose(None, |_| Quat::IDENTITY, &mix, None));
                span(&bare, &dash);
                let far = |b: usize| at(&dash, b).distance(at(&dash, m.gun));
                assert!((far(8) - at(&aim, 8).distance(at(&aim, m.gun))).abs() < 0.02 && far(24) > 3., "{}: на бегу пистолет не в правой", c.key);
                assert!((m.nose(&dash, Weapon::Pistol) - at(&dash, m.gun)).normalize().z > 0.7, "{}: пистолет не вверх", c.key);
                assert!(at(&dash, 24).distance(at(&free, 24)) < 0.01, "{}: левая не машет", c.key);
            }
            let hands = m.paws(None).indices().unwrap().len();
            assert!(hands > 3000, "{} без лап", c.key);
            assert!(m.index[2].is_empty(), "{}: ствол живёт в guns.png", c.key);
            let mut total = 0;
            for gun in Weapon::ALL {
                let long = matches!(gun, Weapon::Ak | Weapon::Rifle);
                let armed = m.pose(None, |_| Quat::IDENTITY, &[(RUN, 2., 1.)], Some(((AIM, 0.), 1., Some(gun))));
                let local = |pose: &Pose, hand| {
                    let rot = Quat::from_vec4(pose.bones[m.gun * 2]);
                    rot.inverse() * (at(pose, hand) - at(pose, m.gun))
                };
                for run in [0., 0.5, 1.] {
                    let grip = m.grip(0., eye, Hands { weapon: Some(gun), run, pull: 1., swing: -1., ..default() });
                    for hand in ARMS.map(|b| b + 2) {
                        if hand == 24 && !long { continue; }
                        let wrist = local(&grip, hand);
                        assert!(wrist.distance(local(&armed, hand)) < 0.02, "{}: {gun:?} съезжает в руке {hand}", c.key);
                        let on_grip = if hand == 24 { (4.8..5.1).contains(&wrist.y) && wrist.x > -2. } else { wrist.x > 0.5 && wrist.y < 0. };
                        assert!(on_grip && wrist.z < 0., "{} {gun:?}: {wrist}", c.key);
                    }
                }
                let count = m.paws(Some((gun, &guns))).indices().unwrap().len() - hands;
                assert!(count > 0, "{} без {gun:?}", c.key);
                total += count;
            }
            assert_eq!(total, guns.index[2].len());
            for (h, hat) in hats.iter().enumerate() {
                let [worn, far] = m.mesh(Some((h + 1, hat)), None);
                let key = HATS[h + 1].key;
                let pose = |swing: &dyn Fn(f32) -> Quat| m.pose(Some((h + 1, hat)), swing, &[(RUN, 5.5, 0.5), (SNEAK, 9., 0.5)], None);
                let still = pose(&|_| Quat::IDENTITY);
                // за рулём: кулаки на ободе, уши, крылья и усики не торчат сквозь двери: от водителя до них полметра
                let size = (3.42 / (m.crown(Some((h + 1, hat))) - m.crown(None) + 4.5)).min(0.62) / 12.;
                let rim = [Vec3::new(3., 7., 7.), Vec3::new(-3., 7., 7.)];
                let drive = m.drive(Some((h + 1, hat)), |_| Quat::IDENTITY, 0., &Drive { hands: rim.map(|r| (r, Quat::IDENTITY)), lean: Quat::IDENTITY, look: Quat::IDENTITY, wind: 1.15 });
                span(&worn, &drive);
                for (hand, rim) in ARMS.map(|a| a + 2).into_iter().zip(rim) {
                    assert!(at(&drive, hand).distance(rim) < 3., "{}: кулак не на руле", c.key);
                }
                // В машине оружие не рисуется. Проверяем обе группы вершин самого персонажа.
                for &i in m.index[..2].iter().flatten() {
                    let (b, v) = (m.bone[i as usize][0] as usize, m.pos[i as usize]);
                    let v = Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32) / m.grain;
                    assert!((6..21).contains(&b) || (22..39).contains(&b) || drive.spot(b, v).x.abs() * size < 0.5, "{} в {key}: кость {b} торчит из машины", c.key);
                }
                let (lo, hi) = span(&worn, &still);
                let (low, high) = span(&far, &still);
                assert!((lo - low).abs() < 0.6 && (hi - high).abs() < 0.6, "{} в {key} издали другого роста: {lo} {hi} — {low} {high}", c.key);
                assert!(lo > -2. && hi < 30., "{} в {key}: {lo} {hi}", c.key);
                // неподвижное висячее едет с головой, на бегу с разворотом — отстаёт, но не отрывается
                let mut sway = Sway::default();
                for i in 0..90 {
                    sway.step(Vec3::Z * (i as f32 * 0.4).sin() * 0.6, 3., 1., 1. / 60.);
                }
                let blown = pose(&|side| sway.swing(key, c.key, side));
                for (b, bone) in hat.bones.iter().enumerate().skip(1) {
                    let (s, b) = (&m.seats[h], m.bones.len() + b - 1);
                    let root = m.bones[m.head].rest + s.at + s.q * (bone.rest * s.fit);
                    let tip = root + Vec3::ONE;
                    assert!(still.spot(b, tip).distance(still.spot(m.head, tip)) < 0.01, "{} в {key}: отвалилось", c.key);
                    assert!(blown.spot(b, root).distance(blown.spot(m.head, root)) < 0.01 && blown.spot(b, tip).distance(still.spot(b, tip)) > 0.02, "{} в {key}: не качается", c.key);
                }
            }
        }
    }
}
