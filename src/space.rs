//! Объём без bevy_pbr: та же `Camera2d`, но с перспективой. Предметы — коробки и «фанерки», оклеенные
//! готовыми рисунками с листов; чушпаны — лепные фигуры (`clay`).
//!
//! Мир: x — вправо, y — вглубь двора, z — вверх. Поэтому `Transform` чушпана — то же место на асфальте,
//! что и в играх с видом сверху: ходьба из `kit`, сглаживание и предсказание работают как есть.
//!
//! Новой игре: `enter` и `leave` на входе и выходе, предметы — `Shape` на каждый лист, раз в кадр ставить
//! камеру и поворачивать стоячие спрайты `face`. Лежачие спрайты (нормаль вверх) рисуются раньше стоячих.
use std::f32::consts::{FRAC_PI_2, PI};

use bevy::{
    asset::{RenderAssetUsages, embedded_asset, embedded_path},
    camera::visibility::NoFrustumCulling,
    core_pipeline::core_2d::Transparent2d,
    ecs::system::SystemParam,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    math::FloatOrd,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    reflect::TypePath,
    mesh::MeshVertexBufferLayoutRef,
    render::{
        Render, RenderApp, RenderSystems,
        render_phase::{PhaseItem, ViewSortedRenderPhases},
        render_resource::{AsBindGroup, ColorWrites, CompareFunction, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, TextureDimension, TextureFormat},
        view::ExtractedView,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin, RenderMesh2dInstances},
};

use crate::{
    common::{EachFrame, Range, Roster, Weapon},
    flow::{AppState, MatchState},
    minigames::Game,
    ui::Modal,
};

/// Чем освещён двор.
#[derive(ShaderType, Clone, Copy, PartialEq)]
pub struct Light {
    /// Фонари пачками по четыре: место на земле и единица, делённая на радиус пятна.
    x: [Vec4; 6],
    y: [Vec4; 6],
    r: [Vec4; 6],
    /// Фары до трёх машин: откуда (x, y) и куда светят; нулевое направление — нет.
    pub beam: [Vec4; 3],
    /// Паркинг: высота дороги у каждой пары фар и шаг между этажами (0 на плоских картах).
    pub decks: Vec4,
    /// Дымка: где начинается, где густая; дальше — высота воды и её часы (ноль — воды нет), см. `water`.
    pub fog: Vec4,
    /// Видно только вокруг одного чушпана («Зелёнка»): где он, докуда достаёт взгляд (ноль — видно всё, меньше — погас весь двор, кроме пятен) и насколько свет зелёный.
    pub veil: Vec4,
    /// Во что упёрся взгляд по кругу: `LOOKS` направлений от +x против часовой. За этим — тень.
    pub reach: [Vec4; LOOKS / 4],
    /// Открытая дорога («Не глуши»): ноль — обычный двор, 1 — закат, 2 — ночь; докуда бьют фары и сколько на левой и правой грязи.
    /// Тогда `beam[0]` — фары фургона, а `beam[1]` и `beam[2]` — стоп-сигналы и плафон: место и сила.
    pub day: Vec4,
    /// Буря: где по x её фронт, густота на единицу, молния (целая часть — где, дробная — яркость), клевок фар.
    pub storm: Vec4,
    /// Песок у самых глаз: густота на единицу (ноль — чисто), от какого расстояния он начинается, сколько пролетел ветер, насколько видны полосы.
    pub sand: Vec4,
}
pub const LOOKS: usize = 256;

impl Light {
    /// `lamps` — место и радиус пятна, не больше 24; `fog` — где дымка начинается и где густая.
    pub fn new(lamps: impl IntoIterator<Item = Vec3>, fog: Vec2) -> Self {
        // фонаря нет — радиус почти нулевой
        let mut l = Light { x: [Vec4::ZERO; 6], y: [Vec4::ZERO; 6], r: [Vec4::splat(1e6); 6], beam: [Vec4::ZERO; 3], decks: Vec4::ZERO, fog: fog.extend(0.).extend(0.), veil: Vec4::ZERO, reach: [Vec4::ZERO; LOOKS / 4], day: Vec4::ZERO, storm: Vec4::ZERO, sand: Vec4::ZERO };
        for (i, p) in lamps.into_iter().enumerate() {
            (l.x[i / 4][i % 4], l.y[i / 4][i % 4], l.r[i / 4][i % 4]) = (p.x, p.y, 1. / p.z);
        }
        l
    }

    /// Лампочки в домах у открытой дороги: место и сила. Фонарей двора там нет, и место в них свободно.
    pub fn rooms(&mut self, lamps: &[Vec4]) {
        self.x = std::array::from_fn(|i| lamps.get(i).copied().unwrap_or_default());
    }

    /// Во дворе вода на высоте `level`: всё ниже неё — отражения (`Shape::mirror`), они темнее и рябят. `t` — часы ряби.
    pub fn water(mut self, level: f32, t: f32) -> Self {
        (self.fog.z, self.fog.w) = (level, t + 0.01);
        self
    }
}

impl Default for Light {
    /// Фонари «Балкона»: у забора, подъездов, ларька и за стартом.
    fn default() -> Self {
        let yard = [(-133., 106., 74.), (133., 206., 74.), (-133., 336., 74.), (133., 36., 74.), (-120., 408., 50.), (0., 408., 66.), (120., 408., 50.), (100., 286., 52.), (0., -60., 60.)];
        Light::new(yard.map(Vec3::from), Vec2::new(430., 1300.))
    }
}

/// Чем рисовать лист. Вырезка и доли прозрачности дороги не сами по себе: с ними видеокарта не отбрасывает закрытое
/// и раскрашивает его зря. Поэтому где дырок нет — рисуем без них.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub enum Lay {
    /// С дырками, краями и стёклами.
    #[default]
    Cut,
    /// Лист без единой дырки: земля и небо.
    Solid,
    /// Двор поверх своей глубины (`under`): только точки, закрытые целиком…
    Whole,
    /// …и всё остальное в нём: края, кроны, контур.
    Edge,
    /// Глубина машины с тем же покрытием точек MSAA, что у кузова и стекла.
    CarDepth,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct SheetKey(Lay, bool);

impl From<&Sheet3d> for SheetKey {
    fn from(s: &Sheet3d) -> Self {
        Self(s.lay, s.rally)
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(SheetKey)]
pub struct Sheet3d {
    pub lay: Lay,
    /// Освещение трассы ралли без комнат, этажей и отражённых объектов.
    pub rally: bool,
    #[texture(0)]
    #[sampler(1)]
    pub image: Handle<Image>,
    /// Во что окрашено лепное целиком (мокрый чушпан синеет, машина цвета игрока); прозрачность — четвертями.
    #[uniform(2)]
    pub tint: LinearRgba,
    #[uniform(3)]
    pub light: Light,
    #[texture(5)]
    #[sampler(6)]
    pub noise: Handle<Image>,
}

impl Sheet3d {
    pub fn new(image: Handle<Image>) -> Self {
        Sheet3d { lay: Lay::Cut, rally: false, image, tint: LinearRgba::WHITE, light: Light::default(), noise: NOISE }
    }
}

/// Случайные числа `dice` в целых точках: шум в `space.wesl` берёт их одним чтением, а не считает каждый раз четыре.
const NOISE: Handle<Image> = bevy::asset::uuid_handle!("0c1c3f6e-7c0b-4f0e-9d0a-2f6f5b1e8a41");

fn noise() -> Image {
    const N: i32 = 256;
    // та же формула, что в `look.wesl`: по ней там же темнеют лужи
    let dice = |x: i32, y: i32| {
        let [x, y] = [x, y].map(|v| if v < N / 2 { v } else { v - N } as f32 * 0.1031).map(|v| v - v.floor());
        let q = Vec3::new(x, y, x);
        let r = q + q.dot(q.yzx() + 33.33);
        let k = (r.x + r.y) * r.z;
        ((k - k.floor()) * 255.).round() as u8
    };
    let size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 };
    let mut img = Image::new(size, TextureDimension::D2, (0..N * N).map(|i| dice(i % N, i / N)).collect(), TextureFormat::R8Unorm, RenderAssetUsages::RENDER_WORLD);
    let wrap = ImageAddressMode::Repeat;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: wrap, address_mode_v: wrap, ..ImageSamplerDescriptor::linear() });
    img
}

/// Общий шейдер двора; что именно рисовать, говорят `CLAY` и `WATER`.
pub fn shader() -> ShaderRef {
    ShaderRef::Path(bevy::asset::AssetPath::from_path_buf(embedded_path!("space.wesl")).with_source("embedded"))
}

impl Material2d for Sheet3d {
    fn vertex_shader() -> ShaderRef {
        shader()
    }
    fn fragment_shader() -> ShaderRef {
        shader()
    }
    /// Пишет глубину: чушпан за гаражом закрыт гаражом.
    fn alpha_mode(&self) -> AlphaMode2d {
        if self.lay == Lay::CarDepth { AlphaMode2d::Opaque } else { AlphaMode2d::Mask(0.5) }
    }
    /// Прозрачность — долей точек сглаживания: глубина пишется как обычно, поэтому сортировать прозрачное не нужно,
    /// и сквозь борт машины не видно её нутра. Заодно края вырезок без лесенки.
    fn specialize(_: &Material2dPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: Material2dKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        let SheetKey(lay, rally) = key.bind_group_data;
        if rally && let Some(f) = &mut d.fragment {
            f.shader_defs.push("RALLY".into());
        }
        let holes = matches!(lay, Lay::Cut | Lay::Edge | Lay::CarDepth);
        d.multisample.alpha_to_coverage_enabled = d.multisample.count > 1 && holes;
        let single = d.multisample.count == 1;
        let def = match lay {
            Lay::CarDepth => Some("CAR_DEPTH"),
            Lay::Whole | Lay::Solid => Some("SOLID"),
            Lay::Edge => Some("EDGE"),
            Lay::Cut => None,
        };
        if let (Some(def), Some(f)) = (def, &mut d.fragment) {
            f.shader_defs.push(def.into());
        }
        if single && let Some(f) = &mut d.fragment {
            f.shader_defs.push("SINGLE".into());
        }
        if lay == Lay::Whole && let Some(z) = &mut d.depth_stencil {
            (z.depth_write_enabled, z.depth_compare) = (Some(false), Some(CompareFunction::Equal));
        }
        for t in d.fragment.iter_mut().flat_map(|f| f.targets.iter_mut().flatten()) {
            t.write_mask = if lay == Lay::CarDepth { ColorWrites::empty() } else { ColorWrites::COLOR };
        }
        Ok(())
    }
}

/// Глубина двора, положенная до самого двора: см. `under`.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Depth3d {
    #[texture(0)]
    #[sampler(1)]
    image: Handle<Image>,
}
impl Depth3d {
    pub fn new(image: Handle<Image>) -> Self {
        Depth3d { image }
    }
}

impl Material2d for Depth3d {
    fn vertex_shader() -> ShaderRef {
        shader()
    }
    fn fragment_shader() -> ShaderRef {
        shader()
    }
    /// Сплошное Bevy рисует раньше вырезок (`Sheet3d`), в том же проходе.
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Opaque
    }
    fn specialize(_: &Material2dPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: Material2dKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        for t in d.fragment.iter_mut().flat_map(|f| f.targets.iter_mut().flatten()) {
            t.write_mask = ColorWrites::empty();
        }
        d.fragment.iter_mut().for_each(|f| f.shader_defs.push("DEPTH".into()));
        Ok(())
    }
}

/// Края двора: `.0` — лист самого двора, свет берём у него.
#[derive(Component)]
struct Edge(Handle<Sheet3d>);

/// Двор, где предметы стоят в несколько рядов, — в три приёма: глубина, по ней ровно то, что видно, и края вырезок.
/// Закрытое домами, заборами и деревьями видеокарта отбрасывает, не раскрашивая. Землю и мелочь так не рисуем.
/// Возвращает сам двор и его лист: свет меняют в нём, края повторят.
pub fn under(commands: &mut Commands, (depths, sheets): (&mut Assets<Depth3d>, &mut Assets<Sheet3d>), mesh: Handle<Mesh>, sheet: Sheet3d, scope: impl Bundle + Clone) -> (Entity, Handle<Sheet3d>) {
    commands.spawn((Mesh2d(mesh.clone()), MeshMaterial2d(depths.add(Depth3d { image: sheet.image.clone() })), scope.clone()));
    let whole = sheets.add(Sheet3d { lay: Lay::Whole, ..sheet.clone() });
    let edge = sheets.add(Sheet3d { lay: Lay::Edge, ..sheet });
    commands.spawn((Edge(whole.clone()), Mesh2d(mesh.clone()), MeshMaterial2d(edge), scope.clone()));
    (commands.spawn((Mesh2d(mesh), MeshMaterial2d(whole.clone()), scope)).id(), whole)
}

/// Сменился свет двора — тот же и на краях.
fn edges(mut events: MessageReader<AssetEvent<Sheet3d>>, all: Query<(&Edge, &MeshMaterial2d<Sheet3d>)>, mut sheets: ResMut<Assets<Sheet3d>>) {
    let fresh: Vec<_> = events.read().filter_map(|e| if let AssetEvent::Modified { id } = e { Some(*id) } else { None }).collect();
    for (of, own) in &all {
        if fresh.contains(&of.0.id()) && let Some(s) = sheets.get(&of.0).cloned() && let Some(mut m) = sheets.get_mut(&own.0) {
            *m = Sheet3d { lay: Lay::Edge, ..s };
        }
    }
}

/// Виден только там, где вещь чем-то закрыта: мяч «Футбола» за чушпанами. Сетка — та же, что у вещи, на волос ближе к камере.
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct Ghost3d {}

impl Material2d for Ghost3d {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(bevy::asset::AssetPath::from_path_buf(embedded_path!("space_ghost.wesl")).with_source("embedded"))
    }
    /// После всего, что пишет глубину.
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
    fn specialize(_: &Material2dPipeline, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: Material2dKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(z) = &mut d.depth_stencil {
            z.depth_compare = Some(CompareFunction::Less);
        }
        Ok(())
    }
}

/// Вид от первого лица («Стрелка», стрелок «Балкона»): крутится в отладочном окне.
#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Eyes {
    /// Рисовать, обо что бьются выстрелы.
    pub hitboxes: bool,
    /// Угол обзора по высоте, градусы: на ногах и в машине.
    pub fov: f32,
    pub car: f32,
    /// Сдвиг рук от места, что задала игра: вправо, вверх, вперёд.
    pub hands: Vec3,
    pub left: bool,
    /// Чем стреляют в «Стрелке»: меняется прямо в лапах.
    pub gun: Weapon,
    pub range: Range,
}

impl Default for Eyes {
    fn default() -> Self {
        Eyes { hitboxes: false, fov: 90., car: 75., hands: Vec3::ZERO, left: false, gun: Weapon::Ak, range: Range::Off }
    }
}

/// Смотрим из глаз (в «Жигулях» — из салона): V в игре с двумя видами, если за вид выбрали третье лицо.
/// Держится до следующего голосования за вид. CHUSHPANY_CAB=1 — сразу из глаз: посмотреть в автоигре, где нажимать некому.
#[derive(Resource, Clone)]
pub struct Inside(pub bool);
impl Default for Inside {
    fn default() -> Self {
        Inside(std::env::var_os("CHUSHPANY_CAB").is_some())
    }
}

/// За вид проголосовали: начинаем с того, что выбрали.
fn face_as_voted(mstate: Res<MatchState>, mut inside: ResMut<Inside>) {
    inside.0 = mstate.view == Some(true) || Inside::default().0;
}

/// V (на геймпаде Y) — в глаза и обратно.
fn peek(
    settings: Res<crate::settings::Settings>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    modals: Query<(), With<Modal>>,
    mstate: Res<MatchState>,
    roster: Res<Roster>,
    mut held: Local<bool>,
    mut inside: ResMut<Inside>,
) {
    // кадр экрана может пройти без свежих нажатий или дважды с одними, поэтому край ловим сами
    let now = settings.view(&keys, &mouse, &pads);
    if now && !*held && modals.is_empty() && mstate.can_peek(&roster) {
        inside.0 = !inside.0;
    }
    *held = now;
}

/// Насколько повернули голову за кадр: мышь, стрелки (без мыши: они поворачивают, а не водят боком) и правый стик.
pub fn turn_head(s: &crate::settings::Settings, filter: &mut Vec2, mouse: Vec2, keys: &ButtonInput<KeyCode>, pads: &Query<&Gamepad>, it: &mut crate::common::Intent, dt: f32) -> Vec2 {
    use crate::settings::Opt;
    let mut turn = s.motion(mouse, filter, dt) * -0.0023;
    let arrow = |key, bind: crate::settings::Bind| keys.pressed(key) && s.keys[bind as usize].contains(&Some(crate::settings::Button::Key(key)));
    let arrows = arrow(KeyCode::ArrowLeft, crate::settings::Bind::Left) as i8 - arrow(KeyCode::ArrowRight, crate::settings::Bind::Right) as i8;
    if arrows != 0 {
        turn.x += arrows as f32 * 2.6 * dt;
        if it.digital {
            it.mv.x = 0.;
            if it.mv.y != 0. { it.mv.y = it.mv.y.signum(); }
        }
    }
    let settings_zone = s.factor(Opt::RightZone);
    let speed = s.factor(Opt::Pad);
    for s in pads.iter().map(|p| p.right_stick()).filter(|s| s.length() > settings_zone) {
        turn += Vec2::new(-s.x, s.y) * s.length() * Vec2::new(3.6, 2.2) * dt * speed;
    }
    turn
}

/// Проволочки отладки.
#[derive(Component)]
pub struct Wire;

/// Рисует, обо что бьются выстрелы, если в отладочном окне включены хитбоксы.
#[derive(SystemParam)]
pub struct Wires<'w, 's> {
    commands: Commands<'w, 's>,
    view: Res<'w, Eyes>,
    meshes: ResMut<'w, Assets<Mesh>>,
    paints: ResMut<'w, Assets<ColorMaterial>>,
    old: Query<'w, 's, (Entity, &'static Mesh2d), With<Wire>>,
    shots: Query<'w, 's, (&'static crate::common::Shot, &'static crate::minigames::hit::Trace), Added<crate::minigames::hit::Trace>>,
    recent: Local<'s, Option<(f32, crate::minigames::hit::Trace)>>,
    time: Res<'w, Time<Real>>,
}

impl Wires<'_, '_> {
    /// `boxes` — нижний и верхний угол, `bodies` — те же капсулы, что и у луча. Звать каждый кадр.
    /// ponytail: сетка строится каждый кадр заново — это только для отладки.
    pub fn draw(&mut self, boxes: impl Iterator<Item = [Vec3; 2]>, bodies: impl Iterator<Item = crate::minigames::hit::Target>, shooter: Option<usize>, scope: impl Bundle) {
        if !self.on() {
            return;
        }
        let (mut pos, mut color) = (Vec::<[f32; 3]>::new(), Vec::<[f32; 4]>::new());
        let mut line = |a: Vec3, b: Vec3, c: [f32; 4]| {
            pos.extend([a.to_array(), b.to_array()]);
            color.extend([c; 2]);
        };
        for [lo, hi] in boxes {
            // чуть раздуты: на самой грани рябят
            let (lo, hi) = (lo - 0.2, hi + 0.2);
            for k in 0..3 {
                for (a, b) in [(false, false), (false, true), (true, false), (true, true)] {
                    let mut p = lo;
                    (p[(k + 1) % 3], p[(k + 2) % 3]) = (if a { hi } else { lo }[(k + 1) % 3], if b { hi } else { lo }[(k + 2) % 3]);
                    line(p, p.with_x(if k == 0 { hi.x } else { p.x }).with_y(if k == 1 { hi.y } else { p.y }).with_z(if k == 2 { hi.z } else { p.z }), [0.1, 1., 0.9, 1.]);
                }
            }
        }
        let now = self.time.elapsed_secs();
        if let Some((_, trace)) = self.shots.iter().filter(|(s, _)| shooter.is_none_or(|i| i == s.0)).last() {
            *self.recent = Some((now, *trace));
        }
        let trace = self.recent.filter(|(t, _)| now - t < 0.8).map(|(_, shot)| shot);
        if let Some(shot) = trace {
            let ink = [1., 0.85, 0.1, 1.];
            line(shot.from, shot.to, ink);
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                line(shot.to - axis, shot.to + axis, ink);
            }
        }
        let old = trace.and_then(|shot| shot.target);
        for (body, past) in bodies.map(|b| (b, false)).chain(old.map(|b| (b, true))) {
            for (part, cap) in body.capsules() {
                use crate::minigames::hit::Part;
                let ink = match part {
                    _ if past => [1., 0.85, 0.1, 1.],
                    Part::Head => [1., 0.2, 0.6, 1.],
                    Part::Body => [0.1, 0.95, 0.8, 1.],
                    Part::Leg => [1., 0.45, 0.1, 1.],
                    Part::Arm => [0.52, 0.48, 1., 1.],
                };
                let z = (cap.b - cap.a).normalize_or(Vec3::Z);
                let x = z.any_orthonormal_vector();
                let y = z.cross(x);
                for i in 0..16 {
                    let [a, b] = [i, i + 1].map(|i| {
                        let v = Vec2::from_angle(i as f32 * std::f32::consts::PI / 8.) * cap.radius;
                        x * v.x + y * v.y
                    });
                    for end in [cap.a, cap.b] { line(end + a, end + b, ink); }
                    if i % 4 == 0 {
                        line(cap.a + a, cap.b + a, ink);
                        for (end, sign) in [(cap.a, -1.), (cap.b, 1.)] {
                            let arc = |j: i32| {
                                let v = Vec2::from_angle(j as f32 * std::f32::consts::PI / 8.);
                                end + a * v.x + z * (sign * cap.radius * v.y)
                            };
                            for j in 0..4 { line(arc(j), arc(j + 1), ink); }
                        }
                    }
                }
            }
        }
        self.show(pos, color, scope);
    }

    /// То же готовыми отрезками: кузов машины повёрнут, ящиком его не обвести.
    pub fn lines(&mut self, lines: impl Iterator<Item = [Vec3; 2]>, scope: impl Bundle) {
        if self.on() {
            let pos: Vec<_> = lines.flatten().map(|p| p.to_array()).collect();
            let color = vec![[1., 0.1, 0.1, 1.]; pos.len()];
            self.show(pos, color, scope);
        }
    }

    /// Включены ли; выключили — старые убираем.
    fn on(&mut self) -> bool {
        if !self.view.hitboxes && let Ok((e, _)) = self.old.single() {
            self.commands.entity(e).despawn();
        }
        self.view.hitboxes
    }

    fn show(&mut self, pos: Vec<[f32; 3]>, color: Vec<[f32; 4]>, scope: impl Bundle) {
        let mesh = Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color);
        if let Ok((_, m)) = self.old.single() {
            let _ = self.meshes.insert(&m.0, mesh);
        } else {
            self.commands.spawn((Wire, Mesh2d(self.meshes.add(mesh)), MeshMaterial2d(self.paints.add(ColorMaterial::from(Color::WHITE))), NoFrustumCulling, scope));
        }
    }
}

pub struct SpacePlugin;

impl Plugin for SpacePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "space.wesl");
        embedded_asset!(app, "space_ghost.wesl");
        app.init_resource::<Eyes>().init_resource::<Inside>();
        let _ = app.world_mut().resource_mut::<Assets<Image>>().insert(&NOISE, noise());
        app.add_systems(PostUpdate, edges.after(bevy::asset::AssetEventSystems));
        app.add_systems(OnExit(AppState::View), face_as_voted).add_systems(EachFrame, peek.run_if(|g: Res<State<Game>>| g.two_views()));
        app.add_plugins((Material2dPlugin::<Sheet3d>::default(), Material2dPlugin::<Depth3d>::default(), Material2dPlugin::<Ghost3d>::default(), Material2dPlugin::<crate::clay::Clay>::default()));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(bevy::render::ExtractSchedule, crate::clay::upload_poses);
            render.add_systems(Render, sort_by_distance.after(RenderSystems::Queue).before(RenderSystems::PhaseSort));
        }
    }
}

/// Bevy рисует спрайты по мировому z, как в плоской игре. В перспективе — от дальних к ближним,
/// а лежачие (тени, лужи, круги) сначала, снизу вверх.
fn sort_by_distance(views: Query<&ExtractedView>, meshes: Res<RenderMesh2dInstances>, mut phases: ResMut<ViewSortedRenderPhases<Transparent2d>>) {
    for view in &views {
        if view.clip_from_view.w_axis.w == 1.0 {
            continue;
        }
        let Some(phase) = phases.get_mut(&view.retained_view_entity) else { continue };
        let see = view.world_from_view.affine().inverse();
        for item in phase.items.values_mut() {
            // спрайты в Bevy 0.20 — обычные сетки, место каждого лежит здесь
            let Some(m) = meshes.get(&item.main_entity()) else { continue };
            let tf = &m.transforms.world_from_local;
            let at = tf.translation;
            let flat = tf.matrix3.z_axis.normalize_or_zero().z.abs() > 0.9;
            item.sort_key = FloatOrd(if flat { at.z - 1.0e5 } else { see.transform_point3(at).z });
        }
    }
}

/// Плоская камера, какой была до игры в объёме.
#[derive(Resource)]
pub struct Flat(Projection);

/// Камера в объём.
pub fn enter(commands: &mut Commands, cams: &mut Query<(Entity, &mut Projection), With<Camera2d>>) {
    for (e, mut p) in cams {
        if matches!(*p, Projection::Perspective(_)) {
            continue;
        }
        let deep = Projection::Perspective(PerspectiveProjection { fov: 0.9, near: 1.5, far: 6000.0, ..default() });
        commands.insert_resource(Flat(std::mem::replace(&mut *p, deep)));
        // у коробок края — не картинка с мягкой каймой, без сглаживания они лесенкой
        commands.entity(e).insert(Msaa::Sample4);
    }
}

/// Камера обратно, как у всех остальных экранов.
pub fn leave(mut commands: Commands, flat: Option<Res<Flat>>, mut cams: Query<(Entity, &mut Projection, &mut Transform), With<Camera2d>>, mut windows: Query<&mut Window>) {
    let Some(flat) = flat else { return };
    for (e, mut p, mut t) in &mut cams {
        *p = flat.0.clone();
        *t = Transform::default();
        commands.entity(e).insert(Msaa::Off);
    }
    // окно могли растянуть, пока камера была в объёме: пусть `flow::pixel_perfect` пересчитает масштаб
    for mut w in &mut windows {
        w.set_changed();
    }
    commands.remove_resource::<Flat>();
}

pub fn set_fov(p: &mut Projection, fov: f32) {
    if let Projection::Perspective(p) = p {
        p.fov = fov;
    }
}

/// Поворот стоячего спрайта лицом к камере; `lean` 0 — ровно вверх, 1 — в плоскости экрана.
pub fn face(cam: &Transform, lean: f32) -> Quat {
    let right = cam.right().as_vec3();
    let right = Vec3::new(right.x, right.y, 0.0).normalize_or(Vec3::X);
    let up = Vec3::Z.lerp(cam.up().as_vec3(), lean).normalize_or(Vec3::Z);
    Quat::from_mat3(&Mat3::from_cols(right, up, right.cross(up).normalize_or(Vec3::NEG_Y))).normalize()
}

/// Предметы с одного листа, одной сеткой.
pub struct Shape {
    size: Vec2,
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    color: Vec<[f32; 4]>,
    /// Ноль — свет уже в цвете.
    normal: Vec<[f32; 3]>,
    index: Vec<u32>,
}

/// Прямоугольник листа в точках: левый верх, правый низ.
pub type Cut = [f32; 4];

/// Тушь: цвет и метка контура.
const INK: [f32; 4] = [0.0039, 0.0026, 0.0021, 0.7];
/// Что это за поверхность — прозрачность вершины; 1 — вещь во дворе. Те же числа в `space.wesl`.
pub mod mark {
    pub const CROWN: f32 = 0.92;
    /// Крашеное без рисунка: цвет — у вершины.
    pub const PLAIN: f32 = 0.935;
    /// Дом — задник: чем выше этаж, тем темнее.
    pub const HOUSE: f32 = 0.95;
    /// Машина: прозрачность листа говорит, где краска (`tools/zhiguli.html`).
    pub const CAR: f32 = 0.965;
    /// Стекло машины: сквозь него видно салон.
    pub const PANE: f32 = 0.9675;
    /// Вещь в руках: ночь её не гасит.
    pub const HELD: f32 = 0.98;
    /// Знак эффекта над чушпаном: свет ламп его не красит.
    pub const SIGN: f32 = 0.986;
    /// Лампочка, трубка вывески, экран: светит само, цвет — у вершины.
    pub const LAMP: f32 = 0.989;
    /// Комната: свет ламп и тени уже запечены в цвет вершины (`lobby/room.rs`); ярче единицы — светится само.
    pub const ROOM: f32 = 0.975;
    /// То же без рисунка; в `uv.x` — насколько светла сама вещь, без ламп.
    pub const CAST: f32 = 0.972;
    /// Гладкая матовая поверхность: зерно меняет оттенок, нормаль остаётся у самой грани.
    pub const SMOOTH: f32 = 0.991;
    /// Лепное без рисунка: цвет — у вершины, свет и тень — как на самих чушпанах. От матового до лакового.
    pub const SOLID: f32 = 0.992;
    pub const GLOSS: f32 = 0.998;
    /// Вода на открытой дороге: рябь и пена; в `uv.x` — насколько мелко.
    pub const WATER: f32 = 0.999;
}

impl Shape {
    /// `size` — размер листа в точках.
    pub fn new(size: Vec2) -> Self {
        Shape { size, pos: vec![], uv: vec![], color: vec![], normal: vec![], index: vec![] }
    }

    /// Углы: левый верх, правый верх, правый низ, левый низ. `shade` — яркость на глаз.
    pub fn quad(&mut self, v: [Vec3; 4], r: Cut, shade: Vec3) {
        let c = shade.powf(2.2).extend(1.0).to_array();
        let (a, b) = (Vec2::new(r[0], r[1]) / self.size, Vec2::new(r[2], r[3]) / self.size);
        self.pos.extend(v.map(|p| p.to_array()));
        self.uv.extend([[a.x, a.y], [b.x, a.y], [b.x, b.y], [a.x, b.y]]);
        self.color.extend([c; 4]);
        self.four();
    }

    pub fn tri(&mut self, v: [Vec3; 3], uv: [Vec2; 3], shade: f32) {
        self.quad([v[0], v[1], v[2], v[0]], [0.; 4], Vec3::splat(shade));
        let from = self.uv.len() - 4;
        for (k, i) in [0, 1, 2, 0].into_iter().enumerate() {
            self.uv[from + k] = (uv[i] / self.size).to_array();
        }
    }

    /// Последние четыре вершины — грань.
    fn four(&mut self) {
        self.normal.extend([[0.; 3]; 4]);
        let at = self.pos.len() as u32 - 4;
        self.index.extend([0, 2, 1, 0, 3, 2].map(|i| at + i));
    }

    /// Коробка: `faces` — перед, зад, правый и левый бок, сверху `top`.
    /// `at` — середина низа, `size` — ширина, толщина, высота; лицом к −y, `yaw` — поворот против часовой.
    pub fn block(&mut self, at: Vec3, size: Vec3, yaw: f32, faces: [Cut; 4], top: Option<Cut>, shade: f32) {
        let turn = Vec2::from_angle(yaw);
        let v = |x: f32, y: f32, z: f32| at + turn.rotate(Vec2::new(x * size.x, y * size.y) * 0.5).extend(z * size.z);
        let k = |k: f32| Vec3::splat(shade * k);
        let [front, back, right, left] = faces;
        self.quad([v(-1., -1., 1.), v(1., -1., 1.), v(1., -1., 0.), v(-1., -1., 0.)], front, k(1.0));
        self.quad([v(1., 1., 1.), v(-1., 1., 1.), v(-1., 1., 0.), v(1., 1., 0.)], back, k(0.94));
        self.quad([v(1., -1., 1.), v(1., 1., 1.), v(1., 1., 0.), v(1., -1., 0.)], right, k(0.76));
        self.quad([v(-1., 1., 1.), v(-1., -1., 1.), v(-1., -1., 0.), v(-1., 1., 0.)], left, k(0.66));
        if let Some(top) = top {
            self.quad([v(-1., 1., 1.), v(1., 1., 1.), v(1., -1., 1.), v(-1., -1., 1.)], top, k(1.12));
        }
    }

    /// Коробка с контуром тушью.
    pub fn solid(&mut self, at: Vec3, size: Vec3, yaw: f32, faces: [Cut; 4], top: Option<Cut>, shade: f32) {
        let from = self.len();
        self.block(at, size, yaw, faces, top, shade);
        self.hull(from);
    }

    pub fn len(&self) -> usize {
        self.pos.len()
    }

    /// Всё, что начиная с `from`, повернуть вокруг начала координат и поставить в `at`.
    pub fn turn(&mut self, from: usize, at: Vec3, yaw: f32) {
        let turn = Quat::from_rotation_z(yaw);
        self.pos[from..].iter_mut().for_each(|p| *p = (at + turn * Vec3::from(*p)).to_array());
        self.normal[from..].iter_mut().for_each(|n| *n = (turn * Vec3::from(*n)).to_array());
    }

    /// Всё, что начиная с `from`, поставить по `tf`: набок, вверх ногами, как угодно.
    pub fn place(&mut self, from: usize, tf: &Transform) {
        self.pos[from..].iter_mut().for_each(|p| *p = tf.transform_point(Vec3::from(*p)).to_array());
        self.normal[from..].iter_mut().for_each(|n| *n = (tf.rotation * Vec3::from(*n)).to_array());
    }

    /// Перекрасить: цвет вершины — по её месту.
    pub fn dye(&mut self, f: impl Fn(Vec3) -> Vec3) {
        for (c, p) in self.color.iter_mut().zip(&self.pos) {
            *c = f(Vec3::from(*p)).extend(c[3]).to_array();
        }
    }

    /// Всё, что начиная с `from`, растянуть по осям.
    pub fn stretch(&mut self, from: usize, k: Vec3) {
        self.pos[from..].iter_mut().for_each(|p| *p = (Vec3::from(*p) * k).to_array());
    }

    /// Всё, что начиная с `from`, подвинуть как угодно: каждую точку — своей меркой.
    pub fn warp(&mut self, from: usize, f: impl Fn(Vec3) -> Vec3) {
        self.pos[from..].iter_mut().for_each(|p| *p = f(Vec3::from(*p)).to_array());
    }

    /// Грань цвета `rgb` без рисунка, с двух сторон видна одинаково.
    pub fn plain(&mut self, v: [Vec3; 4], rgb: Vec3) {
        self.quad(v, [0.; 4], rgb);
        let from = self.len() - 4;
        self.mark(from, mark::PLAIN);
    }

    /// Грань с нормалью: у каждого угла своя точка листа, `out` — куда она смотрит.
    pub fn skin(&mut self, v: [Vec3; 4], uv: [Vec2; 4], out: Vec3, color: Vec3, mark: f32) {
        self.lit(v, uv, out, [color; 4], mark);
    }

    /// То же, а цвет у каждого угла свой: свет уже запечён.
    pub fn lit(&mut self, mut v: [Vec3; 4], mut uv: [Vec2; 4], out: Vec3, mut color: [Vec3; 4], mark: f32) {
        let mut n = (v[2] - v[0]).cross(v[1] - v[3]).normalize_or_zero();
        if n.dot(out) < 0. {
            v.reverse();
            uv.reverse();
            color.reverse();
            n = -n;
        }
        self.pos.extend(v.map(|p| p.to_array()));
        self.uv.extend(uv.map(|p| (p / self.size).to_array()));
        self.color.extend(color.map(|c| c.extend(mark).to_array()));
        self.four();
        let from = self.len() - 4;
        self.normal[from..].fill(n.to_array());
    }

    /// Контур тушью вокруг граней `skin`, начиная с `from`: общие углы сдвигаются вместе, силуэт без разрывов.
    pub fn outline(&mut self, from: usize, wide: f32) {
        let to = self.len();
        let key = |p: &[f32; 3]| p.map(|x| (x * 50.).round() as i32);
        let mut out = std::collections::HashMap::<[i32; 3], Vec3>::new();
        for i in from..to {
            *out.entry(key(&self.pos[i])).or_default() += Vec3::from(self.normal[i]);
        }
        for i in (from..to).step_by(4) {
            for k in i..i + 4 {
                let p = Vec3::from(self.pos[k]) + out[&key(&self.pos[k])].normalize_or_zero() * wide;
                self.pos.push(p.to_array());
                self.uv.push([0.; 2]);
                self.color.push(INK);
            }
            self.four();
        }
    }

    /// Контур тушью вокруг граней, начиная с вершины `from`: раздутая оболочка, видна только её изнанка.
    pub fn hull(&mut self, from: usize) {
        const WIDE: f32 = 0.42;
        let v: Vec<Vec3> = self.pos[from..].iter().map(|p| Vec3::from(*p)).collect();
        let (lo, hi) = v.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| (a.min(*p), b.max(*p)));
        let mid = (lo + hi) * 0.5;
        for q in v.chunks(4) {
            let mut q: [Vec3; 4] = q.try_into().unwrap();
            if (q[2] - q[0]).cross(q[1] - q[3]).dot((q[0] + q[1] + q[2] + q[3]) * 0.25 - mid) < 0. {
                q.reverse();
            }
            self.quad(q.map(|p| p + ((p - mid) / (hi - lo).max(Vec3::splat(0.1)) * 6.).clamp(Vec3::NEG_ONE, Vec3::ONE) * WIDE), [0.; 4], Vec3::ONE);
            let at = self.color.len() - 4;
            self.color[at..].fill(INK);
        }
    }

    /// Метка для шейдера у всего, что начиная с `from`, кроме контура.
    pub fn mark(&mut self, from: usize, mark: f32) {
        self.color[from..].iter_mut().filter(|c| c[3] == 1.0).for_each(|c| c[3] = mark);
    }

    /// Убрать микрорельеф только с матовых деталей, сохранив лак, стёкла, подсветку и контуры.
    pub fn smooth_matte(&mut self) {
        for c in &mut self.color {
            if c[3] == mark::SOLID {
                c[3] = mark::SMOOTH;
            }
        }
    }

    /// Крона: рваный шар из `m` поясов (чётное); `leaf` — кусок листвы, свет считает шейдер.
    pub fn puff(&mut self, at: Vec3, r: Vec3, seed: f32, leaf: Cut, color: Vec3, m: usize) {
        let sides = m * 2 + 1;
        // туда и обратно: у листвы нет шва
        let wave = |k: usize| (k as f32 / 2. % 2. - 1.).abs();
        let mut v = vec![];
        for j in 0..=m {
            for i in 0..sides {
                let around = i % (sides - 1);
                let (a, b) = (around as f32 / (sides - 1) as f32 * 2. * PI, j as f32 / m as f32 * PI);
                let n = Vec3::new(b.sin() * a.cos(), b.sin() * a.sin(), -b.cos());
                let w = ((around * 7 + j * 13) as f32 * 1.7 + seed).sin() * 0.5 + ((i % 2) ^ (j % 2)) as f32 * 0.5;
                let uv = Vec2::new(leaf[0] + (leaf[2] - leaf[0]) * wave(i), leaf[1] + (leaf[3] - leaf[1]) * wave(j));
                v.push((at + n * r * (1. + (w - 0.2) * 0.17 * b.sin()), (n / r).normalize(), uv / self.size));
            }
        }
        let from = self.len();
        self.grid(sides, &v, 0.6);
        self.color[from..].iter_mut().filter(|c| c[3] == 1.0).for_each(|c| *c = color.powf(2.2).extend(mark::CROWN).to_array());
    }

    /// Точёное вокруг оси z: `profile` — радиус и высота, снизу вверх; потом всё ставится по `tf`. Пологий излом сглажен,
    /// крутой — кромка. `mark` — `SOLID`…`GLOSS` или светится само (`HELD`), `ink` — толщина туши.
    pub fn lathe(&mut self, tf: &Transform, profile: &[Vec2], sides: usize, color: Vec3, mark: f32, ink: f32) {
        let last = profile.len() - 2;
        // куда смотрит отрезок профиля
        let out = |k: usize| {
            let d = profile[k + 1] - profile[k];
            Vec2::new(d.y, -d.x).normalize_or(Vec2::X)
        };
        let soft = |k: usize, other: usize| if out(k).dot(out(other)) > 0.7 { (out(k) + out(other)).normalize() } else { out(k) };
        // точка профиля, отодвинутая наружу на толщину туши
        let wide = |k: usize| {
            let (a, b) = (out(k.saturating_sub(1)), out(k.min(last)));
            let n = (a + b).normalize_or(b);
            (profile[k] + n * ink / n.dot(b).max(0.5)).max(Vec2::new(0., f32::MIN))
        };
        let round: Vec<Vec2> = (0..=sides).map(|i| Vec2::from_angle((i % sides) as f32 / sides as f32 * 2. * PI)).collect();
        for hull in [false, true] {
            if hull && ink <= 0. {
                break;
            }
            for k in 0..=last {
                let rows = if hull { [(wide(k), out(k)), (wide(k + 1), out(k))] } else { [(profile[k], soft(k, k.saturating_sub(1))), (profile[k + 1], soft(k, (k + 1).min(last)))] };
                let from = self.pos.len() as u32;
                for (p, n) in rows {
                    for (i, a) in round.iter().enumerate() {
                        self.pos.push(tf.transform_point((a * p.x).extend(p.y)).to_array());
                        self.normal.push((tf.rotation * ((a * n.x).extend(n.y) / tf.scale)).normalize_or_zero().to_array());
                        // по этим числам шейдер кладёт мазки: они едут вместе с вещью
                        self.uv.push([i as f32 / sides as f32 * 6., p.y * tf.scale.z]);
                        self.color.push(if hull { INK } else { color.extend(mark).to_array() });
                    }
                }
                let row = sides as u32 + 1;
                self.index.extend((0..sides as u32).map(|i| from + i).flat_map(|a| [a, a + 1, a + row + 1, a, a + row + 1, a + row]));
            }
        }
    }

    /// Шар (или яйцо) из `m` поясов.
    pub fn orb(&mut self, at: Vec3, r: Vec3, m: usize, color: Vec3, mark: f32, ink: f32) {
        let arc: Vec<Vec2> = (0..=m).map(|j| j as f32 / m as f32 * PI).map(|a| Vec2::new(a.sin(), -a.cos())).collect();
        self.lathe(&Transform::from_translation(at).with_scale(r), &arc, m * 2, color, mark, ink / r.max_element());
    }

    /// Палка от `a` до `b`; `r` — радиусы концов.
    pub fn rod(&mut self, a: Vec3, b: Vec3, r: (f32, f32), sides: usize, color: Vec3, mark: f32, ink: f32) {
        let Some(to) = (b - a).try_normalize() else { return };
        let tf = Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::Z, to));
        let long = a.distance(b);
        self.lathe(&tf, &[Vec2::ZERO, Vec2::new(r.0, 0.), Vec2::new(r.1, long), Vec2::new(0., long)], sides, color, mark, ink);
    }

    /// Лепной брусок с серединой в `tf`.
    pub fn bar(&mut self, tf: &Transform, size: Vec3, color: Vec3, mark: f32, ink: f32) {
        let from = self.len();
        for k in 0..3 {
            for side in [-1., 1.] {
                let (mut n, mut u, mut v) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
                (n[k], u[(k + 1) % 3], v[(k + 2) % 3]) = (side, 1., 1.);
                let q = [(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)];
                let at = q.map(|(a, b)| tf.transform_point((n + u * a + v * b) * size * 0.5));
                let uv = q.map(|(a, b)| Vec2::new(a * size.dot(u), b * size.dot(v)) * 0.5 * self.size);
                self.skin(at, uv, tf.rotation * n, color, mark);
            }
        }
        if ink > 0. {
            self.outline(from, ink * 1.7);
        }
    }

    /// Отражение в воде на высоте `level` всего, что начиная с `from`.
    pub fn mirror(&mut self, from: usize, level: f32) {
        let shift = (self.len() - from) as u32;
        self.pos.extend_from_within(from..);
        self.normal.extend_from_within(from..);
        self.uv.extend_from_within(from..);
        self.color.extend_from_within(from..);
        let to = from + shift as usize;
        self.pos[to..].iter_mut().for_each(|p| p[2] = 2. * level - p[2]);
        self.normal[to..].iter_mut().for_each(|n| n[2] = -n[2]);
        // зеркало выворачивает обход, а тушь видна только с изнанки
        let back: Vec<u32> = self.index.chunks(3).filter(|t| t.iter().all(|&i| i >= from as u32)).flat_map(|t| [t[0], t[2], t[1]].map(|i| i + shift)).collect();
        self.index.extend(back);
    }

    /// Запечь свет в лепное, начиная с `from`: цвет вершины умножается на `light` (место, нормаль).
    pub fn bake(&mut self, from: usize, light: impl Fn(Vec3, Vec3) -> Vec3) {
        for i in from..self.len() {
            if (0.99..0.9995).contains(&self.color[i][3]) {
                let c = Vec4::from(self.color[i]).truncate();
                self.uv[i] = [c.dot(Vec3::new(0.21, 0.72, 0.07)), 0.];
                self.color[i] = (c * light(self.pos[i].into(), self.normal[i].into())).extend(mark::CAST).to_array();
            }
        }
    }

    /// Крашеное, начиная с `from`: рисунка нет, краска `color` уже в цвете вершин, а фарам и фонарику нужна она сама.
    pub fn enamel(&mut self, from: usize, color: Vec3) {
        for i in from..self.len() {
            self.uv[i] = [color.dot(Vec3::new(0.21, 0.72, 0.07)), 0.];
            self.color[i][3] = mark::CAST;
        }
    }

    /// Светящемуся (`HELD`) и лакированному (`CAR`) без рисунка, начиная с `from`, — белая точка листа `white`.
    pub fn blank(&mut self, from: usize, white: Vec2) {
        for i in from..self.len() {
            if matches!(self.color[i][3], mark::HELD | mark::CAR) {
                self.uv[i] = (white / self.size).to_array();
            }
        }
    }

    /// Отражение в стенном зеркале, что стоит поперёк y: всё, что целиком годится по `keep`, в цвете `tone`.
    pub fn glass(&self, y: f32, tone: Vec3, keep: impl Fn(Vec3) -> bool) -> Shape {
        let mut s = Shape::new(self.size);
        let mut moved = vec![u32::MAX; self.len()];
        for t in self.index.chunks(3).filter(|t| t.iter().all(|&i| keep(self.pos[i as usize].into()))) {
            // зеркало выворачивает обход
            for i in [t[0], t[2], t[1]].map(|i| i as usize) {
                if moved[i] == u32::MAX {
                    moved[i] = s.len() as u32;
                    let ([x, was, z], [nx, ny, nz]) = (self.pos[i], self.normal[i]);
                    s.pos.push([x, 2. * y - was, z]);
                    s.normal.push([nx, -ny, nz]);
                    s.uv.push(self.uv[i]);
                    s.color.push((Vec4::from(self.color[i]) * tone.extend(1.)).to_array());
                }
                s.index.push(moved[i]);
            }
        }
        s
    }

    /// «Фанерка»: силуэт, повторённый по толщине; середина темнее, как срез.
    pub fn board(&mut self, at: Vec3, size: Vec3, yaw: f32, cut: Cut, shade: f32) {
        let turn = Vec2::from_angle(yaw);
        let n = ((size.y / 0.45).round() as usize).max(2);
        for i in 0..=n {
            let y = (0.5 - i as f32 / n as f32) * size.y;
            let v = |x: f32, z: f32| at + turn.rotate(Vec2::new(x * size.x * 0.5, y)).extend(z * size.z);
            let k = if i == 0 || i == n { Vec3::ONE } else { Vec3::new(0.72, 0.68, 0.64) };
            self.quad([v(-1., 1.), v(1., 1.), v(1., 0.), v(-1., 0.)], cut, k * shade);
        }
    }

    /// Небо со всех сторон.
    pub fn sky(&mut self) {
        let from = self.color.len();
        for turn in [Quat::IDENTITY, Quat::from_rotation_x(FRAC_PI_2), Quat::from_rotation_x(-FRAC_PI_2), Quat::from_rotation_y(FRAC_PI_2), Quat::from_rotation_y(-FRAC_PI_2)] {
            let v = [(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)].map(|(x, y)| turn * Vec3::new(x, y, 1.0) * 3000.0);
            self.quad(v, [0.0; 4], Vec3::ONE);
        }
        self.color[from..].iter_mut().for_each(|c| c[3] = 0.0);
    }

    /// Лепная поверхность сеткой: ряды по `row` вершин (место, нормаль, точка листа), наружу — против часовой.
    /// `ink` — толщина контура тушью.
    pub fn grid(&mut self, row: usize, v: &[(Vec3, Vec3, Vec2)], ink: f32) {
        for hull in [0.0, ink].into_iter().take(if ink > 0. { 2 } else { 1 }) {
            let from = self.pos.len() as u32;
            for &(p, n, uv) in v {
                self.pos.push((p + n * hull).to_array());
                self.normal.push(n.to_array());
                self.uv.push(uv.to_array());
                self.color.push(if hull > 0.0 { INK } else { [1.0; 4] });
            }
            let row = row as u32;
            for j in 0..v.len() as u32 / row - 1 {
                for i in 0..row - 1 {
                    let a = from + j * row + i;
                    self.index.extend([a, a + 1, a + row + 1, a, a + row + 1, a + row]);
                }
            }
        }
    }

    /// Двор с воды: небо под ногами.
    pub fn deep_sky(&mut self) {
        let from = self.len();
        self.quad([(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)].map(|(x, y)| Vec3::new(x, y, -1.) * 2990.), [0.; 4], Vec3::ONE);
        self.mark(from, 0.);
    }

    pub fn faces(&self) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        self.index.chunks_exact(3).map(|t| [0, 1, 2].map(|k| self.pos[t[k] as usize].into()))
    }

    /// Цвет каждого треугольника, по порядку `faces`.
    #[cfg(test)]
    pub fn tints(&self) -> impl Iterator<Item = [f32; 3]> + '_ {
        self.index.chunks_exact(3).map(|t| { let c = self.color[t[0] as usize]; [c[0], c[1], c[2]] })
    }

    #[cfg(test)]
    pub fn triangles(&self) -> Vec<([Vec3; 3], [Vec2; 3])> {
        self.index.chunks(3).map(|t| ([0, 1, 2].map(|k| self.pos[t[k] as usize].into()), [0, 1, 2].map(|k| self.uv[t[k] as usize].into()))).collect()
    }

    /// Лист дорос до своего размера `leaf` уже после лепки: точки — в доли.
    pub fn fit(&mut self, leaf: Vec2) {
        self.uv.iter_mut().for_each(|p| *p = (Vec2::from(*p) / leaf).to_array());
    }

    pub fn is_empty(&self) -> bool {
        self.pos.is_empty()
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color)
            .with_inserted_indices(Indices::U32(self.index))
    }

    pub fn spawn(self, commands: &mut Commands, meshes: &mut Assets<Mesh>, sheets: &mut Assets<Sheet3d>, image: Handle<Image>, scope: impl Bundle) {
        commands.spawn((Mesh2d(meshes.add(self.mesh())), MeshMaterial2d(sheets.add(Sheet3d::new(image))), NoFrustumCulling, scope));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::PlayerInfo;

    #[test]
    fn smooth_matte_preserves_other_finishes() {
        let mut s = Shape::new(Vec2::ONE);
        let other = [mark::GLOSS, mark::CAR, mark::PANE, mark::SIGN, mark::LAMP, INK[3]];
        for m in [mark::SOLID].into_iter().chain(other) {
            s.skin([Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y], [Vec2::ZERO; 4], Vec3::Z, Vec3::ONE, m);
        }
        s.smooth_matte();
        for (quad, m) in s.color.chunks_exact(4).zip([mark::SMOOTH].into_iter().chain(other)) {
            assert!(quad.iter().all(|c| *c == [1., 1., 1., m]));
        }
    }

    /// V — в глаза, ещё раз — обратно; пока держат, вид один. Выбрали первое лицо или я стрелок на балконе — V молчит.
    #[test]
    fn v_toggles_the_view() {
        let run = |view: Option<bool>, game: Game, caps: [i32; 2]| {
            let player = |i: usize| PlayerInfo { name: "x".into(), character: 0, hat: 0, is_bot: i > 0, caps: caps[i], mess: 0, color: Color::NONE, slot: None, you: i == 0 };
            let mut w = World::new();
            let mut mstate = MatchState::default();
            (mstate.schedule, mstate.view) = (vec![game], view);
            w.insert_resource(mstate);
            w.insert_resource(Roster { players: vec![player(0), player(1)] });
            w.insert_resource(Inside(false));
            w.init_resource::<ButtonInput<KeyCode>>();
            w.init_resource::<crate::settings::Settings>();
            w.init_resource::<ButtonInput<MouseButton>>();
            let id = w.register_system(peek);
            let states = [false, true, true, false, false, true].map(|down| {
                let mut keys = w.resource_mut::<ButtonInput<KeyCode>>();
                if down { keys.press(KeyCode::KeyV) } else { keys.release(KeyCode::KeyV) }
                w.run_system(id).unwrap();
                w.resource::<Inside>().0
            });
            if game == Game::Paintball && view == Some(false) {
                use crate::settings::{Bind, Button, Settings};
                w.resource_mut::<Settings>().keys[Bind::View as usize] = [Some(Button::Mouse(MouseButton::Back)), None];
                w.run_system(id).unwrap();
                assert!(!w.resource::<Inside>().0);
                w.resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Back);
                w.run_system(id).unwrap();
                assert!(w.resource::<Inside>().0);
            }
            states
        };
        for game in [Game::Zhiguli, Game::Paintball] {
            assert_eq!(run(Some(false), game, [0, 1]), [false, true, true, true, true, false], "{game:?}");
        }
        assert_eq!(run(Some(true), Game::Zhiguli, [0, 1]), [false; 6], "выбрали первое лицо");
        assert_eq!(run(Some(false), Game::Balkon, [0, 1]), [false; 6], "я стрелок");
        assert!(run(Some(false), Game::Balkon, [1, 0])[1], "я бегу");
    }
}
