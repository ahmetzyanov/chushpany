//! Картинка игр в объёме на выбор: «по-настоящему» (так и стоит), как с нагрудной камеры — или рисованный мультик.
//! Крутится в отладочном окне прямо посреди игры: видеокарта собирает шейдеры на ходу, в сборку ничего не запекается.
//! CHUSHPANY_LOOK=toon|bodycam — сразу с ней (снимки, автоигра).
//!
//! Свет и материалы — ветка `REAL` в `space.wesl`, камера (отражения, линза, экспозиция, зерно) — `look.wesl`.
use bevy::{
    camera::{CameraProjection, Hdr, primitives::Frustum, visibility::VisibilitySystems},
    core_pipeline::{Core2d, Core2dSystems, FullscreenShader, core_2d::{CORE_2D_DEPTH_FORMAT, prepare_core_2d_depth_textures}},
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        camera::ExtractedCamera,
        render_resource::{binding_types::{sampler, texture_2d, texture_depth_2d_multisampled, uniform_buffer}, *},
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::{CachedTexture, TextureCache},
        view::{ExtractedView, Msaa, ViewDepthStencilTexture, ViewTarget},
    },
    shader::ShaderDefVal,
};

use crate::{
    mirrors::Lens,
    settings::{Opt, Settings},
    sharp::Sharp,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Toon,
    Real,
    Bodycam,
}
pub const KINDS: [(Kind, &str); 3] = [(Kind::Toon, "мультик"), (Kind::Real, "реализм"), (Kind::Bodycam, "бодикам")];

#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub kind: Kind,
    /// Фонарик у камеры.
    pub torch: bool,
    /// Рыбий глаз: насколько края сжаты.
    pub lens: f32,
    /// Выдержка: ступени к той, что камера выбрала сама.
    pub stops: f32,
    /// Зерно.
    pub grain: f32,
    /// Где свет приглушён: на сколько ступеней темнее обычного (ставит само место).
    pub dim: f32,
    /// Оглушён, смотрим его глазами: насколько двоится, 0..1.
    // ponytail: у «мультика» прохода плёнки нет — там не двоится
    pub twin: f32,
    /// Мгла у глаз: густота на единицу и откуда она начинается. Углы и лужи за ней не темнеют и не блестят.
    pub murk: Vec2,
    /// Открытая дорога («Не глуши»): лужи на любой высоте, кроме крыши фургона. Где он, и `w` = 1; ноль — обычный двор.
    pub road: Vec4,
    /// Что ближе — едет вместе с камерой и на повороте не смазывается: лапы со стволом, в машине — и зеркала за окном.
    pub mine: f32,
}

impl Default for Look {
    fn default() -> Self {
        let kind = match std::env::var("CHUSHPANY_LOOK").as_deref() {
            Ok("toon") => Kind::Toon,
            Ok("bodycam") => Kind::Bodycam,
            _ => Kind::Real,
        };
        Look { kind, torch: true, lens: 0.35, stops: 0., grain: 1., dim: 0., twin: 0., murk: Vec2::ZERO, road: Vec4::ZERO, mine: 9. }
    }
}

impl Look {
    fn on(&self) -> bool {
        self.kind != Kind::Toon
    }
    pub(crate) fn real(&self, settings: &Settings) -> bool {
        self.on() && settings.on(Opt::Msaa)
    }
    /// Во сколько раз шире снята сцена: линза сжимает края, а середина остаётся в своём размере — прицел не врёт.
    pub fn wide(&self) -> f32 {
        if self.kind == Kind::Bodycam { 1. + self.lens } else { 1. }
    }
    /// Из позиции мыши в координаты камеры до искажения линзой.
    pub fn unbent(&self, v: Vec2, screen: Vec2) -> Vec2 {
        let d = v - screen * 0.5;
        v + d * (4. * (self.wide() - 1.) * d.length_squared() / screen.length_squared())
    }
    /// Куда линза сдвинула точку экрана `v`: интерфейс рисуется поверх неё и сам об этом не знает. Обратное к `film_fragment`.
    pub fn bent(&self, v: Vec2, screen: Vec2) -> Vec2 {
        let wide = Vec2::new(screen.x / screen.y, 1.);
        let d = (v / screen * 2. - 1.) * wide;
        let (far, k) = (d.length(), (self.wide() - 1.) / wide.length_squared());
        // r + k·r³ = far
        let r = (0..6).fold(far, |r, _| r - (r + k * r * r * r - far) / (1. + 3. * k * r * r));
        (d * (r / far.max(1e-6)) / wide + 1.) * 0.5 * screen
    }
}

fn deep(p: &Projection) -> bool {
    matches!(p, Projection::Perspective(_))
}

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Look>().add_systems(Update, switch);
        bevy::asset::embedded_asset!(app, "look.wesl");
        app.add_systems(PostUpdate, open_wide.after(VisibilitySystems::UpdateFrusta).before(VisibilitySystems::CheckVisibility));
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .init_resource::<Film>()
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, aim.after(RenderSystems::ExtractCommands).before(RenderSystems::CreateViews))
            .add_systems(Render, readable_depth.after(prepare_core_2d_depth_textures).in_set(RenderSystems::PrepareResources))
            .add_systems(Core2d, shoot.in_set(Core2dSystems::EarlyPostProcess));
    }
}

/// Другая картинка — другие ветки шейдеров двора; камере нужен запас яркости выше единицы.
#[allow(clippy::too_many_arguments)]
fn switch(
    settings: Res<Settings>,
    mut commands: Commands,
    look: Res<Look>,
    server: Res<AssetServer>,
    mut shaders: ResMut<Assets<Shader>>,
    cams: Query<(Entity, &Projection, Has<Hdr>), With<Camera2d>>,
    mut yard: Local<Option<Handle<Shader>>>,
) {
    let yard = yard.get_or_insert_with(|| bevy::asset::load_embedded_asset!(&*server, "space.wesl"));
    let detail = settings.val(Opt::Detail);
    let real = look.real(&settings);
    let want: Vec<ShaderDefVal> =
        [("REAL", real), ("TORCH", real && look.torch), ("MEDIUM_DETAIL", detail == 1), ("LOW_DETAIL", detail == 0)].into_iter().filter(|d| d.1).map(|d| d.0.into()).collect();
    if shaders.get(&*yard).is_some_and(|s| s.shader_defs != want) && let Some(mut s) = shaders.get_mut(&*yard) {
        s.shader_defs = want;
    }
    for (e, p, hdr) in &cams {
        match (real && deep(p), hdr) {
            (true, false) => _ = commands.entity(e).insert(Hdr),
            (false, true) => _ = commands.entity(e).remove::<Hdr>(),
            _ => {}
        }
    }
}

/// Сцена снята шире, чем думает игра: по краям не должно пропадать.
fn open_wide(look: Res<Look>, mut cams: Query<(&Projection, &GlobalTransform, &mut Frustum), With<Camera2d>>) {
    for (p, at, mut f) in &mut cams {
        if let Projection::Perspective(p) = p && look.wide() > 1. {
            let fov = ((p.fov * 0.5).tan() * look.wide()).atan() * 2.;
            *f = PerspectiveProjection { fov, ..p.clone() }.compute_frustum(at);
        }
    }
}

// ---------------------------------------------------------------- видеокарта

#[derive(ShaderType, Clone, Copy, Default)]
struct Knobs {
    clip_from_world: Mat4,
    world_from_clip: Mat4,
    was: Mat4,
    eye: Vec4,
    part: Vec4,
    knob: Vec4,
    murk: Vec4,
    road: Vec4,
}

const HDR: TextureFormat = TextureFormat::Rgba16Float;
const FAR: TextureFormat = TextureFormat::R32Float;

/// Точки спирали засветки одинаковы у каждого пикселя и в каждом кадре.
/// Масштаб по сторонам экрана остаётся в шейдере и меняется при resize.
fn spiral() -> [Vec4; 256] {
    std::array::from_fn(|i| {
        let k = (i as f32 + 0.5) / 256.;
        let (sin, cos) = (i as f32 * 2.399963).sin_cos();
        Vec4::new(cos, sin, k, 1.25 - k)
    })
}

struct Paper {
    views: [TextureViewId; 6],
    groups: [BindGroup; 4],
}

#[derive(Resource)]
struct Film {
    on: bool,
    /// Первый кадр картинки: прошлого у смаза ещё нет.
    fresh: bool,
    look: Look,
    part: f32,
    time: f32,
    knobs: UniformBuffer<Knobs>,
    spiral: UniformBuffer<[Vec4; 256]>,
    paper: [Option<Paper>; 2],
    shader: Handle<Shader>,
    layout: BindGroupLayoutDescriptor,
    /// Мелкая глубина, двор, маленькая копия, засветка, плёнка. Собираются, когда впервые понадобились.
    passes: Option<([CachedRenderPipelineId; 5], Sampler)>,
}

impl FromWorld for Film {
    fn from_world(world: &mut World) -> Self {
        let float = || texture_2d(TextureSampleType::Float { filterable: true });
        let layout = BindGroupLayoutDescriptor::new(
            "look",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::VERTEX_FRAGMENT,
                (float(), sampler(SamplerBindingType::Filtering), texture_depth_2d_multisampled(), uniform_buffer::<Knobs>(false), float(), float(), float(), texture_2d(TextureSampleType::Float { filterable: false }), uniform_buffer::<[Vec4; 256]>(false)),
            ),
        );
        Film { on: false, fresh: false, look: default(), part: 1., time: 0., knobs: default(), spiral: UniformBuffer::from(spiral()), paper: default(),
            shader: bevy::asset::load_embedded_asset!(world.resource::<AssetServer>(), "look.wesl"), layout, passes: None }
    }
}

fn extract(
    settings: Extract<Res<Settings>>,
    mut film: ResMut<Film>,
    look: Extract<Res<Look>>,
    sharp: Extract<Res<Sharp>>,
    time: Extract<Res<Time<Real>>>,
    cams: Extract<Query<&Projection, With<Camera2d>>>,
) {
    let on = settings.on(Opt::Msaa) && look.on() && cams.iter().any(deep);
    if !on {
        film.paper = default();
    }
    film.fresh = on && !film.on;
    (film.on, film.look, film.part, film.time) = (on, **look, sharp.part, time.elapsed_secs_wrapped());
}

/// Матрицы этого кадра. Не при извлечении: свежую камеру Bevy кладёт после него и правку затирает.
fn aim(mut film: ResMut<Film>, mut views: Query<&mut ExtractedView, (With<ExtractedCamera>, Without<Lens>)>) {
    if !film.on {
        return;
    }
    let (look, part) = (film.look, film.part);
    for mut view in &mut views {
        let k = look.wide().recip();
        view.clip_from_view = Mat4::from_scale(Vec3::new(k, k, 1.)) * view.clip_from_view;
        let clip_from_world = view.clip_from_view * view.world_from_view.to_matrix().inverse();
        let was = if film.fresh { clip_from_world } else { film.knobs.get().clip_from_world };
        let bodycam = look.kind == Kind::Bodycam;
        let eye = view.world_from_view.translation().extend(film.time);
        film.knobs.set(Knobs {
            clip_from_world,
            world_from_clip: clip_from_world.inverse(),
            was,
            eye,
            part: Vec4::new(part, part, view.clip_from_view.w_axis.z, bodycam as u8 as f32),
            knob: Vec4::new(look.wide() - 1., look.stops - look.dim, if bodycam { look.grain } else { 0. }, look.twin),
            murk: look.murk.extend(look.mine).extend(0.),
            road: look.road,
        });
    }
}

/// Глубину сцены Bevy отдаёт только на запись, а отражениям её читать.
fn readable_depth(mut commands: Commands, film: Res<Film>, device: Res<RenderDevice>, mut cache: ResMut<TextureCache>, views: Query<(Entity, &ViewDepthStencilTexture), Without<Lens>>) {
    for (e, old) in views.iter().filter(|_| film.on) {
        let t = old.texture();
        let texture = cache.get(&device, TextureDescriptor {
            label: Some("look_depth"),
            size: t.size(),
            mip_level_count: 1,
            sample_count: t.sample_count(),
            dimension: TextureDimension::D2,
            format: CORE_2D_DEPTH_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        commands.entity(e).insert(ViewDepthStencilTexture::new(texture, Some(0.), None));
    }
}

fn shoot(view: ViewQuery<(&ViewTarget, &ViewDepthStencilTexture, &Msaa, Has<Lens>)>, mut film: ResMut<Film>, cache: Res<PipelineCache>, device: Res<RenderDevice>, queue: Res<RenderQueue>, full: Res<FullscreenShader>, mut textures: ResMut<TextureCache>, mut ctx: RenderContext) {
    let (target, depth, msaa, mirror) = view.into_inner();
    // зеркало попадёт в кадр вместе со стеклом; первый кадр после входа и выхода: камера ещё не та
    if mirror || !film.on || msaa.samples() == 1 || target.main_texture_format() != HDR {
        return;
    }
    let film = &mut *film;
    let Some((passes, smooth)) = &film.passes else {
        let pass = |vertex: VertexState, entry: &'static str, format: TextureFormat| {
            cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some(entry.into()),
                layout: vec![film.layout.clone()],
                vertex,
                fragment: Some(FragmentState {
                    shader: film.shader.clone(),
                    entry_point: Some(entry.into()),
                    targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
                    ..default()
                }),
                ..default()
            })
        };
        let meter = VertexState { shader: film.shader.clone(), entry_point: Some("film_vertex".into()), ..default() };
        let flat = |entry| pass(full.to_vertex_state(), entry, HDR);
        let passes = [pass(full.to_vertex_state(), "far_small", FAR), flat("yard"), flat("glow"), flat("spread"), pass(meter, "film_fragment", HDR)];
        let smooth = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() });
        film.spiral.write_buffer(&device, &queue);
        film.passes = Some((passes, smooth));
        return;
    };
    let [Some(far_small), Some(yard), Some(glow), Some(spread), Some(last)] = passes.map(|p| cache.get_render_pipeline(p)) else { return };

    let size = target.main_texture().size();
    let mut paper = |label: &'static str, less: u32, format: TextureFormat| -> CachedTexture { textures.get(&device, TextureDescriptor {
        label: Some(label),
        size: Extent3d { width: (size.width / less).max(1), height: (size.height / less).max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    }) };
    let (far, half, small, halo) = (paper("look_far", 2, FAR), paper("look_yard", 2, HDR), paper("look_glow", 8, HDR), paper("look_halo", 8, HDR));
    film.knobs.write_buffer(&device, &queue);
    let deep = &depth.attachment.texture.default_view;
    let post = target.post_process_write();
    let src = post.source;
    let [far, half, small, halo] = [&far, &half, &small, &halo].map(|t| &t.default_view);
    // TextureCache может заменить любую из целей, даже без изменения размеров окна.
    let views = [src, deep, far, half, small, halo].map(TextureView::id);
    // Камера чередует две исходные текстуры. Храним оба набора,
    // при замене целей вытесняем тот, которым пользовались раньше.
    if film.paper[0].as_ref().is_none_or(|p| p.views != views) {
        film.paper.swap(0, 1);
    }
    if film.paper[0].as_ref().is_none_or(|p| p.views != views) {
        let layout = cache.get_bind_group_layout(&film.layout);
        let knobs = film.knobs.binding().unwrap();
        let spiral = film.spiral.binding().unwrap();
        let bind = |glow: &TextureView, yard: &TextureView, halo: &TextureView, far: &TextureView| {
            device.create_bind_group("look", &layout, &BindGroupEntries::sequential((
                src, smooth, deep, knobs.clone(), glow, yard, halo, far, spiral.clone(),
            )))
        };
        film.paper[0] = Some(Paper { views, groups: [
            bind(src, src, src, src),
            bind(src, src, src, far),
            bind(small, src, src, src),
            bind(small, half, halo, far),
        ] });
    }
    let mut draw = |pipeline: &RenderPipeline, bind: &BindGroup, to: &TextureView| {
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("look"),
            color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations::default() })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
    };
    let [source, lit, blur, image] = &film.paper[0].as_ref().unwrap().groups;
    draw(far_small, source, far);
    draw(glow, source, small);
    draw(yard, lit, half);
    draw(spread, blur, halo);
    draw(last, image, post.destination);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glow_keeps_all_taps_and_their_weights() {
        let taps = spiral();
        assert_eq!(taps.iter().map(|v| v.w).sum::<f32>(), 192.);
        for (i, v) in taps.iter().enumerate() {
            assert!((v.truncate().truncate().length() - 1.).abs() < 1e-6);
            assert_eq!(v.z, (i as f32 + 0.5) / 256.);
            assert_eq!(v.w, 1.25 - v.z);
        }
    }

    #[test]
    fn marks_follow_the_lens() {
        let (look, screen) = (Look { kind: Kind::Bodycam, ..default() }, Vec2::new(1280., 720.));
        let wide = Vec2::new(screen.x / screen.y, 1.);
        for v in [Vec2::new(640., 360.), Vec2::new(900., 200.), Vec2::new(1270., 710.), Vec2::new(1500., 360.)] {
            let at = look.bent(v, screen);
            assert!(look.unbent(at, screen).distance(v) < 0.1);
            // тот же счёт, что в `film_fragment`
            let d = (at / screen * 2. - 1.) * wide;
            let back = (d * (1. + look.lens * d.length_squared() / wide.length_squared()) / wide + 1.) * 0.5 * screen;
            assert!(back.distance(v) < 0.1, "{v} {at} {back}");
            assert!(Look { kind: Kind::Toon, ..look }.bent(v, screen).distance(v) < 0.01);
        }
    }
}
