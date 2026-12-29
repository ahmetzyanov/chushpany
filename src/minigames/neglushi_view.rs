//! Картинка «Не глуши»: глаза, взгляд и ход руки, прицел, слоты, полоска здоровья, подсказки, звуки. Заставка — `neglushi_film_view.rs`. Земля — `neglushi_land_view.rs`,
//! фургон, свет и частицы — `neglushi_scene_view.rs`, чушпаны и лапы — `neglushi_crew_view.rs`.
use std::f32::consts::FRAC_PI_2;

use bevy::{
    input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel},
    window::{CursorOptions, PrimaryWindow},
};

use super::crew::{EYE as TALL, LAZY, REGRIP};
use super::road::{Ground as Soil, HALF, Sample, Solid, Spot, What};
use super::*;
use crate::{
    art::{Art, ArtLoader, CHARACTERS, gun_rect},
    audio::{Hush, SfxAt},
    clay::{self, Clay, Hands},
    flow::AppState,
    minigames::{
        balkon::view::{Cast, Leaves, Skin, Stage, Troupe, act, dress, eyes, smooth, stamp},
        on_screen,
        paintball::{pack, view::Stride},
    },
    motor::Gearbox,
    net::LocalInput,
    settings::Ctl,
    space::{self, Depth3d, Eyes, Lay, Light, Shape, Sheet3d, mark},
    ui::{self, Icon, Modal, Press, cue_big, ico},
    van_sound::{VanSfx, VanSound},
    voice::{Ear, Voice},
};

#[path = "neglushi_cabin_view.rs"]
mod cabin_view;
#[path = "neglushi_brand_view.rs"]
mod brand_view;
#[path = "neglushi_casino_view.rs"]
mod casino_view;
#[path = "neglushi_hall_view.rs"]
mod hall_view;
#[path = "neglushi_roulette_view.rs"]
mod roulette_view;
#[path = "neglushi_crew_view.rs"]
mod folk;
#[path = "neglushi_film_view.rs"]
pub(super) mod film;
#[path = "neglushi_land_view.rs"]
mod land;
#[path = "neglushi_manual_view.rs"]
mod manual;
#[path = "neglushi_scene_view.rs"]
mod scene;

use scene::{Mote, Scene, Thunder};

/// Глаза, взгляд и рука этого экрана: на игру не влияет.
#[derive(Resource, Clone, Default)]
struct Sight {
    /// Куда глядит: рыскание — от `base`, наклон. Пока едет, `base` — курс фургона, и взгляд поворачивается вместе с ним.
    look: Vec2,
    base: f32,
    /// Что уходит в игру. Пока рука работает, голова почти стоит, а это бежит за мышью целиком: по нему игра узнаёт ход руки.
    raw: Vec2,
    works: bool,
    held: bool,
    /// Недавний ход мыши: на него сдвинута лапа.
    hand: Vec2,
    drag: Vec2,
    /// Чьими глазами смотрим, из глаз ли, внутри ли машины.
    who: usize,
    eyes: bool,
    within: bool,
    /// Чужой взгляд приходит тактами.
    soft: Vec2,
    /// Где глаз в осях машины, на чём стоит и сколько ещё переезжает с прежнего места, м.
    at: Vec3,
    stand: Option<Stand>,
    slide: Vec3,
    stride: Stride,
    /// Тряска, рывок обзора и его скорость, завал.
    shake: f32,
    punch: Vec2,
    roll: f32,
    fov: f32,
    /// Насколько камера снаружи: до старта и после конца.
    out: f32,
    cam: Transform,
    paws: [Vec3; 2],
    reach: f32,
    /// Последнее событие, которое уже показали.
    seen: u32,
    /// Полоска: сколько показывает и насколько подпрыгнула. Кромка экрана краснеет.
    bar: Vec2,
    bump: f32,
    hurt: f32,
    /// Оглушило: миг всё звучит как сквозь вату.
    deaf: f32,
    motor: Gearbox,
    /// Идёт заставка; из глаз ли этот кадр. Чёрные полосы и темнота между кадрами.
    film: Option<bool>,
    /// Мотор завёлся впервые: сколько секунд уже висит название. Сколько водитель стоит с заведённым мотором.
    name: Option<f32>,
    waits: f32,
    bars: f32,
    black: f32,
    /// Кольцо у прицела раскрылось; сколько раз уже нажал ЛКМ и E по делу: освоился — клавиши больше не показываем.
    ring: f32,
    used: [u8; 2],
    /// Что лежало в слотах в прошлом кадре и как подпрыгнул каждый.
    slots: [(Option<u16>, f32); 3],
    purse: (u32, f32),
    stock: (u8, f32),
    /// Колесо мыши: какой слот заказан, сколько ещё ждём ответа и недокрученный шаг.
    wheel: (usize, f32, f32),
    /// Курсор на сукне и очередь щелчков колеса, отдельно от слотов.
    bet_aim: Vec2,
    bet_click: Vec2,
    bet_roll: f32,
    /// В локальной паузе такты не идут, отмену отправим при возобновлении.
    cancel_throw: bool,
    pics: Pics,
    /// Сколько секунд горит каждая лампа приборки и когда пискнет снова; сколько ещё довернуть голову: сел спиной вперёд.
    lamps: [f32; manual::LAMPS],
    beep: f32,
    about: f32,
    /// Пособие в лапах: где страницы. Сколько ещё наклонить голову, чтобы увидеть его целиком.
    pages: manual::Pages,
    nod: f32,
}

/// Картинки вещей для слотов.
#[derive(Clone, Default)]
struct Pics {
    guns: Handle<Image>,
    brand: Handle<Image>,
    stock: Vec<(Ware, Handle<Image>)>,
    can: Handle<Image>,
    water: Handle<Image>,
    jack: Handle<Image>,
    wheel: Handle<Image>,
    medkit: Handle<Image>,
    /// По порядку `manual::SIGNS`.
    signs: Vec<Handle<Image>>,
    /// Картинки барабанов автомата, по порядку `slots::SEVEN`…
    faces: Vec<Handle<Image>>,
}

/// После скольких дел клавиша у прицела пропадает: остаётся одно кольцо.
const LEARNED: u8 = 6;

/// Экран.
#[derive(Component, Clone, PartialEq)]
enum Hud {
    Strip,
    Fill,
    Lag,
    /// Прицел: точка, а над тем, с чем можно работать, — кольцо и кнопка: 0 — ЛКМ, 1 — E.
    Dot,
    Ring,
    Cue(u8),
    /// E — там, куда она приведёт. Ключ зажигания, пока не заведено.
    Hop,
    Key,
    /// Заглох насовсем: стрелка у кормы — отсюда толкать.
    Push,
    /// Навёлся на металл — взяться. Уже упёрся — шагать вперёд, отпустить.
    Bumper(bool),
    /// Что принести к лопнувшему колесу или пустому баку.
    Need,
    /// Мотор работает, а водитель стоит: педаль.
    Gas,
    /// Название: появляется, когда мотор завёлся впервые.
    Name,
    Slot(u8),
    Pic(u8),
    Level(u8),
    Count(u8),
    Blade,
    /// Кошелёк и сколько в нём; монета у прицела — столько стоит дёрнуть рычаг.
    Purse,
    Coins,
    /// Запас патронов — общий, виден и без ствола: иначе подобранное пропадает неизвестно куда.
    Stock,
    Mags,
    Price,
    /// Заставка: полосы сверху и снизу и темнота.
    Edge,
    Black,
    Hint,
    /// Как водить: с зажатой кнопкой; `true` — взялся на E, кнопку держать незачем.
    Mouse(bool),
    Work,
    Done,
    Face(usize),
    Heal(usize),
    /// Кто говорит: дуги звука над головой.
    Talk(usize),
    Hurt,
    Ammo,
    /// Пусто, а магазин есть: чем перезарядить.
    Empty,
    Left,
    Mag(u8),
}

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Sight>();
    r.comp::<Hud>();
    film::sim_types(r);
    scene::sim_types(r);
    hall_view::sim_types(r);
    casino_view::sim_types(r);
    roulette_view::sim_types(r);
}

pub(super) fn plugin(app: &mut App) {
    cabin_view::plugin(app);
    app.add_message::<Thunder>()
        .add_systems(OnEnter(G), setup)
        .add_systems(OnExit(G), (space::leave, cleanup, film::end))
        .add_systems(PreUpdate, take_aim.after(crate::emote::wheel::choose).run_if(crate::emote::wheel::aiming).run_if(on_screen(G)))
        .add_systems(
            EachFrame,
            (
                (film::roll, scene::roadside, scene::watch, camera, film::lens, folk::stand, folk::paws, dress::<Run>, act::<Run>, folk::ride).chain(),
                (scene::shine, scene::place, hall_view::watch, scene::things, news, scene::trail, scene::specks, screen, casino_view::show, roulette_view::show, manual::dash, hum, chat, film::cut).chain(),
            )
                .chain()
                .run_if(on_screen(G)),
        );
}

#[allow(clippy::too_many_arguments)]
fn cleanup(mut commands: Commands, mut clear: ResMut<ClearColor>, mut cursors: Query<&mut CursorOptions>, mut look: ResMut<crate::look::Look>, mut sound: ResMut<VanSound>, voice: Option<ResMut<Voice>>, hush: Option<ResMut<Hush>>) {
    if let Some(mut h) = hush {
        h.0 = false;
    }
    if let Some(mut v) = voice {
        (v.on, v.ears) = default();
    }
    for mut c in &mut cursors {
        crate::cursor::release(&mut c);
    }
    (look.dim, look.murk, look.road) = (0., Vec2::ZERO, Vec4::ZERO);
    clear.0 = crate::palette::BACKDROP;
    *sound = default();
    commands.remove_resource::<Scene>();
    commands.remove_resource::<Run>();
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn setup(
    mut commands: Commands,
    (roster, art, run): (Res<Roster>, Res<Art>, Res<Run>),
    mut ld: ResMut<ArtLoader>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    (mut sheets, mut depths): (ResMut<Assets<Sheet3d>>, ResMut<Assets<Depth3d>>),
    mut cams: Query<(Entity, &mut Projection), With<Camera2d>>,
    mut arrow: Query<&mut Visibility, With<YouArrow>>,
    (mut hud, leaves, cast): (ResMut<crate::flow::HudLine>, Option<Res<Leaves>>, Option<Res<Cast>>),
    people: Query<Entity, With<Body>>,
) {
    hud.0.clear();
    space::enter(&mut commands, &mut cams);
    for mut v in &mut arrow {
        *v = Visibility::Hidden;
    }
    let (me, n) = (eyes(&roster), roster.len());
    let van = &run.van;
    let pics = Pics::draw(&mut images, &art);
    let pics_ = pics.clone();
    commands.insert_resource(Sight { look: Vec2::new(0., -0.05), base: van.yaw, raw: Vec2::new(van.yaw, -0.05), who: me, out: 1., bar: Vec2::splat(van.health), seen: run.count, pics, ..default() });
    commands.insert_resource(film::Film::new(&run));
    commands.insert_resource(Troupe::new(n + folk::GUARDS));
    if cast.is_none() {
        commands.insert_resource(Cast::default());
    }
    let leaves = leaves.map_or_else(|| Leaves::load(&mut ld), |l| l.clone());
    commands.insert_resource(leaves.clone());
    let scene = scene::build(&mut commands, &run, &art, &leaves, &pics_, &mut ld, &mut images, &mut meshes, (&mut sheets, &mut depths));
    commands.insert_resource(scene);
    folk::enlist(&mut commands, &art, &roster, &people);
    panel(&mut commands, &art, &roster, &pics_, &mut images);
}

/// Кирпичики значков: насколько точка внутри прямоугольника со скруглением и внутри палки. Ноль — край, `y` вниз.
fn block(p: Vec2, c: Vec2, h: Vec2, r: f32) -> f32 {
    let d = (p - c).abs() - h + r;
    r - d.max(Vec2::ZERO).length() - d.max_element().min(0.)
}
fn stick(p: Vec2, a: Vec2, b: Vec2, r: f32) -> f32 {
    let (q, d) = (p - a, b - a);
    r - (q - d * (q.dot(d) / d.length_squared()).clamp(0., 1.)).length()
}

impl Pics {
    fn draw(images: &mut Assets<Image>, art: &Art) -> Pics {
        let v = Vec2::new;
        let mut pics = Pics {
            guns: art.guns.clone(),
            brand: brand_view::badge(images),
            stock: brand_view::STOCK.into_iter().chain([Ware::Case(1, 1), Ware::Door(0, 0.)]).map(|w| (w, brand_view::icon(images, w))).collect(),
            can: stamp(images, 64, 64, 255, |p| {
                let shell = block(p, v(-0.05, 0.22), v(0.6, 0.66), 0.14).max(block(p, v(-0.2, -0.58), v(0.34, 0.2), 0.1)).max(stick(p, v(0.38, -0.4), v(0.72, -0.82), 0.11));
                let hole = block(p, v(-0.2, -0.56), v(0.2, 0.08), 0.05);
                let cross = stick(p, v(-0.4, -0.12), v(0.3, 0.58), 0.045).max(stick(p, v(0.3, -0.12), v(-0.4, 0.58), 0.045));
                shell.min(-hole).min(-cross) * 26.
            }),
            water: stamp(images, 64, 64, 255, |p| {
                let shell = block(p, v(0., 0.32), v(0.36, 0.6), 0.16).max(block(p, v(0., -0.42), v(0.15, 0.3), 0.08)).max(block(p, v(0., -0.82), v(0.2, 0.09), 0.04));
                shell.min(-block(p, v(0., 0.34), v(0.37, 0.05), 0.02)).min(-block(p, v(0., -0.7), v(0.3, 0.025), 0.01)) * 26.
            }),
            jack: stamp(images, 64, 64, 255, |p| {
                let arms = [(v(-0.6, 0.18), v(0., -0.45)), (v(0.6, 0.18), v(0., -0.45)), (v(-0.6, 0.18), v(0., 0.72)), (v(0.6, 0.18), v(0., 0.72)), (v(-0.72, 0.18), v(0.86, 0.18))];
                let frame = arms.into_iter().map(|(a, b)| stick(p, a, b, 0.075)).fold(-9f32, f32::max);
                frame.max(block(p, v(0., 0.84), v(0.55, 0.09), 0.04)).max(block(p, v(0., -0.6), v(0.28, 0.1), 0.04)) * 26.
            }),
            wheel: stamp(images, 64, 64, 255, |p| {
                let tyre = 0.2 - (p.length() - 0.7).abs();
                let nuts = (0..5).map(|k| 0.07 - (p - Vec2::from_angle(k as f32 * TAU / 5.) * 0.24).length()).fold(-9f32, f32::max);
                tyre.max((0.4 - p.length()).min(-nuts)) * 26.
            }),
            medkit: stamp(images, 64, 64, 255, |p| {
                let grip = block(p, v(0., -0.56), v(0.36, 0.26), 0.12).min(-block(p, v(0., -0.5), v(0.21, 0.2), 0.06));
                let cross = block(p, v(0., 0.2), v(0.36, 0.12), 0.02).max(block(p, v(0., 0.2), v(0.12, 0.36), 0.02));
                block(p, v(0., 0.2), v(0.86, 0.6), 0.16).max(grip).min(-cross) * 26.
            }),
            signs: manual::Sign::draw(images),
            faces: vec![],
        };
        let seven = stamp(images, 64, 64, 255, |p| stick(p, v(-0.5, -0.62), v(0.52, -0.62), 0.2).max(stick(p, v(0.52, -0.62), v(-0.1, 0.78), 0.2)) * 26.);
        let coin = stamp(images, 64, 64, 255, |p| {
            let r = p.length();
            // ободок, поле и звезда
            let star = 0.42 * (0.72 + 0.28 * (5. * p.x.atan2(-p.y)).cos()) - r;
            (0.92 - r).min(-(0.05 - (r - 0.7).abs()).max(star)) * 26.
        });
        let ammo = stamp(images, 64, 64, 255, |p| [-0.52f32, 0., 0.52].map(|x| block(p, v(x, 0.25), v(0.19, 0.55), 0.04).max(block(p, v(x, -0.45), v(0.16, 0.42), 0.16)).min(-block(p, v(x, -0.27), v(0.3, 0.035), 0.01))).into_iter().fold(-9f32, f32::max) * 26.);
        let gun = stamp(images, 64, 64, 255, |p| block(p, v(-0.05, -0.32), v(0.85, 0.2), 0.05).max(stick(p, v(0.5, -0.1), v(0.68, 0.62), 0.17)).max(stick(p, v(-0.05, 0.), v(-0.2, 0.55), 0.13)) * 26.);
        pics.faces = vec![seven, coin, pics.can.clone(), ammo, pics.wheel.clone(), gun];
        pics
    }
    /// Картинка вещи, вырез из листа стволов и насколько она шире своей высоты.
    fn of(&self, w: Ware) -> (Handle<Image>, Option<Rect>, f32) {
        match w {
            Ware::Gun(gun, _) => { let r = gun_rect(gun); (self.guns.clone(), Some(r), r.width() / r.height()) }
            Ware::Water(_) => (self.water.clone(), None, 1.),
            Ware::Jack => (self.jack.clone(), None, 1.),
            Ware::Wheel(_) => (self.wheel.clone(), None, 1.),
            Ware::Medkit => (self.medkit.clone(), None, 1.),
            Ware::Book => (self.signs[manual::Sign::Book as usize].clone(), None, 1.),
            Ware::Can(_) => (self.can.clone(), None, 1.),
            Ware::Coins(_) => (self.faces[slots::COIN as usize].clone(), None, 1.),
            Ware::Ammo => (self.faces[slots::AMMO as usize].clone(), None, 1.),
            _ => {
                let icon = self.stock.iter().find(|(kind, _)| std::mem::discriminant(kind) == std::mem::discriminant(&w));
                (icon.map_or(&self.brand, |(_, h)| h).clone(), None, 1.)
            }
        }
    }
}

fn panel(commands: &mut Commands, art: &Art, roster: &Roster, pics: &Pics, images: &mut Assets<Image>) {
    let scope = DespawnOnExit(G);
    let full = || Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    let free = |w: f32, h: f32| Node { position_type: PositionType::Absolute, width: Val::Px(w), height: Val::Px(h), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    // кромка краснеет, когда досталось самому
    let edge = stamp(images, 64, 64, 255, |p| ((p.length() - 0.72) * 1.6).clamp(0., 1.).powf(1.6));
    commands.spawn((Hud::Hurt, ImageNode { image_mode: NodeImageMode::Stretch, ..ImageNode::new(edge) }.with_color(Color::NONE), full(), ZIndex(-3), scope.clone()));

    // ---- здоровье фургона: сам фургон и полоска, одна на всех
    let van = stamp(images, 128, 64, 255, |p| {
        let q = p * Vec2::new(2., 1.);
        let block = |c: Vec2, h: Vec2, r: f32| { let d = (q - c).abs() - h + r; r - d.max(Vec2::ZERO).length() - d.max_element().min(0.) };
        let body = block(Vec2::new(-0.35, -0.1), Vec2::new(1.45, 0.62), 0.16).max(block(Vec2::new(1.25, 0.18), Vec2::new(0.6, 0.34), 0.14));
        let hole = block(Vec2::new(0.72, -0.28), Vec2::new(0.3, 0.2), 0.06);
        let wheel = [-1.05f32, 1.05].map(|x| 0.3 - (q - Vec2::new(x, 0.55)).length()).into_iter().fold(-9f32, f32::max);
        let gap = [-1.05f32, 1.05].map(|x| 0.39 - (q - Vec2::new(x, 0.55)).length()).into_iter().fold(-9f32, f32::max);
        body.min(-hole).min(-gap).max(wheel) * 22.
    });
    let row = Node { position_type: PositionType::Absolute, width: Val::Percent(100.), top: Val::Px(22.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: Val::Px(12.), ..default() };
    commands.spawn((row, ZIndex(-1), scope.clone())).with_children(|c| {
        c.spawn((Hud::Strip, Node { align_items: AlignItems::Center, column_gap: Val::Px(12.), ..default() }, UiTransform::default())).with_children(|c| {
            c.spawn((ImageNode::new(van).with_color(ui::PAPER), Node { width: Val::Px(60.), height: Val::Px(30.), ..default() }));
            let frame = Node { width: Val::Px(320.), height: Val::Px(17.), border: UiRect::all(Val::Px(2.5)), border_radius: BorderRadius::all(Val::Px(6.)), overflow: Overflow::clip(), ..default() };
            c.spawn((frame, BackgroundColor(ui::T_INK.with_alpha(0.62)), BorderColor::all(ui::PAPER))).with_children(|c| {
                let part = || Node { position_type: PositionType::Absolute, height: Val::Percent(100.), left: Val::Px(0.), top: Val::Px(0.), ..default() };
                c.spawn((Hud::Lag, part(), BackgroundColor(ui::CHALK)));
                c.spawn((Hud::Fill, part(), BackgroundColor(ui::T_MINT)));
            });
        });
    });

    // ---- прицел: белая точка; навёл на дело — раскрывается кольцо, а под ним кнопка
    let dot = stamp(images, 32, 32, 255, |p| (0.8 - p.length()) * 9.);
    commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Hud::Dot, ImageNode::new(dot), Node { width: Val::Px(6.), height: Val::Px(6.), ..default() }));
    let ring = stamp(images, 64, 64, 255, |p| (0.09 - (p.length() - 0.86).abs()) * 24.);
    commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Hud::Ring, ImageNode::new(ring), Node { width: Val::Px(28.), height: Val::Px(28.), ..default() }, UiTransform::default(), Visibility::Hidden));
    for (k, ctl) in [(0, Ctl::Paw), (1, Ctl::Take)] {
        commands.spawn((full(), ZIndex(-1), scope.clone())).with_children(|c| {
            c.spawn((Hud::Cue(k), Node { margin: UiRect::top(Val::Px(82.)), ..default() }, Visibility::Hidden)).with_child(cue_big(Press::Do(ctl), 0.85));
        });
    }
    commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Hud::Price, ImageNode::new(pics.faces[slots::COIN as usize].clone()), Node { width: Val::Px(30.), height: Val::Px(30.), margin: UiRect::bottom(Val::Px(84.)), ..default() }, UiTransform::default(), Visibility::Hidden));
    // ---- E стоит там, куда она приведёт
    let post = Node { position_type: PositionType::Absolute, width: Val::Px(120.), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(2.), ..default() };
    commands.spawn((Hud::Hop, post, UiTransform::default(), Visibility::Hidden, ZIndex(-1), scope.clone())).with_children(|c| {
        c.spawn(cue_big(Press::Do(Ctl::Take), 0.95));
        c.spawn((ico(Icon::Arrow, 20., ui::T_GOLD), UiTransform::from_rotation(Rot2::degrees(180.))));
    });
    let key = stamp(images, 64, 64, 255, |p| {
        let v = Vec2::new;
        let bow = 0.13 - ((p - v(-0.5, 0.)).length() - 0.3).abs();
        bow.max(stick(p, v(-0.18, 0.), v(0.85, 0.), 0.1)).max(stick(p, v(0.52, 0.), v(0.52, 0.3), 0.09)).max(stick(p, v(0.8, 0.), v(0.8, 0.36), 0.09)) * 22.
    });
    commands.spawn((Hud::Key, free(46., 46.), ImageNode::new(key).with_color(ui::T_GOLD), UiTransform::default(), Visibility::Hidden, ZIndex(-1), scope.clone()));

    // со древком: у треугольника не видно, куда он смотрит
    let shove = stamp(images, 64, 64, 255, |p| {
        let v = Vec2::new;
        [(v(0., 0.8), v(0., -0.6)), (v(0., -0.72), v(-0.52, -0.14)), (v(0., -0.72), v(0.52, -0.14))].into_iter().map(|(a, b)| stick(p, a, b, 0.15)).fold(-9f32, f32::max) * 22.
    });
    commands.spawn((Hud::Push, free(58., 58.), ImageNode::new(shove).with_color(ui::T_GOLD), UiTransform::default(), Visibility::Hidden, ZIndex(-1), scope.clone()));
    let palms = stamp(images, 96, 54, 255, |p| {
        let p = Vec2::new((p.x.abs() - 0.54) * 1.85, p.y);
        let mut ink = block(p, Vec2::new(0., 0.33), Vec2::new(0.53, 0.49), 0.31);
        for (i, z) in [-0.64, -0.82, -0.75, -0.5].into_iter().enumerate() {
            let x = -0.42 + 0.28 * i as f32;
            ink = ink.max(stick(p, Vec2::new(x, z), Vec2::new(x, 0.28), 0.113));
        }
        ink.max(stick(p, Vec2::new(-0.42, 0.43), Vec2::new(-0.79, -0.04), 0.14)) * 24.
    });
    for held in [false, true] {
        let row = Node { position_type: PositionType::Absolute, column_gap: Val::Px(6.), width: Val::Px(160.), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
        commands.spawn((Hud::Bumper(held), row, Visibility::Hidden, ZIndex(-1), scope.clone())).with_children(|c| {
            if held {
                c.spawn(cue_big(Press::Gas, 0.92));
                c.spawn(ico(Icon::Arrow, 19., ui::T_GOLD));
                c.spawn(ico(Icon::Undo, 19., ui::PAPER));
            } else {
                c.spawn((ImageNode::new(palms.clone()).with_color(ui::T_GOLD), Node { width: Val::Px(58.), height: Val::Px(33.), ..default() }));
            }
            c.spawn(cue_big(Press::Do(Ctl::Take), 0.92));
        });
    }

    let need = Node { border: UiRect::all(Val::Px(3.)), border_radius: BorderRadius::MAX, ..free(64., 64.) };
    commands
        .spawn((Hud::Need, need, BackgroundColor(ui::T_INK.with_alpha(0.62)), BorderColor::all(ui::T_GOLD), UiTransform::default(), ImageNode::default().with_color(ui::T_GOLD), Visibility::Hidden, ZIndex(-1), scope.clone()));
    commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Hud::Gas, Node { margin: UiRect::top(Val::Px(190.)), ..default() }, UiTransform::default(), Visibility::Hidden, children![cue_big(Press::Gas, 1.3)]));
    commands.spawn((Node { align_items: AlignItems::FlexStart, padding: UiRect::top(Val::Percent(13.)), ..full() }, ZIndex(-1), scope.clone())).with_child((Hud::Name, ui::hud_title("Не глуши", 128., ui::PAPER), UiTransform::default(), Visibility::Hidden));

    // ---- три слота и нож на поясе
    let row = Node { position_type: PositionType::Absolute, width: Val::Percent(100.), bottom: Val::Px(20.), justify_content: JustifyContent::Center, align_items: AlignItems::FlexEnd, column_gap: Val::Px(10.), ..default() };
    commands.spawn((row, ZIndex(-1), scope.clone())).with_children(|c| {
        let cell = |w: f32, h: f32| (
            Node { width: Val::Px(w), height: Val::Px(h), border: UiRect::all(Val::Px(2.)), border_radius: BorderRadius::all(Val::Px(9.)), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
            BackgroundColor(ui::T_INK.with_alpha(0.5)), BorderColor::all(ui::PAPER.with_alpha(0.55)), UiTransform::default(), Visibility::Hidden,
        );
        let tag = || Node { position_type: PositionType::Absolute, left: Val::Px(-9.), top: Val::Px(-15.), ..default() };
        c.spawn((Hud::Purse, cell(84., 44.))).with_children(|c| {
            c.spawn((ImageNode::new(pics.faces[slots::COIN as usize].clone()).with_color(ui::T_GOLD), Node { width: Val::Px(28.), height: Val::Px(28.), margin: UiRect::right(Val::Px(7.)), ..default() }));
            c.spawn((Hud::Coins, ui::hud_title("", 24., ui::PAPER)));
        });
        c.spawn((Hud::Stock, cell(74., 44.))).with_children(|c| {
            c.spawn((ImageNode::new(pics.faces[slots::AMMO as usize].clone()).with_color(ui::T_GOLD), Node { width: Val::Px(26.), height: Val::Px(26.), margin: UiRect::right(Val::Px(7.)), ..default() }));
            c.spawn((Hud::Mags, ui::hud_title("", 24., ui::PAPER)));
        });
        for (k, ctl) in [(0, Ctl::Main), (1, Ctl::Side), (2, Ctl::Third)] {
            c.spawn((Hud::Slot(k), cell(86., 58.))).with_children(|c| {
                c.spawn((Hud::Pic(k), ImageNode::default(), Node::default(), Visibility::Hidden));
                c.spawn((Hud::Level(k), Node { position_type: PositionType::Absolute, left: Val::Px(6.), bottom: Val::Px(4.), height: Val::Px(4.), ..default() }, BackgroundColor(ui::T_GOLD), Visibility::Hidden));
                c.spawn((Node { position_type: PositionType::Absolute, right: Val::Px(6.), bottom: Val::Px(1.), ..default() }, Visibility::Inherited)).with_child((Hud::Count(k), ui::hud_title("", 17., ui::PAPER)));
                c.spawn(tag()).with_child(cue_big(Press::Do(ctl), 0.62));
            });
        }
        c.spawn((Hud::Blade, cell(58., 44.))).with_children(|c| {
            let r = gun_rect(Weapon::Knife);
            c.spawn((ImageNode { rect: Some(r), ..ImageNode::new(art.guns.clone()) }, Node { width: Val::Px(48.), height: Val::Px(48. * r.height() / r.width()), ..default() }));
            c.spawn(tag()).with_child(cue_big(Press::Do(Ctl::Blade), 0.62));
        });
    });

    // ---- заставка: полосы и темнота
    for top in [true, false] {
        let bar = Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::ZERO, top: if top { Val::ZERO } else { Val::Auto }, bottom: if top { Val::Auto } else { Val::ZERO }, ..default() };
        commands.spawn((Hud::Edge, bar, BackgroundColor(Color::BLACK), ZIndex(2), scope.clone()));
    }
    commands.spawn((Hud::Black, full(), BackgroundColor(Color::NONE), ZIndex(1), scope.clone()));

    // ---- как водить мышью: сама мышь с зажатой кнопкой и ездит
    let anchor = Node { top: Val::Percent(60.), height: Val::Auto, flex_direction: FlexDirection::Column, row_gap: Val::Px(26.), ..full() };
    commands.spawn((Hud::Hint, anchor, Visibility::Hidden, ZIndex(-1), scope.clone())).with_children(|c| {
        for firm in [false, true] {
            c.spawn((Hud::Mouse(firm), UiTransform::default(), Node::default())).with_child(cue_big(if firm { Press::Look } else { Press::Do(Ctl::Paw) }, 1.35));
        }
        let frame = Node { width: Val::Px(110.), height: Val::Px(9.), border: UiRect::all(Val::Px(1.5)), border_radius: BorderRadius::MAX, overflow: Overflow::clip(), ..default() };
        c.spawn((Hud::Work, frame, BackgroundColor(ui::T_INK.with_alpha(0.6)), BorderColor::all(ui::PAPER)))
            .with_child((Hud::Done, Node { height: Val::Percent(100.), ..default() }, BackgroundColor(ui::T_GOLD)));
    });

    // ---- кому нужна рука: лежит или отстал
    for i in roster.ids() {
        commands.spawn((Hud::Heal(i), ImageNode::new(pics.medkit.clone()), free(30., 30.), Visibility::Hidden, ZIndex(-1), scope.clone()));
        let ring = Node { border: UiRect::all(Val::Px(3.5)), border_radius: BorderRadius::MAX, ..free(50., 50.) };
        commands
            .spawn((Hud::Face(i), art.face(roster.players[i].character), ring, UiTransform::default(), BorderColor::all(roster.players[i].color), BackgroundColor(crate::palette::INK), Visibility::Hidden, ZIndex(-1), scope.clone()))
            .with_child((ico(Icon::Heart, 22., ui::T_RED), UiTransform::from_translation(Val2::px(20., -20.))));
    }

    // ---- кто говорит: рот и дуги звука
    let waves = stamp(images, 64, 64, 255, |p| {
        let q = p + Vec2::new(0.72, 0.);
        let arcs = [0.55f32, 0.95, 1.35].map(|r| if q.x > q.y.abs() * 0.9 { 0.09 - (q.length() - r).abs() } else { -1. });
        arcs.into_iter().fold(0.2 - q.length(), f32::max) * 14.
    });
    for i in roster.ids() {
        commands.spawn((Hud::Talk(i), free(34., 34.), ImageNode::new(waves.clone()).with_color(roster.players[i].color), UiTransform::default(), Visibility::Hidden, ZIndex(-1), scope.clone()));
    }

    // ---- патроны: сколько в стволе и сколько магазинов в запасе
    let corner = Node { position_type: PositionType::Absolute, right: Val::Px(30.), bottom: Val::Px(26.), align_items: AlignItems::Center, column_gap: Val::Px(9.), ..default() };
    commands.spawn((Hud::Ammo, corner, Visibility::Hidden, ZIndex(-1), scope)).with_children(|c| {
        c.spawn((Hud::Empty, Node::default())).with_child(cue_big(Press::Do(Ctl::Reset), 0.8));
        c.spawn((Hud::Left, ui::hud_title("0", 34., ui::PAPER)));
        for k in 0..6 {
            c.spawn((Hud::Mag(k), Node { width: Val::Px(9.), height: Val::Px(22.), border_radius: BorderRadius::all(Val::Px(2.)), ..default() }, BackgroundColor(ui::T_GOLD)));
        }
    });
}

/// В один сетевой такт помещается один шаг колеса. Если прошлый ещё ждёт отправки,
/// копим новые щелчки, а микродвижения тачпада складываем до целого шага.
fn chip_wheel(it: &mut Intent, pending: &mut f32, delta: f32) {
    if *pending * delta < 0. {
        *pending = pending.trunc();
    }
    *pending = (*pending + delta).clamp(-10., 10.);
    if !it.main && !it.side && pending.abs() >= 1. {
        it.main = *pending > 0.;
        it.side = *pending < 0.;
        *pending -= pending.signum();
    }
}

#[cfg(test)]
#[test]
fn chip_wheel_preserves_unsent_clicks_and_accumulates_pixels() {
    let (mut it, mut pending) = (Intent::default(), 0.);
    for delta in [0.25, -0.5, -0.5, -1.] {
        chip_wheel(&mut it, &mut pending, delta);
    }
    assert!(it.side && !it.main);
    it = it.held();
    chip_wheel(&mut it, &mut pending, 0.);
    assert!(it.side && !it.main);
    it = it.held();
    chip_wheel(&mut it, &mut pending, 0.);
    assert!(!it.any());
    chip_wheel(&mut it, &mut pending, 1.);
    assert!(it.main && !it.side);
}

/// Мышь крутит головой, а с зажатой кнопкой — рукой, которая за что-то держится.
#[allow(clippy::too_many_arguments)]
fn take_aim(
    (run, scene): (Option<Res<Run>>, Option<Res<Scene>>),
    roster: Res<Roster>,
    state: Res<State<AppState>>,
    modals: Query<(), With<Modal>>,
    time: Res<Time<Real>>,
    (prefs, mut filter): (Res<crate::settings::Settings>, Local<Vec2>),
    (mouse, motion, keys): (Res<ButtonInput<MouseButton>>, Res<AccumulatedMouseMotion>, Res<ButtonInput<KeyCode>>),
    mut wheel: MessageReader<MouseWheel>,
    pads: Query<&Gamepad>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut local: ResMut<LocalInput>,
    mut sight: ResMut<Sight>,
) {
    // щелчок колеса — шаг, а тачпад шлёт пиксели каждый кадр
    let (mut roll, mut slip) = (0f32, 0f32);
    for m in wheel.read().filter(|m| m.y != 0.) {
        if m.unit == MouseScrollUnit::Line { roll += m.y.signum() } else { slip += m.y / 40. }
    }
    let (Some(run), Some(scene)) = (run, scene) else { return };
    let me = eyes(&roster);
    let capture_click = !sight.held && mouse.just_pressed(MouseButton::Left);
    let mut on = !roster.players[me].is_bot && *state.get() == AppState::MiniGame && modals.is_empty() && !run.end.over();
    if let Ok((w, mut c)) = windows.single_mut() {
        on &= w.focused;
        crate::cursor::sync(&mut c, on, false, mouse.just_pressed(MouseButton::Left), &mut sight.held);
        if !sight.held {
            *filter = Vec2::ZERO;
        }
    }
    let m = &run.crew[me];
    // сел или спрыгнул — взгляд в мире остаётся, где был
    if m.rides() {
        let yaw = scene.van.yaw;
        if !sight.eyes || sight.stand.is_none_or(|s| s == Stand::Ground) {
            sight.look.x = wrap(sight.look.x + sight.base - yaw);
        }
        sight.base = yaw;
    }
    if !on {
        sight.bet_roll = 0.;
        // Свернули окно или открыли меню в замахе — отменяем бросок.
        if !roster.players[me].is_bot && *state.get() == AppState::MiniGame {
            sight.cancel_throw = m.wind > 0.;
            local.it = Intent { alt: sight.cancel_throw, aim: if run.table.seated(me) { sight.bet_aim } else { pack(sight.raw) }, ..default() };
        }
        return;
    }
    let dt = time.delta_secs();
    let it = &mut local.it;
    if std::mem::take(&mut sight.cancel_throw) && m.wind > 0. {
        it.alt = true;
    }
    if run.table.seated(me) {
        // Мышь по-прежнему захвачена. На стол передаём абсолютную точку, чтобы
        // повторённый при задержке пакет не сдвинул лапу ещё раз.
        let motion = if sight.held { motion.delta } else { Vec2::ZERO };
        let mut turn = space::turn_head(&prefs, &mut filter, motion, &keys, &pads, it, dt);
        if it.digital && pads.iter().all(|p| p.dpad().length() < 0.1) {
            // По сукну можно двигаться и одними клавишами. Стрелки влево и вправо
            // уже учтены в turn_head, крестовина меняет номинал.
            turn += Vec2::new(-it.mv.x, it.mv.y) * 2.6 * dt;
        }
        let delta = turn * Vec2::new(0.8, 0.8 * 1600. / 900.);
        sight.bet_aim = (sight.bet_aim - delta).clamp(Vec2::NEG_ONE, Vec2::ONE);
        // Кадры экрана бывают чаще отправок. Ставим на то, куда нажали,
        // даже если к ближайшему сетевому такту курсор успел уйти.
        if !it.action || prefs.pressed(Ctl::Paw, &keys, &mouse, &pads, true) {
            sight.bet_click = sight.bet_aim;
        }
        for pad in &pads {
            roll += pad.just_pressed(GamepadButton::DPadUp) as u8 as f32 - pad.just_pressed(GamepadButton::DPadDown) as u8 as f32;
        }
        chip_wheel(it, &mut sight.bet_roll, roll + slip);
        // На столе нет приседа. Его разовое нажатие передаёт возврат фишки
        // независимо от колеса и настройки удержания прицела.
        let undo = prefs.pressed(Ctl::Aim, &keys, &mouse, &pads, true)
            || it.duck_press && !prefs.pressed(Ctl::Duck, &keys, &mouse, &pads, true);
        // Щелчок, которым возвращают захват мыши после паузы, не ставит фишку.
        *it = Intent { aim: sight.bet_click, action: it.action && !capture_click, alt: it.alt, main: it.main, side: it.side, duck_press: undo, ..default() };
        sight.wheel = default();
        return;
    }
    sight.bet_roll = 0.;
    let step = sight.about * (1. - (-7. * dt).exp());
    sight.about -= step;
    sight.look.x = wrap(sight.look.x + step);
    let turn = space::turn_head(&prefs, &mut filter, if sight.held { motion.delta } else { Vec2::ZERO }, &keys, &pads, it, dt);
    for pad in &pads {
        it.reload |= pad.just_pressed(GamepadButton::DPadUp);
        roll -= pad.any_just_pressed(Ctl::Swap.pad().iter().copied()) as u8 as f32;
    }
    // колесо мыши — по занятым слотам. Сервер подтвердит не сразу: следующий шаг считаем от уже заказанного
    let (asked, wait, sum) = &mut sight.wheel;
    *wait = (*wait - dt).max(0.);
    // палец повёл обратно — недокрученное не в счёт
    *sum = if *sum * slip < 0. { slip } else { *sum + slip };
    if sum.abs() >= 1. {
        roll = sum.signum();
    }
    if roll != 0. {
        *sum = 0.;
    }
    if roll != 0. && *wait < 0.2 {
        let held = m.bag.iter().position(|s| s.is_some() && *s == m.item);
        let now = held.filter(|_| *wait <= 0.).or(Some(*asked).filter(|_| *wait > 0.)).map_or(if roll < 0. { -1 } else { 3 }, |k| k as i32);
        let step = if roll < 0. { 1 } else { -1 };
        if let Some(k) = (1..=3).map(|n| (now + step * n).rem_euclid(3)).find(|&k| k != now && m.bag[k as usize].is_some_and(|id| run.draws(me, id))) {
            (it.main, it.side) = (k != 1, k != 0);
            (*asked, *wait) = (k as usize, 0.32);
        }
    }
    if sight.ring > 0.5 {
        let used = &mut sight.used;
        used[0] = used[0].saturating_add((it.action && !run.shoots(me)) as u8);
        used[1] = used[1].saturating_add((it.alt && run.hop(me).is_none()) as u8);
    }
    // книга в лапах: кнопка берёт страницу, и мышь ведёт её, а не голову
    let turn = if run.reads(me) {
        if sight.pages.desk.is_none() {
            sight.nod = manual::NOD - sight.look.y;
        }
        let step = sight.nod * (1. - (-7. * dt).exp());
        sight.nod -= step;
        sight.look.y += step;
        let look = sight.look.x;
        if sight.pages.tick(look, it.action_held, turn.x, dt) { Vec2::ZERO } else { turn }
    } else {
        sight.pages.close();
        turn
    };
    let works = run.steers(me, it.action_held);
    let tilt = |y: f32| y.clamp(-1.4, 0.7);
    let shown = Vec2::new(wrap(sight.base + sight.look.x), sight.look.y);
    if works {
        if !sight.works {
            sight.raw = shown;
        }
        sight.raw += turn;
        // рука упёрлась в край того, что влезает в провод, — перехватываем: игра такой скачок за движение не считает
        const { assert!(1.2 > REGRIP) };
        if sight.raw.y < -1.3 {
            sight.raw.y += 1.2;
        } else if sight.raw.y > 0.65 {
            sight.raw.y -= 1.2;
        }
        sight.raw.x = wrap(sight.raw.x);
        sight.look = Vec2::new(wrap(sight.look.x + turn.x * LAZY), tilt(sight.look.y + turn.y * LAZY));
    } else {
        sight.look = Vec2::new(wrap(sight.look.x + turn.x), tilt(sight.look.y + turn.y));
        sight.raw = Vec2::new(wrap(sight.base + sight.look.x), sight.look.y);
    }
    sight.works = works;
    let fast = turn / dt.max(0.004);
    let ease = 1. - (-16. * dt).exp();
    // мышь стоит — лапа ходит так, как рука работает сама
    let to = if works { (if fast.length() < m.hand.length() { m.hand } else { fast } * 0.75).clamp_length_max(3.2) } else { Vec2::ZERO };
    sight.hand = sight.hand + (to - sight.hand) * ease;
    sight.drag = (sight.drag + turn * 0.6).clamp_length_max(0.35);
    it.aim = pack(sight.raw);
}

/// Из глаз; до старта и в конце — вокруг фургона.
#[allow(clippy::too_many_arguments)]
fn camera(
    (time, clock, state): (Res<Time>, Res<RoundClock>, Res<State<AppState>>),
    (settings, view, roster): (Res<crate::settings::Settings>, Res<Eyes>, Res<Roster>),
    (run, scene): (Res<Run>, Res<Scene>),
    mut sight: ResMut<Sight>,
    bodies: Query<(&Body, &Transform), (Without<Puppet>, Without<Camera2d>)>,
    mut cams: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
    (mut spy, mut turned): (Local<Option<String>>, Local<Option<Vec2>>),
) {
    let Ok((mut tf, mut lens)) = cams.single_mut() else { return };
    let (dt, t) = (time.delta_secs(), time.elapsed_secs());
    let ease = |rate: f32| 1. - (-rate * dt).exp();
    // для снимков: CHUSHPANY_CAM=out — вокруг, out0.5 или out0.5:9 — с этой стороны от носа и с такого расстояния, 0..9 — чьими глазами
    let spy = spy.get_or_insert_with(|| std::env::var("CHUSHPANY_CAM").unwrap_or_default());
    let me = spy.parse().unwrap_or(eyes(&roster)).min(run.crew.len() - 1);
    let who = if run.crew[me].on { me } else { run.crew.iter().position(|m| m.on).unwrap_or(me) };
    let mine = who == eyes(&roster) && !roster.players[who].is_bot && sight.film.is_none();
    let m = &run.crew[who];
    let Some(body) = bodies.iter().find(|b| b.0.i == who).map(|b| *b.1) else { return };
    let (van, sight) = (&scene.van, &mut *sight);
    if who != sight.who {
        (sight.who, sight.stand, sight.soft) = (who, None, m.look);
    }
    sight.soft = Vec2::new(wrap(sight.soft.x + wrap(m.look.x - sight.soft.x) * ease(9.)), sight.soft.y + (m.look.y - sight.soft.y) * ease(9.));
    let look = if mine { Vec2::new(sight.base + sight.look.x, sight.look.y) } else { sight.soft };
    // для снимков: CHUSHPANY_GAZE=вбок,вверх — повернуть голову, рад
    let look = look + *turned.get_or_insert_with(|| std::env::var("CHUSHPANY_GAZE").ok().and_then(|s| s.split_once(',').and_then(|(x, y)| Some(Vec2::new(x.parse().ok()?, y.parse().ok()?)))).unwrap_or_default());

    // ---- где глаз
    let rides = body.scale.x > 1.5;
    let sink = (body.scale.z - 1.) * 100.;
    let here = match m.stand {
        // глядит чуть из-за спинки
        Stand::Seat(k) if rides => crew::seat_eye(k).extend(m.feet() + m.tall()),
        // лежачему глаза опустит `act`
        _ => body.translation / METRE + Vec3::Z * (TALL - sink / METRE),
    };
    let back = van.tf.compute_affine().inverse();
    let point = |p: Vec3| if rides { van.at(p) } else { scene.on(p) };
    let now = back.transform_point3(point(here)) / METRE;
    if sight.stand != Some(m.stand) {
        // пересел или запрыгнул: глаз переезжает, а не прыгает
        let gap = sight.at - now;
        sight.slide = if sight.stand.is_some() && gap.length() < 3. { gap } else { Vec3::ZERO };
        sight.stand = Some(m.stand);
        // лавка в кузове смотрит назад: голова поворачивается сама
        sight.about = if matches!(m.stand, Stand::Seat(2..)) { wrap(PI - sight.look.x) } else { 0. };
    }
    sight.slide *= (-7.5 * dt).exp();
    let eye = point(here) + van.tf.rotation * (sight.slide * METRE);
    sight.at = back.transform_point3(eye) / METRE;
    sight.within = rides && !matches!(m.stand, Stand::Hang(_) | Stand::Ladder | Stand::Roof);

    // ---- что его качает
    let walk = if m.m.ground && !m.down && !matches!(m.stand, Stand::Seat(_)) { m.pace.length() * METRE } else { 0. };
    sight.stride.walk(walk, dt);
    let bob = sight.stride.eyes(m.m.run, 0.);
    let calm = settings.shake();
    sight.shake *= (-7. * dt).exp();
    // порывы: песок толкает голову и валит её набок, в машине слабее
    let gust = scene.sand * scene.sand * (0.55 + 0.45 * (t * 1.9).sin() * (t * 0.73 + 1.).sin()) * if rides { 0.5 } else { 1. };
    sight.shake = sight.shake.max(gust * 0.3);
    // толчок обзора: пружина
    sight.punch.y += (-230. * sight.punch.x - 21. * sight.punch.y) * dt;
    sight.punch.x = (sight.punch.x + sight.punch.y * dt).clamp(-0.12, 0.12);
    let sway = if rides { Vec3::new(-van.acc.x * 0.0036, -van.acc.y * 0.005, 0.).clamp_length_max(0.07) * if matches!(m.stand, Stand::Seat(_)) { 1. } else { 1.7 } } else { Vec3::ZERO };
    let jolt = Vec3::new((t * 71.).sin(), (t * 83.).sin(), (t * 97.).sin()) * sight.shake * if sight.within { 0.09 } else { 0.14 };
    let dir = look_dir(look);
    let side = dir.cross(Vec3::Z).normalize_or(Vec3::X);
    let eye = eye + side * bob.x + Vec3::Z * bob.y + (van.tf.rotation * sway + jolt) * METRE * calm;
    let tip = (body.scale.y - 1.) * 5.;
    sight.roll += (tip - sight.roll) * ease(8.);
    let mut goal = Transform::from_translation(eye).looking_to(dir, Vec3::Z);
    goal.rotation *= Quat::from_rotation_z(-sight.roll + (sight.shake * 0.02 * (t * 61.).sin() + gust * 0.07 * (t * 1.3).sin()) * calm);
    if rides {
        // шея гасит половину качки кузова
        // а уклон дороги — целиком: по нему же летят пули (`Run::ray`)
        let slope = van.base.rotation * Quat::from_rotation_z(-van.yaw);
        let lean = slope.inverse() * van.tf.rotation * Quat::from_rotation_z(-van.yaw);
        goal.rotation = slope * Quat::IDENTITY.slerp(lean, 0.55 * calm.min(1.)) * goal.rotation;
    }

    // ---- снаружи
    let over = run.end.at.map(|at| clock.elapsed - at);
    let out = over.is_some_and(|t| t > 0.35) || *state.get() != AppState::MiniGame && sight.film != Some(true) || spy.starts_with("out");
    sight.out = (sight.out + if out { dt / 1.5 } else { -dt / 0.9 }).clamp(0., 1.);
    let k = smooth(sight.out);
    if k > 0. {
        let mut fixed = spy.strip_prefix("out").unwrap_or("").split(':').map(|a| a.parse::<f32>().ok());
        let a = van.yaw + fixed.next().flatten().unwrap_or(2.5 + t * 0.09 + over.unwrap_or(0.) * 0.14);
        let far = fixed.next().flatten().unwrap_or(6.4);
        let mid = van.base.translation + Vec3::Z * 1.1 * METRE;
        let from = mid + (Vec2::from_angle(a) * far).extend(1.15) * METRE;
        // не под землёй
        let low = scene.on(((from + scene.origin.extend(0.)) / METRE).with_z(0.45)).z;
        let from = from.with_z(from.z.max(low));
        let round = Transform::from_translation(from).looking_at(mid, Vec3::Z);
        goal = Transform::from_translation(goal.translation.lerp(round.translation, k)).with_rotation(goal.rotation.slerp(round.rotation, k));
    }
    sight.eyes = k < 0.12;
    sight.within &= sight.eyes;
    sight.cam = goal;
    *tf = goal;
    let seat = matches!(m.stand, Stand::Seat(_));
    let wide = if k > 0.5 { 0.75 } else if seat { view.car.to_radians() + van.speed * 0.005 } else { view.fov.to_radians() + if m.m.run > 0. { 0.05 } else { 0. } };
    sight.fov = if sight.fov == 0. { wide } else { sight.fov + (wide - sight.fov) * ease(6.) };
    space::set_fov(&mut lens, sight.fov + sight.punch.x * calm);
    if let Projection::Perspective(p) = &mut *lens {
        p.near = if sight.within { 0.3 } else { 0.5 };
        p.far = 9000.;
    }
}

/// Что случилось с прошлого кадра: звук, пыль, искры и толчок.
#[allow(clippy::too_many_arguments)]
fn news(
    (run, roster, troupe): (Res<Run>, Res<Roster>, Res<Troupe>),
    mut scene: ResMut<Scene>,
    mut sight: ResMut<Sight>,
    mut thunder: MessageReader<Thunder>,
    mut out: MessageWriter<SfxAt>,
    mut wipe: Local<f32>,
    mut arms: Local<[Vec2; 2]>,
    time: Res<Time>,
) {
    let (scene, sight) = (&mut *scene, &mut *sight);
    let me = sight.who;
    // в заставке правила играет экран, и свои звуки тоже его
    let (me_, film) = (roster.me(), sight.film.is_some());
    let own = |i: u8| !film && me_ == Some(i as usize);
    let (cam, van) = (sight.cam, run.van.vel.extend(0.));
    let origin = scene.origin;
    // место в метрах мира: насколько слышно и с какой стороны
    let mut say = |s: Sfx, at: Vec3, gain: f32| {
        let to = at * METRE - origin.extend(0.) - cam.translation;
        let far = to.length() / METRE;
        out.write(SfxAt { s, gain: gain / (1. + (far / 9.).powi(2)), pan: (cam.right().dot(to) / METRE / far.max(1.2)).clamp(-1., 1.) * 0.85 });
    };
    let v = &run.van;
    let door = |k: u8| v.out(van::FRAMES[k as usize].at(v.doors[k as usize].angle, 0.6, 0.).extend(1.2));
    let wheel = |w: u8| v.out(Van::hub(w as usize).extend(0.3));
    let ground = |p: Vec2, z: f32| p.extend(run.road.up(p) + z);
    let place = |i: u8| {
        let m = &run.crew[i as usize];
        if m.rides() { v.out(m.pos.extend(m.feet() + 0.7)) } else { ground(m.pos, m.feet() + 0.7) }
    };
    let ride = sight.within || run.crew[me].rides();
    let seen = std::mem::replace(&mut sight.seen, run.fx.back().map_or(0, |f| f.0));
    for (_, f) in run.fx.iter().filter(|f| f.0 > seen) {
        let mut hit = |k: f32| sight.shake = sight.shake.max(k * if ride { 1. } else { 0.4 });
        match *f {
            Fx::Van(c) => match c {
                Clank::Unlatch(k) => say(Sfx::Van(VanSfx::Latch), door(k), 0.9),
                Clank::Slam(k, hard) => {
                    say(Sfx::Van(if v.doors[k as usize].latched { VanSfx::slam(hard) } else { VanSfx::Bump }), door(k), 1.);
                    hit(0.12 + hard * 0.3);
                    // кузов качнуло
                    scene.van.hop.y += 0.12 * hard;
                }
                Clank::Clip(k) => {
                    say(Sfx::Van(VanSfx::Post), door(k), 1.3);
                    scene.sparks(door(k), van * 0.6, 14);
                    hit(0.7);
                }
                Clank::Torn(k) => {
                    say(Sfx::Van(VanSfx::TornOff), door(k), 1.5);
                    scene.sparks(door(k), van * 0.5, 22);
                    scene.chips(door(k), van * 0.6, 8, Vec3::new(0.35, 0.33, 0.28));
                    hit(0.9);
                    sight.deaf = if ride { 1. } else { sight.deaf };
                }
                Clank::Bump(hard, at) => {
                    let p = ground(at, 0.7);
                    say(if hard > 0.45 { Sfx::Boom } else { Sfx::Thud }, p, 0.5 + hard);
                    scene.dust(p, van * 0.3, (4. + hard * 14.) as usize, 0.9, Vec3::new(0.34, 0.27, 0.2));
                    if hard > 0.2 {
                        scene.sparks(p, van * 0.4, (hard * 26.) as usize);
                    }
                    scene.scar(v, p, hard.max(0.05));
                    hit(0.25 + hard * 1.3);
                    sight.punch.y -= hard * 1.4;
                }
                Clank::Pit(w, k) => {
                    say(Sfx::Thud, wheel(w), 0.35 + 0.45 * k);
                    if k > 0.8 {
                        say(Sfx::Van(VanSfx::Bump), wheel(w), 0.5 * k);
                    }
                    scene.dust(wheel(w), van * 0.4, (3. + 4. * k) as usize, 0.5, Vec3::new(0.3, 0.27, 0.23));
                    hit(0.05 + 0.12 * k);
                    sight.punch.y += if ride { 0.35 * k } else { 0. };
                }
                // передняя ось, за ней задняя: тук — тук, глухо и снизу
                Clank::Knock(w, k) => {
                    say(Sfx::Van(VanSfx::Knock), wheel(w), 0.25 + 0.75 * k);
                    scene.dust(wheel(w) - Vec3::Z * 0.15, van * 0.35, (1. + 4. * k) as usize, 0.5, Vec3::new(0.36, 0.27, 0.18));
                }
                Clank::Pop(w) => {
                    say(Sfx::Van(VanSfx::TyrePop), wheel(w), 1.5);
                    scene.dust(wheel(w), van * 0.4, 12, 0.8, Vec3::new(0.4, 0.33, 0.25));
                    hit(0.6);
                }
                Clank::Shred(w) => {
                    say(Sfx::Van(VanSfx::Shred), wheel(w), 1.3);
                    scene.chips(wheel(w), van * 0.7, 18, Vec3::splat(0.025));
                    hit(0.4);
                }
                Clank::WheelOff(w) => {
                    say(Sfx::Van(VanSfx::WheelOff), wheel(w), 1.5);
                    scene.sparks(wheel(w), van * 0.6, 20);
                    hit(1.);
                }
                Clank::Hand => say(Sfx::Van(VanSfx::Latch), v.out(Vec3::new(0.6, 0.08, 0.9)), 0.8),
                Clank::Stall => {
                    say(Sfx::Van(VanSfx::Stall), v.out(Vec3::new(1.6, 0., 0.9)), 1.2);
                    hit(0.35);
                    scene.van.hop.y += 0.25;
                }
                Clank::Steam => say(Sfx::Van(VanSfx::Steam), v.out(Vec3::new(1.9, 0., 1.)), 1.2),
                Clank::Start(first) => {
                    if first && !film {
                        sight.name.get_or_insert(0.);
                    }
                    say(Sfx::Van(VanSfx::Catch), v.out(Vec3::new(1.6, 0., 0.9)), 1.3);
                    hit(0.3);
                    scene.van.hop.y += 0.3;
                    let at = v.out(Vec3::new(-2.1, -0.55, 0.3));
                    scene.dust(at, (-dir(v.yaw) * 1.5).extend(0.4), 8, 0.6, Vec3::splat(0.12));
                }
                Clank::Click => say(Sfx::Click, v.out(crate::zhiguli_car::van::KEY), 1.3),
                Clank::Off => {
                    say(Sfx::Van(VanSfx::Stall), v.out(Vec3::new(1.6, 0., 0.9)), 0.6);
                    scene.van.hop.y += 0.1;
                }
                Clank::Dry => say(Sfx::Van(VanSfx::Stall), v.out(Vec3::new(1.6, 0., 0.9)), 1.1),
                Clank::HoodUp => {
                    say(Sfx::Van(VanSfx::HoodPop), v.out(Vec3::new(1.7, 0., 1.2)), 1.3);
                    hit(0.35);
                }
                Clank::Mud => {
                    say(Sfx::Van(VanSfx::Mud), v.out(Vec3::new(1.3, 0., 1.5)), 1.4);
                    scene.drops(v.out(Vec3::new(1.9, 0., 1.2)), van * 0.8, 26, Vec3::new(0.115, 0.068, 0.036));
                    hit(0.3);
                }
            },
            Fx::Shot { from, to, gun, who, hit: what } => {
                let mine = who.is_some_and(own);
                if !mine {
                    let near = from.distance(place(me as u8)) < 45.;
                    say(if near { Sfx::Shot(gun) } else { Sfx::FarShot(gun) }, from, if near { 1.6 } else { 5. });
                }
                // след идёт от дула, а не из глаз
                let nose = match who {
                    Some(i) => troupe.gait.get(i as usize).and_then(|g| g.nose),
                    None => None,
                }
                .map_or(from - Vec3::Z * 0.12, |n| (n + origin.extend(0.)) / METRE);
                let way = (to - from).normalize_or(Vec3::X);
                scene.throw(Mote::Spark, nose, way * 2., 0.05, Vec2::new(0.2, 0.3), Vec3::new(8., 5., 2.), 1.);
                scene.tracer(nose + way * 0.6, to);
                if mine {
                    sight.shake = sight.shake.max(0.22);
                }
                let tin = |scene: &mut Scene| scene.sparks(to, -way * 2.5, 9);
                match what {
                    Struck::Sky => {}
                    Struck::Dirt => {
                        scene.dust(to, Vec3::Z * 1.2, 5, 0.45, Vec3::new(0.34, 0.26, 0.17));
                        say(Sfx::Van(VanSfx::BulletDirt), to, 1.);
                    }
                    Struck::Wood => {
                        scene.chips(to, -way * 2., 8, Vec3::new(0.32, 0.21, 0.11));
                        say(Sfx::Van(VanSfx::BulletWood), to, 1.);
                    }
                    Struck::Body | Struck::Door(_) | Struck::Tyre(_) | Struck::Shield(_) => {
                        tin(scene);
                        say(Sfx::Van(VanSfx::BulletTin), to, 1.3);
                        if what == Struck::Body {
                            scene.scar(v, to, 0.);
                        }
                        if ride && who.is_none() {
                            sight.shake = sight.shake.max(0.25);
                        }
                    }
                    Struck::Mate(_) | Struck::Foe(_) => {
                        // из лепного летит вата
                        scene.dust(to, -way * 1.5, 4, 0.22, Vec3::splat(0.7));
                        say(Sfx::Hit, to, 1.);
                    }
                }
            }
            Fx::Slash(i, _) if !own(i) => say(Sfx::Slash, place(i), 1.),
            // забрала буря: вынырнул на новом месте, в ушах ещё песок
            Fx::Left(i) if i as usize == me => (sight.deaf, sight.shake) = (1., sight.shake.max(0.7)),
            Fx::Hurt(i) => {
                if i as usize == me {
                    (sight.hurt, sight.shake) = (1., sight.shake.max(0.7));
                }
                say(Sfx::Hit, place(i), 1.2);
            }
            Fx::Fall(i) => {
                say(Sfx::Van(VanSfx::Fall), place(i), 1.2);
                scene.dust(place(i) - Vec3::Z * 0.6, Vec3::ZERO, 8, 0.7, Vec3::new(0.34, 0.27, 0.19));
            }
            Fx::Grab(i) => {
                say(Sfx::Van(VanSfx::Grab), place(i), 0.9);
                if i as usize == me {
                    // рывок рук: обзор на миг сужается
                    sight.punch.y -= 0.9;
                }
            }
            Fx::Draw(i) => {
                say(Sfx::Van(VanSfx::Grab), place(i), 0.5);
                if i as usize == me {
                    sight.drag.y -= 0.12;
                }
            }
            Fx::Slip(i) if !own(i) => say(Sfx::Van(VanSfx::HandSlip), place(i), 0.9),
            Fx::Step(i, beat) => {
                let loud = if i as usize == me { 0.6 } else { 1. };
                match beat {
                    moves::Beat::Jump if !own(i) => say(Sfx::Jump, place(i), loud),
                    moves::Beat::Land if matches!(run.crew[i as usize].grip, Some(Hold::Bumper(_))) => say(Sfx::Patter, place(i), loud * 0.63),
                    moves::Beat::Land => {
                        say(Sfx::Patter, place(i), loud);
                        if i as usize == me {
                            sight.punch.y += 0.35;
                        }
                    }
                    moves::Beat::Slide => say(Sfx::Slip, place(i), loud),
                    _ => {}
                }
            }
            Fx::Tick(i) => {
                let m = &run.crew[i as usize];
                say(Sfx::Van(if matches!(m.grip, Some(Hold::Jack(_))) { VanSfx::Jack } else { VanSfx::Nut }), place(i), 1.);
                // последний щелчок глуше и тяжелее: дошло до упора
                let done = !(0.09..0.91).contains(&m.work);
                if done {
                    say(Sfx::Van(VanSfx::Clank), place(i), 0.7);
                }
                if i as usize == me {
                    sight.punch.y -= if done { 0.7 } else { 0.16 };
                }
            }
            Fx::Strike(i) => {
                say(Sfx::Van(VanSfx::Hammer), place(i), 1.1);
                let at = place(i) + dir(run.crew[i as usize].look.x).extend(0.2) * 0.6;
                scene.sparks(at, Vec3::Z, 4);
            }
            Fx::Clunk(p) => say(Sfx::Van(VanSfx::Clank), ground(p, 0.3), 1.),
            Fx::Cab(sound) => say(Sfx::Van(sound), v.out(cabin::SWITCH), 0.65),
            Fx::Creak(braked) => {
                let at = if braked { wheel(2) } else { v.out(push::bar(1)) };
                say(Sfx::Van(VanSfx::Hinge), at, if braked { 0.82 } else { 0.36 });
                if braked {
                    say(Sfx::Van(VanSfx::Bump), wheel(3), 0.48);
                }
                scene.van.hop.y -= 0.04;
            }
            Fx::Choke => {
                say(Sfx::Van(VanSfx::Crank), v.out(Vec3::new(1.5, 0., 0.9)), 1.2);
                scene.van.hop.y += 0.12;
            }
            Fx::HoodShut => {
                say(Sfx::Van(VanSfx::HoodSlam), v.out(Vec3::new(1.7, 0., 1.1)), 1.2);
                scene.van.hop.y -= 0.2;
            }
            Fx::Lost(_) => say(Sfx::Van(VanSfx::SlideOut), v.out(Vec3::new(-2., 0., 0.7)), 1.3),
            Fx::Rattle(at) => {
                say(Sfx::Van(VanSfx::Bump), ground(at, 0.65), 0.65);
                say(Sfx::Coin, ground(at, 0.65), 0.65);
            }
            Fx::Stamp(at) => {
                say(Sfx::Van(VanSfx::Latch), ground(at, 0.7), 1.1);
                say(Sfx::Bell, ground(at, 0.7), 0.85);
            }
            Fx::Coin(i) => say(Sfx::Coin, place(i), 1.),
            Fx::Spin(k) => {
                let at = ground(run.road.slots[k as usize].0, 0.8);
                say(Sfx::Coin, at, 0.8);
                say(Sfx::Van(VanSfx::Latch), at, 1.);
            }
            Fx::Pay(k, n) => {
                let (at, face) = run.road.slots[k as usize];
                let p = ground(at + face * 0.4, 0.5);
                if n == 0 {
                    say(Sfx::Van(VanSfx::Clank), p, 0.5);
                } else {
                    say(Sfx::Bell, p, 1.);
                    say(if n >= 10 { Sfx::Win } else { Sfx::Coin }, p, 1.);
                    // монеты сыплются в лоток
                    let many = if n == 255 { 10 } else { n as usize * 2 };
                    scene.chips(p, (face * 0.8).extend(1.4), many, Vec3::new(1.5, 0.85, 0.12));
                }
            }
            Fx::Break(k) => {
                let c = &run.road.posts[k as usize];
                say(Sfx::Van(VanSfx::Barrier), ground(c.at, 0.9), 1.6);
                scene.chips(ground(c.at, 0.9), van * 0.6, 20, Vec3::new(0.5, 0.2, 0.15));
                hit(0.5);
            }
            _ => {}
        }
    }
    // протирает — тряпка скрипит на каждом махе
    *wipe -= time.delta_secs();
    for (i, m) in run.crew.iter().enumerate().filter(|(_, m)| m.on && m.works && m.hand.x.abs() > 1.2) {
        let s = match m.grip {
            Some(Hold::Glass) => VanSfx::WipeGlass,
            Some(Hold::Lamp(_)) => VanSfx::WipeLamp,
            _ => continue,
        };
        let sign = Vec2::splat(m.hand.x.signum());
        if arms[i % 2] != sign && *wipe <= 0. {
            (arms[i % 2], *wipe) = (sign, 0.12);
            say(Sfx::Van(s), place(i as u8), 0.8);
        }
    }
    for Thunder(gap) in thunder.read() {
        out.write(SfxAt { s: Sfx::Boom, gain: 0.45 / (1. + gap.max(0.) / 130.), pan: (cam.right().dot(Vec3::NEG_X)) * 0.6 });
    }
    sight.hurt = (sight.hurt - time.delta_secs() * 1.3).max(0.);
    sight.deaf = (sight.deaf - time.delta_secs() * 1.1).max(0.);
}

/// Всё, что звучит без перерыва: мотор, дорога, двери, ветер и буря.
fn hum(time: Res<Time>, state: Res<State<AppState>>, run: Res<Run>, scene: Res<Scene>, mut sight: ResMut<Sight>, mut sound: ResMut<VanSound>, hush: Option<ResMut<Hush>>) {
    // В пути общую фоновую музыку заменяет магнитола в панели.
    if let Some(mut h) = hush {
        h.set_if_neq(Hush((*state.get() == AppState::MiniGame || sight.film.is_some()) && !run.end.over()));
    }
    let (v, s, sight) = (&run.van, &scene.van, &mut *sight);
    let slip = v.wheels.iter().map(|w| w.spin).fold(0., f32::max);
    sight.motor.step(time.delta_secs(), s.along, v.gas, false, slip);
    if *state.get() != AppState::MiniGame && sight.film.is_none() || run.end.over() {
        sound.set_if_neq(default());
        return;
    }
    let to = (s.base.translation - sight.cam.translation) / METRE;
    let far = to.length();
    let within = sight.within;
    let near = if within { 1. } else { 1. / (1. + (far / 9.).powi(2)) };
    let right = sight.cam.right();
    let share = |f: fn(Soil) -> f32| (0..4).map(|w| f(run.road.find(v.world(Van::hub(w))).ground)).sum::<f32>() * 0.25 * near;
    // дует тем сильнее, чем больше проёмов открыто
    let open = (0..4).map(|k| if !v.doors[k].on { 1. } else { (s.doors[k] / 0.9).clamp(0., 1.) }).sum::<f32>() * 0.25;
    // далеко — по стене, а занесло самого — по песку: машина в это время может быть и за километр
    let storm = ((330. - run.gap()) / 330.).clamp(0., 1.).powi(2).max(scene.sand);
    let pan = if within { 0. } else { (right.dot(to) / far.max(2.)).clamp(-1., 1.) * 0.8 };
    let wheel = run.things.iter().any(|t| t.at == At::Cargo && matches!(t.ware, Ware::Wheel(_)));
    let spare = if wheel { (s.acc.length() * 0.09).min(1.) * (s.speed / 5.).min(1.) } else { 0. };
    let fast = (s.speed / 5.).min(1.);
    let (crowd, chips, chip_pan) = cabin_view::hall_mix(&run, &scene, sight);
    let hall = (1. - 0.85 * sight.deaf) * if within { 0.16 + 0.84 * open } else { 1. };
    *sound = VanSound {
        engine: v.on as u8 as f32 * near,
        horn: run.horn() as u8 as f32 / (1. + (far / 30.).powi(2)),
        crowd: crowd * hall,
        chips: chips * hall,
        chip_pan,
        rpm: sight.motor.rpm.min(4500.) * 0.82,
        load: v.gas.abs(),
        misfire: ((0.13 - v.fuel) / 0.13).clamp(0., 1.),
        knock: ((v.heat / van::STEAM - 0.7) / 0.3).clamp(0., 1.),
        pan,
        speed: s.speed,
        asphalt: share(|g| (g == Soil::Asphalt) as u8 as f32),
        dirt: share(|g| matches!(g, Soil::Dirt | Soil::Verge) as u8 as f32),
        mud: share(|g| if let Soil::Mud(k) = g { 0.4 + 0.6 * k } else { 0. }),
        water: share(|g| matches!(g, Soil::Water(_)) as u8 as f32),
        rattle: (v.doors.iter().filter(|d| d.rattles()).count() as f32 * 0.5).min(1.) * fast * near,
        wind: ((s.speed / 15.).powi(2) * if within { 0.35 + 0.65 * open } else { 0.3 }).min(1.),
        storm,
        // занесло — ревёт со всех сторон
        storm_pan: (right.dot(Vec3::NEG_X) * 0.8 * (1. - scene.sand)).clamp(-1., 1.),
        sand: scene.sand,
        muffle: if within { 0.7 * (1. - open) } else { 0. }.max(sight.deaf * 0.9),
        crickets: run.night() * (1. - storm) * (1. - 0.7 * fast) * if v.on { 0.4 } else { 1. },
        pour: run.stream.0,
        spill: !run.stream.1 as u8 as f32,
        roll: spare * near,
        flat: v.wheels.iter().any(|w| w.tyre == Some(Tyre::Flat)) as u8 as f32 * fast * near,
        rim: v.wheels.iter().any(|w| w.tyre == Some(Tyre::Rim)) as u8 as f32 * fast * near,
        boil: ((v.heat - van::STEAM * 0.9) / (van::STEAM * 0.25)).clamp(0., 1.) * near,
    };
}

/// Кого как слышно: чем ближе, тем громче; закрытая машина глушит в обе стороны, буря и ветер забивают издалека.
fn heard(far: f32, wall: f32, din: f32) -> (f32, f32) {
    let near = 1. / (1. + (far / (9. - 4. * din)).powi(2));
    let gain = near * smooth((60. - far) / 40.) * (1. - 0.72 * wall);
    (gain, wall)
}

/// Голоса товарищей: на какой стороне, далеко ли и через что.
fn chat(state: Res<State<AppState>>, run: Res<Run>, scene: Res<Scene>, roster: Res<Roster>, sight: Res<Sight>, voice: Option<ResMut<Voice>>) {
    let Some(mut voice) = voice else { return };
    voice.on = true;
    // до старта и после конца все слышат всех
    let live = *state.get() == AppState::MiniGame && !run.end.over() && sight.eyes;
    let (v, s) = (&run.van, &scene.van);
    let open = (0..4).map(|k| if v.doors[k].on { (s.doors[k] / 0.6).clamp(0., 1.) } else { 1. }).fold(0., f32::max);
    let din = ((250. - run.gap()) / 250.).clamp(0., 1.).max((s.speed / 22.).min(0.5));
    for (i, m) in run.crew.iter().enumerate() {
        let Some(slot) = roster.players.get(i).and_then(|p| p.slot) else { continue };
        let inside = matches!(m.stand, Stand::Aboard | Stand::Seat(_));
        let head = if m.rides() { s.at(m.pos.extend(m.feet() + m.tall())) } else { scene.on(m.pos.extend(m.feet() + m.tall())) };
        let to = (head - sight.cam.translation) / METRE;
        let (gain, muffle) = if !live || m.away || run.crew[sight.who].away { (1., 0.) } else { heard(to.length(), if inside == sight.within { 0. } else { 1. - open }, din) };
        let pan = if live { (sight.cam.right().dot(to) / to.length().max(1.5)).clamp(-1., 1.) * 0.7 } else { 0. };
        voice.tune(slot, Ear { gain, pan, muffle });
    }
}

/// Полоска, ладонь, подсказка руки, лица тех, кому помочь.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn screen(
    (time, ui_scale, state): (Res<Time>, Res<UiScale>, Res<State<AppState>>),
    (run, scene, roster, voice): (Res<Run>, Res<Scene>, Res<Roster>, Option<Res<Voice>>),
    mut sight: ResMut<Sight>,
    cams: Query<&Camera, With<Camera2d>>,
    puppets: Query<(&Critter, &Transform), With<Puppet>>,
    mut q: Query<(&Hud, &mut Node, &mut Visibility, Option<&mut UiTransform>, Option<&mut BackgroundColor>, Option<&mut ImageNode>, Option<&mut Text>)>,
) {
    let Some(size) = cams.single().ok().and_then(|c| c.logical_viewport_size()) else { return };
    let (dt, t, sight) = (time.delta_secs(), time.elapsed_secs(), &mut *sight);
    let (m, me) = (&run.crew[sight.who], sight.who);
    let mine = roster.me() == Some(me);
    // ---- полоска
    let health = (run.van.health / 100.).clamp(0., 1.);
    if sight.bar.x * 0.01 > health + 0.004 {
        sight.bump = 1.;
    }
    sight.bar.x = health * 100.;
    // белый хвост показывает, сколько только что потеряли
    sight.bar.y = sight.bar.y.max(sight.bar.x) - ((sight.bar.y - sight.bar.x) * 2.2 * dt).max(0.);
    sight.bump = (sight.bump - dt * 3.2).max(0.);

    let k = ui_scale.0.max(0.01);
    let size = size / k;
    let tan = (sight.fov * 0.5).tan();
    let eye = sight.cam.compute_affine().inverse();
    // где точка на экране, в пикселях интерфейса; `true` — видна
    let project = |p: Vec3, rim: f32| {
        let q = eye.transform_point3(p);
        let far = q.z.abs().max(0.1);
        let mut u = Vec2::new(q.x, -q.y) / far / tan / Vec2::new(size.x / size.y, 1.);
        let seen = q.z < 0. && u.abs().max_element() < 1.;
        if q.z >= 0. {
            // за спиной — у нижнего края, с той стороны, куда ближе повернуться
            u = Vec2::new(if q.x < 0. { -1. } else { 1. }, 0.4);
        }
        let half = size * 0.5;
        (half + (u * half).clamp(-half + rim, half - rim), seen)
    };
    // последний кадр заставки — уже своими глазами: точка на месте, а подсказок ещё нет
    let play = *state.get() == AppState::MiniGame;
    let (live, mine) = ((play && !run.end.over() || sight.film == Some(true)) && sight.eyes, mine || sight.film.is_some());
    let idle = live && mine && m.grip.is_none() && !m.down && m.busy <= 0.;
    let film = sight.film.is_some();
    let reads = run.reads(me);
    let action = (idle && !film).then(|| run.hop(me)).flatten();
    let bumper = matches!(action, Some((crew::Hop::Push(_), _)));
    let braced = live && mine && matches!(m.grip, Some(Hold::Bumper(_)));
    let target = (idle && !film && !reads && !bumper).then(|| run.target(me)).flatten();
    sight.ring = if target.is_some() { (sight.ring + dt * 9.).min(1.) } else { (sight.ring - dt * 12.).max(0.) };
    let gun = run.shoots(me);
    // подсказки в мире не заходят на слоты
    let above = |p: Vec2| Vec2::new(p.x, p.y.min(size.y - 126.));
    let hop = action.filter(|_| !bumper).and_then(|(h, to)| {
        // с сиденья и с двери — только когда туда смотришь: водителю на дорогу ничего не вешаем
        let (p, seen) = project(scene.van.at(to), 60.);
        let near = ((p - size * 0.5) / size).abs().max_element() < 0.36;
        (matches!(h, crew::Hop::Cling(_) | crew::Hop::In(_) | crew::Hop::Rungs) || seen && near).then_some(above(p))
    });
    // заглох — ключ не поможет, пока не разгонят: стрелка у кормы показывает, куда толкать
    let ready = !run.van.on && run.van.fuel > 0. && run.van.lock <= 0. && run.van.heat < van::STALL;
    let stuck = ready && !run.shift.paid && !run.van.powered();
    let power = run.ware(me).filter(|w| {
        m.stand == Stand::Ground && stuck && (w == &Ware::Battery || w == &Ware::Wires && run.road.donor(run.van.terminals()))
    });
    let push = (idle && !film && stuck && !bumper && power.is_none()).then(|| {
        let (p, seen) = project(scene.van.at(push::bar(1) - Vec3::X * (0.2 + 0.12 * (t * 5.).sin())), 60.);
        // куда вперёд — по следу на асфальте; корма за кадром — в её сторону
        let way = |x: f32| project(scene.van.at(Vec3::new(x, 0., 0.)), -1e4).0;
        (above(p), if seen { way(-1.5) - way(-2.7) } else { p - size * 0.5 }.to_angle())
    });
    // на старте за рулём никого — ключ зовёт из кабины всех, но не сразу: вдруг и сами поняли
    let calls = m.stand == Stand::Seat(0) || run.starting() && run.driver().is_none() && run.t > 3. && run.need().is_none();
    // Водитель мог держать прицел на ключе весь разгон. В этом случае
    // вспыхиваем рядом с точкой, оставляя место для подсказки и хода руки.
    let aimed_key = target == Some(Hold::Key);
    let rolling = run.van.dead && run.van.speed() >= van::CATCH;
    let key = (idle && !run.shift.paid && !film && calls && ready && !stuck && (!aimed_key || rolling)).then(|| {
        above(if aimed_key { size * 0.5 + Vec2::new(57., -35.) } else { project(scene.van.at(crate::zhiguli_car::van::KEY), 46.).0 })
    });
    let need = (idle && !run.shift.paid && !film && m.stand != Stand::Seat(0) && !matches!(target, Some(Hold::Battery | Hold::Wire)))
        .then(|| power.map(|w| (w, push::TERMINALS)).or_else(|| run.need())).flatten()
        .or_else(|| {
            if !idle || !run.shift.paid || run.table.seated(me) { return None; }
            let k = run.blocked_bay()?;
            Some((Ware::Case(run.shift.order + 1, k as u8 + 1), casino::BAYS[k].extend(van::FLOOR + 0.34)))
        })
        .map(|(w, p)| (w, above(project(scene.van.at(p), 60.).0)));
    let stands = idle && !film && m.stand == Stand::Seat(0) && run.van.on && run.starting() && run.van.speed() < 0.5;
    sight.waits = if stands { sight.waits + dt } else { 0. };
    sight.name = sight.name.map(|t| t + dt).filter(|t| *t < 2.4);
    for (k, s) in sight.slots.iter_mut().enumerate() {
        s.1 = if s.0 != m.bag[k] { 1. } else { (s.1 - dt * 3.5).max(0.) };
        s.0 = m.bag[k];
    }
    sight.purse = (m.coins, if sight.purse.0 != m.coins { 1. } else { (sight.purse.1 - dt * 2.5).max(0.) });
    sight.stock = (run.mags, if sight.stock.0 != run.mags { 1. } else { (sight.stock.1 - dt * 2.5).max(0.) });
    // за рулём с пустыми карманами слоты только заслоняют приборы
    let slots = play && mine && sight.eyes && (m.stand != Stand::Seat(0) || m.knife || m.bag.iter().any(|s| s.is_some()));
    if play {
        sight.bars = (sight.bars - dt * 1.6).max(0.);
        sight.black = (sight.black - dt * 2.2).max(0.);
    }
    // дверь на весу и товарища просто держат, пальцы забивает другой; дверь на петлях и так видно
    let holds = braced || matches!(m.grip, Some(Hold::Fit(_))) && run.foot() > 1 || matches!(m.grip, Some(Hold::Handle(_) | Hold::Mate(_) | Hold::Panel(_) | Hold::Brace(_) | Hold::Heal(_) | Hold::Pump));
    // над лежачим — аптечка: есть чем поднять или нет
    let healing = target.or(m.grip.filter(|_| live && mine));
    let heals = matches!(healing, Some(Hold::Heal(_)));
    let poor = if let Some(Hold::Heal(j)) = healing {
        run.medkit(me).is_none() && !run.road.pharmacy(run.spot(j as usize))
    } else { m.coins == 0 };
    let crosses = if idle && !film && run.crew.iter().any(|c| c.on && c.down) { run.spots(me) } else { vec![] };
    let way = m.grip.map(|h| run.way_of(h)).filter(|_| live && mine && !holds);
    let work = match m.grip {
        // лежачий видит, как его поднимают
        _ if m.down => run.crew.iter().filter(|c| c.on && c.grip == Some(Hold::Heal(me as u8)) && c.work > 0.).map(|c| c.work).reduce(f32::max),
        Some(Hold::Jack(_) | Hold::Bar(_)) => Some(m.work),
        Some(Hold::Heal(_)) => Some(m.work).filter(|_| !poor),
        Some(Hold::Pump) => Some(m.work),
        None if m.wind > 0. => Some(m.wind),
        Some(Hold::Fit(_) | Hold::Pins(_)) => Some(run.pins),
        // откручивают или закручивают — полоска всегда растёт
        Some(Hold::Nuts(w)) => run.van.wheels.get(w as usize).map(|w| if w.tyre == Some(Tyre::Whole) { w.nuts } else { 1. - w.nuts }),
        Some(Hold::Bolts(k)) => run.things.get(k as usize).map(|t| 1. - t.bolts),
        Some(Hold::Key) => Some(run.van.key),
        Some(Hold::Glass) => Some(1. - run.van.glass),
        Some(Hold::Lamp(s)) => Some(1. - run.van.lamps[s as usize]),
        _ => None,
    }
    .filter(|_| live && mine);
    let vis = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for (h, mut node, mut show, mut turn, mut back, mut art, text) in &mut q {
        match h {
            Hud::Strip => {
                show.set_if_neq(vis(play));
                if let Some(tf) = &mut turn {
                    let j = sight.bump * sight.bump;
                    tf.translation = Val2::px((t * 70.).sin() * 5. * j, (t * 91.).cos() * 4. * j);
                    tf.scale = Vec2::splat(1. + 0.07 * j);
                }
            }
            Hud::Fill => {
                node.width = Val::Percent(health * 100.);
                if let Some(b) = &mut back {
                    let (a, z, u) = if health > 0.5 { (ui::T_GOLD, ui::T_MINT, health * 2. - 1.) } else { (ui::T_RED, ui::T_GOLD, health * 2.) };
                    // при смерти — мигает
                    let beat = if health < 0.2 { 0.75 + 0.25 * (t * 9.).sin() } else { 1. };
                    b.0 = a.mix(&z, u).with_alpha(beat);
                }
            }
            Hud::Lag => node.width = Val::Percent(sight.bar.y),
            Hud::Dot => {
                show.set_if_neq(vis(live && m.grip.is_none()));
            }
            Hud::Ring => {
                let k = smooth(sight.ring);
                show.set_if_neq(vis(k > 0. && live));
                if let (Some(tf), Some(a)) = (&mut turn, &mut art) {
                    tf.scale = Vec2::splat(0.35 + 0.65 * k);
                    a.color = ui::T_GOLD.with_alpha(k);
                }
            }
            Hud::Cue(n) => {
                show.set_if_neq(vis(target.is_some() && !matches!(target, Some(Hold::Desk(_))) && gun == (*n == 1) && sight.used[*n as usize] < LEARNED || live && reads && if *n == 0 { sight.pages.flips < 3 } else { sight.pages.flips >= 3 && sight.used[1] < LEARNED }));
            }
            Hud::Hop => {
                show.set_if_neq(vis(hop.is_some()));
                if let Some(p) = hop {
                    (node.left, node.top) = (Val::Px(p.x - 60.), Val::Px(p.y - 62. + 4. * (t * 5.).sin()));
                }
            }
            Hud::Bumper(held) => {
                show.set_if_neq(vis(if *held { braced } else { bumper }));
                node.left = Val::Px(size.x * 0.5 - 80.);
                node.top = Val::Px(size.y * 0.5 - 67. + 2. * (t * 5.).sin());
            }
            Hud::Key => {
                show.set_if_neq(vis(key.is_some()));
                if let Some(p) = key {
                    (node.left, node.top) = (Val::Px(p.x - 23.), Val::Px(p.y - 23.));
                    if let Some(tf) = &mut turn {
                        tf.scale = Vec2::splat(1. + 0.16 * (t * 5.).sin());
                    }
                }
            }
            Hud::Push => {
                show.set_if_neq(vis(push.is_some()));
                if let Some((p, a)) = push {
                    (node.left, node.top) = (Val::Px(p.x - 29.), Val::Px(p.y - 29.));
                    if let Some(tf) = &mut turn {
                        // значок смотрит вверх
                        tf.rotation = Rot2::radians(a + std::f32::consts::FRAC_PI_2);
                    }
                }
            }
            Hud::Need => {
                show.set_if_neq(vis(need.is_some()));
                if let Some((w, p)) = need {
                    (node.left, node.top) = (Val::Px(p.x - 32.), Val::Px(p.y - 32.));
                    if let Some(a) = &mut art {
                        a.image = sight.pics.of(w).0;
                    }
                    if let Some(tf) = &mut turn {
                        tf.scale = Vec2::splat(1. + 0.07 * (t * 5.).sin());
                    }
                }
            }
            Hud::Gas => {
                show.set_if_neq(vis(sight.waits > 2.5));
                if let Some(tf) = &mut turn {
                    tf.translation = Val2::px(0., 5. * (t * 5.).sin());
                }
            }
            Hud::Name => {
                show.set_if_neq(vis(sight.name.is_some()));
                if let (Some(u), Some(tf)) = (sight.name, &mut turn) {
                    // шлёпается вместе с хлопком мотора, дрожит на холостых и уходит вверх
                    let (slap, gone) = (smooth(u / 0.16), smooth((u - 1.95) / 0.45));
                    tf.scale = Vec2::splat((1.5 - 0.5 * slap) * (1. - gone));
                    tf.translation = Val2::px((t * 53.).sin() * 1.6, (t * 67.).sin() * 1.6 - 60. * gone);
                }
            }
            Hud::Slot(n) => {
                show.set_if_neq(vis(slots));
                let (k, held) = (*n as usize, m.item.is_some() && m.item == m.bag[*n as usize]);
                if let (Some(tf), Some(b)) = (&mut turn, &mut back) {
                    // то, что в лапах, — выше и светлее; подобрал — слот подпрыгивает
                    tf.translation = Val2::px(0., if held { -8. } else { 0. });
                    tf.scale = Vec2::splat(1. + 0.22 * smooth(sight.slots[k].1));
                    b.0 = if held { ui::T_GOLD.with_alpha(0.42) } else { ui::T_INK.with_alpha(0.5) };
                }
            }
            Hud::Pic(n) => {
                let ware = m.bag[*n as usize].map(|k| run.things[k as usize].ware);
                show.set_if_neq(vis(ware.is_some()));
                if let (Some(w), Some(a)) = (ware, &mut art) {
                    let (image, rect, wide) = sight.pics.of(w);
                    if a.image != image || a.rect != rect {
                        (a.image, a.rect) = (image, rect);
                    }
                    let h = (74. / wide).min(44.);
                    (node.width, node.height) = (Val::Px(h * wide), Val::Px(h));
                }
            }
            Hud::Level(n) => {
                let left = match m.bag[*n as usize].map(|k| run.things[k as usize].ware) {
                    Some(Ware::Can(x) | Ware::Water(x)) => Some(x),
                    _ => None,
                };
                show.set_if_neq(vis(left.is_some()));
                node.width = Val::Px(70. * left.unwrap_or(0.));
            }
            Hud::Count(n) => {
                if let Some(mut x) = text {
                    let k = m.bag[*n as usize];
                    let left = match k.map(|k| run.things[k as usize].ware) {
                        // в лапах считает рука, в слоте — сам ствол
                        Some(Ware::Gun(..)) if k == m.item && !m.knife => m.arms.left().to_string(),
                        Some(Ware::Gun(_, left)) => left.to_string(),
                        _ => String::new(),
                    };
                    if x.0 != left {
                        x.0 = left;
                    }
                }
            }
            Hud::Blade => {
                show.set_if_neq(vis(slots));
                if let (Some(tf), Some(b)) = (&mut turn, &mut back) {
                    tf.translation = Val2::px(0., if m.knife { -8. } else { 0. });
                    b.0 = if m.knife { ui::T_GOLD.with_alpha(0.42) } else { ui::T_INK.with_alpha(0.5) };
                }
            }
            Hud::Purse | Hud::Stock => {
                let (on, hop) = if matches!(h, Hud::Purse) { (slots, sight.purse.1) } else { (slots && run.mags > 0, sight.stock.1) };
                show.set_if_neq(vis(on));
                node.display = if on { Display::Flex } else { Display::None };
                if let (Some(tf), Some(b)) = (&mut turn, &mut back) {
                    let k = smooth(hop);
                    tf.scale = Vec2::splat(1. + 0.25 * k);
                    b.0 = ui::T_INK.mix(&ui::T_GOLD, k * 0.6).with_alpha(0.5);
                }
            }
            Hud::Coins => {
                if let Some(mut x) = text && x.0 != m.coins.to_string() {
                    x.0 = m.coins.to_string();
                }
            }
            Hud::Mags => {
                if let Some(mut x) = text && x.0 != run.mags.to_string() {
                    x.0 = run.mags.to_string();
                }
            }
            Hud::Price => {
                show.set_if_neq(vis(heals || matches!(target, Some(Hold::Slot(_)))));
                if let (Some(tf), Some(a)) = (&mut turn, &mut art) {
                    let image = if heals { &sight.pics.medkit } else { &sight.pics.faces[slots::COIN as usize] };
                    if a.image != *image {
                        a.image = image.clone();
                    }
                    // нечем платить или поднимать — картинка красная и мотает головой
                    a.color = if poor { ui::T_RED } else { ui::T_GOLD };
                    tf.translation = if poor { Val2::px((t * 11.).sin() * 5., 0.) } else { Val2::px(0., (t * 5.).sin() * 4.) };
                }
            }
            Hud::Edge => node.height = Val::Percent(9.5 * smooth(sight.bars)),
            Hud::Black => {
                if let Some(b) = &mut back {
                    b.0 = Color::BLACK.with_alpha(sight.black.clamp(0., 1.));
                }
            }
            Hud::Hint => {
                show.set_if_neq(vis(way.is_some() || work.is_some()));
            }
            Hud::Mouse(firm) => {
                show.set_if_neq(vis(way.is_some()));
                node.display = if *firm == m.firm { Display::Flex } else { Display::None };
                if let (Some(tf), Some(way)) = (&mut turn, way) {
                    // водит сам — картинка едва заметна и не мешает
                    let u = (t * 0.95).fract();
                    let p = match way {
                        folk::Way::Circle(d) => Vec2::new((t * 5.2).cos(), -(t * 5.2).sin() * d) * 19.,
                        folk::Way::Shuttle(d) => d * (t * 7.).sin() * 24.,
                        folk::Way::Stroke(d) => d * Vec2::new(1., -1.) * (smooth(u / 0.55) * 2. - 1.) * 26.,
                    };
                    tf.translation = Val2::px(p.x, p.y);
                    tf.scale = Vec2::splat(if m.works && sight.hand.length() > 0.5 { 0.8 } else { 1. });
                }
            }
            Hud::Work => {
                show.set_if_neq(vis(work.is_some()));
            }
            Hud::Done => node.width = Val::Percent(work.unwrap_or(0.).clamp(0., 1.) * 100.),
            Hud::Heal(i) => {
                let point = crosses.iter().find(|s| s.0 == Hold::Heal(*i as u8))
                    .filter(|s| s.1.distance(run.eye(me).0) <= 1.6)
                    .map(|s| project(scene.van.at(s.1), 18.)).filter(|p| p.1);
                show.set_if_neq(vis(point.is_some()));
                if let Some((p, _)) = point {
                    (node.left, node.top) = (Val::Px(p.x - 15.), Val::Px(p.y - 15.));
                    if let Some(a) = &mut art {
                        a.color = if run.medkit(me).is_some() || run.road.pharmacy(run.spot(*i)) { ui::T_MINT } else { ui::T_RED };
                    }
                }
            }
            Hud::Face(i) => {
                let need = run.crew.get(*i).is_some_and(|c| c.on && (c.down || run.astray(*i))) && *i != me && live;
                // рядом и так видно, кто лежит
                let at = puppets.iter().find(|p| p.0.player == run.crew.len() + i).filter(|p| need && p.1.translation.distance(sight.cam.translation) > 3. * METRE);
                show.set_if_neq(vis(at.is_some()));
                if let Some((_, p)) = at {
                    let (p, _) = project(p.translation + Vec3::Z * 22., 46.);
                    (node.left, node.top) = (Val::Px(p.x - 25.), Val::Px(p.y - 25.));
                    if let Some(tf) = &mut turn {
                        tf.scale = Vec2::splat(1. + 0.09 * (t * 6.).sin().max(0.));
                    }
                }
            }
            Hud::Talk(i) => {
                let loud = voice.as_ref().zip(roster.players[*i].slot).map_or(0., |(v, s)| v.level(s));
                let at = puppets.iter().find(|p| p.0.player == run.crew.len() + i).filter(|_| loud > 0.04 && *i != me && live);
                show.set_if_neq(vis(at.is_some()));
                if let Some((_, p)) = at {
                    let (p, seen) = project(p.translation + Vec3::Z * 24., 40.);
                    (node.left, node.top) = (Val::Px(p.x + if seen { 12. } else { -17. }), Val::Px(p.y - 34.));
                    if let Some(tf) = &mut turn {
                        tf.scale = Vec2::splat(0.7 + 0.6 * loud.min(1.));
                    }
                }
            }
            Hud::Hurt => {
                if let Some(a) = &mut art {
                    a.color = Color::srgba(0.85, 0.08, 0.04, (sight.hurt * 0.75).min(1.) * if m.down { 1. } else { 0.9 });
                }
            }
            Hud::Ammo => {
                show.set_if_neq(vis(live && run.armed(me) && !m.knife));
            }
            Hud::Empty => {
                node.display = if run.empty(me) { Display::Flex } else { Display::None };
            }
            Hud::Left => {
                if let Some(mut x) = text {
                    let s = m.arms.left().to_string();
                    if x.0 != s {
                        x.0 = s;
                    }
                }
            }
            Hud::Mag(n) => {
                show.set_if_neq(if run.weapon(me) == Some(Weapon::Pistol) && *n < run.mags { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Рядом слышно ясно, вдали и через закрытую дверь — хуже, а за бурей почти никак.
    #[test]
    fn voices_fade_with_distance_and_walls() {
        let loud = |far, wall, din| heard(far, wall, din).0;
        assert!(loud(1., 0., 0.) > 0.95 && loud(12., 0., 0.) < 0.5 && loud(61., 0., 0.) == 0.);
        assert!(loud(4., 1., 0.) < loud(4., 0., 0.) * 0.4 && heard(4., 1., 0.).1 == 1.);
        assert!(loud(12., 0., 1.) < loud(12., 0., 0.) * 0.6);
    }
}
