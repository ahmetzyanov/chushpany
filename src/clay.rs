//! Лепные чушпаны: сетки, краска и движения делает `tools/cast` (в игру их кладёт `tools/cast-game.mjs`),
//! здесь — шапка на голову, поза из запечённых кадров и материал; кости гнёт видеокарта (`space.wesl`, `CLAY`).
use std::f32::consts::PI;

use bevy::{
    asset::{RenderAssetUsages, embedded_path},
    camera::{primitives::Aabb, visibility::NoAutoAabb},
    mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline},
};

use crate::space::Light;

/// Движения в том порядке, в каком их кладёт `cast-game.mjs`.
pub const IDLE: usize = 0;
pub const RUN: usize = 1;
pub const SIT: usize = 2;
pub const SNEAK: usize = 3;
pub const PUSH: usize = 4;
pub const JUMP: usize = 5;
pub const AIM: usize = 6;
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
    /// Треугольники: тело, то, чего под шапкой нет, пистолет.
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
}

/// Рамка, из которой чушпан не вылезает ни в одной позе и шапке: по ней Bevy не рисует тех, кто за кадром
/// (сам он её не посчитает: места вершин лежат по-своему).
pub fn bounds() -> impl Bundle {
    (Aabb::from_min_max(LOW, HIGH), NoAutoAabb)
}
const LOW: Vec3 = Vec3::new(-24., -24., -8.);
const HIGH: Vec3 = Vec3::new(24., 24., 40.);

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

    /// Сетка целиком: чушпан, на нём шапка (номер в `HATS`), в лапах пистолет. Вблизи и издали.
    pub fn mesh(&self, hat: Option<(usize, &Model)>, armed: bool) -> [Mesh; 2] {
        let head = self.bones[self.head].rest;
        let seat = hat.map(|(h, _)| &self.seats[h - 1]);
        let (mut pos, mut nor, mut color, mut extra, mut lid) = (vec![], self.nor.clone(), self.color.clone(), self.extra.clone(), self.lid.clone());
        let (mut bone, mut weight, mut far) = (self.bone.clone(), self.weight.clone(), self.far.clone());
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
        if armed {
            index.extend(&self.index[2]);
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

    /// Дуло пистолета в этой позе (сжатие не в счёт: с пистолетом его нет).
    pub fn nose(&self, pose: &Pose) -> Vec3 {
        pose.spot(self.gun, Vec3::new(0., 5.7, 1.02))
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

    /// Смесь движений: какое, на каком кадре, с каким весом. `swing` — как повёрнуто висячее на шапке (слева −1, справа 1).
    pub fn pose(&self, hat: Option<(usize, &Model)>, swing: impl Fn(f32) -> Quat, mix: &[(usize, f32, f32)]) -> Pose {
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
        let raw: Vec<Quat> = q.iter().map(|q| Quat::from_vec4(q.normalize())).collect();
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
        let mut bones = [Vec4::ZERO; BONES * 2];
        for b in 0..rest.len() {
            let t = p[b] - q[b] * rest[b];
            bones[b * 2] = q[b].into();
            bones[b * 2 + 1] = Vec4::from(Quat::from_vec4(t.extend(0.)) * q[b]) * 0.5;
        }
        // сжатие (`sq`, `long`) от опоры: присел — раздался вширь
        let side = 1. / (s.x * s.y).sqrt();
        Pose { bones, squash: Vec4::new(side, side * s.y * s.y, s.x, s.z), lid: 0. }
    }
}

/// Пустышка для прогрева шейдера: одна точка трижды.
pub fn blank() -> (Mesh, Pose) {
    let m = Model { grain: 1., pos: vec![[0; 4]], nor: vec![[0, 0, 127, 0]], color: vec![[0; 4]], extra: vec![[0; 4]], lid: vec![[0; 4]], bone: vec![[0; 4]], weight: vec![[255, 0, 0, 0]], far: vec![0], index: [vec![0; 3], vec![], vec![]], head: 0, gun: 0, stride: [1.; 2], bones: vec![Bone { up: 0, ear: false, rest: Vec3::ZERO }], clips: vec![], seats: vec![], anim: vec![] };
    let mut bones = [Vec4::ZERO; BONES * 2];
    bones[0] = Vec4::W;
    (m.mesh(None, false)[0].clone(), Pose { bones, squash: Vec4::new(1., 1., 1., 0.), lid: 0. })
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
    /// Во что окрашен целиком: мокрый синеет.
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
        d.primitive.cull_mode = Some(if ink { Face::Front } else { Face::Back });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::{CHARACTERS, HATS};

    /// Все движения на всех и под каждой шапкой: числа целы, стоит на земле, приседает заметно, шапка едет с головой.
    #[test]
    fn everyone_moves_in_every_hat() {
        let hats: Vec<Model> = HATS[1..].iter().map(|h| Model::new(&crate::art::raw(&format!("clay/{}.png", h.key)))).collect();
        for c in CHARACTERS {
            let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
            assert!(m.bones.len() + 2 <= BONES && m.clips.len() == 7 && m.seats.len() == hats.len(), "{}", c.key);
            // высота макушки и самой низкой точки
            let span = |mesh: &Mesh, pose: &Pose| {
                let Some(VertexAttributeValues::Snorm16x4(pos)) = mesh.attribute(POS) else { panic!() };
                let Some(VertexAttributeValues::Uint8x4(bone)) = mesh.attribute(BONE) else { panic!() };
                pos.iter().zip(bone).fold((f32::MAX, f32::MIN), |(lo, hi), (p, b)| {
                    let p = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / GRAIN;
                    let p = pose.spot(b[0] as usize, p);
                    // единица — запас на контур и сжатие
                    assert!(p.cmpgt(LOW + 1.).all() && p.cmplt(HIGH - 1.).all(), "{} за рамкой: {p}", c.key);
                    (lo.min(p.z), hi.max(p.z))
                })
            };
            assert!(m.lid.iter().zip(&m.color).filter(|(a, b)| a != b).count() > 100, "{} не моргает", c.key);
            let [bare, far] = m.mesh(None, true);
            let size = |m: &Mesh| (m.indices().unwrap().len() / 3, m.count_vertices());
            assert!(size(&far).0 <= 16_000 && size(&far).1 < size(&bare).1 / 3, "{} издали не проще: {:?}", c.key, size(&far));
            for clip in 0..m.clips.len() {
                for k in 0..6 {
                    let pose = m.pose(None, |_| Quat::IDENTITY, &[(clip, m.len(clip) * k as f32 / 6., 1.)]);
                    span(&bare, &pose);
                    span(&far, &pose);
                }
            }
            let (lo, tall) = span(&bare, &m.pose(None, |_| Quat::IDENTITY, &[(IDLE, 3., 1.)]));
            let (_, low) = span(&bare, &m.pose(None, |_| Quat::IDENTITY, &[(SIT, 3., 1.)]));
            assert!(lo.abs() < 1.2 && tall > 13. && tall < 24. && low < tall - 1.5, "{}: {lo} {tall} {low}", c.key);
            for (h, hat) in hats.iter().enumerate() {
                let [worn, far] = m.mesh(Some((h + 1, hat)), false);
                let key = HATS[h + 1].key;
                let pose = |swing: &dyn Fn(f32) -> Quat| m.pose(Some((h + 1, hat)), swing, &[(RUN, 5.5, 0.5), (SNEAK, 9., 0.5)]);
                let still = pose(&|_| Quat::IDENTITY);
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
