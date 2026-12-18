//! «Мусоровоз»: вид сверху на двор. Мусоровоз сдаёт задом по полосам, перед проездом
//! полоса мигает. Кто в полосе и не спрятался в тени укрытия — уезжает в кузове.
//! Укрытия (бачки, лавки, блоки, кусок гаража) трескаются и ломаются от ударов.
use bevy::prelude::*;

use super::{playing, Game};
use crate::art::{rgba_image, Art, K};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

// ---------------------------------------------------------------- константы

/// Границы двора (ноги зверьков).
const YX0: f32 = -150.0;
const YX1: f32 = 150.0;
const YY0: f32 = -82.0;
const YY1: f32 = 62.0;
/// Полуширина полосы мусоровоза.
const LANE_HALF: f32 = 22.0;
/// Длина и ширина грузовика.
const TRUCK_LEN: f32 = 72.0;
/// Длина тени укрытия (за ним безопасно).
const SHADOW_LEN: f32 = 26.0;
/// Скорость зверька.
const SPEED: f32 = 52.0;
/// Радиус зверька для толкотни.
const R: f32 = 4.5;
/// Сколько секунд пойманный «барахтается» у кузова, прежде чем скрыться.
const CAUGHT_SHOW: f32 = 0.4;
/// Пауза после решающего события.
const END_PAUSE: f32 = 1.3;

// ---------------------------------------------------------------- данные

/// Полоса проезда: горизонтальная (едет по x) или вертикальная (по y).
#[derive(Clone, Copy, Debug)]
struct Lane {
    horiz: bool,
    /// Поперечная координата центра полосы.
    c: f32,
    /// Направление движения вдоль оси: +1 или -1.
    dir: f32,
}

impl Lane {
    fn d(&self) -> Vec2 {
        if self.horiz {
            Vec2::new(self.dir, 0.0)
        } else {
            Vec2::new(0.0, self.dir)
        }
    }
    /// Координата вдоль движения (растёт по ходу машины).
    fn s(&self, p: Vec2) -> f32 {
        p.dot(self.d())
    }
    /// Поперечная координата.
    fn lat(&self, p: Vec2) -> f32 {
        if self.horiz {
            p.y
        } else {
            p.x
        }
    }
    fn half_along(&self, half: Vec2) -> f32 {
        if self.horiz {
            half.x
        } else {
            half.y
        }
    }
    fn half_lat(&self, half: Vec2) -> f32 {
        if self.horiz {
            half.y
        } else {
            half.x
        }
    }
    /// Точка по (s, lat).
    fn point(&self, s: f32, lat: f32) -> Vec2 {
        if self.horiz {
            Vec2::new(s * self.dir, lat)
        } else {
            Vec2::new(lat, s * self.dir)
        }
    }
    fn contains(&self, p: Vec2, margin: f32) -> bool {
        (self.lat(p) - self.c).abs() < LANE_HALF + margin
    }
    /// Откуда въезжает (s входа) — за краем экрана.
    fn s_start(&self) -> f32 {
        let edge = if self.horiz { HALF_W } else { HALF_H };
        -edge - 6.0
    }
    fn s_end(&self) -> f32 {
        let edge = if self.horiz { HALF_W } else { HALF_H };
        edge + TRUCK_LEN + 10.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CoverKind {
    Bin,
    Bench,
    Block,
    Garage,
}

impl CoverKind {
    fn idx(self) -> usize {
        match self {
            CoverKind::Bin => 0,
            CoverKind::Bench => 1,
            CoverKind::Block => 2,
            CoverKind::Garage => 3,
        }
    }
    fn hp(self) -> i32 {
        match self {
            CoverKind::Bin => 2,
            CoverKind::Bench | CoverKind::Block | CoverKind::Garage => 3,
        }
    }
    /// Половины размеров тела (без контура).
    fn half(self) -> Vec2 {
        match self {
            CoverKind::Bin => Vec2::new(6.0, 6.0),
            CoverKind::Bench => Vec2::new(12.0, 4.0),
            CoverKind::Block => Vec2::new(7.0, 6.0),
            CoverKind::Garage => Vec2::new(14.0, 7.0),
        }
    }
}

#[derive(Component, Clone)]
struct Cover {
    kind: CoverKind,
    pos: Vec2,
    hp: i32,
    /// Номер машины, которая ударила последней (укрытие защищает в этот проезд, даже если сломалось).
    hit_by: u32,
    shake: f32,
}

impl Cover {
    fn half(&self) -> Vec2 {
        self.kind.half()
    }
}

#[derive(Component, Clone)]
struct MPlayer {
    i: usize,
    alive: bool,
    /// Сколько секунд назад поймали (None — свободен).
    caught_t: Option<f32>,
    truck: Option<Entity>,
}

#[derive(Component, Clone)]
struct Truck {
    id: u32,
    lane: Lane,
    /// Положение заднего (ведущего) края вдоль полосы.
    lead: f32,
    speed: f32,
    /// Игроки, которых эта машина уже «проехала».
    passed: Vec<usize>,
    passengers: usize,
    /// Сколько поймано (ещё барахтаются у кузова или уже внутри).
    caught: usize,
    bump: f32,
}

/// Предупреждение о проезде.
#[derive(Component, Clone)]
struct Warn {
    lane: Lane,
    t: f32,
    dur: f32,
    wave: u32,
}

#[derive(Component, Clone)]
struct WarnBand;
#[derive(Component, Clone)]
struct WarnArrow(f32);
#[derive(Component, Clone)]
struct Passenger;
#[derive(Component, Clone)]
struct PawSprite {
    t: f32,
}

#[derive(Resource, Default, Clone)]
struct MState {
    sent: bool,
    end_at: Option<f32>,
    next_wave_at: f32,
    idle: bool,
    wave: u32,
    truck_id: u32,
    beep_t: f32,
    /// Номер волны, в которой игрок выбыл.
    out_wave: Vec<Option<u32>>,
    places: Vec<u32>,
}

#[derive(Clone, Default)]
struct BotMind {
    seen_wave: u32,
    react_at: f32,
    plan: Option<Vec2>,
    replan_t: f32,
    wander: Option<Vec2>,
    wander_t: f32,
    /// Ошибся с выбором в этой волне.
    sloppy: bool,
}

#[derive(Resource, Default, Clone)]
struct Bots(Vec<BotMind>);

#[derive(Resource, Clone)]
struct MArt {
    truck: Handle<Image>,
    /// [вид][урон]
    covers: Vec<Vec<Handle<Image>>>,
    rubble: Vec<Handle<Image>>,
    arrow: Handle<Image>,
    paw: Handle<Image>,
    bang: Handle<Image>,
}

// ---------------------------------------------------------------- рисовалка

/// Простой холст для пиксель-арта.
struct Cv {
    w: i32,
    h: i32,
    d: Vec<[u8; 4]>,
}

impl Cv {
    fn new(w: i32, h: i32) -> Self {
        Cv { w, h, d: vec![[0, 0, 0, 0]; (w * h) as usize] }
    }
    fn px(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.d[(y * self.w + x) as usize] = [c[0], c[1], c[2], 255];
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.px(xx, yy, c);
            }
        }
    }
    fn solid(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h && self.d[(y * self.w + x) as usize][3] > 0
    }
    /// Добавляет тёмный контур в 1 пиксель вокруг (холст растёт на 2).
    fn outlined(&self) -> Cv {
        let mut o = Cv::new(self.w + 2, self.h + 2);
        for y in 0..self.h {
            for x in 0..self.w {
                if self.solid(x, y) {
                    o.d[((y + 1) * o.w + x + 1) as usize] = self.d[(y * self.w + x) as usize];
                }
            }
        }
        for y in 0..o.h {
            for x in 0..o.w {
                if o.solid(x, y) {
                    continue;
                }
                let near = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| self.solid(x - 1 + dx, y - 1 + dy));
                if near {
                    o.d[(y * o.w + x) as usize] = [K[0], K[1], K[2], 255];
                }
            }
        }
        o
    }
    fn image(&self) -> Image {
        rgba_image(self.w as u32, self.h as u32, self.d.iter().flatten().copied().collect())
    }
}

fn rgb(c: Color) -> [u8; 3] {
    let s = c.to_srgba();
    [(s.red * 255.0) as u8, (s.green * 255.0) as u8, (s.blue * 255.0) as u8]
}

/// Рисует укрытие (без контура) нужного вида.
fn draw_cover(kind: CoverKind) -> Cv {
    let h = kind.half();
    let (w, hh) = ((h.x * 2.0) as i32, (h.y * 2.0) as i32);
    let mut c = Cv::new(w, hh);
    match kind {
        CoverKind::Bin => {
            let g = rgb(palette::BIN_GREEN);
            let gd = [47, 96, 70];
            let gl = [95, 160, 120];
            c.rect(0, 0, w, hh, g);
            c.rect(0, hh - 3, w, 3, gd);
            c.rect(1, 1, w - 2, 1, gl);
            for x in (1..w).step_by(3) {
                c.rect(x, 3, 1, hh - 6, gd);
            }
            c.rect(w / 2 - 2, 0, 4, 1, [30, 60, 44]);
        }
        CoverKind::Bench => {
            let wood = [168, 120, 72];
            let dark = [110, 74, 46];
            c.rect(0, 0, w, hh, dark);
            for y in [0, 3, 6] {
                c.rect(0, y, w, 2, wood);
                c.rect(1, y, w - 2, 1, [196, 150, 96]);
            }
            c.rect(2, 0, 2, hh, [70, 62, 72]);
            c.rect(w - 4, 0, 2, hh, [70, 62, 72]);
        }
        CoverKind::Block => {
            let top = [150, 146, 156];
            let side = [110, 106, 118];
            c.rect(0, 0, w, hh, top);
            c.rect(0, hh - 4, w, 4, side);
            for y in hh - 4..hh {
                for x in 0..w {
                    if (x + y) % 2 == 0 {
                        c.px(x, y, [96, 92, 104]);
                    }
                }
            }
            c.px(3, 3, side);
            c.px(9, 5, side);
            c.px(5, 6, side);
        }
        CoverKind::Garage => {
            let rust = rgb(palette::RUST);
            let dark = [122, 64, 54];
            c.rect(0, 0, w, hh, rust);
            for x in (1..w).step_by(2) {
                c.rect(x, 2, 1, hh - 4, dark);
            }
            c.rect(0, 0, w, 2, [196, 120, 96]);
            c.rect(0, hh - 2, w, 2, [90, 50, 44]);
            c.rect(w - 6, 3, 3, 4, rgb(palette::STEEL_BLUE));
        }
    }
    c
}

/// Трещины: ломаная линия через укрытие.
fn crack(c: &mut Cv, seed: i32) {
    let col = [40, 34, 44];
    let mut x = (c.w / 3 + seed * 3) % c.w.max(1);
    let mut y = 0;
    let mut k = seed;
    while y < c.h {
        c.px(x, y, col);
        k = (k * 7 + 3) % 5;
        x += [-1, 0, 1, 1, -1][k as usize];
        x = x.clamp(0, c.w - 1);
        y += 1;
    }
    let y2 = c.h / 2 + seed % 2;
    for dx in 0..(c.w / 3) {
        c.px(x - dx, y2 + dx % 2, col);
    }
}

fn build_art(images: &mut Assets<Image>) -> MArt {
    // грузовик: зад (кузов с бункером) справа, кабина слева
    let (tw, th) = (70, 42);
    let mut t = Cv::new(tw, th);
    let cab = [232, 226, 214];
    let dark = [60, 56, 66];
    t.rect(0, 4, 18, th - 8, cab);
    t.rect(1, 7, 4, th - 14, [58, 63, 85]);
    t.rect(2, 8, 1, 5, [120, 140, 170]);
    t.rect(8, 5, 9, 1, [250, 246, 236]);
    t.rect(8, th - 6, 9, 1, [200, 194, 184]);
    t.rect(7, 0, 3, 4, dark);
    t.rect(7, th - 4, 3, 4, dark);
    t.rect(18, 6, 2, th - 12, dark);
    let g = rgb(palette::BIN_GREEN);
    t.rect(20, 0, tw - 20, th, g);
    t.rect(20, 0, tw - 20, 2, [95, 160, 120]);
    t.rect(20, th - 2, tw - 20, 2, [47, 96, 70]);
    for x in (23..56).step_by(5) {
        t.rect(x, 2, 1, th - 4, [47, 96, 70]);
    }
    // бункер
    t.rect(56, 2, 13, th - 4, [58, 52, 64]);
    t.rect(57, 4, 11, th - 8, [40, 34, 44]);
    for y in 0..th {
        t.px(tw - 1, y, if (y / 2) % 2 == 0 { rgb(palette::LAMP) } else { [30, 26, 34] });
    }
    t.rect(tw - 3, 0, 2, 2, rgb(palette::AMBER));
    t.rect(tw - 3, th - 2, 2, 2, rgb(palette::AMBER));
    let truck = images.add(t.outlined().image());

    let kinds = [CoverKind::Bin, CoverKind::Bench, CoverKind::Block, CoverKind::Garage];
    let mut covers = Vec::new();
    let mut rubble = Vec::new();
    for kind in kinds {
        let mut v = Vec::new();
        let mut c = draw_cover(kind);
        v.push(images.add(c.outlined().image()));
        for dmg in 1..kind.hp() {
            crack(&mut c, dmg * 2 + kind.idx() as i32);
            v.push(images.add(c.outlined().image()));
        }
        covers.push(v);
        // обломки: несколько кусочков того же цвета
        let base = draw_cover(kind);
        let mut r = Cv::new(base.w + 4, base.h + 2);
        let pieces = [(0, 2, 4, 3), (5, 0, 3, 3), (9, 3, 4, 2), (3, 5, 3, 2), (12, 1, 3, 3)];
        for (i, (x, y, w, h)) in pieces.iter().enumerate() {
            let col = base.d[((i as i32 * 5) % (base.w * base.h).max(1)) as usize];
            let col = [col[0], col[1], col[2]];
            let x = x * r.w / 16;
            r.rect(x, *y, *w, *h, col);
        }
        rubble.push(images.add(r.outlined().image()));
    }
    let arrow = images.add(crate::art::grid_image(
        &["w....", "ww...", ".ww..", "..ww.", "..ww.", ".ww..", "ww...", "w...."],
        &[('w', rgb(palette::LAMP))],
    ));
    let paw = images.add(crate::art::grid_image(&[".kkk.", "kwkwk", "kwwwk", ".kwk.", ".kwk."], &[('k', K), ('w', [240, 232, 220])]));
    let bang = images.add(crate::art::grid_image(
        &[".kkkkk.", "kyyyyyk", "kyykyyk", "kyykyyk", "kyykyyk", "kyyyyyk", "kyykyyk", "kyyyyyk", ".kkkkk."],
        &[('k', K), ('y', rgb(palette::LAMP))],
    ));
    MArt { truck, covers, rubble, arrow, paw, bang }
}

// ---------------------------------------------------------------- плагин

pub fn plugin(app: &mut App) {
    let g = Game::Musorovoz;
    app.add_systems(OnEnter(g), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(g)))
        .add_systems(
            Update,
            (move_players, waves, trucks, caught_follow, covers_fx, warn_fx, end_check).chain().in_set(GameSet::Logic).run_if(playing(g)),
        );
}

fn setup(
    mut commands: Commands,
    art: Res<Art>,
    roster: Res<Roster>,
    existing: Option<Res<MArt>>,
    mut images: ResMut<Assets<Image>>,
    mut rng: ResMut<GameRng>,
) {
    let g = Game::Musorovoz;
    let scope = DespawnOnExit(g);
    let ma = match existing {
        Some(a) => a.clone(),
        None => {
            let a = build_art(&mut images);
            commands.insert_resource(a.clone());
            a
        }
    };
    let n = roster.len();
    commands.insert_resource(MState { next_wave_at: 1.6, out_wave: vec![None; n], ..default() });
    commands.insert_resource(Bots(vec![BotMind::default(); n]));
    draw_yard(&mut commands, scope.clone());

    // укрытия: не всем хватит
    let count = 3 + n / 2 + usize::from(n >= 7);
    let mut spots: Vec<Vec2> = Vec::new();
    let mut tries = 0;
    while spots.len() < count && tries < 400 {
        tries += 1;
        let p = Vec2::new(rng.range(YX0 + 22.0, YX1 - 22.0), rng.range(YY0 + 16.0, YY1 - 14.0)).round();
        if spots.iter().all(|s| s.distance(p) > 46.0) && p.length() > 20.0 {
            spots.push(p);
        }
    }
    for (k, p) in spots.iter().enumerate() {
        let kind = match (k + rng.int(0, 4) as usize) % 4 {
            0 => CoverKind::Bin,
            1 => CoverKind::Bench,
            2 => CoverKind::Block,
            _ => CoverKind::Garage,
        };
        // центр спрайта: тело симметрично, контур +1 со всех сторон
        commands.spawn((
            Cover { kind, pos: *p, hp: kind.hp(), hit_by: u32::MAX, shake: 0.0 },
            Sprite { image: ma.covers[kind.idx()][0].clone(), ..default() },
            Transform::from_xyz(p.x, p.y, 10.0),
            YSort { base: 10.0 - kind.half().y * 0.01 },
            scope.clone(),
        ));
    }

    // зверьки по кругу в центре
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU + 0.3;
        let mut p = Vec2::new(a.cos() * 60.0, a.sin() * 34.0 - 8.0);
        // не внутри укрытия
        for s in &spots {
            if (p - *s).abs().cmplt(Vec2::new(18.0, 12.0)).all() {
                p.y += 16.0;
            }
        }
        let e = spawn_critter(&mut commands, &art, &roster, i, p.round());
        commands.entity(e).insert((MPlayer { i, alive: true, caught_t: None, truck: None }, scope.clone()));
    }
}

/// Двор сверху: асфальт с крапинками, бордюры, газон по углам, люк, разметка.
fn draw_yard(commands: &mut Commands, s: DespawnOnExit<Game>) {
    use palette::*;
    scenery::rect(commands, s.clone(), 0.0, 0.0, 320.0, 180.0, ASPHALT, 0.0);
    // сверху край панельки и козырьки подъездов
    scenery::rect(commands, s.clone(), 0.0, 0.0, 320.0, 16.0, PANEL_DARK, 0.1);
    scenery::rect(commands, s.clone(), 0.0, 14.0, 320.0, 2.0, Color::srgb(0.29, 0.27, 0.36), 0.11);
    for x in [40.0, 150.0, 260.0] {
        scenery::rect(commands, s.clone(), x, 10.0, 22.0, 8.0, Color::srgb(0.36, 0.32, 0.38), 0.12);
        scenery::rect(commands, s.clone(), x + 2.0, 11.0, 18.0, 2.0, Color::srgb(0.46, 0.42, 0.48), 0.13);
    }
    scenery::rect(commands, s.clone(), 0.0, 18.0, 320.0, 2.0, CURB, 0.1);
    // газон по углам
    for (x, y, w, h) in [(0.0, 20.0, 18.0, 22.0), (302.0, 20.0, 18.0, 22.0), (0.0, 156.0, 26.0, 24.0), (294.0, 156.0, 26.0, 24.0)] {
        scenery::rect(commands, s.clone(), x, y, w, h, GRASS, 0.2);
        let mut yy = y;
        while yy < y + h {
            let mut xx = x + (yy as i32 % 2) as f32;
            while xx < x + w {
                if ((xx as i32) * 7 + (yy as i32) * 3) % 5 == 0 {
                    scenery::rect(commands, s.clone(), xx, yy, 1.0, 1.0, Color::srgb(0.38, 0.5, 0.25), 0.21);
                }
                xx += 2.0;
            }
            yy += 1.0;
        }
    }
    // крапинки асфальта
    let mut r = scenery::Lcg(23);
    for _ in 0..140 {
        let x = (r.next() * 320.0).floor();
        let y = 20.0 + (r.next() * 160.0).floor();
        scenery::rect(commands, s.clone(), x, y, 2.0, 1.0, ASPHALT_DARK, 0.3);
    }
    // трещины
    for (x, y) in [(60.0, 70.0), (230.0, 120.0), (120.0, 150.0)] {
        for k in 0..8 {
            scenery::rect(commands, s.clone(), x + k as f32 * 2.0, y + ((k * 3) % 4) as f32, 2.0, 1.0, INK, 0.31);
        }
    }
    // выцветшая парковочная разметка снизу
    let mut x = 60.0;
    while x < 270.0 {
        scenery::rect(commands, s.clone(), x, 166.0, 1.0, 12.0, Color::srgba(0.95, 0.94, 0.88, 0.35), 0.32);
        x += 24.0;
    }
    // люк
    scenery::rect(commands, s.clone(), 196.0, 58.0, 10.0, 8.0, Color::srgb(0.24, 0.22, 0.27), 0.33);
    scenery::rect(commands, s.clone(), 197.0, 57.0, 8.0, 10.0, Color::srgb(0.24, 0.22, 0.27), 0.33);
    scenery::rect(commands, s.clone(), 198.0, 60.0, 6.0, 1.0, ASPHALT_DARK, 0.34);
    scenery::rect(commands, s.clone(), 198.0, 63.0, 6.0, 1.0, ASPHALT_DARK, 0.34);
}

// ---------------------------------------------------------------- общая геометрия

/// Укрытия как (позиция, половины, годно ли для защиты).
fn cover_list(covers: &Query<&Cover>, truck_id: Option<u32>) -> Vec<(Vec2, Vec2, bool)> {
    covers.iter().map(|c| (c.pos, c.half(), c.hp > 0 || Some(c.hit_by) == truck_id)).collect()
}

/// Прикрыта ли точка от машины на этой полосе тенью какого-нибудь укрытия.
fn shielded(p: Vec2, lane: &Lane, covers: &[(Vec2, Vec2, bool)]) -> bool {
    let sp = lane.s(p);
    let lp = lane.lat(p);
    covers.iter().any(|(pos, half, ok)| {
        if !*ok {
            return false;
        }
        let lc = lane.lat(*pos);
        let hl = lane.half_lat(*half);
        if lp < lc - hl - 2.0 || lp > lc + hl + 2.0 {
            return false;
        }
        let down = lane.s(*pos) + lane.half_along(*half);
        sp > down - 3.0 && sp < down + SHADOW_LEN
    })
}

/// Выталкивает круг из прямоугольников целых укрытий.
fn push_out(mut p: Vec2, covers: &[(Vec2, Vec2, i32)]) -> Vec2 {
    for (pos, half, hp) in covers {
        if *hp <= 0 {
            continue;
        }
        let d = p - *pos;
        let ext = *half + Vec2::splat(R - 1.0);
        if d.x.abs() < ext.x && d.y.abs() < ext.y {
            let ox = ext.x - d.x.abs();
            let oy = ext.y - d.y.abs();
            if ox < oy {
                p.x += ox * if d.x >= 0.0 { 1.0 } else { -1.0 };
            } else {
                p.y += oy * if d.y >= 0.0 { 1.0 } else { -1.0 };
            }
        }
    }
    p
}

fn clamp_yard(p: Vec2) -> Vec2 {
    Vec2::new(p.x.clamp(YX0, YX1), p.y.clamp(YY0, YY1))
}

// ---------------------------------------------------------------- движение игроков

fn move_players(
    time: Res<Time>,
    intents: Res<Intents>,
    covers: Query<&Cover>,
    mut q: Query<(&mut MPlayer, &mut Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    let cl: Vec<(Vec2, Vec2, i32)> = covers.iter().map(|c| (c.pos, c.half(), c.hp)).collect();
    let mut pts: Vec<Vec2> = Vec::new();
    for (mp, mut tf, mut c) in &mut q {
        if !mp.alive {
            continue;
        }
        let it = intents.get(mp.i);
        let mv = it.mv.clamp_length_max(1.3);
        let mut p = tf.translation.truncate() + mv * SPEED * dt;
        p = clamp_yard(push_out(p, &cl));
        tf.translation.x = p.x;
        tf.translation.y = p.y;
        if mv.length() > 0.1 {
            c.anim = Anim::Run;
            if mv.x.abs() > 0.1 {
                c.facing_left = mv.x < 0.0;
            }
        } else if c.anim == Anim::Run {
            c.anim = Anim::Idle;
        }
        pts.push(p);
    }
    // толкотня зверьков
    let mut circles: Vec<(Vec2, f32)> = pts.iter().map(|p| (*p, R)).collect();
    separate(&mut circles);
    let mut k = 0;
    for (mp, mut tf, _) in &mut q {
        if !mp.alive {
            continue;
        }
        if let Some((p, _)) = circles.get(k) {
            let p = clamp_yard(push_out(*p, &cl));
            tf.translation.x = p.x;
            tf.translation.y = p.y;
        }
        k += 1;
    }
}

// ---------------------------------------------------------------- волны

fn waves(
    mut commands: Commands,
    clock: Res<RoundClock>,
    time: Res<Time>,
    ma: Res<MArt>,
    mut st: ResMut<MState>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    covers: Query<&Cover>,
    players: Query<(&MPlayer, &Transform)>,
    mut warns: Query<(Entity, &mut Warn)>,
    trucks: Query<&Truck>,
) {
    let now = clock.elapsed;
    let dt = time.delta_secs();
    let k = (now / 60.0).clamp(0.0, 1.0);

    // предупреждения тикают, по окончании выезжает машина
    let mut any_warn = false;
    for (e, mut w) in &mut warns {
        any_warn = true;
        w.t += dt;
        if w.t >= w.dur {
            commands.entity(e).despawn();
            if w.wave == u32::MAX {
                continue;
            }
            st.truck_id += 1;
            let lane = w.lane;
            let lead = lane.s_start();
            let center = lane.point(lead - TRUCK_LEN / 2.0, lane.c);
            let ang = lane.d().y.atan2(lane.d().x);
            commands.spawn((
                Truck { id: st.truck_id, lane, lead, speed: 215.0 + 50.0 * k, passed: Vec::new(), passengers: 0, caught: 0, bump: 0.0 },
                Sprite { image: ma.truck.clone(), ..default() },
                Transform::from_xyz(center.x, center.y, 30.0).with_rotation(Quat::from_rotation_z(ang)),
                DespawnOnExit(Game::Musorovoz),
            ));
            sfx.write(Sfx::Honk);
        }
    }
    // «пип-пип»
    if any_warn {
        st.beep_t -= dt;
        if st.beep_t <= 0.0 {
            st.beep_t = 0.32;
            sfx.write(Sfx::Beep);
        }
    }
    if st.end_at.is_some() {
        return;
    }
    let idle = !any_warn && trucks.is_empty();
    if idle && !st.idle {
        st.idle = true;
        st.next_wave_at = st.next_wave_at.max(now + 1.2 - 0.8 * k);
    }
    if !idle || now < st.next_wave_at {
        return;
    }
    st.idle = false;
    st.wave += 1;
    let wave = st.wave;
    st.beep_t = 0.0;

    let alive: Vec<Vec2> = players.iter().filter(|(m, _)| m.alive).map(|(_, t)| t.translation.truncate()).collect();
    let intact: Vec<Vec2> = covers.iter().filter(|c| c.hp > 0).map(|c| c.pos).collect();
    let lanes_n = if now < 10.0 {
        1
    } else if now < 25.0 {
        if rng.chance(0.6) { 2 } else { 1 }
    } else if now > 35.0 && alive.len() >= 3 && rng.chance(0.15 + 0.35 * k) {
        3
    } else {
        2
    };
    // вдвоём-втроём одна ошибка решает раунд — даём чуть больше времени
    let few = players.iter().count() <= 3;
    let dur = 1.5 - 0.7 * k + if few { 0.2 } else { 0.0 };
    // первые секунды машина не целится в зверьков
    let aim = if now < 8.0 { 0.0 } else if few { 0.45 } else { 0.65 };
    let mut lanes: Vec<Lane> = Vec::new();
    let mut guard = 0;
    while lanes.len() < lanes_n && guard < 30 {
        guard += 1;
        let horiz = rng.chance(0.55);
        let dir = if rng.chance(0.5) { 1.0 } else { -1.0 };
        let roll = rng.f();
        let target = if roll < 0.15 && !intact.is_empty() {
            rng.pick(&intact).unwrap_or_default() + Vec2::splat(rng.range(-7.0, 7.0))
        } else if roll < 0.15 + aim && !alive.is_empty() {
            rng.pick(&alive).unwrap_or_default() + Vec2::splat(rng.range(-9.0, 9.0))
        } else {
            Vec2::new(rng.range(YX0, YX1), rng.range(YY0, YY1))
        };
        let (lo, hi) = if horiz { (YY0 + LANE_HALF - 8.0, YY1 - LANE_HALF + 8.0) } else { (YX0 + LANE_HALF - 8.0, YX1 - LANE_HALF + 8.0) };
        let mut c = (if horiz { target.y } else { target.x }).clamp(lo, hi).round();
        let mut horiz = horiz;
        // иногда вторая полоса встаёт вплотную к первой: широкая опасная зона, не убежишь вбок
        if let Some(first) = lanes.first() {
            if rng.chance(0.25) {
                horiz = first.horiz;
                let (lo, hi) = if horiz { (YY0 + LANE_HALF - 8.0, YY1 - LANE_HALF + 8.0) } else { (YX0 + LANE_HALF - 8.0, YX1 - LANE_HALF + 8.0) };
                let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
                let mut cc = first.c + side * LANE_HALF * 2.0;
                if cc < lo || cc > hi {
                    cc = first.c - side * LANE_HALF * 2.0;
                }
                c = cc.clamp(lo, hi);
            }
        }
        let lane = Lane { horiz, c, dir };
        if lanes.iter().any(|l| l.horiz == horiz && (l.c - c).abs() < LANE_HALF * 2.0 - 0.5) {
            continue;
        }
        // не больше двух полос одного направления: где-то всегда можно уцелеть
        if lanes.iter().filter(|l| l.horiz == horiz).count() >= 2 {
            continue;
        }
        lanes.push(lane);
    }
    let cl = cover_list(&covers, None);
    for lane in lanes {
        spawn_warn(&mut commands, &ma, lane, dur, wave, &cl);
    }
}

/// Предупреждающая полоса: мигающая заливка, пунктир по краям, стрелки, тени укрытий, «!» у въезда.
fn spawn_warn(commands: &mut Commands, ma: &MArt, lane: Lane, dur: f32, wave: u32, covers: &[(Vec2, Vec2, bool)]) {
    let len = if lane.horiz { W } else { H };
    let center = lane.point(0.0, lane.c);
    let size = if lane.horiz { Vec2::new(len, LANE_HALF * 2.0) } else { Vec2::new(LANE_HALF * 2.0, len) };
    let ang = lane.d().y.atan2(lane.d().x);
    commands
        .spawn((
            Warn { lane, t: 0.0, dur, wave },
            Transform::from_xyz(center.x, center.y, 4.0),
            Visibility::default(),
            DespawnOnExit(Game::Musorovoz),
        ))
        .with_children(|p| {
            p.spawn((WarnBand, Sprite::from_color(palette::RED.with_alpha(0.22), size), Transform::from_xyz(0.0, 0.0, 0.0)));
            // пунктир по краям
            let mut s = -len / 2.0;
            while s < len / 2.0 {
                for side in [-1.0, 1.0] {
                    let pos = lane.point(s * lane.dir, side * LANE_HALF) - lane.point(0.0, 0.0);
                    let sz = if lane.horiz { Vec2::new(5.0, 1.0) } else { Vec2::new(1.0, 5.0) };
                    p.spawn((Sprite::from_color(palette::LAMP, sz), Transform::from_xyz(pos.x.round(), pos.y.round(), 0.2)));
                }
                s += 9.0;
            }
            // стрелки по ходу машины
            let mut s = -len / 2.0;
            while s < len / 2.0 {
                p.spawn((
                    WarnArrow(s),
                    Sprite { image: ma.arrow.clone(), ..default() },
                    Transform::from_xyz(0.0, 0.0, 0.3).with_rotation(Quat::from_rotation_z(ang)),
                ));
                s += 30.0;
            }
            // «!» у въезда
            let entry = lane.point(lane.s_start() + 14.0, 0.0);
            let entry = if lane.horiz { Vec2::new(entry.x, 0.0) } else { Vec2::new(0.0, entry.y) };
            p.spawn((Sprite { image: ma.bang.clone(), ..default() }, Transform::from_xyz(entry.x.round(), entry.y.round(), 0.5)));
        });
    // тени укрытий в этой полосе — где можно спрятаться
    for (pos, half, ok) in covers {
        if !*ok {
            continue;
        }
        let lc = lane.lat(*pos);
        let hl = lane.half_lat(*half);
        let lo = (lc - hl).max(lane.c - LANE_HALF);
        let hi = (lc + hl).min(lane.c + LANE_HALF);
        if hi - lo < 2.0 {
            continue;
        }
        let down = lane.s(*pos) + lane.half_along(*half);
        let mid = lane.point(down + SHADOW_LEN / 2.0, (lo + hi) / 2.0);
        let sz = if lane.horiz { Vec2::new(SHADOW_LEN, hi - lo) } else { Vec2::new(hi - lo, SHADOW_LEN) };
        commands.spawn((
            Warn { lane, t: 0.0, dur, wave: u32::MAX },
            Sprite::from_color(palette::INK.with_alpha(0.45), sz),
            Transform::from_xyz(mid.x.round(), mid.y.round(), 4.1),
            DespawnOnExit(Game::Musorovoz),
        ));
    }
}

fn warn_fx(
    clock: Res<RoundClock>,
    warns: Query<(&Warn, &Children)>,
    mut bands: Query<&mut Sprite, With<WarnBand>>,
    mut arrows: Query<(&WarnArrow, &mut Transform)>,
) {
    for (w, children) in &warns {
        let blink = ((w.t * 6.0) as i32) % 2 == 0;
        let len = if w.lane.horiz { W } else { H };
        for ch in children.iter() {
            if let Ok(mut s) = bands.get_mut(ch) {
                s.color = palette::RED.with_alpha(if blink { 0.32 } else { 0.16 });
            }
            if let Ok((a, mut tf)) = arrows.get_mut(ch) {
                let s = (a.0 + len / 2.0 + clock.elapsed * 40.0).rem_euclid(len) - len / 2.0;
                let p = w.lane.point(s, 0.0);
                let p = if w.lane.horiz { Vec2::new(p.x, 0.0) } else { Vec2::new(0.0, p.y) };
                tf.translation.x = p.x.round();
                tf.translation.y = p.y.round();
            }
        }
    }
}

// ---------------------------------------------------------------- машины

#[allow(clippy::too_many_arguments)]
fn trucks(
    mut commands: Commands,
    time: Res<Time>,
    ma: Res<MArt>,
    mut st: ResMut<MState>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut tq: Query<(Entity, &mut Truck, &mut Transform), Without<MPlayer>>,
    mut covers: Query<(&mut Cover, &mut Sprite)>,
    mut players: Query<(&mut MPlayer, &Transform, &mut Critter), Without<Truck>>,
) {
    let dt = time.delta_secs().min(0.1);
    for (e, mut t, mut tf) in &mut tq {
        // с добычей в кузове машина сбавляет ход: видно, кто уезжает и машет лапкой
        let slow = if t.passengers > 0 || t.caught > 0 { 0.55 } else { 1.0 };
        t.lead += t.speed * slow * dt;
        t.bump = (t.bump - dt).max(0.0);
        let lane = t.lane;
        let truck_lo = lane.c - LANE_HALF + 3.0;
        let truck_hi = lane.c + LANE_HALF - 3.0;
        // удары по укрытиям
        for (mut c, mut sprite) in &mut covers {
            if c.hp <= 0 {
                continue;
            }
            let lc = lane.lat(c.pos);
            // задело краем — не считается, бьёт только когда укрытие прямо на пути
            if lc < truck_lo || lc > truck_hi {
                continue;
            }
            let up = lane.s(c.pos) - lane.half_along(c.half());
            if t.lead >= up && c.hit_by != t.id {
                c.hit_by = t.id;
                c.hp -= 1;
                c.shake = 0.35;
                t.bump = 0.15;
                let kind = c.kind;
                if c.hp <= 0 {
                    sprite.image = ma.rubble[kind.idx()].clone();
                    sfx.write(Sfx::Hit);
                    burst(&mut commands, &mut rng, c.pos, palette::CURB, 14, 70.0, 25.0);
                    let col = match kind {
                        CoverKind::Bin => palette::BIN_GREEN,
                        CoverKind::Bench => palette::AMBER,
                        CoverKind::Block => palette::PANEL,
                        CoverKind::Garage => palette::RUST,
                    };
                    burst(&mut commands, &mut rng, c.pos, col, 12, 80.0, 25.0);
                } else {
                    let dmg = (kind.hp() - c.hp) as usize;
                    if let Some(h) = ma.covers[kind.idx()].get(dmg) {
                        sprite.image = h.clone();
                    }
                    sfx.write(Sfx::Thud);
                    burst(&mut commands, &mut rng, c.pos, palette::CURB, 6, 50.0, 25.0);
                }
            }
        }
        // кого проехали
        let cl: Vec<(Vec2, Vec2, bool)> = covers.iter().map(|(c, _)| (c.pos, c.half(), c.hp > 0 || c.hit_by == t.id)).collect();
        for (mut mp, ptf, mut crit) in &mut players {
            if !mp.alive || t.passed.contains(&mp.i) {
                continue;
            }
            let p = ptf.translation.truncate();
            if !lane.contains(p, 1.0) {
                continue;
            }
            if t.lead < lane.s(p) - R {
                continue;
            }
            t.passed.push(mp.i);
            if st.end_at.is_some() || shielded(p, &lane, &cl) {
                continue;
            }
            // в кузов!
            mp.alive = false;
            mp.caught_t = Some(0.0);
            mp.truck = Some(e);
            t.caught += 1;
            crit.anim = Anim::Fail;
            if mp.i < st.out_wave.len() {
                st.out_wave[mp.i] = Some(st.wave);
            }
            sfx.write(Sfx::Fail);
            burst(&mut commands, &mut rng, p, palette::CREAM, 8, 60.0, 25.0);
        }
        let shake = if t.bump > 0.0 { if ((t.bump * 40.0) as i32) % 2 == 0 { 1.0 } else { -1.0 } } else { 0.0 };
        let center = lane.point(t.lead - TRUCK_LEN / 2.0, lane.c + shake);
        tf.translation.x = center.x.round();
        tf.translation.y = center.y.round();
        if t.lead > lane.s_end() {
            commands.entity(e).despawn();
        }
    }
}

/// Пойманные тащатся за машиной, потом скрываются, а в кузове появляется зверёк, машущий лапкой.
fn caught_follow(
    mut commands: Commands,
    time: Res<Time>,
    art: Res<Art>,
    ma: Res<MArt>,
    mut tq: Query<(&mut Truck, &Transform), Without<MPlayer>>,
    mut players: Query<(&mut MPlayer, &mut Transform, &mut Critter), Without<Truck>>,
    mut paws: Query<(&mut PawSprite, &mut Transform), (Without<MPlayer>, Without<Truck>)>,
) {
    let dt = time.delta_secs();
    for (mut mp, mut tf, mut crit) in &mut players {
        let Some(ct) = mp.caught_t else { continue };
        let ct = ct + dt;
        mp.caught_t = Some(ct);
        let truck = mp.truck.and_then(|e| tq.get_mut(e).ok().map(|(t, _)| (e, t)));
        match truck {
            Some((e, mut t)) => {
                if ct < CAUGHT_SHOW {
                    let lane = t.lane;
                    let p = lane.point(t.lead + 2.0, lane.lat(tf.translation.truncate()));
                    tf.translation.x = p.x.round();
                    tf.translation.y = p.y.round();
                    crit.anim = Anim::Fail;
                } else {
                    crit.anim = Anim::Hidden;
                    mp.caught_t = None;
                    // пассажир в бункере
                    let k = t.passengers as f32;
                    t.passengers += 1;
                    let ang = t.lane.d().y.atan2(t.lane.d().x);
                    let inv = Quat::from_rotation_z(-ang);
                    let local = Vec3::new(TRUCK_LEN / 2.0 - 8.0, -6.0 + (k * 6.0) % 14.0, 0.5 + k * 0.01);
                    let info = crit.character;
                    commands.entity(e).with_children(|p| {
                        p.spawn((
                            Passenger,
                            Sprite { image: art.chars[info].clone(), ..default() },
                            Transform::from_translation(local).with_rotation(inv),
                        ));
                        p.spawn((
                            PawSprite { t: k * 0.07 },
                            Sprite { image: ma.paw.clone(), ..default() },
                            Transform::from_translation(local + inv * Vec3::new(6.0, 8.0, 0.1)).with_rotation(inv),
                        ));
                    });
                }
            }
            None => {
                crit.anim = Anim::Hidden;
                mp.caught_t = None;
            }
        }
    }
    // лапки машут
    for (mut pw, mut tf) in &mut paws {
        pw.t += dt;
        let up = ((pw.t / 0.15) as i32) % 2 == 0;
        tf.scale = Vec3::new(if up { 1.0 } else { -1.0 }, 1.0, 1.0);
    }
}

fn covers_fx(time: Res<Time>, mut q: Query<(&mut Cover, &mut Transform)>) {
    let dt = time.delta_secs();
    for (mut c, mut tf) in &mut q {
        c.shake = (c.shake - dt).max(0.0);
        let off = if c.shake > 0.0 && c.hp > 0 { if ((c.shake * 30.0) as i32) % 2 == 0 { 1.0 } else { -1.0 } } else { 0.0 };
        tf.translation.x = c.pos.x + off;
        tf.translation.y = c.pos.y;
    }
}

// ---------------------------------------------------------------- конец раунда

fn end_check(
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    mut st: ResMut<MState>,
    mut hud: ResMut<HudLine>,
    mut out: MessageWriter<RoundOver>,
    mut sfx: MessageWriter<Sfx>,
    mut players: Query<(&MPlayer, &mut Critter)>,
) {
    let n = roster.len();
    let alive = players.iter().filter(|(m, _)| m.alive).count();
    let human = roster.me();
    let human_out = human.map(|h| players.iter().any(|(m, _)| m.i == h && !m.alive)).unwrap_or(false);
    hud.0 = if human_out { format!("Ты в кузове. Во дворе: {alive}/{n}") } else { format!("Во дворе: {alive}/{n}") };
    if st.sent {
        return;
    }
    let now = clock.elapsed;
    if st.end_at.is_none() && (alive <= 1 || clock.time_up()) {
        st.end_at = Some(now);
        // места: выжившие делят первое, остальные по порядку выбывания (одна волна — одно место)
        let mut places = vec![0u32; n];
        for i in 0..n {
            let wi = st.out_wave.get(i).copied().flatten();
            places[i] = match wi {
                None => 0,
                Some(w) => (0..n)
                    .filter(|&j| match st.out_wave.get(j).copied().flatten() {
                        None => true,
                        Some(wj) => wj > w,
                    })
                    .count() as u32,
            };
        }
        st.places = places;
        sfx.write(Sfx::Win);
        for (m, mut c) in &mut players {
            if m.alive {
                c.anim = Anim::Win;
            }
        }
    }
    if let Some(t0) = st.end_at {
        for (m, mut c) in &mut players {
            if m.alive {
                c.anim = Anim::Win;
            }
        }
        if now - t0 >= END_PAUSE {
            st.sent = true;
            let survivors = players.iter().filter(|(m, _)| m.alive).count();
            let note = if survivors == 0 {
                Some("Мусоровоз забрал всех!".to_string())
            } else if survivors == 1 {
                players.iter().find(|(m, _)| m.alive).and_then(|(m, _)| roster.players.get(m.i)).map(|p| format!("{} остался во дворе один", p.name))
            } else {
                Some(format!("Уцелели: {survivors}"))
            };
            out.write(RoundOver { places: st.places.clone(), bonus: Vec::new(), note });
        }
    }
}

// ---------------------------------------------------------------- боты

/// Опасные полосы: предупреждения и машины, ещё не доехавшие до конца.
fn danger(warns: &Query<&Warn>, trucks: &Query<&Truck>) -> Vec<(Lane, f32)> {
    let mut v: Vec<(Lane, f32)> = Vec::new();
    for w in warns.iter() {
        if w.wave == u32::MAX {
            continue;
        }
        v.push((w.lane, w.lead_time()));
    }
    for t in trucks.iter() {
        v.push((t.lane, t.lead));
    }
    v
}

impl Warn {
    /// Условная «позиция» машины, ещё стоящей за экраном (для оценки, сколько времени осталось).
    fn lead_time(&self) -> f32 {
        self.lane.s_start() - (self.dur - self.t).max(0.0) * 230.0
    }
}

#[allow(clippy::too_many_arguments)]
fn bots(
    clock: Res<RoundClock>,
    time: Res<Time>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    st: Res<MState>,
    mut minds: ResMut<Bots>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    covers: Query<&Cover>,
    warns: Query<&Warn>,
    trucks: Query<&Truck>,
    players: Query<(&MPlayer, &Transform)>,
) {
    let now = clock.elapsed;
    let dt = time.delta_secs();
    let dl = danger(&warns, &trucks);
    let cl = cover_list(&covers, None);
    let solid: Vec<(Vec2, Vec2, i32)> = covers.iter().map(|c| (c.pos, c.half(), c.hp)).collect();
    let others: Vec<Vec2> = players.iter().filter(|(m, _)| m.alive).map(|(_, t)| t.translation.truncate()).collect();
    for (mp, tf) in &players {
        let i = mp.i;
        if i >= roster.len() || !roster.players[i].is_bot {
            continue;
        }
        if minds.0.len() <= i {
            minds.0.resize(i + 1, BotMind::default());
        }
        if !mp.alive || st.end_at.is_some() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let p = tf.translation.truncate();
        let m = &mut minds.0[i];
        if m.seen_wave != st.wave {
            m.seen_wave = st.wave;
            m.react_at = now + (0.85 - 0.65 * sk) + rng.range(0.0, 0.3);
            // сонный иногда «залипает»
            if now > 10.0 && rng.chance((1.0 - sk) * 0.25) {
                m.react_at += 0.5;
            }
            m.plan = None;
            m.replan_t = 0.0;
            m.sloppy = rng.chance((1.0 - sk) * 0.35);
        }
        let aware = now >= m.react_at && !dl.is_empty();
        let in_danger: Vec<&(Lane, f32)> = dl.iter().filter(|(l, lead)| l.contains(p, R + 2.0) && *lead < l.s(p) + R).collect();
        let mut target: Option<Vec2> = None;
        let mut speed = 1.0;
        if aware && !in_danger.is_empty() {
            m.replan_t -= dt;
            if m.plan.is_none() || m.replan_t <= 0.0 {
                m.replan_t = 0.3;
                m.plan = plan_spot(p, &dl, &cl, &others, sk, m.sloppy, &mut rng);
            }
            target = m.plan;
        } else if aware && !dl.is_empty() {
            // вне опасной полосы — стоим и не лезем в неё
            m.plan = None;
            if dl.iter().any(|(l, _)| l.contains(p, R + 6.0)) {
                // у самого края — отойти на шаг
                if let Some((l, _)) = dl.iter().find(|(l, _)| l.contains(p, R + 6.0)) {
                    let side = if l.lat(p) >= l.c { 1.0 } else { -1.0 };
                    target = Some(l.point(l.s(p), l.c + side * (LANE_HALF + R + 9.0)));
                }
            }
        } else {
            // спокойное время: бродим у укрытий
            m.wander_t -= dt;
            if m.wander.is_none() || m.wander_t <= 0.0 {
                m.wander_t = rng.range(2.0, 4.5);
                let intact: Vec<(Vec2, Vec2)> = covers.iter().filter(|c| c.hp > 0).map(|c| (c.pos, c.half())).collect();
                m.wander = if !intact.is_empty() && rng.chance(0.4 + 0.5 * sk) {
                    let (cp, h) = rng.pick(&intact).unwrap_or_default();
                    let side = rng.int(0, 4);
                    let off = match side {
                        0 => Vec2::new(h.x + 7.0, rng.range(-h.y, h.y)),
                        1 => Vec2::new(-h.x - 7.0, rng.range(-h.y, h.y)),
                        2 => Vec2::new(rng.range(-h.x, h.x), h.y + 7.0),
                        _ => Vec2::new(rng.range(-h.x, h.x), -h.y - 7.0),
                    };
                    Some(clamp_yard(cp + off))
                } else {
                    Some(Vec2::new(rng.range(YX0 + 10.0, YX1 - 10.0), rng.range(YY0 + 8.0, YY1 - 8.0)))
                };
            }
            target = m.wander;
            speed = 0.6;
        }
        let mv = match target {
            Some(t) if t.distance(p) > 2.0 => avoid(p, bot_steer(&mut rng, p, t, sk), t, &solid) * speed,
            _ => Vec2::ZERO,
        };
        intents.set(i, Intent { mv, ..default() });
    }
}

/// Куда бежать: выйти из полосы вбок или встать в тень укрытия. Выбираем ближайшее, учитывая толкотню.
fn plan_spot(p: Vec2, dl: &[(Lane, f32)], cl: &[(Vec2, Vec2, bool)], others: &[Vec2], sk: f32, sloppy: bool, rng: &mut GameRng) -> Option<Vec2> {
    let safe = |q: Vec2| -> bool {
        dl.iter().all(|(l, lead)| !l.contains(q, R + 1.0) || *lead > l.s(q) + R || shielded(q, l, cl))
    };
    let inside_cover = |q: Vec2| cl.iter().any(|(c, h, ok)| *ok && (q - *c).abs().cmplt(*h + Vec2::splat(R)).all());
    let mut cands: Vec<(Vec2, f32)> = Vec::new();
    for (l, lead) in dl {
        if !l.contains(p, R + 2.0) {
            continue;
        }
        // сколько осталось до машины, примерно
        let t_left = ((l.s(p) - *lead) / 230.0).max(0.05);
        // вбок
        for side in [-1.0, 1.0] {
            for k in 0..3 {
                let q = clamp_yard(l.point(l.s(p), l.c + side * (LANE_HALF + R + 4.0 + k as f32 * LANE_HALF * 2.0)));
                if safe(q) && !inside_cover(q) {
                    cands.push((q, q.distance(p) / SPEED - t_left));
                    break;
                }
            }
        }
        // в тень укрытия
        for (c, h, ok) in cl {
            if !*ok {
                continue;
            }
            let lc = l.lat(*c);
            let hl = l.half_lat(*h);
            if (lc - l.c).abs() > LANE_HALF + hl {
                continue;
            }
            let down = l.s(*c) + l.half_along(*h);
            for k in 0..2 {
                let lat = (l.lat(p)).clamp(lc - hl + 1.0, lc + hl - 1.0);
                let q = clamp_yard(l.point(down + R + 2.0 + k as f32 * 9.0, lat));
                if safe(q) {
                    cands.push((q, q.distance(p) / SPEED - t_left));
                }
            }
        }
    }
    if cands.is_empty() {
        return None;
    }
    if sloppy {
        return rng.pick(&cands).map(|c| c.0);
    }
    // толкотня: чем больше соседей у точки, тем хуже
    let best = cands
        .iter()
        .map(|(q, cost)| {
            let crowd = others.iter().filter(|o| o.distance(*q) < 8.0 && o.distance(p) > 1.0).count() as f32;
            let late = if *cost > 0.0 { 3.0 + *cost * 4.0 } else { 0.0 };
            (*q, *cost + crowd * 0.15 * sk + late)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(best.0)
}

/// Обход укрытий: если впереди препятствие, скользим вдоль него.
fn avoid(p: Vec2, dir: Vec2, target: Vec2, solid: &[(Vec2, Vec2, i32)]) -> Vec2 {
    if dir.length() < 0.01 {
        return dir;
    }
    let ahead = p + dir.normalize() * 7.0;
    for (c, h, hp) in solid {
        if *hp <= 0 {
            continue;
        }
        let ext = *h + Vec2::splat(R + 1.0);
        let d = ahead - *c;
        if d.x.abs() < ext.x && d.y.abs() < ext.y {
            // цель за препятствием — идём по касательной в сторону цели
            let n = p - *c;
            let tang = if (n.x / ext.x).abs() > (n.y / ext.y).abs() { Vec2::new(0.0, 1.0) } else { Vec2::new(1.0, 0.0) };
            let s = if tang.dot(target - p) >= 0.0 { 1.0 } else { -1.0 };
            return (tang * s + dir * 0.2).clamp_length_max(1.0);
        }
    }
    dir
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Cover>();
    r.comp_mapped::<MPlayer>(|m, map| m.truck = m.truck.and_then(|e| map.get(&e).copied()));
    r.comp::<Truck>();
    r.comp::<Warn>();
    r.comp::<WarnBand>();
    r.comp::<WarnArrow>();
    r.comp::<Passenger>();
    r.comp::<PawSprite>();
    r.res::<MState>();
    r.res::<Bots>();
    r.res::<MArt>();
}
