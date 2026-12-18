//! «Тарзанка»: ночная стройка, цепочка тарзанок над котлованом с арматурой.
//! Ловцы висят вниз головой на тарзанках, прыгуны перелетают от одного к другому.
//! Прыгун отпускает (Пробел), ловец ловит (Пробел) или не ловит (Shift, бонус +2).
//! Роли меняются сменами, так что каждый успевает и попрыгать, и половить.
use bevy::prelude::*;

use super::shashlyk::{rgb, Canvas};
use super::{on_screen, playing, Game};
use crate::art::{self, Art};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;

const G: Game = Game::Tarzanka;

const ANCHOR_Y: f32 = 70.0;
const ROPE_L: f32 = 42.0;
/// От конца верёвки (ноги ловца) до его лап.
const GRIP: f32 = 17.0;
/// От лап до ног висящего прыгуна.
const BODY: f32 = 17.0;
const PLAT_Y: f32 = -6.0;
const REBAR_Y: f32 = -58.0;
const AMP: f32 = 0.5;
const PERIOD: f32 = 2.4;
const GRAV: f32 = -260.0;
const HANG_MAX: f32 = 6.0;
const IMPALE_MAX: f32 = 4.0;
const CATCH_EARLY: f32 = 0.42;
const CATCH_LATE: f32 = 0.12;
const OK_Q: f32 = 0.62;
const DOTS_PER: usize = 12;
const DOT_POOL: usize = DOTS_PER * 5;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Goal {
    Rope(usize),
    Finish,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Plan {
    None,
    Catch(f32),
    Betray(f32),
    Miss,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum St {
    Queue,
    Catcher(usize),
    Hang { rope: usize, t: f32 },
    Fly { h0: Vec2, v0: Vec2, t: f32, dur: f32, goal: Goal, ok: bool, caught: bool, dropped: bool, plan: Plan },
    Fall { vel: Vec2 },
    Impaled { t: f32 },
    Finish { t: f32 },
    Return { t: f32 },
}

#[derive(Clone)]
struct TP {
    st: St,
    pos: Vec2,
    score: i32,
    catches: u32,
    betrays: u32,
    falls: u32,
    thr: f32,
    wait: f32,
}

#[derive(Clone)]
struct Rope {
    anchor: Vec2,
    phase: f32,
    holder: Option<usize>,
    load: Option<usize>,
}

#[derive(Resource, Default, Clone)]
struct Tz {
    ps: Vec<TP>,
    ropes: Vec<Rope>,
    order: Vec<usize>,
    catchers: usize,
    queue: Vec<usize>,
    shift: usize,
    shifts: usize,
    shift_len: f32,
    pending: Option<f32>,
    banner: f32,
    edge: f32,
    t: f32,
    over: Option<f32>,
    sent: bool,
    human: Option<usize>,
}

fn omega() -> f32 {
    std::f32::consts::TAU / PERIOD
}

impl Tz {
    fn theta(&self, j: usize, t: f32) -> f32 {
        AMP * (omega() * t + self.ropes[j].phase).sin()
    }
    fn dir(&self, j: usize, t: f32) -> Vec2 {
        let th = self.theta(j, t);
        Vec2::new(th.sin(), -th.cos())
    }
    fn rope_end(&self, j: usize, t: f32) -> Vec2 {
        self.ropes[j].anchor + self.dir(j, t) * ROPE_L
    }
    /// Где лапы ловца (за них цепляется прыгун).
    fn grip(&self, j: usize, t: f32) -> Vec2 {
        self.ropes[j].anchor + self.dir(j, t) * (ROPE_L + GRIP)
    }
    /// Качество отпускания с тарзанки j: 1 = летишь вперёд на полной скорости.
    fn swing_q(&self, j: usize, t: f32) -> f32 {
        (omega() * t + self.ropes[j].phase).cos().max(0.0)
    }
    fn slot(&self, k: usize) -> Vec2 {
        // очередь до края экрана: длинная (9–10 игроков) стоит теснее
        let q = self.ps.len().saturating_sub(self.catchers).max(2);
        let gap = (30.0 / (q - 1) as f32).min(11.0);
        Vec2::new(self.edge - 7.0 - k as f32 * gap, PLAT_Y)
    }
    fn finish_spot(&self) -> Vec2 {
        Vec2::new(-self.edge + 12.0, PLAT_Y)
    }
    fn incoming(&self, j: usize) -> bool {
        self.ps.iter().any(|p| matches!(p.st, St::Fly { goal: Goal::Rope(g), .. } if g == j))
    }
    fn rope_free(&self, j: usize) -> bool {
        self.ropes[j].load.is_none() && !self.incoming(j)
    }
    fn leader(&self) -> i32 {
        self.ps.iter().map(|p| p.score).max().unwrap_or(0)
    }

    /// Прыжок игрока i, если отпустить/прыгнуть сейчас: (лапы, скорость, длительность, цель, долетит, качество).
    /// None — прыгать нельзя (следующая тарзанка занята или смена).
    fn plan_jump(&self, i: usize) -> Option<(Vec2, Vec2, f32, Goal, bool, f32)> {
        let t = self.t;
        let p = &self.ps[i];
        let k = self.ropes.len();
        let (h0, goal, q) = match p.st {
            St::Queue => {
                if self.queue.first() != Some(&i) || p.pos.distance(self.slot(0)) > 2.0 || self.pending.is_some() || !self.rope_free(0) {
                    return None;
                }
                let h0 = p.pos + Vec2::new(0.0, 16.0);
                // насколько близко подлетит тарзанка
                let tg = self.grip(0, t + 0.5);
                let d = h0.distance(tg);
                let q = (1.0 - (d - 28.0) / 40.0).clamp(0.0, 1.0);
                (h0, Goal::Rope(0), q)
            }
            St::Hang { rope, .. } => {
                let goal = if rope + 1 < k { Goal::Rope(rope + 1) } else { Goal::Finish };
                if let Goal::Rope(n) = goal {
                    if !self.rope_free(n) {
                        return None;
                    }
                }
                (self.grip(rope, t), goal, self.swing_q(rope, t))
            }
            _ => return None,
        };
        let target_at = |tt: f32| -> Vec2 {
            match goal {
                Goal::Rope(n) => self.grip(n, tt),
                Goal::Finish => self.finish_spot() + Vec2::new(0.0, 16.0),
            }
        };
        let d0 = h0.distance(target_at(t + 0.6));
        let dur = (d0 / 110.0).clamp(0.42, 0.8);
        let ok = q >= OK_Q;
        let err = Vec2::new(-44.0, -24.0) * (1.0 - q);
        let aim = target_at(t + dur) + err;
        let v0 = (aim - h0) / dur - 0.5 * Vec2::new(0.0, GRAV) * dur;
        Some((h0, v0, dur, goal, ok, q))
    }
}

// ---------------------------------------------------------------- компоненты

#[derive(Component, Clone)]
struct TzP(usize);
#[derive(Component, Clone)]
struct RopeLine(usize);
#[derive(Component, Clone)]
struct HookSprite(usize);
#[derive(Component, Clone)]
struct CatchRing(usize);
#[derive(Component, Clone)]
struct Dot(usize);
#[derive(Component, Clone)]
struct FatBar(usize, bool);
#[derive(Component, Clone)]
struct CraneLight;

// ---------------------------------------------------------------- рисунки

fn hook_img(images: &mut Assets<Image>) -> Handle<Image> {
    // крюк крана: блок в жёлто-чёрную полоску и крюк снизу; центр картинки = середина
    let mut c = Canvas::new(12, 20);
    let y = rgb(palette::LAMP);
    let k = [0x2a, 0x26, 0x30];
    c.rect(2, 1, 8, 8, y);
    for s in 0..4 {
        c.line(2 + s * 3, 8, 5 + s * 3, 1, k);
    }
    c.rect(5, 9, 2, 3, rgb(palette::CURB));
    c.rect(4, 12, 2, 5, rgb(palette::CURB));
    c.rect(5, 16, 4, 2, rgb(palette::CURB));
    c.rect(8, 14, 2, 3, rgb(palette::CURB));
    c.outline(art::K);
    c.image(images)
}

fn ring_img(images: &mut Assets<Image>) -> Handle<Image> {
    let mut c = Canvas::new(15, 15);
    for a in 0..48 {
        let f = a as f32 / 48.0 * std::f32::consts::TAU;
        c.set((7.0 + 6.5 * f.cos()).round() as i32, (7.0 + 6.5 * f.sin()).round() as i32, [255, 255, 255]);
    }
    c.image(images)
}

fn backdrop(images: &mut Assets<Image>, tz: &Tz) -> Handle<Image> {
    let mut c = Canvas::new(320, 180);
    let mut r = crate::scenery::Lcg(57);
    let sx = |x: f32| (x + 160.0).round() as i32;
    let sy = |y: f32| (90.0 - y).round() as i32;
    // ночное небо
    let bands = [palette::NIGHT, palette::NIGHT, palette::DUSK, palette::DUSK, palette::PLUM];
    for (i, col) in bands.iter().enumerate() {
        c.rect(0, i as i32 * 20, 320, 21, rgb(*col));
        if i > 0 {
            c.dither(0, i as i32 * 20 - 1, 320, 2, rgb(*col), 0);
        }
    }
    for _ in 0..60 {
        let x = (r.next() * 320.0) as i32;
        let y = (r.next() * 70.0) as i32;
        c.set(x, y, rgb(palette::CREAM));
    }
    c.ellipse(40, 30, 5, 5, rgb(palette::CREAM));
    c.ellipse(42, 29, 4, 4, rgb(palette::NIGHT));
    // город вдали
    let pd = rgb(palette::PANEL_DARK);
    for (x, top, w) in [(0, 58, 40), (44, 66, 30), (78, 52, 46), (130, 62, 36), (170, 50, 54), (228, 64, 30), (262, 56, 58)] {
        c.rect(x, top, w, 100 - top, pd);
        let mut yy = top + 3;
        while yy < 96 {
            let mut xx = x + 3;
            while xx < x + w - 3 {
                if r.next() < 0.22 {
                    c.rect(xx, yy, 3, 2, rgb(palette::LAMP));
                }
                xx += 6;
            }
            yy += 6;
        }
    }
    // башенный кран справа
    let crane = [0x3a, 0x35, 0x40];
    let cy = rgb(palette::AMBER);
    c.rect(300, 8, 8, 92, crane);
    let mut y = 10;
    while y < 98 {
        c.line(300, y, 307, y + 6, cy);
        c.line(307, y, 300, y + 6, cy);
        y += 7;
    }
    c.rect(150, 6, 170, 3, cy);
    c.rect(150, 9, 170, 1, crane);
    let mut x = 152;
    while x < 318 {
        c.line(x, 9, x + 4, 6, crane);
        x += 6;
    }
    // балка с тарзанками: висит на тросах крана
    let by = sy(ANCHOR_Y);
    let bl = sx(tz.ropes.first().map(|r| r.anchor.x).unwrap_or(-80.0)) - 26;
    let br = sx(tz.ropes.last().map(|r| r.anchor.x).unwrap_or(80.0)) + 26;
    c.line(bl + 4, by - 2, 236, 9, crane);
    c.line(br - 4, by - 2, 236, 9, crane);
    c.rect(bl - 1, by - 5, br - bl + 2, 7, art::K);
    c.rect(bl, by - 4, br - bl, 5, rgb(palette::STEEL_BLUE));
    c.rect(bl, by - 4, br - bl, 1, rgb(palette::SKY_BLUE));
    let mut x = bl + 3;
    while x < br - 2 {
        c.set(x, by - 2, art::K);
        x += 6;
    }
    // котлован
    let el = sx(tz.edge);
    let er = sx(-tz.edge);
    let gy = sy(PLAT_Y);
    let soil = [0x4a, 0x3a, 0x34];
    let soil_d = [0x36, 0x2a, 0x28];
    c.rect(el, gy, er - el, 180 - gy, soil_d);
    for yy in (gy..180).step_by(9) {
        c.dither(el, yy, er - el, 3, soil, 0);
    }
    // лужа на дне
    c.rect(el + 10, 172, er - el - 20, 8, rgb(palette::PUDDLE));
    c.dither(el + 10, 172, er - el - 20, 1, rgb(palette::PUDDLE_LIGHT), 0);
    // арматура
    let rust = rgb(palette::RUST);
    let tip = rgb(palette::AMBER);
    let top = sy(REBAR_Y);
    let mut x = el + 5;
    let mut n = 0;
    while x < er - 3 {
        let h = top + [0, 3, 1, 4, 2][n % 5];
        c.rect(x, h, 1, 172 - h, rust);
        c.set(x, h, tip);
        if n % 3 == 0 {
            c.set(x + 1, h, rust);
            c.set(x + 2, h + 1, rust);
        }
        x += 6;
        n += 1;
    }
    c.rect(el, 160, er - el, 1, rust);
    c.rect(el, 150, er - el, 1, [0x7a, 0x3a, 0x30]);
    // стенки котлована
    c.rect(el, gy, 3, 180 - gy, soil);
    c.rect(er - 3, gy, 3, 180 - gy, soil);
    // леса-платформы слева и справа
    let pipe = rgb(palette::CURB);
    let plank = [0x9a, 0x74, 0x50];
    for (x0, x1) in [(0, el), (er, 320)] {
        let mut x = x0 + 3;
        while x < x1 {
            c.rect(x, gy + 4, 2, 180 - gy - 4, pipe);
            x += 16;
        }
        let mut yy = gy + 18;
        while yy < 180 {
            c.rect(x0, yy, x1 - x0, 1, pipe);
            let mut x = x0 + 3;
            while x + 16 < x1 {
                c.line(x, yy, x + 16, yy + 16, [0x6a, 0x66, 0x72]);
                x += 16;
            }
            yy += 16;
        }
        c.rect(x0, gy, x1 - x0, 4, plank);
        c.rect(x0, gy, x1 - x0, 1, [0xc0, 0x98, 0x6a]);
        c.rect(x0, gy + 4, x1 - x0, 1, art::K);
    }
    // предупреждающие полосы на краях
    for x0 in [el - 8, er] {
        for k in 0..8 {
            c.rect(x0 + k, gy + 1, 1, 2, if (k / 2) % 2 == 0 { rgb(palette::LAMP) } else { art::K });
        }
    }
    // прожектор слева
    let lx = 12;
    let ly = gy - 40;
    c.rect(lx, ly, 2, 40, crane);
    c.rect(lx - 3, ly - 4, 8, 5, crane);
    c.rect(lx + 4, ly - 3, 2, 3, rgb(palette::LAMP));
    for yy in 0..90 {
        let w = yy as f32 * 0.5;
        let cx = lx as f32 + 8.0 + yy as f32 * 1.4;
        for xx in (cx - w) as i32..(cx + w) as i32 {
            if (xx + yy) % 4 == 0 && ly + yy < 180 {
                c.set_a(xx, ly + yy, [0xff, 0xe8, 0xa0], 70);
            }
        }
    }
    c.image(images)
}

// ---------------------------------------------------------------- смены

fn rope_slots(k: usize, c: usize) -> Vec<usize> {
    (0..c).map(|j| (((j as f32 + 0.5) * k as f32 / c as f32) as usize).min(k - 1)).collect()
}

/// Расставить всех по ролям смены `s`.
fn assign_shift(tz: &mut Tz, s: usize) {
    let n = tz.ps.len();
    let k = tz.ropes.len();
    let c = tz.catchers;
    for r in tz.ropes.iter_mut() {
        r.holder = None;
        r.load = None;
    }
    let slots = rope_slots(k, c);
    let mut catchers = vec![];
    for (j, &rope) in slots.iter().enumerate() {
        let who = tz.order[(s * c + j) % n];
        tz.ropes[rope].holder = Some(who);
        catchers.push((who, rope));
    }
    tz.queue.clear();
    // прыгуны встают в очередь в порядке «кто меньше прыгал — тот первый»
    let mut jumpers: Vec<usize> = (0..n).filter(|i| !catchers.iter().any(|c| c.0 == *i)).collect();
    jumpers.sort_by_key(|&i| tz.ps[i].score);
    for (q, &i) in jumpers.iter().enumerate() {
        tz.ps[i].st = St::Queue;
        tz.ps[i].pos = tz.slot(q);
        tz.ps[i].wait = 0.0;
        tz.queue.push(i);
    }
    for (who, rope) in catchers {
        tz.ps[who].st = St::Catcher(rope);
        tz.ps[who].pos = tz.rope_end(rope, tz.t);
    }
}

// ---------------------------------------------------------------- создание сцены

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut rng: ResMut<GameRng>) {
    let n = roster.len();
    let k = if n <= 4 { 3 } else { 4 };
    let xs: Vec<f32> = if k == 3 { vec![-62.0, 0.0, 62.0] } else { vec![-78.0, -26.0, 26.0, 78.0] };
    let edge = xs[0] - 42.0;
    let base_phase = rng.range(0.0, 6.0);
    let ropes: Vec<Rope> = xs.iter().enumerate().map(|(j, &x)| Rope { anchor: Vec2::new(x, ANCHOR_Y), phase: base_phase + j as f32 * 1.9, holder: None, load: None }).collect();
    let mut order: Vec<usize> = (0..n).collect();
    rng.shuffle(&mut order);
    // смен × ловящих кратно n: все ловят поровну (9 игроков: 3 смены по 3, 10: 5 смен по 4)
    let catchers = if n == 9 { 3 } else { (n / 2).clamp(1, k) };
    let shifts = match n {
        3 | 5 | 7 => n,
        9 => 3,
        10 => 5,
        _ => 4,
    };
    let mut tz = Tz {
        ps: (0..n).map(|_| TP { st: St::Queue, pos: Vec2::ZERO, score: 0, catches: 0, betrays: 0, falls: 0, thr: 0.8, wait: 0.0 }).collect(),
        ropes,
        order,
        catchers,
        edge,
        // столько смен, чтобы все ловили примерно поровну
        shifts,
        shift_len: Game::Tarzanka.info().limit / shifts as f32,
        human: roster.me(),
        ..default()
    };
    assign_shift(&mut tz, 0);
    for i in 0..n {
        tz.ps[i].thr = bot_thr(&mut rng, 0.6);
    }

    let scope = DespawnOnExit(G);
    let bg = backdrop(&mut images, &tz);
    commands.spawn((Sprite::from_image(bg), Transform::from_xyz(0.0, 0.0, 0.0), scope.clone()));
    // мигающий огонёк крана
    commands.spawn((CraneLight, Sprite::from_color(palette::RED, Vec2::new(2.0, 2.0)), Transform::from_xyz(144.0, 85.0, 1.0), scope.clone()));
    let hook = hook_img(&mut images);
    let ring = ring_img(&mut images);
    for j in 0..tz.ropes.len() {
        commands.spawn((RopeLine(j), Sprite::from_color(Color::srgb(0.78, 0.69, 0.5), Vec2::new(1.0, ROPE_L)), Transform::from_xyz(0.0, 0.0, 9.0), scope.clone()));
        // кольцо на балке
        let a = tz.ropes[j].anchor;
        commands.spawn((Sprite::from_color(palette::INK, Vec2::new(3.0, 3.0)), Transform::from_translation(a.extend(9.5)), scope.clone()));
        commands.spawn((HookSprite(j), Sprite::from_image(hook.clone()), Transform::from_xyz(0.0, 0.0, 10.0), Visibility::Hidden, scope.clone()));
        commands.spawn((CatchRing(j), Sprite { image: ring.clone(), color: palette::LAMP, ..default() }, Transform::from_xyz(0.0, 0.0, 30.0), Visibility::Hidden, scope.clone()));
    }
    for d in 0..DOT_POOL {
        commands.spawn((Dot(d), Sprite::from_color(Color::WHITE, Vec2::new(2.0, 2.0)), Transform::from_xyz(0.0, 0.0, 25.0), Visibility::Hidden, scope.clone()));
    }
    for i in 0..n {
        let e = spawn_critter(&mut commands, &art, &roster, i, tz.ps[i].pos);
        commands.entity(e).insert((TzP(i), scope.clone())).remove::<YSort>();
        commands.spawn((FatBar(i, false), Sprite::from_color(palette::INK, Vec2::new(3.0, 14.0)), Transform::from_xyz(0.0, 0.0, 28.0), Visibility::Hidden, scope.clone()));
        commands.spawn((FatBar(i, true), Sprite::from_color(palette::RED, Vec2::new(1.0, 12.0)), Transform::from_xyz(0.0, 0.0, 28.5), Visibility::Hidden, scope.clone()));
    }
    commands.insert_resource(tz);
}

/// Тени под зверьками на виде сбоку не нужны.
fn hide_shadows(mut q: Query<&mut Visibility, With<CritterShadow>>) {
    for mut v in &mut q {
        if *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
}

fn bot_thr(rng: &mut GameRng, s: f32) -> f32 {
    (0.5 + 0.42 * s + rng.range(-0.18, 0.08)).clamp(0.3, 0.97)
}

// ---------------------------------------------------------------- боты

fn bots(time: Res<Time>, roster: Res<Roster>, skill: Res<BotSkill>, mut tz: ResMut<Tz>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>) {
    if tz.over.is_some() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    let n = tz.ps.len();
    let leader = tz.leader();
    for i in 0..n {
        if !roster.players.get(i).map(|p| p.is_bot).unwrap_or(false) {
            continue;
        }
        let s = skill.get(i);
        let mut it = Intent::default();
        match tz.ps[i].st {
            St::Queue | St::Hang { .. } => {
                if let Some((_, _, _, _, _, q)) = tz.plan_jump(i) {
                    tz.ps[i].wait += dt;
                    // долго ждём — соглашаемся на прыжок похуже
                    let thr = tz.ps[i].thr - (tz.ps[i].wait - 3.0).max(0.0) * 0.12;
                    let sleepy_slip = rng.chance((1.0 - s) * 0.25 * dt);
                    if q >= thr || sleepy_slip {
                        it.action = true;
                        tz.ps[i].wait = 0.0;
                        tz.ps[i].thr = bot_thr(&mut rng, s);
                    }
                }
            }
            St::Catcher(rope) => {
                // ищем летящего к нам
                let now = tz.t;
                let my_score = tz.ps[i].score;
                let my_betrays = tz.ps[i].betrays;
                for j in 0..n {
                    let jumper_score = tz.ps[j].score;
                    if let St::Fly { goal: Goal::Rope(g), ok, t, dur, caught, dropped, ref mut plan, .. } = tz.ps[j].st {
                        if g != rope || caught || dropped {
                            continue;
                        }
                        if *plan == Plan::None {
                            let mut p_betray = 0.04;
                            if s > 0.8 {
                                p_betray += 0.05;
                            }
                            if my_score >= leader && leader > 0 {
                                p_betray += 0.08;
                            }
                            if jumper_score >= leader && leader > 0 {
                                p_betray += 0.05;
                            }
                            if my_betrays >= 2 || !ok {
                                p_betray = 0.0;
                            }
                            let p_miss = (1.0 - s) * 0.12;
                            *plan = if rng.chance(p_betray) {
                                Plan::Betray(dur - rng.range(0.05, 0.3))
                            } else if rng.chance(p_miss) {
                                Plan::Miss
                            } else {
                                // реакция: сонные жмут позже, иногда опаздывают
                                let late = rng.range(-0.3, 0.05 + (1.0 - s) * 0.2);
                                Plan::Catch(dur + late)
                            };
                        }
                        let _ = now;
                        match *plan {
                            Plan::Catch(at) if t >= at => it.action = true,
                            Plan::Betray(at) if t >= at => it.alt = true,
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
        intents.set(i, it);
    }
}

// ---------------------------------------------------------------- логика

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    roster: Res<Roster>,
    mut tz: ResMut<Tz>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut out: MessageWriter<RoundOver>,
) {
    let dt = time.delta_secs().min(0.1);
    let n = tz.ps.len().min(roster.len());
    tz.banner -= dt;
    if let Some(t0) = tz.over {
        // время сцены заморожено, считаем паузу отдельно
        tz.over = Some(t0 + dt);
        if t0 + dt > 1.4 && !tz.sent {
            tz.sent = true;
            let scores: Vec<f32> = (0..n).map(|i| tz.ps[i].score as f32).collect();
            let mut r = RoundOver::from_scores(&scores);
            for i in 0..n {
                let b = (tz.ps[i].betrays as i32 * 2).min(4);
                if b > 0 {
                    r.bonus.push((i, b));
                }
            }
            let traitor = (0..n).max_by_key(|&i| tz.ps[i].betrays).filter(|&i| tz.ps[i].betrays > 0);
            r.note = traitor.map(|i| format!("{} не поймал(а) {} раз(а)", roster.players[i].name, tz.ps[i].betrays));
            out.write(r);
        }
        return;
    }
    tz.t = clock.elapsed;
    let now = tz.t;
    if clock.time_up() {
        tz.over = Some(0.0);
        sfx.write(Sfx::Win);
        return;
    }

    // смена ролей
    let next_shift_at = tz.shift_len * (tz.shift + 1) as f32;
    if tz.shift + 1 < tz.shifts && now >= next_shift_at && tz.pending.is_none() {
        tz.pending = Some(now);
    }
    if let Some(p0) = tz.pending {
        let busy = tz.ps.iter().any(|p| matches!(p.st, St::Hang { .. } | St::Fly { .. } | St::Fall { .. }));
        if !busy || now - p0 > 6.0 {
            tz.pending = None;
            tz.shift += 1;
            let s = tz.shift;
            assign_shift(&mut tz, s);
            tz.banner = 2.0;
            sfx.write(Sfx::Whoosh);
            for i in 0..n {
                let p = tz.ps[i].pos;
                burst(&mut commands, &mut rng, p + Vec2::new(0.0, 6.0), palette::CREAM, 6, 30.0, 26.0);
            }
            return;
        }
    }

    for i in 0..n {
        let it = intents.get(i);
        let st = tz.ps[i].st;
        match st {
            St::Queue => {
                // подходим к своему месту в очереди
                let qi = tz.queue.iter().position(|&q| q == i).unwrap_or(0);
                let target = tz.slot(qi);
                let d = target.x - tz.ps[i].pos.x;
                tz.ps[i].pos.x += d.clamp(-55.0 * dt, 55.0 * dt);
                tz.ps[i].pos.y = PLAT_Y;
                if it.action {
                    try_jump(&mut tz, i, &mut sfx);
                }
            }
            St::Catcher(rope) => {
                tz.ps[i].pos = tz.rope_end(rope, now);
                if it.action || it.alt {
                    catcher_press(&mut tz, i, rope, it.action, &mut sfx, &mut commands, &mut rng);
                }
            }
            St::Hang { rope, t } => {
                let blocked = tz.plan_jump(i).is_none();
                let nt = if blocked { t } else { t + dt };
                tz.ps[i].st = St::Hang { rope, t: nt };
                let g = tz.grip(rope, now);
                tz.ps[i].pos = g + tz.dir(rope, now) * BODY;
                if it.action {
                    try_jump(&mut tz, i, &mut sfx);
                } else if nt > HANG_MAX {
                    // лапы устали — сорвался
                    tz.ropes[rope].load = None;
                    tz.ps[i].st = St::Fall { vel: Vec2::new(10.0, 0.0) };
                    sfx.write(Sfx::Slip);
                }
            }
            St::Fly { h0, v0, t, dur, goal, ok, caught, dropped, plan } => {
                let nt = t + dt;
                let h = h0 + v0 * nt + 0.5 * Vec2::new(0.0, GRAV) * nt * nt;
                tz.ps[i].pos = h - Vec2::new(0.0, 16.0);
                tz.ps[i].st = St::Fly { h0, v0, t: nt, dur, goal, ok, caught, dropped, plan };
                if nt >= dur {
                    match goal {
                        Goal::Finish if ok => {
                            tz.ps[i].pos = tz.finish_spot();
                            tz.ps[i].score += 2;
                            tz.ps[i].st = St::Finish { t: 0.0 };
                            sfx.write(Sfx::Coin);
                            let p = tz.ps[i].pos;
                            burst(&mut commands, &mut rng, p + Vec2::new(0.0, 4.0), palette::LAMP, 10, 50.0, 26.0);
                        }
                        Goal::Rope(j) => {
                            let hook = tz.ropes[j].holder.is_none();
                            if ok && !dropped && (caught || hook) {
                                attach(&mut tz, i, j, &mut sfx);
                            } else if dropped || !ok || nt >= dur + CATCH_LATE {
                                let vel = v0 + Vec2::new(0.0, GRAV) * nt;
                                tz.ps[i].st = St::Fall { vel: Vec2::new(vel.x * 0.5, vel.y.min(0.0)) };
                                tz.ps[i].falls += 1;
                                sfx.write(Sfx::Whoosh);
                            }
                        }
                        Goal::Finish => {
                            let vel = v0 + Vec2::new(0.0, GRAV) * nt;
                            tz.ps[i].st = St::Fall { vel: Vec2::new(vel.x * 0.5, vel.y.min(0.0)) };
                            tz.ps[i].falls += 1;
                            sfx.write(Sfx::Whoosh);
                        }
                    }
                }
            }
            St::Fall { mut vel } => {
                vel.y += GRAV * dt;
                let mut p = tz.ps[i].pos + vel * dt;
                let lo = tz.edge + 6.0;
                let hi = -tz.edge - 6.0;
                if p.y < PLAT_Y - 2.0 {
                    p.x = p.x.clamp(lo, hi);
                }
                tz.ps[i].pos = p;
                tz.ps[i].st = St::Fall { vel };
                if p.y <= REBAR_Y - 2.0 {
                    tz.ps[i].pos.y = REBAR_Y - 2.0;
                    tz.ps[i].st = St::Impaled { t: 0.0 };
                    sfx.write(Sfx::Thud);
                    sfx.write(Sfx::Fail);
                    burst(&mut commands, &mut rng, Vec2::new(p.x, REBAR_Y), palette::MUD, 10, 40.0, 26.0);
                }
            }
            St::Impaled { t } => {
                // жми действие — слезаешь с арматуры быстрее
                let nt = t + dt + if it.action { 0.6 } else { 0.0 };
                tz.ps[i].st = if nt > IMPALE_MAX { St::Return { t: 0.0 } } else { St::Impaled { t: nt } };
            }
            St::Finish { t } => {
                let nt = t + dt;
                if nt > 0.6 {
                    tz.ps[i].pos.x += 70.0 * dt;
                }
                tz.ps[i].st = if tz.ps[i].pos.x > 172.0 { St::Return { t: 0.0 } } else { St::Finish { t: nt } };
            }
            St::Return { t } => {
                let nt = t + dt;
                if nt > 0.5 {
                    tz.ps[i].pos = Vec2::new(-172.0, PLAT_Y);
                    tz.ps[i].st = St::Queue;
                    tz.ps[i].wait = 0.0;
                    tz.queue.push(i);
                } else {
                    tz.ps[i].st = St::Return { t: nt };
                }
            }
        }
    }
}

fn try_jump(tz: &mut Tz, i: usize, sfx: &mut MessageWriter<Sfx>) {
    let Some((h0, v0, dur, goal, ok, _q)) = tz.plan_jump(i) else {
        sfx.write(Sfx::Click);
        return;
    };
    match tz.ps[i].st {
        St::Queue => {
            tz.queue.retain(|&q| q != i);
        }
        St::Hang { rope, .. } => {
            tz.ropes[rope].load = None;
        }
        _ => {}
    }
    tz.ps[i].st = St::Fly { h0, v0, t: 0.0, dur, goal, ok, caught: false, dropped: false, plan: Plan::None };
    sfx.write(Sfx::Jump);
}

fn attach(tz: &mut Tz, i: usize, j: usize, sfx: &mut MessageWriter<Sfx>) {
    tz.ps[i].st = St::Hang { rope: j, t: 0.0 };
    tz.ropes[j].load = Some(i);
    tz.ps[i].score += 1;
    if let Some(h) = tz.ropes[j].holder {
        tz.ps[h].score += 1;
        tz.ps[h].catches += 1;
    }
    sfx.write(Sfx::Cap);
}

fn catcher_press(tz: &mut Tz, me: usize, rope: usize, catch: bool, sfx: &mut MessageWriter<Sfx>, commands: &mut Commands, rng: &mut GameRng) {
    let n = tz.ps.len();
    // кто летит к нам и сейчас в окне ловли
    let target = (0..n).find(|&j| match tz.ps[j].st {
        St::Fly { goal: Goal::Rope(g), t, dur, ok, caught, dropped, .. } => {
            g == rope && !caught && !dropped && ok && t >= dur - CATCH_EARLY && t <= dur + CATCH_LATE
        }
        _ => false,
    });
    let Some(j) = target else { return };
    if let St::Fly { caught, dropped, .. } = &mut tz.ps[j].st {
        if catch {
            *caught = true;
        } else {
            *dropped = true;
        }
    }
    if !catch {
        tz.ps[me].betrays += 1;
        sfx.write(Sfx::Whoosh);
        let p = tz.grip(rope, tz.t);
        for _ in 0..4 {
            spawn_particle(commands, p + Vec2::new(rng.range(-4.0, 4.0), 0.0), Vec2::new(rng.range(-20.0, 20.0), rng.range(10.0, 30.0)), palette::RED, 0.6, 30.0, 27.0, 2.0);
        }
    }
}

// ---------------------------------------------------------------- картинка

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn sync(
    tz: Option<Res<Tz>>,
    roster: Res<Roster>,
    mut hud: ResMut<HudLine>,
    mut critters: Query<(&TzP, &mut Transform, &mut Critter)>,
    mut ropes: Query<(&RopeLine, &mut Transform), Without<TzP>>,
    mut hooks: Query<(&HookSprite, &mut Transform, &mut Visibility), (Without<TzP>, Without<RopeLine>)>,
    mut rings: Query<(&CatchRing, &mut Transform, &mut Visibility, &mut Sprite), (Without<TzP>, Without<RopeLine>, Without<HookSprite>)>,
    mut dots: Query<(&Dot, &mut Transform, &mut Visibility, &mut Sprite), (Without<TzP>, Without<RopeLine>, Without<HookSprite>, Without<CatchRing>)>,
    mut bars: Query<(&FatBar, &mut Transform, &mut Visibility), (Without<TzP>, Without<RopeLine>, Without<HookSprite>, Without<CatchRing>, Without<Dot>)>,
    mut light: Query<&mut Visibility, (With<CraneLight>, Without<HookSprite>, Without<CatchRing>, Without<Dot>, Without<FatBar>)>,
) {
    let Some(tz) = tz else { return };
    let now = tz.t;
    let over = tz.over.is_some();
    let best = tz.ps.iter().map(|p| p.score).max().unwrap_or(0);
    let worst = tz.ps.iter().map(|p| p.score).min().unwrap_or(0);
    for (p, mut tf, mut c) in &mut critters {
        let Some(st) = tz.ps.get(p.0) else { continue };
        tf.translation.x = st.pos.x.round();
        tf.translation.y = st.pos.y.round();
        let (anim, rot, z, left) = match st.st {
            St::Queue => (if (tz.slot(tz.queue.iter().position(|&q| q == p.0).unwrap_or(0)).x - st.pos.x).abs() > 1.0 { Anim::Run } else { Anim::Idle }, 0.0, 12.0, false),
            St::Catcher(r) => (Anim::Idle, std::f32::consts::PI + tz.theta(r, now), 11.0, true),
            St::Hang { rope, .. } => (Anim::Carry, tz.theta(rope, now), 12.0, false),
            St::Fly { .. } => (Anim::Run, 0.0, 13.0, false),
            St::Fall { .. } => (Anim::Fail, 0.0, 13.0, false),
            St::Impaled { .. } => (Anim::Fail, 0.0, 12.0, false),
            St::Finish { t } => (if t < 0.6 { Anim::Win } else { Anim::Run }, 0.0, 12.0, false),
            St::Return { .. } => (Anim::Hidden, 0.0, 12.0, false),
        };
        c.anim = anim;
        c.carry_prop = false;
        c.facing_left = left;
        if over && !matches!(st.st, St::Return { .. } | St::Catcher(_) | St::Hang { .. }) {
            if st.score == best && best > worst {
                c.anim = Anim::Win;
            } else if st.score == worst && best > worst {
                c.anim = Anim::Fail;
            }
        }
        tf.rotation = Quat::from_rotation_z(rot);
        tf.translation.z = z;
    }
    for (r, mut tf) in &mut ropes {
        let Some(_) = tz.ropes.get(r.0) else { continue };
        let th = tz.theta(r.0, now);
        let mid = tz.ropes[r.0].anchor + tz.dir(r.0, now) * (ROPE_L / 2.0);
        tf.translation.x = mid.x;
        tf.translation.y = mid.y;
        tf.rotation = Quat::from_rotation_z(th);
    }
    for (h, mut tf, mut v) in &mut hooks {
        let Some(rope) = tz.ropes.get(h.0) else { continue };
        *v = if rope.holder.is_none() { Visibility::Inherited } else { Visibility::Hidden };
        let p = tz.rope_end(h.0, now) + tz.dir(h.0, now) * 9.0;
        tf.translation.x = p.x.round();
        tf.translation.y = p.y.round();
        tf.rotation = Quat::from_rotation_z(tz.theta(h.0, now));
    }
    // кольцо «лови!» у лап ловца, когда к нему летят
    for (r, mut tf, mut v, mut sp) in &mut rings {
        let mut show = false;
        for p in &tz.ps {
            if let St::Fly { goal: Goal::Rope(g), t, dur, ok, caught, dropped, .. } = p.st {
                if g == r.0 && ok && !caught && !dropped && tz.ropes[g].holder.is_some() {
                    show = true;
                    let in_win = t >= dur - CATCH_EARLY;
                    sp.color = if in_win { Color::srgb(0.56, 0.9, 0.48) } else { palette::LAMP };
                    if !in_win && ((now * 10.0) as i32) % 2 == 0 {
                        show = false;
                    }
                }
            }
        }
        let g = tz.grip(r.0, now);
        tf.translation.x = g.x.round();
        tf.translation.y = g.y.round();
        *v = if show && !over { Visibility::Inherited } else { Visibility::Hidden };
    }
    // пунктир траектории для тех, кто готовится прыгать
    let mut lines: Vec<(Vec<Vec2>, Color)> = vec![];
    if !over {
        for (i, p) in tz.ps.iter().enumerate() {
            let ready = match p.st {
                St::Hang { .. } => true,
                St::Queue => tz.queue.first() == Some(&i) && p.pos.distance(tz.slot(0)) < 2.0,
                _ => false,
            };
            if !ready {
                continue;
            }
            let human = Some(i) == tz.human;
            let alpha = if human || tz.human.is_none() { 0.95 } else { 0.5 };
            match tz.plan_jump(i) {
                Some((_, _, _, _, false, _)) if !human && tz.human.is_some() => {}
                Some((h0, v0, dur, _, ok, q)) => {
                    let col = if !ok {
                        Color::srgba(1.0, 0.44, 0.35, alpha)
                    } else if q > 0.85 {
                        Color::srgba(0.56, 0.9, 0.48, alpha)
                    } else {
                        Color::srgba(1.0, 0.84, 0.42, alpha)
                    };
                    let steps = DOTS_PER;
                    let tmax = if ok { dur } else { dur * 1.3 };
                    let pts = (1..=steps).map(|k| {
                        let t = tmax * k as f32 / steps as f32;
                        h0 + v0 * t + 0.5 * Vec2::new(0.0, GRAV) * t * t
                    }).collect();
                    lines.push((pts, col));
                }
                None if human => {
                    // ждём: следующая тарзанка занята
                    let h = p.pos + Vec2::new(10.0, 20.0);
                    lines.push((vec![h, h + Vec2::new(3.0, 0.0), h + Vec2::new(6.0, 0.0)], Color::srgba(0.6, 0.6, 0.65, 0.9)));
                }
                None => {}
            }
        }
    }
    let flat: Vec<(Vec2, Color)> = lines.into_iter().flat_map(|(pts, c)| pts.into_iter().map(move |p| (p, c))).collect();
    for (d, mut tf, mut v, mut sp) in &mut dots {
        if let Some((p, c)) = flat.get(d.0) {
            tf.translation.x = p.x.round();
            tf.translation.y = p.y.round();
            sp.color = *c;
            *v = Visibility::Inherited;
        } else {
            *v = Visibility::Hidden;
        }
    }
    // усталость лап у висящих
    for (b, mut tf, mut v) in &mut bars {
        let Some(p) = tz.ps.get(b.0) else { continue };
        if let St::Hang { t, .. } = p.st {
            if t > 1.5 && !over {
                *v = Visibility::Inherited;
                let k = (1.0 - t / HANG_MAX).clamp(0.0, 1.0);
                let base = p.pos + Vec2::new(-9.0, 8.0);
                tf.translation.x = base.x.round();
                if b.1 {
                    tf.scale.y = k.max(0.01);
                    tf.translation.y = (base.y - 6.0 * (1.0 - k)).round();
                } else {
                    tf.translation.y = base.y.round();
                }
                continue;
            }
        }
        *v = Visibility::Hidden;
    }
    if let Ok(mut v) = light.single_mut() {
        *v = if (now * 1.5) as i32 % 2 == 0 { Visibility::Inherited } else { Visibility::Hidden };
    }
    // HUD
    let me = tz.human.unwrap_or(0);
    if let Some(p) = tz.ps.get(me) {
        let role = match p.st {
            St::Catcher(_) => "ловец: Пробел ловит, Shift нет",
            St::Queue => {
                if tz.pending.is_some() {
                    "ждём смену"
                } else {
                    "прыгун: прыгай на зелёном"
                }
            }
            St::Hang { .. } => "отпускай на зелёном",
            St::Fly { .. } => "летишь!",
            St::Fall { .. } => "падаешь!",
            St::Impaled { .. } => "на арматуре: жми Пробел",
            St::Finish { .. } | St::Return { .. } => "обратно в очередь",
        };
        let s = if tz.banner > 0.0 { format!("СМЕНА РОЛЕЙ! {} очк.", p.score) } else { format!("{} очк. · {}", p.score, role) };
        if hud.0 != s {
            hud.0 = s;
        }
    }
    let _ = roster;
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, logic.in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, (sync, hide_shadows).after(GameSet::Logic).before(GameSet::Visual).run_if(on_screen(G)));
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<TzP>();
    r.comp::<RopeLine>();
    r.comp::<HookSprite>();
    r.comp::<CatchRing>();
    r.comp::<Dot>();
    r.comp::<FatBar>();
    r.comp::<CraneLight>();
    r.res::<Tz>();
}
