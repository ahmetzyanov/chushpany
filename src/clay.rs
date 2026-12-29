//! Лепные чушпаны: сетки, краска и движения делает `tools/cast` (в игру их кладёт `tools/cast-game.mjs`),
//! здесь — шапка на голову, поза из запечённых кадров и материал; кости гнёт видеокарта (`space.wesl`, `CLAY`).
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use std::{collections::{BTreeMap, BTreeSet, HashMap}, f32::consts::{FRAC_PI_2, FRAC_PI_4, PI}};

use bevy::{
    asset::{AssetMut, RenderAssetUsages, embedded_path},
    camera::{primitives::Aabb, visibility::NoAutoAabb},
    mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
    reflect::TypePath,
    render::{
        Extract,
        render_resource::{
            AsBindGroup, AsBindGroupError, BindGroupBuilder, BindGroupLayout, BindGroupLayoutEntries, BindGroupLayoutEntry, Buffer,
            BufferInitDescriptor, BufferUsages, ColorWrites, Face, RenderPipelineDescriptor, ShaderStages, ShaderType, SpecializedMeshPipelineError,
            TextureFormat, UnpreparedBindingResource, binding_types::uniform_buffer, encase,
        },
        renderer::{RenderDevice, RenderQueue},
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline},
};

use crate::{common::Weapon, space::Light};

pub mod doll;
mod gesture;

pub fn winged(who: &str) -> bool {
    matches!(who, "golub" | "vorona" | "chayka" | "mysh" | "mol")
}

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
/// Хвост — у кого он есть.
const TAIL: usize = ARMS[1] + 15;
/// Шея: на ней голова с ушами.
pub const NECK: usize = 3;
/// Хват перед глазами, правая и левая: правая на рукояти, как в `AIM`, левая обнимает ствол снизу. Предплечье продолжает кисть и
/// гнётся в запястье не больше `BEND`: сломанной лапы не бывает. Подобран на всех двенадцати сразу; единицы — лепные.
const HOLD: [Hold; 2] = [
    Hold { turn: [0.; 3], shift: Vec3::new(0., 0., -0.27), twist: 0., shoulder: [Vec3::new(8., -9., 1.), Vec3::new(7., -14., 1.)] },
    Hold { turn: [-0.35, 0.5, 0.5], shift: Vec3::new(-0.44, -1.56, -1.26), twist: -0.6, shoulder: [Vec3::new(-6., -11., 1.), Vec3::new(-5., -12., 2.)] },
];
const BEND: f32 = 0.35;
/// Как гнётся кисть с ножом: вдоль клинка от и до, поперёк — в обе стороны.
const WRIST: [f32; 2] = [-0.3, 0.85];
const FLEX: f32 = 0.35;
/// Куда смотрит клинок в осях оружия: наклонён так же, как рукоять (`tools/guns.mjs`).
const POINT: Vec3 = Vec3::new(0., 0.394_9, 0.918_7);
/// Из чего рукав у лап перед глазами (`Model::arms`): полоска предплечья между манжетой и локтем, доли его длины; сколько раз
/// отражена вдоль лапы, во сколько раз при этом растянута и насколько самое меньшее открыта свету.
const SLEEVE: [f32; 2] = [0.46, 0.68];
const TURNS: i32 = 6;
const LOOSE: f32 = 1.7;
const OPEN_AIR: i16 = 20_000;
/// Дальше от ствола левая со стороны не тянется: за новым магазином — к животу, а не за край экрана.
const REACH: f32 = 4.5;
/// Со стороны длинный держат вполоборота: на сколько повёрнут корпус и куда от позы `AIM` отодвинут ствол, чтобы приклад не вошёл в плечо.
const ASKEW: f32 = 0.75;
const STOCK: Vec3 = Vec3::new(0.2, 0., 0.93);
/// Сдвиг от позы AIM в осях оружия. Левой обхватываем рукоять снизу или держим цевьё перед магазином.
fn seat(gun: Weapon, arm: usize, wrist: Vec3) -> (Vec3, Quat) {
    if gun == Weapon::Knife && arm == ARMS[0] {
        (Vec3::new(0.04, -0.44, -1.06), Quat::from_rotation_x(-0.09))
    } else if arm == ARMS[0] {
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
/// Бежит без оружия: кулаки по очереди выносятся в кадр снизу, большим вверх. Так же, как в `SWING`: сзади и впереди.
const PUMP: [[Vec3; 3]; 2] = [
    [Vec3::new(-7.4, -12.5, -3.), Vec3::new(0.1, -0.45, -0.9), Vec3::new(0.15, 0.85, -0.5)],
    [Vec3::new(-3.4, -4.6, -8.8), Vec3::new(0.42, 0.62, -0.66), Vec3::new(0.2, 0.7, 0.68)],
];
/// Левая, пока в правой нож: так же, как в `SWING`. Раскрыта перед собой, как в CS; `OPEN` — сколько от кулака осталось.
const GUARD: [Vec3; 3] = [Vec3::new(-5.8, -5.6, -12.), Vec3::new(0.6, 0.45, -0.65), Vec3::new(0.7, 0.1, 0.7)];
const OPEN: f32 = 0.2;
/// Стойка с ножом со стороны: запястья правой и левой от плеч, в осях глаза, доли длины лапы. И сколько от неё единица удара (`Trick::at`).
const FISTS: [Vec3; 2] = [Vec3::new(0.05, -0.3, -0.72), Vec3::new(-0.05, -0.35, -0.78)];
const SWEEP: f32 = 0.14;
/// Трюк со стволом (`minigames::tricks`): чем лапы и ствол отличаются от обычной стойки.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Trick {
    /// Всё вместе в осях глаза: вправо, вверх, назад; рыскание, задир, завал.
    pub at: Vec3,
    pub turn: Vec3,
    /// Левая в осях ствола (с ножом — глаза): сдвиг кисти, доворот ладони к стволу сбоку, 0..1 — отпустила.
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
    /// Лапы пустые: кулаки машут в такт бегу, `trick.at` сдвигает их вместе.
    pub bare: bool,
    /// Центры хвата правой и левой лапы в осях глаза, когда тянут предмет двумя руками.
    pub grasp: Option<[Vec3; 2]>,
    /// Упор раскрытыми ладонями. Поворот опоры в осях глаза, пальцы вверх по z.
    pub brace: Option<Quat>,
    /// Насколько раскрылась правая лапа при выпуске предмета.
    pub open: f32,
}
/// Середина рукояти пистолета в его осях: её обхватывает кулак, а за рулём на её месте — обод.
pub const HANDLE: Vec3 = Vec3::new(0., -0.17, -0.61);
/// Чушпан за рулём, всё в его осях (вперёд — y, вверх — z): правая и левая кисть — где обод и как повёрнут кулак (z — вдоль обода,
/// y — от водителя), наклон туловища, поворот головы, насколько ветер прижал уши (0..1).
#[derive(Default)]
pub struct Drive {
    pub hands: [(Vec3, Quat); 2],
    /// Обод, который кисть обхватывает по-настоящему (`HUG`): где, как повёрнут (z — вдоль него, y — от водителя) и насколько уже взялась, 0..1.
    pub rim: [(Vec3, Quat, f32); 2],
    pub lean: Quat,
    pub look: Quat,
    pub wind: f32,
    /// Куда ставит ступни и насколько уже поставил, 0..1.
    pub feet: Option<([Vec3; 2], f32)>,
    /// В какой из `hands` оружие, любое — как пистолет: место и поворот там — его рукояти.
    pub gun: Option<usize>,
}
/// Хват обода: где под ладонью трубка — от запястья к костяшкам и к ладони,
/// насколько разжаты пальцы, чтобы её обогнуть, и доворот кисти вокруг обода наружу.
const HUG: [f32; 4] = [1.65, 1., 0.8, -0.4];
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
/// Индекс первого крепления в space.wesl.
const STOW: usize = BONES - Weapon::ALL.len();
/// Точек на единицу мира в готовой сетке: так влезает и самая высокая шапка.
const GRAIN: f32 = 1000.;

#[derive(Clone)]
struct Bone {
    up: usize,
    /// Растёт на ухе: под шапкой отогнётся вместе с ним.
    ear: bool,
    rest: Vec3,
}

#[derive(Clone)]
struct Clip {
    first: usize,
    len: usize,
    fps: f32,
    looped: bool,
}

/// Как шапка сидит на этой голове: поворот, место от кости головы, растяжка; что под ней — примято (`room`), уши отогнуты.
#[derive(Clone)]
struct Seat {
    q: Quat,
    at: Vec3,
    fit: Vec3,
    room: Vec4,
    ears: bool,
    folds: Vec<(usize, Quat, Vec3)>,
}

/// Чушпан или шапка, как их выгрузил `cast-game.mjs`.
#[derive(Clone)]
pub struct Model {
    grain: f32,
    /// Место и открытость, нормаль, цвет и прядь, (контур, блеск, без света, шерсть), кости, веса.
    pos: Vec<[i16; 4]>,
    nor: Vec<[i8; 4]>,
    color: Vec<[u8; 4]>,
    extra: Vec<[u8; 4]>,
    /// Цвет с закрытыми глазами (у всего, кроме глаз, он тот же) и высота внутри глаза: по ней веко опускается.
    lid: Vec<[u8; 4]>,
    /// Глаза: низ и верх; и насколько голова вокруг них раздаётся от своей кости.
    pub eyes: Vec2,
    pub girth: f32,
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
    /// Левая лапа отпустила ствол, 0..1; −1 — держит она одна, а отпустила правая.
    pub free: f32,
    /// Магазин: сдвиг в осях ствола и наклон.
    pub mag: Vec4,
    /// Проекция своих лап относительно камеры. Отрицательный x отражает весь хват.
    pub view_scale: Vec2,
    /// Насколько приоткрыт один глаз при закрытых веках. Знак выбирает сторону.
    pub peek: f32,
    /// Биты по Weapon. Последние четыре кости — крепления оружия на теле.
    stowed: u32,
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

/// Второй слой REAL отбрасывает фрагменты с мехом < 0.35 и всё оружие.
/// На стыке оставляем весь треугольник, включая вершины без меха.
fn has_fur(t: &[u32], extra: &[[u8; 4]], nor: &[[i8; 4]]) -> bool {
    t.iter().any(|&i| nor[i as usize][3] < 32 && extra[i as usize][3] as f32 / 255. >= 0.35)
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
        let shut = r.columns(verts, 3, 1);
        // глаза левый и правый: у каждого своя высота
        let mut span = [(i16::MAX, i16::MIN); 2];
        for v in (0..verts).filter(|&v| shut[v * 3..][..3].iter().any(|&d| d as u8 != 0)) {
            let s = &mut span[(pos[v][0] > 0) as usize];
            *s = (s.0.min(pos[v][2]), s.1.max(pos[v][2]));
        }
        let lid = (0..verts)
            .map(|v| {
                let (lo, hi) = span[(pos[v][0] > 0) as usize];
                // и у тех, кто вокруг глаза: на его краю высота не должна обрываться
                let up = 255. * (pos[v][2] as f32 - lo as f32) / (hi as f32 - lo as f32).max(1.);
                let c = |k: usize| color[v][k].wrapping_add(shut[v * 3 + k] as u8);
                [c(0), c(1), c(2), up as u8]
            })
            .collect();
        let eyes = Vec2::new(span[0].0.min(span[1].0) as f32, span[0].1.max(span[1].1) as f32) / grain;
        let [bone, weight] = [(); 2].map(|_| r.four(verts, 1, |x| x as u8));
        let far = r.columns(verts, 1, 4).into_iter().map(|x| x as u32).collect();
        let mut index: Vec<u32> = r.columns(body + bare + gun, 1, 4).into_iter().map(|x| x as u32).collect();
        let gun = index.split_off(body + bare);
        let bare = index.split_off(body);
        let anim = if first > 0 { r.columns(first, bones.len() * 7 + 3, 2).into_iter().map(|x| x as i16).collect() } else { vec![] };
        let girth = {
            let mid = bones.get(head).map_or(Vec3::ZERO, |b| b.rest);
            let skull = (0..verts).filter(|&v| bone[v][0] as usize == head && weight[v][0] > 200 && (eyes.x..eyes.y + 1.).contains(&(pos[v][2] as f32 / grain)));
            let mut wide: Vec<f32> = skull.map(|v| (pos[v][0] as f32 / grain - mid.x).hypot(pos[v][1] as f32 / grain - mid.y)).collect();
            wide.sort_by(f32::total_cmp);
            // клюв, усы и уши торчат: голова — всё, что ближе
            wide.get(wide.len() * 9 / 10).copied().unwrap_or(0.)
        };
        Model { grain, pos, nor, color, extra, lid, eyes, girth, bone, weight, far, index: [index, bare, gun], head, gun: muzzle, stride, bones, clips, seats, anim }
    }

    /// Сетка целиком: чушпан, на нём шапка (номер в `HATS`), в лапах оружие (`guns.png`). Вблизи и издали.
    pub fn mesh(&self, hat: Option<(usize, &Model)>, weapon: Option<(Weapon, &Model)>) -> [Mesh; 2] {
        self.layers(hat, weapon, false).0
    }

    /// Дальний ворс делят все фигуры в одной маске. Крупная сетка и лапы в кадре
    /// обходятся без дополнительной копии.
    pub(crate) fn layers<'a>(&self, hat: Option<(usize, &Model)>, weapons: impl IntoIterator<Item = (Weapon, &'a Model)>, fur: bool) -> ([Mesh; 2], Option<Mesh>) {
        let head = self.bones[self.head].rest;
        let seat = hat.map(|(h, _)| &self.seats[h - 1]);
        let (mut pos, mut nor, mut color, mut extra, mut lid) = (vec![], self.nor.clone(), self.color.clone(), self.extra.clone(), self.lid.clone());
        let (mut bone, mut weight, mut far) = (self.bone.clone(), self.weight.clone(), self.far.clone());
        // Вспомогательные кости перьев не идут подряд с пальцами. Отмечаем всю ветку от локтя,
        // чтобы в шейдере и рукав, и маховые перья огибали магазин. Плечо выше ствола: его расплющило бы.
        let mut weapons = weapons.into_iter().peekable();
        if weapons.peek().is_some() {
            let mut side = [0; BONES];
            for (b, mark) in side.iter_mut().enumerate().take(self.bones.len()) {
                if self.under(b, ARMS[0] + 1) {
                    *mark = -1;
                } else if self.under(b, ARMS[1] + 1) {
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
        for (gun, guns) in weapons {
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
        let thin: Vec<u32> = index.chunks_exact(3).map(|t| [0, 1, 2].map(|k| far[t[k] as usize])).filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).flatten().collect();
        fn pick<T: Copy>(all: &[T], keep: &[usize]) -> Vec<T> {
            keep.iter().map(|&v| all[v]).collect()
        }
        let build = |pos: Vec<[i16; 4]>, nor: Vec<[i8; 4]>, [color, extra, bone, weight, lid]: [Vec<[u8; 4]>; 5], index: Vec<u32>| {
            let indices = if pos.len() <= u16::MAX as usize {
                Indices::U16(index.into_iter().map(|v| v as u16).collect())
            } else {
                Indices::U32(index)
            };
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(POS, VertexAttributeValues::Snorm16x4(pos))
                .with_inserted_attribute(NOR, VertexAttributeValues::Snorm8x4(nor))
                .with_inserted_attribute(COLOR, VertexAttributeValues::Unorm8x4(color))
                .with_inserted_attribute(EXTRA, VertexAttributeValues::Unorm8x4(extra))
                .with_inserted_attribute(BONE, VertexAttributeValues::Uint8x4(bone))
                .with_inserted_attribute(WEIGHT, VertexAttributeValues::Unorm8x4(weight))
                .with_inserted_attribute(LID, VertexAttributeValues::Unorm8x4(lid))
                .with_inserted_indices(indices)
        };
        let compact = |mut thin: Vec<u32>| {
            let (mut place, mut keep) = (vec![u32::MAX; pos.len()], vec![]);
            for i in &mut thin {
                let at = &mut place[*i as usize];
                if *at == u32::MAX {
                    *at = keep.len() as u32;
                    keep.push(*i as usize);
                }
                *i = *at;
            }
            build(pick(&pos, &keep), pick(&nor, &keep), [&color, &extra, &bone, &weight, &lid].map(|a| pick(a, &keep)), thin)
        };
        let coat = if fur {
            let indices: Vec<_> = thin.chunks_exact(3).filter(|t| has_fur(t, &extra, &nor)).flatten().copied().collect();
            (!indices.is_empty() && indices.len() < thin.len()).then(|| compact(indices))
        } else {
            None
        };
        let far = compact(thin);
        ([build(pos, nor, [color, extra, bone, weight, lid], index), far], coat)
    }

    /// Треугольники одного ствола: номер в четвёртом байте нормали — из `tools/guns.mjs`.
    fn gun_indices(&self, gun: Weapon) -> impl Iterator<Item = u32> + '_ {
        self.index[2].chunks_exact(3).filter(move |t| (self.nor[t[0] as usize][3] as usize - 32) / 27 == gun as usize).flatten().copied()
    }

    /// Насколько вершина сидит на ветках `roots`, 0..255.
    fn on(&self, v: u32, roots: &[usize]) -> u32 {
        let v = v as usize;
        (0..4).filter(|&k| roots.iter().any(|&a| self.under(self.bone[v][k] as usize, a))).map(|k| self.weight[v][k] as u32).sum()
    }

    /// Своё тело целиком, как его видят другие: грудь, живот, ноги и, если их не рисует `paws`, лапы (`arms`). Голова осталась бы
    /// в самой камере, а хвост за рулём закрыл бы заднее стекло: кожа за срезом сходится к суставу, дыр нет, а цвет у неё свой.
    pub fn body(&self, arms: bool, weapon: Option<(Weapon, &Model)>) -> Mesh {
        let mut m = Model { index: default(), ..self.clone() };
        let mut ends = vec![];
        // Сразу за ногами идёт хвост от таза, у бесхвостых на его месте могут быть крылья от груди.
        if self.bones[TAIL].up == 0 {
            ends.push(TAIL);
        }
        if !arms {
            ends.extend(ARMS);
        }
        let cut: Vec<_> = (0..self.pos.len()).map(|v| {
            let head = self.on(v as u32, &[self.head]);
            if head >= 128 {
                return Some(self.head);
            }
            // У короткой шеи (особенно у жабы) край захватывает грудь. Сводим его
            // к суставу плавно, по тому же весу головы, которым гнётся кожа.
            if head > 0 {
                let p = Vec3::from_slice(&self.pos[v].map(f32::from));
                let at = p.lerp(self.bones[self.head].rest * self.grain, ss(0., 128., head as f32));
                let [x, y, z] = at.round().to_array().map(|x| x as i16);
                m.pos[v] = [x, y, z, self.pos[v][3]];
            }
            ends.iter().copied().find(|&b| self.on(v as u32, &[b]) >= 128)
        }).collect();
        m.index[0] = self.index[0].chunks_exact(3).filter(|t| t.iter().any(|&v| cut[v as usize].is_none())).flatten().copied().collect();
        for (v, b) in cut.into_iter().enumerate().filter_map(|(v, b)| Some((v, b?))) {
            let [x, y, z] = (self.bones[b].rest * self.grain).round().to_array().map(|x| x as i16);
            m.pos[v] = [x, y, z, self.pos[v][3]];
            (m.bone[v], m.weight[v]) = ([self.bones[b].up as u8, 0, 0, 0], [255, 0, 0, 0]);
        }
        // лапа росла вдоль тела, в тени подмышки: отвёл её — тень осталась бы пятном
        for v in (0..self.pos.len()).filter(|&v| self.on(v as u32, &ARMS) >= 128) {
            m.pos[v][3] = m.pos[v][3].max(OPEN_AIR);
        }
        let [mesh, _] = m.mesh(None, weapon.filter(|_| arms));
        mesh
    }

    /// Настоящие лапы без тела: на бегу поднимаются к глазам (`lift`). Плечо целиком едет с лапой, за грудью не тянется.
    pub fn limbs(&self) -> Mesh {
        let mut m = Model { index: default(), ..self.clone() };
        m.index[0] = self.index[0].chunks_exact(3).filter(|t| t.iter().any(|&v| self.on(v, &ARMS) >= 128)).flatten().copied().collect();
        for v in 0..self.pos.len() {
            let arm = ARMS[(self.pos[v][0] as f32 * self.bones[ARMS[0]].rest.x < 0.) as usize];
            for b in m.bone[v].iter_mut().filter(|b| !self.under(**b as usize, arm)) {
                *b = arm as u8;
            }
            m.pos[v][3] = m.pos[v][3].max(OPEN_AIR);
        }
        let [mesh, _] = m.mesh(None, None);
        mesh
    }

    /// Лапы перед глазами. За рулём и с петардой пистолет не нужен.
    pub fn paws(&self, weapon: Option<(Weapon, &Model)>) -> Mesh {
        let [mesh, _] = self.arms().mesh(None, weapon);
        mesh
    }

    /// Правая кисть для метки. Сгибаем пальцы один раз, затем вращаем сетку вокруг кончика указательного.
    pub(crate) fn pointer(&self) -> Mesh {
        let wrist = self.bones[8].rest;
        let along = (wrist - self.bones[7].rest).normalize();
        let palm = (self.bones[9].rest - self.bones[13].rest).cross(along).normalize();
        let basis = Mat3::from_cols(-along.cross(palm), -along, palm).transpose();
        let joint = |i: usize| basis * (self.bones[i].rest - wrist);
        let unit = -joint(11).y / 1.9;
        let bend = |i, angle| {
            let q = Quat::from_rotation_x(angle);
            Mat4::from_rotation_translation(q, joint(i) - q * joint(i))
        };
        let mut pose = [Mat4::IDENTITY; 17];
        // Указательный, два согнутых пальца и большой.
        for (root, base, end) in [(9, 0.12, 0.20), (11, -1.22, -1.4), (13, -1.22, -1.4), (15, -0.35, -1.15)] {
            pose[root] = bend(root, base);
            pose[root + 1] = pose[root] * bend(root + 1, end);
        }
        let mut remap = vec![u32::MAX; self.pos.len()];
        let (mut positions, mut normals, mut colors) = (vec![], vec![], vec![]);
        let mut tip = Vec3::ZERO;
        for (v, id) in remap.iter_mut().enumerate() {
            if !(7..=16).contains(&self.bone[v][0]) { continue; }
            let p = basis * (Vec3::from_slice(&self.pos[v].map(f32::from)) / self.grain - wrist);
            if p.y > 1.45 * unit { continue; }
            let n = basis * Vec3::from_slice(&self.nor[v].map(f32::from));
            let (mut point, mut normal) = (Vec3::ZERO, Vec3::ZERO);
            for (bone, weight) in self.bone[v].into_iter().zip(self.weight[v]) {
                if weight == 0 { continue; }
                let tf = pose.get(bone as usize).unwrap_or(&Mat4::IDENTITY);
                point += tf.transform_point3(p) * (weight as f32 / 255.);
                normal += tf.transform_vector3(n) * (weight as f32 / 255.);
            }
            // На срезе предплечья сводим край к центру запястья.
            let radius = (1. - (point.y / unit - 0.65) * 3.).clamp(0., 1.);
            point = Vec3::new(point.x * radius, point.y.min(0.88 * unit), point.z * radius);
            if point.y < tip.y { tip = point; }
            *id = positions.len() as u32;
            positions.push(point);
            normals.push(normal.normalize_or_zero().to_array());
            let [r, g, b, _] = self.color[v];
            colors.push([r as f32 / 255., g as f32 / 255., b as f32 / 255., self.pos[v][3] as f32 / 32767.]);
        }
        let height = 0.88 * unit - tip.y;
        let positions = positions.into_iter().map(|p| ((p - tip) / height).to_array()).collect::<Vec<_>>();
        let mut indices = vec![];
        for tri in self.index[0].chunks_exact(3) {
            let t = [tri[0], tri[1], tri[2]].map(|i| remap[i as usize]);
            if !t.contains(&u32::MAX) { indices.extend(t); }
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
            .with_inserted_indices(Indices::U32(indices))
    }

    /// Одни лапы: кисть, а дальше рукав до края экрана. Сама лапа для глаз не годится: она короткая, а изнутри, где
    /// прижата к телу, на ней дыры и чернота. Рукав — светлая наружная полоска предплечья, отражённая вокруг лапы, пока не
    /// замкнётся, и вдоль неё, пока не уйдёт за край: стыки сходятся сами, шерсть не тянется. За локтем он гнётся к плечу.
    fn arms(&self) -> Model {
        let mut m = Model { index: default(), ..self.clone() };
        for arm in ARMS {
            let (from, way) = (self.bones[arm + 2].rest, self.bones[arm + 1].rest - self.bones[arm + 2].rest);
            let (long, way) = (way.length(), way.normalize());
            let skin: Vec<[u32; 3]> = self.index[0].chunks_exact(3).filter(|t| t.iter().all(|&v| self.on(v, &[arm]) >= 128)).map(|t| [t[0], t[1], t[2]]).collect();
            // сколько от кисти к локтю, 0..1, и куда отошла от кости
            let spot = |v: u32| {
                let [x, y, z, _] = self.pos[v as usize].map(|x| x as f32 / self.grain);
                let p = Vec3::new(x, y, z) - from;
                (p.dot(way) / long, p.reject_from_normalized(way))
            };
            let [low, top] = SLEEVE;
            // лапа слеплена из кусков: шкура — самый большой у предплечья, остальное — перья и клочья
            fn end(root: &mut [u32], mut v: u32) -> u32 {
                while root[v as usize] != v {
                    root[v as usize] = root[root[v as usize] as usize];
                    v = root[v as usize];
                }
                v
            }
            let mut same = HashMap::new();
            let mut root: Vec<u32> = (0..).zip(&self.pos).map(|(v, p)| *same.entry([p[0], p[1], p[2]]).or_insert(v)).collect();
            for t in &skin {
                let to = end(&mut root, t[0]);
                for v in &t[1..] {
                    let from = end(&mut root, *v);
                    root[from as usize] = to;
                }
            }
            // у куска: сколько углов на предплечье, всего и где середина
            let mut lumps = BTreeMap::<u32, (u32, f32, f32)>::new();
            for &v in skin.iter().flatten() {
                let (at, lump) = (spot(v).0, lumps.entry(end(&mut root, v)).or_default());
                *lump = (lump.0 + (low..top).contains(&at) as u32, lump.1 + 1., lump.2 + at);
            }
            let hide = *lumps.iter().max_by_key(|l| l.1.0).unwrap().0;
            let (fur, bits): (Vec<[u32; 3]>, Vec<[u32; 3]>) = skin.iter().partition(|t| end(&mut root, t[0]) == hide);
            let knots: BTreeSet<u32> = fur.iter().flatten().copied().collect();
            let near = |k: f32, wide: f32| knots.iter().copied().filter(move |&v| (spot(v).0 - k).abs() < wide);
            let belt: Vec<u32> = near((low + top) * 0.5, (top - low) * 0.5).collect();
            // полоска — где светлее и цвет ровнее: лампас на стыке стал бы двойным
            let (ax, ay) = way.any_orthonormal_pair();
            let score = |out: Vec3| {
                let (mut open, mut tone) = ([[0f32; 2]; 6], [0f32; 3]);
                for &v in &belt {
                    let r = spot(v).1;
                    let a = r.dot(way.cross(out)).atan2(r.dot(out)) / FRAC_PI_4;
                    if a.abs() < 1. {
                        let bin = &mut open[((a + 1.) * 3.) as usize];
                        *bin = [bin[0] + self.pos[v as usize][3] as f32 / 32767., bin[1] + 1.];
                    }
                    // цвет — с запасом: у стыка треугольники вылезают за полоску
                    if a.abs() < 1.35 {
                        let c = self.color[v as usize];
                        let c = (c[0] as f32 + c[1] as f32 + c[2] as f32) / 765.;
                        tone = [tone[0] + 1., tone[1] + c, tone[2] + c * c];
                    }
                }
                let n = tone[0].max(1.);
                open.iter().map(|b| b[0] / b[1].max(1.)).sum::<f32>() / 6. - 3. * (tone[2] / n - (tone[1] / n).powi(2)).max(0.).sqrt()
            };
            let out = (0..24).map(|i| Vec2::from_angle(i as f32 * PI / 12.)).map(|a| ax * a.x + ay * a.y).map(|out| (score(out), out)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
            let side = way.cross(out);
            let [thin, fat] = SLEEVE.map(|k| {
                let mut all: Vec<f32> = near(k, 0.08).map(|v| spot(v).1).filter(|r| r.dot(side).abs() < r.dot(out)).map(|r| r.length()).collect();
                all.sort_by(f32::total_cmp);
                all[all.len() * 2 / 3]
            });
            // у запястья бывает так же темно, как внутри: тогда рукав начинается на полоску раньше
            let before = low * 2. - top;
            let (dark, all) = near((before + low) * 0.5, (top - low) * 0.5).fold((0, 0), |(d, n), v| (d + (self.pos[v as usize][3] < 1000) as u32, n + 1));
            let first = if dark * 2 > all { -1 } else { 0 };
            let start = if first < 0 { before } else { low };
            // кисть — как есть; перо остаётся целиком или не остаётся вовсе
            let kept = bits.iter().filter(|t| { let l = lumps[&end(&mut root, t[0])]; l.2 / l.1 < (low + top) * 0.5 });
            m.index[0].extend(fur.iter().filter(|t| t.iter().any(|&v| spot(v).0 < start)).chain(kept).flatten());
            // к рукаву лапа подходит его толщиной и цветом: не торчит раструбом, а лампас сходит на нет
            let tones: Vec<[u8; 4]> = belt.iter().filter(|&&v| spot(v).1.angle_between(out) < FRAC_PI_4).map(|&v| self.color[v as usize]).collect();
            let tone: [f32; 3] = std::array::from_fn(|i| tones.iter().map(|c| c[i] as f32).sum::<f32>() / tones.len().max(1) as f32);
            for &v in &knots {
                let (at, r) = spot(v);
                let to = r * 1f32.lerp(thin / r.length().max(0.01), ss(start - 0.25, start, at) * 0.92);
                let near = ss(start - 0.12, start, at);
                for (c, tone) in m.color[v as usize].iter_mut().zip(tone) {
                    *c = (*c as f32).lerp(tone, near) as u8;
                }
                let p = &mut m.pos[v as usize];
                for (p, by) in p.iter_mut().zip((to - r).to_array()) {
                    *p += (by * self.grain).round() as i16;
                }
            }
            for t in &skin {
                for v in t.map(|v| v as usize) {
                    // что держалось за плечо и грудь, держится за предплечье
                    m.bone[v] = self.bone[v].map(|b| if b as usize != arm && self.under(b as usize, arm) { b } else { arm as u8 + 1 });
                }
            }
            for (turn, lap) in (first..=TURNS).flat_map(|turn| (0..4).map(move |lap| (turn, lap))) {
                // вокруг лапы полоска ложится четырежды, через раз в зеркале; вдоль неё так же
                let round = |x: f32, y: f32| [(x, y), (y, x), (-x, -y), (-y, -x)][lap];
                let back = turn % 2 != 0;
                let mut copy = BTreeMap::<u32, u32>::new();
                for t in &fur {
                    let all = t.map(spot);
                    let strip = all.iter().any(|(_, r)| r.dot(side).abs() < r.dot(out));
                    if !strip || all.iter().all(|s| s.0 >= top) || all.iter().all(|s| s.0 <= low) {
                        continue;
                    }
                    let mut new = t.map(|v| *copy.entry(v).or_insert_with(|| {
                        let (i, (at, r)) = (v as usize, spot(v));
                        let at = at.clamp(low, top);
                        // за край полоски не вылезает: стык ровный
                        let (r, a) = (r.length(), r.dot(side).atan2(r.dot(out)).clamp(-FRAC_PI_4, FRAC_PI_4));
                        let n = Vec3::new(self.nor[i][0] as f32, self.nor[i][1] as f32, self.nor[i][2] as f32);
                        let (mut nx, mut ny, mut nz) = (n.dot(out), n.dot(side), n.dot(way));
                        // у стыка свет не ломается: поперёк него нормаль не смотрит
                        nz *= ((at - low).min(top - at) / 0.05).min(1.);
                        let (cut, edge) = (Vec2::from_angle(FRAC_PI_4 * a.signum() + FRAC_PI_2), ((FRAC_PI_4 - a.abs()) / 0.15).min(1.));
                        let over = cut * cut.dot(Vec2::new(nx, ny)) * (1. - edge);
                        (nx, ny) = (nx - over.x, ny - over.y);
                        let u = if back { top - at } else { at - low };
                        let to = if turn <= 0 { low + turn as f32 * (top - low) + u } else { top + ((turn - 1) as f32 * (top - low) + u) * LOOSE };
                        // от кисти к локтю пряди и бугры приглаживаются: повторяясь, они встали бы гребнем
                        let k = ((to - low) / (top - low)).clamp(0., 1.);
                        let flat = r / thin.lerp(fat, (at - low) / (top - low));
                        let r = thin.lerp(fat, k) * (1. + (flat.min(1.3) - 1.) * 1f32.lerp(0.3, k));
                        let (x, y) = round(a.cos() * r, a.sin() * r);
                        // За локтем продлеваем рукав до плеча даже у коротколапых. Число треугольников то же.
                        let end = top + TURNS as f32 * (top - low) * LOOSE;
                        let length = to * long + (20. - end * long) * ((to - 1.5) / (end - 1.5)).max(0.);
                        let p = ((from + way * length + out * x + side * y) * self.grain).round();
                        let (nx, ny) = round(nx, ny);
                        let n = (out * nx + side * ny + way * if back { -nz } else { nz }).normalize_or(out) * 127.;
                        m.pos.push([p.x as i16, p.y as i16, p.z as i16, self.pos[i][3].max(OPEN_AIR)]);
                        m.nor.push([n.x as i8, n.y as i8, n.z as i8, self.nor[i][3]]);
                        m.color.push(self.color[i]);
                        m.extra.push(self.extra[i]);
                        m.lid.push(self.lid[i]);
                        let bend = (ss(0.7, 1.5, to) * 255.) as u8;
                        m.bone.push([arm as u8 + 1, arm as u8, 0, 0]);
                        m.weight.push([255 - bend, bend, 0, 0]);
                        m.far.push(m.pos.len() as u32 - 1);
                        m.pos.len() as u32 - 1
                    }));
                    if back != (lap % 2 == 1) {
                        new.swap(1, 2);
                    }
                    m.index[0].extend(new);
                }
            }
        }
        m
    }

    /// Ствол за плечом следует за грудью, пистолет за тазом, нож за левым бедром.
    /// Ставим после всех поправок позы, в том числе жестов и падения.
    pub(crate) fn stow(&self, who: &str, pose: &mut Pose, inventory: [Option<Weapon>; 3], held: Option<Weapon>) {
        pose.stowed = 0;
        if inventory == [None; 3] {
            return;
        }
        let hip = self.bones[0].rest;
        // У коротконогих поднимаем пояс над землёй. У моли он шире из-за пуха.
        let belt = hip.with_z(hip.z.max(6.2));
        let shoulder = self.bones[ARMS[0]].rest.x;
        let side = match who {
            "mol" => 4.25,
            "zhaba" => 5.65,
            _ => (shoulder + 1.05).max(self.bones[ARMS[0] + 12].rest.x + 1.45),
        };
        for gun in inventory.into_iter().flatten().filter(|&gun| Some(gun) != held) {
            let (bone, at, turn) = match gun {
                Weapon::Ak | Weapon::Rifle => {
                    // Поперёк спины, а у кого пышный хвост или кожура — вдоль левого плеча.
                    let (x, depth, tilt) = match who {
                        "enot" | "lisa" | "blokha" | "opossum" => (-shoulder - 0.15, shoulder + 1.15, 0.49),
                        "zhaba" | "mol" => (0.8, 5.85, 0.68),
                        "golub" | "vorona" | "chayka" => (0.65, 5.1, 0.72),
                        "krot" | "mysh" => (0.65, 4.65, 0.68),
                        _ => (0.65, shoulder + 1., 0.68),
                    };
                    let turn = Quat::from_rotation_y(-tilt) * Quat::from_rotation_x(1.68) * Quat::from_rotation_y(-FRAC_PI_2);
                    (2, Vec3::new(x, -depth, belt.z + 1.55), turn)
                }
                Weapon::Pistol => (0, belt + Vec3::new(side, -1.6, 0.2), Quat::from_rotation_x(-1.25)),
                // У жабы колени разведены почти горизонтально, поэтому нож тоже на поясе.
                Weapon::Knife if who == "zhaba" => (0, belt + Vec3::new(-side, -1.1, 0.95), Quat::from_rotation_x(3.55)),
                Weapon::Knife => (ARMS[1] + 11, belt + Vec3::new(-side, 0.45, 0.25), Quat::from_rotation_x(3.55)),
            };
            let q = Quat::from_vec4(pose.bones[bone * 2]);
            pose.set(STOW + gun as usize, q * turn, pose.spot(bone, at));
            pose.stowed |= 1 << gun as u32;
        }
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
    fn knuckles(&self, hand: usize) -> Vec3 {
        self.bones[hand].rest.lerp(self.bones[hand + 3].rest, 0.7)
    }
    /// Центр правого кулака, за который предмет держится со стороны.
    pub fn fist(&self, pose: &Pose) -> Vec3 {
        let hand = ARMS[0] + 2;
        pose.spot(hand, self.knuckles(hand))
    }
    pub fn head(&self, pose: &Pose) -> Vec3 {
        pose.spot(self.head, self.bones[self.head].rest)
    }
    /// Отступ от глаза до головы. У енота при высоте 11.7 он равен 5.9.
    /// Длинную шею подаём ближе, чтобы видеть ступни, короткую отводим за край кадра.
    pub fn behind(&self) -> f32 {
        5.9 + (11.7 - self.bones[self.head].rest.z).clamp(-1., 0.8) * 1.2
    }
    /// Середина головы на уровне глаз и куда голова повёрнута.
    pub fn face(&self, pose: &Pose) -> (Vec3, Quat) {
        let mid = self.bones[self.head].rest.with_z((self.eyes.x + self.eyes.y) * 0.5);
        (pose.spot(self.head, mid), Quat::from_vec4(pose.bones[self.head * 2]))
    }
    /// Носок правой ноги: за него привязывают кирпич.
    pub fn toe(&self, pose: &Pose) -> Vec3 {
        let b = ARMS[0] + 13;
        pose.spot(b, self.bones[b].rest)
    }
    /// Довернуть готовую позу: кость `root` со всем, что на ней, — вокруг её начала.
    pub fn bend(&self, pose: &mut Pose, root: usize, turn: Quat) {
        let pin = pose.spot(root, self.bones[root].rest);
        for b in 0..BONES {
            // дальше своих костей — висячее на шапке, оно идёт за головой
            if self.under(if b < self.bones.len() { b } else { self.head }, root) {
                let (q, at) = (Quat::from_vec4(pose.bones[b * 2]), pose.spot(b, Vec3::ZERO));
                pose.set(b, turn * q, pin + turn * (at - pin));
            }
        }
    }

    /// При подкате и нырке держим голову и обе лапы со стволом по линии прицела.
    pub fn level_aim(&self, pose: &mut Pose, [face, grip]: [Transform; 2]) {
        for b in 0..BONES {
            if pose.bones[2 * b] == Vec4::ZERO { continue; }
            let turn = if b == self.gun || ARMS.iter().any(|&arm| b < self.bones.len() && self.under(b, arm)) {
                grip
            } else if b >= self.bones.len() || self.under(b, NECK) {
                face
            } else {
                continue;
            };
            let q = Quat::from_vec4(pose.bones[b * 2]);
            let at = pose.spot(b, Vec3::ZERO);
            pose.set(b, turn.rotation * q, turn.transform_point(at));
        }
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
        self.posed(hat, swing, mix, arms, ([Vec2::ZERO; 2], 1., 0.), default())
    }

    /// То же, а ноги согнуты ещё на `legs`: бедро и голень, правая и левая (подкат, нырок, прыжок), бёдра качаются во столько раз
    /// шире, чем в движении, а таз повёрнут вбок от груди: идёт не туда, куда смотрит; `trick` — что лапы делают со стволом: те же движения, что от первого лица, но мельче — лапы короткие.
    pub fn posed(&self, hat: Option<(usize, &Model)>, swing: impl Fn(f32) -> Quat, mix: &[(usize, f32, f32)], arms: Option<((usize, f32), f32, Option<Weapon>)>, (legs, wide, hip): ([Vec2; 2], f32, f32), trick: Trick) -> Pose {
        let (mut raw, mut p, s) = self.blend(mix);
        for (b, turn) in [(0, hip), (1, -hip)] {
            let pin = p[b];
            self.carry(&mut raw, &mut p, b, usize::MAX, pin, pin, Quat::from_rotation_z(turn));
        }
        for leg in ARMS.map(|a| a + 11) {
            let (pin, own) = (p[leg], raw[0].inverse() * raw[leg]);
            let r = raw[0] * Quat::from_scaled_axis(own.to_scaled_axis() * wide) * raw[leg].inverse();
            self.carry(&mut raw, &mut p, leg, usize::MAX, pin, pin, r);
        }
        for (arm, leg) in ARMS.into_iter().zip(legs).filter(|l| l.1 != Vec2::ZERO) {
            // колено гнётся следом за бедром
            let side = raw[arm + 11] * Vec3::X;
            for (b, a) in [(arm + 11, leg.x), (arm + 12, leg.y)] {
                let pin = p[b];
                self.carry(&mut raw, &mut p, b, usize::MAX, pin, pin, Quat::from_axis_angle(side, a));
            }
        }
        let mut mag = trick.mag;
        if let Some(((clip, at), run, weapon)) = arms {
            let (mut q, mut up, _) = self.blend(&[(clip, at, 1.)]);
            let knife = weapon == Some(Weapon::Knife);
            // длинный и на бегу в обеих; нож всегда в одной правой, остальное тело живёт своим движением
            let pace = run;
            let run = if knife { 1. } else if weapon == Some(Weapon::Pistol) || weapon.is_none() { run } else { 0. };
            if let Some(gun) = weapon {
                // нож ложится в кулак, а водит им `guard`
                let mut trick = if knife { default() } else { trick };
                // магазин в лапе: дотянулась не до конца — и он вместе с ней
                let (by, reach) = (trick.mag.truncate(), trick.palm.clamp_length_max(REACH));
                if by != Vec3::ZERO && trick.palm.distance(by) < 3.5 {
                    mag = (reach - (trick.palm - by)).extend(trick.mag.w);
                }
                trick.palm = reach;
                // возится с оружием — смотрит на него
                let (pin, down) = (up[NECK], (trick.turn.length() * 1.2).min(1.) * -0.3);
                self.carry(&mut q, &mut up, NECK, usize::MAX, pin, pin, Quat::from_rotation_x(down));
                // Длинный держат вполоборота: левое плечо вперёд, приклад к правому. Прямо левой до цевья не дотянуться.
                let long = !matches!(gun, Weapon::Pistol | Weapon::Knife);
                if long {
                    // Больше грудь, чем поясница: талию иначе скручивает. Голова и крылья смотрят, куда смотрели,
                    // а кулаки и вовсе остаются на месте.
                    let fists = ARMS.map(|a| (a + 2, Some(up[a + 2]), ASKEW));
                    let free = (NECK..q.len()).filter(|&b| self.bones[b].up == 2 && !ARMS.contains(&b)).map(|b| (b, None, ASKEW));
                    for (b, spot, turn) in [(1, -0.25), (2, -0.75)].map(|(b, k)| (b, None, ASKEW * k)).into_iter().chain(free).chain(fists) {
                        let pin = up[b];
                        self.carry(&mut q, &mut up, b, usize::MAX, pin, spot.unwrap_or(pin), Quat::from_rotation_z(turn));
                    }
                }
                let offset = if long { q[self.gun] * STOCK } else { Vec3::ZERO };
                // трюк — в осях глаза: вправо, вверх, назад
                let eye = Quat::from_rotation_x(PI * 0.5);
                let (axis, grip) = (q[self.gun], up[self.gun]);
                let own = eye * Quat::from_euler(EulerRot::YXZ, trick.turn.x, trick.turn.y, trick.turn.z) * eye.inverse() * axis;
                let at = grip + offset + eye * trick.at * 0.5;
                // с ножом левая остаётся свободной
                for arm in ARMS.into_iter().take(if gun == Weapon::Knife { 1 } else { 2 }) {
                    let (fore, hand) = (arm + 1, arm + 2);
                    let was = up[hand];
                    let place = axis.inverse() * (was - grip);
                    let (shift, turn) = seat(gun, arm, place);
                    let palm = if arm == ARMS[1] { trick.palm } else { Vec3::ZERO };
                    let wrist = at + own * (place + shift + palm);
                    let out = up[fore] - up[arm];
                    self.carry(&mut q, &mut up, hand, usize::MAX, was, wrist, own * turn * axis.inverse());
                    self.limb(&mut q, &mut up, arm, wrist, out);
                    self.follow(&mut q, &mut up, arm);
                }
                let (r, by) = toss(gun, trick.spin, trick.air);
                (q[self.gun], up[self.gun]) = (own * r, at + own * by);
            }
            let throwing = weapon.is_none() && clip == JUMP && trick.turn != Vec3::ZERO;
            if throwing {
                // Бросок из поднятой руки. Ведём всё предплечье с кистью вокруг плеча.
                let arm = ARMS[0];
                let pin = up[arm];
                let turn = Quat::from_euler(EulerRot::ZXY, trick.turn.z, trick.turn.x, trick.turn.y);
                self.carry(&mut q, &mut up, arm, usize::MAX, pin, pin, turn);
            }
            // ствол в лапах скачет вслед за тазом вполсилы: иначе на бегу его трясёт
            let lift = (p[1] - up[1]) * Vec3::new(1., 1., 0.6);
            if knife {
                self.guard(&mut raw, &mut p, &q, &up, trick, pace);
            } else if !throwing && run > 0. {
                self.tote(&mut raw, &mut p, &q, &up);
            }
            for b in (0..raw.len()).filter(|&b| self.above(b)) {
                (raw[b], p[b]) = (q[b].slerp(raw[b], run), (up[b] + lift).lerp(p[b], run));
            }
        }
        Pose { slide: trick.bolt, free: if matches!(arms, Some((.., Some(Weapon::Knife)))) { 1. } else { trick.free }, mag, ..self.wear(raw, p, s, hat, swing) }
    }

    /// На бегу пистолет в одной правой, стволом вверх. Из позы `AIM` берём только кулак с пистолетом.
    fn tote(&self, q: &mut [Quat], p: &mut [Vec3], aim: &[Quat], spot: &[Vec3]) {
        let hold = Quat::from_euler(EulerRot::ZXY, -0.9, 1.05, -0.3);
        let out = Vec3::new(0.9, 0.4, -0.35);
        let (arm, fore, hand) = (ARMS[0], ARMS[0] + 1, ARMS[0] + 2);
        let [a, b, c] = [arm, fore, hand].map(|b| self.bones[b].rest);
        // ствол вверх и чуть наружу, мимо головы; качается вместе с грудью, но втрое слабее
        let own = Quat::IDENTITY.slerp(q[2], 0.3) * hold * aim[self.gun].inverse();
        let palm = own * aim[hand];
        let elbow = p[arm] + q[2] * out.normalize() * a.distance(b);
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

    /// Нож со стороны — та же стойка и тот же удар, что из глаз (`grip`): клинок и левая ладонь повёрнуты одинаково (`held`, `GUARD`),
    /// только кулаки на высоте груди (`FISTS`): из глаз они у самого лица. `aim`, `spot` — поза `AIM`: из неё кулак; `run` — бежит.
    fn guard(&self, q: &mut [Quat], p: &mut [Vec3], aim: &[Quat], spot: &[Vec3], k: Trick, run: f32) {
        let eye = Quat::from_rotation_x(PI * 0.5);
        // удар ведёт плечо: корпус доворачивается следом, а голова смотрит, куда смотрела
        for (b, turn) in [(1, k.at.x * -0.045), (NECK, k.at.x * 0.045)] {
            let pin = p[b];
            self.carry(q, p, b, usize::MAX, pin, pin, Quat::from_rotation_z(turn));
        }
        // качается вместе с грудью, но втрое слабее
        let front = Quat::IDENTITY.slerp(q[2], 0.3) * eye;
        // из глаз остриё сходится к перекрестью само, перспективой, а со стороны его доворачиваем к цели
        let stab = (k.spin.y / PI) * ss(-1.8, 4.45, -k.at.z);
        let inspect = ss(0., 0.39, k.turn.y) * (1. - k.spin.y / PI);
        let angle = k.turn * Vec3::new(0.56, 1., 0.8) - Vec3::new(0., 0.38 * inspect, 0.32 * inspect);
        let own = front * Quat::from_rotation_y(-0.5) * knife_hold(angle.lerp(Vec3::new(-0.96, 1.92, 1.44), stab));
        for (arm, fist) in ARMS.into_iter().zip(FISTS) {
            let (fore, hand, right) = (arm + 1, arm + 2, arm == ARMS[0]);
            let running = (!right && run > 0.).then(|| (q.to_vec(), p.to_vec()));
            let long = self.bones[arm].rest.distance(self.bones[fore].rest) + self.bones[fore].rest.distance(self.bones[hand].rest);
            // правая ходит вокруг плеча и распрямляется, а не едет по прямой: лапа короткая, до груди ей не достать
            let to = if right {
                let swing = Quat::from_euler(EulerRot::YXZ, k.at.x * -0.07, k.at.y * 0.07, 0.) * fist * (1. - k.at.z * 0.04);
                let raised = swing + Vec3::new(0.46, 0.12, -0.1) * inspect;
                raised.lerp(Vec3::new(-0.8, 0.17, -0.6), stab)
            } else {
                fist + k.palm * SWEEP
            };
            let wrist = p[arm] + front * to.clamp_length_max(0.97) * long;
            if right {
                // кулак с ножом — как в `AIM`
                let turn = own * aim[self.gun].inverse();
                for b in (0..q.len()).filter(|&b| b == self.gun || self.under(b, hand)) {
                    (q[b], p[b]) = (turn * aim[b], wrist + turn * (spot[b] - spot[hand]));
                }
            } else {
                let (pin, turn) = (p[hand], front * self.palm(hand, GUARD[1], GUARD[2]) * q[hand].inverse());
                self.carry(q, p, hand, usize::MAX, pin, wrist, turn);
                self.unfold(q, p, hand, OPEN);
            }
            // локоть отходит наружу и вниз
            self.limb(q, p, arm, wrist, Vec3::new(self.bones[arm].rest.x.signum() * 0.8, -0.3, -0.6));
            let bone = self.bones[fore].rest - self.bones[hand].rest;
            // нож ведёт лапа, а не наоборот: гнётся кисть, а не локоть
            let r = if right {
                spare(q[self.gun], q[self.gun].inverse() * q[hand] * bone, p[fore] - p[hand])
            } else {
                let turn = Quat::from_rotation_arc((q[hand] * bone).normalize(), (p[fore] - p[hand]).normalize());
                Quat::IDENTITY.slerp(turn, 1. - 0.7 / turn.angle_between(Quat::IDENTITY).max(0.7))
            };
            for b in (0..q.len()).filter(|&b| right && b == self.gun || self.under(b, hand)) {
                (q[b], p[b]) = (r * q[b], wrist + r * (p[b] - wrist));
            }
            self.follow(q, p, arm);
            if right {
                let g = q[self.gun];
                let (r, by) = toss(Weapon::Knife, k.spin, g.inverse() * front * k.air);
                (q[self.gun], p[self.gun]) = (g * r, p[self.gun] + g * by);
            } else if let Some((was_q, was_p)) = running {
                // на бегу левая наполовину машет
                for b in (0..q.len()).filter(|&b| self.under(b, arm)) {
                    (q[b], p[b]) = (q[b].slerp(was_q[b], run * 0.48), p[b].lerp(was_p[b], run * 0.48));
                }
            }
        }
    }

    /// Предплечье доворачивается за кистью наполовину, иначе запястье скручено фантиком.
    fn follow(&self, q: &mut [Quat], p: &mut [Vec3], arm: usize) {
        let (fore, hand) = (arm + 1, arm + 2);
        let (pin, way, r) = (p[fore], (p[hand] - p[fore]).normalize(), q[hand] * q[fore].inverse());
        let half = (r.xyz().dot(way) * r.w.signum()).atan2(r.w.abs());
        self.carry(q, p, fore, hand, pin, pin, Quat::from_axis_angle(way, half));
    }

    /// Кисть в осях глаза по двум направлениям: куда пальцы и куда большой (от мизинца к указательному).
    fn palm(&self, hand: usize, tips: Vec3, thumb: Vec3) -> Quat {
        let rest = |b: usize| self.bones[b].rest;
        let axes = |tips: Vec3, thumb: Vec3| {
            let (y, z) = (tips.normalize(), tips.cross(thumb).normalize());
            Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))
        };
        axes(tips, thumb) * axes(rest(hand + 3) - rest(hand), rest(hand + 1) - rest(hand + 5)).inverse()
    }

    /// Упор кистью в вертикальную поверхность. Большие пальцы смотрят внутрь.
    fn flat_palm(&self, arm: usize) -> Quat {
        let side = self.bones[arm].rest.x.signum();
        self.palm(arm + 2, Vec3::new(side * 0.1, 0.18, 1.), -Vec3::X * side)
    }

    /// Разжать кулак: каждая фаланга ближе к раскрытой ладони; `curl` — сколько от кулака осталось.
    fn unfold(&self, q: &mut [Quat], p: &mut [Vec3], hand: usize, curl: f32) {
        let was = q.to_vec();
        for b in hand + 1..hand + 9 {
            let up = self.bones[b].up;
            q[b] = q[up] * Quat::IDENTITY.slerp(was[up].inverse() * was[b], curl);
            p[b] = p[up] + q[up] * (self.bones[b].rest - self.bones[up].rest);
        }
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

    /// Рука от плеча до запястья в `wrist`, локтем в сторону `out`; кисть уже там. Не достаёт — плечо подаётся следом,
    /// остальное тянется у локтя.
    fn limb(&self, q: &mut [Quat], p: &mut [Vec3], arm: usize, wrist: Vec3, out: Vec3) {
        let (fore, hand) = (arm + 1, arm + 2);
        let [a, b, c] = [arm, fore, hand].map(|b| self.bones[b].rest);
        let (up, low) = (a.distance(b), b.distance(c));
        let gap = wrist - p[arm];
        let from = p[arm] + gap * 0.4 * (1. - (up + low) * 0.97 / gap.length()).max(0.);
        let (way, far) = ((wrist - from).normalize(), wrist.distance(from));
        let k = (far / (up + low) / 0.97).max(1.);
        let along = ((up * up - low * low) * k * k + far * far) / (2. * far);
        let elbow = from + way * along + out.reject_from(way).normalize() * (up * up * k * k - along * along).max(0.).sqrt();
        let (upper, lower) = (Quat::from_rotation_arc((b - a).normalize(), (elbow - from).normalize()), Quat::from_rotation_arc((c - b).normalize(), (wrist - elbow).normalize()));
        let (pin, was) = (p[arm], q[arm]);
        self.carry(q, p, arm, fore, pin, from, upper * was.inverse());
        let (pin, was) = (p[fore], q[fore]);
        self.carry(q, p, fore, hand, pin, wrist - (wrist - elbow).normalize() * low, lower * was.inverse());
    }

    /// Зафиксировать ладони в осях скелета после поворота плеч. Сначала
    /// правая, затем левая. Свободная рука остаётся в исходной позе.
    pub fn reach(&self, pose: &mut Pose, targets: [Option<Vec3>; 2]) {
        let rest = |b: usize| self.bones[b].rest;
        let (mut q, mut p): (Vec<_>, Vec<_>) = (0..self.bones.len()).map(|b| (Quat::from_vec4(pose.bones[b * 2]), pose.spot(b, rest(b)))).unzip();
        for (arm, target) in ARMS.into_iter().zip(targets) {
            let Some(target) = target else { continue };
            let hand = arm + 2;
            let side = rest(arm).x.signum();
            let palm = self.flat_palm(arm);
            let wrist = target - palm * (self.knuckles(hand) - rest(hand));
            let (was, turn) = (p[hand], palm * q[hand].inverse());
            self.carry(&mut q, &mut p, hand, usize::MAX, was, wrist, turn);
            self.unfold(&mut q, &mut p, hand, 0.35);
            let gap = wrist - p[arm];
            if gap.length_squared() > 1e-5 {
                let out = Vec3::new(side * 0.9, -0.5, -0.7);
                let out = if gap.cross(out).length_squared() < 1e-6 { Vec3::Z } else { out };
                self.limb(&mut q, &mut p, arm, wrist, out);
            }
        }
        for b in 0..q.len() {
            pose.set(b, q[b], p[b] - q[b] * rest(b));
        }
    }

    /// Поднимает лапы к глазам: при `k` 0 они там, где висят у своего тела `body`, при 1 — как в `pose`. `place` — из осей
    /// тела в оси позы. Гнутся суставы, лапы не тянутся.
    pub fn lift(&self, pose: &mut Pose, body: &Pose, place: Mat4, k: f32) {
        let rest = |b: usize| self.bones[b].rest;
        let spin = Quat::from_mat4(&place);
        let ends = |b: usize| [spin * Quat::from_vec4(body.bones[b * 2]), Quat::from_vec4(pose.bones[b * 2])];
        let mut now = [None; BONES];
        for arm in ARMS {
            let (fore, hand) = (arm + 1, arm + 2);
            let [a, z] = ends(hand);
            let wrist = place.transform_point3(body.spot(hand, rest(hand))).lerp(pose.spot(hand, rest(hand)), k);
            now[hand] = Some((a.slerp(z, k), wrist));
            // Ведём локоть от кисти, а плечо от локтя. Даже у короткой лапы при разгибании
            // нет кадра, в котором локоть перескакивает на другую сторону прямой плечо — кисть.
            let mut end = wrist;
            for b in [fore, arm] {
                let [a, z] = ends(b);
                let q = a.slerp(z, k);
                end += q * (rest(b) - rest(b + 1));
                now[b] = Some((q, end));
            }
            // Пальцы идут за кистью, а у птиц веера перьев растут ещё и от плеча и локтя.
            for b in (hand + 1..self.bones.len()).filter(|&b| self.under(b, arm)) {
                let up = self.bones[b].up;
                let ((q, p), [a, z], [ua, uz]) = (now[up].unwrap(), ends(b), ends(up));
                now[b] = Some((q * (ua.inverse() * a).slerp(uz.inverse() * z, k), p + q * (rest(b) - rest(up))));
            }
        }
        for (b, joint) in now.into_iter().enumerate() {
            let Some((q, p)) = joint else { continue };
            pose.set(b, q, p - q * rest(b));
        }
    }

    /// Рукава перед глазами водителя: кисти остаются на руле, а лапы идут от них через локоть к плечам `to` — под глаз, за край
    /// кадра при любом угле обзора. За локтем рукав (`arms`) продолжает предплечье, поэтому поза туловища (`limb`) уводит его вбок.
    pub fn sleeves(&self, pose: &mut Pose, to: [Vec3; 2]) {
        let rest = |b: usize| self.bones[b].rest;
        let (mut q, mut p): (Vec<_>, Vec<_>) = (0..self.bones.len()).map(|b| (Quat::from_vec4(pose.bones[b * 2]), pose.spot(b, rest(b)))).unzip();
        let (q, p) = (&mut q[..], &mut p[..]);
        for (arm, to) in ARMS.into_iter().zip(to) {
            let (fore, hand, side) = (arm + 1, arm + 2, rest(arm).x.signum());
            let wrist = p[hand];
            // локоть — чуть наружу и вниз
            let straight = (to - wrist).normalize();
            let way = (straight + Vec3::new(side * 0.3, 0., -0.3).reject_from_normalized(straight)).normalize();
            let elbow = wrist + way * rest(fore).distance(rest(hand));
            let lower = Quat::from_rotation_arc(q[fore] * (rest(fore) - rest(hand)).normalize(), way) * q[fore];
            let upper = Quat::from_rotation_arc(way, (to - elbow).normalize()) * lower;
            let (pin, was) = (p[fore], q[fore]);
            self.carry(q, p, fore, hand, pin, elbow, lower * was.inverse());
            let (pin, was) = (p[arm], q[arm]);
            self.carry(q, p, arm, fore, pin, elbow + upper * (rest(arm) - rest(fore)), upper * was.inverse());
        }
        for b in 0..q.len() {
            pose.set(b, q[b], p[b] - q[b] * rest(b));
        }
    }

    // Перья птиц растут на руках. У моли и летучей мыши крылья — отдельные ветки груди.
    fn wing_roots(&self, who: &str) -> Vec<usize> {
        match who {
            "golub" | "vorona" | "chayka" => ARMS.to_vec(),
            "mysh" | "mol" => (0..self.bones.len()).filter(|&b| self.bones[b].up == 2 && b != NECK && !ARMS.contains(&b)).collect(),
            _ => vec![],
        }
    }

    /// Из глаз видны те же маховые перья или перепонки, без головы, шапки и туловища.
    pub fn wings(&self, who: &str) -> Mesh {
        let roots = self.wing_roots(who);
        let mut wings = Model { index: default(), ..self.clone() };
        for t in self.index[0].chunks_exact(3) {
            if t.iter().all(|&v| self.on(v, &roots) >= 128) {
                wings.index[0].extend_from_slice(t);
            }
        }
        let [mesh, _] = wings.mesh(None, None);
        mesh
    }

    /// За точку отсчёта берём грудь. Взмах поворачивает всё крыло вокруг плеча,
    /// включая веер перьев. Шея компенсирует наклон тела, морда смотрит вперёд.
    pub fn glide(&self, who: &str, hat: Option<(usize, &Model)>, swing: impl Fn(f32) -> Quat, beat: f32, first: bool) -> Pose {
        let (mut q, mut p, _) = self.blend(&[(IDLE, 0., 1.)]);
        let chest = p[2];
        for at in &mut p {
            *at -= chest;
        }
        let neck = p[NECK];
        self.carry(&mut q, &mut p, NECK, usize::MAX, neck, neck, Quat::from_rotation_x(0.82));
        // Встречный воздух вытягивает пушистый хвост за ногами, вдали от головы.
        if matches!(who, "lisa" | "enot" | "blokha" | "opossum" | "krysa") {
            let mut tail = TAIL;
            while tail + 1 < p.len() && self.bones[tail + 1].up == tail {
                let pin = p[tail];
                let d = (p[tail + 1] - pin).normalize_or(-Vec3::Z);
                let back = Vec3::new(0.08 * beat, -0.38, -1.).normalize();
                self.carry(&mut q, &mut p, tail, usize::MAX, pin, pin, Quat::from_rotation_arc(d, back));
                tail += 1;
            }
        }
        for root in self.wing_roots(who) {
            let side = self.bones[root].rest.x.signum();
            let spread = if ARMS.contains(&root) { 0.82 } else if who == "mol" { 0.32 } else { 0. };
            let turn = Quat::from_rotation_z(-side * beat) * Quat::from_rotation_y(-side * spread);
            let origin = self.bones[root].rest;
            let pin = origin - self.bones[2].rest + if first { Vec3::X * (side * 4.5) } else { Vec3::ZERO };
            for b in (root..q.len()).filter(|&b| self.under(b, root)) {
                q[b] = turn;
                p[b] = pin + turn * (self.bones[b].rest - origin);
            }
        }
        self.wear(q, p, Vec3::new(1., 1., 0.), hat, swing)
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
        if let Some((feet, k)) = d.feet {
            for (leg, to) in ARMS.map(|a| a + 11).into_iter().zip(feet) {
                // колени врозь, носок вверх: ступня на педали
                let (foot, was) = (leg + 2, p[leg + 2]);
                let to = was.lerp(to, k);
                let turn = Quat::IDENTITY.slerp(Quat::from_rotation_x(0.75) * q[foot].inverse(), k);
                self.carry(q, p, foot, usize::MAX, was, to, turn);
                self.limb(q, p, leg, to, Vec3::new(self.bones[leg].rest.x.signum() * 2.5, 0.5, 1.));
            }
        }
        // крылья и усики — назад: салон узкий, двери рядом
        for b in (39..q.len()).filter(|&b| self.bones[b].up < 39) {
            bend(q, p, b, Quat::from_rotation_z(-self.bones[b].rest.x.signum()));
        }
        bend(q, p, 1, d.lean);
        bend(q, p, NECK, d.look);
        if hat.is_none() {
            let side = q[self.head] * Vec3::X;
            ARMS.map(|a| a - 1).into_iter().for_each(|ear| bend(q, p, ear, Quat::from_axis_angle(side, d.wind)));
        }
        let (back, fist) = (aim[self.gun].inverse(), ARMS[0] + 2);
        for (k, arm) in ARMS.into_iter().enumerate() {
            let (hand, left) = (arm + 2, k == 1);
            let (rim, roll) = d.hands[k];
            // кость правого кулака относительно обода; у левого — в зеркале. На рукояти он сидит, как в `seat`
            let grip = back * (spot[fist] - spot[self.gun]);
            let (shift, turn) = if d.gun == Some(k) { seat(Weapon::Pistol, ARMS[0], grip) } else { default() };
            let held = |b: usize| {
                let (r, o) = (turn * back * aim[b], grip + shift + turn * (back * (spot[b] - spot[fist])) - HANDLE);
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
            let (at, frame, k) = d.rim[k];
            if k > 0. {
                let ([along, under, curl, round], side) = (HUG, if left { -1. } else { 1. });
                let rest = |b: usize| self.bones[b].rest;
                let y = (rest(hand + 3) - rest(hand)).normalize();
                let z = y.cross(rest(hand + 1) - rest(hand + 5)).normalize() * side;
                let turn = self.palm(hand, frame * Vec3::new(side * round.sin(), round.cos(), 0.), frame * Vec3::Z);
                let (pin, put) = (p[hand], p[hand].lerp(at - turn * (y * along - z * under), k));
                let r = q[hand].slerp(turn, k) * q[hand].inverse();
                self.carry(q, p, hand, usize::MAX, pin, put, r);
                self.unfold(q, p, hand, 1f32.lerp(curl, k));
            }
            let wrist = p[hand];
            self.limb(q, p, arm, wrist, Vec3::new(if left { -0.8 } else { 0.8 }, -0.3, -0.7));
        }
        let mut free = 0.;
        if let Some(k) = d.gun {
            let (at, own) = d.hands[k];
            (q[self.gun], p[self.gun]) = (own, at - own * HANDLE);
            // пальцы огибают рукоять только у той лапы, что её держит
            free = if k == 0 { 1. } else { -1. };
        }
        Pose { gun: d.gun.map_or(0, |_| -self.gun_index()), free, ..self.wear(turn, place, Vec3::new(1., 1., 0.), hat, swing) }
    }

    /// Поза для `paws` в осях пистолета: пальцы сжаты, как в `AIM` (кадр `at`), кисти лежат по `HOLD`, а на бегу левая машет по `SWING`.
    /// Плечи — под глазом, за краем экрана: туда смотрит предплечье, а до края его продолжает рукав (`arms`).
    /// `eye` — из осей глаза в оси пистолета.
    pub fn grip(&self, at: f32, eye: Mat4, h: Hands) -> Pose {
        let (mut q, mut p, _) = self.blend(&[(AIM, at, 1.)]);
        let (turn, from) = (q[self.gun].inverse(), p[self.gun]);
        for (q, p) in q.iter_mut().zip(&mut p) {
            (*q, *p) = (turn * *q, turn * (*p - from));
        }
        let (q, p) = (&mut q[..], &mut p[..]);
        let rest = |b: usize| self.bones[b].rest;
        // на сколько и вокруг чего кисть довернула нож
        let mut bent = (Quat::IDENTITY, Vec3::ZERO);
        for (arm, hold) in ARMS.into_iter().zip(&HOLD) {
            let (fore, hand, right) = (arm + 1, arm + 2, arm == ARMS[0]);
            let was = (q[hand], p[hand]);
            // пустая правая — отражение левой, и машут они не в такт
            let hold = if h.bare { &HOLD[1] } else { hold };
            let (flip, sway) = if right { (Vec3::new(-1., 1., 1.), -h.swing) } else { (Vec3::ONE, h.swing) };
            let (shift, turn) = h.weapon.map_or_else(|| (hold.shift, Quat::from_euler(EulerRot::ZXY, hold.turn[0], hold.turn[1], hold.turn[2])), |gun| seat(gun, arm, was.1));
            let mut palm = turn * was.0;
            let mut wrist = was.1 + shift;
            if h.bare || !right && !matches!(h.weapon, Some(Weapon::Ak | Weapon::Rifle)) {
                let knife = h.weapon == Some(Weapon::Knife);
                let [place, tips, thumb] = [0, 1, 2].map(|k| {
                    let swing = if h.bare { &PUMP } else { &SWING };
                    let swing = swing[0][k].lerp(swing[1][k], sway * 0.5 + 0.5);
                    if h.bare { return flip * swing + if k == 0 { h.trick.at } else { Vec3::ZERO } }
                    if !knife { return swing }
                    let guard = GUARD[k].lerp(swing, 0.48 * h.run);
                    if k == 0 { guard + h.trick.palm + Vec3::new(0.1, 0.25, -0.55) * sway } else { guard }
                });
                let free = Quat::from_mat4(&eye) * self.palm(hand, tips, thumb);
                let k = if knife || h.bare { 1. } else { h.run };
                (palm, wrist) = (palm.slerp(free, k), wrist.lerp(eye.transform_point3(place), k));
            }
            if !right && h.weapon != Some(Weapon::Knife) {
                (palm, wrist) = (Quat::from_rotation_y(h.trick.curl) * palm, wrist + h.trick.palm);
            }
            // При броске локоть согнут под кистью, рукав уходит вниз из кадра.
            let shoulder = if h.grasp.is_some() && right { Vec3::new(5.6, -14., 1.) } else { hold.shoulder[0] };
            // В стойке с ножом локоть ближе к корпусу, на взмахе отходит наружу.
            let shoulder = if right && h.weapon == Some(Weapon::Knife) {
                Vec3::new(6.05, -8.2, 2.8).lerp(shoulder, ss(0., 4., h.trick.at.length()))
            } else { shoulder };
            if let Some(grasp) = h.grasp {
                // Кулак тянется к точке захвата, локоть следует за ним. У разных чушпанов
                // длина пальцев разная, поэтому совмещаем костяшки, а не запястья.
                let center = eye.transform_point3(grasp[usize::from(!right)]);
                if let Some(face) = h.brace {
                    palm = Quat::from_mat4(&eye) * face * self.flat_palm(arm);
                } else {
                    let toward = (eye.transform_point3(shoulder) - center).normalize();
                    let forearm = palm * (rest(fore) - rest(hand)).normalize();
                    palm = Quat::from_rotation_arc(forearm, toward) * palm;
                }
                wrist = center - palm * (self.knuckles(hand) - rest(hand));
            }
            self.carry(q, p, hand, usize::MAX, was.1, wrist, palm * was.0.inverse());
            let curl = if h.brace.is_some() { 0.35 } else if h.bare { 1. } else if right { 1. - h.open * 0.86 } else if h.weapon == Some(Weapon::Knife) { OPEN } else { 1. };
            if curl < 1. {
                self.unfold(q, p, hand, curl);
            }
            if right {
                // указательный растёт из кисти первым
                let knuckle = p[hand + 1];
                self.carry(q, p, hand + 1, usize::MAX, knuckle, knuckle, Quat::from_rotation_z(h.pull * 0.4));
            }
            let to = eye.transform_point3(if h.bare { flip } else { Vec3::ONE } * shoulder.lerp(hold.shoulder[1], h.run));
            let want = (to - wrist).normalize();
            let blade = right && h.weapon == Some(Weapon::Knife);
            if blade {
                // лапа всегда идёт от плеча: дальше, чем гнётся запястье, доворачивается кисть вместе с ножом
                bent = (spare(Quat::IDENTITY, palm * (rest(fore) - rest(hand)), want), wrist);
                self.carry(q, p, hand, usize::MAX, wrist, wrist, bent.0);
                palm = bent.0 * palm;
            }
            let calm = palm * (rest(fore) - rest(hand)).normalize();
            // С ножом кисть доворачивается на взмахе, а вытянутое предплечье идёт от плеча.
            let limit = if blade { 1.15 } else { BEND };
            let bend = Quat::IDENTITY.slerp(Quat::from_rotation_arc(calm, want), limit / calm.angle_between(want).max(limit));
            let way = bend * calm;
            let lower = Quat::from_axis_angle(way, if h.bare { 0. } else { hold.twist * (1. - h.run) }) * bend * palm;
            let elbow = wrist + way * rest(fore).distance(rest(hand));
            // за локтем рукав продолжает предплечье и сворачивает к плечу
            let upper = Quat::from_rotation_arc(way, (to - elbow).normalize()) * lower;
            let (pin, was) = (p[fore], q[fore]);
            self.carry(q, p, fore, hand, pin, elbow, lower * was.inverse());
            let (pin, was) = (p[arm], q[arm]);
            self.carry(q, p, arm, fore, pin, elbow + upper * (rest(arm) - rest(fore)), upper * was.inverse());
        }
        if let Some(gun) = h.weapon {
            // нож лежит поперёк, вверх подлетает в осях глаза
            let air = if gun == Weapon::Knife { Quat::from_mat4(&eye) * h.trick.air } else { h.trick.air };
            let (own, at) = toss(gun, h.trick.spin, air);
            (q[self.gun], p[self.gun]) = (bent.0 * own, bent.1 + bent.0 * (at - bent.1));
        }
        let pose = pack(q, p, self.bones.iter().map(|b| b.rest), Vec4::new(1., 1., 1., 0.));
        Pose { slide: h.trick.bolt, free: if h.weapon == Some(Weapon::Knife) { 1. } else { h.trick.free }, mag: h.trick.mag, ..pose }
    }
}

/// Клинок вдоль +y до наклона рукояти в tools/guns.mjs. Сначала вращаем
/// вокруг собственной оси, затем направляем остриё в глубину и в сторону.
pub(crate) fn knife_hold(turn: Vec3) -> Quat {
    Quat::from_euler(EulerRot::ZXY, 0.99 + turn.z, -0.36 + turn.y, -0.93 + turn.x) * Quat::from_rotation_x(-1.165)
}

/// На сколько довернуть нож вместе с кистью, чтобы запястье не ломалось: `own` — как он повёрнут, `calm` — где в его осях локоть
/// у прямой кисти, `want` — где локоть на самом деле. Настоящая кисть гнётся вдоль клинка (`WRIST`), а поперёк — едва (`FLEX`).
/// Вокруг предплечья лапа крутится свободно: этим клинок возвращается туда, куда бил.
fn spare(own: Quat, calm: Vec3, want: Vec3) -> Quat {
    let (calm, want) = (calm.normalize(), want.normalize());
    // поперёк клинка и вдоль него
    let bend = |v: Vec3| Vec2::new(v.x.clamp(-1., 1.).asin(), (-v.z).atan2(-v.y));
    let rest = bend(calm);
    let local = own.inverse() * want;
    let mut offset = (bend(local) - rest).clamp(Vec2::new(-FLEX, WRIST[0]), Vec2::new(FLEX, WRIST[1]));
    // Рядом с осью X и на переходе от −π к π угол вдоль клинка
    // неустойчив. Плавно распрямляем кисть, остальное делает предплечье.
    offset.y *= ss(0., 0.85, local.y.min(0.).hypot(local.z));
    let k = rest + offset;
    let to = Vec3::new(k.x.sin(), -k.x.cos() * k.y.cos(), -k.x.cos() * k.y.sin());
    let turn = Quat::from_rotation_arc((own * to).normalize(), want);
    let (from, way) = ((turn * own * POINT).reject_from(want), (own * POINT).reject_from(want));
    // Вдоль лапы проекция клинка исчезает. Не даём знаку скалярного произведения
    // перевернуть кисть на пол-оборота, пока клинок проходит эту точку.
    Quat::from_axis_angle(want, from.cross(way).dot(want).atan2((from.dot(way) + 0.15).max(0.12))) * turn
}

/// Оружие само по себе, без лап: поворот и сдвиг в его же осях. Пистолет крутится на пальце у спуска, длинный — у середины.
fn toss(gun: Weapon, spin: Vec3, air: Vec3) -> (Quat, Vec3) {
    let pin = match gun {
        Weapon::Pistol => Vec3::new(0., 1.75, -0.45),
        Weapon::Knife => Vec3::Y * 0.17 - POINT * 1.6,
        _ => Vec3::new(0., 3.5, 0.5),
    };
    let r = Quat::from_euler(EulerRot::ZXY, spin.x, spin.y, -spin.z);
    (r, pin - r * pin + air)
}

/// Повороты и места костей → то, что понимает шейдер.
fn pack(q: &[Quat], p: &[Vec3], rest: impl IntoIterator<Item = Vec3>, squash: Vec4) -> Pose {
    let mut pose = Pose { bones: [Vec4::ZERO; BONES * 2], squash, lid: 0., slide: 0., gun: 0, free: 0., mag: Vec4::ZERO, view_scale: Vec2::ONE, peek: 0., stowed: 0 };
    for (b, rest) in rest.into_iter().enumerate() {
        pose.set(b, q[b], p[b] - q[b] * rest);
    }
    pose
}

/// Одна точка трижды, одна кость на месте.
fn speck() -> Model {
    Model { grain: 1., pos: vec![[0; 4]], nor: vec![[0, 0, 127, 0]], color: vec![[0; 4]], extra: vec![[0; 4]], lid: vec![[0; 4]], eyes: Vec2::ZERO, girth: 0., bone: vec![[0; 4]], weight: vec![[255, 0, 0, 0]], far: vec![0], index: [vec![0; 3], vec![], vec![]], head: 0, gun: 0, stride: [1.; 2], bones: vec![Bone { up: 0, ear: false, rest: Vec3::ZERO }], clips: vec![], seats: vec![], anim: vec![] }
}

/// Пустышка для прогрева шейдера.
pub fn blank() -> (Mesh, Pose) {
    let mut bones = [Vec4::ZERO; BONES * 2];
    bones[0] = Vec4::W;
    (speck().mesh(None, None)[0].clone(), Pose { bones, squash: Vec4::new(1., 1., 1., 0.), lid: 0., slide: 0., gun: 0, free: 0., mag: Vec4::ZERO, view_scale: Vec2::ONE, peek: 0., stowed: 0 })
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
#[derive(Asset, TypePath, Clone)]
pub struct Clay {
    /// Во что окрашен целиком: мокрый синеет; прозрачность — четвертями, как у `Sheet3d`.
    pub tint: LinearRgba,
    pub light: Light,
    pub pose: Pose,
    pub buffers: Option<Arc<SkinBuffers>>,
    pub ink: bool,
    /// Рисовать после прохода глубины кузова, когда видны только части водителя в окнах.
    pub rally_driver: bool,
    /// Смотрят вплотную: видно и с изнанки (на своё тело — сверху, сквозь ворот), и стекло коллиматора.
    pub open: bool,
}

/// Контур; вплотную; целиком непрозрачный — без вырезок и долей, тогда закрытое видеокарта отбрасывает (`space::Lay`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ink {
    ink: bool,
    open: bool,
    whole: bool,
    mirrored: bool,
    rally: bool,
}
impl Ink {
    fn new(ink: bool, open: bool, tint: LinearRgba, view_scale: Vec2) -> Self {
        Self { ink, open, whole: !ink && !open && tint.alpha >= 1., mirrored: view_scale.x < 0., rally: false }
    }
}
impl Clay {
    fn pipeline(&self, open: bool, tint: LinearRgba, scale: Vec2) -> Ink {
        // В ралли водитель мигает вместе с машиной. Оставляем покрытие MSAA
        // и при полной видимости, чтобы не собирать новый шейдер посреди заезда.
        let mut key = Ink::new(self.ink, open, tint, scale);
        if self.rally_driver {
            key.whole = false;
            key.rally = true;
        }
        key
    }
}

/// Одна фигура, два материала (тело и тушь), одна копия данных на GPU.
/// В мире-тени нет RenderDevice, а неподвижным моделям обновления не нужны.
pub(crate) struct SkinBuffers {
    pose: Buffer,
    tint: Buffer,
    light: Buffer,
    // Между обновлением игры и извлечением для рендера фигура может долго быть вне кадра.
    shade_changed: AtomicBool,
}

impl SkinBuffers {
    fn new(device: &RenderDevice, pose: &Pose, tint: LinearRgba, light: &Light) -> Self {
        Self {
            pose: uniform(device, pose),
            tint: uniform(device, &tint),
            light: uniform(device, light),
            shade_changed: AtomicBool::new(false),
        }
    }
}

impl Clay {
    pub(crate) fn figure(device: Option<&RenderDevice>, pose: Pose, light: Light) -> Self {
        let tint = LinearRgba::WHITE;
        let buffers = device.map(|d| Arc::new(SkinBuffers::new(d, &pose, tint, &light)));
        Self { buffers, tint, light, pose, ink: false, open: false, rally_driver: false }
    }

    pub(crate) fn pair(self, clays: &mut Assets<Self>) -> [Handle<Self>; 2] {
        let outline = Self { ink: true, ..self.clone() };
        [clays.add(self), clays.add(outline)]
    }

    /// Уведомляем Bevy только при смене варианта шейдера. Позу хранит тело,
    /// его контур читает те же буферы с теми же границами видимости.
    pub(crate) fn animate(mut c: AssetMut<Self>, pose: &Pose, tint: LinearRgba, open: bool) {
        let open = open && !c.ink;
        let Some(gpu) = &c.buffers else {
            (c.pose, c.tint, c.open) = (pose.clone(), tint, open);
            return;
        };
        if c.tint != tint {
            gpu.shade_changed.store(true, Ordering::Relaxed);
        }
        let data = if c.pipeline(c.open, c.tint, c.pose.view_scale) == c.pipeline(open, tint, pose.view_scale) {
            c.bypass_change_detection()
        } else {
            &mut *c
        };
        if data.ink {
            // Кости общие с телом, но порядок обхода граней выбирается для каждого материала.
            data.pose.view_scale = pose.view_scale;
        } else {
            data.pose.clone_from(pose);
        }
        (data.tint, data.open) = (tint, open);
    }

    pub(crate) fn relight(c: &mut AssetMut<Self>, light: &Light) {
        if c.light == *light {
            return;
        }
        if let Some(gpu) = &c.buffers {
            gpu.shade_changed.store(true, Ordering::Relaxed);
            c.bypass_change_detection().light = *light;
        } else {
            c.light = *light;
        }
    }
}

/// После проверки видимости и до отрисовки. Анимация и физика вне кадра не останавливаются.
pub(crate) fn upload_poses(
    skins: Extract<Query<(&ViewVisibility, &MeshMaterial2d<Clay>)>>,
    clays: Extract<Res<Assets<Clay>>>,
    queue: Res<RenderQueue>,
    mut bytes: Local<Vec<u8>>,
) {
    for (visible, handle) in &skins {
        if !visible.get() {
            continue;
        }
        let Some(c) = clays.get(&handle.0).filter(|c| !c.ink) else { continue };
        let Some(gpu) = &c.buffers else { continue };
        upload(&queue, &gpu.pose, &c.pose, &mut bytes);
        if gpu.shade_changed.swap(false, Ordering::Relaxed) {
            upload(&queue, &gpu.tint, &c.tint, &mut bytes);
            upload(&queue, &gpu.light, &c.light, &mut bytes);
        }
    }
}

fn upload<T: ShaderType + encase::internal::WriteInto>(queue: &RenderQueue, buffer: &Buffer, value: &T, bytes: &mut Vec<u8>) {
    bytes.clear();
    encase::UniformBuffer::new(&mut *bytes).write(value).unwrap();
    queue.write_buffer(buffer, 0, bytes);
}

/// Как у `#[uniform]`, но буфер костей можно привязать один раз и дальше только перезаписывать.
fn uniform<T: ShaderType + encase::internal::WriteInto>(device: &RenderDevice, value: &T) -> Buffer {
    let mut bytes = encase::UniformBuffer::new(Vec::new());
    bytes.write(value).unwrap();
    device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("Clay"),
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        contents: bytes.as_ref(),
    })
}

impl AsBindGroup for Clay {
    type Data = Ink;
    type Param = ();

    fn label() -> &'static str { "Clay" }
    fn bind_group_data(&self) -> Ink { self.pipeline(self.open, self.tint, self.pose.view_scale) }

    fn bind_group_layout_entries(_: &RenderDevice, _: bool) -> Vec<BindGroupLayoutEntry> {
        BindGroupLayoutEntries::with_indices(ShaderStages::VERTEX_FRAGMENT, (
            (2, uniform_buffer::<LinearRgba>(false)),
            (3, uniform_buffer::<Light>(false)),
            (4, uniform_buffer::<Pose>(false)),
        )).to_vec()
    }

    fn build_bind_group(&self, _: &BindGroupLayout, device: &RenderDevice, _: &mut (), _: bool, out: &mut BindGroupBuilder) -> Result<(), AsBindGroupError> {
        let fixed;
        let gpu = match &self.buffers {
            Some(gpu) => &**gpu,
            None => {
                fixed = SkinBuffers::new(device, &self.pose, self.tint, &self.light);
                &fixed
            }
        };
        out.push((2, UnpreparedBindingResource::Buffer(gpu.tint.clone())));
        out.push((3, UnpreparedBindingResource::Buffer(gpu.light.clone())));
        out.push((4, UnpreparedBindingResource::Buffer(gpu.pose.clone())));
        Ok(())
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
        if self.rally_driver { AlphaMode2d::Mask(0.5) } else { AlphaMode2d::Opaque }
    }
    fn specialize(_: &Material2dPipeline, d: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, key: Material2dKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        let Ink { ink, open, whole, mirrored, rally } = key.bind_group_data;
        if rally && let Some(f) = &mut d.fragment {
            f.shader_defs.push("RALLY".into());
        }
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
            if whole {
                defs.push("SOLID".into());
            } else if d.multisample.count == 1 {
                defs.push("SINGLE".into());
            }
        }
        // тушь заодно закрывает дыры: сквозь рукав видна она, а не двор. В картинке без туши (`look.rs`, только ей нужен
        // запас яркости) вместо неё — изнанка самого чушпана
        let real = key.mesh_key.target_format() == TextureFormat::Rgba16Float;
        if mirrored {
            d.primitive.front_face = bevy::render::render_resource::FrontFace::Cw;
        }
        d.primitive.cull_mode = if ink { Some(Face::Front) } else if real || open { None } else { Some(Face::Back) };
        d.multisample.alpha_to_coverage_enabled = d.multisample.count > 1 && !whole;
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
    fn every_pointer_turns_around_its_tip() {
        for c in CHARACTERS {
            let mesh = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key))).pointer();
            let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            let mut bounds = [Vec3::MAX, Vec3::MIN];
            let mut tip = false;
            for v in mesh.indices().unwrap().iter() {
                let p = Vec3::from(pos[v]);
                assert!(p.is_finite() && (0.0..=1.001).contains(&p.y), "{}: {p}", c.key);
                tip |= p == Vec3::ZERO;
                bounds = [bounds[0].min(p), bounds[1].max(p)];
            }
            let size = bounds[1] - bounds[0];
            assert!(tip && size.y > 0.95 && size.z > 0.1 && size.x > 0.1, "{}: {size}", c.key);
        }
    }

    #[test]
    fn common_target_covers_the_feet_and_keeps_the_face_above_ground() {
        use crate::minigames::{hit::Target, moves::{compress, stance}};
        for c in CHARACTERS {
            let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
            for (clip, low) in [(AIM, 0.), (SIT, 1.)] {
                let pose = m.pose(None, |_| Quat::IDENTITY, &[(clip, 0., 1.)], None);
                let target = Target::runner(Vec2::ZERO, low);
                for leg in ARMS.map(|arm| arm + 11) {
                    let ankle = pose.spot(leg + 2, m.bones[leg + 2].rest);
                    let x = ankle.x * pose.squash.x;
                    let hit = target.intersect(Vec3::new(x, -30., 0.8), Vec3::Y);
                    assert!(hit.is_some_and(|h| !h.head), "{}: стопа {x}, присед {low}", c.key);
                }
            }
            for k in 0..3 {
                let mut form = [0.; 4];
                form[k] = 1.;
                let (mut base, legs, level) = stance(form, 0.);
                compress(&mut base, Vec3::ZERO, 0., form);
                let mut pose = m.posed(None, |_| Quat::IDENTITY, &[(AIM, 0., 1.)], Some(((AIM, 0.), 0., Some(Weapon::Pistol))), (legs, 1., 0.), default());
                m.level_aim(&mut pose, level);
                for spot in [m.head(&pose), m.nose(&pose, Weapon::Pistol)] {
                    let p = base.transform_point(spot);
                    assert!(p.z > 0., "{}: поза {k}, {p:?}", c.key);
                }
            }
        }
    }

    #[test]
    fn glide_wings_follow_the_same_joints_in_both_views() {
        for c in CHARACTERS {
            let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
            let roots = m.wing_roots(c.key);
            assert_eq!(winged(c.key), !roots.is_empty(), "{}", c.key);
            let pose = |beat| m.glide(c.key, None, |_| Quat::IDENTITY, beat, false);
            let (up, down) = (pose(0.4), pose(-0.4));
            assert!(m.head(&up).is_finite());
            if roots.is_empty() { continue; }
            let mesh = m.wings(c.key);
            let mut moving = [0; 2];
            for v in mesh.indices().unwrap().iter() {
                assert!(m.on(v as u32, &roots) >= 128);
                let p = Vec3::from_slice(&m.pos[v].map(|x| x as f32 / m.grain));
                let b = m.bone[v][0] as usize;
                if up.spot(b, p).distance(down.spot(b, p)) > 3. {
                    moving[usize::from(p.x > 0.)] += 1;
                }
            }
            assert!(moving.into_iter().all(|n| n > 100), "{}: {moving:?}", c.key);
        }
    }

    #[test]
    fn fur_keeps_edges_and_skips_bare_triangles() {
        let extra = [0, 89, 90, 255].map(|v| [0, 0, 0, v]);
        let mut nor = [[0; 4]; 4];
        nor[3][3] = 32;
        assert!(!has_fur(&[0, 1, 1], &extra, &nor));
        assert!(has_fur(&[0, 1, 2], &extra, &nor));
        assert!(!has_fur(&[3, 3, 3], &extra, &nor));
    }

    #[test]
    fn compact_fur_preserves_every_visible_triangle_in_order() {
        let hat = Model::new(&crate::art::raw("clay/ush.png"));
        let guns = Model::new(&crate::art::raw("clay/guns.png"));
        for c in CHARACTERS {
            let body = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
            let ([_, far], coat) = body.layers(Some((1, &hat)), Some((Weapon::Rifle, &guns)), true);
            let Some(VertexAttributeValues::Unorm8x4(extra)) = far.attribute(EXTRA) else { panic!() };
            let Some(VertexAttributeValues::Snorm8x4(nor)) = far.attribute(NOR) else { panic!() };
            let full: Vec<_> = far.indices().unwrap().iter().collect();
            let expected: Vec<_> = full.chunks_exact(3)
                .filter(|t| t.iter().any(|&i| nor[i][3] < 32 && extra[i][3] >= 90))
                .flatten().copied().collect();
            if expected.is_empty() || expected.len() == full.len() {
                assert!(coat.is_none());
                continue;
            }
            let coat = coat.unwrap();
            let stride = far.get_vertex_size() as usize;
            let (a, b) = (far.create_packed_vertex_buffer_data(), coat.create_packed_vertex_buffer_data());
            let actual = coat.indices().unwrap();
            assert_eq!(expected.len(), actual.len(), "{}", c.key);
            for (i, j) in expected.into_iter().zip(actual.iter()) {
                assert_eq!(&a[i * stride..(i + 1) * stride], &b[j * stride..(j + 1) * stride], "{}", c.key);
            }
        }
    }

    #[test]
    fn skin_layers_follow_pose_light_and_view_without_device() {
        let (_, mut pose) = blank();
        let mut clays = Assets::default();
        let pair = Clay::figure(None, pose.clone(), default()).pair(&mut clays);
        let mut light = Light::default();
        light.veil = Vec4::ONE;
        let tint = LinearRgba::WHITE.with_alpha(0.75);
        pose.lid = 0.5;
        for (i, handle) in pair.iter().enumerate() {
            let mut c = clays.get_mut(handle).unwrap();
            Clay::relight(&mut c, &light);
            Clay::animate(c, &pose, tint, true);
            let c = clays.get(handle).unwrap();
            assert_eq!((c.ink, c.open, c.pose.lid, c.tint), (i == 1, i == 0, 0.5, tint));
            assert!(c.light == light);
        }
    }

    #[test]
    fn rally_blink_reuses_the_starting_pipeline() {
        let (_, pose) = blank();
        let mut driver = Clay::figure(None, pose, Light::default());
        driver.rally_driver = true;
        for ink in [false, true] {
            driver.ink = ink;
            driver.tint.alpha = 0.5;
            let first = driver.bind_group_data();
            for alpha in [0., 0.25, 0.75, 1.] {
                driver.tint.alpha = alpha;
                assert!(first == driver.bind_group_data());
            }
        }
    }

    #[test]
    fn pipeline_depends_on_opacity_and_open_edges_not_hue() {
        let solid = Ink::new(false, false, LinearRgba::WHITE, Vec2::ONE);
        assert!(solid == Ink::new(false, false, LinearRgba::BLACK, Vec2::ONE));
        assert!(solid != Ink::new(false, false, LinearRgba::WHITE, Vec2::new(-1., 1.)));
        assert!(solid != Ink::new(false, true, LinearRgba::WHITE, Vec2::ONE));
        assert!(solid != Ink::new(false, false, LinearRgba::WHITE.with_alpha(0.75), Vec2::ONE));
        assert!(Ink::new(true, false, LinearRgba::WHITE, Vec2::ONE) == Ink::new(true, false, LinearRgba::WHITE.with_alpha(0.75), Vec2::ONE));
    }

    fn cast() -> impl Iterator<Item = (&'static str, Model)> {
        CHARACTERS.iter().map(|c| (c.key, Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)))))
    }

    #[test]
    fn stowed_weapons_follow_their_bones_and_leave_the_hand_free() {
        use crate::minigames::weapons::Arms;
        let mut arms = Arms::new(Weapon::Rifle);
        arms.take(Weapon::Pistol);
        let all = arms.inventory(7);
        assert_eq!(all, [Some(Weapon::Rifle), Some(Weapon::Pistol), Some(Weapon::Knife)]);
        assert_eq!(arms.inventory(2), [None, Some(Weapon::Pistol), None]);
        for (who, m) in cast() {
            let mut pose = m.pose(None, |_| Quat::IDENTITY, &[(IDLE, 0., 1.)], None);
            let hand = pose.spot(m.gun, Vec3::Y);
            m.stow(who, &mut pose, all, None);
            assert_eq!(pose.spot(m.gun, Vec3::Y), hand);
            assert_eq!(pose.stowed, 0b1110);
            // Оба конца оружия неподвижны относительно своей кости на всём шаге.
            let knife = if who == "zhaba" { 0 } else { ARMS[1] + 11 };
            let local = |pose: &Pose| {
                [(Weapon::Rifle, 2), (Weapon::Pistol, 0), (Weapon::Knife, knife)].map(|(gun, bone)| {
                    let back = Quat::from_vec4(pose.bones[bone * 2]).inverse();
                    [Vec3::ZERO, Vec3::Y * 8.].map(|point| back * (pose.spot(STOW + gun as usize, point) - pose.spot(bone, Vec3::ZERO)))
                })
            };
            let rest = local(&pose);
            for frame in 0..24 {
                pose = m.pose(None, |_| Quat::IDENTITY, &[(RUN, m.len(RUN) * frame as f32 / 24., 1.)], None);
                m.stow(who, &mut pose, all, None);
                for (a, b) in rest.iter().flatten().zip(local(&pose).iter().flatten()) {
                    assert!(a.distance(*b) < 0.001, "{who} {frame}: {a} → {b}");
                }
            }
            m.stow(who, &mut pose, all, Some(arms.gun()));
            assert_eq!(pose.stowed, 0b1100);
            m.stow(who, &mut pose, arms.inventory(2), Some(arms.gun()));
            assert_eq!(pose.stowed, 0);
        }
    }

    /// Поперёк клинка луч проходит сквозь окно, но не сквозь металл по краям.
    #[test]
    fn knife_has_an_open_slot() {
        let guns = Model::new(&crate::art::raw("clay/guns.png"));
        let mesh: Vec<_> = guns.gun_indices(Weapon::Knife).collect();
        let flat = |v: u32| {
            let p = Vec3::from_slice(&guns.pos[v as usize].map(|x| x as f32 / guns.grain));
            (Quat::from_rotation_x(-1.165) * (p - Vec3::Y * 0.17)).yz()
        };
        let metal = |y, z| mesh.chunks_exact(3).any(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(flat);
            let d = (b - a).perp_dot(c - a);
            if d.abs() < 1e-7 { return false }
            let p = Vec2::new(y, z) - a;
            let (u, v) = (p.perp_dot(c - a) / d, (b - a).perp_dot(p) / d);
            u >= 0. && v >= 0. && u + v <= 1.
        });
        for y in [4.63, 4.88, 5.12] {
            assert!(!metal(y, 0.) && metal(y, 0.24) && metal(y, -0.24));
        }
        assert!(metal(4.45, 0.) && metal(5.32, 0.));
    }

    /// Нож: в обоих видах запястье не ломается ни в стойке, ни в ударе, лапа со стороны не тянется, а стойка и ладонь левой — одни и те же.
    #[test]
    fn knife_is_one_stance() {
        use crate::minigames::{balkon::view::aimed, tricks};
        for (who, m) in cast() {
            let bend = |p: &Pose, arm: usize| {
                let [fore, hand] = [arm + 1, arm + 2].map(|b| (Quat::from_vec4(p.bones[b * 2]), m.bones[b].rest, p.spot(b, m.bones[b].rest)));
                (hand.0 * (fore.1 - hand.1)).angle_between(fore.2 - hand.2)
            };
            let turn = |p: &Pose, b: usize| Quat::from_vec4(p.bones[b * 2]);
            for (kind, i) in (0..3).flat_map(|k| (0..=20).map(move |i| (k, i))) {
                let trick = tricks::cut(kind, tricks::cut_len(kind) * i as f32 / 20.);
                let hands = Hands { weapon: Some(Weapon::Knife), trick, ..default() };
                let gun = aimed(&Transform::default(), &default(), 0.41, 0., hands, Vec2::ZERO, Vec2::ZERO).weapon_transform();
                let eye = gun.to_matrix().inverse() * Mat4::from_scale(gun.scale);
                let own = m.grip(0., eye, hands);
                let seen = m.posed(None, |_| Quat::IDENTITY, &[(IDLE, 0., 1.)], Some(((AIM, 0.), 0., Some(Weapon::Knife))), ([Vec2::ZERO; 2], 1., 0.), trick);
                for (view, p) in [("из глаз", &own), ("со стороны", &seen)] {
                    for arm in ARMS {
                        let a = bend(p, arm);
                        assert!(a < if arm == ARMS[0] { WRIST[1].hypot(FLEX) + 0.05 } else { 0.75 }, "{who}: {view}, удар {kind}, кадр {i}: запястье {arm} согнуто на {:.0}°", a.to_degrees());
                    }
                }
                for arm in ARMS {
                    for b in [arm, arm + 1] {
                        let long = |f: &dyn Fn(usize) -> Vec3| f(b).distance(f(b + 1));
                        let k = long(&|b| seen.spot(b, m.bones[b].rest)) / long(&|b| m.bones[b].rest);
                        assert!((0.95..1.06).contains(&k), "{who}: удар {kind}, кадр {i}: кость {b} растянута в {k:.2}");
                    }
                }
                if i == 0 {
                    assert!(bend(&own, ARMS[0]) < 0.45, "{who}: в стойке кисть с ножом почти прямая");
                    // из осей ножа — в оси глаза, оттуда — в оси чушпана
                    let front = Quat::from_rotation_x(PI * 0.5) * gun.rotation;
                    for (b, way) in [(m.gun, POINT), (ARMS[1] + 2, m.bones[ARMS[1] + 5].rest - m.bones[ARMS[1] + 2].rest)] {
                        let (a, z) = (turn(&seen, b) * way.normalize(), front * turn(&own, b) * way.normalize());
                        assert!(a.angle_between(z) < 0.5, "{who}: кость {b}: виды расходятся на {:.0}°", a.angle_between(z).to_degrees());
                    }
                }
            }
        }
    }

    /// Кисть с ножом нигде не дёргается: ни в ударах, ни когда вертит его в лапах.
    #[test]
    fn knife_moves_smoothly() {
        use crate::minigames::{balkon::view::aimed, tricks};
        for (who, m) in cast() {
            let dt = 1. / 240.;
            let cuts = (0..3).map(|k| (format!("удар {k}"), (0..=(tricks::cut_len(k) / dt) as usize).map(|i| tricks::cut(k, i as f32 * dt)).collect::<Vec<_>>()));
            let shows = (0..4).map(|dice| {
                let mut f = tricks::Flair::default();
                (0..960).for_each(|_| { f.step(dt, Weapon::Knife, 0., false, false, dice); });
                (format!("трюк {dice}"), (0..960).map(|i| f.step(dt, Weapon::Knife, 0., false, i == 0, dice).0).collect())
            });
            for (name, tricks) in cuts.chain(shows) {
                let mut was: Option<[Quat; 2]> = None;
                for (i, trick) in tricks.into_iter().enumerate() {
                    let hands = Hands { weapon: Some(Weapon::Knife), trick, ..default() };
                    let gun = aimed(&Transform::default(), &default(), 0.41, 0., hands, Vec2::ZERO, Vec2::ZERO).weapon_transform();
                    let own = m.grip(0., gun.to_matrix().inverse() * Mat4::from_scale(gun.scale), hands);
                    let seen = m.posed(None, |_| Quat::IDENTITY, &[(IDLE, 0., 1.)], Some(((AIM, 0.), 0., Some(Weapon::Knife))), ([Vec2::ZERO; 2], 1., 0.), trick);
                    let turn = |p: &Pose| Quat::from_vec4(p.bones[(ARMS[0] + 2) * 2]);
                    let now = [gun.rotation * turn(&own), turn(&seen)];
                    for (view, (a, b)) in ["из глаз", "со стороны"].into_iter().zip(was.unwrap_or(now).into_iter().zip(now)) {
                        let step = 2. * a.dot(b).abs().min(1.).acos();
                        assert!(step < 0.3, "{who}: {view}, {name}: за {:.3} с кисть дёрнулась на {:.0}°", i as f32 * dt, step.to_degrees());
                    }
                    was = Some(now);
                }
            }
        }
    }

    /// Своё тело: прямо перед собой его не видно, а под ногами видно всё, кроме среза шеи, — и стоя, и на бегу.
    #[test]
    fn own_body_ends_out_of_frame() {
        for (who, m) in cast() {
            let mesh = m.body(false, None);
            assert!(mesh.indices().unwrap().len() > 3000, "{who}: от тела ничего не осталось");
            let Some(VertexAttributeValues::Snorm16x4(pos)) = mesh.attribute(POS) else { panic!() };
            let Some(VertexAttributeValues::Uint8x4(bone)) = mesh.attribute(BONE) else { panic!() };
            let index: Vec<_> = mesh.indices().unwrap().iter().map(|v| v as u32).collect();
            let rim: Vec<_> = index.chunks_exact(3).filter(|t| t.iter().any(|&v| m.on(v, &[m.head]) >= 128)).flatten().copied().collect();
            let toes: Vec<_> = index.iter().copied().filter(|&v| m.pos[v as usize][2] < (m.grain * 1.5) as i16).collect();
            for (clip, k) in [IDLE, RUN].into_iter().flat_map(|c| (0..24).map(move |k| (c, k))) {
                let pose = m.posed(None, |_| Quat::IDENTITY, &[(clip, m.len(clip) * k as f32 / 24., 1.)], None, ([Vec2::ZERO; 2], 1.4, 0.), default());
                // глаз — как в `act`
                let eye = Vec3::new(0., m.head(&pose).y + m.behind(), crate::minigames::moves::EYE);
                let see = |v: u32, down: f32| {
                    let p = Vec3::from_slice(&pos[v as usize].map(f32::from)) / GRAIN;
                    let p = Quat::from_rotation_x(down) * (pose.spot(bone[v as usize][0] as usize, p) - eye);
                    p.y > 0. && p.z.abs() < p.y && p.x.abs() < p.y * 16. / 9.
                };
                let toes = toes.iter().filter(|&&v| see(v, crate::minigames::paintball::DOWN)).count();
                assert!(toes > 50, "{who}: движение {clip}, кадр {k}: ступней не видно, {toes}");
                assert!(!index.iter().any(|&v| see(v, 0.)), "{who}: движение {clip}, кадр {k}: тело торчит в кадр");
                assert!(!rim.iter().any(|&v| see(v, crate::minigames::paintball::DOWN)), "{who}: движение {clip}, кадр {k}: виден срез шеи");
            }
        }
    }

    /// В виде из глаз крылья за спиной остаются у тела, а перья на лапах поднимаются вместе с ними.
    #[test]
    fn first_person_wings_stay_attached() {
        for (who, m) in cast().filter(|(who, _)| winged(who)) {
            let roots = m.wing_roots(who);
            if roots != ARMS {
                let mesh = m.body(false, None);
                let Some(VertexAttributeValues::Uint8x4(bone)) = mesh.attribute(BONE) else { panic!() };
                for root in roots {
                    assert!(mesh.indices().unwrap().iter().any(|v| m.under(bone[v][0] as usize, root)), "{who}: нет крыла {root}");
                }
                continue;
            }
            let body = m.pose(None, |_| Quat::IDENTITY, &[(RUN, 0., 1.)], None);
            let mut seen = m.grip(0., Mat4::IDENTITY, Hands { bare: true, ..default() });
            m.lift(&mut seen, &body, Mat4::IDENTITY, 0.5);
            for b in (TAIL..m.bones.len()).filter(|&b| ARMS.iter().any(|&a| m.under(b, a))) {
                let p = m.bones[b].rest;
                let gap = seen.spot(b, p).distance(seen.spot(m.bones[b].up, p));
                assert!(gap < 0.01, "{who}: перо {b} отошло на {gap}");
            }
        }
    }

    /// Лапа перед глазами целая: от кисти и дальше локтя кожа закрывает её со всех сторон, сквозь неё ничего не видно.
    #[test]
    fn arms_have_no_holes() {
        use crate::minigames::balkon::view::aimed;
        for c in CHARACTERS {
            let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key))).arms();
            for arm in ARMS {
                let (from, way) = (m.bones[arm + 2].rest, m.bones[arm + 1].rest - m.bones[arm + 2].rest);
                let (long, (x, y)) = (way.length(), way.normalize().any_orthonormal_pair());
                // где на окружности есть кожа: по куску на каждую шестую долю предплечья
                let mut seen = [[false; 24]; 16];
                for t in m.index[0].chunks_exact(3) {
                    let [a, b, c] = [t[0], t[1], t[2]].map(|v| m.pos[v as usize].map(|x| x as f32 / m.grain)).map(|p| Vec3::new(p[0], p[1], p[2]) - from);
                    for (i, j) in (0..=4).flat_map(|i| (0..=4 - i).map(move |j| (i as f32 / 4., j as f32 / 4.))) {
                        let p = a * i + b * j + c * (1. - i - j);
                        let u = p.dot(way) / long / long * 6.;
                        if (0. ..16.).contains(&u) {
                            seen[u as usize][(((p.dot(y).atan2(p.dot(x)) + PI) / (2. * PI) * 24.) as usize).min(23)] = true;
                        }
                    }
                }
                let seen = seen.map(|r| r.iter().filter(|s| **s).count());
                assert!(seen.iter().all(|&n| n >= 23), "{}: лапа {arm} просвечивает, {seen:?}", c.key);
                // Торец вместе с запасом на мех и контур должен уйти под нижний край кадра.
                let end = m.pos.iter().zip(&m.bone).filter(|(_, b)| b[0] == arm as u8 + 1 && b[1] == arm as u8)
                    .map(|(p, _)| (Vec3::from_slice(&p.map(f32::from)) / m.grain - from).dot(way) / long)
                    .fold(0., f32::max);
                for gun in [Weapon::Ak, Weapon::Rifle] {
                    for (run, ads, pull) in [(0., 0., 0.), (1., 0., 0.), (0., 0., 1.), (0., 0.5, 0.), (0., 1., 0.)] {
                        let h = Hands { weapon: Some(gun), run, ads, pull, ..default() };
                        let tf = aimed(&Transform::IDENTITY, &default(), 0.41, 0., h, Vec2::ZERO, Vec2::ZERO).weapon_transform();
                        let eye = tf.to_matrix().inverse() * Mat4::from_scale(tf.scale);
                        let pose = m.grip(0., eye, h);
                        let tip = tf.transform_point(pose.spot(arm, from + way.normalize() * end));
                        assert!(tip.z > 1. || tip.y + 1. < tip.z * 0.68, "{}: {gun:?} рукав {arm} в кадре, {tip}", c.key);
                    }
                }
            }
        }
    }

    #[test]
    fn neglushi_both_palms_stay_on_the_bumper_while_running() {
        let goals = [Vec3::new(2.5, 7.5, 8.3), Vec3::new(-2.5, 7.5, 8.3)];
        for c in CHARACTERS {
            let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
            let grasp = goals.map(|p| Vec3::new(p.x, p.z - 14., -p.y));
            let brace = Some(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
            let close = m.grip(0., Mat4::IDENTITY, Hands { grasp: Some(grasp), brace, ..default() });
            assert!(close.bones.iter().all(|q| q.is_finite()), "{}", c.key);
            for (arm, goal) in ARMS.into_iter().zip(grasp) {
                assert!(close.spot(arm + 2, m.knuckles(arm + 2)).distance(goal) < 0.001, "{}", c.key);
            }
            for f in 0..8 {
                let mut pose = m.pose(None, |_| Quat::IDENTITY, &[(RUN, m.len(RUN) * f as f32 / 8., 1.)], None);
                let toe = m.toe(&pose);
                m.bend(&mut pose, 1, Quat::from_rotation_x(-0.55));
                m.reach(&mut pose, goals.map(Some));
                assert!(pose.bones.iter().all(|q| q.is_finite()), "{}", c.key);
                assert!(m.toe(&pose).distance(toe) < 0.001);
                for (arm, goal) in ARMS.into_iter().zip(goals) {
                    assert!(pose.spot(arm + 2, m.knuckles(arm + 2)).distance(goal) < 0.001, "{}", c.key);
                }
            }
        }
    }

    #[test]
    fn petarda_grasp_tracks_both_targets() {
        use crate::minigames::balkon::view::aimed;
        let grasp = [Vec3::new(11., -2., -14.), Vec3::new(-4., 0., -8.)];
        let hands = Hands { grasp: Some(grasp), ..default() };
        let tf = aimed(&Transform::IDENTITY, &default(), 0.31, 0., hands, Vec2::ZERO, Vec2::ZERO).weapon_transform();
        let eye = tf.to_matrix().inverse() * Mat4::from_scale(tf.scale);
        for c in CHARACTERS {
            let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
            let pose = m.grip(0., eye, hands);
            for (arm, target) in ARMS.into_iter().zip(grasp) {
                let hand = arm + 2;
                let fist = tf.transform_point(pose.spot(hand, m.knuckles(hand)));
                assert!(fist.distance(target * tf.scale.x) < 0.001, "{}: {fist}", c.key);
            }
        }
    }

    #[test]
    fn parking_grips_follow_the_door_and_wheel() {
        use crate::car_entry::{DURATION, Entry, GRIP, HANDLE, PULL, Seat, rim};
        for c in CHARACTERS {
            let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
            for (body, seat) in crate::zhiguli_car::Body::ALL.into_iter().flat_map(|b| Seat::BOTH.map(|seat| (b, seat))) {
                let from = seat.outside() + body.cab().truncate() * crate::car_entry::METRE;
                let mut e = Entry { seat, ..Entry::new(from, body) };
                for t in [0., 0.2, 0.5, 0.71, 1.3, 1.8, 2.3, 2.6, 2.85, DURATION] {
                    e.time = t;
                    let (base, pose) = e.pose(&m, None, -1.33 * seat.side(), t, 1., 0., false, &default());
                    assert!(pose.bones.iter().all(|q| q.is_finite()), "{} at {t}", c.key);
                    let wrist = |b: usize| base.transform_point(pose.spot(b, m.bones[b].rest));
                    if (0.5..=0.71).contains(&t) || (2.3..=2.85).contains(&t) {
                        let handle = e.door().transform_point(seat.mirror(if t < 1. { HANDLE } else { PULL }));
                        assert!(wrist(if seat == Seat::Driver { 24 } else { 8 }).distance(handle) < 3., "{} at {t}", c.key);
                    }
                    if e.seated() && seat == Seat::Driver {
                        for (b, side) in [(8, -1.), (24, 1.)] {
                            let rim = rim(side * GRIP, 0.) + e.cab();
                            assert!(wrist(b).distance(rim) < 3., "{} at {t}", c.key);
                        }
                    }
                }
            }
        }
    }

    /// На обоих местах ступни упираются в пол перед сиденьем. Проверяем положение в салоне, с учётом роста чушпана.
    #[test]
    fn feet_reach_the_floor_in_the_cabin() {
        use crate::car_entry::{DURATION, Entry, METRE, Seat};
        for (who, m) in cast() {
            for (body, seat) in crate::zhiguli_car::Body::ALL.into_iter().flat_map(|b| Seat::BOTH.map(|s| (b, s))) {
                let e = Entry { time: DURATION, seat, ..Entry::new(seat.outside() + body.cab().truncate() * METRE, body) };
                let scale = ((1.385 * METRE - crate::car_entry::SEAT.z) / m.crown(None)).min(1.);
                let (base, pose) = e.pose(&m, None, 0., 0., scale, 0., true, &default());
                for leg in ARMS.map(|a| a + 11) {
                    let foot = base.transform_point(pose.spot(leg + 2, m.bones[leg + 2].rest)) - e.cab();
                    assert!(foot.y * seat.side() > 2. && (4.5..6.).contains(&foot.z) && (5.5..7.).contains(&foot.x), "{who} {body:?} {seat:?}: {foot}");
                }
            }
        }
    }

    /// Даже длинная морда не задевает обод, пока чушпан тянется через салон и садится за руль.
    #[test]
    fn head_clears_the_wheel_during_transfer() {
        use crate::car_entry::{DURATION, Entry, METRE, SCALE, SEAT, Seat, TRANSFER};
        use crate::zhiguli_car::{Body, RING, wheel_at};

        let wheel = wheel_at();
        for (who, m) in cast() {
            let scale = ((1.385 * METRE - SEAT.z) / m.crown(None)).min(1.);
            let head: Vec<_> = m.pos.iter().enumerate()
                .filter(|(v, _)| m.bone[*v][0] as usize == m.head && m.weight[*v][0] == 255)
                .map(|(_, p)| Vec3::from_slice(&p.map(f32::from)) / m.grain)
                .collect();
            assert!(!head.is_empty(), "{who}");
            let mut e = Entry { time: DURATION, ..Entry::new(Seat::Passenger.outside(), Body::Zhiguli) };
            for frame in 0..=(TRANSFER * 30.) as usize + 1 {
                let (base, pose) = e.pose(&m, None, 0., e.time, scale, 0., false, &default());
                for &v in &head {
                    let p = base.transform_point(pose.spot(m.head, v));
                    let local = wheel.rotation.inverse() * (p - wheel.translation * SCALE);
                    let gap = Vec2::new(local.x, local.yz().length() - RING * METRE).length();
                    assert!(gap > 0.0165 * METRE, "{who}, кадр {frame}, голова в руле: {p}");
                }
                e.advance(false, 1. / 30.);
            }
        }
    }

    /// Переход между сиденьями начинается в позе пассажира и заканчивается хватом руля.
    #[test]
    fn hands_and_feet_cross_the_cabin_without_a_jump() {
        use crate::car_entry::{DURATION, Entry, METRE, Seat, TRANSFER};
        for (who, m) in cast() {
            for own in [false, true] {
                let car = crate::zhiguli_car::Body::Zhiguli;
                let mut e = Entry { time: DURATION, ..Entry::new(Seat::Passenger.outside(), car) };
                let scale = ((1.385 * METRE - crate::car_entry::SEAT.z) / m.crown(None)).min(1.);
                let joints = |e: Entry| {
                    let (base, pose) = e.pose(&m, None, 0., 0., scale, 0., own, &default());
                    [8, 24, 19, 35].map(|b| base.transform_point(pose.spot(b, m.bones[b].rest)))
                };
                let mut prev = joints(Entry { seat: Seat::Passenger, ..e });
                for frame in 0..=(TRANSFER * 60.) as usize + 1 {
                    let now = joints(e);
                    for (a, b) in prev.into_iter().zip(now) {
                        assert!(a.distance(b) < 1., "{who} {own} {frame}: {a} → {b}");
                    }
                    prev = now;
                    e.advance(false, 1. / 60.);
                }
                assert!(e.seated() && !e.via_passenger());
            }
        }
    }

    /// Машина стоит: одна лапа на окне, другая держит руль, и со стороны видно то же, что своими глазами.
    #[test]
    fn parked_driver_rests_an_arm_on_the_window() {
        use crate::car_entry::{Armed, DURATION, Entry, GRIP, LEDGE, rim};
        for (who, m) in cast() {
            for (car, own) in crate::zhiguli_car::Body::ALL.into_iter().flat_map(|c| [(c, false), (c, true)]) {
                let e = Entry { time: DURATION, ..Entry::new(Vec2::new(-7., 29.), car) };
                let mut last: Option<[Vec3; 2]> = None;
                for i in 0..=60 {
                    let (base, pose) = e.pose(&m, None, 0., 0., 0.908, 0., own, &Armed { rest: i as f32 / 60., ..default() });
                    let at = ARMS.map(|a| base.transform_point(pose.spot(a + 2, m.bones[a + 2].rest)));
                    // кадр за кадром без рывков
                    assert!(last.is_none_or(|l| l[0].distance(at[0]) < 0.6 && l[1].distance(at[1]) < 0.6), "{who}: {i}: {last:?} → {at:?}");
                    last = Some(at);
                }
                let [right, left] = last.unwrap();
                assert!(left.distance(LEDGE + e.cab()) < 3. && right.distance(rim(-GRIP + 0.35, 0.) + e.cab()) < 3., "{who}: {car:?} {own}: {left} {right}");
            }
        }
    }

    /// За рулём кисть обхватывает обод: кожа вокруг него почти со всех сторон, и пальцы, и ладонь. Берётся и отпускает без рывка.
    #[test]
    fn driver_paws_close_around_the_rim() {
        use crate::car_entry::{Armed, DURATION, Entry, GRIP, rim};
        let sit = |car: crate::zhiguli_car::Body, time| Entry { time, ..Entry::new(Vec2::new(-7., 29.) + car.cab().truncate() * crate::car_entry::METRE, car) };
        for (who, m) in cast() {
            let cars = crate::zhiguli_car::Body::ALL;
            for (car, (own, helm)) in cars.into_iter().flat_map(|c| [(true, 0.), (true, 0.5), (false, 0.), (false, -0.5)].map(|k| (c, k))) {
                let e = sit(car, DURATION);
                let (base, pose) = e.pose(&m, None, 0., 0., 0.908, helm, own, &Armed::default());
                for (arm, side) in ARMS.into_iter().zip([-1f32, 1.]) {
                    let a = side * GRIP + helm;
                    let (on, hub) = (rim(a, 0.), (rim(0., 0.) + rim(PI, 0.)) * 0.5);
                    let along = (rim(a + 0.05, 0.) - rim(a - 0.05, 0.)).normalize();
                    let out = (on - hub).normalize();
                    let mut round = [false; 12];
                    for v in (0..m.pos.len()).filter(|&v| m.on(v as u32, &[arm + 2]) > 200) {
                        let [x, y, z, _] = m.pos[v].map(|x| x as f32 / m.grain);
                        let skin: Vec3 = (0..4).map(|k| pose.spot(m.bone[v][k] as usize, Vec3::new(x, y, z)) * m.weight[v][k] as f32 / 255.).sum();
                        let off = base.transform_point(skin) - e.cab() - on;
                        let flat = Vec2::new(off.dot(out), off.dot(out.cross(along)));
                        if off.dot(along).abs() < 1.2 && flat.length() < 1.3 {
                            round[((flat.to_angle() / PI + 1.) * 6.) as usize % 12] = true;
                        }
                    }
                    let held = round.iter().filter(|&&r| r).count();
                    assert!(held >= 10, "{who}: {car:?} {own} {helm} {side}: обод закрыт с {held} сторон из 12");
                }
            }
            for car in cars {
                let mut last: Option<[Vec3; 2]> = None;
                // с того, как дверь открыта и он садится
                for i in 96..=(DURATION * 60.) as usize {
                    let (base, pose) = sit(car, i as f32 / 60.).pose(&m, None, 0., 0., 0.908, 0., true, &Armed::default());
                    let at = ARMS.map(|a| base.transform_point(pose.spot(a + 2, m.bones[a + 2].rest)));
                    assert!(last.is_none_or(|l| l[0].distance(at[0]) < 1.7 && l[1].distance(at[1]) < 1.7), "{who}: {car:?} {i}: {last:?} → {at:?}");
                    last = Some(at);
                }
            }
        }
    }

    /// С шага на бег лапы не прыгают: поднимаются к глазам ровно оттуда, где висели.
    #[test]
    fn paws_rise_from_the_hips() {
        for (who, m) in cast() {
            let body = m.posed(None, |_| Quat::IDENTITY, &[(RUN, 0.2, 1.)], None, ([Vec2::ZERO; 2], 1., 0.), default());
            // глаз над телом и смотрит вперёд: x вправо, y вверх, −z вперёд
            let place = Mat4::from_rotation_x(-FRAC_PI_2) * Mat4::from_translation(-Vec3::new(0., m.behind(), 19.));
            let top = m.grip(0., Mat4::IDENTITY, Hands { bare: true, ..default() });
            let joints = |k: f32| {
                let mut pose = top.clone();
                m.lift(&mut pose, &body, place, k);
                ARMS.map(|a| [a, a + 1, a + 2, a + 4].map(|b| pose.spot(b, m.bones[b].rest)))
            };
            let far = |a: [[Vec3; 4]; 2], b: [[Vec3; 4]; 2]| a.iter().flatten().zip(b.iter().flatten()).map(|(a, b)| a.distance(*b)).fold(0f32, f32::max);
            let real = ARMS.map(|a| [a, a + 1, a + 2, a + 4].map(|b| place.transform_point3(body.spot(b, m.bones[b].rest))));
            let seen = ARMS.map(|a| [a, a + 1, a + 2, a + 4].map(|b| top.spot(b, m.bones[b].rest)));
            assert!(far(joints(0.), real) < 0.1 && far(joints(1.), seen) < 0.1, "{who}: {} {}", far(joints(0.), real), far(joints(1.), seen));
            for i in 0..50 {
                let (was, now) = (joints(i as f32 / 50.), joints((i + 1) as f32 / 50.));
                assert!(far(was, now) < 0.8, "{who}: {i}: рывок {}", far(was, now));
            }
        }
    }

    /// Рукав не сросся с боком: ни один треугольник не держится разом за предплечье и за тело, иначе поднятая лапа тянет перепонку.
    #[test]
    fn arms_do_not_stick() {
        for c in CHARACTERS {
            let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
            let some = |t: &[u32], f: &dyn Fn(u32) -> u32| t.iter().any(|&v| f(v) > 20);
            let web = m.index[0].chunks_exact(3).filter(|t| some(t, &|v| m.on(v, &[ARMS[0] + 1, ARMS[1] + 1])) && some(t, &|v| 255 - m.on(v, &ARMS))).count();
            assert_eq!(web, 0, "{}: лапа срослась с телом", c.key);
        }
    }

    /// Все движения на всех и под каждой шапкой: числа целы, стоит на земле, приседает заметно, шапка едет с головой.
    #[test]
    fn everyone_moves_in_every_hat() {
        let guns = Model::new(&crate::art::raw("clay/guns.png"));
        let hats: Vec<Model> = HATS[1..].iter().map(|h| Model::new(&crate::art::raw(&format!("clay/{}.png", h.key)))).collect();
        for c in CHARACTERS {
            let m = Model::new(&crate::art::raw(&format!("clay/{}.png", c.key)));
            assert!(m.bones.len() + 2 <= STOW && m.clips.len() == 7 && m.seats.len() == hats.len(), "{}", c.key);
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
                let [wrist, low] = [hand, hand - 1].map(|b| m.bones[b].rest);
                let (elbow, far) = (at(&grip, hand - 1), grip.spot(hand - 2, low + (low - wrist) * 3.));
                assert!(grip.spot(hand - 2, low).distance(elbow) < 0.02, "{}: лапа рвётся в локте", c.key);
                assert!((far - elbow).angle_between(eye.transform_point3(h.shoulder[0]) - elbow) < 0.02, "{}: рукав не к плечу", c.key);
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
                let drive = m.drive(Some((h + 1, hat)), |_| Quat::IDENTITY, 0., &Drive { hands: rim.map(|r| (r, Quat::IDENTITY)), lean: Quat::IDENTITY, look: Quat::IDENTITY, wind: 1.15, ..default() });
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
