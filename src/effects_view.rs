//! Картинка эффектов из `effects.rs` — одна на все игры. На теле — что с ним; полка слева внизу — что со мной;
//! сам знак тает — сколько ещё. Своими глазами то же видно по краям экрана (`effects.wesl`), середина свободна.
//! Новый эффект — рука в `sign`, край экрана и значок в `effects.wesl`.
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::{camera::visibility::NoFrustumCulling, prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef};

use crate::{
    audio::Sfx,
    common::{Anim, Critter, Roster},
    effects::{Effect, Effects, Held, KNOCK, NONE},
    flow::AppState,
    lobby::LobbySim,
    minigames::balkon::view::Troupe,
    net::Net,
    space::{Shape, Sheet3d, mark},
    ui::{HUD_TEXT, hbox, hud_text},
};

pub fn plugin(app: &mut App) {
    bevy::asset::embedded_asset!(app, "effects.wesl");
    app.add_plugins(UiMaterialPlugin::<Ink>::default())
        .add_systems(Startup, setup)
        // после `EachFrame`: чушпаны и камера уже на местах
        .add_systems(PostUpdate, (body, own).chain().before(TransformSystems::Propagate).before(bevy::ui::UiSystems::Layout).before(bevy::asset::AssetEventSystems));
}

// ---------------------------------------------------------------- вход, жизнь, выход

/// Давно ли эффект взялся и давно ли прошёл: у раунда бесконечных таймеров возраста нет, а звёздам он нужен.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub on: bool,
    pub t: f32,
    off: f32,
    /// Сколько осталось: доля и секунды.
    pub left: f32,
    pub secs: f32,
}
impl Default for Glow {
    fn default() -> Self {
        Glow { on: false, t: 0., off: 9., left: 0., secs: 0. }
    }
}
impl Glow {
    /// Сила: влетает за 0,15 с, уходит за 0,3 с.
    pub fn k(&self) -> f32 {
        ss(0., 0.15, self.t) * if self.on { 1. } else { (1. - self.off / 0.3).max(0.) }
    }
    /// Сейчас погас: перед самым концом мигает.
    fn blink(&self) -> bool {
        self.on && self.secs < 0.7 && (self.secs * 26.).sin() < 0.
    }
    /// Показать меньше нуля не бывает: 0 — нечего рисовать.
    fn seen(&self) -> f32 {
        if self.blink() { 0. } else { self.k() }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glows([Glow; Effect::ALL.len()]);
impl std::ops::Index<Effect> for Glows {
    type Output = Glow;
    fn index(&self, e: Effect) -> &Glow {
        &self.0[e as usize]
    }
}
impl Glows {
    pub fn step(&mut self, held: &Held, dt: f32) {
        if held.paused { return; }
        for (g, e) in self.0.iter_mut().zip(Effect::ALL) {
            if e == Effect::Fast && held.speed_secs() > held.secs(e) {
                self::age(g, true, dt);
                g.secs = held.speed_secs();
                g.left = held.left(Effect::Dizzy);
                continue;
            }
            self::age(g, held.has(e), dt);
            if g.on {
                (g.left, g.secs) = (held.left(e), held.secs(e));
            }
        }
    }
    /// Под общей маской видно только, что лежит и что засекли, и ни у кого не видно, сколько ещё: иначе игрок выдал бы себя.
    pub fn masked(&mut self, marked: bool, down: bool, dt: f32) {
        for (g, e) in self.0.iter_mut().zip(Effect::ALL) {
            self::age(g, e == Effect::Stun && down || e == Effect::Marked && marked, dt);
            (g.left, g.secs) = (1., f32::INFINITY);
        }
    }
}
fn age(g: &mut Glow, on: bool, dt: f32) {
    if on != g.on {
        *if on { &mut g.t } else { &mut g.off } = 0.;
        g.on = on;
    } else {
        (g.t, g.off) = (g.t + dt, g.off + dt);
    }
}

/// Выбыл: лежит, хотя не оглушён. Эффекты ему уже ни к чему — ни на теле, ни на полке.
pub fn out(c: &Critter, held: &Held) -> bool {
    c.anim == Anim::Fail && !held.has(Effect::Stun)
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// Влетело с перебором.
fn pop(t: f32) -> f32 {
    let x = t.clamp(0., 1.) - 1.;
    1. + 2.7 * x * x * x + 1.7 * x * x
}
fn rand(i: usize) -> f32 {
    ((i as f32 * 12.98).sin() * 43758.5).rem_euclid(1.)
}

/// Веко оглушённого: `t` — сколько лежит, `left` — сколько ещё. Зажмурился от удара, потом глаза полуоткрыты и мутные,
/// в середине тяжело моргнул, под конец проморгался. Мёртвый не моргает: у него глаза закрыты.
pub fn lids(t: f32, left: f32) -> f32 {
    let d = t + left;
    let mut keys = vec![(0., 0.), (0.13, 0.), (0.23, 1.), (0.42, 1.), (0.72, 0.5)];
    if d >= 1.5 {
        keys.extend([(d * 0.5, 0.58), (d * 0.5 + 0.14, 1.), (d * 0.5 + 0.26, 1.), (d * 0.5 + 0.5, 0.42)]);
    }
    keys.extend([(d - 0.34, 0.36), (d - 0.27, 1.), (d - 0.18, 0.12), (d - 0.1, 0.95), (d, 0.)]);
    // короткий стан: до конца ближе, чем до середины, — остаются крайние ключи
    let next = keys.iter().rposition(|k| k.0 <= t).map_or(0, |i| i + 1);
    let (Some(a), Some(b)) = (keys.get(next.wrapping_sub(1)), keys.get(next)) else { return keys.last().filter(|k| t >= k.0).map_or(0., |k| k.1) };
    a.1 + (b.1 - a.1) * ss(a.0, b.0, t)
}

// ---------------------------------------------------------------- на теле

/// Где у фигуры голова, ноги и носок: сюда вешают знаки.
#[derive(Clone, Copy, Debug)]
pub struct Hook {
    pub base: Transform,
    pub head: Vec3,
    pub turn: Quat,
    pub toe: Vec3,
    /// Радиус головы и полвысоты глаз.
    pub girth: f32,
    pub eye: f32,
    /// Бежит ли, 0..1, и который круг шага.
    pub run: f32,
    pub step: f32,
    pub knock: f32,
}
impl Hook {
    /// Не чушпан, а вещь, которой он прикинулся: знак висит над ней.
    pub fn thing(base: Transform, size: Vec3, knock: f32) -> Self {
        Hook { base, head: base.translation + Vec3::Z * size.z, turn: base.rotation, toe: base.translation, girth: 0., eye: 0., run: 0., step: 0., knock }
    }
    /// Те же места у двойника в зеркале; `by` размера не меняет.
    pub fn moved(self, by: Transform) -> Self {
        Hook { base: by * self.base, head: by * self.head, turn: by.rotation * self.turn, toe: by * self.toe, ..self }
    }
}

// гуще, чем на экране: плёнка их разбелит
const GOLD: Vec3 = Vec3::new(1., 0.42, 0.);
const RED: Vec3 = Vec3::new(0.85, 0.02, 0.);
const BRICK: Vec3 = Vec3::new(0.62, 0.09, 0.01);
const ROPE: Vec3 = Vec3::new(0.72, 0.5, 0.22);
const CHALK: Vec3 = Vec3::new(0.93, 0.9, 0.8);
const MINT: Vec3 = Vec3::new(0.12, 0.95, 0.42);
const VIOLET: Vec3 = Vec3::new(0.34, 0.12, 1.);
const SWEAT: Vec3 = Vec3::new(0.2, 0.62, 1.);
const ZINC: Vec3 = Vec3::new(0.4, 0.46, 0.47);
const INK: Vec3 = Vec3::new(0.011, 0.0075, 0.0065);

/// Кисть: куда рисуем и откуда смотрим. Всё светится само: знак читается и ночью, и в тени.
struct Pen<'a> {
    s: &'a mut Shape,
    cam: Transform,
    /// Точек экрана на единицу мира в шаге от камеры, при высоте экрана 720.
    scale: f32,
}
impl Pen<'_> {
    /// Во сколько раз увеличить знак размером `size`, чтобы на экране он был не мельче 28 точек.
    fn grow(&self, at: Vec3, size: f32) -> f32 {
        (28. * self.cam.translation.distance(at) / (self.scale * size)).max(1.)
    }
    /// Лента лицом к камере: `wide` — толщина по доле длины.
    fn ribbon(&mut self, pts: &[Vec3], color: Vec3, wide: impl Fn(f32) -> f32) {
        let (eye, last) = (self.cam.translation, pts.len().saturating_sub(1));
        let side = |i: usize| {
            let way = pts[(i + 1).min(last)] - pts[i.saturating_sub(1)];
            way.cross(eye - pts[i]).normalize_or_zero() * wide(i as f32 / last as f32) * 0.5
        };
        for i in 0..last {
            let (a, b, x, y) = (pts[i], pts[i + 1], side(i), side(i + 1));
            self.s.skin([a + x, a - x, b - y, b + y], [Vec2::ZERO; 4], eye - a, color, mark::SIGN);
        }
    }
    /// То же в тушевой обводке.
    fn inked(&mut self, pts: &[Vec3], color: Vec3, wide: f32) {
        let eye = self.cam.translation;
        let back: Vec<Vec3> = pts.iter().map(|p| p + (p - eye).normalize_or_zero() * 0.4).collect();
        self.ribbon(&back, INK, |_| wide + 0.9);
        self.ribbon(pts, color, |_| wide);
    }
    /// Гранёная звезда лицом к камере, чуть вполоборота: видно, что объёмная.
    fn star(&mut self, at: Vec3, r: f32, spin: f32, turn: f32) {
        let q = self.cam.rotation * Quat::from_rotation_y(turn) * Quat::from_rotation_z(spin);
        let (from, sun) = (self.s.len(), (self.cam.rotation * Vec3::new(-0.45, 0.65, 0.6)).normalize());
        for face in [1., -1.] {
            let mid = at + q * Vec3::Z * r * 0.42 * face;
            let p = |k: usize| at + q * Vec2::from_angle(FRAC_PI_2 + k as f32 * PI / 5.).extend(0.) * if k % 2 == 0 { r } else { r * 0.47 };
            for k in 0..10 {
                let (a, b) = (p(k), p(k + 1));
                let out = (a - mid).cross(b - mid).normalize_or_zero() * face;
                self.s.skin([mid, a, b, b], [Vec2::ZERO; 4], out, GOLD * (0.85 + 0.6 * out.dot(sun).max(0.)), mark::SIGN);
            }
        }
        self.s.outline(from, r * 0.3);
    }
    /// «!»: выскочил и дышит.
    fn bang(&mut self, at: Vec3, size: f32) {
        let tf = Transform::from_translation(at).with_scale(Vec3::splat(size.max(0.01)));
        let v = |x: f32, y: f32| Vec2::new(x, y);
        self.s.lathe(&tf, &[v(0., 0.), v(1.4, 0.7), v(1.7, 1.6), v(1.4, 2.6), v(0., 3.2)], 10, RED, mark::SIGN, 0.55);
        self.s.lathe(&tf, &[v(0., 4.4), v(1., 4.5), v(2.3, 11.6), v(1.4, 12.8), v(0., 13.)], 10, RED, mark::SIGN, 0.55);
    }
    /// Кольцо на земле.
    fn ring(&mut self, at: Vec3, r: f32, wide: f32, color: Vec3) {
        for i in 0..32 {
            let [a, b] = [i, i + 1].map(|i| Vec2::from_angle(i as f32 / 32. * TAU).extend(0.));
            self.s.skin([a * (r + wide), b * (r + wide), b * r, a * r].map(|p| at + p), [Vec2::ZERO; 4], Vec3::Z, color, mark::SIGN);
        }
    }

    /// Знаки одной фигуры.
    fn figure(&mut self, hook: &Hook, g: &Glows, t: f32) {
        let calm = 1. - g[Effect::Stun].k();
        for e in Effect::ALL {
            let glow = &g[e];
            let k = glow.k();
            if k > 0. {
                self.sign(e, hook, glow, k, calm, t);
            }
        }
    }
    fn sign(&mut self, e: Effect, p: &Hook, g: &Glow, k: f32, calm: f32, t: f32) {
        let (foot, seen) = (p.base.translation, g.seen());
        let at = |v: Vec3| p.base.transform_point(v);
        match e {
            // Три звезды на наклонной орбите: дальние прячутся за головой, каждая треть стана — минус одна.
            Effect::Stun => {
                let big = self.grow(p.head, 19.);
                let mid = p.head + Vec3::Z * 3.;
                let place = |a: f32| mid + Vec3::new(a.cos(), a.sin() * 0.92, a.cos() * 0.12 - a.sin() * 0.25) * (p.girth + 3.) * big;
                for i in 0..3 {
                    // давно ли эта сорвалась; в конце — все, что ещё кружили
                    let fly = ((1. - g.left - (i as f32 + 1.) / 3.) * g.secs / g.left.max(1e-4)).max(0.) + if g.on { 0. } else { g.off };
                    let size = pop((g.t - 0.12 - i as f32 * 0.06) / 0.22) * (1. - fly / 0.35) * big;
                    if g.t < 0.12 + i as f32 * 0.06 || size <= 0.02 {
                        continue;
                    }
                    let a = t * 3.4 + i as f32 * TAU / 3.;
                    if fly == 0. {
                        let tail: Vec<Vec3> = (0..9).map(|j| place(a - 0.2 - j as f32 * 0.1)).collect();
                        self.ribbon(&tail, GOLD, |u| 1.1 * (1. - u) * big);
                    }
                    self.star(place(a) + Vec3::Z * fly * 26., 2.5 * size, (t * 4. + i as f32 * 2.).sin() * 0.35, (t * 3. + i as f32).sin() * 0.7);
                }
            }
            // Кирпич на верёвке волочится следом, с самого градом пот.
            Effect::Slow => {
                let k = k * calm;
                let hop = p.run * (p.step * PI).sin().abs() * 0.9;
                let (brick, ground) = (at(Vec3::new(5.5 + (p.step * PI).sin(), -19., 0.)).with_z(foot.z + 1.4 + hop), foot.z + 0.4);
                let mid = (p.toe + brick) * 0.5;
                let sag: Vec<Vec3> = (0..=8).map(|i| i as f32 / 8.).map(|u| p.toe.lerp(brick, u * k) - Vec3::Z * (mid.z - ground).min(1.8) * 4. * u * (1. - u)).collect();
                self.inked(&sag, ROPE, 0.7);
                if seen > 0. {
                    let size = 1.25 * pop(g.t / 0.25) * k;
                    let tf = Transform::from_translation(brick).with_rotation(p.base.rotation * Quat::from_rotation_z(0.25 + 0.1 * (p.step * PI).sin()));
                    self.s.bar(&tf, Vec3::new(4., 7., 2.8) * size, BRICK, mark::SIGN, 0.3);
                }
                let right = self.cam.right().as_vec3();
                for i in 0..4 {
                    let h = (t * 0.9 + i as f32 * 0.25).fract();
                    let side = right * if i % 2 == 0 { -1. } else { 1. } * (p.girth + 0.8 + h * 5.);
                    let at = p.head + side + Vec3::Z * (5. + 5. * h - 22. * h * h);
                    let tf = Transform::from_translation(at).with_scale(Vec3::splat((1. - h * 0.5) * k * 1.1));
                    self.s.lathe(&tf, &[Vec2::new(0., -1.), Vec2::new(0.87, -0.5), Vec2::new(1., 0.), Vec2::new(0.87, 0.5), Vec2::new(0., 2.)], 8, SWEAT, mark::SIGN, 0.35);
                }
            }
            // Ведро по самые глаза: красная полоса и стрелки в разные стороны. Купленное сидит на макушке и чистое.
            Effect::Flip => {
                let size = (p.girth + 0.7) / 8.1;
                let drop = (1. - ss(0., 0.18, g.t)) * 14. + (1. - if g.on { 1. } else { k }) * 16.;
                let turn = p.turn * Quat::from_rotation_x(0.1);
                let tf = Transform { translation: p.head + turn * Vec3::new(0., 0.4, drop - p.eye - 0.3), rotation: turn, scale: Vec3::splat(size) };
                let v = |r: f32, z: f32| Vec2::new(r, z);
                self.s.lathe(&tf, &[v(0., 0.3), v(9.3, 0.), v(9.3, 1.), v(8.85, 1.)], 22, ZINC * 0.6, mark::SIGN, 0.4);
                self.s.lathe(&tf, &[v(8.8, 1.), v(8.45, 3.2)], 22, ZINC, mark::SIGN, 0.4);
                self.s.lathe(&tf, &[v(8.45, 3.2), v(7.65, 8.4)], 22, RED, mark::SIGN, 0.4);
                self.s.lathe(&tf, &[v(7.65, 8.4), v(7.1, 12.), v(0., 12.2)], 22, ZINC, mark::SIGN, 0.4);
                let on = |x: f32, z: f32, a: f32| {
                    let r = 8.95 - 0.153 * z + 0.12;
                    tf.transform_point((Vec2::from_angle(FRAC_PI_2 + a - x / r) * r).extend(z))
                };
                for a in [0., PI] {
                    for line in [[(-2.1, 3.9), (-2.1, 5.8), (-2.1, 7.6)], [(-3.7, 6.), (-2.1, 7.7), (-0.5, 6.)], [(2.1, 7.6), (2.1, 5.8), (2.1, 3.9)], [(3.7, 5.5), (2.1, 3.8), (0.5, 5.5)]] {
                        self.ribbon(&line.map(|(x, z)| on(x, z, a)), Vec3::ONE, |_| 0.85 * size);
                    }
                }
            }
            // Спираль крутится за головой, больше чем наполовину над ней: иначе от неё видна одна дуга.
            Effect::Swap if seen > 0. => {
                let (x, y, back) = (self.cam.right().as_vec3(), self.cam.up().as_vec3(), self.cam.forward().as_vec3());
                let (mid, big) = (p.head + back * (p.girth + 1.) + y * p.girth * 1.1, (p.girth + 7.) * self.grow(p.head, 20.) * pop(g.t / 0.25) * k);
                let turn: Vec<Vec3> = (4..=60).map(|i| i as f32 / 60.).map(|u| {
                    let (a, r) = (u * 15. - t * 2.4, u * big);
                    mid + (x * a.cos() + y * a.sin()) * r
                }).collect();
                self.inked(&turn, VIOLET, big * 0.085);
            }
            // По земле бегут круги, над головой «!».
            Effect::Marked => {
                let u = (g.t * 1.3).fract();
                self.ring(foot + Vec3::Z * 0.6, 7. + 11. * u, 2.4 * (1. - u) * k, RED);
                if seen > 0. {
                    let k = pop(g.t / 0.2) * k * (1. + 0.07 * (t * 9.).sin()) * self.grow(p.head, 14.);
                    self.bang(p.head + Vec3::Z * (p.girth + 6. + (t * 4.).sin() * 0.8), k * 0.95);
                }
            }
            // Полосы ветра за спиной: быстрее бежит — ярче.
            Effect::Fast if seen > 0. => {
                for i in 0..9 {
                    let (x, z, h) = ((rand(i) - 0.5) * 15., 2. + rand(i + 20) * 20., (t * 2.6 + rand(i + 40)).fract());
                    let (y, long) = (-5. - h * 20., 13. * (1. - h * 0.4));
                    let wide = 1.1 * k * calm * (1. - h * h) * p.run.max(0.35);
                    self.ribbon(&[0., 0.33, 0.66, 1.].map(|u| at(Vec3::new(x, y - long * u, z))), MINT, |u| wide * (1. - u));
                }
            }
            // Меловой домик лицом к камере: линию стирает время, удар сбивает с неё мел.
            Effect::Safe if seen > 0. => {
                let x = self.cam.right().truncate().normalize_or(Vec2::X).extend(0.);
                let (hit, boil) = (p.knock / KNOCK, (t * 7.) as usize);
                let spot = |v: Vec2, i: usize| {
                    let shake = Vec2::new(rand(i + boil * 13), rand(i * 3 + boil * 7)) * 0.5 - 0.25;
                    let v = v + shake + Vec2::X * hit * (t * 60.).sin() * 0.9;
                    foot + x * v.x + Vec3::Z * v.y.max(0.3)
                };
                const HOUSE: [Vec2; 8] = [Vec2::new(-14.5, 0.3), Vec2::new(-14.5, 24.), Vec2::new(-18., 21.6), Vec2::new(0., 38.), Vec2::new(18., 21.6), Vec2::new(14.5, 24.), Vec2::new(14.5, 0.3), Vec2::new(-14.5, 0.3)];
                let line = walk(&HOUSE, 4.);
                let n = line.len() as f32;
                let (from, to) = (((1. - g.left) * (n - 2.)) as usize, (n * (g.t / 0.25).min(1.)) as usize);
                let line: Vec<Vec3> = line.iter().enumerate().take(to).skip(from).map(|(i, p)| spot(*p, i)).collect();
                self.inked(&line, CHALK, 1. * k);
                if g.left > 0.6 {
                    let pipe: Vec<Vec3> = [(7.5, 31.6), (7.5, 37.), (11.5, 37.), (11.5, 28.)].iter().enumerate().map(|(i, p)| spot(Vec2::from(*p), i + 90)).collect();
                    self.inked(&pipe, CHALK, 0.8 * k);
                }
                for i in 0..(hit > 0.05) as usize * 10 {
                    let (side, q) = (if i % 2 == 0 { 1. } else { -1. }, rand(i + 5) * 1.8 - 0.9);
                    let out = Vec2::new(side * (15. + 9. * (1. - hit) * q.cos()), 13. + q * 14. * (1.3 - hit));
                    let at = foot + x * out.x + Vec3::Z * out.y.max(1.);
                    self.s.orb(at, Vec3::splat((0.4 + rand(i)) * hit), 4, CHALK, mark::SIGN, 0.);
                }
            }
            Effect::Dizzy => {
                let center = p.head + Vec3::Z * (p.girth + 2.);
                for i in 0..3 {
                    let a = t * 3. + TAU * i as f32 / 3.;
                    let tip = center + Vec3::new(a.cos() * 5., a.sin() * 5., (a + t).sin());
                    self.s.orb(tip, Vec3::splat(0.65 * k), 4, if i == 0 { CHALK } else { GOLD }, mark::SIGN, 0.13);
                }
            }
            // мигнули — в этот миг рисовать нечего
            Effect::Swap | Effect::Fast | Effect::Safe => {}
        }
    }
}
/// Ломаная кусками не длиннее `step`.
fn walk(corners: &[Vec2], step: f32) -> Vec<Vec2> {
    let mut line = vec![corners[0]];
    for w in corners.windows(2) {
        let n = (w[0].distance(w[1]) / step).ceil().max(1.) as usize;
        line.extend((1..=n).map(|j| w[0].lerp(w[1], j as f32 / n as f32)));
    }
    line
}

/// Холст со знаками: один на весь мир, живёт всегда.
#[derive(Component)]
struct Canvas;

fn body(
    time: Res<Time<Virtual>>,
    troupe: Option<Res<Troupe>>,
    cam: Single<(&Transform, &Projection), With<Camera2d>>,
    canvas: Single<(&Mesh2d, &mut Visibility), With<Canvas>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (mesh, mut vis) = canvas.into_inner();
    let (tf, lens) = *cam;
    let mut s = Shape::new(Vec2::ONE);
    if let (Some(troupe), Projection::Perspective(lens)) = (troupe, lens) {
        for prop in troupe.props() {
            prop.draw(&mut s);
        }
        let mut pen = Pen { s: &mut s, cam: *tf, scale: 360. / (lens.fov * 0.5).tan() };
        for (hook, glows) in troupe.signs() {
            pen.figure(&hook, glows, time.elapsed_secs());
        }
    }
    vis.set_if_neq(if s.is_empty() { Visibility::Hidden } else { Visibility::Visible });
    if !s.is_empty() {
        let _ = meshes.insert(mesh.id(), s.mesh());
    }
}

// ---------------------------------------------------------------- своими глазами и на полке

/// Рисунок из `effects.wesl`: на весь экран или значок на полке.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct Ink {
    /// Время; что рисуем: −1 — край экрана, иначе номер эффекта; дальше у экрана — веко и удар по домику,
    /// у значка — мигает ли и что с кольцом: 0 — тает, 1 — на весь раунд, 2 — эффект ещё ждёт.
    #[uniform(0)]
    now: Vec4,
    /// Сила, возраст, какая доля прошла, сколько всего секунд.
    #[uniform(1)]
    fx: [Vec4; Effect::ALL.len()],
}
impl UiMaterial for Ink {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(bevy::asset::AssetPath::from_path_buf(bevy::asset::embedded_path!("effects.wesl")).with_source("embedded"))
    }
}

/// Край экрана.
#[derive(Component)]
struct Edge;
/// Место на полке — по номеру эффекта.
#[derive(Component)]
struct Slot(usize);
#[derive(Component)]
struct Shelf;

/// Сторона значка: рамка и поля под её обводку.
const BADGE: f32 = 52.;

fn setup(mut commands: Commands, mut inks: ResMut<Assets<Ink>>, mut meshes: ResMut<Assets<Mesh>>, mut sheets: ResMut<Assets<Sheet3d>>, mut images: ResMut<Assets<Image>>) {
    use bevy::{asset::RenderAssetUsages, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};
    let white = images.add(Image::new_fill(Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, TextureDimension::D2, &[255; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD));
    let mut dot = Shape::new(Vec2::ONE);
    dot.plain([Vec3::Z * -900.; 4], Vec3::ZERO);
    commands.spawn((Canvas, Mesh2d(meshes.add(dot.mesh())), MeshMaterial2d(sheets.add(Sheet3d::new(white))), NoFrustumCulling, Visibility::Hidden));

    let mut ink = |what: f32| MaterialNode(inks.add(Ink { now: Vec4::new(0., what, 0., 0.), fx: [Vec4::ZERO; Effect::ALL.len()] }));
    let full = Node { position_type: PositionType::Absolute, width: Val::Percent(100.), height: Val::Percent(100.), ..default() };
    commands.spawn((Edge, full, ink(-1.), ZIndex(-1), Visibility::Hidden));
    let row = Node { position_type: PositionType::Absolute, left: Val::Px(12.), bottom: Val::Px(54.), ..hbox(18.) };
    commands.spawn((Shelf, row, ZIndex(-1))).with_children(|p| {
        for (i, e) in Effect::ALL.into_iter().enumerate() {
            p.spawn((Slot(i), Node { display: Display::None, ..hbox(5.) }, UiTransform::default())).with_children(|p| {
                p.spawn((Node { width: Val::Px(BADGE), height: Val::Px(BADGE), ..default() }, ink(i as f32)));
                p.spawn(hud_text(e.info().word, 15., HUD_TEXT));
            });
        }
    });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn own(
    time: Res<Time<Virtual>>,
    state: Res<State<AppState>>,
    (effects, roster, lobby, net): (Option<Res<Effects>>, Option<Res<Roster>>, Option<Res<LobbySim>>, Option<Res<Net>>),
    troupe: Option<Res<Troupe>>,
    critters: Query<&Critter>,
    look: Option<ResMut<crate::look::Look>>,
    mut glows: Local<Glows>,
    (mut cam, mut roll): (Single<&mut Transform, With<Camera2d>>, Local<f32>),
    mut names: Query<&mut Text>,
    settings: Res<crate::settings::Settings>,
    mut inks: ResMut<Assets<Ink>>,
    edge: Single<(&MaterialNode<Ink>, &mut Visibility), With<Edge>>,
    mut shelf: Single<&mut Node, (With<Shelf>, Without<Slot>)>,
    mut slots: Query<(&Slot, &mut Node, &mut UiTransform, &Children)>,
    badges: Query<&MaterialNode<Ink>, Without<Edge>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let t = time.elapsed_secs();
    let me = roster.as_ref().and_then(|r| r.me());
    let held = match state.get() {
        AppState::Lobby => lobby.as_ref().zip(net.as_ref()).and_then(|(l, n)| l.player(n.slot)).map(|p| &p.held),
        AppState::MiniGame => effects.as_ref().zip(me).map(|(e, me)| e.of(me)),
        _ => None,
    };
    // в плоских играх лежачий просто споткнулся
    let held = held.filter(|h| troupe.is_none() || !critters.iter().any(|c| Some(c.player) == me && out(c, h)));
    let playing = held.is_some();
    let held = held.unwrap_or(&NONE);
    let levels = held.dizziness();
    // Покачивается горизонт; сама линия прицела и управление остаются на месте.
    *roll += ((levels as f32).min(6.) - *roll) * (1. - (-5. * time.delta_secs()).exp());
    if playing && troupe.is_some() && *roll > 0.001 && !settings.on(crate::settings::Opt::Still) {
        cam.rotate_local_z(0.014 * *roll * ((t * 2.45).sin() + 0.25 * (t * 4.1).sin()));
    }
    let was = *glows;
    glows.step(held, time.delta_secs());
    for e in Effect::ALL {
        // ушёл с экрана — эффект не кончился, а пропал вместе с игрой
        if was[e].on != glows[e].on && playing {
            sfx.write(if glows[e].on { e.info().on } else { e.info().off });
        }
    }
    let fx = Effect::ALL.map(|e| {
        let g = &glows[e];
        let full = if g.secs.is_finite() { g.t + g.secs } else { 1e3 };
        Vec4::new(g.k(), g.t, if g.on { 1. - g.left } else { 1. }, full)
    });

    // край экрана — только когда смотрим из глаз: со стороны всё видно на теле
    let (ink, mut vis) = edge.into_inner();
    let inside = playing && troupe.is_some_and(|t| t.hide.is_some()) && glows.0.iter().any(|g| g.k() > 0.);
    vis.set_if_neq(if inside { Visibility::Visible } else { Visibility::Hidden });
    let stun = &glows[Effect::Stun];
    let lid = if stun.on { lids(stun.t, stun.secs) } else { 0. };
    if inside && let Some(mut ink) = inks.get_mut(&ink.0) {
        let mut fx = fx;
        for (v, g) in fx.iter_mut().zip(&glows.0) {
            v.x = g.seen();
        }
        fx[0].x = stun.k();
        *ink = Ink { now: Vec4::new(t, -1., lid, held.knock / KNOCK), fx };
    }
    // в глазах двоится и к концу сходится
    if let Some(mut look) = look {
        let two = if inside && stun.on { ss(0.1, 0.28, stun.t) * (1. - ss(0.3, 0.8 * (stun.t + stun.secs), stun.t)) } else { 0. };
        if look.twin != two {
            look.twin = two;
        }
    }

    // в подвале левый край занят столбиком клавиш
    let left = Val::Px(if *state.get() == AppState::Lobby { 210. } else { 12. });
    if shelf.left != left {
        shelf.left = left;
    }
    for (slot, mut node, mut tf, kids) in &mut slots {
        let (e, g) = (Effect::ALL[slot.0], &glows.0[slot.0]);
        let waits = playing && !g.on && held.waiting(e);
        let k = if waits { 1. } else { g.k() };
        let show = if k > 0. { Display::Flex } else { Display::None };
        if node.display != show {
            node.display = show;
        }
        if k <= 0. {
            continue;
        }
        tf.scale = Vec2::splat(if waits { 1. } else { (pop(g.t / 0.2) * if g.on { 1. } else { k }).max(0.01) });
        if g.on && matches!(e, Effect::Dizzy | Effect::Fast) && let Ok(mut label) = names.get_mut(kids[1]) {
            let word = if e == Effect::Dizzy {
                format!("кружится ×{}", levels.max(1))
            } else {
                format!("быстро +{:.0}%", (held.pace() / if held.has(Effect::Slow) { crate::effects::SLOW } else { 1. } - 1.) * 100.)
            };
            if label.0 != word { label.0 = word; }
        }
        let ring = if waits { 2. } else if g.on && g.secs.is_infinite() { 1. } else { 0. };
        for ink in kids.iter().filter_map(|c| badges.get(c).ok()) {
            if let Some(mut ink) = inks.get_mut(&ink.0) {
                *ink = Ink { now: Vec4::new(t, slot.0 as f32, g.blink() as u8 as f32, ring), fx };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Зажмурился от удара, лежит с полуоткрытыми глазами и встаёт с открытыми — при любой длине стана.
    #[test]
    fn stunned_lids_close_and_open() {
        for d in [0.6, 1., 1.4, 2., 5.] {
            let at = |t: f32| lids(t, d - t);
            assert_eq!((at(0.), at(d)), (0., 0.), "{d}");
            assert!((0..=100).all(|i| (0. ..=1.).contains(&at(d * i as f32 / 100.))));
            assert!((0..=100).any(|i| at(d * i as f32 / 100.) > 0.9), "{d}");
        }
        assert!((0.3..0.7).contains(&lids(1., 1000.)));
    }

    /// У каждого эффекта в `effects.wesl` есть свой номер, край экрана и значок на полке.
    #[test]
    fn every_effect_is_drawn() {
        let ink = include_str!("effects.wesl");
        for (i, e) in Effect::ALL.iter().enumerate() {
            let name = format!("{e:?}").to_uppercase();
            for part in [format!("const {name} = {i};"), format!("fx[{name}]"), format!("what == {name}")] {
                assert!(ink.contains(&part), "в effects.wesl нет «{part}»");
            }
        }
    }

    /// Влетает, живёт, перед концом мигает и уходит за 0,3 с; на весь раунд — не мигает.
    #[test]
    fn glow_comes_and_goes() {
        let (mut held, mut g) = (Held::default(), Glows::default());
        held.add(Effect::Slow, 2.);
        held.add(Effect::Fast, f32::INFINITY);
        let dt = 1. / 60.;
        let mut seen = vec![];
        for _ in 0..150 {
            g.step(&held, dt);
            held.tick(dt);
            seen.push((g[Effect::Slow].k(), g[Effect::Slow].blink()));
            assert!(!g[Effect::Fast].blink());
        }
        assert!(seen[0].0 < 0.1 && seen[60] == (1., false));
        assert!(seen[79..120].iter().any(|s| s.1) && seen[149].0 == 0.);
    }
}
