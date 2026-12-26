//! Картинка игр в объёме на выбор: «по-настоящему» (так и стоит), как с нагрудной камеры — или рисованный мультик.
//! Крутится в отладочном окне прямо посреди игры: видеокарта собирает шейдеры на ходу, в сборку ничего не запекается.
//! CHUSHPANY_LOOK=toon|bodycam — сразу с ней (снимки, автоигра).
//!
//! Свет и материалы — ветка `REAL` в `space.wesl`, камера (отражения, линза, экспозиция, зерно) — `look.wesl`.
//! WebGL 2 не даёт читать глубину с MSAA. На сайте этот проход доступен в сборке WebGPU.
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
}

pub const SUPPORTED: bool = cfg!(any(not(target_arch = "wasm32"), feature = "webgpu"));

impl Default for Look {
    fn default() -> Self {
        let kind = match std::env::var("CHUSHPANY_LOOK").as_deref() {
            Ok("toon") => Kind::Toon,
            Ok("bodycam") => Kind::Bodycam,
            // в WebGL этой картинки нет (см. выше)
            _ if !SUPPORTED => Kind::Toon,
            _ => Kind::Real,
        };
        Look { kind, torch: true, lens: 0.35, stops: 0., grain: 1., dim: 0. }
    }
}

impl Look {
    fn on(&self) -> bool {
        self.kind != Kind::Toon
    }
    /// Во сколько раз шире снята сцена: линза сжимает края, а середина остаётся в своём размере — прицел не врёт.
    fn wide(&self) -> f32 {
        if self.kind == Kind::Bodycam { 1. + self.lens } else { 1. }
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
        if !SUPPORTED {
            return;
        }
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
    let real = look.on() && SUPPORTED && settings.on(Opt::Msaa);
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
}

const HDR: TextureFormat = TextureFormat::Rgba16Float;
const FAR: TextureFormat = TextureFormat::R32Float;

#[derive(Resource)]
struct Film {
    on: bool,
    /// Первый кадр картинки: прошлого у смаза ещё нет.
    fresh: bool,
    look: Look,
    part: f32,
    time: f32,
    knobs: Knobs,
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
                (float(), sampler(SamplerBindingType::Filtering), texture_depth_2d_multisampled(), uniform_buffer::<Knobs>(false), float(), float(), float(), texture_2d(TextureSampleType::Float { filterable: false })),
            ),
        );
        Film { on: false, fresh: false, look: default(), part: 1., time: 0., knobs: default(), shader: bevy::asset::load_embedded_asset!(world.resource::<AssetServer>(), "look.wesl"), layout, passes: None }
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
    film.fresh = on && !film.on;
    (film.on, film.look, film.part, film.time) = (on, **look, sharp.part, time.elapsed_secs_wrapped());
}

/// Матрицы этого кадра. Не при извлечении: свежую камеру Bevy кладёт после него и правку затирает.
fn aim(mut film: ResMut<Film>, mut views: Query<&mut ExtractedView, With<ExtractedCamera>>) {
    if !film.on {
        return;
    }
    let (look, part) = (film.look, film.part);
    for mut view in &mut views {
        let k = look.wide().recip();
        view.clip_from_view = Mat4::from_scale(Vec3::new(k, k, 1.)) * view.clip_from_view;
        let clip_from_world = view.clip_from_view * view.world_from_view.to_matrix().inverse();
        let was = if film.fresh { clip_from_world } else { film.knobs.clip_from_world };
        let bodycam = look.kind == Kind::Bodycam;
        film.knobs = Knobs {
            clip_from_world,
            world_from_clip: clip_from_world.inverse(),
            was,
            eye: view.world_from_view.translation().extend(film.time),
            part: Vec4::new(part, part, view.clip_from_view.w_axis.z, bodycam as u8 as f32),
            knob: Vec4::new(look.wide() - 1., look.stops - look.dim, if bodycam { look.grain } else { 0. }, 0.),
        };
    }
}

/// Глубину сцены Bevy отдаёт только на запись, а отражениям её читать.
fn readable_depth(mut commands: Commands, film: Res<Film>, device: Res<RenderDevice>, mut cache: ResMut<TextureCache>, views: Query<(Entity, &ViewDepthStencilTexture)>) {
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

fn shoot(view: ViewQuery<(&ViewTarget, &ViewDepthStencilTexture, &Msaa)>, mut film: ResMut<Film>, cache: Res<PipelineCache>, device: Res<RenderDevice>, queue: Res<RenderQueue>, full: Res<FullscreenShader>, mut textures: ResMut<TextureCache>, mut ctx: RenderContext) {
    let (target, depth, msaa) = view.into_inner();
    // первый кадр после входа и выхода: камера ещё не та
    if !film.on || msaa.samples() == 1 || target.main_texture_format() != HDR {
        return;
    }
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
    let mut knobs = UniformBuffer::from(film.knobs);
    knobs.write_buffer(&device, &queue);
    let Some(knobs) = knobs.binding() else { return };
    let deep = depth.texture().create_view(&default());
    let layout = cache.get_bind_group_layout(&film.layout);
    let mut draw = |pipeline: &RenderPipeline, from: &TextureView, [glow, yard, halo, far]: [&TextureView; 4], to: &TextureView| {
        let bind = device.create_bind_group("look", &layout, &BindGroupEntries::sequential((from, smooth, &deep, knobs.clone(), glow, yard, halo, far)));
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("look"),
            color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations::default() })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    };
    let post = target.post_process_write();
    draw(far_small, post.source, [post.source; 4], &far.default_view);
    draw(yard, post.source, [post.source, post.source, post.source, &far.default_view], &half.default_view);
    draw(glow, post.source, [post.source; 4], &small.default_view);
    draw(spread, post.source, [&small.default_view, post.source, post.source, post.source], &halo.default_view);
    draw(last, post.source, [&small.default_view, &half.default_view, &halo.default_view, &far.default_view], post.destination);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_follow_the_lens() {
        let (look, screen) = (Look { kind: Kind::Bodycam, ..default() }, Vec2::new(1280., 720.));
        let wide = Vec2::new(screen.x / screen.y, 1.);
        for v in [Vec2::new(640., 360.), Vec2::new(900., 200.), Vec2::new(1270., 710.), Vec2::new(1500., 360.)] {
            let at = look.bent(v, screen);
            // тот же счёт, что в `film_fragment`
            let d = (at / screen * 2. - 1.) * wide;
            let back = (d * (1. + look.lens * d.length_squared() / wide.length_squared()) / wide + 1.) * 0.5 * screen;
            assert!(back.distance(v) < 0.1, "{v} {at} {back}");
            assert!(Look { kind: Kind::Toon, ..look }.bent(v, screen).distance(v) < 0.01);
        }
    }
}
