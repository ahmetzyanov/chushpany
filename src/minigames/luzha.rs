//! «Лужа»: вид сверху, двор после ливня. Сухой пятачок ступенчато сжимается,
//! зверьки толкаются рывками. Кто ногами в воде — выбыл. Последний сухой — первый.
use bevy::prelude::*;

use super::{on_screen, playing, Game};
use crate::art::{self, Art};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;

const G: Game = Game::Luzha;

/// Пятачок — эллипс, по x шире во столько раз.
const ASPECT: f32 = 1.55;
/// Скорость бега.
const SPEED: f32 = 52.0;
/// Рывок: длительность, скорость, откат.
const DASH_T: f32 = 0.2;
const DASH_V: f32 = 165.0;
const COOLDOWN: f32 = 1.0;
/// Скорость отлёта того, в кого врезались.
const KNOCK: f32 = 135.0;
/// Проскальзывание после промаха.
const SLIDE: f32 = 75.0;
/// Трение для отлёта/скольжения (1/с).
const FRICTION: f32 = 4.5;
/// Радиус тела для толкотни.
const BODY_R: f32 = 5.0;
/// Расстояние, на котором рывок попадает.
const HIT_DIST: f32 = 11.0;
/// Пауза после решающего события.
const END_PAUSE: f32 = 1.3;

/// Шаги сжатия: когда начинается сжатие и до какого радиуса (по y). Последний — к ~31 с при лимите 35.
const STEPS: [(f32, f32); 9] = [
    (3.0, 66.0),
    (6.0, 56.0),
    (10.0, 47.0),
    (13.0, 39.0),
    (17.0, 32.0),
    (20.0, 25.0),
    (24.0, 19.0),
    (27.0, 14.0),
    (31.0, 10.0),
];
const START_R: f32 = 78.0;
/// Предупреждение перед шагом и длительность самого сжатия.
const WARN: f32 = 2.0;
const SHRINK: f32 = 1.2;

/// Фонарь (мир): свет на асфальте и отражение в воде.
const LAMP_POS: Vec2 = Vec2::new(118.0, 44.0);

const TEX_W: usize = 320;
const LUT_N: usize = 512;
const TEX_H: usize = 180;

#[derive(Resource, Clone)]
struct Puddle {
    center: Vec2,
    radius: f32,
    from_c: Vec2,
    from_r: f32,
    to_c: Vec2,
    to_r: f32,
    /// Индекс следующего шага.
    step: usize,
    /// Идёт сжатие: прогресс 0..1.
    shrinking: Option<f32>,
    phases: [f32; 3],
    /// Время анимации воды (идёт и на заставке).
    t: f32,
    /// Время выбывания каждого игрока.
    out_at: Vec<Option<f32>>,
    done_at: Option<f32>,
    sent: bool,
    tex: Handle<Image>,
    /// Статичный слой асфальта (RGBA).
    base: Vec<[u8; 4]>,
    /// Капли-кружки на воде: центр, возраст.
    ripples: Vec<(Vec2, f32)>,
    ripple_acc: f32,
}

impl Puddle {
    /// Неровный край: множитель радиуса для угла.
    fn wobble(&self, a: f32, t: f32) -> f32 {
        1.0 + 0.07 * (3.0 * a + self.phases[0]).sin() + 0.05 * (5.0 * a + self.phases[1]).sin() + 0.025 * (9.0 * a + self.phases[2] + t * 0.9).sin()
    }
    /// Насколько точка за краем (в пикселях по y): > 0 — вода.
    fn edge(&self, p: Vec2, c: Vec2, r: f32) -> f32 {
        let d = p - c;
        let q = Vec2::new(d.x / ASPECT, d.y);
        let a = q.y.atan2(q.x);
        q.length() - r * self.wobble(a, self.t)
    }
    /// Таблица неровности края на текущий момент (для быстрой перерисовки).
    fn lut(&self) -> Vec<f32> {
        (0..LUT_N).map(|k| self.wobble(-std::f32::consts::PI + k as f32 / LUT_N as f32 * std::f32::consts::TAU, self.t)).collect()
    }
    fn edge_lut(p: Vec2, c: Vec2, r: f32, lut: &[f32]) -> f32 {
        let d = p - c;
        let q = Vec2::new(d.x / ASPECT, d.y);
        let a = q.y.atan2(q.x);
        let k = (((a + std::f32::consts::PI) / std::f32::consts::TAU) * LUT_N as f32) as usize % LUT_N;
        q.length() - r * lut[k]
    }
    fn water(&self, p: Vec2) -> f32 {
        self.edge(p, self.center, self.radius)
    }
    /// Доля от центра до края (0 центр, 1 край) для безопасной зоны (следующего шага, если он близко).
    fn safe_ratio(&self, p: Vec2, now: f32) -> f32 {
        let (c, r) = self.safe_zone(now);
        let d = p - c;
        let q = Vec2::new(d.x / ASPECT, d.y);
        let a = q.y.atan2(q.x);
        q.length() / (r * self.wobble(a, self.t)).max(1.0)
    }
    fn warning(&self, now: f32) -> bool {
        self.shrinking.is_none() && STEPS.get(self.step).map(|s| now >= s.0 - WARN).unwrap_or(false)
    }
    fn safe_zone(&self, now: f32) -> (Vec2, f32) {
        if self.shrinking.is_some() || self.warning(now) { (self.to_c, self.to_r) } else { (self.center, self.radius) }
    }
}

#[derive(Component, Clone)]
struct Pl {
    i: usize,
    vel: Vec2,
    dash: f32,
    dash_dir: Vec2,
    cd: f32,
    /// Потеря управления после удара/промаха.
    lock: f32,
    face: Vec2,
    out: bool,
}

#[derive(Component, Clone)]
struct Floater {
    vel: Vec2,
    phase: f32,
}

#[derive(Component, Clone)]
struct WetRing {
    t: f32,
}

#[derive(Component, Clone)]
struct Backdrop;

/// Память ботов.
#[derive(Resource, Default, Clone)]
struct Brains(Vec<Brain>);

#[derive(Clone, Default)]
struct Brain {
    offset: Vec2,
    offset_t: f32,
    react: f32,
    react_need: f32,
    goof: f32,
    goof_dir: Vec2,
    think: f32,
    last_mv: Vec2,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (puddle_step, logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, (render_water, floaters, wet_rings).in_set(GameSet::Visual).run_if(on_screen(G)));
}

fn px(c: Color) -> [u8; 4] {
    let s = c.to_srgba();
    [(s.red * 255.0).round() as u8, (s.green * 255.0).round() as u8, (s.blue * 255.0).round() as u8, 255]
}

fn mix(a: [u8; 4], b: [u8; 4], k: f32) -> [u8; 4] {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), 255]
}

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

fn tex_to_world(x: usize, y: usize) -> Vec2 {
    Vec2::new(x as f32 - 159.5, 89.5 - y as f32)
}

/// Асфальт: крапинки, трещины, классики мелом, свет фонаря.
fn build_base(rng: &mut GameRng) -> Vec<[u8; 4]> {
    let asph = px(palette::ASPHALT);
    let dark = px(palette::ASPHALT_DARK);
    let curb = px(palette::CURB);
    let chalk = px(palette::CREAM);
    let lamp = px(palette::LAMP);
    let mut b = vec![asph; TEX_W * TEX_H];
    for y in 0..TEX_H {
        for x in 0..TEX_W {
            let h = hash(x as i32, y as i32);
            let i = y * TEX_W + x;
            if h < 0.07 {
                b[i] = dark;
            } else if h > 0.995 {
                b[i] = curb;
            }
        }
    }
    // трещины: случайные блуждания
    for _ in 0..7 {
        let mut p = Vec2::new(rng.range(20.0, 300.0), rng.range(20.0, 160.0));
        let mut a = rng.range(0.0, std::f32::consts::TAU);
        for _ in 0..rng.int(12, 30) {
            a += rng.range(-0.6, 0.6);
            p += Vec2::new(a.cos(), a.sin());
            let (x, y) = (p.x as i32, p.y as i32);
            if x >= 0 && y >= 0 && (x as usize) < TEX_W && (y as usize) < TEX_H {
                b[y as usize * TEX_W + x as usize] = dark;
            }
        }
    }
    // классики мелом (прерывистые линии)
    let ox = 118;
    let oy = 96;
    let cells = [(0, 0, 12, 10), (0, 10, 12, 10), (-6, 20, 12, 10), (6, 20, 12, 10), (0, 30, 12, 10), (-6, 40, 12, 10), (6, 40, 12, 10)];
    for (cx, cy, w, h) in cells {
        let (x0, y0) = (ox + cx, oy - cy);
        for k in 0..=w {
            for yy in [y0, y0 - h] {
                if hash(x0 + k, yy) > 0.25 {
                    b[(yy as usize) * TEX_W + (x0 + k) as usize] = chalk;
                }
            }
        }
        for k in 0..=h {
            for xx in [x0, x0 + w] {
                if hash(xx, y0 - k) > 0.25 {
                    b[((y0 - k) as usize) * TEX_W + xx as usize] = chalk;
                }
            }
        }
    }
    // свет фонаря дизерингом
    let lit = mix(asph, lamp, 0.3);
    let lit_dark = mix(dark, lamp, 0.25);
    for y in 0..TEX_H {
        for x in 0..TEX_W {
            let p = tex_to_world(x, y) - LAMP_POS;
            let d = (p.x / 1.4).hypot(p.y);
            let i = y * TEX_W + x;
            let pat = (x + y) % 2 == 0;
            let pat3 = (x + 2 * y) % 5 == 0;
            if d < 18.0 && pat || d < 30.0 && pat3 {
                b[i] = if b[i] == dark { lit_dark } else { lit };
            }
        }
    }
    b
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut rng: ResMut<GameRng>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    let base = build_base(&mut rng);
    let data: Vec<u8> = base.iter().flatten().copied().collect();
    let tex = images.add(art::rgba_image(TEX_W as u32, TEX_H as u32, data));
    commands.spawn((Backdrop, Sprite { image: tex.clone(), ..default() }, Transform::from_xyz(0.0, 0.0, 0.0), scope.clone()));

    let center = Vec2::new(0.0, -6.0);
    let mut pud = Puddle {
        center,
        radius: START_R,
        from_c: center,
        from_r: START_R,
        to_c: center,
        to_r: START_R,
        step: 0,
        shrinking: None,
        phases: [rng.range(0.0, 6.28), rng.range(0.0, 6.28), rng.range(0.0, 6.28)],
        t: 0.0,
        out_at: vec![None; n],
        done_at: None,
        sent: false,
        tex,
        base,
        ripples: Vec::new(),
        ripple_acc: 0.0,
    };
    plan_step(&mut pud, &mut rng);

    // фонарь сверху: столб и плафон
    let lamp = art::make(
        &mut images,
        &[".kkkkk.", "kyyyyyk", "kyccyyk", "kyyyyyk", ".kkkkk.", "...k...", "..kkk.."],
        &[('k', art::K), ('y', [0xff, 0xd6, 0x6b]), ('c', [0xff, 0xf1, 0xc4])],
    );
    commands.spawn((Sprite { image: lamp, ..default() }, Transform::from_xyz(LAMP_POS.x, LAMP_POS.y + 3.0, 8.0), scope.clone()));
    // скамейка в воде слева сверху и урна справа снизу
    let bench = art::make(
        &mut images,
        &["kkkkkkkkkkkkkkkkkk", "kwwwwwwwwwwwwwwwwk", "kddddddddddddddddk", "kwwwwwwwwwwwwwwwwk", "kddddddddddddddddk", "kkkkkkkkkkkkkkkkkk", ".kk............kk."],
        &[('k', art::K), ('w', [0xa8, 0x57, 0x4a]), ('d', [0x7a, 0x3a, 0x30])],
    );
    commands.spawn((Sprite { image: bench, ..default() }, Transform::from_xyz(-128.0, 66.0, 8.0), scope.clone()));
    let bin = art::make(
        &mut images,
        &[".kkkkkk.", "kggggggk", "kgkkkkgk", "kgkddkgk", "kgkkkkgk", "kggggggk", ".kkkkkk."],
        &[('k', art::K), ('g', [0x3f, 0x7d, 0x5a]), ('d', [0x2a, 0x26, 0x2e])],
    );
    commands.spawn((Sprite { image: bin, ..default() }, Transform::from_xyz(140.0, -72.0, 8.0), scope.clone()));

    // фантики и листья в воде
    let wrap_a = art::make(&mut images, &["k.kkk.k", ".krrrk.", "k.kkk.k"], &[('k', art::K), ('r', [0xff, 0x6f, 0x59])]);
    let wrap_b = art::make(&mut images, &["k.kkk.k", ".kyyyk.", "k.kkk.k"], &[('k', art::K), ('y', [0xff, 0xd6, 0x6b])]);
    let leaf_a = art::make(&mut images, &[".kkk.", "kgggk", ".kggk", "..kk."], &[('k', art::K), ('g', [0x7a, 0x9a, 0x4a])]);
    let leaf_b = art::make(&mut images, &[".kkk.", "kaaak", ".kaak", "..kk."], &[('k', art::K), ('a', [0xe0, 0xa9, 0x4a])]);
    let looks = [wrap_a, wrap_b, leaf_a, leaf_b];
    for k in 0..14 {
        let mut p = Vec2::ZERO;
        for _ in 0..40 {
            p = Vec2::new(rng.range(-155.0, 155.0), rng.range(-86.0, 80.0));
            if pud.water(p) > 6.0 {
                break;
            }
        }
        let img = looks[k % looks.len()].clone();
        commands.spawn((
            Floater { vel: Vec2::new(rng.range(-3.0, 3.0), rng.range(-2.0, 2.0)), phase: rng.range(0.0, 6.28) },
            Sprite { image: img, flip_x: rng.chance(0.5), ..default() },
            Transform::from_xyz(p.x.round(), p.y.round(), 3.0),
            scope.clone(),
        ));
    }

    // зверьки по кругу
    for i in 0..n {
        let a = std::f32::consts::TAU * i as f32 / n as f32 + 0.4;
        let p = center + Vec2::new(a.cos() * START_R * 0.5 * ASPECT, a.sin() * START_R * 0.5);
        let e = spawn_critter(&mut commands, &art, &roster, i, p.round());
        let face = (center - p).normalize_or(Vec2::X);
        commands.entity(e).insert((Pl { i, vel: Vec2::ZERO, dash: 0.0, dash_dir: face, cd: 0.5, lock: 0.0, face, out: false }, scope.clone()));
    }
    commands.insert_resource(pud);
    commands.insert_resource(Brains(vec![Brain::default(); n]));
    hud.0 = format!("На суше {n}/{n}");
}

/// Готовит следующий шаг: новый центр внутри текущего пятна.
fn plan_step(p: &mut Puddle, rng: &mut GameRng) {
    let Some(&(_, r)) = STEPS.get(p.step) else { return };
    let slack = (p.radius - r).max(0.0) * 0.6;
    let a = rng.range(0.0, std::f32::consts::TAU);
    let k = rng.range(0.0, 1.0);
    let mut c = p.center + Vec2::new(a.cos() * slack * ASPECT, a.sin() * slack) * k;
    // не вылезать за экран
    let mx = 150.0 - r * ASPECT * 1.15;
    c.x = c.x.clamp(-mx.max(0.0), mx.max(0.0));
    c.y = c.y.clamp(-84.0 + r * 1.15, 70.0 - r * 1.15);
    p.to_c = c;
    p.to_r = r;
}

fn puddle_step(time: Res<Time>, clock: Res<RoundClock>, mut pud: ResMut<Puddle>, mut rng: ResMut<GameRng>, mut sfx: MessageWriter<Sfx>, mut last_warn: Local<bool>) {
    let dt = time.delta_secs();
    let now = clock.elapsed;
    if let Some(k) = pud.shrinking {
        let k = (k + dt / SHRINK).min(1.0);
        // плавно, но ступенькой
        let e = k * k * (3.0 - 2.0 * k);
        pud.center = pud.from_c.lerp(pud.to_c, e);
        pud.radius = pud.from_r + (pud.to_r - pud.from_r) * e;
        if k >= 1.0 {
            pud.shrinking = None;
            pud.step += 1;
            plan_step(&mut pud, &mut rng);
        } else {
            pud.shrinking = Some(k);
        }
    } else if let Some(&(at, _)) = STEPS.get(pud.step) {
        if now >= at {
            pud.shrinking = Some(0.0);
            pud.from_c = pud.center;
            pud.from_r = pud.radius;
            sfx.write(Sfx::Splash);
        }
    }
    let w = pud.warning(now);
    if w && !*last_warn {
        sfx.write(Sfx::Beep);
    }
    *last_warn = w;
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    roster: Res<Roster>,
    mut pud: ResMut<Puddle>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut q: Query<(Entity, &mut Pl, &mut Transform, &mut Critter, &Children)>,
    mut bodies: Query<&mut Sprite, With<CritterBody>>,
) {
    let dt = time.delta_secs().min(0.1);
    if pud.done_at.is_some() {
        for (_, mut pl, _, mut c, _) in &mut q {
            pl.vel = Vec2::ZERO;
            pl.dash = 0.0;
            if !pl.out {
                c.anim = Anim::Win;
            }
        }
        return;
    }
    let mut list: Vec<_> = q.iter_mut().collect();
    // движение
    for (_, pl, tf, c, _) in list.iter_mut() {
        if pl.out {
            continue;
        }
        let it = intents.get(pl.i);
        pl.cd = (pl.cd - dt).max(0.0);
        pl.lock = (pl.lock - dt).max(0.0);
        if it.mv.length() > 0.2 && pl.lock <= 0.0 {
            pl.face = it.mv.normalize();
        }
        if it.action && pl.cd <= 0.0 && pl.dash <= 0.0 && pl.lock <= 0.0 {
            let dir = if it.mv.length() > 0.2 { it.mv.normalize() } else { pl.face };
            pl.dash = DASH_T;
            pl.dash_dir = dir;
            pl.cd = COOLDOWN;
            sfx.write(Sfx::Whoosh);
        }
        let v = if pl.dash > 0.0 {
            pl.dash -= dt;
            if pl.dash <= 0.0 {
                // промах: проскальзываем
                pl.vel = pl.dash_dir * SLIDE;
                pl.lock = 0.3;
            }
            if rng.chance(0.5) {
                spawn_particle(&mut commands, tf.translation.truncate(), -pl.dash_dir * 15.0, palette::CURB, 0.3, 0.0, 9.0, 1.0);
            }
            pl.dash_dir * DASH_V
        } else {
            let ctrl = if pl.lock > 0.0 { 0.25 } else { 1.0 };
            it.mv * SPEED * ctrl + pl.vel
        };
        pl.vel *= (-FRICTION * dt).exp();
        tf.translation.x += v.x * dt;
        tf.translation.y += v.y * dt;
        c.anim = if v.length() > 6.0 { Anim::Run } else { Anim::Idle };
        if v.x.abs() > 4.0 {
            c.facing_left = v.x < 0.0;
        }
    }
    // попадания рывком
    let n = list.len();
    for a in 0..n {
        if list[a].1.out || list[a].1.dash <= 0.0 {
            continue;
        }
        let pa = list[a].2.translation.truncate();
        let dir = list[a].1.dash_dir;
        let mut hit: Option<usize> = None;
        let mut best = HIT_DIST;
        for b in 0..n {
            if b == a || list[b].1.out {
                continue;
            }
            let d = list[b].2.translation.truncate().distance(pa);
            if d < best {
                best = d;
                hit = Some(b);
            }
        }
        if let Some(b) = hit {
            let pb = list[b].2.translation.truncate();
            let push = (dir * 0.75 + (pb - pa).normalize_or(dir) * 0.25).normalize_or(dir);
            {
                let tb = &mut list[b].1;
                tb.vel = push * KNOCK;
                tb.lock = 0.45;
                tb.dash = 0.0;
            }
            {
                let ta = &mut list[a].1;
                ta.dash = 0.0;
                ta.vel = -dir * 25.0;
                ta.lock = 0.15;
            }
            sfx.write(Sfx::Hit);
            let mid = (pa + pb) * 0.5 + Vec2::new(0.0, 8.0);
            burst(&mut commands, &mut rng, mid, palette::CREAM, 6, 50.0, 25.0);
        }
    }
    // толкотня и края экрана
    let mut pts: Vec<(Vec2, f32)> = list.iter().map(|(_, pl, tf, _, _)| (tf.translation.truncate(), if pl.out { 0.0 } else { BODY_R })).collect();
    let alive_idx: Vec<usize> = (0..n).filter(|&k| !list[k].1.out).collect();
    let mut sub: Vec<(Vec2, f32)> = alive_idx.iter().map(|&k| pts[k]).collect();
    separate(&mut sub);
    for (j, &k) in alive_idx.iter().enumerate() {
        pts[k] = sub[j];
    }
    for (k, (_, pl, tf, _, _)) in list.iter_mut().enumerate() {
        if pl.out {
            continue;
        }
        let p = pts[k].0.clamp(Vec2::new(-154.0, -87.0), Vec2::new(154.0, 76.0));
        tf.translation.x = p.x;
        tf.translation.y = p.y;
    }
    // кто в воде
    let now = clock.elapsed;
    for (e, pl, tf, c, children) in list.iter_mut() {
        let p = tf.translation.truncate();
        if pl.out {
            // если сухое пятно наползло — сползает дальше в воду
            let w = pud.water(p);
            if w < 5.0 {
                let d = (p - pud.center).normalize_or(Vec2::Y);
                tf.translation.x += d.x * 20.0 * dt;
                tf.translation.y += d.y * 20.0 * dt;
            }
            continue;
        }
        if pud.water(p) > 0.8 {
            debug!("luzha: {} в воде в {:.1} c, точка {:?}, скорость {:?}, рывок {:.2}, центр {:?} r {:.1}", pl.i, now, p, pl.vel, pl.dash, pud.center, pud.radius);
            pl.out = true;
            pl.vel = Vec2::ZERO;
            pl.dash = 0.0;
            if let Some(slot) = pud.out_at.get_mut(pl.i) {
                *slot = Some(now);
            }
            c.anim = Anim::Fail;
            sfx.write(Sfx::Splash);
            sfx.write(Sfx::Fail);
            burst(&mut commands, &mut rng, p + Vec2::new(0.0, 3.0), palette::PUDDLE_LIGHT, 18, 80.0, 25.0);
            burst(&mut commands, &mut rng, p + Vec2::new(0.0, 3.0), palette::SKY_BLUE, 8, 60.0, 25.0);
            // мокрый: синеватый оттенок и круги вокруг
            for ch in children.iter() {
                if let Ok(mut s) = bodies.get_mut(ch) {
                    s.color = Color::srgb(0.7, 0.8, 1.0);
                }
            }
            let ring = commands
                .spawn((WetRing { t: 0.0 }, Sprite::from_color(Color::NONE, Vec2::ONE), Transform::from_xyz(0.0, 0.0, -0.15)))
                .id();
            commands.entity(*e).add_child(ring);
        }
    }
    let alive = list.iter().filter(|x| !x.1.out).count();
    let total = roster.len();
    let human = roster.me();
    let me = human.and_then(|h| list.iter().find(|x| x.1.i == h));
    hud.0 = match me {
        Some(x) if x.1.out => format!("На суше {alive}/{total} · ты мокрый"),
        Some(x) if x.1.cd > 0.0 => format!("На суше {alive}/{total} · толчок…"),
        Some(_) => format!("На суше {alive}/{total} · толчок готов"),
        None => format!("На суше {alive}/{total}"),
    };
    if alive <= 1 || clock.time_up() {
        pud.done_at = Some(now);
        for (_, pl, _, c, _) in list.iter_mut() {
            if !pl.out {
                c.anim = Anim::Win;
            }
        }
        if alive >= 1 {
            sfx.write(Sfx::Win);
        }
    }
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut pud: ResMut<Puddle>, mut out: MessageWriter<RoundOver>) {
    let Some(at) = pud.done_at else { return };
    if pud.sent || clock.elapsed < at + END_PAUSE {
        return;
    }
    pud.sent = true;
    let n = roster.len();
    let scores: Vec<f32> = (0..n).map(|i| pud.out_at.get(i).copied().flatten().unwrap_or(1.0e6)).collect();
    let mut r = RoundOver::from_scores(&scores);
    let dry: Vec<String> = (0..n).filter(|&i| scores[i] >= 1.0e6).map(|i| roster.players[i].name.clone()).collect();
    r.note = Some(match dry.len() {
        0 => "Все искупались!".to_string(),
        1 => format!("{} остался сухим", dry[0]),
        _ => format!("Сухими остались: {}", dry.join(", ")),
    });
    out.write(r);
}

/// Боты: держатся у центра, толкают соседей у края, уворачиваются от рывков.
fn bots(
    time: Res<Time>,
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    pud: Res<Puddle>,
    mut brains: ResMut<Brains>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    q: Query<(&Pl, &Transform)>,
) {
    let dt = time.delta_secs();
    let now = clock.elapsed;
    let all: Vec<(usize, Vec2, bool, f32, Vec2, f32)> = q.iter().map(|(pl, tf)| (pl.i, tf.translation.truncate(), pl.out, pl.dash, pl.dash_dir, pl.lock)).collect();
    let (sc, sr) = pud.safe_zone(now);
    for &(i, p, out, _, _, _) in &all {
        if i >= roster.len() || !roster.players[i].is_bot {
            continue;
        }
        if brains.0.len() <= i {
            brains.0.resize(i + 1, Brain::default());
        }
        if out || pud.done_at.is_some() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let me_cd = q.iter().find(|(pl, _)| pl.i == i).map(|(pl, _)| (pl.cd, pl.dash, pl.lock)).unwrap_or((1.0, 0.0, 0.0));
        let b = &mut brains.0[i];
        b.offset_t -= dt;
        if b.offset_t <= 0.0 {
            b.offset_t = rng.range(1.5, 3.5);
            let a = rng.range(0.0, std::f32::consts::TAU);
            b.offset = Vec2::new(a.cos(), a.sin()) * rng.range(0.15, 0.4 + (1.0 - sk) * 0.3);
        }
        // цель: внутри безопасной зоны
        let target = sc + Vec2::new(b.offset.x * sr * ASPECT, b.offset.y * sr);
        let ratio = pud.safe_ratio(p, now);
        let mut mv = bot_steer(&mut rng, p, target, sk);
        // не жаться к соседям: в куче легко вытолкнут
        let mut away = Vec2::ZERO;
        for &(j, pj, oj, _, _, _) in &all {
            if j != i && !oj {
                let d = p - pj;
                let l = d.length();
                if l > 0.1 && l < 22.0 {
                    away += d / l * (22.0 - l) / 22.0;
                }
            }
        }
        if away != Vec2::ZERO {
            mv = (mv + away * 1.6).clamp_length_max(1.0);
        }
        if ratio > 0.7 {
            // срочно к центру
            mv = bot_steer(&mut rng, p, sc, 0.5 + sk * 0.5) * 1.0;
        } else if (p - target).length() < 10.0 {
            mv *= 0.4;
        }
        // ошибки сонных: бредут куда-то
        if b.goof > 0.0 {
            b.goof -= dt;
            mv = b.goof_dir * 0.8;
        } else if rng.chance((1.0 - sk) * 0.18 * dt) {
            b.goof = rng.range(0.3, 0.8);
            let a = rng.range(0.0, std::f32::consts::TAU);
            b.goof_dir = Vec2::new(a.cos(), a.sin());
        }
        // угроза: кто-то летит рывком в меня
        let mut threat: Option<Vec2> = None;
        for &(j, pj, oj, dj, dirj, _) in &all {
            if j == i || oj || dj <= 0.0 {
                continue;
            }
            let rel = p - pj;
            let d = rel.length();
            if d < 36.0 && d > 0.1 && dirj.dot(rel / d) > 0.7 {
                threat = Some(dirj);
            }
        }
        // ещё и предугадывают: сосед готовится (стоит близко и смотрит на меня) — злые держат дистанцию
        if let Some(dir) = threat {
            if b.react == 0.0 {
                b.react_need = (0.3 - 0.27 * sk).max(0.02) + rng.range(0.0, 0.08);
            }
            b.react += dt;
            if b.react >= b.react_need {
                let perp = Vec2::new(-dir.y, dir.x);
                let to_c = sc - p;
                let side = if perp.dot(to_c) >= 0.0 { perp } else { -perp };
                mv = (side + to_c.normalize_or(Vec2::ZERO) * 0.3).normalize_or(side);
            }
        } else {
            b.react = 0.0;
        }
        // атака: толкнуть соседа у края наружу
        let mut action = false;
        b.think -= dt;
        if me_cd.0 <= 0.0 && me_cd.1 <= 0.0 && me_cd.2 <= 0.0 && threat.is_none() && b.think <= 0.0 {
            b.think = rng.range(0.08, 0.2);
            let mut best: Option<(f32, Vec2)> = None;
            for &(j, pj, oj, _, _, _) in &all {
                if j == i || oj {
                    continue;
                }
                let d = pj - p;
                let dist = d.length();
                if !(4.0..28.0).contains(&dist) {
                    continue;
                }
                let dir = d / dist;
                let outv = {
                    let o = pj - sc;
                    Vec2::new(o.x / (ASPECT * ASPECT), o.y).normalize_or(dir)
                };
                let rj = pud.safe_ratio(pj, now);
                let score = dir.dot(outv) * (0.3 + rj);
                if score > 0.3 && rj > 0.3 && best.map(|x| score > x.0).unwrap_or(true) {
                    best = Some((score, dir));
                }
            }
            if let Some((score, dir)) = best {
                // чем злее, тем чаще и аккуратнее
                let rate = (0.5 + 1.2 * sk) * score.min(1.2);
                if rng.chance(rate * 0.15) {
                    // проверка, не улечу ли сам при промахе
                    let land = p + dir * (DASH_V * DASH_T + SLIDE / FRICTION);
                    let risky = pud.water(land) > -2.0;
                    if !risky || rng.chance((1.0 - sk) * 0.5) {
                        // неточность прицела
                        let err = (1.0 - sk) * 0.5;
                        let a = dir.y.atan2(dir.x) + rng.range(-err, err);
                        mv = Vec2::new(a.cos(), a.sin());
                        action = true;
                    }
                }
            }
        }
        // сглаживание
        if !action {
            mv = b.last_mv.lerp(mv, (dt * 10.0).min(1.0));
        }
        b.last_mv = mv;
        intents.set(i, Intent { mv, action, action_held: action, ..default() });
    }
}

/// Перерисовка воды в текстуре каждый кадр.
fn render_water(time: Res<Time>, clock: Res<RoundClock>, mut pud: ResMut<Puddle>, mut images: ResMut<Assets<Image>>, mut rng: ResMut<GameRng>) {
    let dt = time.delta_secs();
    pud.t += dt;
    let t = pud.t;
    let now = clock.elapsed;
    // новые капли-кружки
    pud.ripple_acc += dt;
    while pud.ripple_acc > 0.25 {
        pud.ripple_acc -= 0.25;
        for _ in 0..8 {
            let p = Vec2::new(rng.range(-158.0, 158.0), rng.range(-88.0, 88.0));
            if pud.water(p) > 4.0 {
                pud.ripples.push((p, 0.0));
                break;
            }
        }
    }
    for r in pud.ripples.iter_mut() {
        r.1 += dt;
    }
    pud.ripples.retain(|r| r.1 < 0.9);

    let water = px(palette::PUDDLE);
    let light = px(palette::PUDDLE_LIGHT);
    let deep = mix(px(palette::PUDDLE), px(palette::INK), 0.35);
    let wet = px(palette::ASPHALT_DARK);
    let foam = px(palette::SKY_BLUE);
    let lamp = px(palette::LAMP);
    let cream = px(palette::CREAM);
    let red = px(palette::RED);
    let sky = px(palette::NIGHT);
    let warn = pud.warning(now) && pud.done_at.is_none();
    let blink = (now * 5.0).fract() < 0.5;
    let (nc, nr) = (pud.to_c, pud.to_r);
    let (cc, cr) = (pud.center, pud.radius);
    let lut = pud.lut();
    let mut buf: Vec<u8> = Vec::with_capacity(TEX_W * TEX_H * 4);
    for y in 0..TEX_H {
        for x in 0..TEX_W {
            let p = tex_to_world(x, y);
            let i = y * TEX_W + x;
            let e = Puddle::edge_lut(p, cc, cr, &lut);
            let chk = (x + y) % 2 == 0;
            let col = if e > 0.0 {
                // вода
                let lp = p - LAMP_POS;
                let ld = (lp.x / 1.6).hypot(lp.y);
                let mut c = if e < 1.3 {
                    foam
                } else if e < 3.0 {
                    if chk { light } else { water }
                } else if e > 34.0 {
                    deep
                } else if e > 28.0 && chk {
                    deep
                } else {
                    water
                };
                if e >= 3.0 {
                    // рябь: полосы вдоль берега бегут наружу
                    let w = (e * 0.8 - t * 2.4).sin();
                    if e < 16.0 && w > 0.93 && chk && hash(x as i32, y as i32) > 0.25 {
                        c = light;
                    }
                    // отражение неба тёмными пятнами
                    let s = ((p.x * 0.05 + t * 0.3).sin() + (p.y * 0.09 - t * 0.2).sin()) * 0.5;
                    if s > 0.8 && (x + 2 * y) % 3 == 0 {
                        c = sky;
                    }
                    // отражение фонаря: дрожащий столб света
                    let shimmer = (p.y * 0.7 + t * 6.0).sin() * 1.5;
                    let col_d = (lp.x - shimmer).abs();
                    if lp.y < 6.0 && lp.y > -40.0 && col_d < 3.0 - (-lp.y) * 0.04 && (x + y) % 2 == 0 {
                        c = if col_d < 1.0 { cream } else { lamp };
                    } else if ld < 22.0 && (x + y) % 2 == 0 && hash(x as i32, y as i32 + (t * 6.0) as i32) > 0.93 {
                        c = lamp;
                    }
                }
                c
            } else if e > -2.5 {
                wet
            } else {
                let mut c = pud.base[i];
                if warn {
                    let en = Puddle::edge_lut(p, nc, nr, &lut);
                    if en > 0.0 && en < 1.3 && blink {
                        c = if (x / 2 + y / 2) % 2 == 0 { red } else { cream };
                    } else if en > 0.0 && chk {
                        c = wet;
                    }
                }
                c
            };
            buf.extend_from_slice(&col);
        }
    }
    // кружки от капель
    for &(c, age) in &pud.ripples {
        let r = 1.0 + age * 7.0;
        let steps = (r * 6.0) as i32 + 6;
        for k in 0..steps {
            let a = k as f32 / steps as f32 * std::f32::consts::TAU;
            let q = c + Vec2::new(a.cos() * r * 1.4, a.sin() * r * 0.7);
            let (tx, ty) = ((q.x + 160.0) as i32, (90.0 - q.y) as i32);
            if tx < 0 || ty < 0 || tx >= TEX_W as i32 || ty >= TEX_H as i32 {
                continue;
            }
            if pud.water(q) > 2.0 {
                let o = (ty as usize * TEX_W + tx as usize) * 4;
                buf[o..o + 4].copy_from_slice(&light);
            }
        }
    }
    if let Some(mut img) = images.get_mut(&pud.tex) {
        img.data = Some(buf);
    }
}

fn floaters(time: Res<Time>, pud: Res<Puddle>, mut q: Query<(&mut Floater, &mut Transform, &mut Visibility)>) {
    let dt = time.delta_secs();
    let t = pud.t;
    for (mut f, mut tf, mut vis) in &mut q {
        let p = tf.translation.truncate();
        let np = p + f.vel * dt;
        if pud.water(np) < 4.0 || np.x.abs() > 158.0 || np.y.abs() > 88.0 {
            // отплывает от берега
            let away = (p - pud.center).normalize_or(Vec2::X);
            f.vel = away * f.vel.length().max(2.0);
        }
        tf.translation.x += f.vel.x * dt;
        tf.translation.y += f.vel.y * dt + (t * 1.5 + f.phase).sin() * 0.02;
        tf.rotation = Quat::from_rotation_z(((t * 0.8 + f.phase).sin() * 0.25 * 4.0).round() / 4.0);
        *vis = if pud.water(tf.translation.truncate()) > 1.0 { Visibility::Inherited } else { Visibility::Hidden };
    }
}

/// Круги на воде вокруг мокрых.
fn wet_rings(time: Res<Time>, art: Res<Art>, mut q: Query<(&mut WetRing, &mut Sprite, &mut Transform)>) {
    let dt = time.delta_secs();
    for (mut r, mut s, mut tf) in &mut q {
        r.t = (r.t + dt) % 1.2;
        let k = r.t / 1.2;
        if s.image != art.ring {
            *s = Sprite { image: art.ring.clone(), ..default() };
        }
        s.color = Color::srgba(0.62, 0.83, 0.9, 0.9 * (1.0 - k));
        let sc = (1.2 + k * 1.2 * 4.0).round() / 4.0;
        tf.scale = Vec3::new(sc, sc, 1.0);
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Pl>();
    r.comp::<Floater>();
    r.comp::<WetRing>();
    r.comp::<Backdrop>();
    r.res::<Puddle>();
    r.res::<Brains>();
}
