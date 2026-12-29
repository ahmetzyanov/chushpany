//! Лампы на приборке и пособие в кармане кузова. Лампу видит и слышит только водитель, а что она значит и чем это
//! чинят, нарисовано в пособии теми же значками — читает его тот, кто сзади. Книга настоящая: лежит в лапах, страницу
//! берут кнопкой и ведут мышью, как дверь. Рисунки страниц — `tools/manual.py`.
use super::*;

/// Значки: первые семь — лампы, по порядку `Van::alarms`; последний — сама книга, для слота.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Sign {
    Tyre,
    Heat,
    Fuel,
    Battery,
    Hood,
    Door,
    Brake,
    Book,
}
pub(super) const SIGNS: [Sign; 8] = [Sign::Tyre, Sign::Heat, Sign::Fuel, Sign::Battery, Sign::Hood, Sign::Door, Sign::Brake, Sign::Book];
pub(super) const LAMPS: usize = 7;
/// Горит янтарём, а то, с чем далеко не уехать, — красным.
pub(super) const GLOW: [Vec3; LAMPS] = [AMBER, HOT, AMBER, HOT, AMBER, HOT, HOT];
const AMBER: Vec3 = Vec3::new(2.4, 0.95, 0.06);
const HOT: Vec3 = Vec3::new(2.6, 0.16, 0.05);

/// Фургон сбоку, носом вправо.
fn van(p: Vec2, c: Vec2, k: f32) -> f32 {
    let (q, v) = ((p - c) / k, Vec2::new);
    let hub = q.distance(v(-0.5, 0.44)).min(q.distance(v(0.52, 0.44)));
    let shell = block(q, v(-0.2, -0.02), v(0.72, 0.46), 0.1).max(block(q, v(0.62, 0.18), v(0.32, 0.26), 0.1));
    shell.min(-block(q, v(0.3, -0.2), v(0.14, 0.13), 0.03)).min(hub - 0.27).max(0.19 - hub) * k
}

impl Sign {
    /// Насколько точка внутри рисунка: ноль — край, `y` вниз.
    fn ink(self, p: Vec2) -> f32 {
        let v = Vec2::new;
        let dot = |c: Vec2, r: f32| r - p.distance(c);
        let ring = |c: Vec2, r: f32, w: f32| w - (p.distance(c) - r).abs();
        let line = |a: Vec2, b: Vec2, w: f32| stick(p, a, b, w);
        let any = |all: &[f32]| all.iter().copied().fold(-9f32, f32::max);
        let van = |c: Vec2, k: f32| van(p, c, k);
        match self {
            Sign::Tyre => {
                let horseshoe = if p.y < 0.4 { ring(Vec2::ZERO, 0.68, 0.1) } else { -1. };
                any(&[horseshoe, line(v(-0.56, 0.42), v(-0.72, 0.72), 0.1), line(v(0.56, 0.42), v(0.72, 0.72), 0.1), line(v(-0.72, 0.74), v(0.72, 0.74), 0.09), line(v(0., -0.36), v(0., 0.08), 0.1), dot(v(0., 0.38), 0.11)])
            }
            Sign::Heat => any(&[
                line(v(-0.05, -0.76), v(-0.05, 0.2), 0.13), dot(v(-0.05, 0.3), 0.26),
                line(v(0.24, -0.66), v(0.5, -0.66), 0.07), line(v(0.24, -0.36), v(0.5, -0.36), 0.07), line(v(0.24, -0.06), v(0.5, -0.06), 0.07),
                line(v(-0.86, 0.62), v(-0.5, 0.78), 0.07), line(v(-0.5, 0.78), v(-0.05, 0.66), 0.07), line(v(-0.05, 0.66), v(0.4, 0.78), 0.07), line(v(0.4, 0.78), v(0.84, 0.62), 0.07),
            ]),
            Sign::Fuel => any(&[
                block(p, v(-0.22, 0.), v(0.42, 0.78), 0.1).min(-block(p, v(-0.22, -0.36), v(0.26, 0.2), 0.04)),
                line(v(-0.74, 0.84), v(0.3, 0.84), 0.09), line(v(0.2, 0.05), v(0.46, 0.05), 0.07), line(v(0.46, 0.05), v(0.5, 0.5), 0.07), line(v(0.5, 0.5), v(0.76, 0.5), 0.07), line(v(0.76, 0.5), v(0.76, -0.3), 0.07), line(v(0.76, -0.3), v(0.46, -0.66), 0.07),
            ]),
            Sign::Battery => {
                let marks = any(&[line(v(-0.62, 0.12), v(-0.26, 0.12), 0.07), line(v(0.26, 0.12), v(0.62, 0.12), 0.07), line(v(0.44, -0.06), v(0.44, 0.3), 0.07)]);
                any(&[block(p, v(0., 0.14), v(0.86, 0.5), 0.1), block(p, v(-0.46, -0.44), v(0.17, 0.16), 0.03), block(p, v(0.46, -0.44), v(0.17, 0.16), 0.03)]).min(-marks)
            }
            Sign::Hood => van(v(0., 0.18), 0.86).max(line(v(0.22, 0.05), v(0.62, -0.62), 0.08)),
            Sign::Door => {
                let hole = block(p, v(0., -0.36), v(0.24, 0.12), 0.04).max(block(p, v(0., 0.52), v(0.24, 0.08), 0.04));
                any(&[block(p, Vec2::ZERO, v(0.38, 0.86), 0.18).min(-hole), line(v(-0.44, -0.2), v(-0.86, 0.22), 0.09), line(v(0.44, -0.2), v(0.86, 0.22), 0.09)])
            }
            Sign::Brake => any(&[
                0.09 - (p.length() - 0.56).abs(),
                (0.09 - (p.length() - 0.86).abs()).min(p.x.abs() - 0.52),
                line(v(-0.12, -0.3), v(-0.12, 0.32), 0.08),
                (0.075 - ((p - v(0.02, -0.12)).length() - 0.18).abs()).min(p.x + 0.12),
            ]),
            Sign::Book => any(&[
                block(p, v(-0.45, 0.02), v(0.41, 0.58), 0.08).max(block(p, v(0.45, 0.02), v(0.41, 0.58), 0.08)).min(-any(&[
                    line(v(-0.68, -0.26), v(-0.26, -0.26), 0.05), line(v(-0.68, 0.), v(-0.26, 0.), 0.05), line(v(-0.68, 0.26), v(-0.26, 0.26), 0.05), 0.2 - p.distance(v(0.46, 0.))])),
                line(v(-0.82, 0.76), v(0.82, 0.76), 0.06),
            ]),
        }
    }
    pub fn draw(images: &mut Assets<Image>) -> Vec<Handle<Image>> {
        SIGNS.iter().map(|s| stamp(images, 96, 96, 255, |p| s.ink(p * 1.04) * 34.)).collect()
    }
}

// ---------------------------------------------------------------- книга

/// Страница, метры, и лист с рисунками: пять в ряд, два ряда.
const SIZE: Vec2 = Vec2::new(0.198, 0.264);
const PIC: Vec2 = Vec2::new(576., 768.);
pub(super) const SHEET: Vec2 = Vec2::new(2880., 1536.);
/// Сколько листов переворачивается.
const LEAVES: f32 = 4.;
/// Как низко её держат, как далеко от глаза и куда опускается взгляд, когда открыл.
const LOW: f32 = -0.5;
/// Ближе соседских плеч: голова сбоку страницу не закрывает.
const FAR: f32 = 0.355;
pub(super) const NOD: f32 = -0.44;
/// Насколько взгляд уходит вбок, прежде чем книга потянется за ним.
const LOOSE: f32 = 0.34;
/// Повёл мышью дальше — страница слушается руки, а не щелчка. На сколько листа хватает поворота в один радиан.
const SLACK: f32 = 0.05;
const REACH: f32 = 1.5;

/// Где страницы у этого экрана: `at` — сколько листов уже слева, дробь — лист в воздухе.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Pages {
    at: f32,
    to: f32,
    /// Взялся за лист: какой, сколько прошла мышь и с какой скоростью идёт сейчас.
    hand: Option<(f32, f32, f32)>,
    held: bool,
    /// Куда повёрнута книга, от того же нуля, что и взгляд; `None` — закрыта.
    pub desk: Option<f32>,
    /// Край отстаёт от листа, когда тот летит, и тянет его, когда ведёт рука.
    curl: f32,
    pub flips: u8,
    t: f32,
}
impl Default for Pages {
    fn default() -> Self {
        // для снимков: `CHUSHPANY_PAGE=1.4` — второй лист почти на середине
        let at = std::env::var("CHUSHPANY_PAGE").ok().and_then(|s| s.parse().ok()).unwrap_or(0f32).clamp(0., LEAVES);
        Pages { at, to: at, hand: None, held: false, desk: None, curl: -1., flips: 0, t: 0. }
    }
}

impl Pages {
    /// Кадр: `look` — взгляд, `held` — кнопка, `turn` — ход мыши (влево — плюс). Возвращает, занята ли мышь листом.
    pub fn tick(&mut self, look: f32, held: bool, turn: f32, dt: f32) -> bool {
        let desk = self.desk.get_or_insert(look);
        let off = wrap(look - *desk);
        *desk = wrap(*desk + off - off.clamp(-LOOSE, LOOSE));
        self.t += dt;
        if held && !self.held {
            // взял лист, на который смотрит; тот, что в воздухе, — ловит
            let up = (0.06..0.94).contains(&self.at.fract());
            let n = self.at.round();
            let base = if up { self.at.floor() } else if off > 0. { n - 1. } else { n };
            if (0. ..LEAVES).contains(&base) {
                self.hand = Some((base, 0., 0.));
                self.to = if off > 0. { base } else { base + 1. };
                self.flips = self.flips.saturating_add(1);
            }
        }
        self.held = held;
        let mut led = false;
        // на отпускании мышь уже ничего не ведёт: летит, как вели
        if let Some((base, moved, speed)) = self.hand.as_mut().filter(|_| held) {
            *moved += turn.abs();
            *speed += (turn / dt.max(0.004) - *speed) * (1. - (-20. * dt).exp());
            led = *moved > SLACK;
            if led {
                self.at = (self.at + turn * REACH).clamp(*base, *base + 1.);
                // отпустит — долетит сама: куда ближе и куда вёл
                self.to = *base + (self.at - *base + *speed * 0.12 > 0.5) as u8 as f32;
            }
        }
        let busy = self.hand.is_some();
        if !held {
            self.hand = None;
        }
        self.curl += (if led && held { 1. } else { -1. } - self.curl) * (1. - (-12. * dt).exp());
        if !(led && held) {
            let left = self.to - self.at;
            let step = (left.abs() * 7.).clamp(0.9, 4.) * dt;
            self.at = if left.abs() <= step { self.to } else { self.at + step * left.signum() };
        }
        busy
    }
    /// Убрал книгу: лист ложится, разворот помнит.
    pub fn close(&mut self) {
        (self.at, self.hand, self.held, self.desk) = (self.to, None, false, None);
    }
    /// Что рисовать: пока не листал, уголок сам приподнимается — за него и берутся.
    pub fn shown(&self, look: f32) -> (f32, f32) {
        let still = self.at.fract() == 0. && self.flips < 3;
        let side = if self.desk.is_some_and(|d| wrap(look - d) > 0.) { -1. } else { 1. };
        let lift = if still && self.desk.is_some() { 0.07 * (0.5 - 0.5 * (self.t * 2.6).cos()) * side } else { 0. };
        ((self.at + lift).clamp(0., LEAVES), self.curl)
    }
    pub fn spread(&self) -> i32 {
        self.at.round() as i32
    }
}

/// Раскрытая книга перед глазом `eye`, повёрнутая к `yaw`: x — вправо, y — к верху страницы, z — к глазу.
pub(super) fn desk(eye: Vec3, yaw: f32) -> Transform {
    let way = crate::minigames::paintball::look_dir(Vec2::new(yaw, LOW));
    let right = way.cross(Vec3::Z).normalize();
    Transform::from_translation(eye + way * FAR * METRE).with_rotation(Quat::from_mat3(&Mat3::from_cols(right, right.cross(way), -way)))
}

/// Изгиб листа: точки от корешка к краю. `t` — 0 лежит справа, 1 — слева; `curl` — тянет край (1) или отстаёт (−1).
const BENDS: usize = 12;
fn sheet_of(t: f32, curl: f32) -> [Vec2; BENDS + 1] {
    let mut p = [Vec2::ZERO; BENDS + 1];
    let air = 4. * t * (1. - t);
    for i in 0..BENDS {
        let u = (i as f32 + 0.5) / BENDS as f32;
        // у корешка страницы горбятся
        let rest = 0.75 * (1. - u).powi(4) - 0.05;
        let t = (t + curl * 0.2 * air * (u - 0.5)).clamp(0., 1.);
        p[i + 1] = p[i] + Vec2::from_angle(rest + (PI - 2. * rest) * t) * SIZE.x / BENDS as f32;
    }
    p
}

/// Где край листа, за который держат, в осях книги.
pub(super) fn edge(at: f32, curl: f32) -> Option<(f32, Vec3)> {
    let t = at.fract();
    (t > 0.).then(|| { let p = sheet_of(t, curl)[BENDS]; (t, Vec3::new(p.x, -SIZE.y * 0.28, p.y)) })
}
/// Где её держат лапы: правая и левая.
pub(super) const GRIPS: [Vec3; 2] = [Vec3::new(SIZE.x * 1.08, -SIZE.y * 0.52, 0.), Vec3::new(-SIZE.x * 1.08, -SIZE.y * 0.52, 0.)];

/// Вся книга, в метрах: корки, две лежащие страницы и лист в воздухе.
pub(super) fn book(at: f32, curl: f32) -> Shape {
    let mut s = Shape::new(SHEET);
    let (n, t) = (at.floor(), at.fract());
    let blank = [Vec2::splat(12.); 4];
    // корки — той же бумагой, но крашеной: светятся в лапах так же, как страницы
    let box_ = |s: &mut Shape, x: [f32; 2], y: f32, z: [f32; 2], c: Vec3| {
        let v = |i: usize, j: f32, k: usize| Vec3::new(x[i], y * j, z[k]);
        for (q, out) in [([v(0, 1., 0), v(1, 1., 0), v(1, -1., 0), v(0, -1., 0)], Vec3::NEG_Z), ([v(0, 1., 1), v(1, 1., 1), v(1, -1., 1), v(0, -1., 1)], Vec3::Z),
            ([v(0, 1., 0), v(1, 1., 0), v(1, 1., 1), v(0, 1., 1)], Vec3::Y), ([v(0, -1., 0), v(1, -1., 0), v(1, -1., 1), v(0, -1., 1)], Vec3::NEG_Y),
            ([v(0, 1., 0), v(0, -1., 0), v(0, -1., 1), v(0, 1., 1)], Vec3::NEG_X), ([v(1, 1., 0), v(1, -1., 0), v(1, -1., 1), v(1, 1., 1)], Vec3::X)] {
            s.skin(q, blank, out, c, mark::HELD);
        }
    };
    let (yellow, wide) = (Vec3::new(0.62, 0.36, 0.03), SIZE.x + 0.008);
    box_(&mut s, [-wide, wide], SIZE.y * 0.5 + 0.007, [-0.016, -0.011], yellow);
    for k in [-1., 1.] {
        // пачка страниц под верхней
        box_(&mut s, if k > 0. { [0.012, SIZE.x - 0.002] } else { [-SIZE.x + 0.002, -0.012] }, SIZE.y * 0.5 - 0.001, [-0.011, -0.0035], Vec3::new(0.62, 0.55, 0.42));
        // красный ромб на обложке: видно тем, кто напротив
        let c = Vec2::new(k * SIZE.x * 0.5, 0.03);
        let d = [Vec2::Y * 0.06, Vec2::X * 0.06, Vec2::NEG_Y * 0.06, Vec2::NEG_X * 0.06].map(|p| (c + p).extend(-0.0165));
        s.skin(d, blank, Vec3::NEG_Z, Vec3::new(0.5, 0.03, 0.02), mark::HELD);
    }
    // страница `page` на изгибе `line`; `face` — с какой стороны листа она напечатана: 1 — справа от корешка
    let mut paper = |line: &[Vec2; BENDS + 1], page: usize, face: f32, off: f32| {
        let corner = Vec2::new((page % 5) as f32, (page / 5) as f32) * PIC;
        for i in 0..BENDS {
            let (a, b) = (line[i], line[i + 1]);
            let n = (b - a).perp().normalize() * face;
            let (a, b) = (a + n * off, b + n * off);
            let (u, w) = (i as f32 / BENDS as f32, (i + 1) as f32 / BENDS as f32);
            let x = |u: f32| corner.x + 1. + (PIC.x - 2.) * if face > 0. { u } else { 1. - u };
            let (top, low, h) = (corner.y + 1., corner.y + PIC.y - 1., SIZE.y * 0.5);
            // в ложбине у корешка темнее, лист в воздухе чуть темнее лежащего
            let tone = |u: f32, n: Vec2| Vec3::splat((0.58 + 0.42 * smooth(u * 5.)) * (0.8 + 0.2 * n.y.abs()));
            let (ca, cb) = (tone(u, n), tone(w, n));
            s.lit([Vec3::new(a.x, h, a.y), Vec3::new(b.x, h, b.y), Vec3::new(b.x, -h, b.y), Vec3::new(a.x, -h, a.y)],
                [Vec2::new(x(u), top), Vec2::new(x(w), top), Vec2::new(x(w), low), Vec2::new(x(u), low)], Vec3::new(n.x, 0., n.y), [ca, cb, cb, ca], mark::HELD);
        }
    };
    let n = n as usize;
    paper(&sheet_of(1., 0.), 2 * n, -1., 0.);
    if t > 0. {
        paper(&sheet_of(0., 0.), 2 * n + 3, 1., 0.);
        let line = sheet_of(t, curl);
        paper(&line, 2 * n + 1, 1., 0.0012);
        paper(&line, 2 * n + 2, -1., 0.0012);
    } else {
        paper(&sheet_of(0., 0.), 2 * n + 1, 1., 0.);
    }
    s
}

// ---------------------------------------------------------------- приборка

/// Насколько горит лампа, зажжённая `age` секунд назад: сперва часто моргает, потом спокойнее.
pub(super) fn blink(age: f32) -> f32 {
    let beat = if age < 3. { (age * 4.).fract() < 0.5 } else { (age * 0.9).fract() < 0.65 };
    if age > 0. && beat { 1. } else { 0. }
}

/// Лампы зажигаются, приборка пищит: новая беда — часто, старая — напоминает. И шелестит пособие.
pub(super) fn dash(time: Res<Time>, state: Res<State<AppState>>, run: Res<Run>, mut sight: ResMut<Sight>, mut out: MessageWriter<SfxAt>, mut reading: Local<(bool, i32)>) {
    let (dt, me) = (time.delta_secs(), sight.who);
    let live = *state.get() == AppState::MiniGame && !run.end.over() && sight.eyes;
    let mut say = |s: VanSfx, gain: f32| { out.write(SfxAt { s: Sfx::Van(s), gain, pan: 0. }); };
    let reads = live && run.reads(me);
    let now = (reads, sight.pages.spread());
    if now != std::mem::replace(&mut *reading, now) {
        say(VanSfx::Page, 1.);
    }
    // пищит от бед, а ручник только горит
    const WOES: usize = Sign::Brake as usize;
    let was = sight.lamps[..WOES].iter().filter(|t| **t > 0.).count();
    for (t, on) in sight.lamps.iter_mut().zip(run.van.alarms()) {
        *t = if on { *t + dt } else { 0. };
    }
    let now = sight.lamps[..WOES].iter().filter(|t| **t > 0.).count();
    sight.beep = if now == 0 || now > was { 0. } else { sight.beep - dt };
    if now > 0 && sight.beep <= 0. {
        let fresh = sight.lamps[..WOES].iter().any(|t| (1e-6..2.5).contains(t));
        sight.beep = if fresh { 0.36 } else { 5. };
        // На мгновение уступить сухому щелчку ключа.
        if live && run.van.flash <= 0. && run.crew[me].stand == Stand::Seat(0) {
            say(VanSfx::Beep, if fresh { 1. } else { 0.7 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Каждый значок виден, не сплошной и не похож на соседний.
    #[test]
    fn signs_are_drawn() {
        let grid = |s: Sign| -> Vec<bool> { (0..1600).map(|i| s.ink(Vec2::new((i % 40) as f32, (i / 40) as f32) / 19.5 - 1.) > 0.).collect() };
        let all: Vec<Vec<bool>> = SIGNS.iter().map(|&s| grid(s)).collect();
        for (i, a) in all.iter().enumerate() {
            assert_eq!(SIGNS[i] as usize, i);
            let share = a.iter().filter(|x| **x).count() as f32 / 1600.;
            assert!((0.08..0.75).contains(&share), "{:?}: {share}", SIGNS[i]);
            for (j, b) in all[..i].iter().enumerate() {
                let differ = a.iter().zip(b).filter(|(a, b)| a != b).count();
                assert!(differ > 120, "{:?} и {:?}", SIGNS[i], SIGNS[j]);
            }
        }
    }

    const DT: f32 = 1. / 60.;
    fn open() -> Pages {
        Pages { at: 0., to: 0., ..default() }
    }
    fn run(p: &mut Pages, look: f32, held: bool, turn: f32, n: usize) {
        (0..n).for_each(|_| { p.tick(look, held, turn, DT); });
    }

    /// Щелчок по правой странице листает вперёд, по левой — назад; за корку не уходит.
    #[test]
    fn manual_click_flips_the_page_under_the_dot() {
        let mut p = open();
        run(&mut p, 0., false, 0., 1);
        let click = |p: &mut Pages, look: f32| { run(p, look, true, 0., 3); run(p, look, false, 0., 90); };
        click(&mut p, 0.2);
        assert_eq!(p.at, 0., "слева от первого разворота листать нечего");
        for n in 1..=4 {
            click(&mut p, -0.2);
            assert_eq!(p.at, n as f32);
        }
        click(&mut p, -0.2);
        assert_eq!(p.at, LEAVES);
        click(&mut p, 0.2);
        assert_eq!(p.at, LEAVES - 1.);
        // убрал и достал — открыта там же
        p.close();
        assert_eq!((p.at, p.desk), (LEAVES - 1., None));
    }

    /// Лист идёт за мышью, отпущенный за серединой — дальше, не доведённый — обратно, брошенный с размаху — летит.
    #[test]
    fn manual_page_follows_the_hand() {
        let mut p = open();
        run(&mut p, 0., false, 0., 1);
        run(&mut p, -0.2, true, 0.01, 10);
        let half = p.at;
        assert!((0.3..0.49).contains(&half), "{half}");
        // рука встала — и лист встал
        run(&mut p, -0.2, true, 0., 60);
        assert!((p.at - half).abs() < 1e-4);
        run(&mut p, -0.2, false, 0., 90);
        assert_eq!(p.at, 0.);
        run(&mut p, -0.2, true, 0.01, 60);
        run(&mut p, -0.2, true, 0., 30);
        run(&mut p, -0.2, false, 0., 90);
        assert_eq!(p.at, 1.);
        run(&mut p, -0.2, true, 0.05, 4);
        assert!(p.at < 1.5);
        run(&mut p, -0.2, false, 0., 90);
        assert_eq!(p.at, 2.);
        // взгляд ушёл — книга потянулась за ним
        run(&mut p, 1., false, 0., 1);
        assert!((p.desk.unwrap() - (1. - LOOSE)).abs() < 1e-4);
    }

    /// Лист не рвётся и не уходит под книгу, а рисунки хватает на каждую страницу.
    #[test]
    fn manual_book_is_whole() {
        for k in 0..=80 {
            let at = k as f32 * 0.05;
            for curl in [-1., 1.] {
                let s = book(at, curl);
                assert!(s.faces().flatten().all(|p| p.is_finite() && p.z > -0.02 && p.x.abs() < SIZE.x + 0.02), "{at}");
                let line = sheet_of(at.fract(), curl);
                assert!(line.windows(2).all(|w| (w[0].distance(w[1]) - SIZE.x / BENDS as f32).abs() < 1e-4) && line.iter().all(|p| p.y > -0.006), "{at}: {line:?}");
            }
        }
        assert_eq!(SHEET, PIC * Vec2::new(5., 2.));
        assert_eq!(2. * LEAVES + 2., 10.);
    }
}
