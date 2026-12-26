//! Картинка «Двойников»: тёплый ночной квартал, по нему бродят одинаковые маски. Колокольчик раскачивается над площадкой,
//! над раскрытым горит «!», а под конец фонари гаснут и светло только над настоящими.
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::{town::Prop, *};
use crate::{
    clay::Clay,
    minigames::{
        balkon::{
            Prop as Cover,
            view::{Skin, Stage, Troupe, chance, cover, eyes, flip, hedge, house, lay, leaf, smooth, stamp, tree},
        },
        on_screen,
        yard::{self, Bits, CREAM, GOLD, INK, Painted, STEEL, Scene, Sight, Yard as Set, canvas, decal, fence, here, lawn, pin, rgb, show},
    },
    palette,
    space::{Cut, Lay, Light, Shape, Sheet3d, mark},
    ui::{Icon, ico},
};

const RED: Vec3 = Vec3::new(0.50, 0.045, 0.025);
const BLUE: Vec3 = Vec3::new(0.06, 0.19, 0.27);
const GREEN: Vec3 = Vec3::new(0.07, 0.25, 0.08);
const WOOD: Vec3 = Vec3::new(0.33, 0.155, 0.055);
const YELLOW: Vec3 = Vec3::new(0.80, 0.38, 0.035);
const ORANGE: Vec3 = Vec3::new(0.85, 0.20, 0.02);
const STONE: Vec3 = Vec3::new(0.36, 0.34, 0.29);
const SOIL: Vec3 = Vec3::new(0.085, 0.045, 0.024);
const SAND: Vec3 = Vec3::new(0.46, 0.31, 0.14);
/// Окно, за которым горит свет.
const GLOW: Vec3 = Vec3::new(1., 0.50, 0.11);
/// «!» и круг под раскрытым.
const ALARM: Vec3 = Vec3::new(1., 0.05, 0.02);

impl Yard {
    /// Настоящие, которых ещё не нашли.
    fn left(&self) -> impl Iterator<Item = usize> {
        (0..self.reals.len()).filter(|&i| self.reals[i].out.is_none())
    }

    /// Фонари, подъезды и ларьки. `hot` — где звенит колокольчик, `dark` 0..1 — свет ушёл с двора на настоящих.
    fn lights(&self, hot: Option<Vec2>, dark: f32) -> Light {
        // прожекторы загораются врозь, шарят и сходятся на настоящих
        let spots = self.left().filter(|_| dark > 0.).map(|i| {
            let stray = Vec2::from_angle(i as f32 * 2.4 + dark * 5.) * 95. * (1. - dark);
            (self.dolls[i].pos + stray).extend(62. * (dark * 6.).min(1.))
        });
        let doors = town::DOORS.iter().map(|&x| (town::center((x, town::GH - 1)) - Vec2::Y * 4.).extend(50.));
        let props = |lamps: bool| {
            self.town.props.iter().filter_map(move |p| match p.kind {
                Kind::Lamp if lamps => Some((p.at + Vec2::new(14., 2.)).extend(88.)),
                Kind::Bread | Kind::Stall | Kind::News | Kind::Greenhouse if !lamps => Some((p.at - Vec2::Y * 8.).extend(58.)),
                _ => None,
            })
        };
        let yard = doors.chain(props(true)).chain(props(false)).filter(move |_| dark == 0.);
        let mut light = Light::new(spots.chain(hot.map(|p| p.extend(112.))).chain(yard).take(24), Vec2::new(430., 1300.));
        // рубильник: мигнуло и погасло
        light.veil.z = if dark > 0.12 && dark < 0.22 { 0. } else { -(dark * 12.).min(1.) };
        light
    }
}

impl Yard {
    /// Что во дворе отбрасывает тень и во что упирается упавший: середина низа и размер.
    fn things(&self) -> impl Iterator<Item = (Vec2, Vec3)> {
        self.town.props.iter().filter(|p| tall(p.kind) > 0.).map(|p| {
            let foot = Vec2::new(p.kind.foot().0 as f32, p.kind.foot().1 as f32) * C;
            (p.at + Vec2::Y * foot.y * 0.5, (foot - 4.).extend(tall(p.kind)))
        })
    }
}

impl Stage for Yard {
    const GAME: Game = G;
    fn light(&self) -> Light {
        self.lights(None, 0.)
    }
    fn armed(&self, _i: usize) -> bool {
        false
    }
    fn aim(&self, _i: usize) -> Option<Vec3> {
        None
    }
    fn vel(&self, i: usize) -> Vec2 {
        self.dolls.get(i).or_else(|| self.dolls.get(i - self.dolls.len())).map_or(Vec2::X, |d| d.face)
    }
    /// Нашли: маска слетела, а настоящий обмяк.
    fn fallen(&self, i: usize) -> Option<Blow> {
        let r = self.reals.get(i.checked_sub(self.dolls.len())?)?;
        r.out.map(|_| r.blow)
    }
    fn boxes(&self) -> impl Iterator<Item = [Vec3; 2]> {
        self.things().map(|(p, size)| [(p - size.xy() * 0.5).extend(0.), (p + size.xy() * 0.5).extend(size.z)])
    }
    /// Призрак: бледный и голубой. Видит его только он сам.
    fn tint(&self, i: usize) -> LinearRgba {
        if self.out(i) { LinearRgba::rgb(0.42, 1.5, 1.75) } else { LinearRgba::WHITE }
    }
    /// Сначала все маски, за ними настоящие лица.
    fn figure(&self, id: usize) -> usize {
        id.checked_sub(CROWD_ID).unwrap_or(id)
    }
    fn guise(&self, i: usize, roster: &Roster) -> Option<(usize, usize)> {
        Some(match i.checked_sub(self.dolls.len()) {
            None => self.mask,
            Some(k) => (roster.players[k].character, roster.players[k].hat),
        })
    }
}

impl Scene for Yard {
    const CRAMPED: bool = true;
    fn shot(&self, p: Vec2) -> (Vec3, Vec3) {
        let far = HALF - Vec2::new(150., 74.);
        let to = p.clamp(-far, far).extend(6.);
        let things = self.town.props.iter().map(|t| {
            let (w, d) = t.kind.foot();
            let r = Rect::from_center_size(t.at + Vec2::Y * d as f32 * C * 0.5, Vec2::new(w as f32, d as f32) * C);
            // крона шире ствола
            if t.kind == Kind::Tree { (r.inflate(6.), 34.) } else { (r, tall(t.kind)) }
        });
        (to + yard::over_walls(p, 1.34, things) * 196., to)
    }
    fn over(&self) -> bool {
        self.end.over()
    }
    fn best(&self) -> Option<usize> {
        self.left().max_by_key(|&i| self.reals[i].found)
    }
    fn out(&self, i: usize) -> bool {
        self.reals.get(i).is_some_and(|r| r.out.is_some())
    }
    fn afloat(&self, i: usize) -> bool {
        self.out(i)
    }
}

/// Что видит этот экран: на игру не влияет.
#[derive(Resource, Clone, Default)]
struct Look {
    sheets: Vec<Handle<Sheet3d>>,
    /// Кого уже нашли, какие маски уже лежат.
    out: Vec<bool>,
    down: Vec<bool>,
}

/// Стрелка у края экрана: 0 — колокольчик, дальше — раскрытые.
#[derive(Component, Clone)]
struct Pointer(usize);
/// Красная кайма: раскрыли меня.
#[derive(Component, Clone)]
struct Rim;

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.res::<Look>();
    r.comp::<Pointer>();
    r.comp::<Rim>();
}

pub(super) fn plugin(app: &mut App) {
    yard::plugin::<Yard, _>(app, paint);
    app.add_systems(EachFrame, screen.run_if(on_screen(G)));
}

// ---------------------------------------------------------------- квартал

/// Лепит вокруг точки `1`: x вправо, y вглубь, z вверх.
struct Kit<'a>(&'a mut Shape, Vec3);

impl Kit<'_> {
    fn p(&self, at: [f32; 3]) -> Vec3 {
        self.1 + Vec3::from(at)
    }
    fn rod(&mut self, a: [f32; 3], b: [f32; 3], r: f32, color: Vec3) {
        let (a, b) = (self.p(a), self.p(b));
        self.0.rod(a, b, (r, r), 6, color, mark::SOLID, 0.32);
    }
    /// Брусок: середина и размер.
    fn bar(&mut self, at: [f32; 3], size: [f32; 3], color: Vec3) {
        self.tilt(at, size, 0., color);
    }
    /// Он же, наклонён вокруг y: правый конец вверх.
    fn tilt(&mut self, at: [f32; 3], size: [f32; 3], up: f32, color: Vec3) {
        let tf = Transform::from_translation(self.p(at)).with_rotation(Quat::from_rotation_y(-up));
        self.0.bar(&tf, size.into(), color, mark::SOLID, 0.28);
    }
    /// Брусок, который светится сам.
    fn lit(&mut self, at: [f32; 3], size: [f32; 3], color: Vec3) {
        self.0.bar(&Transform::from_translation(self.p(at)), size.into(), color, mark::HELD, 0.28);
    }
    fn orb(&mut self, at: [f32; 3], r: [f32; 3], color: Vec3) {
        let at = self.p(at);
        self.0.orb(at, r.into(), 5, color, mark::SOLID, 0.3);
    }
    fn turned(&mut self, at: [f32; 3], profile: &[(f32, f32)], sides: usize, color: Vec3) {
        let profile: Vec<Vec2> = profile.iter().map(|&p| p.into()).collect();
        let tf = Transform::from_translation(self.p(at));
        self.0.lathe(&tf, &profile, sides, color, mark::SOLID, 0.32);
    }
}

/// Какой высоты тень предмета.
fn tall(kind: Kind) -> f32 {
    use Kind::*;
    match kind {
        Tree | Lamp => 0.,
        Stall => 33.,
        Garages | Greenhouse | Bread | Container | Van | Transformer | Dovecote => 28.,
        News | Hoop | Slide | Crates => 20.,
        Kvass | Sedan | Dumpsters | Hedge | Pipes | Carpet | Linen => 15.,
        _ => 8.,
    }
}

/// Поставить предмет. `s` — вырезки с листа, `w` — лепное; `side` — в какой стороне середина участка.
fn raise(s: &mut Shape, w: &mut Shape, p: &Prop, side: f32, k: usize) {
    use Kind::*;
    let foot = p.kind.foot();
    let at = p.at + Vec2::Y * foot.1 as f32 * C * 0.5;
    let c = &mut Kit(w, at.extend(0.));
    // готовое укрытие, подогнанное под размер
    let fit = |s: &mut Shape, q: Cover, size: [f32; 3]| {
        let from = s.len();
        cover(s, q, Vec2::ZERO);
        s.stretch(from, Vec3::from(size) / q.size());
        s.turn(from, at.extend(0.), 0.);
    };
    // полосатый навес: от задней кромки к передней
    let awning = |s: &mut Shape, (x0, x1): (f32, f32), (y0, z0): (f32, f32), (y1, z1): (f32, f32)| {
        let v = |x: f32, y: f32, z: f32| at.extend(0.) + Vec3::new(x, y, z);
        s.quad([v(x0, y0, z0), v(x1, y0, z0), v(x1, y1, z1), v(x0, y1, z1)], leaf::AWNING, Vec3::splat(1.12));
    };
    match p.kind {
        Slide => {
            for y in [-5., 5.] {
                for x in [4.5, 13.5] {
                    c.rod([x, y, 0.], [x, y, 32.], 0.8, BLUE);
                }
                c.rod([-13., y, 4.6], [4.5, y, 23.], 0.8, RED);
                c.rod([-13., y, 0.], [-13., y, 4.6], 0.7, RED);
            }
            c.tilt([-4.6, 0., 12.6], [25., 9.4, 0.8], 0.81, STEEL * 2.2);
            c.bar([9., 0., 21.6], [10., 11., 1.2], WOOD);
            for z in [4., 8.5, 13., 17.5] {
                c.rod([14., -5., z], [14., 5., z], 0.6, YELLOW);
            }
            c.turned([9., 0., 31.], &[(9., 0.), (0., 8.)], 4, RED);
        }
        Swing => {
            for x in [-22., 22.] {
                for y in [-6.5, 6.5] {
                    c.rod([x, y, 0.], [x, 0., 31.], 0.9, BLUE);
                }
            }
            c.rod([-23., 0., 31.], [23., 0., 31.], 1., RED);
        }
        Sandbox => {
            for k in [-1., 1.] {
                c.bar([k * 14., 0., 2.4], [2.6, 30., 4.8], if k > 0. { RED } else { BLUE });
                c.bar([0., k * 14., 2.4], [30., 2.6, 4.8], YELLOW);
            }
            c.bar([0., 0., 1.4], [27., 27., 1.8], SAND);
            c.orb([-6., -6., 2.], [5., 4., 3.4], SAND);
            c.turned([6., -7., 2.], &[(3., 0.), (2.2, 3.6), (0., 3.6)], 10, SAND * 1.1);
            c.turned([-7., 5., 2.2], &[(1.4, 0.), (2., 3.), (0., 3.)], 8, RED);
            // грибок
            c.rod([2., 3., 1.], [2., 3., 20.], 1.3, WOOD);
            c.turned([2., 3., 18.], &[(11., 0.), (9.4, 3.6), (5.6, 6.4), (0., 7.6)], 16, RED);
            for k in 0..6 {
                let a = Vec2::from_angle(k as f32 * TAU / 6.) * 7.2;
                c.orb([2. + a.x, 3. + a.y, 23.4], [1.7, 1.7, 0.9], CREAM);
            }
        }
        // карусель и бельё крутит и колышет `toy`
        Carousel => c.turned([0., 0., 0.], &[(3., 0.), (2., 2.)], 10, INK * 6.),
        Linen => {
            for x in [-30., 30.] {
                c.rod([x, 0., 0.], [x, 0., 27.], 1.1, STEEL);
                c.rod([x, -5.5, 26.], [x, 5.5, 26.], 0.7, STEEL);
            }
        }
        Domino => {
            c.bar([0., 0., 11.], [15., 13.4, 1.2], WOOD);
            for x in [-5., 5.] {
                c.bar([x, 0., 5.2], [1.6, 9., 10.4], WOOD * 0.7);
            }
            for x in [-12.4, 12.4] {
                c.bar([x, 0., 6.4], [4., 13.4, 1.1], WOOD * 1.1);
                for y in [-5., 5.] {
                    c.bar([x, y, 3.], [2., 1.4, 6.], WOOD * 0.7);
                }
            }
            for (x, y, long) in [(-4., 1., true), (-0.8, 1., true), (1.6, -0.2, false), (2.4, -3., true), (-3., -3.6, false)] {
                c.bar([x, y, 12.1], if long { [2.8, 1.4, 0.7] } else { [1.4, 2.8, 0.7] }, CREAM);
            }
        }
        Flowers => {
            c.turned([0., 0., 0.], &[(15., 0.), (15., 4.8), (12.4, 4.8), (12.2, 3.)], 20, STONE);
            c.turned([0., 0., 0.], &[(12.6, 3.), (8., 4.6), (0., 5.6)], 16, SOIL);
            for i in 0..19 {
                let r = 11. * ((i as f32 + 0.5) / 19.).sqrt();
                let q = Vec2::from_angle(i as f32 * 2.4 + k as f32) * r;
                let z = 7.4 - r * 0.1 + chance(i, k, 1.) * 1.6;
                c.orb([q.x, q.y, z - 1.6], [2.3, 2.3, 1.7], GREEN * 0.8);
                c.orb([q.x, q.y, z + 0.6], [1.6, 1.6, 1.2], [ORANGE, YELLOW, CREAM][i % 3]);
            }
        }
        Dovecote => {
            for (x, y) in [(-5., -4.), (5., -4.), (-5., 4.), (5., 4.)] {
                c.rod([x * 1.15, y * 1.15, 0.], [x, y, 15.], 0.8, WOOD);
            }
            c.bar([0., 0., 21.], [13., 11., 12.], BLUE * 1.3);
            for i in 0..6 {
                c.orb([(i % 3) as f32 * 3.8 - 3.8, -5.5, 18.8 + (i / 3) as f32 * 4.8], [1.2, 0.5, 1.5], INK);
            }
            for k in [-1., 1.] {
                c.tilt([k * 3.8, 0., 29.6], [10.4, 14., 1.], -k * 0.72, RED);
            }
            for (x, y, d) in [(-1.6, -3., 1.), (2.4, 2., -1.)] {
                c.orb([x, y, 34.4], [2.2, 1.4, 1.5], CREAM);
                c.orb([x + d * 2., y, 36.], [1., 0.9, 1.], CREAM);
            }
        }
        Bread => {
            c.bar([0., 0., 13.], [44., 26., 26.], Vec3::new(0.55, 0.33, 0.15));
            c.lit([-6., -13.2, 14.6], [26., 0.8, 12.], GLOW);
            for i in 0..5 {
                c.orb([-15. + i as f32 * 4.6, -13.9, 11.], [2.1, 0.9, 1.7], Vec3::new(0.46, 0.17, 0.035));
            }
            c.bar([-6., -14.2, 8.2], [29., 3., 1.2], WOOD);
            c.bar([15., -13.2, 10.5], [10., 0.9, 20.], BLUE);
            c.lit([15., -13.8, 15.], [6., 0.5, 7.], GLOW);
            c.bar([0., 0., 27.], [47., 29., 2.2], WOOD * 0.8);
            awning(s, (-21., 9.), (-13., 25.5), (-20., 20.));
            // буханка на крыше вместо вывески
            let crust = Vec3::new(0.62, 0.25, 0.05);
            c.0.orb(at.extend(31.5) + Vec3::new(-2., -2., 0.), Vec3::new(14., 6.6, 7.4), 9, crust, mark::SOLID, 0.4);
            for x in [-8.5, -2., 4.5] {
                let cut = Transform::from_translation(at.extend(31.5) + Vec3::new(x, -2., 6.7 - (x + 2.).abs() * 0.14)).with_rotation(Quat::from_rotation_z(0.5));
                c.0.bar(&cut, Vec3::new(1.5, 7.4, 1.2), Vec3::new(1., 0.68, 0.30), mark::SOLID, 0.2);
            }
            c.rod([17., 6., 27.], [17., 6., 37.], 1.6, STEEL);
        }
        Stall => {
            for (x, y, z) in [(-30., -7., 25.), (30., -7., 25.), (-30., 7., 32.), (30., 7., 32.)] {
                c.rod([x, y, 0.], [x, y, z], 0.9, WOOD);
            }
            c.bar([0., -1., 4.], [60., 11., 8.], WOOD);
            awning(s, (-32., 32.), (8., 32.5), (-7.6, 25.));
            for (i, color) in [RED * 1.2, GREEN * 1.5, Vec3::new(0.30, 0.48, 0.12), ORANGE].into_iter().enumerate() {
                let x = (i as f32 - 1.5) * 14.6;
                c.bar([x, -3., 8.8], [13.6, 10., 2.4], WOOD * 1.3);
                for j in 0..8 {
                    let at = c.p([x + (j % 4) as f32 * 3.1 - 4.7, -5.2 + (j / 4) as f32 * 3.8, 11. + (j / 4) as f32]);
                    c.0.orb(at, Vec3::new(1.8, 1.8, 1.7), 7, color, mark::GLOSS, 0.2);
                }
            }
            for i in 0..6 {
                let at = c.p([(i as f32 - 2.5) * 11., -7.4, 23.6]);
                c.0.orb(at, Vec3::splat(1.), 6, GLOW * 1.2, mark::HELD, 0.12);
            }
        }
        News => {
            c.bar([0., 0., 12.], [28., 13., 24.], BLUE * 1.3);
            c.lit([0., -6.7, 13.4], [24., 0.7, 14.], GLOW * 0.9);
            for i in 0..10 {
                let color = [CREAM, RED * 1.4, CREAM, BLUE * 2., CREAM * 0.8][(i * 3 + k) % 5];
                c.lit([(i % 5) as f32 * 4.5 - 9., -7.3, 16.6 - (i / 5) as f32 * 6.4], [3.5, 0.4, 5.], color);
            }
            c.bar([0., 0., 25.], [31., 16., 2.2], RED);
            // газета на крыше
            let tf = Transform::from_translation(c.p([0., -1., 32.])).with_rotation(Quat::from_rotation_x(-0.3));
            c.0.bar(&tf, Vec3::new(17., 0.8, 11.), CREAM, mark::SOLID, 0.3);
            for (x, z, wide, high) in [(0., 3.7, 14., 1.6), (-4., -1.2, 6., 5.), (4., 0.8, 6.4, 0.7), (4., -1.2, 6.4, 0.7), (4., -3.2, 6.4, 0.7)] {
                c.0.bar(&(tf * Transform::from_xyz(x, -0.5, z)), Vec3::new(wide, 0.4, high), INK * 3., mark::SOLID, 0.);
            }
        }
        Kvass => {
            c.rod([-11.5, 0., 12.], [11.5, 0., 12.], 6.8, YELLOW);
            for x in [-8., 0., 8.] {
                c.rod([x - 0.6, 0., 12.], [x + 0.6, 0., 12.], 7.1, ORANGE * 0.6);
            }
            c.turned([1., 0., 18.6], &[(3., 0.), (3., 1.6), (0., 1.8)], 10, STEEL);
            for y in [-5.4, 5.4] {
                c.rod([3., y - 1., 4.], [3., y + 1., 4.], 4., INK * 5.);
                c.rod([3., y - 1.3, 4.], [3., y + 1.3, 4.], 1.7, STEEL);
            }
            c.bar([-3., 0., 4.6], [26., 5., 1.4], STEEL);
            c.rod([-13., -2., 9.], [-13., -4.4, 9.], 0.8, STEEL * 1.6);
            for x in [-15., -12.6] {
                c.turned([x + 1., -5.6, 0.], &[(1., 0.), (1., 3.), (0., 3.)], 7, YELLOW);
            }
        }
        Cabbage => {
            c.bar([0., 0., 1.8], [60., 13., 3.4], SOIL);
            for y in [-7., 7.] {
                c.bar([0., y, 2.4], [63., 1.8, 4.8], WOOD);
            }
            for x in [-31., 31.] {
                c.bar([x, 0., 2.4], [1.8, 15., 4.8], WOOD * 0.9);
            }
            for i in 0..14 {
                let (x, y) = ((i % 7) as f32 * 8.4 - 25.2, (i / 7) as f32 * 6.2 - 3.1);
                c.turned([x, y, 3.], &[(1., 0.), (3.4, 1.4), (3.7, 2.6)], 7, GREEN * 1.1);
                c.orb([x, y, 5.6], [2.5, 2.5, 2.3], Vec3::new(0.36, 0.55, 0.17));
            }
        }
        Greenhouse => {
            c.bar([0., 0., 1.6], [46., 29., 3.2], STONE);
            c.lit([0., 0., 10.], [43., 26., 14.], Vec3::new(0.42, 0.25, 0.04));
            let v = |c: &Kit, x: f32, y: f32, z: f32| c.p([x, y, z]);
            for k in [-1., 1.] {
                let q = [v(c, -21.5, 0., 27.), v(c, 21.5, 0., 27.), v(c, 21.5, k * 13., 17.), v(c, -21.5, k * 13., 17.)];
                c.0.skin(q, [Vec2::ZERO; 4], Vec3::new(0., k, 1.), Vec3::new(0.52, 0.34, 0.07), mark::HELD);
                let q = [v(c, k * 21.5, 0., 27.), v(c, k * 21.5, 13., 17.), v(c, k * 21.5, -13., 17.), v(c, k * 21.5, 0., 27.)];
                c.0.skin(q, [Vec2::ZERO; 4], Vec3::X * k, Vec3::new(0.34, 0.20, 0.035), mark::HELD);
                for i in 0..5 {
                    let x = (i as f32 - 2.) * 10.8;
                    c.rod([x, k * 13.2, 3.], [x, k * 13.2, 17.], 0.6, STEEL * 1.8);
                    c.rod([x, k * 13.2, 17.], [x, 0., 27.4], 0.6, STEEL * 1.8);
                }
                c.rod([-22., k * 13.2, 17.], [22., k * 13.2, 17.], 0.7, STEEL * 1.8);
            }
            c.rod([-22., 0., 27.4], [22., 0., 27.4], 0.8, STEEL * 1.8);
            // за стеклом кусты, местами с помидорами
            for i in 0..26 {
                let (side, j) = ([Vec2::NEG_Y, Vec2::Y, Vec2::X, Vec2::NEG_X][i % 4], i / 4);
                let along = side.perp() * (j as f32 - 3.) * if side.y != 0. { 6.2 } else { 3.7 };
                let q = side * Vec2::new(21.6, 13.) + along;
                let h = 4. + 4.4 * chance(i, k, 2.);
                let leaf = Vec3::new(0.05, 0.17, 0.02) * (0.8 + 0.5 * chance(i, k, 5.));
                c.0.orb(c.1 + q.extend(4.6 + h * 0.5), (side.abs() * 0.5 + side.perp().abs() * 3.1).extend(h), 5, leaf, mark::HELD, 0.);
                if i % 3 == 0 {
                    c.0.orb(c.1 + (q + side * 0.6).extend(5. + h), Vec3::splat(1.1), 4, RED * 1.8, mark::HELD, 0.);
                }
            }
        }
        Tree => tree(s, at, 38. + 6. * chance(k, 1, 3.), k as f32 * 1.3, 10),
        Lamp => s.board((at + Vec2::X * 8.6).extend(0.), Vec3::new(24., 1.4, 58.), 0., leaf::LAMP, 1.1),
        Bench => {
            for (y, z) in [(-3.6, 7.), (-1.2, 7.), (1.2, 7.)] {
                c.bar([0., y, z], [28., 2., 1.], GREEN * 1.2);
            }
            for z in [10.6, 14.] {
                c.bar([0., 3.6, z], [28., 1., 2.3], GREEN * 1.2);
            }
            for x in [-10., 10.] {
                c.bar([x, -1.2, 3.4], [1.6, 6.4, 6.6], INK * 5.);
                c.bar([x, 4.2, 7.6], [1.6, 1.2, 15.], INK * 5.);
            }
        }
        Urn => c.turned([0., 0., 0.], &[(3.4, 0.), (4.6, 9.), (4.8, 10.4), (3.8, 10.4), (3.4, 5.), (0., 5.)], 12, STONE),
        Hedge => hedge(s, at.extend(0.), Vec3::new(46., 9., 15.), 0.),
        Fence => railing(c),
        Tyres => {
            for (i, color) in [CREAM, ORANGE, CREAM].into_iter().enumerate() {
                c.turned([0., 0., i as f32 * 3.9], &[(3.6, 0.), (6.4, 0.3), (7.2, 1.9), (6.4, 3.6), (3.6, 3.9)], 14, color);
            }
            for i in 0..7 {
                let q = Vec2::from_angle(i as f32 * 2.4) * (i as f32 * 0.62);
                c.orb([q.x, q.y, 12.4], [1.9, 1.9, 1.5], GREEN);
                c.orb([q.x, q.y, 14.4], [1.3, 1.3, 1.], [YELLOW, CREAM, RED][i % 3]);
            }
        }
        Hoop => {
            c.rod([-side * 4., 0., 0.], [-side * 4., 0., 30.], 1.2, STEEL);
            c.rod([-side * 4., 0., 29.], [side, 0., 33.], 0.9, STEEL);
            c.bar([side * 1.6, 0., 35.], [1.2, 17., 12.], CREAM);
            for (y, z, wide, high) in [(0., 36.6, 7., 0.9), (0., 31.6, 7., 0.9), (-3.4, 34., 0.9, 5.), (3.4, 34., 0.9, 5.)] {
                c.bar([side * 2.4, y, z], [0.5, wide, high], RED);
            }
            for i in 0..10 {
                let [a, b] = [i, i + 1].map(|i| Vec2::from_angle(i as f32 * TAU / 10.) * 3.8);
                c.rod([side * 6.6 + a.x, a.y, 31.], [side * 6.6 + b.x, b.y, 31.], 0.45, ORANGE);
                c.rod([side * 6.6 + a.x, a.y, 31.], [side * 6.6 + b.x * 0.55, b.y * 0.55, 25.], 0.2, CREAM);
            }
            if k % 2 == 0 {
                c.orb([side * 6., -5., 2.8], [2.8; 3], ORANGE);
            }
        }
        Pipes => {
            for (y, z) in [(-4., 4.), (4., 4.), (0., 11.)] {
                c.rod([-31., y, z], [31., y, z], 3.9, STONE * Vec3::new(1., 0.72, 0.52));
                c.rod([-31.4, y, z], [31.4, y, z], 2.8, INK);
            }
        }
        Carpet => fit(s, Cover::Carpet, [31., 1.6, 25.]),
        Transformer => fit(s, Cover::Cabinet, [30., 15., 25.]),
        Garages => fit(s, Cover::Garage, [77., 30., 27.]),
        Sedan => fit(s, Cover::Car, [57., 19., 17.]),
        Van => fit(s, Cover::Bus, [61., 18., 26.]),
        Dumpsters => fit(s, Cover::Bins, [60., 14.5, 17.5]),
        Crates => fit(s, Cover::Crates, [46., 13., 19.5]),
        Container => fit(s, Cover::Container, [78., 16.5, 24.]),
    }
}

/// Низкая оградка на три клетки.
fn railing(c: &mut Kit) {
    for x in [-22.6, 22.6] {
        c.rod([x, 0., 0.], [x, 0., 14.], 1., BLUE);
        c.orb([x, 0., 14.8], [1.5; 3], BLUE);
    }
    for z in [3., 11.5] {
        c.rod([-22.6, 0., z], [22.6, 0., z], 0.6, BLUE);
    }
    for i in 0..4 {
        let x = i as f32 * 11.3 - 22.6;
        c.rod([x, 0., 3.], [x + 11.3, 0., 11.5], 0.4, BLUE);
        c.rod([x, 0., 11.5], [x + 11.3, 0., 3.], 0.4, BLUE);
    }
}

/// То, что двигается само: качели, карусель, бельё на ветру.
fn toy(w: &mut Shape, p: &Prop, t: f32, k: usize) {
    let c = &mut Kit(w, (p.at + Vec2::Y * p.kind.foot().1 as f32 * C * 0.5).extend(0.));
    match p.kind {
        Kind::Swing => {
            for (i, x) in [-10., 10.].into_iter().enumerate() {
                let a = (t * 1.9 + i as f32 * 1.4 + k as f32).sin() * [0.34, 0.12][i];
                let (y, z) = (a.sin() * 23., 31. - a.cos() * 23.);
                for side in [-4., 4.] {
                    c.rod([x + side, 0., 31.], [x + side, y, z], 0.3, STEEL);
                }
                let tf = Transform::from_translation(c.p([x, y, z])).with_rotation(Quat::from_rotation_x(a));
                c.0.bar(&tf, Vec3::new(10., 4.6, 1.1), WOOD * 1.3, mark::SOLID, 0.28);
            }
        }
        Kind::Carousel => {
            let turn = Quat::from_rotation_z(t * 0.6 + k as f32);
            let tf = Transform::from_translation(c.1).with_rotation(turn);
            c.0.lathe(&tf, &[Vec2::new(12.6, 2.), Vec2::new(13.8, 2.6), Vec2::new(13.8, 4.), Vec2::new(0., 4.)], 18, BLUE * 1.3, mark::SOLID, 0.32);
            c.turned([0., 0., 4.], &[(1.6, 0.), (1.2, 12.), (2.2, 13.), (0., 14.6)], 8, RED);
            for i in 0..4 {
                let a = turn * Quat::from_rotation_z(i as f32 * FRAC_PI_2);
                let v = |x: f32, z: f32| (a * Vec3::new(x, 0., z)).to_array();
                let color = [YELLOW, RED][i % 2];
                c.rod(v(12.2, 4.), v(12.2, 13.), 0.8, color);
                c.rod(v(12.2, 13.), v(0.6, 13.), 0.8, color);
                let seat = Transform::from_translation(c.p((a * Quat::from_rotation_z(PI / 4.) * Vec3::new(8.6, 0., 7.)).to_array())).with_rotation(a * Quat::from_rotation_z(PI / 4.));
                c.0.bar(&seat, Vec3::new(4., 7.6, 1.1), WOOD * 1.3, mark::SOLID, 0.28);
            }
        }
        Kind::Linen => {
            let (rope, wind) = (24.6, |x: f32, down: f32| (t * 2.3 + x * 0.21 + k as f32).sin() * down * 0.17 + down * 0.1);
            c.rod([-30., 0., rope], [30., 0., rope], 0.25, CREAM);
            // простыня, тельняшка, трусы, полотенце: середина, ширина, длина, цвет, полоски
            for (x, wide, long, color, stripe) in [(-19., 17., 17., CREAM, CREAM), (-1.6, 10., 12., CREAM, BLUE * 1.6), (9.6, 7., 6., RED * 1.3, RED * 1.3), (21., 11., 15., YELLOW, ORANGE)] {
                let rows = 6;
                let v = |c: &Kit, i: usize, j: usize| {
                    let (x, down) = (x + wide * (i as f32 / 3. - 0.5), long * j as f32 / rows as f32);
                    c.p([x, wind(x, down), rope - down])
                };
                for (i, j) in (0..3).flat_map(|i| (0..rows).map(move |j| (i, j))) {
                    // у трусов снизу вырез
                    if long < 8. && i == 1 && j > 3 {
                        continue;
                    }
                    let q = [v(c, i, j), v(c, i + 1, j), v(c, i + 1, j + 1), v(c, i, j + 1)];
                    // отвесное в тени: без прибавки простыня серая
                    c.0.skin(q, [Vec2::ZERO; 4], Vec3::NEG_Y, if j % 2 == 0 { color } else { stripe } * 1.7, mark::SOLID);
                }
                for side in [-0.42, 0.42] {
                    c.bar([x + wide * side, 0., rope + 0.4], [0.7, 0.9, 2.2], WOOD * 1.5);
                }
            }
        }
        _ => {}
    }
}

/// Лист и лепное: участки, предметы, дома вокруг.
fn scenery(town: &Town) -> (Shape, Shape) {
    let (mut leafy, mut clay) = (Shape::new(leaf::LEAF), canvas());
    let (s, w) = (&mut leafy, &mut clay);
    let edge = HALF + Vec2::new(8., 0.);

    let flat = |w: &mut Shape, r: Rect, z: f32, color: Vec3| {
        let (c, size) = (r.center(), r.size());
        w.bar(&Transform::from_translation(c.extend(z - 0.5)), size.extend(1.), color, mark::SOLID, 0.);
    };
    for lot in &town.lots {
        let r = lot.rect().inflate(5.);
        let mut tile = |cut: Cut, step: f32| lay(s, (r.min.x, r.max.x), (r.min.y, r.max.y), 0.1, cut, Vec2::splat(step), 1.);
        match lot.theme {
            Theme::Playground => flat(w, r, 0.1, SAND * 0.62),
            Theme::Garden => flat(w, r, 0.1, SOIL * 1.7),
            Theme::Sport => flat(w, r, 0.1, Vec3::new(0.27, 0.085, 0.04)),
            Theme::Laundry => tile(leaf::GRASS, 90.),
            Theme::Square => tile(leaf::TURF, 90.),
            Theme::Market => tile(leaf::SLABS, 72.),
            Theme::Parking | Theme::Dump => {}
        }
        // бордюр по кругу: участок читается сразу
        let (c, size) = (r.center(), r.size());
        for k in [-1., 1.] {
            s.solid(Vec3::new(c.x, c.y + k * size.y * 0.5, 0.), Vec3::new(size.x + 1.6, 1.6, 1.1), 0., [leaf::KERB; 4], Some(leaf::KERB), 1.05);
            s.solid(Vec3::new(c.x + k * size.x * 0.5, c.y, 0.), Vec3::new(size.y, 1.6, 1.1), FRAC_PI_2, [leaf::KERB; 4], Some(leaf::KERB), 1.05);
        }
        if lot.theme == Theme::Sport {
            let f = r.inflate(-9.);
            let line = |w: &mut Shape, a: Vec2, b: Vec2| flat(w, Rect::from_corners(a, b).inflate(0.7), 0.16, CREAM * 0.8);
            let (a, b, m) = (f.min, f.max, f.center());
            line(w, a, Vec2::new(b.x, a.y));
            line(w, Vec2::new(a.x, b.y), b);
            line(w, a, Vec2::new(a.x, b.y));
            line(w, Vec2::new(b.x, a.y), b);
            line(w, Vec2::new(m.x, a.y), Vec2::new(m.x, b.y));
            hoop(w, m, 13., 1.4, CREAM * 0.8, mark::SOLID, 0.17, 32, |_| true);
        }
    }
    for (k, p) in town.props.iter().enumerate() {
        let lot = town.lots.iter().find(|l| l.rect().contains(p.at));
        raise(s, w, p, lot.map_or(1., |l| (l.rect().center().x - p.at.x).signum()), k);
    }

    // дом: подъезды стоят не ровно через три панели, поэтому фасад чуть растянут между ними
    let from = s.len();
    house(s, Vec2::new(0., HALF.y + 41.), (18, 80.), 0., 5, 1.);
    let doors = town::DOORS.map(|x| town::center((x, 0)).x);
    s.warp(from, |p| {
        let porch = |k: usize| k as f32 * 120. - 300.;
        let k = (((p.x + 300.) / 120.).floor().max(0.) as usize).min(4);
        let u = (p.x - porch(k)) / 120.;
        let x = if (0. ..=1.).contains(&u) { doors[k] + (doors[k + 1] - doors[k]) * u } else { p.x + doors[k + (u > 0.) as usize] - porch(k + (u > 0.) as usize) };
        Vec3::new(x, p.y, p.z)
    });
    for x in doors {
        s.solid(Vec3::new(x, HALF.y - 7., 39.), Vec3::new(44., 16., 4.), 0., [leaf::CANOPY; 4], Some(leaf::ROOF), 1.);
    }
    // снизу оградка с калитками, по бокам забор
    for k in (0..town::GW).step_by(3) {
        if town::GATES.iter().all(|&g| (g - k - 1).abs() > 2) {
            railing(&mut Kit(w, Vec3::new(town::center((k, 0)).x + C, -HALF.y - 5., 0.)));
        }
    }
    for x in town::GATES.map(|x| town::center((x, 0)).x) {
        for side in [-1., 1.] {
            let c = &mut Kit(w, Vec3::new(x + side * 25., -HALF.y - 5., 0.));
            c.bar([0., 0., 9.], [5., 5., 18.], STONE);
            let at = c.p([0., 0., 20.4]);
            c.0.orb(at, Vec3::splat(2.6), 6, GLOW * 1.2, mark::HELD, 0.35);
        }
    }
    for x in [-1., 1.] {
        fence(s, Vec2::new(x * edge.x, -HALF.y - 6.), Vec2::new(x * edge.x, HALF.y));
        house(s, Vec2::new(x * (edge.x + 150.), 90.), (9, 80.), -x * FRAC_PI_2, 5, 0.9);
        house(s, Vec2::new(x * (edge.x + 150.), -290.), (9, 80.), -x * FRAC_PI_2, 5, 0.85);
        house(s, Vec2::new(x * 250., -HALF.y - 230.), (9, 80.), PI, 5, 0.88);
        house(s, Vec2::new(x * 330., HALF.y + 330.), (9, 90.), 0., 9 + (x > 0.) as usize * 3, 0.8);
        house(s, Vec2::new(x * 560., HALF.y + 130.), (6, 80.), 0., 5, 0.85);
        for i in 0..5 {
            tree(s, Vec2::new(x * (edge.x + 38. + 14. * chance(i, 2, x)), i as f32 * 92. - 190. + x * 20.), 66. + 26. * chance(i, 5, x), i as f32 * 2.1 + x, 10);
        }
    }
    // за оградкой только низкое: оттуда смотрит камера
    for i in 0..9 {
        let x = i as f32 * 84. - 336.;
        if town::GATES.iter().all(|&g| (town::center((g, 0)).x - x).abs() > 44.) {
            hedge(s, Vec3::new(x, -HALF.y - 24., 0.), Vec3::new(60., 8., 14.), 0.);
        }
        tree(s, Vec2::new(x + 30., -HALF.y - 96. - 20. * chance(i, 3, 1.)), 76. + 20. * chance(i, 4, 1.), i as f32, 10);
    }
    lawn(s, Vec2::new(-edge.x - 1.5, -HALF.y - 12.), Vec2::new(edge.x + 1.5, HALF.y), 0.1);
    // мел, люки и заплаты на улицах
    let decals = [(leaf::HATCH, Vec2::splat(11.)), (leaf::PATCH, Vec2::new(30., 20.)), (leaf::HOPSCOTCH, Vec2::new(15., 40.)), (flip(leaf::PATCH), Vec2::new(24., 26.)), (leaf::CHALK, Vec2::new(26., 20.))];
    for i in 0..120 {
        let (cut, size) = decals[i % decals.len()];
        let at = (Vec2::new(chance(i, 7, 1.), chance(i, 9, 2.)) - 0.5) * 2. * (HALF - 20.);
        let r = size.max_element() * 0.5;
        if town.lots.iter().all(|l| l.theme == Theme::Parking || !l.rect().inflate(8. + r).contains(at)) && town.props.iter().all(|p| p.at.distance(at) > r + 14.) {
            decal(s, at, size, (chance(i, 11, 3.) * 4.).floor() * FRAC_PI_2 + 0.1, 0.12 + i as f32 * 0.0006, cut);
        }
    }
    (leafy, clay)
}

pub(super) fn setup(mut y: Set, yard: Res<Yard>) {
    let leaves = y.enter();
    let light = yard.light();
    let (leafy, clay) = scenery(&yard.town);
    let mut sheets = vec![y.build(G, leafy, &leaves.0, light, Lay::Whole).1];
    let mut ground = Shape::new(Vec2::ONE);
    lay(&mut ground, (-HALF.x - 10., HALF.x + 10.), (-HALF.y - 12., HALF.y + 2.), 0., [0., 0., 1., 1.] as Cut, Vec2::new(280., 210.), 1.);
    ground.sky();
    sheets.push(y.build(G, ground, &leaves.1, light, Lay::Solid).1);
    y.shade(G, [-HALF, HALF], yard.things(), &[]);
    sheets.push(y.paint(G, clay, light));

    // маски с одинаковой тенью; круг под ногами — только у меня: чужой выдал бы игрока
    let n = yard.reals.len();
    let (me, mine) = (eyes(&y.roster), y.roster.players[eyes(&y.roster)].color);
    let mut troupe = Troupe::new(yard.dolls.len() + n);
    for (k, d) in yard.dolls.iter().enumerate() {
        let id = if k < n { k } else { CROWD_ID + k };
        y.figure(G, id, k, yard.mask, d.pos, Disguised, (k == me).then_some((mine, true)));
        // вполоборота к камере, а не затылком
        troupe.gait[k].yaw = Some(PI + d.face.x * (0.5 + 0.7 * chance(k, 3, 1.)));
    }
    for k in 0..n {
        let look = (y.roster.players[k].character, y.roster.players[k].hat);
        y.figure(G, CROWD_ID + yard.dolls.len() + k, yard.dolls.len() + k, look, yard.dolls[k].pos, Disguised, None);
        troupe.gait[yard.dolls.len() + k].yaw = Some(PI);
    }
    y.commands.insert_resource(troupe);
    y.commands.insert_resource(Look { sheets, out: vec![false; n], down: vec![false; yard.dolls.len()] });
    y.faces(G);

    let full = || Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), ..default() };
    let rim = stamp(&mut y.images, 320, 180, 255, |p| ((p / Vec2::new(16. / 9., 1.)).length() - 0.6).max(0.).powf(1.5) * 1.2);
    y.commands.spawn((Rim, ImageNode::new(rim).with_color(Color::NONE), full(), ZIndex(-2), DespawnOnExit(G)));
    y.commands.spawn((full(), ZIndex(-1), DespawnOnExit(G))).with_children(|c| {
        for k in 0..6 {
            let node = Node { position_type: PositionType::Absolute, width: Val::Px(0.), height: Val::Px(0.), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
            c.spawn((Pointer(k), node, UiTransform::default(), Visibility::Hidden)).with_child(ico(Icon::Arrow, 54., if k == 0 { palette::LAMP } else { palette::RED }));
        }
    });
}

// ---------------------------------------------------------------- лепка

/// Плоское кольцо на земле; `on` — какие из `n` долек видны.
#[allow(clippy::too_many_arguments)]
fn hoop(s: &mut Shape, at: Vec2, r: f32, wide: f32, color: Vec3, kind: f32, z: f32, n: usize, on: impl Fn(usize) -> bool) {
    for i in (0..n).filter(|&i| on(i)) {
        let [a, b] = [i, i + 1].map(|i| Vec2::from_angle(i as f32 / n as f32 * TAU));
        let q = [a * (r + wide * 0.5), b * (r + wide * 0.5), b * (r - wide * 0.5), a * (r - wide * 0.5)].map(|p| (at + p).extend(z));
        s.skin(q, [Vec2::ZERO; 4], Vec3::Z, color, kind);
    }
}

/// «!» над раскрытым: выскочил и дышит.
fn alarm(s: &mut Shape, at: Vec3, t: f32) {
    let k = smooth(t / 0.16) * (1. + 0.45 * (-7. * t).exp()) * (1. + 0.07 * (t * 9.).sin());
    let tf = Transform::from_translation(at + Vec3::Z * (29. + (t * 4.).sin() * 0.8)).with_scale(Vec3::splat(k.max(0.01) * 1.15));
    s.lathe(&tf, &[Vec2::new(0., 0.), Vec2::new(1.4, 0.7), Vec2::new(1.7, 1.6), Vec2::new(1.4, 2.6), Vec2::new(0., 3.2)], 10, ALARM, mark::HELD, 0.55);
    s.lathe(&tf, &[Vec2::new(0., 4.4), Vec2::new(1., 4.5), Vec2::new(2.3, 11.6), Vec2::new(1.4, 12.8), Vec2::new(0., 13.)], 10, ALARM, mark::HELD, 0.55);
}

/// Колокольчик над площадкой: `t` секунд как зазвенел. По земле от него бегут круги.
fn bell(s: &mut Shape, at: Vec2, t: f32) {
    // позвал и поднялся, чтобы не висеть над толпой; круги остаются до конца сбора
    let k = smooth(t / 0.3) * smooth((3.8 - t) / 0.5);
    let round = smooth(t / 0.3) * smooth((GATHER - t) / 0.5);
    let swing = (t * 7.5).sin() * (0.3 + 0.35 * (-0.7 * t).exp());
    let hang = Transform::from_translation(at.extend(64. + (t * 1.7).sin())).with_rotation(Quat::from_rotation_y(swing)).with_scale(Vec3::splat(1.5 * k.max(0.01)));
    let v = |x: f32, y: f32| Vec2::new(x, y);
    let hang = Transform::from_translation(hang.translation + Vec3::Z * 40. * smooth((t - 3.) / 0.8)).with_rotation(hang.rotation).with_scale(hang.scale);
    s.lathe(&hang, &[v(10.4, -19.), v(9.4, -17.6), v(7., -13.), v(6.2, -6.), v(4.2, -2.2), v(0., -0.8)], 18, GOLD, mark::GLOSS, 0.5);
    s.lathe(&hang, &[v(0., -18.4), v(9.8, -18.8)], 18, INK, mark::SOLID, 0.);
    s.lathe(&hang, &[v(0., -1.), v(1.6, -1.), v(1.6, 2.6), v(0., 3.)], 8, GOLD * 0.8, mark::GLOSS, 0.5);
    // язычок отстаёт от юбки
    let tongue = hang.transform_point(Vec3::new(-swing * 9., 0., -20.4));
    s.orb(tongue, Vec3::splat(3. * k.max(0.01)), 6, STEEL * 1.4, mark::GLOSS, 0.5);
    for i in 0..3 {
        let u = (t * 0.55 + i as f32 / 3.).fract();
        hoop(s, at, 8. + 92. * u, 3.6 * (1. - u) * round, GLOW * 1.1, mark::HELD, 0.62 + 0.01 * i as f32, 44, |_| true);
    }
}

/// Уголки вокруг того, кого сейчас достану.
fn sight_on(s: &mut Shape, cam: &Transform, at: Vec3, t: f32) {
    let (x, y, back) = (cam.right().as_vec3(), cam.up().as_vec3(), cam.forward().as_vec3());
    let wide = 1. + 0.05 * (t * 10.).sin();
    for (a, b) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
        let corner = at + Vec3::Z * 13. + (x * a * 10. + y * b * 14.) * wide - back * 6.;
        for (grow, far, color) in [(0.45, 0.4, INK), (0., 0., CREAM * 1.2)] {
            for (long, side) in [(x * -a, y * -b), (y * -b, x * -a)] {
                let p = |u: f32, v: f32| corner + long * u + side * v + back * far;
                s.skin([p(-grow, -grow), p(4.6 + grow, -grow), p(4.6 + grow, 1.1 + grow), p(-grow, 1.1 + grow)], [Vec2::ZERO; 4], -back, color, mark::HELD);
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn paint(
    time: Res<Time>,
    clock: Res<RoundClock>,
    (roster, intents): (Res<Roster>, Res<Intents>),
    (yard, sight, troupe): (Res<Yard>, Res<Sight>, Res<Troupe>),
    (mut look, mut bits): (ResMut<Look>, ResMut<Bits>),
    (mut meshes, mut sheets, mut clays): (ResMut<Assets<Mesh>>, ResMut<Assets<Sheet3d>>, ResMut<Assets<Clay>>),
    critters: Query<(&Critter, &Transform), (Without<Camera2d>, Without<Skin>)>,
    mut cams: Single<&mut Transform, With<Camera2d>>,
    canvases: Query<&Mesh2d, With<Painted>>,
) {
    #[cfg(all(feature = "dvoyniki-bench", target_arch = "wasm32"))]
    let _timer = bench::Timer::new("scenery");
    let (dt, now, t) = (time.delta_secs(), clock.elapsed, time.elapsed_secs());
    let me = eyes(&roster);
    let over = yard.end.over();
    let ghost = yard.out(me);
    let look = &mut *look;
    let mut place = vec![None; yard.dolls.len()];
    for (c, tf) in &critters {
        if let Some(p) = place.get_mut(yard.figure(c.player)) {
            *p = Some(tf.translation);
        }
    }
    let at = |i: usize| place[i].unwrap_or(yard.dolls[i].pos.extend(0.));

    let call = yard.bell(now).filter(|_| !over).map(|(k, lot)| (yard.town.lots[lot].rect().center(), now - BELLS[k - 1]));
    let dark = smooth((now - FINAL) / 1.1);
    yard::relight(yard.lights(call.map(|c| c.0), dark), &look.sheets, &troupe, &mut sheets, &mut clays);

    let mut s = canvas();
    for (k, p) in yard.town.props.iter().enumerate() {
        toy(&mut s, p, t, k);
    }
    if let Some((lot, t)) = call {
        bell(&mut s, lot, t);
    }

    // маска слетает: дым, клочки и искры
    let mut pop = 0f32;
    for (i, r) in yard.reals.iter().enumerate() {
        let bare = r.out.is_some() || over;
        if bare && !look.out[i] {
            let p = if r.out.is_some() { r.fell } else { yard.dolls[i].pos };
            bits.paper(p.extend(20.), 22, &[rgb(roster.players[i].color), CREAM, GOLD]);
            bits.stars(p);
            bits.dust(p, 12);
            (0..5).for_each(|_| bits.smoke(p.extend(14.)));
        }
        look.out[i] = bare;
        if let Some(t) = r.out {
            pop = pop.max((-7. * (now - t).max(0.)).exp() * if i == me { 2.2 } else { 0.5 });
        }
    }
    for (d, was) in yard.dolls.iter().zip(&mut look.down) {
        let down = now < d.down_until;
        if down && !*was {
            bits.stars(d.pos);
            bits.dust(d.pos, 10);
        }
        *was = down;
    }
    bits.step(dt, |_| false);

    for i in yard.left().filter(|_| !over) {
        let p = at(i);
        if yard.exposed(i, now) {
            // из своих глаз «!» над головой не видно: на экране горит кайма
            let since = if now >= FINAL { now - FINAL } else { now - yard.reals[i].exposed + EXPOSED };
            if sight.eyes != Some(i) {
                alarm(&mut s, p, since);
            }
            let u = (t * 1.3 + i as f32 * 0.3).fract();
            hoop(&mut s, p.truncate(), 8. + 9. * u, 2. * (1. - u), ALARM, mark::HELD, 0.6, 28, |_| true);
        }
        // призрак видит, кто настоящий
        if ghost && !yard.exposed(i, now) {
            let color = rgb(roster.players[i].color);
            pin(&mut s, p + Vec3::Z * 27., 1., color, t + i as f32);
            hoop(&mut s, p.truncate(), 9., 1.6, color, mark::HELD, 0.6, 28, |_| true);
        }
    }
    if !ghost && !over && now >= PEACE && now >= yard.reals[me].ready {
        if let Some(j) = yard.target(me, now, intents.get(me).lag) {
            let turn = (t * 9.) as usize;
            hoop(&mut s, at(j).truncate(), 9.4, 1.5, CREAM, mark::HELD, 0.6, 24, |i| (i + turn) % 6 < 4);
            sight_on(&mut s, &cams, at(j), t);
        }
    }
    here(&mut s, &*yard, &sight, &troupe, me, at(me), t);
    bits.draw(&mut s, &cams);
    show(s, &mut meshes, &canvases);

    let sway = cams.right() * (t * 71.).sin() + cams.up() * (t * 93.).cos();
    cams.translation += sway * pop;
}

/// Стрелки к тому, что за краем экрана, и кайма, когда раскрыт я.
#[allow(clippy::type_complexity)]
fn screen(
    (time, clock): (Res<Time>, Res<RoundClock>),
    roster: Res<Roster>,
    yard: Res<Yard>,
    cam: Single<(&Camera, &GlobalTransform)>,
    mut rim: Query<&mut ImageNode, With<Rim>>,
    mut pointers: Query<(&Pointer, &mut Node, &mut UiTransform, &mut Visibility)>,
) {
    let (me, now, over) = (eyes(&roster), clock.elapsed, yard.end.over());
    let (cam, from) = *cam;
    let mut to = vec![yard.bell(now).map(|(_, lot)| yard.town.lots[lot].rect().center().extend(40.))];
    to.extend(yard.left().filter(|&i| i != me && yard.exposed(i, now)).map(|i| Some(yard.dolls[i].pos.extend(20.))));
    for (&Pointer(k), mut node, mut turn, mut vis) in &mut pointers {
        let far = to.get(k).copied().flatten().filter(|&p| !over && cam.world_to_ndc(from, p).is_none_or(|n| n.x.abs() > 0.95 || n.y.abs() > 0.95 || !(0. ..=1.).contains(&n.z)));
        vis.set_if_neq(if far.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some(p) = far else { continue };
        let d = p.truncate() - yard.dolls[me].pos;
        let (right, ahead) = (from.right().truncate().normalize_or(Vec2::X), from.forward().truncate().normalize_or(Vec2::Y));
        let a = d.dot(right).atan2(d.dot(ahead));
        // сверху ниже лиц, снизу выше подсказок
        (node.left, node.top) = (Val::Percent(50. + 45. * a.sin()), Val::Percent(54. - a.cos() * if a.cos() > 0. { 31. } else { 32. }));
        *turn = UiTransform { rotation: Rot2::radians(a), scale: Vec2::splat(1. + 0.12 * (time.elapsed_secs() * 7.).sin()), ..default() };
    }
    let shown = !over && yard.exposed(me, now) && now < FINAL;
    for mut img in &mut rim {
        img.color = palette::RED.with_alpha(if shown { 0.62 + 0.2 * (time.elapsed_secs() * 7.).sin() } else { 0. });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    /// Лепное не вылезает за свои клетки туда, где ходят: иначе чушпан идёт сквозь прилавок.
    #[test]
    fn props_stay_on_their_feet() {
        use Kind::*;
        for kind in [
            Slide, Swing, Sandbox, Carousel, Linen, Domino, Flowers, Dovecote, Bread, Stall, News, Kvass, Cabbage, Greenhouse, Carpet, Bench, Urn, Hedge, Fence, Tyres, Hoop, Transformer, Garages, Sedan, Van, Dumpsters, Crates,
            Container, Pipes,
        ] {
            let (mut s, mut w) = (Shape::new(leaf::LEAF), Shape::new(Vec2::ONE));
            let p = Prop { kind, at: Vec2::ZERO };
            raise(&mut s, &mut w, &p, 1., 0);
            toy(&mut w, &p, 0.4, 0);
            let foot = Vec2::new(kind.foot().0 as f32, kind.foot().1 as f32) * C;
            let room = Rect::new(-foot.x * 0.5, 0., foot.x * 0.5, foot.y).inflate(3.);
            // выше головы нависать можно
            let low = s.triangles().into_iter().chain(w.triangles()).flat_map(|t| t.0).filter(|p| p.z < 18.);
            for p in low {
                assert!(room.contains(p.truncate()), "{kind:?}: {p}");
            }
        }
    }

    /// Свет, мебель и дома собираются на любом дворе, и ни один фонарь не потерян из-за предела в шейдере.
    #[test]
    fn every_town_is_built() {
        for seed in 0..6 {
            let yard = Yard::new(10, &mut GameRng(rand::rngs::StdRng::seed_from_u64(seed)));
            let lamps = yard.town.props.iter().filter(|p| p.kind == Kind::Lamp).count();
            assert!(lamps + town::DOORS.len() <= 24, "{seed}: фонарей {lamps}");
            let (s, w) = scenery(&yard.town);
            println!("{seed}: вершин {} и {}, предметов {}", s.len(), w.len(), yard.town.props.len());
            assert!(s.len() + w.len() < 260_000, "{seed}");
        }
    }
}
