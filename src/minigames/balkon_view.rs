//! Картинка «Балкона»: двор в объёме, две камеры (с балкона и из-за спины бегуна), прицел мышью.
use super::*;
use crate::{
    art::{self, Art, ArtLoader, FOOT, Sheet},
    figure::{self, Act, Joint},
    flow::{AppState, Paused},
    minigames::on_screen,
    net::LocalInput,
    palette,
    settings::SettingsUi,
    space::{self, Cut, Shape, Sheet3d},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    input::mouse::MouseWheel,
    sprite::Anchor,
    window::{CursorOptions, PrimaryWindow},
};
use std::f32::consts::{FRAC_PI_2, PI};

/// Куда падают тени, на единицу высоты.
const SUN: Vec2 = Vec2::new(0.72, -0.55);
/// Фонари вплотную к забору: на дороге в них не упираются.
const LAMPS: [Vec2; 4] = [Vec2::new(-139., 110.), Vec2::new(139., 210.), Vec2::new(-139., 340.), Vec2::new(139., 40.)];
const WATER: Color = Color::srgb(0.62, 0.86, 1.);

/// Взгляд этого экрана: на игру не влияет.
#[derive(Resource, Clone, Default)]
struct Sight {
    aim: Vec2,
    /// Прицел у глаза.
    zoom: bool,
    near: f32,
    cursor: Option<Vec2>,
    /// Где камера сейчас: глаз, точка взгляда, угол.
    cam: Option<(Vec3, Vec3, f32)>,
    /// Насколько камера отъехала от бегуна, 0..1: у укрытия за спиной — ближе.
    arm: f32,
}

/// Объёмные чушпаны: сколько уже слеплено (по одному за кадр) и походка каждого.
#[derive(Resource, Clone, Default)]
struct Troupe {
    made: usize,
    gait: Vec<Gait>,
}
#[derive(Clone, Default)]
struct Gait {
    skin: Handle<Sheet3d>,
    bird: bool,
    wet: bool,
    yaw: Option<f32>,
    at: Vec2,
    path: f32,
    anim: Anim,
    t: f32,
}
/// Сустав чушпана: чей, какой, где ось.
#[derive(Component, Clone)]
struct Limb(usize, usize, Vec3);

/// Спрайты за бегуном: круг цвета игрока, тень, восклицание, капли.
#[derive(Component, Clone)]
struct Tag(usize, Part);
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Ring,
    Shadow,
    Danger,
    Drip(u8),
}
/// Куда смотрит стрелок: видно всем, кроме него.
#[derive(Component, Clone)]
struct Spot;
#[derive(Component, Clone)]
struct Gun;
/// Стрелка над подъездом.
#[derive(Component, Clone)]
struct Here;
/// Хвост струи.
#[derive(Component, Clone)]
struct Tail;
/// Брызги (растут и тают) и лужа.
#[derive(Component, Clone)]
struct Splash {
    life: f32,
    puddle: bool,
}
// экран стрелка и полоса двора
#[derive(Component, Clone)]
struct Scope;
#[derive(Component, Clone)]
struct Cross;
#[derive(Component, Clone)]
struct Face(usize);

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Sight>();
    r.res::<Troupe>();
    r.comp::<Limb>();
    r.comp::<Tag>();
    r.comp::<Spot>();
    r.comp::<Gun>();
    r.comp::<Here>();
    r.comp::<Tail>();
    r.comp::<Splash>();
    r.comp::<Scope>();
    r.comp::<Cross>();
    r.comp::<Face>();
}

pub(super) fn plugin(app: &mut App) {
    // в мире-тени (net::shadow) рисовать нечем
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        app.add_systems(Update, warm.run_if(in_state(AppState::Menu).and_then(bevy::time::common_conditions::once_after_delay(std::time::Duration::from_millis(1500)))));
    }
    app.add_systems(OnEnter(G), setup)
        .add_systems(OnExit(G), (space::leave, cleanup))
        .add_systems(PreUpdate, take_aim.after(crate::flow::read_input).run_if(on_screen(G)))
        .add_systems(EachFrame, (camera, stand, (sculpt, act).chain(), hold, fly, screen).chain().run_if(on_screen(G)));
}

/// Шейдер двора собираем в меню, а не на первой карточке правил (см. `luzha::warm`).
fn warm(mut commands: Commands, art: Res<Art>, mut meshes: ResMut<Assets<Mesh>>, mut sheets: ResMut<Assets<Sheet3d>>) {
    let mut dot = Shape::new(Vec2::ONE);
    dot.quad([Vec3::ZERO; 4], [0.; 4], Vec3::ONE);
    dot.spawn(&mut commands, &mut meshes, &mut sheets, art.soft_shadow.clone(), DespawnOnExit(AppState::Menu));
}

/// Чьими глазами смотрим; в автоигре «меня» нет — глазами первого.
fn eyes(roster: &Roster) -> usize {
    roster.me().unwrap_or(0)
}

fn cleanup(mut commands: Commands, mut cursors: Query<&mut CursorOptions>) {
    for mut c in &mut cursors {
        c.visible = true;
    }
    commands.remove_resource::<Arena>();
}

// ---------------------------------------------------------------- двор

/// Лист, перед (или силуэт «фанерки») и верх.
fn look(p: Prop) -> (usize, Cut, Option<Cut>) {
    match p {
        Prop::Container => (0, [402., 908., 748., 994.], Some([404., 851., 746., 905.])),
        Prop::Blocks => (0, [784., 901., 1136., 972.], Some([790., 916., 1130., 936.])),
        Prop::Kiosk => (0, [422., 160., 734., 283.], Some([416., 88., 742., 150.])),
        Prop::Garage => (0, [24., 186., 364., 280.], Some([40., 112., 350., 166.])),
        Prop::Bus => (0, [402., 440., 748., 526.], Some([408., 366., 744., 438.])),
        Prop::Crates => (0, [788., 626., 1136., 766.], None),
        Prop::Bins => (0, [30., 656., 357., 756.], Some([34., 616., 354., 654.])),
        Prop::Car => (0, [32., 452., 354., 536.], Some([32., 370., 354., 458.])),
        Prop::Tires => (0, [1160., 640., 1530., 750.], None),
        Prop::Carpet => (1, [804., 796., 1114., 1000.], None),
        Prop::Cabinet => (2, [1212., 798., 1460., 990.], Some([1206., 768., 1466., 796.])),
    }
}

/// Точка рисунка дома в мире.
const PX: f32 = 360. / 1536.;

/// Пятиэтажка с рисунка «Двойников»: первый этаж, дальше повторяется второй, через раз отражённый, сверху карниз.
/// `at` — середина низа.
fn house(s: &mut Shape, at: Vec2, thick: f32, yaw: f32, floors: usize, shade: f32) {
    let mut z = 0.;
    let mut layer = |cut: Cut, top| {
        let h = (cut[3] - cut[1]) * PX;
        s.block(at.extend(z), Vec3::new(360., thick, h), yaw, cut, top, shade);
        z += h;
    };
    layer([0., 229., 1536., 437.], None);
    for i in 1..floors {
        let (a, b) = if i % 2 == 0 { (1536., 0.) } else { (0., 1536.) };
        layer([a, 88., b, 229.], None);
    }
    layer([0., 22., 1536., 88.], Some([0., 31., 1536., 42.]));
}

/// Дерево: силуэт и ещё несколько крон крест-накрест, чтобы было круглым со всех сторон.
fn tree(s: &mut Shape, at: Vec2, h: f32, seed: f32, shade: f32) {
    let all = [1235., 800., 1450., 994.];
    let crown = [1238., 800., 1448., 946.];
    let turn = |yaw: f32, tip: f32, k: f32| (Quat::from_rotation_z(yaw) * Quat::from_rotation_x(tip), k);
    for i in 0..2 {
        let q = Quat::from_rotation_z(seed + i as f32 * FRAC_PI_2);
        let v = [(-0.55, 1.), (0.55, 1.), (0.55, 0.), (-0.55, 0.)].map(|(x, z)| at.extend(0.) + q * Vec3::new(x, 0., z) * h);
        s.quad(v, all, Vec3::splat(shade * 0.86));
    }
    for (i, (q, k)) in [turn(0.8, 0.35, 1.), turn(2.3, -0.4, 0.96), turn(3.9, 0.5, 1.04), turn(5.3, -0.3, 1.), turn(0.3, 1.2, 0.9)].into_iter().enumerate() {
        let q = Quat::from_rotation_z(seed) * q;
        let mid = at.extend(h * 0.62) + q * Vec3::new(0.05, 0.06, 0.02) * h;
        let v = [(-0.5, 0.37), (0.5, 0.37), (0.5, -0.37), (-0.5, -0.37)].map(|(x, z)| mid + q * Vec3::new(x, 0., z) * h * k);
        s.quad(v, crown, Vec3::splat(shade * (0.92 + i as f32 * 0.035)));
    }
}

/// Укрытие по-настоящему: габариты — как в правилах (`Prop::size`), форма — своя.
fn cover(s: &mut Shape, p: Prop, at: Vec2) {
    let size = p.size();
    let v = |x: f32, y: f32, z: f32| (at + Vec2::new(x, y)).extend(z);
    match p {
        // каждый ящик отдельно, глубина у всех разная
        Prop::Crates => {
            let k = size.x / 346.;
            for (i, c) in [[790., 668., 847., 752.], [848., 712., 909., 756.], [848., 629., 910., 711.], [912., 656., 962., 752.], [975., 713., 1026., 762.], [966., 657., 1018., 711.], [1022., 634., 1104., 752.], [1105., 679., 1134., 745.]].into_iter().enumerate() {
                let c: Cut = c;
                let (w, h) = ((c[2] - c[0]) * k, (c[3] - c[1]) * k);
                let low = if matches!(i, 2 | 5) { [44., 0., 0., 49.][i - 2] * k } else { 0. };
                let deep = size.y * [1., 0.94, 0.8, 0.9, 1., 0.76, 1., 0.7][i];
                s.block(v(((c[0] + c[2]) * 0.5 - 962.) * k, (i % 3) as f32 * 0.5 - 0.5, low), Vec3::new(w, deep, h), 0., c, Some(c), 1.);
            }
        }
        // двускатные крыши
        Prop::Garage => {
            for (x, w, c, roof) in [(-15.6, 34., [24., 186., 206., 280.], [30., 92., 128., 166.]), (17.4, 30., [212., 186., 364., 280.], [214., 96., 284., 166.])] {
                let (c, roof): (Cut, Cut) = (c, roof);
                let (h, top, d) = (21., size.z + 1.5, size.y * 0.5);
                s.block(v(x, 0., 0.), Vec3::new(w, size.y, h), 0., c, None, 1.);
                let gable = [c[0] + 20., c[1] + 4., c[2] - 20., c[1] + 26.];
                for y in [-d, d] {
                    let f = [v(x, y, top), v(x, y, top), v(x + w * 0.5, y, h), v(x - w * 0.5, y, h)];
                    s.quad(f, gable, Vec3::splat(0.95));
                }
                let (e, o) = (w * 0.5 + 1.4, d + 1.6);
                for (side, k) in [(-1., 1.12), (1., 0.9)] {
                    s.quad([v(x, -o, top + 0.5), v(x, o, top + 0.5), v(x + side * e, o, h - 0.9), v(x + side * e, -o, h - 0.9)], roof, Vec3::splat(k));
                }
            }
        }
        Prop::Kiosk => {
            s.block(v(0., 0., 0.), Vec3::new(size.x, size.y, size.z - 3.), 0., [422., 160., 734., 283.], None, 1.);
            s.block(v(0., 0., size.z - 3.), Vec3::new(size.x + 3., size.y + 2., 3.), 0., [416., 148., 742., 160.], Some([428., 90., 730., 148.]), 1.05);
            // козырёк над витриной с обеих сторон
            let c: Cut = [485., 166., 734., 208.];
            for side in [-1., 1.] {
                let (y, out) = (side * size.y * 0.5, side * (size.y * 0.5 + 6.5));
                let x = |k: f32| k * 28. * -side;
                s.quad([v(x(-0.6) + 0.4, y, 25.), v(x(1.) + 0.4, y, 25.), v(x(1.) + 0.4, out, 18.), v(x(-0.6) + 0.4, out, 18.)], c, Vec3::splat(1.12));
            }
        }
        // кузов, кабина с покатыми стёклами, колёса
        Prop::Car => {
            let (hx, hy) = (size.x * 0.5, size.y * 0.5);
            let side: Cut = [36., 484., 352., 520.];
            s.block(v(0., 0., 1.8), Vec3::new(size.x, size.y, 8.), 0., side, None, 1.);
            for (x0, x1, c) in [(-hx, -9.5, [38., 392., 118., 470.]), (17., hx, [286., 388., 350., 470.])] {
                let (y, z) = (hy, 9.8);
                s.quad([v(x0, y, z), v(x1, y, z), v(x1, -y, z), v(x0, -y, z)], c, Vec3::splat(1.1));
            }
            let (a, b, c, d) = (-11.5, 18.5, -4.5, 13.5);
            let (z0, z1, i) = (9.6, 16.4, hy - 2.4);
            s.quad([v(c, -i, z1), v(d, -i, z1), v(b, -hy, z0), v(a, -hy, z0)], [118., 456., 290., 488.], Vec3::splat(1.));
            s.quad([v(d, i, z1), v(c, i, z1), v(a, hy, z0), v(b, hy, z0)], [118., 456., 290., 488.], Vec3::splat(0.94));
            s.quad([v(c, i, z1), v(d, i, z1), v(d, -i, z1), v(c, -i, z1)], [150., 374., 258., 450.], Vec3::splat(1.14));
            let glass: Cut = [122., 392., 142., 462.];
            s.quad([v(c, i, z1), v(c, -i, z1), v(a, -hy, z0), v(a, hy, z0)], glass, Vec3::splat(1.1));
            s.quad([v(d, -i, z1), v(d, i, z1), v(b, hy, z0), v(b, -hy, z0)], glass, Vec3::splat(1.1));
            for x in [-17.5, 14.5] {
                for y in [-hy + 0.6, hy - 0.6] {
                    wheel(s, v(x, y, 3.7), 3.7, 2.2);
                }
            }
        }
        // вкопанные шины
        Prop::Tires => {
            for i in 0..5 {
                tyre(s, v((i as f32 - 2.) * 8.4, 0., 4.2), 8., 2.5);
            }
        }
        Prop::Bus => {
            s.block(v(0., 0., 1.4), Vec3::new(size.x, size.y, size.z - 2.8), 0., [402., 440., 748., 518.], None, 1.);
            // скруглённая крыша
            let (hx, hy, z) = (size.x * 0.5, size.y * 0.5, size.z - 1.4);
            let c: Cut = [412., 372., 740., 436.];
            s.quad([v(-hx + 1.6, hy - 2.4, z + 2.), v(hx - 1.6, hy - 2.4, z + 2.), v(hx - 1.6, -hy + 2.4, z + 2.), v(-hx + 1.6, -hy + 2.4, z + 2.)], c, Vec3::splat(1.14));
            let rim: Cut = [412., 424., 740., 440.];
            for k in [-1., 1.] {
                s.quad([v(-hx + 1.6, k * (hy - 2.4), z + 2.), v(hx - 1.6, k * (hy - 2.4), z + 2.), v(hx, k * hy, z), v(-hx, k * hy, z)], rim, Vec3::splat(1.05));
                s.quad([v(k * (hx - 1.6), -hy + 2.4, z + 2.), v(k * (hx - 1.6), hy - 2.4, z + 2.), v(k * hx, hy, z), v(k * hx, -hy, z)], rim, Vec3::splat(0.8));
            }
            for x in [-17., 20.5] {
                for y in [-hy + 0.4, hy - 0.4] {
                    wheel(s, v(x, y, 4.), 4., 2.2);
                }
            }
        }
        _ => {
            let (_, cut, top) = look(p);
            if top.is_some() {
                s.block(at.extend(0.), size, 0., cut, top, 1.);
            } else {
                s.board(at.extend(0.), size, 0., cut, 1.);
            }
        }
    }
}

/// Нарисованное укрытие для теста: треугольники и дырки в их рисунке.
#[cfg(test)]
pub(super) struct Drawn(Vec<([Vec3; 3], [Vec2; 3])>, Image);

#[cfg(test)]
impl Drawn {
    pub fn new(p: Prop, at: Vec2) -> Self {
        let mut s = Shape::new(Vec2::new(1536., 1024.));
        cover(&mut s, p, at);
        let file = ["zelenka-props.webp", "dvoyniki-props.webp", "dvoyniki-street.webp"][look(p).0];
        let kind = bevy::image::ImageType::Extension("webp");
        let img = Image::from_buffer(art::file(file), kind, default(), true, default(), bevy::asset::RenderAssetUsages::MAIN_WORLD).unwrap();
        Drawn(s.triangles(), img)
    }

    pub fn hit(&self, from: Vec3, dir: Vec3) -> bool {
        self.0.iter().any(|(v, uv)| {
            let (a, b) = (v[1] - v[0], v[2] - v[0]);
            let q = dir.cross(b);
            let det = a.dot(q);
            if det.abs() < 1e-9 {
                return false;
            }
            let t = from - v[0];
            let (x, r) = (t.dot(q) / det, t.cross(a));
            let y = dir.dot(r) / det;
            if x < 0. || y < 0. || x + y > 1. || b.dot(r) / det < 0. {
                return false;
            }
            let p = (uv[0] + (uv[1] - uv[0]) * x + (uv[2] - uv[0]) * y) * Vec2::new(1536., 1024.);
            self.1.get_color_at((p.x as u32).min(1535), (p.y as u32).min(1023)).is_ok_and(|c| c.alpha() > 0.5)
        })
    }

    /// Углы того, что стоит ниже пояса.
    pub fn foot(&self) -> (Vec2, Vec2) {
        let low = self.0.iter().filter(|t| t.0.iter().any(|p| p.z < 8.)).flat_map(|t| t.0).map(|p| p.truncate());
        low.fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(a, b), p| (a.min(p), b.max(p)))
    }
}

/// Колесо с диском, ось вдоль y.
fn wheel(s: &mut Shape, at: Vec3, r: f32, half: f32) {
    let c = Vec2::new(486.5, 519.);
    for k in 0..12 {
        let [a, b] = [k, k + 1].map(|k| Vec2::from_angle(k as f32 / 12. * 2. * PI));
        let p = |d: Vec2, y: f32| at + Vec3::new(d.x * r, y, d.y * r);
        for y in [-half * 0.5, half * 0.5] {
            s.tri([at + Vec3::Y * y, p(a, y), p(b, y)], [c, c + a * Vec2::new(19., -17.), c + b * Vec2::new(19., -17.)], 1.);
        }
        s.quad([p(a, -half * 0.5), p(b, -half * 0.5), p(b, half * 0.5), p(a, half * 0.5)], [484., 503., 489., 505.], Vec3::splat(0.6 + 0.3 * a.y.max(0.)));
    }
}

/// Шина стоймя, ось вдоль y: бублик, протектор — рисунок вкопанной шины.
fn tyre(s: &mut Shape, at: Vec3, r: f32, half: f32) {
    const N: usize = 18;
    // поперёк: внутренний край, бок, протектор, бок, внутренний край
    let ring = [(0.56, -0.7, 0.42), (0.72, -1., 0.95), (0.94, -0.8, 1.), (1., 0., 0.8), (0.94, 0.8, 1.), (0.72, 1., 0.95), (0.56, 0.7, 0.42), (0.56, -0.7, 0.42)];
    for k in 0..N {
        let [a, b] = [k, k + 1].map(|k| Vec2::from_angle(k as f32 / N as f32 * 2. * PI));
        // резина — с рисунка чёрных труб, внутри темно: шина вкопана
        let u = 1200. + (k % 5) as f32 * 16.;
        for y in [-half * 0.55, half * 0.55] {
            let p = |d: Vec2| at + Vec3::new(d.x * r * 0.6, y, d.y * r * 0.6);
            s.tri([at + Vec3::Y * y, p(a), p(b)], [Vec2::new(1300., 905.), Vec2::new(1306., 905.), Vec2::new(1306., 908.)], 0.42);
        }
        for w in ring.windows(2) {
            let p = |d: Vec2, q: (f32, f32, f32)| at + Vec3::new(d.x * r * q.0, q.1 * half, d.y * r * q.0);
            let light = (0.7 + 0.5 * a.y.max(0.)) * (w[0].2 + w[1].2) * 0.42;
            s.quad([p(a, w[0]), p(b, w[0]), p(b, w[1]), p(a, w[1])], [u, 878., u + 14., 890.], Vec3::splat(light));
        }
    }
}

/// Всё, что стоит, по листам: `zelenka-props`, `dvoyniki-props`, `dvoyniki-street`.
fn yard() -> [Shape; 3] {
    let mut s = [0; 3].map(|_| Shape::new(Vec2::new(1536., 1024.)));
    for (p, at) in COVERS {
        cover(&mut s[look(p).0], p, at);
    }
    let [props, park, street] = &mut s;
    house(street, Vec2::new(0., DEEP + 40.), 80., 0., 5, 1.);
    // балконы и козырьки вырезаны из того же рисунка и выдвинуты вперёд
    let mut out = |r: Cut, up: f32, thick: f32, ahead: f32, top: Cut| {
        let at = Vec3::new(((r[0] + r[2]) * 0.5 - 768.) * PX, DEEP - ahead, (437. - r[3]) * PX + up);
        street.block(at, Vec3::new((r[2] - r[0]) * PX, thick, (r[3] - r[1]) * PX), 0., r, Some(top), 1.);
    };
    let wall = [60., 233., 162., 266.];
    for x in [-512., 0., 512.] {
        for floor in 0..4 {
            let up = floor as f32 * 141. * PX;
            out([682. + x, 220., 854. + x, 229.], up, 15., 7.5, wall);
            out([682. + x, 158., 854. + x, 222.], up, 0.8, 14.6, [682., 158., 854., 164.]);
        }
        out([660. + x, 251., 875. + x, 270.], 0., 17., 8.5, wall);
    }
    // боковые перила — кусок передних
    for x in [-512., 0., 512.] {
        for (side, floor) in [683., 853.].into_iter().flat_map(|s| (0..4).map(move |f| (s, f))) {
            let at = Vec3::new((side + x - 768.) * PX, DEEP - 7.5, (215. + floor as f32 * 141.) * PX);
            street.block(at, Vec3::new(15., 0.8, 64. * PX), FRAC_PI_2, [682., 158., 746., 222.], Some([682., 158., 746., 164.]), 0.8);
        }
    }
    // двор замкнут: дом за спиной старта, дома по бокам, за ними — соседние кварталы, тающие в дымке
    house(street, Vec2::new(0., -250.), 60., PI, 5, 0.9);
    for side in [-1., 1.] {
        for y in [DEEP - 20., 40., -330.] {
            house(street, Vec2::new(side * 300., y), 60., -side * FRAC_PI_2, 5, if side < 0. { 0.8 } else { 0.92 });
        }
        house(street, Vec2::new(side * 385., DEEP + 170.), 70., 0., 9, 0.8);
        house(street, Vec2::new(side * 420., -420.), 70., PI, 9, 0.8);
        for (x, y, n) in [(560., 330., 9), (600., -60., 12), (150., DEEP + 420., 12), (560., DEEP + 480., 9), (170., -640., 12), (620., -600., 9)] {
            house(street, Vec2::new(side * x, y), 90., if x > 555. && y < 400. { -side * FRAC_PI_2 } else if y > 0. { 0. } else { PI }, n, 0.8);
        }
        for i in 0..13 {
            let at = Vec3::new(side * (HALF + 12.), -186. + i as f32 * 48., 0.);
            props.block(at, Vec3::new(48., 3., 21.), FRAC_PI_2, [18., 866., 368., 990.], Some([18., 866., 368., 876.]), 1.);
        }
        // между забором и домом: кусты, гаражи, будки
        for (i, y) in [-150., -60., 44., 140., 236., 330., 408.].into_iter().enumerate() {
            tree(park, Vec2::new(side * (182. + (i * 37 % 23) as f32), y + side * 14.), 74. + (i * 29 % 24) as f32, i as f32 * 1.3 + side, 1.);
        }
        for y in [0., 96., 290., 372.] {
            props.board(Vec3::new(side * 168., y, 0.), Vec3::new(52., 6., 21.), FRAC_PI_2, [396., 612., 756., 764.], 1.05);
        }
        // под окнами подъезда
        props.board(Vec3::new(side * 98., DEEP - 12., 0.), Vec3::new(44., 6., 17.), 0., [396., 612., 756., 764.], 1.05);
        street.board(Vec3::new(side * 40., DEEP - 9., 0.), Vec3::new(20., 4., 11.), 0., [418., 514., 732., 694.], 1.05);
    }
    props.block(Vec3::new(-206., 190., 0.), Vec3::new(60., 36., 34.), FRAC_PI_2, [792., 150., 1130., 286.], Some([800., 90., 1120., 146.]), 1.);
    props.block(Vec3::new(212., 66., 0.), Vec3::new(62., 36., 32.), -FRAC_PI_2, [1184., 158., 1514., 288.], Some([1200., 86., 1500., 150.]), 1.);
    for at in LAMPS {
        // столб у забора, плафон над двором
        let cut = if at.x < 0. { [144., 452., 258., 722.] } else { [258., 452., 144., 722.] };
        street.board(at.extend(0.), Vec3::new(24., 1.4, 58.), 0., cut, 1.1);
    }
    // детская площадка за стартом
    for (x, y, w, h, yaw, c) in [(-92., -120., 60., 42., 0.4, [48., 16., 336., 246.]), (92., -116., 60., 40., -0.3, [418., 28., 744., 244.]), (-36., -160., 40., 34., 0.1, [830., 14., 1086., 246.]), (44., -158., 40., 31., -0.1, [1198., 34., 1460., 246.])] {
        park.board(Vec3::new(x, y, 0.), Vec3::new(w, 2., h), yaw, c, 1.1);
    }
    street.board(Vec3::new(0., -104., 0.), Vec3::new(46., 5., 26.), 0., [418., 514., 732., 694.], 1.1);
    for x in [-128., 128.] {
        tree(park, Vec2::new(x, -150.), 84., x, 1.);
    }
    s
}

/// Земля вокруг асфальта: газоны, плитка у подъезда, бордюры. Лист `dvoyniki-ground`: трава, плитка.
fn lawns() -> Shape {
    let mut s = Shape::new(Vec2::new(1536., 1024.));
    let mut lay = |x: (f32, f32), y: (f32, f32), z: f32, cut: Cut, tile: Vec2, shade: f32| {
        let n = Vec2::new((x.1 - x.0) / tile.x, (y.1 - y.0) / tile.y).ceil();
        for (i, j) in (0..n.x as i32).flat_map(|i| (0..n.y as i32).map(move |j| (i, j))) {
            let (a, b) = (x.0 + i as f32 * tile.x, y.0 + j as f32 * tile.y);
            let (c, d) = ((a + tile.x).min(x.1), (b + tile.y).min(y.1));
            // соседние плитки отражены, поэтому швов нет
            let (mut l, mut r) = (cut[0], cut[0] + (cut[2] - cut[0]) * (c - a) / tile.x);
            let (mut t, mut w) = (cut[1], cut[1] + (cut[3] - cut[1]) * (d - b) / tile.y);
            if i % 2 == 1 {
                (l, r) = (cut[2] - (l - cut[0]), cut[2] - (r - cut[0]));
            }
            if j % 2 == 1 {
                (t, w) = (cut[3] - (t - cut[1]), cut[3] - (w - cut[1]));
            }
            s.quad([Vec3::new(a, d, z), Vec3::new(c, d, z), Vec3::new(c, b, z), Vec3::new(a, b, z)], [l, w, r, t], Vec3::splat(shade));
        }
    };
    let grass = [776., 8., 1528., 504.];
    let slabs = [2., 514., 766., 1022.];
    let tile = Vec2::new(150., 100.);
    lay((-1100., -HALF - 10.), (-1000., DEEP + 1000.), 0.1, grass, tile, 1.75);
    lay((HALF + 10., 1100.), (-1000., DEEP + 1000.), 0.1, grass, tile, 1.75);
    lay((-HALF - 10., HALF + 10.), (-1000., -60.), 0.1, grass, tile, 1.75);
    lay((-HALF - 10., HALF + 10.), (DEEP - 24., DEEP + 4.), 0.12, slabs, Vec2::new(120., 80.), 1.45);
    lay((-HALF - 10., HALF + 10.), (-60., -46.), 0.12, slabs, Vec2::new(120., 80.), 1.35);
    // бордюры
    let kerb = [100., 580., 130., 600.];
    for (y, k) in [(DEEP - 24.6, 1.), (-45.4, 1.), (-60.6, 1.)] {
        for i in 0..20 {
            s.block(Vec3::new(-142.5 + i as f32 * 15., y, 0.), Vec3::new(14.7, 1.3, 1.), 0., kerb, Some(kerb), 1.75 * k);
        }
    }
    s
}

/// Водяной пистолет в объёме: выкройка и краска — рисунок с листа `garden`, где ствол задран на 14°.
/// Единица — точка листа; нос смотрит в −z, верх — y.
fn gun() -> Shape {
    let mut s = Shape::new(Vec2::new(960., 720.));
    let draw = |p: Vec2| Vec2::new(120. + p.x * 0.97 - p.y * 0.242, 560. - p.x * 0.242 - p.y * 0.97);
    let v = |list: &[(f32, f32)]| list.iter().map(|&p| Vec2::from(p)).collect::<Vec<_>>();
    // бак: у рисунка по краю тушь, поэтому краску берём чуть ближе к середине
    let mid = Vec2::new(-22., 11.5);
    let tank: Vec<Vec2> = (0..=16).map(|i| -FRAC_PI_2 + PI * i as f32 / 16.).map(|a| Vec2::new(mid.x + a.sin().signum() * 56. + a.sin() * 28., (a.cos() * 28.).max(0.5))).collect();
    s.lathe(mid.y, &tank, 3., |p| draw(mid + (p - mid) * Vec2::new(0.94, 0.76) - Vec2::Y * 2.));
    s.lathe(mid.y, &v(&[(-42., 27.), (-42., 31.), (-19., 31.), (-19., 27.)]), 2.5, |p| draw(Vec2::new(-27., (p.y - 19.) * 0.68 + 19.)));
    s.slab(&v(&[(-43., -8.), (-11., -8.), (-11., -20.), (-43., -20.)]), 11., 2.5, |p| draw(Vec2::new(p.x.clamp(-38., -16.), -15.)));
    // корпус, рукоять, скоба, курок
    s.slab(&v(&[(-94., -26.), (-84., -17.), (58., -16.), (58., -38.), (28., -45.), (-88., -48.), (-94., -42.)]), 14., 3., |p| draw(p * Vec2::new(0.97, 1.)));
    s.slab(&v(&[(-73., -44.), (-36., -44.), (-57., -107.), (-95., -101.)]), 11., 3., draw);
    s.slab(&v(&[(-44., -75.), (6., -75.), (12., -81.), (-44., -82.)]), 4., 2.5, |p| draw(Vec2::new(p.x * 0.2 - 62., -43.)));
    s.slab(&v(&[(6., -80.), (14., -77.), (20., -44.), (12., -44.)]), 4., 2.5, |p| draw(Vec2::new(p.x * 0.2 - 62., -43.)));
    s.slab(&v(&[(-18., -46.), (-6., -46.), (-7., -70.), (-14., -68.)]), 3., 2., |_| draw(Vec2::new(-11., -54.)));
    // сопло: два кольца, носик и тёмная дырка
    let brass = |p: Vec2| draw(Vec2::new(77., -23. + (p.y + 25.) * 0.7));
    s.lathe(-26., &v(&[(56., 12.), (56., 14.), (66., 14.), (66., 12.)]), 2.5, brass);
    s.lathe(-26., &v(&[(68., 9.), (68., 18.), (82., 18.), (84., 9.)]), 2.5, brass);
    s.lathe(-26., &v(&[(80., 10.), (104., 7.5), (106., 6.)]), 2.5, brass);
    s.lathe(-26., &v(&[(105., 3.5), (106.6, 3.5)]), 0.1, |_| draw(Vec2::new(73., -9.)));
    s
}

/// Половина и середина света на асфальте.
const LIGHT: (Vec2, Vec2) = (Vec2::new(220., 260.), Vec2::new(0., 220.));

/// Тени предметов и пятна фонарей одной картинкой: лежит на асфальте.
fn light() -> Image {
    let (w, h) = (220, 260);
    let glows = [-120., 0., 120.].map(|x| (Vec2::new(x, DEEP - 28.), 0.5)).into_iter().chain(LAMPS.map(|l| (l + Vec2::new(-6. * l.x.signum(), -4.), 0.42))).chain([(Vec2::new(100., 286.), 0.35)]);
    let glows: Vec<_> = glows.collect();
    let mut data = Vec::with_capacity(w * h * 4);
    for j in 0..h {
        for i in 0..w {
            let p = LIGHT.1 + LIGHT.0 * Vec2::new((i as f32 + 0.5) / w as f32 * 2. - 1., 1. - (j as f32 + 0.5) / h as f32 * 2.);
            // в тени, если на пути к солнцу предмет
            let dark = COVERS.iter().any(|(c, at)| {
                let s = c.size();
                (0..=8).any(|k| {
                    let q = (p - SUN * s.z * k as f32 / 8. - at).abs();
                    q.x < s.x * 0.5 && q.y < s.y * 0.5
                })
            });
            let warm = glows.iter().map(|(g, a)| a * (1. - p.distance(*g) / 40.).max(0.).powi(2)).sum::<f32>().min(0.6);
            let shade = if dark { 0.45 } else { 0. };
            let a = shade + warm * (1. - shade);
            let c = if a > 0. { warm / a } else { 0. };
            data.extend([(255. * c) as u8, (158. * c) as u8, (51. * c) as u8, (a * 255.) as u8]);
        }
    }
    let mut img = art::rgba_image(w as u32, h as u32, data);
    img.sampler = bevy::image::ImageSampler::linear();
    img
}

/// Кружок `n`×`n`: прозрачность по расстоянию от середины (1 — у края) и по осям.
fn stamp(images: &mut Assets<Image>, w: usize, h: usize, rgb: u8, f: impl Fn(Vec2) -> f32) -> Handle<Image> {
    let half = Vec2::new(w as f32, h as f32) * 0.5;
    let data = (0..w * h)
        .flat_map(|k| {
            let p = (Vec2::new((k % w) as f32 + 0.5, (k / w) as f32 + 0.5) - half) / half.y;
            [rgb, rgb, rgb, (f(p).clamp(0., 1.) * 255.) as u8]
        })
        .collect();
    let mut img = art::rgba_image(w as u32, h as u32, data);
    img.sampler = bevy::image::ImageSampler::linear();
    images.add(img)
}

fn sprite(image: &Handle<Image>, size: Vec2, color: Color) -> Sprite {
    Sprite { image: image.clone(), custom_size: Some(size), color, ..default() }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn setup(
    mut commands: Commands,
    roster: Res<Roster>,
    art: Res<Art>,
    arena: Option<Res<Arena>>,
    mut ld: ResMut<ArtLoader>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut sheets: ResMut<Assets<Sheet3d>>,
    mut cams: Query<(Entity, &mut Projection), With<Camera2d>>,
    mut arrow: Query<&mut Visibility, With<YouArrow>>,
    mut hud: ResMut<crate::flow::HudLine>,
) {
    let Some(arena) = arena else { return };
    hud.0.clear();
    space::enter(&mut commands, &mut cams);
    for mut v in &mut arrow {
        *v = Visibility::Hidden;
    }
    commands.insert_resource(Sight::default());
    commands.insert_resource(Troupe { made: 0, gait: vec![Gait::default(); roster.len()] });
    let scope = DespawnOnExit(G);
    for (shape, file) in yard().into_iter().zip(["zelenka-props.webp", "dvoyniki-props.webp", "dvoyniki-street.webp"]) {
        shape.spawn(&mut commands, &mut meshes, &mut sheets, ld.load(file, true), scope.clone());
    }
    // асфальт плиткой, через одну отражён; за ним небо
    let mut ground = Shape::new(Vec2::ONE);
    let tile = Vec2::new(280., 210.);
    for (i, j) in (-3..=3).flat_map(|i| (-2..=4).map(move |j| (i, j))) {
        let c = tile * Vec2::new(i as f32, j as f32);
        let (x, y) = (if i % 2 == 0 { 1. } else { -1. }, if j % 2 == 0 { 1. } else { -1. });
        let v = [(-x, y), (x, y), (x, -y), (-x, -y)].map(|(a, b)| (c + tile * 0.5 * Vec2::new(a, b)).extend(0.));
        ground.quad(v, [0., 0., 1., 1.], Vec3::new(1.5, 1.42, 1.3));
    }
    ground.sky();
    lawns().spawn(&mut commands, &mut meshes, &mut sheets, ld.load("dvoyniki-ground.webp", true), scope.clone());
    ground.spawn(&mut commands, &mut meshes, &mut sheets, ld.load("zelenka-asphalt.webp", true), scope.clone());
    commands.spawn((sprite(&images.add(light()), LIGHT.0 * 2., Color::WHITE), Transform::from_translation(LIGHT.1.extend(0.2)), scope.clone()));

    let dot = stamp(&mut images, 64, 64, 255, |p| (1. - p.length()).max(0.).powf(0.7));
    let mark = stamp(&mut images, 128, 128, 255, |p| {
        let (r, a) = (p.length(), p.abs());
        let ring = 1. - ((r - 0.62).abs() - 0.05) * 30.;
        let ticks = if a.min_element() < 0.05 && r > 0.45 && r < 0.95 { 1. } else { 0. };
        ring.max(ticks)
    });
    let runners = roster.len() - 1;
    let gap = 34f32.min(260. / (runners.max(2) - 1) as f32);
    let me = Some(eyes(&roster));
    for i in roster.ids() {
        let shooter = i == arena.shooter;
        let k = i - (i > arena.shooter) as usize;
        let at = if shooter { NEST } else { Vec3::new((k as f32 - (runners as f32 - 1.) * 0.5) * gap, 2. + (k % 2) as f32 * 9., 0.) };
        let e = spawn_critter(&mut commands, &art, &roster, i, at.truncate());
        commands.entity(e).queue(flat_off);
        commands.entity(e).remove::<YSort>().insert((Body { out: shooter, ..Body::new(i) }, Transform::from_translation(at), scope.clone()));
        add_stun_stars(&mut commands, &art, e);
        let color = roster.players[i].color;
        if shooter {
            continue;
        }
        let mine = me == Some(i);
        let ring = Vec2::splat(1.) * if mine { 19.5 } else { 14.5 };
        let hidden = || (Transform::default(), Visibility::Hidden, scope.clone());
        commands.spawn((Tag(i, Part::Ring), sprite(&art.ring_hd, ring, color.with_alpha(if mine { 1. } else { 0.75 })), hidden()));
        let shadow = Sprite { color: Color::BLACK.with_alpha(0.42), custom_size: Some(Vec2::new(art::CELL, art::CELL * 0.8)), ..art.chushpan(roster.players[i].character, 0) };
        commands.spawn((Tag(i, Part::Shadow), shadow, FOOT, hidden()));
        for k in 0..3 {
            commands.spawn((Tag(i, Part::Drip(k)), sprite(&dot, Vec2::splat(1.9), WATER), hidden()));
        }
        if mine {
            commands.spawn((Tag(i, Part::Danger), art.prop(Sheet::Signals, 7, 10.), hidden()));
        }
    }
    gun().spawn(&mut commands, &mut meshes, &mut sheets, art.props[Sheet::Garden as usize].clone(), (Gun, scope.clone()));
    commands.spawn((Here, art.prop(Sheet::Signals, 8, 14.), Transform::default(), scope.clone()));
    if me != Some(arena.shooter) {
        commands.spawn((Spot, sprite(&mark, Vec2::splat(15.), Color::srgb(1., 0.3, 0.14)), Transform::default(), Visibility::Hidden, scope.clone()));
    } else {
        // труба прицела: круг, вокруг темно; картинка вчетверо шире высоты — закрывает и узкое окно, и широкое
        let tube = stamp(&mut images, 1440, 360, 8, |p| {
            let line = if p.abs().min_element() < 0.004 && p.length() > 0.12 { 0.75 } else { 0. };
            ((p.length() - 0.84) * 60.).max(line)
        });
        let full = || Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
        let wide = Node { position_type: PositionType::Absolute, left: Val::Percent(50.), margin: UiRect::left(Val::Vh(-200.)), width: Val::Vh(400.), height: Val::Vh(100.), ..default() };
        commands.spawn((Scope, ImageNode::new(tube), wide, ZIndex(-2), Visibility::Hidden, scope.clone()));
        commands.spawn((full(), ZIndex(-1), scope.clone())).with_child((Cross, ImageNode::new(mark.clone()), Node::default()));
    }
    // двор сверху одной полосой: слева старт, справа подъезд, морды — кто где
    let bar = Node { position_type: PositionType::Absolute, top: Val::Px(86.), width: Val::Percent(100.), justify_content: JustifyContent::Center, ..default() };
    commands.spawn((bar, scope)).with_children(|c| {
        c.spawn((Node { width: Val::Px(460.), height: Val::Px(8.), border: UiRect::all(Val::Px(2.)), ..default() }, BorderColor::all(palette::INK), BackgroundColor(palette::CREAM.with_alpha(0.55)))).with_children(|c| {
            for i in roster.ids().filter(|&i| i != arena.shooter) {
                let size = if me == Some(i) { 42. } else { 30. };
                let node = Node { position_type: PositionType::Absolute, top: Val::Px(2. - size * 0.5), width: Val::Px(size), height: Val::Px(size), margin: UiRect::left(Val::Px(-size * 0.5)), border: UiRect::all(Val::Px(3.)), border_radius: BorderRadius::MAX, ..default() };
                c.spawn((Face(i), art.face(roster.players[i].character), node, BorderColor::all(roster.players[i].color), ZIndex((me == Some(i)) as i32)));
            }
        });
    });
}

/// Вылетела вода. Поворот — для своего выстрела, нарисованного раньше сервера: он виден только со спины.
pub(super) fn jet(commands: &mut Commands, art: &Art, jet: Jet, who: usize) {
    let tf = Transform::from_translation(EYE + jet.dir * 9.).looking_to(jet.dir, Vec3::Z);
    commands.spawn((jet, Shot(who), sprite(&art.soft_shadow, Vec2::splat(9.), WATER), tf, DespawnOnExit(G))).with_child((
        Tail,
        sprite(&art.soft_shadow, Vec2::new(62., 6.), WATER),
        Anchor(Vec2::new(0.4, 0.)),
        Transform::default(),
    ));
}

pub(super) fn splash(commands: &mut Commands, art: &Art, at: Vec3, ground: bool) {
    let fx = |life, puddle| (Particle { vel: Vec2::ZERO, life, gravity: 0. }, Splash { life, puddle });
    commands.spawn((fx(0.42, false), art.prop(Sheet::Fx, 1, 11.), Transform::from_translation(at + Vec3::Z * 2.5), DespawnOnExit(G)));
    if ground {
        // лужа нарисована сбоку, а здесь лежит на асфальте
        let puddle = Sprite { custom_size: Some(Vec2::new(24., 56.)), ..art.prop(Sheet::Fx, 8, 24.) };
        commands.spawn((fx(5., true), puddle, Transform::from_translation(at.truncate().extend(0.3)), DespawnOnExit(G)));
    }
}

/// Кадры, взгляд и мокрая шерсть. На экране стрелка право и лево наоборот: он смотрит навстречу.
pub(super) fn display(clock: Res<RoundClock>, arena: Res<Arena>, roster: Res<Roster>, mut critters: Query<&mut Critter>) {
    let back = eyes(&roster) == arena.shooter;
    let now = clock.elapsed;
    for mut c in &mut critters {
        let Some(r) = arena.players.get(c.player) else { continue };
        if c.player == arena.shooter {
            c.facing_left = aim_dir(arena.aim).x < 0.;
            if !arena.end.over() {
                c.anim = if arena.load > arena.reload - 0.25 { Anim::Carry } else { Anim::Idle };
            }
            continue;
        }
        if r.vel.x.abs() > 4. {
            c.facing_left = (r.vel.x < 0.) != back;
        }
        if r.gone(now) {
            c.anim = Anim::Hidden;
        }
    }
}

// ---------------------------------------------------------------- прицел

/// Мышь, стрелки и стик ведут прицел. Дальше он едет как обычное нажатие, в том числе по сети.
#[allow(clippy::too_many_arguments)]
fn take_aim(
    arena: Option<Res<Arena>>,
    roster: Res<Roster>,
    state: Res<State<AppState>>,
    (paused, settings): (Res<Paused>, Res<SettingsUi>),
    time: Res<Time<Real>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut local: ResMut<LocalInput>,
    mut sight: ResMut<Sight>,
) {
    let Some(arena) = arena else { return };
    let mine = Some(eyes(&roster)).filter(|&i| i == arena.shooter);
    let on = mine.is_some_and(|i| !roster.players[i].is_bot) && *state.get() == AppState::MiniGame && !paused.0 && !settings.open && !arena.end.over();
    let window = windows.single_mut().ok();
    let mut cursor = None;
    if let Some((w, mut c)) = window {
        // курсор прячем: прицел всегда посередине экрана
        if c.visible == on {
            c.visible = !on;
        }
        cursor = w.cursor_position().map(|p| p / w.size());
    }
    let roll: f32 = wheel.read().map(|w| w.y).sum();
    if !on {
        // бот вместо меня (автоигра): смотрим его глазами
        if mine.is_some_and(|i| roster.players[i].is_bot) {
            sight.aim = arena.aim;
        }
        return;
    }
    if let Some(p) = cursor
        && sight.cursor != cursor
    {
        sight.aim = Vec2::new(p.x * 2. - 1., 1. - p.y * 2.);
        sight.cursor = cursor;
    }
    let rate = if sight.zoom { 0.35 } else { 1.1 };
    sight.aim = (sight.aim + local.it.mv * rate * time.delta_secs()).clamp(Vec2::NEG_ONE, Vec2::ONE);
    if local.it.alt || mouse.just_pressed(MouseButton::Right) {
        sight.zoom = !sight.zoom;
    }
    if roll != 0. {
        sight.zoom = roll > 0.;
    }
    local.moved = Vec2::ZERO;
    let it = &mut local.it;
    (it.mv, it.alt, it.aim) = (Vec2::ZERO, false, sight.aim);
    it.action |= mouse.just_pressed(MouseButton::Left);
    it.action_held |= mouse.pressed(MouseButton::Left);
}

// ---------------------------------------------------------------- каждый кадр

/// За кем камера: свой, а когда он выбыл или дома — кто впереди.
fn follow(arena: &Arena, me: usize, now: f32, at: &[(usize, Vec2)]) -> Option<Vec2> {
    let place = |i: usize| at.iter().find(|x| x.0 == i).map(|x| x.1);
    if !arena.players[me].gone(now) {
        return place(me);
    }
    let live = at.iter().filter(|x| x.0 != arena.shooter && !arena.players[x.0].done());
    live.max_by(|a, b| a.1.y.total_cmp(&b.1.y)).map(|x| x.1)
}

#[allow(clippy::too_many_arguments)]
fn camera(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    arena: Res<Arena>,
    effects: Res<Effects>,
    mut sight: ResMut<Sight>,
    critters: Query<(&Critter, &Transform), Without<Camera2d>>,
    mut cams: Query<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let Ok((mut tf, mut lens)) = cams.single_mut() else { return };
    let dt = time.delta_secs();
    let ease = |rate: f32| 1. - (-rate * dt).exp();
    let me = eyes(&roster);
    let (goal, k) = if me == arena.shooter {
        let zoom = sight.zoom as u8 as f32;
        sight.near += (zoom - sight.near) * ease(14.);
        // подлянки: ведро путает стороны, оглушённый не шевелится
        let bucket = effects.0.get(me).is_some_and(|e| e.bucket > 0.);
        let aim = if effects.stunned(me) { arena.aim } else if bucket { -sight.aim } else { sight.aim };
        ((EYE, EYE + aim_dir(aim) * 100., 0.98 + (0.27 - 0.98) * sight.near), 1.)
    } else {
        let at: Vec<(usize, Vec2)> = critters.iter().filter(|c| c.0.player < arena.players.len()).map(|(c, t)| (c.player, t.translation.truncate())).collect();
        let Some(p) = follow(&arena, me, clock.elapsed, &at) else { return };
        // из-за правого плеча и строго вдоль двора: W на экране — прямо вперёд
        let x = (p.x + 11.).clamp(-HALF - 4., HALF + 4.);
        let head = p.extend(17.);
        let arm = Vec3::new(x, p.y - 54., 31.) - head;
        let (long, dir) = (arm.length(), arm.normalize());
        // укрытие за спиной: камера подъезжает сразу, отъезжает не спеша
        let free = (ray(head, dir, long + 4.).0 - 4.).clamp(20., long) / long;
        if sight.cam.is_none() {
            sight.arm = free;
        }
        sight.arm += (free - sight.arm) * ease(if free < sight.arm { 14. } else { 2.5 });
        // и чем ближе, тем выше: иначе бегун уходит под нижний край
        let close = 1. - sight.arm;
        let eye = head + arm * sight.arm + Vec3::Z * close * 34.;
        // у дома взгляд поднимается, чтобы стрелок не ушёл за край экрана
        let up = ((p.y - 220.) / (DEEP - 220.)).clamp(0., 1.);
        ((eye, Vec3::new(eye.x, p.y + 60. - close * 44., 12. + up * up * 9. * sight.arm - close * 10.), 0.96), ease(16.))
    };
    let (eye, to, fov) = sight.cam.map_or(goal, |c| (c.0.lerp(goal.0, k), c.1.lerp(goal.1, k), c.2 + (goal.2 - c.2) * k));
    sight.cam = Some((eye, to, fov));
    *tf = Transform::from_translation(eye).looking_at(to, Vec3::Z);
    space::set_fov(&mut lens, fov);
    if let Projection::Perspective(p) = &mut *lens {
        p.near = if me == arena.shooter { 1.5 } else { 4. };
    }
}

/// Рисунок чушпана не нужен: вместо него фигура. Остаются звёздочки, дуга толчка и сам кадр — по нему падает тень.
fn flat_off(mut e: EntityWorldMut) {
    let kids: Vec<Entity> = e.get::<Children>().map(|c| c.iter().collect()).unwrap_or_default();
    e.world_scope(|w| {
        for k in kids {
            if w.get::<CritterBody>(k).is_some() {
                w.entity_mut(k).insert(Visibility::Hidden);
            } else if w.get::<ShoveArc>(k).is_none() {
                w.despawn(k);
            }
        }
    });
}

/// Лепим по одному чушпану за кадр: все сразу — заметная запинка в браузере.
fn sculpt(mut commands: Commands, roster: Res<Roster>, mut troupe: ResMut<Troupe>, mut meshes: ResMut<Assets<Mesh>>, mut sheets: ResMut<Assets<Sheet3d>>, mut images: ResMut<Assets<Image>>) {
    let i = troupe.made;
    if i >= troupe.gait.len() {
        return;
    }
    troupe.made += 1;
    let f = figure::build(roster.players[i].character, roster.players[i].hat);
    let skin = sheets.add(Sheet3d { image: images.add(f.paint), tint: LinearRgba::WHITE });
    for (j, pivot, mesh) in f.parts {
        commands.spawn((Limb(i, j, pivot), Mesh2d(meshes.add(mesh)), MeshMaterial2d(skin.clone()), NoFrustumCulling, Transform::default(), Visibility::Hidden, DespawnOnExit(G)));
    }
    (troupe.gait[i].skin, troupe.gait[i].bird) = (skin, f.bird);
}

/// Походка: куда повёрнут, как переставляет лапы.
fn act(
    time: Res<Time>,
    roster: Res<Roster>,
    arena: Res<Arena>,
    effects: Res<Effects>,
    mut troupe: ResMut<Troupe>,
    mut sheets: ResMut<Assets<Sheet3d>>,
    cams: Query<&Transform, With<Camera2d>>,
    critters: Query<(&Critter, &Transform), Without<Camera2d>>,
    mut limbs: Query<(&Limb, &mut Transform, &mut Visibility), (Without<Critter>, Without<Camera2d>)>,
) {
    let Ok(cam) = cams.single() else { return };
    let dt = time.delta_secs();
    let mut poses = vec![None; troupe.gait.len()];
    for (c, tf) in &critters {
        let i = c.player;
        let Some(g) = troupe.gait.get_mut(i) else { continue };
        let r = &arena.players[i];
        let shooter = i == arena.shooter;
        if g.anim != c.anim {
            (g.anim, g.t) = (c.anim, 0.);
        }
        g.t += dt;
        let at = tf.translation.truncate();
        g.path += g.at.distance(at).min(4.);
        g.at = at;
        let shove = c.shove.map_or(0., |(_, t)| (0.45 + t * 10.).min(1.) * ((0.24 - t) / 0.16).clamp(0., 1.));
        let to = match c.shove {
            _ if shooter && c.anim != Anim::Win => aim_dir(arena.aim).truncate(),
            Some((dir, _)) => dir,
            _ if c.anim == Anim::Win => cam.translation.truncate() - at,
            _ if c.anim == Anim::Run => r.vel,
            _ => Vec2::ZERO,
        };
        let now = g.yaw.unwrap_or(if shooter { PI } else { 0. });
        let goal = if to.length() > 0.1 { to.to_angle() - FRAC_PI_2 } else { now };
        let turn = (goal - now + PI).rem_euclid(2. * PI) - PI;
        let yaw = now + turn * (1. - (-14. * dt).exp());
        g.yaw = Some(yaw);
        if r.wet != g.wet
            && let Some(mut s) = sheets.get_mut(&g.skin)
        {
            g.wet = r.wet;
            s.tint = if r.wet { LinearRgba::rgb(0.42, 0.68, 0.95) } else { LinearRgba::WHITE };
        }
        let what = Act { anim: c.anim, t: g.t, path: g.path, seed: i as f32 * 1.7, shove, armed: shooter && c.anim != Anim::Win };
        let (root, joints) = figure::pose(&what, g.bird);
        let base = Transform::from_translation(tf.translation).with_rotation(Quat::from_rotation_z(yaw)) * root;
        let mine = shooter && eyes(&roster) == i;
        let bucket = effects.0.get(i).is_some_and(|e| e.bucket > 0.);
        poses[i] = (c.anim != Anim::Hidden && !mine).then_some((base, joints, bucket));
    }
    for (Limb(i, j, pivot), mut tf, mut vis) in &mut limbs {
        let pose = poses[*i].filter(|p| *j != Joint::Bucket as usize || p.2);
        vis.set_if_neq(if pose.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some((base, joints, _)) = pose {
            *tf = base * Transform { translation: *pivot, rotation: joints[*j], scale: Vec3::ONE };
        }
    }
}

/// Чушпаны лицом к камере, под ними круги и тени, пистолет в лапах, красная метка прицела.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn stand(
    time: Res<Time>,
    roster: Res<Roster>,
    arena: Res<Arena>,
    cams: Query<&Transform, With<Camera2d>>,
    mut critters: Query<(&Critter, &mut Transform, &Children), Without<Camera2d>>,
    parts: Query<(&Sprite, Has<CritterBody>), With<ChildOf>>,
    mut extra: Query<(&Tag, &mut Transform, &mut Sprite, &mut Visibility), (Without<ChildOf>, Without<Critter>, Without<Camera2d>)>,
    mut spot: Query<(&mut Transform, &mut Sprite, &mut Visibility), (With<Spot>, Without<Tag>, Without<ChildOf>, Without<Critter>, Without<Camera2d>)>,
    mut here: Query<&mut Transform, (With<Here>, Without<Spot>, Without<Tag>, Without<ChildOf>, Without<Critter>, Without<Camera2d>)>,
) {
    let Ok(cam) = cams.single() else { return };
    let t = time.elapsed_secs();
    let from_nest = eyes(&roster) == arena.shooter;
    let turn = space::face(cam, if from_nest { 0.12 } else { 0.25 });
    let dir = aim_dir(arena.aim);
    let (far, on_cover) = ray(EYE, dir, 1500.);
    let hit = EYE + dir * far;
    // (место, номер кадра, отражён) каждого бегуна
    let mut seen = vec![None; arena.players.len()];
    for (c, mut tf, kids) in &mut critters {
        if c.player >= seen.len() {
            continue;
        }
        tf.rotation = turn;
        let mut look = (0, false);
        for k in kids.iter() {
            let Ok((s, body)) = parts.get(k) else { continue };
            if body {
                look = (s.texture_atlas.as_ref().map_or(0, |a| a.index), s.flip_x);
            }
        }
        if c.anim != Anim::Hidden && c.player != arena.shooter {
            seen[c.player] = Some((tf.translation, look));
        }
    }
    let sun = SUN.normalize();
    let cast = Quat::from_mat3(&Mat3::from_cols(-sun.perp().extend(0.), sun.extend(0.), Vec3::Z));
    for (Tag(i, part), mut tf, mut s, mut vis) in &mut extra {
        let r = &arena.players[*i];
        let place = seen[*i].filter(|_| match part {
            Part::Shadow => true,
            Part::Ring => !r.done(),
            Part::Drip(_) => r.wet && !r.done(),
            Part::Danger => !r.done() && !arena.end.over() && hit.truncate().distance(critters_at(&seen, *i)) < 21.,
        });
        vis.set_if_neq(if place.is_some() { Visibility::Visible } else { Visibility::Hidden });
        let Some((p, (frame, flip))) = place else { continue };
        match part {
            Part::Ring => tf.translation = p + Vec3::Z * 0.5,
            Part::Shadow => {
                (tf.translation, tf.rotation) = (p + Vec3::Z * 0.4, cast);
                s.flip_x = flip != from_nest;
                if let Some(a) = &mut s.texture_atlas {
                    a.index = frame;
                }
            }
            Part::Danger => (tf.translation, tf.rotation) = (p + Vec3::Z * (27.5 + (t * 16.).sin() * 0.6), turn),
            Part::Drip(k) => {
                let q = (t * 1.6 + *k as f32 * 0.33) % 1.;
                (tf.translation, tf.rotation) = (p + turn * Vec3::new((*k as f32 - 1.) * 4.5, 13. * (1. - q), 1.), turn);
                s.color.set_alpha(1. - q);
            }
        }
    }
    for (mut tf, mut s, mut vis) in &mut spot {
        vis.set_if_neq(if arena.end.over() { Visibility::Hidden } else { Visibility::Visible });
        *tf = if on_cover { Transform::from_translation(hit - dir * 1.5).with_rotation(cam.rotation) } else { Transform::from_translation(hit.truncate().extend(0.7)) };
        s.custom_size = Some(Vec2::splat(15. + (t * 9.).sin() * 0.8));
        s.color.set_alpha(if arena.load > 0.1 { 0.35 } else { 0.95 });
    }
    for mut tf in &mut here {
        *tf = Transform::from_xyz((DOOR.0 + DOOR.1) * 0.5, DEEP - 22., 30. + (t * 4.).sin() * 2.).with_rotation(turn * Quat::from_rotation_z(-FRAC_PI_2));
    }
}

/// Пистолет: у стрелка перед глазами, остальным — в лапах на балконе, стволом туда, куда целится.
fn hold(roster: Res<Roster>, arena: Res<Arena>, sight: Res<Sight>, cams: Query<&Transform, With<Camera2d>>, mut guns: Query<(&mut Transform, &mut Visibility), (With<Gun>, Without<Camera2d>)>) {
    let (Ok(cam), Ok((mut tf, mut vis))) = (cams.single(), guns.single_mut()) else { return };
    let kick = (arena.load / arena.reload - 0.75).max(0.) * 4.;
    let nest = eyes(&roster) == arena.shooter;
    vis.set_if_neq(if nest && sight.near > 0.5 { Visibility::Hidden } else { Visibility::Visible });
    *tf = if nest {
        let turn = Quat::from_euler(EulerRot::YXZ, 0.42, 0.16 + kick * 0.12, 0.);
        *cam * Transform { translation: Vec3::new(3.3, -2.05, -7.4 + kick * 0.6), rotation: turn, scale: Vec3::splat(0.0215) }
    } else {
        let dir = aim_dir(arena.aim);
        Transform::from_translation(Vec3::new(0., DEEP - 13.5, 68.) - dir * kick * 2.5).looking_to(dir, Vec3::Z).with_scale(Vec3::splat(0.095))
    };
}

fn critters_at(seen: &[Option<(Vec3, (usize, bool))>], i: usize) -> Vec2 {
    seen[i].map_or(Vec2::INFINITY, |s| s.0.truncate())
}

/// Вода в полёте и брызги.
#[allow(clippy::type_complexity)]
fn fly(
    cams: Query<&Transform, With<Camera2d>>,
    mut jets: Query<(&Jet, &mut Transform, &Children), Without<Camera2d>>,
    mut tails: Query<&mut Transform, (With<Tail>, Without<Jet>, Without<Camera2d>)>,
    mut fx: Query<(&Splash, &Particle, &mut Transform, &mut Sprite), (Without<Tail>, Without<Jet>, Without<Camera2d>)>,
) {
    let Ok(cam) = cams.single() else { return };
    for (jet, mut tf, kids) in &mut jets {
        tf.rotation = cam.rotation;
        // полоса вдоль полёта, шириной к камере
        let side = (cam.translation - tf.translation).cross(jet.dir).normalize_or(Vec3::X);
        let along = Quat::from_mat3(&Mat3::from_cols(jet.dir, side, jet.dir.cross(side)));
        for k in kids.iter() {
            if let Ok(mut t) = tails.get_mut(k) {
                t.rotation = cam.rotation.inverse() * along;
            }
        }
    }
    for (f, p, mut tf, mut s) in &mut fx {
        if f.puddle {
            s.color.set_alpha((p.life / 2.).min(1.) * 0.8);
        } else {
            let age = f.life - p.life;
            tf.rotation = cam.rotation;
            s.custom_size = Some(Vec2::splat(11. + age * 36.));
            s.color.set_alpha(p.life / f.life);
        }
    }
}

/// Экран стрелка (перекрестье, труба, пистолет) и полоса двора.
#[allow(clippy::type_complexity)]
fn screen(
    arena: Res<Arena>,
    sight: Res<Sight>,
    bodies: Query<(&Body, &Transform)>,
    mut cross: Query<(&mut Node, &mut ImageNode), (With<Cross>, Without<Face>)>,
    mut tube: Query<&mut Visibility, With<Scope>>,
    mut faces: Query<(&Face, &mut Node, &mut ImageNode), Without<Cross>>,
) {
    let close = sight.near > 0.5;
    let load = (arena.load / arena.reload).clamp(0., 1.);
    for (mut n, mut img) in &mut cross {
        // перезарядка: перекрестье сходится
        let size = Val::Px(46. + load * 60.);
        (n.width, n.height) = (size, size);
        img.color = if load > 0. { palette::CREAM.with_alpha(0.45) } else { Color::srgb(1., 0.3, 0.14) };
    }
    for mut v in &mut tube {
        v.set_if_neq(if close { Visibility::Visible } else { Visibility::Hidden });
    }
    for (Face(i), mut n, mut img) in &mut faces {
        let r = &arena.players[*i];
        let y = bodies.iter().find(|b| b.0.i == *i).map_or(0., |b| b.1.translation.y);
        n.left = Val::Percent(if r.home.is_some() { 100. } else { (y / DEEP).clamp(0., 1.) * 100. });
        let color = if r.out.is_some() { Color::srgba(0.35, 0.45, 0.6, 0.55) } else if r.wet { WATER } else { Color::WHITE };
        if img.color != color {
            img.color = color;
        }
    }
}
