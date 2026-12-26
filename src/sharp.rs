//! Чёткость 3D на слабых видеокартах: не успевает за экраном — сцена рисуется мельче и растягивается на весь кадр.
//! Интерфейс рисуется после и остаётся чётким. Игра и сеть об этом не знают: меняется только картинка.
//! Здесь же сцена рисуется одним проходом вместо двух (`scene`).
use bevy::{
    core_pipeline::{Core2d, Core2dSystems, FullscreenShader, core_2d::{AlphaMask2d, Opaque2d, Transparent2d, main_opaque_pass_2d, main_transparent_pass_2d}},
    camera::Viewport,
    ecs::schedule::ScheduleCleanupPolicy,
    prelude::*,
    render::{
        Extract, ExtractSchedule, RenderApp,
        camera::ExtractedCamera,
        render_phase::{ViewBinnedRenderPhases, ViewSortedRenderPhases},
        render_resource::{binding_types::{sampler, texture_2d, uniform_buffer}, *},
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        view::{ExtractedView, ViewDepthStencilTexture, ViewTarget},
    },
    window::PrimaryWindow,
};

use crate::{
    flow::AppState,
    settings::{Settings, Opt},
};

/// Мельче — уже каша.
const FLOOR: f32 = 0.4;
/// Во сколько раз сцена мельче на каждом шаге.
const STEP: f32 = 0.75;
/// Кадр длиннее — видеокарта не успевает. Впритык к экрану 60 Гц: в среднем 51 кадр в секунду — это каждый четвёртый
/// кадр вдвое дольше соседей, и картинка дёргается.
const SLOW: f32 = 1. / 56.;

/// Какую долю ширины и высоты занимает сцена и как мы к этому пришли.
#[derive(Resource, Debug)]
pub struct Sharp {
    pub part: f32,
    time: f32,
    frames: u32,
    /// Средний кадр и доля до пробы: помогает ли она.
    before: Option<(f32, f32)>,
    /// Мельче не помогает: дело не в видеокарте.
    fixed: bool,
}

impl Default for Sharp {
    fn default() -> Self {
        // первая секунда — загрузка сцены, её не считаем
        Sharp { part: 1., time: -1., frames: 0, before: None, fixed: false }
    }
}

impl Sharp {
    /// Прошёл кадр длиной `dt`; `slow` — какой средний кадр уже плох.
    fn frame(&mut self, dt: f32, slow: f32) {
        // вкладку свернули — разовая заминка ничего не говорит
        if dt > 1. {
            return;
        }
        self.time += dt;
        if self.time < dt {
            return;
        }
        self.frames += 1;
        if self.time < 1. {
            return;
        }
        let avg = self.time / self.frames as f32;
        (self.time, self.frames) = (0., 0);
        let more = avg > slow && self.part * STEP > FLOOR;
        if let Some((was, part)) = self.before.take_if(|b| avg > slow && avg > b.0 * 0.92) {
            // экран показывает кадры через 1/60 с: 32 мс работы и 18 снаружи одинаковы, поэтому пробуем два шага подряд
            if more && self.part > part * STEP * STEP {
                self.part *= STEP;
                self.before = Some((was, part));
            } else {
                self.part = part;
                self.fixed = true;
            }
        } else if !self.fixed && more {
            self.before = Some((avg, self.part));
            self.part *= STEP;
        } else {
            self.before = None;
        }
    }
}

pub struct SharpPlugin;

impl Plugin for SharpPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "stretch.wesl");
        app.init_resource::<Sharp>().add_systems(Update, watch);
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.init_resource::<Stretch>().add_systems(ExtractSchedule, extract).add_systems(
            Core2d,
            (
                (brew, shrink).chain().before(main_opaque_pass_2d).in_set(Core2dSystems::MainPass),
                stretch.after(main_transparent_pass_2d).in_set(Core2dSystems::MainPass),
                tone.in_set(Core2dSystems::PostProcess),
            ),
        );
        // в WebGL 2 остаются проходы Bevy: там после своего окошка (`Viewport`) нужен ещё один, пустой
        if crate::look::SUPPORTED {
            render.world_mut().schedule_scope(Core2d, |world, s| {
                for gone in [s.remove_systems_in_set(main_opaque_pass_2d, world, ScheduleCleanupPolicy::RemoveSystemsOnly), s.remove_systems_in_set(main_transparent_pass_2d, world, ScheduleCleanupPolicy::RemoveSystemsOnly)] {
                    assert_eq!(gone.ok(), Some(1), "проходы Bevy не нашлись: сцена нарисуется дважды");
                }
            });
            render.add_systems(Core2d, scene.after(shrink).before(stretch).in_set(Core2dSystems::MainPass));
        }
    }
}

fn watch(
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    settings: Res<crate::settings::Settings>,
    windows: Query<Ref<Window>, With<PrimaryWindow>>,
    cams: Query<&Projection, With<Camera2d>>,
    mut sharp: ResMut<Sharp>,
    mut size: Local<(UVec2, i32, bool)>,
) {
    let Ok(w) = windows.single() else { return };
    // другое окно — другая работа: пробуем заново
    let next = (w.physical_size(), settings.val(Opt::Render), settings.on(Opt::Adaptive));
    if *size != next {
        *size = next;
        *sharp = Sharp { part: settings.factor(Opt::Render), ..default() };
    }
    if !next.2 {
        return;
    }
    let deep = cams.iter().any(|p| matches!(p, Projection::Perspective(_)));
    if !deep || !w.focused || !matches!(state.get(), AppState::MiniGame | AppState::Lobby) {
        // шаг, который не успели проверить, проверим в следующий раз; в новой игре «не помогает» — под вопросом
        (sharp.time, sharp.frames) = (-1., 0);
        sharp.fixed &= deep;
        return;
    }
    let cap = if settings.fps_cap() > 0 { 1.07 / settings.fps_cap() as f32 } else { 0. };
    sharp.frame(time.delta_secs(), SLOW.max(cap));
}

// ---------------------------------------------------------------- видеокарта

#[derive(ShaderType, Copy, Clone, Default)]
struct Filter {
    rect: Vec4,
    tone: Vec4,
}

/// Растягивание и цвет из настроек. Собирается, когда впервые понадобилось: быстрым машинам оно ни к чему.
#[derive(Resource)]
struct Stretch {
    /// Яркость, контраст, цветовое зрение; `Vec4::X` — не вмешиваемся.
    tone: Vec4,
    /// Доля кадра; единица — не вмешиваемся.
    part: f32,
    shader: Handle<Shader>,
    layout: BindGroupLayoutDescriptor,
    // «Мультик» и HDR пишут в разные форматы, при смене картинки нужен свой конвейер.
    ready: std::collections::HashMap<TextureFormat, (CachedRenderPipelineId, Sampler)>,
}

impl FromWorld for Stretch {
    fn from_world(world: &mut World) -> Self {
        let layout = BindGroupLayoutDescriptor::new(
            "stretch",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (texture_2d(TextureSampleType::Float { filterable: true }), sampler(SamplerBindingType::Filtering), uniform_buffer::<Filter>(false)),
            ),
        );
        Stretch { tone: Vec4::X, part: 1., shader: bevy::asset::load_embedded_asset!(world.resource::<AssetServer>(), "stretch.wesl"), layout, ready: default() }
    }
}

fn extract(mut to: ResMut<Stretch>, sharp: Extract<Res<Sharp>>, prefs: Extract<Res<Settings>>, cams: Extract<Query<&Projection, With<Camera2d>>>) {
    let deep = cams.iter().any(|p| matches!(p, Projection::Perspective(_)));
    to.part = if deep { sharp.part } else { 1. };
    to.tone = Vec4::new(prefs.factor(Opt::Bright), prefs.val(Opt::Contrast) as f32, prefs.val(Opt::Vision) as f32, 0.);
}

fn small(full: UVec2, part: f32) -> UVec2 {
    (full.as_vec2() * part).round().as_uvec2().max(UVec2::ONE)
}

fn brew(view: ViewQuery<&ViewTarget>, mut to: ResMut<Stretch>, cache: Res<PipelineCache>, device: Res<RenderDevice>, full: Res<FullscreenShader>) {
    let format = view.into_inner().main_texture_format();
    if (to.part < 1. || to.tone != Vec4::X) && !to.ready.contains_key(&format) {
        let pipeline = cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("stretch".into()),
            layout: vec![to.layout.clone()],
            vertex: full.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: to.shader.clone(),
                targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
                ..default()
            }),
            ..default()
        });
        let smooth = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() });
        to.ready.insert(format, (pipeline, smooth));
    }
}

/// Сцену — в угол кадра.
fn shrink(view: ViewQuery<(&mut ExtractedCamera, &ViewTarget)>, to: Res<Stretch>, cache: Res<PipelineCache>) {
    let (mut camera, target) = view.into_inner();
    let Some((pipeline, _)) = to.ready.get(&target.main_texture_format()).filter(|_| to.part < 1.) else { return };
    // ещё собирается — этот кадр в полном размере
    if let (Some(_), Some(size)) = (cache.get_render_pipeline(*pipeline), camera.physical_target_size) {
        camera.viewport = Some(Viewport { physical_size: small(size, to.part), ..default() });
    }
}

/// Вся сцена одним проходом. У Bevy их два: после сплошного сглаженный буфер (2560×1440 в HDR — 118 МБ) уходит
/// в память, ради прозрачного читается обратно и пишется снова. А после сведения он не нужен вовсе.
#[allow(clippy::type_complexity)]
fn scene(
    world: &World,
    view: ViewQuery<(&ExtractedCamera, &ExtractedView, &ViewTarget, &ViewDepthStencilTexture)>,
    (solid, cut, clear): (Res<ViewBinnedRenderPhases<Opaque2d>>, Res<ViewBinnedRenderPhases<AlphaMask2d>>, Res<ViewSortedRenderPhases<Transparent2d>>),
    mut ctx: RenderContext,
) {
    let entity = view.entity();
    let (camera, view, target, depth) = view.into_inner();
    let id = &view.retained_view_entity;
    let mut color = target.get_color_attachment();
    if color.resolve_target.is_some() {
        color.ops.store = StoreOp::Discard;
    }
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("scene"),
        color_attachments: &[Some(color)],
        // глубину потом читает `look.wesl`
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if let Some(v) = &camera.viewport {
        pass.set_camera_viewport(v);
    }
    let drawn = [solid.get(id).map(|p| p.render(&mut pass, world, entity)), cut.get(id).map(|p| p.render(&mut pass, world, entity)), clear.get(id).map(|p| p.render(&mut pass, world, entity))];
    for e in drawn.into_iter().flatten().filter_map(Result::err) {
        error!("сцена: {e:?}");
    }
}

/// Угол — на весь кадр.
fn stretch(view: ViewQuery<(&mut ExtractedCamera, &ViewTarget)>, to: Res<Stretch>, cache: Res<PipelineCache>, queue: Res<RenderQueue>, mut ctx: RenderContext) {
    let (mut camera, target) = view.into_inner();
    if to.part >= 1. {
        return;
    }
    let (Some(_), Some(size)) = (camera.viewport.take(), camera.physical_target_size) else { return };
    let part = small(size, to.part).as_vec2();
    let rect = (part / size.as_vec2()).extend((part.x - 0.5) / size.x as f32).extend((part.y - 0.5) / size.y as f32);
    redraw(target, Filter { rect, tone: Vec4::X }, &to, &cache, &queue, &mut ctx);
}

/// Цвет из настроек — последним: «реализм» сам подбирает экспозицию и яркость, данную раньше, отыграл бы назад.
fn tone(view: ViewQuery<&ViewTarget>, to: Res<Stretch>, cache: Res<PipelineCache>, queue: Res<RenderQueue>, mut ctx: RenderContext) {
    if to.tone != Vec4::X {
        redraw(view.into_inner(), Filter { rect: Vec4::ONE, tone: to.tone }, &to, &cache, &queue, &mut ctx);
    }
}

fn redraw(target: &ViewTarget, filter: Filter, to: &Stretch, cache: &PipelineCache, queue: &RenderQueue, ctx: &mut RenderContext) {
    let Some((pipeline, smooth)) = to.ready.get(&target.main_texture_format()) else { return };
    let Some(pipeline) = cache.get_render_pipeline(*pipeline) else { return };
    let mut uniform = UniformBuffer::from(filter);
    uniform.write_buffer(ctx.render_device(), queue);
    let Some(uniform) = uniform.binding() else { return };
    let post = target.post_process_write();
    let bind = ctx.render_device().create_bind_group("stretch", &cache.get_bind_group_layout(&to.layout), &BindGroupEntries::sequential((post.source, smooth, uniform)));
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("stretch"),
        color_attachments: &[Some(RenderPassColorAttachment { view: post.destination, depth_slice: None, resolve_target: None, ops: Operations::default() })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind, &[]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Сколько длится кадр: видеокарта тратит `gpu` на полный размер, процессор — `cpu`, экран 60 Гц.
    fn play(gpu: f32, cpu: f32, secs: f32) -> (Sharp, f32) {
        let (mut s, mut t, mut dt) = (Sharp::default(), 0., 0.);
        while t < secs {
            // кадр ждёт ближайшего обновления экрана
            dt = ((gpu * s.part * s.part).max(cpu) * 60. - 1e-3).ceil().max(1.) / 60.;
            s.frame(dt, SLOW);
            t += dt;
        }
        (s, dt)
    }

    #[test]
    fn slow_gpu_gets_smaller_picture_until_it_keeps_up() {
        assert_eq!(play(0.012, 0.004, 20.).0.part, 1.);
        let (s, dt) = play(0.045, 0.004, 20.);
        assert!(s.part < 1. && s.part > FLOOR && dt < SLOW, "{s:?} {dt}");
        // первый шаг (32 → 18 мс) за обновлением экрана не виден, второй — виден
        let (s, dt) = play(0.032, 0.004, 20.);
        assert!(!s.fixed && dt < SLOW, "{s:?} {dt}");
        let (s, _) = play(0.3, 0.004, 60.);
        assert!(s.part >= FLOOR && s.part < 0.5 && !s.fixed, "{s:?}");
    }

    /// 51 кадр в секунду: в среднем сносно, а каждый шестой — двойной. Шаг вниз — и ровно.
    #[test]
    fn uneven_frames_get_smaller_picture() {
        let mut s = Sharp::default();
        for k in 0..900 {
            s.frame(if s.part == 1. && k % 6 == 0 { 2. } else { 1. } / 60., SLOW);
        }
        assert!(s.part == STEP && !s.fixed, "{s:?}");
    }

    #[test]
    fn slow_cpu_keeps_full_picture() {
        // мельче не помогло — вернули как было и больше не дёргаем
        let (s, _) = play(0.01, 0.034, 20.);
        assert!((s.part - 1.).abs() < 1e-6 && s.fixed, "{s:?}");
    }
}
