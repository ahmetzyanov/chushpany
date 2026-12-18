//! «Шашлык соседа»: пары воруют сосиски с мангала, злая дворняга охраняет.
//! Вид сверху. Один дразнит собаку (Shift), второй таскает сосиски (Пробел) в свою миску.
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::{on_screen, playing, Game};
use crate::art::{self, Art};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;

const G: Game = Game::Shashlyk;

// ---------------------------------------------------------------- рисовалка (общая для моих игр)

/// Цвет палитры в байты.
pub(super) fn rgb(c: Color) -> [u8; 3] {
    let s = c.to_srgba();
    [(s.red * 255.0).round() as u8, (s.green * 255.0).round() as u8, (s.blue * 255.0).round() as u8]
}

/// Простой холст для пиксель-арта: прямоугольники, дизеринг, линии, автоконтур.
pub(super) struct Canvas {
    pub w: i32,
    pub h: i32,
    px: Vec<u8>,
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        Canvas { w, h, px: vec![0; (w * h * 4) as usize] }
    }
    pub fn set(&mut self, x: i32, y: i32, c: [u8; 3]) {
        self.set_a(x, y, c, 255);
    }
    pub fn set_a(&mut self, x: i32, y: i32, c: [u8; 3], a: u8) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = ((y * self.w + x) * 4) as usize;
        self.px[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], a]);
    }
    pub fn alpha(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return 0;
        }
        self.px[((y * self.w + x) * 4 + 3) as usize]
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }
    /// Шахматка: закрашивает только клетки с (x+y)%2 == par.
    pub fn dither(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3], par: i32) {
        for yy in y..y + h {
            for xx in x..x + w {
                if (xx + yy).rem_euclid(2) == par {
                    self.set(xx, yy, c);
                }
            }
        }
    }
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 3]) {
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
        let (mut x, mut y, mut err) = (x0, y0, dx + dy);
        loop {
            self.set(x, y, c);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }
    /// Заполненный эллипс.
    pub fn ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, c: [u8; 3]) {
        for yy in -ry..=ry {
            for xx in -rx..=rx {
                let f = (xx * xx) as f32 / ((rx * rx).max(1)) as f32 + (yy * yy) as f32 / ((ry * ry).max(1)) as f32;
                if f <= 1.0 {
                    self.set(cx + xx, cy + yy, c);
                }
            }
        }
    }
    /// Тёмный контур вокруг всего непрозрачного.
    pub fn outline(&mut self, k: [u8; 3]) {
        let snap: Vec<u8> = (0..self.w * self.h).map(|i| self.px[(i * 4 + 3) as usize]).collect();
        let at = |x: i32, y: i32| -> bool { x >= 0 && y >= 0 && x < self.w && y < self.h && snap[(y * self.w + x) as usize] > 0 };
        let mut marks = vec![];
        for y in 0..self.h {
            for x in 0..self.w {
                if !at(x, y) && (at(x - 1, y) || at(x + 1, y) || at(x, y - 1) || at(x, y + 1)) {
                    marks.push((x, y));
                }
            }
        }
        for (x, y) in marks {
            self.set(x, y, k);
        }
    }
    pub fn image(self, images: &mut Assets<Image>) -> Handle<Image> {
        images.add(art::rgba_image(self.w as u32, self.h as u32, self.px))
    }
}

/// Цифры 3×5 для счётчиков в мире.
pub(super) const DIGITS: [[&str; 5]; 10] = [
    ["111", "101", "101", "101", "111"],
    ["010", "110", "010", "010", "111"],
    ["111", "001", "111", "100", "111"],
    ["111", "001", "111", "001", "111"],
    ["101", "101", "111", "001", "001"],
    ["111", "100", "111", "001", "111"],
    ["111", "100", "111", "101", "111"],
    ["111", "001", "010", "010", "010"],
    ["111", "101", "111", "101", "111"],
    ["111", "101", "111", "001", "111"],
];

pub(super) fn digit_images(images: &mut Assets<Image>) -> Vec<Handle<Image>> {
    DIGITS
        .iter()
        .map(|g| {
            let mut c = Canvas::new(5, 7);
            for (y, row) in g.iter().enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    if ch == '1' {
                        c.set(x as i32 + 1, y as i32 + 1, [255, 255, 255]);
                    }
                }
            }
            c.outline(art::K);
            c.image(images)
        })
        .collect()
}

// ---------------------------------------------------------------- константы

const MIN: Vec2 = Vec2::new(-152.0, -84.0);
const MAX: Vec2 = Vec2::new(152.0, 46.0);
const RUN: f32 = 64.0;
const RUN_CARRY: f32 = 43.0;
const GRAB_R: f32 = 22.0;
const BOWL_R: f32 = 18.0;
const TEASE_R: f32 = 38.0;
const TEASE_TIME: f32 = 3.0;
const TEASE_CD: f32 = 3.5;
const STEAL_TIME: f32 = 1.5;
const STOCK_MAX: u32 = 5;

const TEAM_COLORS: [Color; 4] = [palette::LAMP, palette::SKY_BLUE, palette::RED, Color::srgb(0.56, 0.82, 0.48)];
const TEAM_NAMES: [&str; 4] = ["Жёлтые", "Синие", "Красные", "Зелёные"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Carrier,
    Distract,
    Solo,
}

#[derive(Clone)]
struct P {
    pos: Vec2,
    team: usize,
    carrying: bool,
    tease_cd: f32,
    immune: f32,
    dragged: bool,
    delivered: u32,
    teases: u32,
    steals: u32,
    steal_t: f32,
    facing_left: bool,
    moving: bool,
    // для ботов
    role: Role,
    think: f32,
    wait: f32,
    lure: f32,
    want_steal: Option<usize>,
    wander: Vec2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum DogMode {
    #[default]
    Idle,
    Windup,
    Lunge,
    Drag,
    Cooldown,
}

#[derive(Default, Clone)]
struct Dog {
    pos: Vec2,
    mode: DogMode,
    t: f32,
    target: Option<usize>,
    victim: Option<usize>,
    lunge_dir: Vec2,
    teaser: Option<usize>,
    tease_until: f32,
    facing_left: bool,
    moving: bool,
    bark_cd: f32,
    anim_t: f32,
    eat_t: f32,
}

#[derive(Resource, Default, Clone)]
struct Sh {
    ps: Vec<P>,
    teams: Vec<Vec<usize>>,
    score: Vec<i32>,
    stolen_total: u32,
    stock: u32,
    refill: f32,
    mangal: Vec2,
    kennel: Vec2,
    bowls: Vec<Vec2>,
    bushes: Vec<Vec2>,
    ground: Vec<(Vec2, Entity)>,
    dog: Dog,
    t: f32,
    over: Option<f32>,
    sent: bool,
    rot: Vec<usize>,
    rot_t: Vec<f32>,
    human_team: Option<usize>,
}

impl Sh {
    /// Злость собаки 0..1: больше пар и больше украденного = быстрее.
    fn anger(&self) -> f32 {
        let teams = self.teams.len().max(2) as f32;
        (((teams - 2.0) * 0.12) + self.stolen_total as f32 * 0.035).min(1.0)
    }
    fn dog_speed(&self) -> f32 {
        48.0 + self.anger() * 24.0
    }
    fn obstacles(&self) -> Vec<(Vec2, f32)> {
        let mut v = vec![(self.mangal, 13.0), (self.kennel + Vec2::new(0.0, 4.0), 12.0)];
        for b in &self.bushes {
            v.push((*b + Vec2::new(0.0, 3.0), 9.0));
        }
        v
    }
}

// ---------------------------------------------------------------- компоненты

#[derive(Component, Clone)]
struct ShP(usize);
#[derive(Component, Clone)]
struct CarrySausage(usize);
#[derive(Component, Clone)]
struct StealBar(usize, bool);
#[derive(Component, Clone)]
struct DogSprite;
#[derive(Component, Clone)]
struct DogMark;
#[derive(Component, Clone)]
struct MangalSausage(u32);
#[derive(Component, Clone)]
struct BowlSausage(usize, i32);
#[derive(Component, Clone)]
struct BowlDigit(usize, u8);

#[derive(Resource, Clone)]
struct ShArt {
    sausage: Handle<Image>,
    dog: [Handle<Image>; 4],
    digits: Vec<Handle<Image>>,
}

// ---------------------------------------------------------------- спрайты

fn sausage_img(images: &mut Assets<Image>) -> Handle<Image> {
    let mut c = Canvas::new(10, 5);
    c.rect(1, 1, 8, 3, [0xc0, 0x5a, 0x44]);
    c.rect(2, 1, 6, 1, [0xe8, 0x8a, 0x6a]);
    c.set(4, 3, [0x7a, 0x3a, 0x30]);
    c.set(6, 3, [0x7a, 0x3a, 0x30]);
    c.outline(art::K);
    c.image(images)
}

/// Дворняга сбоку, морда вправо. frame: 0,1 бег, 2 бросок (пасть открыта), 3 лежит.
fn dog_img(images: &mut Assets<Image>, frame: u8) -> Handle<Image> {
    let mut c = Canvas::new(34, 22);
    let a = [0xa8, 0x82, 0x58]; // шерсть
    let d = [0x6b, 0x52, 0x3a]; // пятна, уши
    let b = [0xd0, 0xb4, 0x8a]; // пузо
    let n = [0x2a, 0x20, 0x22];
    let red = rgb(palette::RED);
    let lie = frame == 3;
    let dy = if lie { 4 } else { 0 };
    // хвост
    if lie {
        c.rect(2, 13, 5, 2, a);
    } else {
        for k in 0..4 {
            c.rect(3 + k, 5 + k, 2, 2, a);
        }
    }
    // туловище
    c.rect(6, 8 + dy, 17, 7, a);
    c.rect(8, 13 + dy, 13, 2, b);
    c.rect(10, 8 + dy, 6, 3, d);
    c.rect(17, 11 + dy, 3, 2, d);
    // голова
    let hy = if frame == 2 { 5 } else { 3 } + dy;
    c.rect(21, hy, 8, 8, a);
    c.rect(28, hy + 3, 4, 4, a);
    c.rect(31, hy + 3, 1, 2, n); // нос
    c.rect(20, hy - 1, 3, 6, d); // ухо
    c.set(26, hy + 2, [255, 255, 255]);
    c.set(27, hy + 2, n);
    // брови злые
    c.set(25, hy + 1, n);
    c.set(26, hy + 1, n);
    if frame == 2 {
        // пасть открыта, зубы
        c.rect(27, hy + 7, 5, 2, [0x8a, 0x2a, 0x30]);
        c.set(28, hy + 7, [255, 255, 255]);
        c.set(30, hy + 7, [255, 255, 255]);
        c.rect(26, hy + 9, 6, 1, a);
    } else {
        c.rect(27, hy + 7, 4, 1, n);
    }
    // ошейник с обрывком цепи
    c.rect(20, hy + 4, 2, 5, red);
    c.set(19, hy + 9, rgb(palette::CURB));
    c.set(18, hy + 10, rgb(palette::CURB));
    // лапы
    if !lie {
        let (o1, o2) = match frame {
            0 => (0, 1),
            1 => (1, 0),
            _ => (-1, 1),
        };
        for (x, o) in [(7, o1), (11, o2), (17, o2), (21, o1)] {
            c.rect(x + o, 15, 2, 5, a);
            c.rect(x + o, 19, 2, 1, d);
        }
    } else {
        c.rect(24, 18, 6, 2, a);
    }
    c.outline(art::K);
    c.image(images)
}

fn mangal_img(images: &mut Assets<Image>) -> Handle<Image> {
    let mut c = Canvas::new(34, 22);
    let steel = [0x3a, 0x35, 0x40];
    let steel_l = [0x5b, 0x56, 0x6a];
    // ножки
    c.rect(4, 13, 2, 8, steel);
    c.rect(28, 13, 2, 8, steel);
    c.rect(15, 13, 2, 6, steel);
    // короб
    c.rect(2, 5, 30, 9, steel_l);
    c.rect(2, 5, 30, 1, rgb(palette::CURB));
    for x in (5..30).step_by(5) {
        c.rect(x, 9, 2, 2, steel);
    }
    // угли
    c.rect(3, 3, 28, 3, [0x6a, 0x22, 0x20]);
    c.dither(3, 3, 28, 3, rgb(palette::AMBER), 0);
    c.dither(4, 3, 26, 1, rgb(palette::RED), 1);
    // шампуры
    for x in [6, 13, 20, 27] {
        c.rect(x, 2, 1, 4, rgb(palette::CURB));
    }
    c.outline(art::K);
    c.image(images)
}

fn kennel_img(images: &mut Assets<Image>) -> Handle<Image> {
    let mut c = Canvas::new(30, 28);
    let wood = [0x8a, 0x5e, 0x3c];
    let wood_d = [0x6a, 0x46, 0x2c];
    c.rect(3, 11, 24, 16, wood);
    for y in (13..27).step_by(4) {
        c.rect(3, y, 24, 1, wood_d);
    }
    // крыша
    for k in 0..10 {
        c.rect(14 - k - 1, 2 + k, 2 * k + 4, 1, rgb(palette::RUST));
    }
    c.rect(1, 11, 28, 2, [0x7a, 0x3a, 0x30]);
    // лаз
    c.rect(10, 16, 10, 11, [0x1e, 0x1a, 0x22]);
    c.rect(11, 15, 8, 1, [0x1e, 0x1a, 0x22]);
    // табличка
    c.rect(11, 12, 8, 2, rgb(palette::CREAM));
    c.outline(art::K);
    c.image(images)
}

fn bowl_img(images: &mut Assets<Image>) -> Handle<Image> {
    let mut c = Canvas::new(18, 8);
    c.rect(1, 2, 16, 3, [0x9a, 0xa4, 0xb0]);
    c.rect(3, 5, 12, 2, [0x6a, 0x74, 0x80]);
    c.rect(2, 1, 14, 1, [0xd0, 0xd8, 0xe0]);
    c.outline(art::K);
    c.image(images)
}

fn rug_img(images: &mut Assets<Image>, col: Color) -> Handle<Image> {
    let mut c = Canvas::new(30, 18);
    let t = rgb(col);
    let dark = [(t[0] as f32 * 0.6) as u8, (t[1] as f32 * 0.6) as u8, (t[2] as f32 * 0.6) as u8];
    c.rect(0, 0, 30, 18, dark);
    c.dither(2, 2, 26, 14, t, 0);
    c.rect(2, 2, 26, 1, t);
    c.rect(2, 15, 26, 1, t);
    c.image(images)
}

fn team_ring_img(images: &mut Assets<Image>) -> Handle<Image> {
    let mut c = Canvas::new(20, 7);
    for x in 4..16 {
        c.set(x, 0, [255, 255, 255]);
        c.set(x, 6, [255, 255, 255]);
    }
    for (x, y) in [(2, 1), (3, 1), (16, 1), (17, 1), (1, 2), (18, 2), (0, 3), (19, 3), (1, 4), (18, 4), (2, 5), (3, 5), (16, 5), (17, 5)] {
        c.set(x, y, [255, 255, 255]);
    }
    c.image(images)
}

fn bush_img(images: &mut Assets<Image>) -> Handle<Image> {
    let mut c = Canvas::new(24, 18);
    let g = [0x3f, 0x6a, 0x40];
    c.ellipse(12, 10, 10, 6, g);
    c.ellipse(8, 7, 5, 4, g);
    c.ellipse(15, 6, 6, 4, g);
    c.dither(4, 3, 16, 6, rgb(palette::BIN_GREEN), 0);
    c.set(7, 6, rgb(palette::RED));
    c.set(15, 9, rgb(palette::RED));
    c.set(11, 4, rgb(palette::RED));
    c.outline(art::K);
    c.image(images)
}

fn mark_img(images: &mut Assets<Image>) -> Handle<Image> {
    let mut c = Canvas::new(5, 10);
    c.rect(1, 1, 3, 5, rgb(palette::RED));
    c.rect(1, 7, 3, 2, rgb(palette::RED));
    c.outline(art::K);
    c.image(images)
}

/// Задник: небо, панельки за забором, забор, трава соседского участка.
fn backdrop(images: &mut Assets<Image>, sh: &Sh) -> Handle<Image> {
    let mut c = Canvas::new(320, 180);
    let mut r = crate::scenery::Lcg(31);
    // небо
    let bands = [palette::NIGHT, palette::DUSK, palette::PLUM];
    for (i, col) in bands.iter().enumerate() {
        c.rect(0, i as i32 * 8, 320, 9, rgb(*col));
        if i > 0 {
            c.dither(0, i as i32 * 8 - 1, 320, 1, rgb(*col), 0);
        }
    }
    for _ in 0..25 {
        let x = (r.next() * 320.0) as i32;
        let y = (r.next() * 14.0) as i32;
        c.set(x, y, rgb(palette::CREAM));
    }
    // дома вдали
    let pd = rgb(palette::PANEL_DARK);
    for (x, y, w) in [(4, 6, 60), (80, 10, 44), (190, 4, 70), (270, 12, 50)] {
        c.rect(x, y, w, 30 - y, pd);
        let mut yy = y + 3;
        while yy < 24 {
            let mut xx = x + 3;
            while xx < x + w - 3 {
                if r.next() < 0.3 {
                    c.rect(xx, yy, 3, 2, rgb(palette::LAMP));
                }
                xx += 6;
            }
            yy += 5;
        }
    }
    // забор
    let wood = [0x7a, 0x5a, 0x40];
    let wood_l = [0x94, 0x70, 0x50];
    let wood_d = [0x4a, 0x36, 0x2a];
    c.rect(0, 26, 320, 18, wood_d);
    let mut x = 0;
    while x < 320 {
        let top = 22 + (r.next() * 3.0) as i32;
        c.rect(x, top, 6, 44 - top, wood);
        c.rect(x, top, 1, 44 - top, wood_l);
        c.set(x + 2, top - 1, wood);
        c.set(x + 3, top - 1, wood);
        x += 7;
    }
    c.rect(0, 29, 320, 2, wood_d);
    c.rect(0, 39, 320, 2, wood_d);
    // трава
    let grass = [0x52, 0x6e, 0x38];
    let grass_d = [0x42, 0x5c, 0x30];
    let grass_l = rgb(palette::GRASS);
    c.rect(0, 44, 320, 136, grass);
    c.rect(0, 44, 320, 2, grass_d);
    for _ in 0..500 {
        let x = (r.next() * 320.0) as i32;
        let y = 46 + (r.next() * 134.0) as i32;
        let col = if r.next() < 0.5 { grass_d } else { grass_l };
        c.set(x, y, col);
        if r.next() < 0.3 {
            c.set(x, y - 1, col);
        }
    }
    // одуванчики
    for _ in 0..18 {
        let x = (r.next() * 320.0) as i32;
        let y = 50 + (r.next() * 128.0) as i32;
        c.set(x, y, rgb(palette::CREAM));
    }
    let to_scr = |p: Vec2| -> (i32, i32) { ((p.x + 160.0).round() as i32, (90.0 - p.y).round() as i32) };
    // вытоптанная земля у мангала и тропинка к будке
    let (mx, my) = to_scr(sh.mangal);
    let mud = rgb(palette::MUD);
    for yy in -14i32..=14 {
        for xx in -30..=30 {
            let f = (xx * xx) as f32 / 900.0 + (yy * yy) as f32 / 196.0;
            if f < 0.65 {
                c.set(mx + xx, my + yy, mud);
            } else if f < 1.0 && (xx + yy).rem_euclid(2) == 0 {
                c.set(mx + xx, my + yy, mud);
            }
        }
    }
    let (kx, ky) = to_scr(sh.kennel);
    for k in 0..40 {
        let t = k as f32 / 40.0;
        let px = (kx as f32 + (mx - kx) as f32 * t) as i32;
        let py = (ky as f32 + (my - ky) as f32 * t) as i32;
        if k % 2 == 0 {
            c.dither(px - 2, py - 1, 4, 3, mud, 0);
        }
    }
    // отсвет углей (дизеринг)
    for yy in -22i32..=22 {
        for xx in -40..=40 {
            let f = (xx * xx) as f32 / 1600.0 + (yy * yy) as f32 / 484.0;
            if f < 1.0 && f > 0.5 && (xx + yy).rem_euclid(3) == 0 {
                c.set(mx + xx, my + yy, [0xa0, 0x80, 0x48]);
            }
        }
    }
    c.image(images)
}

// ---------------------------------------------------------------- раскладка

fn layout(teams: usize) -> (Vec2, Vec2, Vec<Vec2>, Vec<Vec2>) {
    let v = Vec2::new;
    match teams {
        0..=2 => (v(0.0, -4.0), v(-58.0, 36.0), vec![v(-134.0, -16.0), v(134.0, -16.0)], vec![v(-66.0, -54.0), v(66.0, -54.0)]),
        // миски на равном расстоянии от мангала
        3 => (v(0.0, 22.0), v(-66.0, 36.0), vec![v(-100.0, -6.0), v(100.0, -6.0), v(0.0, -78.0)], vec![v(-70.0, -54.0), v(70.0, -54.0)]),
        _ => (v(0.0, -12.0), v(-58.0, 36.0), vec![v(-134.0, 30.0), v(134.0, 30.0), v(-134.0, -70.0), v(134.0, -70.0)], vec![v(-70.0, -36.0), v(70.0, 14.0)]),
    }
}

fn make_teams(n: usize, rng: &mut GameRng) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..n).collect();
    rng.shuffle(&mut order);
    if n <= 3 {
        return order.into_iter().map(|i| vec![i]).collect();
    }
    // пары, лишние — в тройки; мисок на поле 4, поэтому команд не больше 4 (10 игроков: 3+3+2+2)
    let k = (n / 2).min(TEAM_NAMES.len());
    let mut teams = vec![Vec::new(); k];
    for (j, i) in order.into_iter().enumerate() {
        teams[j % k].push(i);
    }
    teams
}

// ---------------------------------------------------------------- создание сцены

#[allow(clippy::too_many_arguments)]
fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut rng: ResMut<GameRng>) {
    let n = roster.len();
    let mut teams = make_teams(n, &mut rng);
    let (mut mangal, kennel, bowls, bushes) = layout(teams.len());
    // тройке достаётся дальняя миска: мангал сдвинут к парам
    if let Some(k) = teams.iter().position(|t| t.len() == 3) {
        if teams.len() <= 3 {
            teams.swap(0, k);
            mangal.x += if teams.len() == 2 { 32.0 } else { 12.0 };
        }
    }
    let mut sh = Sh {
        teams: teams.clone(),
        score: vec![0; teams.len()],
        stock: STOCK_MAX,
        refill: 0.0,
        mangal,
        kennel,
        bowls: bowls.clone(),
        bushes: bushes.clone(),
        rot: (0..teams.len()).map(|_| rng.int(0, 3) as usize).collect(),
        rot_t: (0..teams.len()).map(|_| rng.range(8.0, 12.0)).collect(),
        ..default()
    };
    sh.dog.pos = kennel + Vec2::new(0.0, -14.0);
    sh.dog.facing_left = false;
    let mut team_of = vec![0usize; n];
    for (t, members) in teams.iter().enumerate() {
        for &i in members {
            team_of[i] = t;
        }
    }
    sh.human_team = roster.me().and_then(|h| team_of.get(h).copied());
    for i in 0..n {
        let t = team_of[i];
        let k = teams[t].iter().position(|&m| m == i).unwrap_or(0) as f32;
        let b = bowls[t];
        let toward = (mangal - b).normalize_or_zero();
        let side = Vec2::new(-toward.y, toward.x);
        let pos = (b + toward * 18.0 + side * (k - 0.5) * 14.0).clamp(MIN, MAX);
        let role = if teams[t].len() == 1 { Role::Solo } else { Role::Carrier };
        sh.ps.push(P {
            pos,
            team: t,
            carrying: false,
            tease_cd: 0.0,
            immune: 0.0,
            dragged: false,
            delivered: 0,
            teases: 0,
            steals: 0,
            steal_t: 0.0,
            facing_left: pos.x > 0.0,
            moving: false,
            role,
            think: rng.range(0.0, 1.0),
            wait: 0.0,
            lure: 0.0,
            want_steal: None,
            wander: Vec2::ZERO,
        });
    }

    let scope = DespawnOnExit(G);
    let bg = backdrop(&mut images, &sh);
    commands.spawn((Sprite::from_image(bg), Transform::from_xyz(0.0, 0.0, 0.0), scope.clone()));

    let sausage = sausage_img(&mut images);
    let dog = [dog_img(&mut images, 0), dog_img(&mut images, 1), dog_img(&mut images, 2), dog_img(&mut images, 3)];
    let digits = digit_images(&mut images);
    let ring = team_ring_img(&mut images);
    let mark = mark_img(&mut images);

    // мангал и сосиски на нём
    let mimg = mangal_img(&mut images);
    commands.spawn((Sprite::from_image(mimg), Anchor::BOTTOM_CENTER, Transform::from_translation(mangal.extend(10.0)), YSort { base: 10.0 }, scope.clone())).with_children(|p| {
        for k in 0..STOCK_MAX {
            let x = -12.0 + k as f32 * 6.0;
            p.spawn((MangalSausage(k), Sprite { image: sausage.clone(), ..default() }, Transform::from_xyz(x, 18.0 + (k % 2) as f32, 0.1).with_rotation(Quat::from_rotation_z(1.2))));
        }
    });
    // будка
    let kimg = kennel_img(&mut images);
    commands.spawn((Sprite::from_image(kimg), Anchor::BOTTOM_CENTER, Transform::from_translation(kennel.extend(10.0)), YSort { base: 10.0 }, scope.clone()));
    // кусты
    let bimg = bush_img(&mut images);
    for b in &bushes {
        commands.spawn((Sprite::from_image(bimg.clone()), Anchor::BOTTOM_CENTER, Transform::from_translation(b.extend(10.0)), YSort { base: 10.0 }, scope.clone()));
    }
    // миски команд
    let bowl = bowl_img(&mut images);
    for (t, b) in bowls.iter().enumerate() {
        let rug = rug_img(&mut images, TEAM_COLORS[t % 4]);
        commands.spawn((Sprite::from_image(rug), Transform::from_translation(b.extend(2.0)), scope.clone()));
        commands.spawn((Sprite::from_image(bowl.clone()), Transform::from_translation((*b + Vec2::new(0.0, -2.0)).extend(3.0)), scope.clone())).with_children(|p| {
            for k in 0..8 {
                let x = [-4.0, 3.0, -1.0, 5.0, -5.0, 1.0, -2.0, 4.0][k];
                let y = [2.0, 2.0, 4.0, 4.0, 5.0, 6.0, 7.0, 8.0][k];
                p.spawn((BowlSausage(t, k as i32), Sprite { image: sausage.clone(), ..default() }, Transform::from_xyz(x, y, 0.1 + k as f32 * 0.01), Visibility::Hidden));
            }
        });
        for d in 0..2u8 {
            let x = b.x + if d == 0 { -3.0 } else { 3.0 };
            commands.spawn((BowlDigit(t, d), Sprite { image: digits[0].clone(), color: TEAM_COLORS[t % 4], ..default() }, Transform::from_xyz(x, b.y + 14.0, 30.0), scope.clone()));
        }
    }
    // собака
    commands
        .spawn((DogSprite, Sprite::from_image(dog[3].clone()), Anchor::BOTTOM_CENTER, Transform::from_translation(sh.dog.pos.extend(10.0)), YSort { base: 10.0 }, Visibility::default(), scope.clone()))
        .with_children(|p| {
            p.spawn((Sprite { image: art.shadow.clone(), color: Color::srgba(1., 1., 1., 0.35), custom_size: Some(Vec2::new(24.0, 4.0)), ..default() }, Transform::from_xyz(0.0, 1.0, -0.2)));
            p.spawn((DogMark, Sprite::from_image(mark), Transform::from_xyz(8.0, 30.0, 1.0), Visibility::Hidden));
        });
    // зверьки
    for i in 0..n {
        let e = spawn_critter(&mut commands, &art, &roster, i, sh.ps[i].pos);
        let t = sh.ps[i].team;
        commands.entity(e).insert((ShP(i), scope.clone())).with_children(|p| {
            p.spawn((Sprite { image: ring.clone(), color: TEAM_COLORS[t % 4], ..default() }, Transform::from_xyz(0.0, 0.0, -0.15)));
            p.spawn((CarrySausage(i), Sprite { image: sausage.clone(), ..default() }, Transform::from_xyz(0.0, 22.0, 0.4), Visibility::Hidden));
            p.spawn((StealBar(i, false), Sprite::from_color(palette::INK, Vec2::new(14.0, 3.0)), Transform::from_xyz(0.0, 28.0, 0.5), Visibility::Hidden));
            p.spawn((StealBar(i, true), Sprite::from_color(palette::LAMP, Vec2::new(12.0, 1.0)), Transform::from_xyz(0.0, 28.0, 0.6), Visibility::Hidden));
        });
    }
    commands.insert_resource(ShArt { sausage, dog, digits });
    commands.insert_resource(sh);
}

// ---------------------------------------------------------------- боты

fn flee_dir(from: Vec2, danger: Vec2) -> Vec2 {
    let mut d = (from - danger).normalize_or(Vec2::X);
    // у стенки уходим вдоль неё, чтобы не забиться в угол
    let margin = 22.0;
    if from.x < MIN.x + margin && d.x < 0.0 {
        d.x = 0.0;
        d.y += d.y.signum() * 0.6 + if d.y == 0.0 { 1.0 } else { 0.0 };
    }
    if from.x > MAX.x - margin && d.x > 0.0 {
        d.x = 0.0;
        d.y += d.y.signum() * 0.6 + if d.y == 0.0 { 1.0 } else { 0.0 };
    }
    if from.y < MIN.y + margin && d.y < 0.0 {
        d.y = 0.0;
        d.x += d.x.signum() * 0.6 + if d.x == 0.0 { 1.0 } else { 0.0 };
    }
    if from.y > MAX.y - margin && d.y > 0.0 {
        d.y = 0.0;
        d.x += d.x.signum() * 0.6 + if d.x == 0.0 { 1.0 } else { 0.0 };
    }
    // в самом углу тянемся к центру
    let corner = (from.x.abs() > MAX.x - 30.0) as i32 + (from.y < MIN.y + 26.0 || from.y > MAX.y - 26.0) as i32;
    if corner == 2 {
        d += (-from).normalize_or_zero() * 1.2;
    }
    d.normalize_or(Vec2::X)
}

fn bots(time: Res<Time>, roster: Res<Roster>, skill: Res<BotSkill>, mut sh: ResMut<Sh>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>) {
    if sh.over.is_some() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    // роли в парах меняются время от времени
    for t in 0..sh.teams.len() {
        sh.rot_t[t] -= dt;
        if sh.rot_t[t] <= 0.0 {
            sh.rot[t] += 1;
            sh.rot_t[t] = rng.range(8.0, 13.0);
        }
        let members = sh.teams[t].clone();
        if members.len() >= 2 {
            let d = members[sh.rot[t] % members.len()];
            for &m in &members {
                sh.ps[m].role = if m == d { Role::Distract } else { Role::Carrier };
            }
        }
    }
    let dog_pos = sh.dog.pos;
    let dog_target = sh.dog.target;
    let dog_busy = matches!(sh.dog.mode, DogMode::Drag | DogMode::Cooldown);
    let mangal = sh.mangal;
    let n = sh.ps.len();
    let leader_score = sh.score.iter().copied().max().unwrap_or(0);
    for i in 0..n {
        if !roster.players.get(i).map(|p| p.is_bot).unwrap_or(false) {
            continue;
        }
        let s = skill.get(i);
        let p = sh.ps[i].clone();
        let mut it = Intent::default();
        if p.dragged {
            intents.set(i, it);
            continue;
        }
        let team = p.team;
        let bowl = sh.bowls[team];
        let to_dog = dog_pos.distance(p.pos);
        let dog_on_me = dog_target == Some(i) && !dog_busy;
        let mut goal: Option<Vec2> = None;
        let mut mv_override: Option<Vec2> = None;

        if p.carrying {
            // несём домой, обходя собаку
            let mut dir = (bowl - p.pos).normalize_or_zero();
            if to_dog < 50.0 && !dog_busy {
                let away = (p.pos - dog_pos).normalize_or_zero();
                dir = (dir + away * (1.4 * s + 0.2) * (50.0 - to_dog) / 50.0).normalize_or_zero();
            }
            mv_override = Some(dir);
            if p.pos.distance(bowl) < BOWL_R - 4.0 {
                it.action = true;
            }
        } else {
            let mut role = p.role;
            if role == Role::Solo && p.lure > 0.0 {
                role = Role::Distract;
            }
            match role {
                Role::Distract => {
                    let mate_needs = sh.teams[team].iter().any(|&m| {
                        m != i && (sh.ps[m].carrying || sh.ps[m].pos.distance(mangal) < 70.0 || sh.ps[m].wait > 0.3)
                    }) || p.role == Role::Solo;
                    if dog_on_me && to_dog < 80.0 {
                        // уводим собаку подальше от мангала
                        let away = (p.pos - mangal).normalize_or_zero() * 0.5;
                        mv_override = Some(flee_dir(p.pos, dog_pos + away * -20.0));
                    } else if mate_needs && p.tease_cd <= 0.0 && !dog_busy && sh.dog.teaser.is_none() {
                        goal = Some(dog_pos);
                        if to_dog < TEASE_R - 6.0 && rng.chance(0.08 + 0.4 * s) {
                            it.alt = true;
                        }
                    } else {
                        // держимся неподалёку от собаки, но не вплотную
                        let mate = sh.teams[team].iter().copied().find(|&m| m != i).map(|m| sh.ps[m].pos).unwrap_or(bowl);
                        let dir = (dog_pos - mate).normalize_or(Vec2::Y);
                        let mut g = dog_pos + dir * 52.0;
                        if p.wander == Vec2::ZERO || rng.chance(0.01) {
                            sh.ps[i].wander = Vec2::new(rng.range(-12.0, 12.0), rng.range(-12.0, 12.0));
                        }
                        g += sh.ps[i].wander;
                        goal = Some(g.clamp(MIN + Vec2::splat(12.0), MAX - Vec2::splat(12.0)));
                        if to_dog < 30.0 && !dog_busy {
                            mv_override = Some(flee_dir(p.pos, dog_pos));
                        }
                    }
                }
                Role::Carrier | Role::Solo => {
                    // сосиска на земле?
                    let ground = sh.ground.iter().map(|g| g.0).filter(|g| g.distance(p.pos) < 80.0 && g.distance(dog_pos) > 26.0).min_by(|a, b| a.distance(p.pos).total_cmp(&b.distance(p.pos)));
                    // решаем, не стащить ли из чужой миски
                    sh.ps[i].think -= dt;
                    if sh.ps[i].think <= 0.0 {
                        sh.ps[i].think = rng.range(2.0, 4.0);
                        let my = sh.score[team];
                        let victim = (0..sh.teams.len()).filter(|&t| t != team && sh.score[t] >= 2 && sh.score[t] >= my + 2 && sh.score[t] == leader_score).min_by(|&a, &b| sh.bowls[a].distance(p.pos).total_cmp(&sh.bowls[b].distance(p.pos)));
                        sh.ps[i].want_steal = match victim {
                            Some(v) if rng.chance(0.1 + 0.25 * s) => Some(v),
                            _ => None,
                        };
                    }
                    let steal = sh.ps[i].want_steal.filter(|&v| sh.score[v] > 0 && dog_pos.distance(sh.bowls[v]) > 40.0);
                    if dog_on_me && to_dog < 40.0 {
                        mv_override = Some(flee_dir(p.pos, dog_pos));
                        sh.ps[i].wait = 0.0;
                    } else if let Some(g) = ground {
                        goal = Some(g);
                        if g.distance(p.pos) < 9.0 {
                            it.action = true;
                        }
                    } else if let Some(v) = steal {
                        let b = sh.bowls[v];
                        goal = Some(b);
                        if b.distance(p.pos) < BOWL_R - 6.0 {
                            it.action_held = true;
                            goal = None;
                        }
                    } else {
                        // мангал свободен, если собака кем-то занята или далеко
                        let dog_away = dog_pos.distance(mangal) > 48.0 || (dog_target.is_some() && dog_target != Some(i)) || dog_busy;
                        let patience = 1.0 + 5.0 * s;
                        if sh.stock > 0 && (dog_away || p.wait > patience) {
                            goal = Some(mangal);
                            if p.pos.distance(mangal) < GRAB_R - 3.0 {
                                it.action = true;
                                sh.ps[i].wait = 0.0;
                            }
                        } else {
                            // ждём в стороне, пока напарник отвлечёт
                            let dir = (bowl - mangal).normalize_or(Vec2::X);
                            goal = Some(mangal + dir * 58.0);
                            if p.pos.distance(mangal + dir * 58.0) < 14.0 {
                                sh.ps[i].wait += dt;
                            }
                            // одиночка сам уводит собаку
                            if p.role == Role::Solo && p.tease_cd <= 0.0 && sh.ps[i].wait > 0.6 && rng.chance(0.3 + 0.6 * s) {
                                sh.ps[i].lure = 2.6;
                                sh.ps[i].wait = 0.0;
                            }
                        }
                    }
                }
            }
        }
        // одиночка после дразнилки убегает, а потом идёт к мангалу
        if p.role == Role::Solo && sh.ps[i].lure > 0.0 {
            sh.ps[i].lure -= dt;
            if p.tease_cd > 0.0 && sh.ps[i].lure > 1.5 {
                sh.ps[i].lure = 1.2;
            }
        }
        let mv = if let Some(m) = mv_override {
            let w = (1.0 - s) * 0.5;
            (m + Vec2::new(rng.range(-w, w), rng.range(-w, w))).clamp_length_max(1.0)
        } else if let Some(g) = goal {
            bot_steer(&mut rng, p.pos, g, s.max(0.35))
        } else {
            Vec2::ZERO
        };
        it.mv = mv;
        intents.set(i, it);
    }
}

// ---------------------------------------------------------------- логика

fn drop_sausage(commands: &mut Commands, sh: &mut Sh, art: &ShArt, pos: Vec2) {
    let pos = pos.clamp(MIN + Vec2::splat(4.0), MAX - Vec2::splat(4.0));
    let e = commands
        .spawn((Sprite { image: art.sausage.clone(), ..default() }, Transform::from_translation(pos.round().extend(9.0)), YSort { base: 9.5 }, DespawnOnExit(G)))
        .id();
    sh.ground.push((pos, e));
}

fn pick_target(sh: &Sh, effects: &Effects) -> Option<usize> {
    let ok = |i: usize| -> bool { sh.ps.get(i).map(|p| p.immune <= 0.0 && !p.dragged).unwrap_or(false) && !effects.stunned(i) };
    if let Some(t) = sh.dog.teaser {
        if sh.t < sh.dog.tease_until && ok(t) {
            return Some(t);
        }
    }
    let dpos = sh.dog.pos;
    let near = |filter: &dyn Fn(&P) -> bool| -> Option<usize> {
        (0..sh.ps.len()).filter(|&i| ok(i) && filter(&sh.ps[i])).min_by(|&a, &b| sh.ps[a].pos.distance(dpos).total_cmp(&sh.ps[b].pos.distance(dpos)))
    };
    if let Some(c) = near(&|p: &P| p.carrying) {
        return Some(c);
    }
    // охраняет мангал и миски от воров
    // охраняет мангал, только если сама рядом с ним; воров у мисок видит всегда
    let m = sh.mangal;
    let guarding = dpos.distance(m) < 50.0;
    near(&|p: &P| (guarding && p.pos.distance(m) < 44.0) || p.steal_t > 0.0)
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    roster: Res<Roster>,
    mut effects: ResMut<Effects>,
    mut sh: ResMut<Sh>,
    sart: Res<ShArt>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut out: MessageWriter<RoundOver>,
) {
    let dt = time.delta_secs().min(0.1);
    let n = sh.ps.len().min(roster.len());
    sh.t = clock.elapsed;
    // финальная пауза: собака утаскивает проигравшего
    if let Some(t0) = sh.over {
        let el = sh.t - t0;
        if let Some(v) = sh.dog.victim {
            let vp = sh.ps[v].pos;
            if sh.dog.mode != DogMode::Drag {
                let d = vp - sh.dog.pos;
                sh.dog.facing_left = d.x < 0.0;
                sh.dog.moving = true;
                let step = d.clamp_length_max(220.0 * dt);
                sh.dog.pos += step;
                if d.length() < 14.0 {
                    sh.dog.mode = DogMode::Drag;
                    sfx.write(Sfx::Bark);
                }
            } else {
                // пятится к будке, держа зверька в зубах
                let dir = (sh.kennel - sh.dog.pos).normalize_or(Vec2::X);
                sh.dog.pos += dir * 30.0 * dt;
                sh.dog.facing_left = dir.x > 0.0;
                let off = Vec2::new(if sh.dog.facing_left { -17.0 } else { 17.0 }, -1.0);
                let dp = sh.dog.pos;
                sh.ps[v].pos = dp + off;
                sh.ps[v].dragged = true;
            }
        }
        sh.dog.anim_t += dt;
        if el > 1.5 && !sh.sent {
            sh.sent = true;
            let scores: Vec<f32> = (0..n).map(|i| {
                let p = &sh.ps[i];
                sh.score[p.team] as f32 * 100.0 + (p.delivered * 2 + p.teases + p.steals * 2).min(90) as f32
            }).collect();
            let mut r = RoundOver::from_scores(&scores);
            let best = sh.score.iter().copied().max().unwrap_or(0);
            let winners: Vec<usize> = (0..sh.teams.len()).filter(|&t| sh.score[t] == best).collect();
            r.note = if best == 0 {
                Some("Никто не утащил ни одной сосиски".into())
            } else if winners.len() == 1 {
                Some(format!("{} утащили {} сос.", TEAM_NAMES[winners[0] % 4], best))
            } else {
                Some(format!("Ничья: по {} сос.", best))
            };
            out.write(r);
        }
        return;
    }
    if clock.time_up() {
        sh.over = Some(sh.t);
        sfx.write(Sfx::Win);
        // проигравшая команда (если есть явный последний)
        let worst = sh.score.iter().copied().min().unwrap_or(0);
        let best = sh.score.iter().copied().max().unwrap_or(0);
        sh.dog.mode = DogMode::Idle;
        sh.dog.victim = None;
        for p in sh.ps.iter_mut() {
            p.dragged = false;
        }
        if worst < best {
            let lt = (0..sh.teams.len()).find(|&t| sh.score[t] == worst).unwrap_or(0);
            sh.dog.victim = sh.teams[lt].first().copied();
        }
        return;
    }

    // мангал пополняется
    let teams = sh.teams.len().max(2) as f32;
    if sh.stock < STOCK_MAX {
        sh.refill += dt;
        let every = 3.2 / teams + 0.7;
        if sh.refill >= every {
            sh.refill = 0.0;
            sh.stock += 1;
            let m = sh.mangal;
            burst(&mut commands, &mut rng, m + Vec2::new(0.0, 18.0), palette::AMBER, 4, 30.0, 25.0);
        }
    }

    // игроки
    for i in 0..n {
        let it = intents.get(i);
        {
            let p = &mut sh.ps[i];
            p.tease_cd -= dt;
            p.immune -= dt;
        }
        if sh.ps[i].dragged || effects.stunned(i) {
            sh.ps[i].moving = false;
            sh.ps[i].steal_t = 0.0;
            continue;
        }
        let speed = if sh.ps[i].carrying { RUN_CARRY } else { RUN };
        {
            let p = &mut sh.ps[i];
            p.pos += it.mv * speed * dt;
            p.moving = it.mv.length() > 0.1;
            if it.mv.x.abs() > 0.1 {
                p.facing_left = it.mv.x < 0.0;
            }
        }
        let pos = sh.ps[i].pos;
        let team = sh.ps[i].team;
        let own = sh.bowls[team];
        // положить в миску: по нажатию или просто добежав до неё
        if sh.ps[i].carrying && (pos.distance(own) < 10.0 || (it.action && pos.distance(own) < BOWL_R)) {
            sh.ps[i].carrying = false;
            sh.ps[i].delivered += 1;
            sh.score[team] += 1;
            sh.stolen_total += 1;
            sfx.write(Sfx::Coin);
            burst(&mut commands, &mut rng, own + Vec2::new(0.0, 4.0), TEAM_COLORS[team % 4], 8, 40.0, 25.0);
            // роли в паре меняются после доставки
            sh.rot[team] += 1;
            sh.rot_t[team] = rng.range(8.0, 12.0);
            continue;
        }
        if it.action {
            if sh.ps[i].carrying {
                // бросить сосиску (можно передать напарнику)
                sh.ps[i].carrying = false;
                let fwd = Vec2::new(if sh.ps[i].facing_left { -8.0 } else { 8.0 }, -2.0);
                drop_sausage(&mut commands, &mut sh, &sart, pos + fwd);
                sfx.write(Sfx::Click);
            } else if let Some(k) = sh.ground.iter().position(|g| g.0.distance(pos) < 11.0) {
                let (_, e) = sh.ground.swap_remove(k);
                commands.entity(e).despawn();
                sh.ps[i].carrying = true;
                sfx.write(Sfx::Cap);
            } else if pos.distance(sh.mangal) < GRAB_R && sh.stock > 0 {
                sh.stock -= 1;
                sh.ps[i].carrying = true;
                sfx.write(Sfx::Cap);
            }
        }
        // медленно таскать из чужой миски (держать Пробел)
        let mut stealing = false;
        if !sh.ps[i].carrying && it.action_held {
            if let Some(v) = (0..sh.bowls.len()).find(|&t| t != team && sh.bowls[t].distance(pos) < BOWL_R && sh.score[t] > 0) {
                stealing = true;
                sh.ps[i].steal_t += dt;
                if sh.ps[i].steal_t >= STEAL_TIME {
                    sh.ps[i].steal_t = 0.0;
                    sh.score[v] -= 1;
                    sh.ps[i].carrying = true;
                    sh.ps[i].steals += 1;
                    sfx.write(Sfx::Cap);
                    let b = sh.bowls[v];
                    burst(&mut commands, &mut rng, b, palette::RED, 6, 30.0, 25.0);
                }
            }
        }
        if !stealing {
            sh.ps[i].steal_t = 0.0;
        }
        // дразнить собаку
        if it.alt && sh.ps[i].tease_cd <= 0.0 && pos.distance(sh.dog.pos) < TEASE_R && sh.dog.mode != DogMode::Drag {
            sh.ps[i].tease_cd = TEASE_CD;
            sh.ps[i].teases += 1;
            sh.dog.teaser = Some(i);
            sh.dog.tease_until = sh.t + TEASE_TIME;
            sfx.write(Sfx::Bark);
            let dp = sh.dog.pos;
            for _ in 0..3 {
                spawn_particle(&mut commands, dp + Vec2::new(rng.range(-6.0, 6.0), 26.0), Vec2::new(rng.range(-10.0, 10.0), 25.0), palette::RED, 0.5, 0.0, 30.0, 2.0);
            }
        }
    }

    // толкотня, препятствия, границы
    {
        let mut pts: Vec<(Vec2, f32)> = sh.ps.iter().map(|p| (p.pos, 5.0)).collect();
        separate(&mut pts);
        let obs = sh.obstacles();
        for (k, (pt, _)) in pts.iter_mut().enumerate() {
            if sh.ps[k].dragged {
                continue;
            }
            for (c, r) in &obs {
                let d = *pt - *c;
                let len = d.length();
                if len < *r {
                    *pt = *c + d.normalize_or(Vec2::Y) * *r;
                }
            }
            sh.ps[k].pos = pt.clamp(MIN, MAX);
        }
    }

    // собака
    dog_update(&mut commands, &mut sh, &sart, &mut effects, &mut rng, &mut sfx, dt);
}

#[allow(clippy::too_many_arguments)]
fn dog_update(commands: &mut Commands, sh: &mut Sh, sart: &ShArt, effects: &mut Effects, rng: &mut GameRng, sfx: &mut MessageWriter<Sfx>, dt: f32) {
    let speed = sh.dog_speed();
    let anger = sh.anger();
    sh.dog.bark_cd -= dt;
    sh.dog.anim_t += dt;
    if sh.dog.teaser.is_some() && sh.t >= sh.dog.tease_until {
        sh.dog.teaser = None;
    }
    let mut step = Vec2::ZERO;
    match sh.dog.mode {
        DogMode::Drag => {
            sh.dog.t -= dt;
            let dir = (sh.kennel - sh.dog.pos).normalize_or(Vec2::X);
            step = dir * 34.0 * dt;
            // пятится к будке, держа зверька за хвост
            sh.dog.facing_left = dir.x > 0.0;
            if let Some(v) = sh.dog.victim {
                let off = Vec2::new(if sh.dog.facing_left { -17.0 } else { 17.0 }, -1.0);
                sh.ps[v].pos = (sh.dog.pos + step + off).clamp(MIN, MAX);
                sh.ps[v].facing_left = !sh.dog.facing_left;
            }
            if sh.dog.t <= 0.0 {
                if let Some(v) = sh.dog.victim.take() {
                    sh.ps[v].dragged = false;
                    sh.ps[v].immune = 2.5;
                }
                sh.dog.mode = DogMode::Cooldown;
                sh.dog.t = 1.0 - anger * 0.4;
            }
        }
        DogMode::Windup => {
            sh.dog.t -= dt;
            if let Some(tg) = sh.dog.target {
                let d = sh.ps[tg].pos - sh.dog.pos;
                sh.dog.facing_left = d.x < 0.0;
                sh.dog.lunge_dir = d.normalize_or(Vec2::X);
            }
            if sh.dog.t <= 0.0 {
                sh.dog.mode = DogMode::Lunge;
                sh.dog.t = 0.18;
            }
        }
        DogMode::Lunge => {
            sh.dog.t -= dt;
            step = sh.dog.lunge_dir * 150.0 * dt;
            let mouth = sh.dog.pos + step + Vec2::new(if sh.dog.facing_left { -10.0 } else { 10.0 }, 0.0);
            let victim = sh.dog.target.filter(|&tg| sh.ps[tg].pos.distance(mouth) < 13.0 && sh.ps[tg].immune <= 0.0 && !sh.ps[tg].dragged);
            if let Some(v) = victim {
                // укус!
                sfx.write(Sfx::Hit);
                sfx.write(Sfx::Fail);
                effects.stun(v, 1.8);
                let vp = sh.ps[v].pos;
                if sh.ps[v].carrying {
                    sh.ps[v].carrying = false;
                    drop_sausage(commands, sh, sart, vp + Vec2::new(rng.range(-6.0, 6.0), rng.range(-6.0, 4.0)));
                }
                sh.ps[v].dragged = true;
                sh.ps[v].steal_t = 0.0;
                burst(commands, rng, vp + Vec2::new(0.0, 8.0), palette::CREAM, 10, 50.0, 25.0);
                if sh.dog.teaser == Some(v) {
                    sh.dog.teaser = None;
                }
                let team = sh.ps[v].team;
                sh.rot[team] += 1;
                sh.dog.victim = Some(v);
                sh.dog.mode = DogMode::Drag;
                sh.dog.t = 0.9;
                sh.dog.target = None;
            } else if sh.dog.t <= 0.0 {
                sh.dog.mode = DogMode::Cooldown;
                sh.dog.t = 0.45;
            }
        }
        DogMode::Cooldown | DogMode::Idle => {
            if sh.dog.mode == DogMode::Cooldown {
                sh.dog.t -= dt;
                if sh.dog.t <= 0.0 {
                    sh.dog.mode = DogMode::Idle;
                }
            }
            let prev = sh.dog.target;
            let tg = pick_target(sh, effects);
            sh.dog.target = tg;
            if tg.is_some() && tg != prev && sh.dog.bark_cd <= 0.0 {
                sfx.write(Sfx::Bark);
                sh.dog.bark_cd = 1.2;
            }
            let slow = if sh.dog.mode == DogMode::Cooldown { 0.45 } else { 1.0 };
            if let Some(t) = tg {
                let tp = sh.ps[t].pos;
                let d = tp - sh.dog.pos;
                // охрана мангала чуть медленнее погони
                let guard = !sh.ps[t].carrying && sh.dog.teaser != Some(t);
                let sp = speed * slow * if guard { 0.8 } else { 1.0 };
                step = d.normalize_or_zero() * sp * dt;
                if d.length() < 16.0 && sh.dog.mode == DogMode::Idle {
                    sh.dog.mode = DogMode::Windup;
                    sh.dog.t = 0.34 - anger * 0.12;
                    if sh.dog.bark_cd <= 0.0 {
                        sfx.write(Sfx::Bark);
                        sh.dog.bark_cd = 0.8;
                    }
                }
            } else {
                // нечего делать: съесть упавшую сосиску или сторожить мангал
                let food = sh.ground.iter().map(|g| g.0).min_by(|a, b| a.distance(sh.dog.pos).total_cmp(&b.distance(sh.dog.pos)));
                let rest = sh.mangal + Vec2::new(16.0, 20.0).min(Vec2::new(16.0, MAX.y - sh.mangal.y - 4.0));
                let goal = food.unwrap_or(rest);
                let d = goal - sh.dog.pos;
                if d.length() > 3.0 {
                    step = d.normalize_or_zero() * speed * 0.55 * slow * dt;
                }
                if let Some(f) = food {
                    if f.distance(sh.dog.pos) < 8.0 {
                        sh.dog.eat_t += dt;
                        step = Vec2::ZERO;
                        if sh.dog.eat_t > 0.8 {
                            sh.dog.eat_t = 0.0;
                            if let Some(k) = sh.ground.iter().position(|g| g.0 == f) {
                                let (_, e) = sh.ground.swap_remove(k);
                                commands.entity(e).despawn();
                                sfx.write(Sfx::Splat);
                            }
                        }
                    }
                }
            }
        }
    }
    if step.x.abs() > 0.01 && sh.dog.mode != DogMode::Drag {
        sh.dog.facing_left = step.x < 0.0;
    }
    sh.dog.moving = step.length() > 0.01;
    let mut np = sh.dog.pos + step;
    for (c, r) in sh.obstacles() {
        let d = np - c;
        if d.length() < r + 4.0 {
            np = c + d.normalize_or(Vec2::Y) * (r + 4.0);
        }
    }
    sh.dog.pos = np.clamp(MIN, MAX);
}

// ---------------------------------------------------------------- картинка

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn sync(
    sh: Option<Res<Sh>>,
    sart: Option<Res<ShArt>>,
    effects: Res<Effects>,
    roster: Res<Roster>,
    mut hud: ResMut<HudLine>,
    mut critters: Query<(&ShP, &mut Transform, &mut Critter), (Without<DogSprite>, Without<CarrySausage>)>,
    mut carry: Query<(&CarrySausage, &mut Visibility), (Without<DogMark>, Without<MangalSausage>, Without<BowlSausage>, Without<StealBar>)>,
    mut dog: Query<(&mut Transform, &mut Sprite), (With<DogSprite>, Without<ShP>, Without<BowlDigit>)>,
    mut mark: Query<&mut Visibility, (With<DogMark>, Without<CarrySausage>, Without<MangalSausage>, Without<BowlSausage>, Without<StealBar>)>,
    mut mangal: Query<(&MangalSausage, &mut Visibility), (Without<CarrySausage>, Without<DogMark>, Without<BowlSausage>, Without<StealBar>)>,
    mut bowl: Query<(&BowlSausage, &mut Visibility), (Without<CarrySausage>, Without<DogMark>, Without<MangalSausage>, Without<StealBar>)>,
    mut digits: Query<(&BowlDigit, &mut Sprite, &mut Visibility), (Without<DogSprite>, Without<CarrySausage>, Without<DogMark>, Without<MangalSausage>, Without<BowlSausage>, Without<StealBar>)>,
    mut bars: Query<(&StealBar, &mut Transform, &mut Visibility), (Without<ShP>, Without<DogSprite>, Without<CarrySausage>, Without<DogMark>, Without<MangalSausage>, Without<BowlSausage>, Without<BowlDigit>)>,
) {
    let (Some(sh), Some(sart)) = (sh, sart) else { return };
    let over = sh.over.is_some();
    let best = sh.score.iter().copied().max().unwrap_or(0);
    let worst = sh.score.iter().copied().min().unwrap_or(0);
    for (p, mut tf, mut c) in &mut critters {
        let Some(st) = sh.ps.get(p.0) else { continue };
        tf.translation.x = st.pos.x.round();
        tf.translation.y = st.pos.y.round();
        c.facing_left = st.facing_left;
        c.carry_prop = false;
        c.anim = if over {
            if st.dragged || (worst < best && sh.score[st.team] == worst) {
                Anim::Fail
            } else if sh.score[st.team] == best && best > 0 {
                Anim::Win
            } else {
                Anim::Idle
            }
        } else if st.dragged || effects.stunned(p.0) {
            Anim::Fail
        } else if st.carrying {
            Anim::Carry
        } else if st.moving {
            Anim::Run
        } else {
            Anim::Idle
        };
    }
    for (c, mut vis) in &mut carry {
        let on = sh.ps.get(c.0).map(|p| p.carrying && !p.dragged).unwrap_or(false);
        *vis = if on { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let Ok((mut tf, mut sp)) = dog.single_mut() {
        tf.translation.x = sh.dog.pos.x.round();
        tf.translation.y = sh.dog.pos.y.round();
        sp.flip_x = sh.dog.facing_left;
        let f = match sh.dog.mode {
            DogMode::Windup | DogMode::Lunge | DogMode::Drag => 2,
            _ if sh.dog.moving => ((sh.dog.anim_t / 0.12) as usize) % 2,
            _ if sh.dog.target.is_some() => 0,
            _ => 3,
        };
        sp.image = sart.dog[f].clone();
        // злая собака краснеет
        let a = sh.anger();
        sp.color = Color::srgb(1.0, 1.0 - a * 0.25, 1.0 - a * 0.3);
    }
    if let Ok(mut v) = mark.single_mut() {
        let flash = sh.dog.mode == DogMode::Windup || (sh.dog.teaser.is_some() && ((sh.t * 6.0) as i32) % 2 == 0);
        *v = if flash { Visibility::Inherited } else { Visibility::Hidden };
    }
    for (m, mut v) in &mut mangal {
        *v = if m.0 < sh.stock { Visibility::Inherited } else { Visibility::Hidden };
    }
    for (b, mut v) in &mut bowl {
        let s = sh.score.get(b.0).copied().unwrap_or(0);
        *v = if b.1 < s.min(8) { Visibility::Inherited } else { Visibility::Hidden };
    }
    for (d, mut sp, mut v) in &mut digits {
        let s = sh.score.get(d.0).copied().unwrap_or(0).clamp(0, 99) as usize;
        if s < 10 {
            // одна цифра по центру: показываем только правую, сдвигать не будем — левую прячем
            if d.1 == 0 {
                *v = Visibility::Hidden;
            } else {
                *v = Visibility::Inherited;
                sp.image = sart.digits[s].clone();
            }
        } else {
            *v = Visibility::Inherited;
            sp.image = sart.digits[if d.1 == 0 { s / 10 } else { s % 10 }].clone();
        }
    }
    for (b, mut tf, mut v) in &mut bars {
        let st = sh.ps.get(b.0).map(|p| p.steal_t).unwrap_or(0.0);
        *v = if st > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
        if b.1 {
            let k = (st / STEAL_TIME).clamp(0.0, 1.0);
            tf.scale.x = k.max(0.01);
            tf.translation.x = (-6.0 * (1.0 - k)).round();
        }
    }
    // HUD
    let mut s = String::new();
    for t in 0..sh.teams.len() {
        if !s.is_empty() {
            s.push_str("  ");
        }
        let name = TEAM_NAMES[t % 4];
        if Some(t) == sh.human_team {
            s.push_str(&format!("[{} {}]", name, sh.score[t]));
        } else {
            s.push_str(&format!("{} {}", name, sh.score[t]));
        }
    }
    let _ = roster;
    if hud.0 != s {
        hud.0 = s;
    }
}

/// Одна цифра по центру над миской.
fn digit_layout(sh: Option<Res<Sh>>, mut digits: Query<(&BowlDigit, &mut Transform)>) {
    let Some(sh) = sh else { return };
    for (d, mut tf) in &mut digits {
        let Some(b) = sh.bowls.get(d.0) else { continue };
        let s = sh.score.get(d.0).copied().unwrap_or(0);
        let x = if s < 10 { b.x } else { b.x + if d.1 == 0 { -3.0 } else { 3.0 } };
        tf.translation.x = x.round();
    }
}

/// Дым над мангалом.
fn smoke(mut commands: Commands, time: Res<Time>, sh: Option<Res<Sh>>, mut rng: ResMut<FxRng>, mut acc: Local<f32>) {
    let Some(sh) = sh else { return };
    *acc += time.delta_secs();
    if *acc < 0.09 {
        return;
    }
    *acc = 0.0;
    let m = sh.mangal + Vec2::new(rng.0.range(-12.0, 12.0), 18.0);
    let col = if rng.0.chance(0.5) { palette::CURB } else { palette::PANEL };
    spawn_particle(&mut commands, m, Vec2::new(rng.0.range(-4.0, 10.0), rng.0.range(14.0, 24.0)), col, rng.0.range(0.8, 1.6), -2.0, 40.0, if rng.0.chance(0.3) { 2.0 } else { 1.0 });
    if rng.0.chance(0.2) {
        spawn_particle(&mut commands, m + Vec2::new(0.0, -2.0), Vec2::new(rng.0.range(-8.0, 8.0), rng.0.range(20.0, 40.0)), palette::AMBER, 0.4, 0.0, 41.0, 1.0);
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, (sync, digit_layout, smoke).after(GameSet::Logic).before(GameSet::Visual).run_if(on_screen(G)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn teams_fit_four_bowls() {
        let mut rng = GameRng(StdRng::seed_from_u64(1));
        for n in 2..=10 {
            let sizes: Vec<usize> = make_teams(n, &mut rng).iter().map(|t| t.len()).collect();
            let (lo, hi) = (*sizes.iter().min().unwrap(), *sizes.iter().max().unwrap());
            assert!(sizes.len() <= 4 && sizes.iter().sum::<usize>() == n && hi - lo <= 1, "{n}: {sizes:?}");
        }
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<ShP>();
    r.comp::<CarrySausage>();
    r.comp::<StealBar>();
    r.comp::<DogSprite>();
    r.comp::<DogMark>();
    r.comp::<MangalSausage>();
    r.comp::<BowlSausage>();
    r.comp::<BowlDigit>();
    r.res::<Sh>();
    r.res::<ShArt>();
}
