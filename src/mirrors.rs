//! Зеркала машин. За каждым стеклом стоит своя маленькая камера и смотрит назад, её картинка — на стекле.
//! Игра каждый кадр говорит, где стёкла той машины, в которой сидим (`Mirrors::set`); молчит — зеркал нет.
//! Качество — `Opt::Mirror`: выключено — нарисованные на салоне полоски, низкое — условный вид назад
//! (`behind`), выше — настоящий, по одному стеклу за кадр. Камера не носит `Camera2d`: на главную так смотрит вся игра.
use bevy::{
    camera::{CameraUpdateSystems, Hdr, RenderTarget, visibility::{NoFrustumCulling, RenderLayers}},
    core_pipeline::{Core2d, core_2d::{AlphaMask2d, Opaque2d, Transparent2d, extract_core_2d_camera_phases}, tonemapping::Tonemapping},
    image::ImageSampler,
    prelude::*,
    render::{
        Extract, ExtractSchedule, RenderApp,
        batching::gpu_preprocessing::GpuPreprocessingMode,
        camera::CameraRenderGraph,
        render_phase::{BinnedRenderPhase, SortedRenderPhase, ViewBinnedRenderPhases, ViewSortedRenderPhases},
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        sync_world::RenderEntity,
        renderer::RenderDevice,
        view::RetainedViewEntity,
    },
};

use crate::{
    clay::{Clay, Pose},
    minigames::balkon::view::{Skin, Troupe},
    settings::{Opt, Settings},
};

/// Слои: что видит только главная камера (своё тело без головы, сами стёкла, поля плоских игр) и что — только зеркала (он же целиком).
pub const EYES: usize = 1;
const BACK: usize = 2;
/// Стекло чуть выпуклое: во сколько раз видно шире, чем в плоском. Салонное и боковые.
const WIDE: [f32; 3] = [1.5, 2.6, 2.6];

/// Стекло: середина и оси (x — нос машины, z — верх), размер в мире и насколько его не закрыл песок.
#[derive(Clone, Copy)]
struct Pane {
    at: Transform,
    size: Vec2,
    clear: f32,
}

/// Что показывать условной картинке: далеко ли буря (бесконечность — нет её), темно ли, горит ли молния.
#[derive(Clone, Copy)]
pub struct Back {
    pub gap: f32,
    pub night: f32,
    pub flash: f32,
}
impl Default for Back {
    fn default() -> Self {
        Back { gap: f32::INFINITY, night: 0.35, flash: 0. }
    }
}

/// Стёкла этого кадра: салонное, левое, правое.
#[derive(Resource, Default)]
pub struct Mirrors {
    panes: [Option<Pane>; 3],
    /// Сидит в кресле: в зеркале виден и он сам.
    pub sat: bool,
    /// Каким его видят другие. Нет — той же позой, что и из глаз.
    pub me: Option<(Transform, Pose)>,
    pub back: Back,
}

/// Настоящие ли зеркала при этих настройках.
pub fn real(prefs: &Settings) -> bool {
    prefs.val(Opt::Mirror) >= 2
}

impl Mirrors {
    pub fn set(&mut self, k: usize, at: Transform, size: Vec2, clear: f32) {
        self.panes[k] = Some(Pane { at: at.with_scale(Vec3::ONE), size, clear });
    }
}

impl Pane {
    /// Положение камеры за стеклом, ближняя граница и угол обзора по высоте.
    fn lens(&self, k: usize, eye: Vec3) -> (Transform, f32, f32) {
        let distance = eye.distance(self.at.translation).max(0.1);
        // боковые отвёрнуты чуть наружу, все — чуть вниз
        let out = [0., 0.1, -0.1][k];
        let local = Vec3::new(-1., out, -0.03).normalize();
        let back = self.at.rotation * local;
        let tf = Transform::from_translation(self.at.translation - back * distance).looking_to(back, self.at.rotation * Vec3::Z);
        // Срез перпендикулярен взгляду, а стекло наклонено к нему. Отступаем от дальнего
        // угла стекла с запасом на ободок, иначе камера видит угол собственной рамки.
        let corner = local.yz().abs().dot(self.size) * 0.5;
        let near = distance + corner + 0.02 * self.size.x;
        (tf, near, 2. * (self.size.y * 0.5 * WIDE[k] / distance).atan())
    }

    /// Попадает ли стекло в кадр: нет — камере за ним работать незачем.
    fn seen(&self, eye: &Transform, lens: &Projection, wide: f32) -> bool {
        let Projection::Perspective(p) = lens else { return false };
        let at = eye.compute_affine().inverse().transform_point3(self.at.translation);
        let (up, r) = ((p.fov * 0.5).tan() * wide * -at.z, self.size.length() * 0.5);
        at.z < 0. && at.y.abs() < up + r && at.x.abs() < up * p.aspect_ratio + r
    }
}

/// Камера за стеклом номер такой-то. В мире видеокарты — метка: это не главная камера.
#[derive(Component, Clone, Copy)]
pub struct Lens(usize);
/// Само стекло.
#[derive(Component)]
struct Shard(usize);
/// Сидящий целиком, для зеркал; второй ли это слой.
#[derive(Component)]
struct Twin(bool);

pub struct MirrorsPlugin;

impl Plugin for MirrorsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Mirrors>()
            .add_systems(Startup, setup)
            .add_systems(PostUpdate, (twin, reflect).chain().before(CameraUpdateSystems).before(TransformSystems::Propagate));
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        // Bevy выбрасывает очереди всех камер без `Camera2d`: свои на это время убираем
        render.init_resource::<Held>().add_systems(ExtractSchedule, (extract, hold.before(extract_core_2d_camera_phases), phases.after(extract_core_2d_camera_phases)));
    }
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let drawn = images.add(Image::new_fill(Extent3d { width: DRAWN.0, height: DRAWN.1, depth_or_array_layers: 1 }, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Rgba8UnormSrgb, default()));
    for k in 0..3 {
        commands.spawn((
            Lens(k),
            Camera { is_active: false, order: -10 + k as isize, ..default() },
            CameraRenderGraph::new(Core2d),
            Projection::Perspective(default()),
            RenderTarget::None { size: UVec2::ONE },
            Tonemapping::None,
            RenderLayers::from_layers(&[0, BACK]),
        ));
        commands.spawn((Shard(k), Sprite { flip_x: true, ..default() }, NoFrustumCulling, RenderLayers::layer(EYES), Visibility::Hidden));
    }
    for ink in [false, true] {
        commands.spawn((Twin(ink), Mesh2d::default(), MeshMaterial2d::<Clay>::default(), NoFrustumCulling, RenderLayers::layer(BACK), Visibility::Hidden));
    }
    commands.insert_resource(Drawn { image: drawn, wait: 0. });
}

/// Условная картинка «низкого» качества и сколько кадров до следующей.
#[derive(Resource)]
struct Drawn {
    image: Handle<Image>,
    wait: f32,
}
const DRAWN: (u32, u32) = (112, 32);

/// Своё тело из глаз — без головы и крупнее. Глазам — оно, зеркалам — он же целиком, каким его видят другие.
#[allow(clippy::type_complexity)]
fn twin(
    mut commands: Commands,
    (mut mirrors, prefs, troupe, device): (ResMut<Mirrors>, Res<Settings>, Option<Res<Troupe>>, Option<Res<RenderDevice>>),
    mut clays: ResMut<Assets<Clay>>,
    skins: Query<(Entity, &Skin, &Transform, &Visibility, Option<&RenderLayers>), Without<Twin>>,
    mut twins: Query<(&Twin, &mut Mesh2d, &mut MeshMaterial2d<Clay>, &mut Transform, &mut Visibility)>,
    mut pair: Local<Option<[Handle<Clay>; 2]>>,
) {
    let me = mirrors.me.take();
    let live = real(&prefs) && mirrors.sat && mirrors.panes.iter().any(Option::is_some);
    let own = troupe.as_ref().and_then(|t| t.hide).filter(|_| live);
    let mut stands = None;
    for (e, &Skin(i, _), at, vis, layers) in &skins {
        let mine = own == Some(i);
        let want = RenderLayers::layer(if mine { EYES } else { 0 });
        if layers.unwrap_or(&default()) != &want {
            commands.entity(e).insert(want);
        }
        if mine && *vis != Visibility::Hidden {
            stands = Some(*at);
        }
    }
    let shown = own.zip(stands).and_then(|(i, at)| {
        let g = troupe.as_ref()?.gait.get(i)?;
        let src = clays.get(&g.skins[0])?;
        let (at, pose) = me.unwrap_or_else(|| (at, src.pose.clone()));
        Some((g.meshes[0].clone(), at, pose, src.tint, src.light, src.rally_driver))
    });
    if let Some((_, _, pose, tint, light, rally)) = &shown {
        for skin in pair.get_or_insert_with(|| Clay::figure(device.as_deref(), pose.clone(), *light).pair(&mut clays)) {
            let Some(mut c) = clays.get_mut(&*skin) else { continue };
            if c.rally_driver != *rally {
                c.rally_driver = *rally;
            }
            Clay::relight(&mut c, light);
            Clay::animate(c, pose, *tint, false);
        }
    }
    for (Twin(ink), mut mesh, mut paint, mut tf, mut vis) in &mut twins {
        vis.set_if_neq(if shown.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let (Some((shape, at, ..)), Some(pair)) = (&shown, &*pair) {
            mesh.set_if_neq(Mesh2d(shape.clone()));
            paint.set_if_neq(MeshMaterial2d(pair[*ink as usize].clone()));
            *tf = *at;
        }
    }
}

/// Поставить стёкла и камеры за ними.
#[allow(clippy::type_complexity)]
fn reflect(
    mut commands: Commands,
    (time, prefs): (Res<Time>, Res<Settings>),
    (mut mirrors, mut drawn): (ResMut<Mirrors>, ResMut<Drawn>),
    (mut images, mut look): (ResMut<Assets<Image>>, ResMut<crate::look::Look>),
    main: Query<(&Transform, &Projection, &Msaa, Has<Hdr>), With<Camera2d>>,
    mut lenses: Query<(Entity, &Lens, &mut Camera, &mut Transform, &mut Projection, &mut Msaa, Has<Hdr>), Without<Camera2d>>,
    mut shards: Query<(&Shard, &mut Transform, &mut Visibility, &mut Sprite), (Without<Lens>, Without<Camera2d>)>,
    mut made: Local<[(UVec2, bool, Handle<Image>); 3]>,
    mut turns: Local<(u32, [u32; 3])>,
) {
    let Mirrors { panes, back, .. } = std::mem::take(&mut *mirrors);
    let Ok((eye, lens, aa, hdr)) = main.single() else { return };
    // боковое зеркало едет вместе с нами: на ходу его не смазывает, иначе в нём ничего не разглядеть
    look.mine = if panes.iter().any(Option::is_some) { 26. } else { 9. };
    let quality = prefs.val(Opt::Mirror);
    let panes: [Option<Pane>; 3] = std::array::from_fn(|k| panes[k].filter(|p| quality > 0 && p.seen(eye, lens, look.wide())));
    // каждое зеркало — ещё один проход по всей сцене, поэтому за кадр обновляем одно, по очереди; только что показавшееся — сразу
    let (now, drew) = &mut *turns;
    *now += 1;
    let next = (0..3).filter(|&k| panes[k].is_some()).min_by_key(|&k| drew[k]);
    for (e, &Lens(k), mut cam, mut tf, mut see, mut msaa, was) in &mut lenses {
        let live = panes[k].filter(|_| quality >= 2 && (next == Some(k) || drew[k] == 0 || *now - drew[k] > 4));
        if cam.is_active != live.is_some() {
            cam.is_active = live.is_some();
        }
        let Some(p) = live else { continue };
        drew[k] = *now;
        // длинной стороне салонного хватает 640 точек, боковым — 400: крупнее на экране они не бывают
        let long = [640., 400., 400.][k] * if quality >= 3 { 1. } else { 0.5 };
        let size = (p.size / p.size.max_element() * long).round().as_uvec2().max(UVec2::ONE);
        if (made[k].0, made[k].1) != (size, hdr) {
            // яркость больше единицы нужна и в зеркале: выдержку подбирает главная камера
            let format = if hdr { TextureFormat::Rgba16Float } else { TextureFormat::Rgba8UnormSrgb };
            let image = Image { sampler: ImageSampler::linear(), ..Image::new_target_texture(size.x, size.y, format, None) };
            made[k] = (size, hdr, images.add(image));
            commands.entity(e).insert(RenderTarget::Image(made[k].2.clone().into()));
        }
        match (hdr, was) {
            (true, false) => _ = commands.entity(e).insert(Hdr),
            (false, true) => _ = commands.entity(e).remove::<Hdr>(),
            _ => {}
        }
        msaa.set_if_neq(*aa);
        let (at, near, fov) = p.lens(k, eye.translation);
        *tf = at;
        if let (Projection::Perspective(to), Projection::Perspective(from)) = (&mut *see, lens) {
            (to.fov, to.near, to.far) = (fov, near, from.far);
        }
    }
    if quality == 1 && panes.iter().any(Option::is_some) {
        // раз в дюжину кадров: стена растёт медленно, а клубится и так заметно
        drawn.wait -= 1.;
        if (drawn.wait <= 0. || back.flash > 0.5) && let Some(mut img) = images.get_mut(&drawn.image) && let Some(data) = &mut img.data {
            drawn.wait = 12.;
            for (i, px) in data.chunks_exact_mut(4).enumerate() {
                let (x, y) = (i as u32 % DRAWN.0, i as u32 / DRAWN.0);
                let c = behind(x as f32 / DRAWN.0 as f32, y as f32 / DRAWN.1 as f32, &back, time.elapsed_secs_wrapped());
                let c = Color::linear_rgb(c.x, c.y, c.z).to_srgba().to_u8_array();
                px.copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    }
    for (&Shard(k), mut tf, mut vis, mut art) in &mut shards {
        vis.set_if_neq(if panes[k].is_some() { Visibility::Visible } else { Visibility::Hidden });
        let Some(p) = panes[k] else { continue };
        // лицом к водителю
        *tf = p.at * Transform::from_rotation(Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Y, Vec3::Z, Vec3::NEG_X)));
        let image = if quality >= 2 { &made[k].2 } else { &drawn.image };
        // узкие боковые берут от условной картинки кусок сбоку от дороги
        let rect = (quality < 2 && k > 0).then(|| if k == 1 { Rect::new(62., 0., 83., 32.) } else { Rect::new(29., 0., 50., 32.) });
        let next = Sprite {
            image: image.clone(),
            custom_size: Some(p.size),
            rect,
            // настоящее стекло чуть темнит
            color: if quality >= 2 { Color::linear_rgba(0.82, 0.86, 0.9, p.clear) } else { Color::WHITE.with_alpha(p.clear) },
            // камера смотрит назад: её право — лево водителя
            flip_x: quality >= 2,
            ..default()
        };
        if art.image != next.image || art.custom_size != next.custom_size || art.rect != next.rect || art.color != next.color || art.flip_x != next.flip_x {
            *art = next;
        }
    }
}

/// Что в зеркале: заря или ночь, дорога и стена пыли — тем выше, чем она ближе.
fn behind(u: f32, v: f32, &Back { gap, night, flash }: &Back, t: f32) -> Vec3 {
    let up = 0.52 - v;
    let soft = |x: f32, y: f32| (x * 9. + (y * 7. + t * 0.6).sin() * 1.3).sin() * 0.5 + (x * 21. - t * 0.4 + y * 5.).sin() * 0.28 + (y * 23. + x * 11.).sin() * 0.22;
    let sky = Vec3::new(0.30, 0.20, 0.30).lerp(Vec3::new(0.10, 0.13, 0.26), (up * 2.4).clamp(0., 1.)).lerp(Vec3::new(0.012, 0.016, 0.032), night);
    let mut c = if up > 0. {
        sky
    } else {
        let road = ((u - 0.5).abs() < 0.03 - up * 0.62) as u8 as f32;
        Vec3::new(0.055, 0.06, 0.032).lerp(Vec3::new(0.075, 0.068, 0.07), road) * (1. - 0.82 * night)
    };
    if gap.is_finite() {
        let tall = (60. / (gap.max(0.) + 60.)).powf(0.8) * 0.72 + 0.03 * soft(u, 0.);
        let wall = ((tall - up) * 26.).clamp(0., 1.) * ((up + 0.05 + tall * 0.55) * 14.).clamp(0., 1.);
        let dust = Vec3::new(0.34, 0.19, 0.09) * (0.72 + 0.34 * soft(u, up * 2.)) * (1. - 0.78 * night) + Vec3::new(0.7, 0.62, 0.75) * flash * (1. - (u - 0.4 - 0.2 * soft(t, 1.)).abs() * 3.).max(0.);
        c = c.lerp(dust, wall);
    }
    // стекло темнит
    (c * Vec3::new(0.42, 0.44, 0.52)).max(Vec3::ZERO)
}

// ---------------------------------------------------------------- видеокарта

/// Для видеокарты зеркало — такая же камера 2D, как главная; метка `Lens` остаётся при ней.
fn extract(mut commands: Commands, lenses: Extract<Query<(RenderEntity, &Lens)>>) {
    for (e, lens) in &lenses {
        commands.entity(e).insert((Camera2d, *lens));
    }
}

/// Очереди на рисование у зеркал: сплошное, вырезанное, прозрачное. В них живёт то, что Bevy не пересобирает каждый кадр.
#[derive(Resource, Default)]
struct Held(Vec<(RetainedViewEntity, BinnedRenderPhase<Opaque2d>, BinnedRenderPhase<AlphaMask2d>, SortedRenderPhase<Transparent2d>)>);
type Queues<'w> = (ResMut<'w, ViewBinnedRenderPhases<Opaque2d>>, ResMut<'w, ViewBinnedRenderPhases<AlphaMask2d>>, ResMut<'w, ViewSortedRenderPhases<Transparent2d>>);

fn hold(mut held: ResMut<Held>, (mut solid, mut cut, mut clear): Queues, lenses: Extract<Query<(Entity, &Camera), With<Lens>>>) {
    held.0.clear();
    for (e, _) in lenses.iter().filter(|l| l.1.is_active) {
        let view = RetainedViewEntity::new(e.into(), None, 0);
        if let (Some(a), Some(b), Some(c)) = (solid.remove(&view), cut.remove(&view), clear.remove(&view)) {
            held.0.push((view, a, b, c));
        }
    }
}

/// Вернуть очереди и начать новый кадр, как это делает `extract_core_2d_camera_phases` у главной.
fn phases(mut held: ResMut<Held>, (mut solid, mut cut, mut clear): Queues, lenses: Extract<Query<(Entity, &Camera), With<Lens>>>) {
    for (view, a, b, c) in held.0.drain(..) {
        solid.insert(view, a);
        cut.insert(view, b);
        clear.insert(view, c);
    }
    for (e, _) in lenses.iter().filter(|l| l.1.is_active) {
        let view = RetainedViewEntity::new(e.into(), None, 0);
        solid.prepare_for_new_frame(view, GpuPreprocessingMode::None);
        cut.prepare_for_new_frame(view, GpuPreprocessingMode::None);
        clear.prepare_for_new_frame(view);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Зеркало смотрит назад, а то, что сзади слева, видно слева — как в жизни.
    #[test]
    fn mirror_shows_the_road_behind_and_keeps_sides() {
        // машина носом по x, водитель слева и сзади стекла
        let pane = Pane { at: Transform::from_xyz(0.6, 0., 1.3), size: Vec2::new(0.224, 0.064), clear: 1. };
        let eye = Vec3::new(-0.1, 0.37, 1.2);
        let (tf, near, fov) = pane.lens(0, eye);
        assert!(tf.forward().dot(Vec3::NEG_X) > 0.99);
        // камера за стеклом, и всё до него срезано
        let distance = eye.distance(pane.at.translation);
        assert!((tf.translation.distance(pane.at.translation) - distance).abs() < 1e-5);
        assert!(tf.translation.x > pane.at.translation.x && near > distance);
        let clip = Mat4::perspective_infinite_reverse_rh(fov, pane.size.x / pane.size.y, near) * tf.to_matrix().inverse();
        let on = |p: Vec3| {
            let c = clip * p.extend(1.);
            // стекло вывернуто слева направо (`flip_x`)
            (c.w > near).then(|| Vec2::new(-c.x, c.y) / c.w)
        };
        let left = on(Vec3::new(-20., 3., 1.)).unwrap();
        let right = on(Vec3::new(-20., -3., 1.)).unwrap();
        assert!(left.x < -0.2 && right.x > 0.2 && left.abs().max_element() < 1., "{left} {right}");
        assert!(on(Vec3::new(20., 0., 1.)).is_none(), "впереди не видно");
        // дорога под горизонтом
        assert!(on(Vec3::new(-30., 0., 0.)).unwrap().y < on(Vec3::new(-30., 0., 2.)).unwrap().y);
    }

    #[test]
    fn gazelle_side_cameras_clip_their_own_housing() {
        use crate::zhiguli_car::{Body, U, van};

        let housing = van::mirror();
        for (k, (mid, size)) in Body::Gazelle.mirrors().into_iter().enumerate().skip(1) {
            for rotation in [Quat::IDENTITY, Quat::from_rotation_z(0.31) * Quat::from_rotation_y(-0.18)] {
                let at = Transform::from_translation(mid).with_rotation(rotation);
                let pane = Pane { at, size, clear: 1. };
                let (camera, near, _) = pane.lens(k, Vec3::new(0.37, 0.36, 1.515));
                let depth = |p: Vec3| (p - camera.translation).dot(*camera.forward());
                for p in housing.faces().flatten() {
                    assert!(depth(at.transform_point(p / U)) < near, "зеркало {k}: видна рамка у {p}");
                }
                // В двух сантиметрах за стеклом уже должны быть видны предметы.
                assert!(depth(at.transform_point(Vec3::NEG_X * 0.02)) > near);
            }
        }
    }

    #[test]
    fn hidden_glass_costs_nothing() {
        let pane = Pane { at: Transform::from_xyz(1., 0., 0.), size: Vec2::new(0.2, 0.1), clear: 1. };
        let lens = Projection::Perspective(PerspectiveProjection { fov: 1., aspect_ratio: 1.6, ..default() });
        let look = |to: Vec3| pane.seen(&Transform::default().looking_to(to, Vec3::Z), &lens, 1.);
        assert!(look(Vec3::X) && !look(Vec3::NEG_X) && !look(Vec3::Y));
    }
}
