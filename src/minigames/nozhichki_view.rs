//! Картинка «Ножичков»: земля шейдером, камера за своим чушпаном, мини-карта, полоса долей.
use super::*;
use crate::{
    art::{Art, ArtLoader, Sheet},
    flow::AppState,
    minigames::{on_screen, zelenka::CELLS as PROPS},
    palette,
};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset, embedded_path},
    reflect::TypePath,
    render::{RenderApp, render_resource::*},
    shader::ShaderRef,
    sprite::Anchor,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};

const SCREEN: Vec2 = Vec2::new(W, H);
/// Мини-карта: ширина в единицах экрана.
const MINI: f32 = 66.;
/// Чужой ближе этого к своей черте — беда: черта мигает.
const ALARM: f32 = 70.;
/// А с этого расстояния его морда видна у края экрана.
const WARN: f32 = 130.;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(super) struct Land {
    #[uniform(0)]
    look: Look,
    #[texture(1)]
    cells: Handle<Image>,
    #[texture(2)]
    #[sampler(3)]
    soil: Handle<Image>,
}

#[derive(ShaderType, Clone)]
struct Look {
    colors: [Vec4; 11],
    field: Vec4,
    clock: Vec4,
}

impl Material2d for Land {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(bevy::asset::AssetPath::from_path_buf(embedded_path!("nozhichki.wesl")).with_source("embedded"))
    }
    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Component, Clone)]
pub(super) struct Blade(usize);
/// Куда попадёт нож, если метнуть сейчас.
#[derive(Component, Clone)]
pub(super) struct Aim;
#[derive(Component, Clone)]
struct Mini;
#[derive(Component, Clone)]
struct Dot(usize);
/// Враг у своей черты за краем экрана: стрелка и морда.
#[derive(Component, Clone)]
struct Pointer(usize, bool);
#[derive(Component, Clone)]
struct Share(usize);

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Blade>();
    r.comp::<Aim>();
    r.comp::<Mini>();
    r.comp::<Dot>();
    r.comp::<Pointer>();
    r.comp::<Share>();
}

pub(super) fn plugin(app: &mut App) {
    // Тест первого шага собирает сцену без RenderApp.
    #[cfg(test)]
    app.init_resource::<Assets<Land>>();
    // в мире-тени (net::shadow) рисовать нечем
    if app.get_sub_app(RenderApp).is_some() {
        embedded_asset!(app, "nozhichki.wesl");
        app.add_plugins(Material2dPlugin::<Land>::default());
        // позже «Лужи»: две короткие остановки незаметнее одной длинной
        app.add_systems(Update, warm.run_if(in_state(AppState::Menu).and_then(bevy::time::common_conditions::once_after_delay(std::time::Duration::from_millis(1000)))));
    }
    app.add_systems(OnEnter(G), setup).add_systems(OnExit(G), cleanup).add_systems(EachFrame, (paint, camera, shares).run_if(on_screen(G)));
}

/// Шейдер земли собираем в меню, а не на первой карточке правил (см. `luzha::view::warm`).
fn warm(mut commands: Commands, art: Res<Art>, mut meshes: ResMut<Assets<Mesh>>, mut lands: ResMut<Assets<Land>>) {
    let land = lands.add(Land { look: Look { colors: [Vec4::ZERO; 11], field: Vec4::ONE, clock: Vec4::ZERO }, cells: art.soft_shadow.clone(), soil: art.soft_shadow.clone() });
    commands.spawn((Mesh2d(meshes.add(Rectangle::from_size(Vec2::ZERO))), MeshMaterial2d(land), bevy::camera::visibility::NoFrustumCulling, DespawnOnExit(AppState::Menu)));
}

fn face(art: &Art, character: usize, size: f32) -> Sprite {
    Sprite {
        image: art.portraits[character / 6].clone(),
        texture_atlas: Some(TextureAtlas { layout: art.portrait_grid.clone(), index: character % 6 }),
        custom_size: Some(Vec2::splat(size)),
        ..default()
    }
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    roster: Res<Roster>,
    art: Res<Art>,
    mut ld: ResMut<ArtLoader>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut lands: ResMut<Assets<Land>>,
    mut rng: ResMut<GameRng>,
) {
    let arena = Arena::new(roster.len(), &mut rng);
    let scope = DespawnOnExit(G);
    let me = roster.me().unwrap_or(0);
    let asphalt = ld.load("zelenka-asphalt.webp", false);
    let tile = Vec2::new(392., 294.);
    for (x, y) in (-2..=2).flat_map(|x| (-1..=1).map(move |y| (x, y))) {
        commands.spawn((
            Sprite { image: asphalt.clone(), custom_size: Some(tile), flip_x: x % 2 != 0, flip_y: y != 0, ..default() },
            Transform::from_translation((tile * Vec2::new(x as f32, y as f32)).extend(0.)),
            scope.clone(),
        ));
    }
    // хлам с «Зелёнки» вокруг бордюра
    let atlas = ld.load("zelenka-props.webp", true);
    let count = (arena.r.x / 24.) as usize;
    for k in 0..count {
        let dir = turn((k as f64 + 0.3 * (k % 3) as f64) / count as f64);
        let (x, y, w, h) = PROPS[k * 7 % PROPS.len()];
        let min = Vec2::new(x as f32, y as f32);
        let size = Vec2::new(w as f32, h as f32) * 0.21;
        let pos = dir * (arena.r + 18. + size * 0.5);
        commands.spawn((
            Sprite { image: art.soft_shadow.clone(), color: Color::BLACK.with_alpha(0.7), custom_size: Some(size * 1.3), ..default() },
            Transform::from_translation((pos - Vec2::Y * 5.).extend(0.5)),
            scope.clone(),
        ));
        commands.spawn((
            Sprite { image: atlas.clone(), rect: Some(Rect::from_corners(min, min + Vec2::new(w as f32, h as f32))), custom_size: Some(size), ..default() },
            Transform::from_translation(pos.extend(0.6)),
            scope.clone(),
        ));
    }
    let mut colors = [Vec4::ZERO; 11];
    for (c, p) in colors[1..].iter_mut().zip(&roster.players) {
        *c = p.color.to_linear().to_vec4();
    }
    let size = Extent3d { width: GW as u32, height: GH as u32, depth_or_array_layers: 1 };
    let cells = Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Rgba8Unorm, RenderAssetUsages::default());
    let land = lands.add(Land {
        look: Look { colors, field: Vec4::new(arena.r.x, arena.r.y, me as f32 + 1., 0.), clock: Vec4::ZERO },
        cells: images.add(cells),
        soil: ld.map(G.info().key),
    });
    let quad = meshes.add(Rectangle::from_size(WORLD));
    commands.spawn((Mesh2d(quad.clone()), MeshMaterial2d(land.clone()), Transform::from_xyz(0., 0., 1.), scope.clone()));
    // та же земля маленькой: мини-карта в углу
    let k = MINI * 0.5 / arena.r.x;
    commands.spawn((Mini, Transform::default(), Visibility::Hidden, scope.clone())).with_children(|c| {
        c.spawn((Mesh2d(quad), MeshMaterial2d(land), Transform::from_scale(Vec3::new(k, k, 1.))));
        for (i, p) in roster.players.iter().enumerate() {
            c.spawn((Dot(i), face(&art, p.character, if i == me { 7.5 } else { 4.5 }), Transform::from_xyz(0., 0., if i == me { 0.2 } else { 0.1 })));
        }
    });
    for (i, p) in arena.players.iter().enumerate() {
        let e = spawn_critter(&mut commands, &art, &roster, i, p.pos);
        commands.entity(e).insert(scope.clone());
        let blade = Sprite { image: ld.load("nozhichki-knife.webp", true), custom_size: Some(Vec2::new(3.6, 17.5)), ..default() };
        commands.spawn((Blade(i), blade, Anchor(Vec2::new(0., -0.45)), Transform::from_xyz(0., 0., 9.), Visibility::Hidden, scope.clone()));
        if i != me {
            commands.spawn((Pointer(i, false), face(&art, roster.players[i].character, 17.), Transform::from_xyz(0., 0., 56.), Visibility::Hidden, scope.clone()));
            let arrow = Sprite { color: palette::RED, ..art.prop(Sheet::Signals, 8, 12.) };
            commands.spawn((Pointer(i, true), arrow, Transform::from_xyz(0., 0., 55.), Visibility::Hidden, scope.clone()));
        }
    }
    let ring = Sprite { image: art.ring_hd.clone(), color: palette::RED, custom_size: Some(Vec2::new(18., 9.)), ..default() };
    commands.spawn((Aim, ring, Transform::from_xyz(0., 0., 3.), Visibility::Hidden, scope.clone()));
    // чья земли сколько: одна полоса, поделённая мордами
    commands
        .spawn((Node { position_type: PositionType::Absolute, top: Val::Px(86.), width: Val::Percent(100.), justify_content: JustifyContent::Center, ..default() }, scope))
        .with_children(|c| {
            c.spawn((Node { width: Val::Px(560.), height: Val::Px(14.), border: UiRect::all(Val::Px(2.)), ..default() }, BorderColor::all(palette::INK), BackgroundColor(palette::INK)))
                .with_children(|c| {
                    for (i, p) in roster.players.iter().enumerate() {
                        let part = Node { width: Val::Percent(0.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
                        c.spawn((Share(i), part, BackgroundColor(p.color))).with_child((
                            art.face(p.character),
                            Node { width: Val::Px(30.), height: Val::Px(30.), flex_shrink: 0., ..default() },
                        ));
                    }
                });
        });
    commands.insert_resource(arena);
}

fn cleanup(mut commands: Commands, mut cameras: Query<&mut Transform, With<Camera2d>>) {
    for mut t in &mut cameras {
        *t = Transform::from_xyz(0., 0., t.translation.z);
    }
    commands.remove_resource::<Arena>();
}

fn show(v: &mut Mut<Visibility>, on: bool) {
    v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
}

/// Дуга броска: высота на доле пути.
fn arc(t: f32, h: f32) -> Vec2 {
    Vec2::Y * h * 4. * t * (1. - t)
}

#[allow(clippy::type_complexity)]
pub(super) fn display(
    clock: Res<RoundClock>,
    arena: Res<Arena>,
    roster: Res<Roster>,
    mut critters: Query<(&mut Critter, &mut Transform)>,
    mut blades: Query<(&Blade, &mut Transform, &mut Visibility), (Without<Critter>, Without<Aim>)>,
    mut aim: Query<(&mut Transform, &mut Visibility), (With<Aim>, Without<Critter>)>,
) {
    let now = clock.elapsed;
    let over = arena.end.over();
    let best = arena.players.iter().filter(|p| p.out.is_none()).map(|p| p.area).max();
    for (mut c, mut t) in &mut critters {
        let p = &arena.players[c.player];
        if p.face.x.abs() > 0.1 {
            c.facing_left = p.face.x < 0.;
        }
        let mut pos = p.pos;
        c.anim = if let Some(out) = p.out {
            // без земли летит за бордюр и сидит там до конца
            let part = ((now - out) / FLIGHT).min(1.);
            let seat = p.pos.normalize_or(Vec2::Y);
            let seat = seat / (seat / arena.r).length() + seat * 9.;
            pos = p.pos.lerp(seat, part) + arc(part, 40.);
            Anim::Fail
        } else if over {
            if Some(p.area) == best { Anim::Win } else { Anim::Idle }
        } else if p.run {
            Anim::Run
        } else {
            Anim::Idle
        };
        t.translation = pos.extend(t.translation.z);
    }
    for (&Blade(i), mut t, mut v) in &mut blades {
        let knife = arena.players[i].knife.as_ref();
        show(&mut v, knife.is_some());
        if let Some(k) = knife {
            let part = ((now - k.at) / KNIFE_FLY).clamp(0., 1.);
            t.translation = (k.from.lerp(k.to, part) + arc(part, 26.)).extend(if k.stuck { 9. } else { 30. });
            t.rotation = Quat::from_rotation_z(if k.stuck { 0.15 } else { (1. - part) * 12. });
        }
    }
    let target = roster.me().filter(|_| !over).and_then(|me| arena.aim(me, now));
    for (mut t, mut v) in &mut aim {
        show(&mut v, target.is_some());
        if let Some((p, _)) = target {
            t.translation = p.extend(3.);
        }
    }
}

#[allow(clippy::too_many_arguments)]
/// Клетки — в картинку для шейдера: хозяин, черта, вспышка, «рядом что-то меняется».
fn paint(
    time: Res<Time>,
    clock: Res<RoundClock>,
    state: Res<State<AppState>>,
    arena: Res<Arena>,
    roster: Res<Roster>,
    q: Query<&MeshMaterial2d<Land>>,
    mut lands: ResMut<Assets<Land>>,
    mut images: ResMut<Assets<Image>>,
    mut memo: Local<(Handle<Image>, Vec<[u8; 3]>, Vec<f32>)>,
) {
    let Some(mut land) = q.iter().next().and_then(|h| lands.get_mut(&h.0)) else { return };
    let truce = clock.elapsed < TRUCE;
    land.look.field.w = (!truce && arena.threat(roster.me().unwrap_or(0)) < ALARM) as u8 as f32;
    land.look.clock = Vec4::new(clock.elapsed, truce as u8 as f32, 0., 0.);
    let (shown, cells, flash) = &mut *memo;
    let mut changed = *shown != land.cells;
    if changed {
        *shown = land.cells.clone();
        *cells = vec![[0; 3]; GW * GH];
        *flash = vec![0.; GW * GH];
    }
    let intro = *state.get() == AppState::Intro;
    let fade = time.delta_secs() / 0.5;
    for (c, (px, f)) in cells.iter_mut().zip(flash.iter_mut()).enumerate() {
        // отрезанный кусок вспыхивает
        let fresh = !intro && px[0] != 0 && px[0] != arena.land[c];
        *f = if fresh { 1. } else { (*f - fade).max(0.) };
        let new = [arena.land[c], arena.tail[c], (*f * 255.) as u8];
        changed |= *px != new;
        *px = new;
    }
    if !changed {
        return;
    }
    let Some(mut image) = images.get_mut(&land.cells) else { return };
    let Some(data) = image.data.as_mut() else { return };
    for (out, px) in data.chunks_exact_mut(4).zip(cells.iter()) {
        out.copy_from_slice(&[px[0], px[1], px[2], 0]);
    }
    // сглаживать шейдеру нужно только вокруг перепадов (его окно — 6×6 клеток)
    for y in 3..GH - 4 {
        for x in 3..GW - 4 {
            let c = y * GW + x;
            if cells[c] != cells[c + 1] || cells[c] != cells[c + GW] {
                for row in y - 3..=y + 4 {
                    for near in &mut data.as_chunks_mut::<4>().0[row * GW + x - 3..=row * GW + x + 4] {
                        near[3] = 255;
                    }
                }
            }
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn camera(
    time: Res<Time>,
    state: Res<State<AppState>>,
    arena: Res<Arena>,
    roster: Res<Roster>,
    mut critters: Query<(&Critter, &mut Transform)>,
    mut cameras: Query<&mut Transform, (With<Camera2d>, Without<Critter>)>,
    mut mini: Query<(&mut Transform, &mut Visibility), (With<Mini>, Without<Camera2d>, Without<Critter>)>,
    mut dots: Query<(&Dot, &mut Transform, &mut Visibility), (Without<Mini>, Without<Camera2d>, Without<Critter>)>,
    mut pointers: Query<(&Pointer, &mut Transform, &mut Visibility), (Without<Dot>, Without<Mini>, Without<Camera2d>, Without<Critter>)>,
    mut wide: Local<f32>,
) {
    let me = roster.me().unwrap_or(0);
    let Some((_, tf)) = critters.iter().find(|(c, _)| c.player == me) else { return };
    // весь круг — на заставке, когда вылетел и в конце; иначе камера за своим
    let all = arena.end.over() || arena.players[me].out.is_some();
    *wide = if *state.get() == AppState::Intro { 1. } else { wide.lerp(all as u8 as f32, 1. - (-4. * time.delta_secs()).exp()) };
    let full = ((arena.r + Vec2::new(24., 34.)) * 2. / SCREEN).max_element();
    let scale = full.powf(*wide);
    let part = (scale - 1.) / (full - 1.);
    let limit = arena.r + Vec2::new(40., 50.) - SCREEN * 0.5;
    let center = (tf.translation.truncate() + Vec2::Y * 8.).clamp(-limit, limit) * (1. - part);
    for mut t in &mut cameras {
        *t = Transform::from_translation(center.extend(t.translation.z)).with_scale(Vec3::new(scale, scale, 1.));
    }
    // издалека чушпаны чуть крупнее, чтобы их было видно
    for (_, mut t) in &mut critters {
        t.scale = Vec3::new(scale.sqrt(), scale.sqrt(), 1.);
    }
    let close = *wide < 0.05;
    let k = MINI * 0.5 / arena.r.x;
    for (mut t, mut v) in &mut mini {
        show(&mut v, close);
        t.translation = (center + Vec2::new(HALF_W - 6. - MINI * 0.5, 6. + arena.r.y * k - HALF_H)).extend(70.);
    }
    for (&Dot(i), mut t, mut v) in &mut dots {
        let p = &arena.players[i];
        show(&mut v, p.out.is_none());
        t.translation = (p.pos * k).extend(t.translation.z);
    }
    let tail = &arena.players[me].tail;
    for (&Pointer(i, arrow), mut t, mut v) in &mut pointers {
        let p = &arena.players[i];
        let d = p.pos - center;
        let hidden = d.abs().cmpgt(SCREEN * 0.5).any();
        let on = close && hidden && p.out.is_none() && tail.iter().any(|&c| at(c).distance(p.pos) < WARN);
        show(&mut v, on);
        if on {
            let edge = SCREEN * 0.5 - Vec2::new(8., if d.y > 0. { 34. } else { 18. });
            let tip = d * (edge / d.abs().max(Vec2::splat(0.01))).min_element();
            t.translation = (center + if arrow { tip } else { tip - d.normalize() * 12. }).extend(t.translation.z);
            if arrow {
                t.rotation = Quat::from_rotation_z(d.to_angle());
            }
        }
    }
}

fn shares(arena: Res<Arena>, mut parts: Query<(&Share, &mut Node, &Children)>, mut faces: Query<&mut Node, Without<Share>>) {
    let total: usize = arena.players.iter().map(|p| p.area).sum();
    for (&Share(i), mut node, kids) in &mut parts {
        let part = arena.players[i].area as f32 / total as f32 * 100.;
        if node.width == Val::Percent(part) {
            continue;
        }
        node.width = Val::Percent(part);
        // морде нужно место на полосе
        for kid in kids {
            if let Ok(mut n) = faces.get_mut(*kid) {
                n.display = if part > 5.5 { Display::Flex } else { Display::None };
            }
        }
    }
}
