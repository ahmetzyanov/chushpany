//! «Палыч проснулся»: «тише едешь» во дворе. Дворник Палыч метёт у подъезда спиной к двору.
//! Перед разворотом ворчит и дёргается, потом смотрит. Кто двигается, пока он смотрит, —
//! того заметают в совок и отправляют обратно на старт. Цель — добежать до подъезда.
use bevy::prelude::*;

use super::{on_screen, playing, Game};
use crate::art::{rgba_image, Art, K};
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;
use crate::scenery;

// ---------------------------------------------------------------- константы

/// Линия старта и финиша (y ног).
const START_Y: f32 = -80.0;
const FINISH_Y: f32 = 34.0;
const XMIN: f32 = -150.0;
const XMAX: f32 = 150.0;
/// Скорость зверька, пикселей в секунду.
const SPEED: f32 = 11.0;
/// Прощение после разворота.
const GRACE: f32 = 0.15;
/// Порог «двигается».
const MOVE_EPS: f32 = 0.12;
/// Где стоит Палыч (ноги).
const PALYCH: Vec2 = Vec2::new(34.0, 38.0);
const R: f32 = 4.5;
const END_PAUSE: f32 = 1.3;
/// Скорость «заметания» обратно.
const SWEEP_BACK: f32 = 150.0;

// ---------------------------------------------------------------- данные

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Phase {
    /// Метёт спиной к двору.
    #[default]
    Sweep,
    /// Ворчит и дёргается (телеграф). `fake` — обманка, не повернётся.
    Grumble { fake: bool },
    /// Смотрит на двор.
    Watch,
    /// Отворачивается обратно.
    TurnBack,
}

#[derive(Resource, Default)]
struct PState {
    phase: Phase,
    /// Время в фазе и её длительность.
    t: f32,
    dur: f32,
    /// Номер смены фазы (для ботов).
    seq: u32,
    /// Мигание «!» после поимки.
    angry: f32,
    sent: bool,
    end_at: Option<f32>,
    finished: Vec<usize>,
    places: Vec<u32>,
}

impl PState {
    fn watching(&self) -> bool {
        self.phase == Phase::Watch
    }
}

#[derive(Component)]
struct PPlayer {
    i: usize,
    finished: bool,
    /// Куда идти после финиша (место на крыльце).
    slot: Option<Vec2>,
    /// Заметают: время с поимки.
    swept: Option<f32>,
    /// Своя дорожка по x на старте.
    lane_x: f32,
    times_caught: u32,
}

#[derive(Component)]
struct PalychBody;
#[derive(Component)]
struct PalychBroom;
#[derive(Component)]
struct PalychIcon;
#[derive(Component)]
struct VisionCone;

/// Метла с совком, которые заметают пойманного.
#[derive(Component)]
struct SweepFx {
    player: usize,
    t: f32,
    from: Vec2,
}

#[derive(Resource, Clone)]
struct PArt {
    back: Handle<Image>,
    front: Handle<Image>,
    angry: Handle<Image>,
    broom: Handle<Image>,
    pan: Handle<Image>,
    eye: Handle<Image>,
    bang: Handle<Image>,
    grumble: Handle<Image>,
    closed: Handle<Image>,
    cone: Handle<Image>,
}

#[derive(Clone, Default)]
struct BotMind {
    seq: u32,
    /// Остановиться в этот момент (по телеграфу).
    stop_at: Option<f32>,
    /// Снова идти с этого момента.
    go_at: f32,
    /// Дёрнется во время взгляда в этот момент.
    fidget_at: Option<f32>,
}

#[derive(Resource, Default)]
struct Bots(Vec<BotMind>);

// ---------------------------------------------------------------- рисовалка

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
                if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| self.solid(x - 1 + dx, y - 1 + dy)) {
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

const FUR: [u8; 3] = [122, 106, 90];
const FUR_L: [u8; 3] = [168, 152, 128];
const SKIN: [u8; 3] = [232, 180, 150];
const MUST: [u8; 3] = [150, 140, 140];
const COAT: [u8; 3] = [70, 78, 100];
const COAT_L: [u8; 3] = [92, 102, 128];
const VEST: [u8; 3] = [240, 138, 60];
const STRIPE: [u8; 3] = [255, 241, 196];
const PANTS: [u8; 3] = [50, 46, 58];
const BOOT: [u8; 3] = [30, 26, 34];
const STICK: [u8; 3] = [150, 110, 70];
const TWIG: [u8; 3] = [200, 170, 90];

/// Дворник 16×28. `front` — лицом к двору, `angry` — орёт.
fn draw_palych(front: bool, angry: bool) -> Cv {
    let mut c = Cv::new(16, 28);
    // ушанка
    c.rect(3, 0, 10, 2, FUR_L);
    c.rect(2, 2, 12, 3, FUR);
    c.rect(1, 4, 3, 6, FUR);
    c.rect(12, 4, 3, 6, FUR);
    if front {
        c.rect(4, 5, 8, 6, SKIN);
        c.rect(7, 2, 2, 2, [216, 64, 64]); // звёздочка-кокарда
        if angry {
            c.rect(5, 6, 2, 1, BOOT);
            c.rect(9, 6, 2, 1, BOOT);
            c.px(6, 7, BOOT);
            c.px(9, 7, BOOT);
            c.rect(6, 10, 4, 1, BOOT);
        } else {
            c.rect(5, 6, 2, 1, MUST);
            c.rect(9, 6, 2, 1, MUST);
            c.px(6, 7, BOOT);
            c.px(9, 7, BOOT);
        }
        c.rect(7, 8, 2, 1, [216, 100, 90]);
        c.rect(5, 9, 6, 1, MUST);
        c.px(4, 10, MUST);
        c.px(11, 10, MUST);
    } else {
        // затылок: мех ушанки и завязки
        c.rect(4, 5, 8, 5, FUR);
        c.rect(4, 9, 8, 2, SKIN);
        c.rect(7, 5, 2, 3, FUR_L);
    }
    // ватник и жилет
    c.rect(2, 11, 12, 10, COAT);
    c.rect(0, 12, 2, 7, COAT);
    c.rect(14, 12, 2, 7, COAT);
    c.rect(0, 19, 2, 2, SKIN);
    c.rect(14, 19, 2, 2, SKIN);
    c.rect(4, 11, 8, 9, VEST);
    c.rect(4, 15, 8, 1, STRIPE);
    if front {
        c.rect(7, 11, 2, 9, COAT_L);
    } else {
        c.rect(4, 17, 8, 1, STRIPE);
    }
    c.rect(2, 20, 12, 2, COAT_L);
    c.rect(4, 22, 3, 4, PANTS);
    c.rect(9, 22, 3, 4, PANTS);
    c.rect(3, 26, 4, 2, BOOT);
    c.rect(9, 26, 4, 2, BOOT);
    c
}

fn build_art(images: &mut Assets<Image>) -> PArt {
    let back = images.add(draw_palych(false, false).outlined().image());
    let front = images.add(draw_palych(true, false).outlined().image());
    let angry = images.add(draw_palych(true, true).outlined().image());
    // метла 5×22: черенок и веник
    let mut b = Cv::new(5, 22);
    b.rect(2, 0, 1, 15, STICK);
    b.rect(1, 15, 3, 1, [110, 74, 46]);
    b.rect(0, 16, 5, 6, TWIG);
    for x in [1, 3] {
        b.rect(x, 17, 1, 5, [150, 120, 60]);
    }
    let broom = images.add(b.outlined().image());
    // совок
    let mut p = Cv::new(10, 6);
    p.rect(0, 2, 8, 4, [150, 146, 156]);
    p.rect(0, 2, 8, 1, [190, 186, 196]);
    p.rect(8, 0, 2, 3, [216, 64, 64]);
    let pan = images.add(p.outlined().image());
    let eye = images.add(crate::art::grid_image(
        &["..kkkkkkk..", ".kwwwwwwwk.", "kwwwkkkwwwk", "kwwkkkkkwwk", "kwwwkkkwwwk", ".kwwwwwwwk.", "..kkkkkkk.."],
        &[('k', K), ('w', [255, 255, 255])],
    ));
    let bang = images.add(crate::art::grid_image(
        &[".kkk.", "krrrk", "krrrk", "krrrk", "krrrk", ".krk.", ".kkk.", "krrrk", ".kkk."],
        &[('k', K), ('r', [255, 111, 89])],
    ));
    let grumble = images.add(crate::art::grid_image(
        &[
            ".kkkkkkkkkkk.",
            "kwwwwwwwwwwwk",
            "kwkwkwwkwwkwk",
            "kwkkkwkkkwkwk",
            "kwkwkwwkwwwwk",
            "kwwwwwwwwwkwk",
            ".kkkwkkkkkkk.",
            "...kk........",
        ],
        &[('k', K), ('w', [255, 241, 196])],
    ));
    let closed = images.add(crate::art::grid_image(&["k.......k", ".kkkkkkk.", "..k.k.k.."], &[('k', [140, 130, 150])]));
    // конус взгляда: точечный дизеринг от Палыча вниз на весь двор
    let (cw, ch) = (320u32, 128u32);
    let mut d = vec![0u8; (cw * ch * 4) as usize];
    let apex = (PALYCH.x + 160.0) as i32;
    for y in 0..ch as i32 {
        let half = 6 + y * 2;
        for x in 0..cw as i32 {
            let dx = (x - apex).abs();
            let i = ((y as u32 * cw + x as u32) * 4) as usize;
            if dx <= half && (x + y * 2) % 4 == 0 && y % 2 == 0 {
                d[i..i + 4].copy_from_slice(&[255, 214, 107, 70]);
            } else if (dx - half).abs() <= 0 && y % 2 == 0 {
                d[i..i + 4].copy_from_slice(&[255, 214, 107, 150]);
            }
        }
    }
    let cone = images.add(rgba_image(cw, ch, d));
    PArt { back, front, angry, broom, pan, eye, bang, grumble, closed, cone }
}

// ---------------------------------------------------------------- плагин

pub fn plugin(app: &mut App) {
    let g = Game::Palych;
    app.add_systems(OnEnter(g), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(g)))
        .add_systems(Update, (palych_logic, move_players, sweep_fx, end_check).chain().in_set(GameSet::Logic).run_if(playing(g)))
        .add_systems(Update, palych_visual.in_set(GameSet::Visual).run_if(on_screen(g)));
}

fn setup(
    mut commands: Commands,
    art: Res<Art>,
    roster: Res<Roster>,
    existing: Option<Res<PArt>>,
    mut images: ResMut<Assets<Image>>,
    mut rng: ResMut<GameRng>,
) {
    let g = Game::Palych;
    let scope = DespawnOnExit(g);
    let pa = match existing {
        Some(a) => a.clone(),
        None => {
            let a = build_art(&mut images);
            commands.insert_resource(a.clone());
            a
        }
    };
    let n = roster.len();
    commands.insert_resource(PState { phase: Phase::Sweep, t: 0.0, dur: rng.range(2.2, 3.4), ..default() });
    commands.insert_resource(Bots(vec![BotMind::default(); n]));
    draw_scene(&mut commands, scope.clone());

    // Палыч
    commands
        .spawn((
            Transform::from_xyz(PALYCH.x, PALYCH.y, 10.0),
            Visibility::default(),
            YSort { base: 10.0 },
            scope.clone(),
        ))
        .with_children(|p| {
            p.spawn((Sprite { image: art.shadow.clone(), color: Color::srgba(1., 1., 1., 0.35), custom_size: Some(Vec2::new(16.0, 4.0)), ..default() }, Transform::from_xyz(0.0, 0.0, -0.2)));
            p.spawn((PalychBody, Sprite { image: pa.back.clone(), ..default() }, Transform::from_xyz(0.0, 15.0, 0.0)));
            p.spawn((PalychBroom, Sprite { image: pa.broom.clone(), ..default() }, Transform::from_xyz(-8.0, 8.0, 0.1)));
            p.spawn((PalychIcon, Sprite { image: pa.closed.clone(), ..default() }, Transform::from_xyz(0.0, 36.0, 30.0)));
        });
    commands.spawn((
        VisionCone,
        Sprite { image: pa.cone.clone(), ..default() },
        Transform::from_xyz(0.0, FINISH_Y + 6.0 - 64.0, 3.0),
        Visibility::Hidden,
        scope.clone(),
    ));

    // зверьки на старте, каждый в своей «дорожке»
    for i in 0..n {
        let x = (-112.0 + 224.0 * (i as f32 + 0.5) / n as f32).round();
        let e = spawn_critter(&mut commands, &art, &roster, i, Vec2::new(x, START_Y));
        commands.entity(e).insert((PPlayer { i, finished: false, slot: None, swept: None, lane_x: x, times_caught: 0 }, scope.clone()));
    }
}

/// Двор: стена панельки с подъездом, тротуар, лавочка, урна, асфальт, меловые линии.
fn draw_scene(commands: &mut Commands, s: DespawnOnExit<Game>) {
    use palette::*;
    let wall_bottom = 90.0 - (FINISH_Y + 10.0); // экранная y низа стены
    // небо полоской сверху (почти не видно за HUD)
    scenery::sky(commands, s.clone(), 320.0, 8.0, &[NIGHT, DUSK], 0.0);
    // стена
    scenery::rect(commands, s.clone(), 0.0, 6.0, 320.0, wall_bottom - 6.0, PANEL, 0.5);
    scenery::rect(commands, s.clone(), 0.0, 6.0, 320.0, 1.0, Color::srgb(0.65, 0.64, 0.72), 0.51);
    let mut r = scenery::Lcg(31);
    let mut y = 10.0;
    while y < wall_bottom - 12.0 {
        scenery::rect(commands, s.clone(), 0.0, y + 8.0, 320.0, 1.0, Color::srgb(0.46, 0.46, 0.55), 0.52);
        let mut x = 6.0;
        while x < 316.0 {
            if !(x > 140.0 && x < 176.0) {
                let lit = r.next() < 0.35;
                scenery::rect(commands, s.clone(), x, y, 9.0, 6.0, if lit { LAMP } else { Color::srgb(0.23, 0.25, 0.33) }, 0.53);
                if lit {
                    scenery::rect(commands, s.clone(), x, y + 5.0, 9.0, 1.0, AMBER, 0.54);
                }
            }
            x += 14.0;
        }
        y += 10.0;
    }
    // подъезд: проём, дверь, козырёк, лампочка, ступенька
    let dx = 150.0;
    let dtop = wall_bottom - 24.0;
    scenery::rect(commands, s.clone(), dx - 2.0, dtop - 2.0, 24.0, 26.0, Color::srgb(0.29, 0.25, 0.31), 0.6);
    scenery::rect(commands, s.clone(), dx, dtop, 20.0, 24.0, Color::srgb(0.17, 0.14, 0.19), 0.61);
    scenery::rect(commands, s.clone(), dx + 2.0, dtop + 2.0, 7.0, 22.0, STEEL_BLUE, 0.62);
    scenery::rect(commands, s.clone(), dx + 11.0, dtop + 2.0, 7.0, 22.0, STEEL_BLUE, 0.62);
    scenery::rect(commands, s.clone(), dx + 3.0, dtop + 4.0, 5.0, 6.0, Color::srgb(0.6, 0.78, 0.85), 0.63);
    scenery::rect(commands, s.clone(), dx + 12.0, dtop + 4.0, 5.0, 6.0, Color::srgb(0.6, 0.78, 0.85), 0.63);
    scenery::rect(commands, s.clone(), dx + 8.0, dtop + 14.0, 1.0, 2.0, LAMP, 0.63);
    scenery::rect(commands, s.clone(), dx - 6.0, dtop - 6.0, 32.0, 3.0, Color::srgb(0.36, 0.32, 0.38), 0.64);
    scenery::rect(commands, s.clone(), dx - 6.0, dtop - 3.0, 32.0, 1.0, INK, 0.64);
    scenery::rect(commands, s.clone(), dx + 8.0, dtop - 10.0, 4.0, 3.0, LAMP, 0.65);
    // свет лампы на стене (дизеринг)
    for yy in 0..8 {
        for xx in -8..9 {
            if (xx + yy) % 3 == 0 && xx * xx < (yy + 2) * (yy + 2) * 2 {
                scenery::rect(commands, s.clone(), dx + 10.0 + xx as f32, dtop - 7.0 + yy as f32, 1.0, 1.0, Color::srgba(1.0, 0.88, 0.54, 0.35), 0.66);
            }
        }
    }
    // тротуар у дома
    scenery::rect(commands, s.clone(), 0.0, wall_bottom, 320.0, 12.0, CURB, 0.7);
    scenery::rect(commands, s.clone(), 0.0, wall_bottom + 11.0, 320.0, 2.0, Color::srgb(0.48, 0.45, 0.52), 0.71);
    let mut x = 0.0;
    while x < 320.0 {
        scenery::rect(commands, s.clone(), x, wall_bottom, 1.0, 11.0, Color::srgb(0.53, 0.5, 0.57), 0.72);
        x += 16.0;
    }
    scenery::rect(commands, s.clone(), dx - 4.0, wall_bottom, 28.0, 3.0, Color::srgb(0.7, 0.68, 0.74), 0.73);
    // асфальт
    let ay = wall_bottom + 13.0;
    scenery::rect(commands, s.clone(), 0.0, ay, 320.0, 180.0 - ay, ASPHALT, 0.8);
    let mut r2 = scenery::Lcg(17);
    for _ in 0..110 {
        let x = (r2.next() * 320.0).floor();
        let y = ay + (r2.next() * (180.0 - ay)).floor();
        scenery::rect(commands, s.clone(), x, y, 2.0, 1.0, ASPHALT_DARK, 0.81);
    }
    for (x, y) in [(40.0, 120.0), (250.0, 100.0), (200.0, 150.0)] {
        for k in 0..7 {
            scenery::rect(commands, s.clone(), x + k as f32 * 2.0, y + ((k * 3) % 4) as f32, 2.0, 1.0, INK, 0.82);
        }
    }
    // лужица
    scenery::rect(commands, s.clone(), 262.0, 128.0, 22.0, 6.0, PUDDLE, 0.83);
    scenery::rect(commands, s.clone(), 266.0, 127.0, 14.0, 8.0, PUDDLE, 0.83);
    scenery::rect(commands, s.clone(), 268.0, 129.0, 6.0, 1.0, PUDDLE_LIGHT, 0.84);
    // классики мелом
    let chalk = Color::srgba(0.95, 0.94, 0.88, 0.45);
    for (i, (cx, cy)) in [(30.0, 140.0), (30.0, 130.0), (24.0, 120.0), (36.0, 120.0), (30.0, 110.0)].iter().enumerate() {
        let _ = i;
        scenery::rect(commands, s.clone(), *cx, *cy, 10.0, 1.0, chalk, 0.85);
        scenery::rect(commands, s.clone(), *cx, *cy + 9.0, 10.0, 1.0, chalk, 0.85);
        scenery::rect(commands, s.clone(), *cx, *cy, 1.0, 10.0, chalk, 0.85);
        scenery::rect(commands, s.clone(), *cx + 9.0, *cy, 1.0, 10.0, chalk, 0.85);
    }
    // финиш (у крыльца) и старт — меловые линии
    let fy = 90.0 - FINISH_Y;
    let sy = 90.0 - START_Y + 1.0;
    let mut x = 2.0;
    while x < 320.0 {
        scenery::rect(commands, s.clone(), x, fy, 4.0, 1.0, CREAM, 0.86);
        scenery::rect(commands, s.clone(), x, sy, 4.0, 1.0, Color::srgba(0.95, 0.94, 0.88, 0.7), 0.86);
        x += 8.0;
    }
    // лавочка (сбоку) и урна
    let bx = 236.0;
    let by = wall_bottom - 1.0;
    scenery::rect(commands, s.clone(), bx, by - 10.0, 34.0, 2.0, INK, 0.9);
    scenery::rect(commands, s.clone(), bx + 1.0, by - 9.0, 32.0, 2.0, Color::srgb(0.66, 0.47, 0.28), 0.91);
    scenery::rect(commands, s.clone(), bx + 1.0, by - 6.0, 32.0, 2.0, Color::srgb(0.66, 0.47, 0.28), 0.91);
    scenery::rect(commands, s.clone(), bx, by - 2.0, 34.0, 3.0, INK, 0.9);
    scenery::rect(commands, s.clone(), bx + 1.0, by - 1.0, 32.0, 1.0, Color::srgb(0.77, 0.59, 0.38), 0.91);
    scenery::rect(commands, s.clone(), bx + 3.0, by + 1.0, 2.0, 5.0, INK, 0.9);
    scenery::rect(commands, s.clone(), bx + 29.0, by + 1.0, 2.0, 5.0, INK, 0.9);
    let ux = 210.0;
    scenery::rect(commands, s.clone(), ux, by - 7.0, 9.0, 11.0, INK, 0.9);
    scenery::rect(commands, s.clone(), ux + 1.0, by - 6.0, 7.0, 9.0, BIN_GREEN, 0.91);
    scenery::rect(commands, s.clone(), ux + 1.0, by - 6.0, 7.0, 2.0, Color::srgb(0.37, 0.63, 0.47), 0.92);
    // кусты по краям
    for (x, w) in [(0.0, 26.0), (296.0, 24.0), (100.0, 18.0)] {
        scenery::rect(commands, s.clone(), x, wall_bottom - 8.0, w, 10.0, Color::srgb(0.3, 0.42, 0.25), 0.88);
        let mut xx = x;
        while xx < x + w {
            scenery::rect(commands, s.clone(), xx, wall_bottom - 9.0 + ((xx as i32 % 3) as f32), 3.0, 3.0, GRASS, 0.89);
            xx += 4.0;
        }
    }
}

// ---------------------------------------------------------------- Палыч

fn palych_logic(
    time: Res<Time>,
    mut st: ResMut<PState>,
    mut rng: ResMut<GameRng>,
    clock: Res<RoundClock>,
    mut sfx: MessageWriter<Sfx>,
) {
    let dt = time.delta_secs();
    st.angry = (st.angry - dt).max(0.0);
    if st.end_at.is_some() {
        return;
    }
    st.t += dt;
    if st.t < st.dur {
        return;
    }
    let late = (clock.elapsed / 60.0).clamp(0.0, 1.0);
    let next = match st.phase {
        Phase::Sweep => {
            sfx.write(Sfx::Thud);
            (Phase::Grumble { fake: rng.chance(0.2) }, rng.range(0.35, 0.75))
        }
        Phase::Grumble { fake: true } => (Phase::Sweep, rng.range(0.8, 1.8)),
        Phase::Grumble { fake: false } => {
            sfx.write(Sfx::Whoosh);
            // иногда короткий обманный взгляд
            let d = if rng.chance(0.22) { rng.range(0.6, 0.9) } else { rng.range(1.5, 3.0) };
            (Phase::Watch, d)
        }
        Phase::Watch => (Phase::TurnBack, 0.2),
        Phase::TurnBack => (Phase::Sweep, rng.range(0.9 - 0.2 * late, 2.6 - 0.6 * late)),
    };
    st.phase = next.0;
    st.dur = next.1;
    st.t = 0.0;
    st.seq += 1;
}

fn palych_visual(
    time: Res<Time>,
    st: Option<Res<PState>>,
    pa: Option<Res<PArt>>,
    mut body: Query<(&mut Sprite, &mut Transform), (With<PalychBody>, Without<PalychBroom>, Without<PalychIcon>)>,
    mut broom: Query<(&mut Transform, &mut Visibility), (With<PalychBroom>, Without<PalychBody>, Without<PalychIcon>)>,
    mut icon: Query<(&mut Sprite, &mut Transform, &mut Visibility), (With<PalychIcon>, Without<PalychBody>, Without<PalychBroom>)>,
    mut cone: Query<&mut Visibility, (With<VisionCone>, Without<PalychBroom>, Without<PalychIcon>)>,
) {
    let (Some(st), Some(pa)) = (st, pa) else { return };
    let tt = time.elapsed_secs();
    let Ok((mut bs, mut btf)) = body.single_mut() else { return };
    let Ok((mut brtf, mut brvis)) = broom.single_mut() else { return };
    let Ok((mut is, mut itf, mut ivis)) = icon.single_mut() else { return };
    btf.translation.x = 0.0;
    *brvis = Visibility::Inherited;
    *ivis = Visibility::Inherited;
    itf.translation.y = 36.0;
    let mut cone_on = false;
    match st.phase {
        Phase::Sweep | Phase::TurnBack => {
            bs.image = pa.back.clone();
            // метёт: метла качается
            let a = (tt * 7.0).sin() * 0.5;
            brtf.rotation = Quat::from_rotation_z(a);
            brtf.translation = Vec3::new((-6.0 + a * 8.0).round(), 9.0, 0.1);
            is.image = pa.closed.clone();
        }
        Phase::Grumble { .. } => {
            bs.image = pa.back.clone();
            // дёргается
            btf.translation.x = if ((st.t * 14.0) as i32) % 2 == 0 { 1.0 } else { -1.0 };
            brtf.rotation = Quat::from_rotation_z(0.15);
            brtf.translation = Vec3::new(-8.0, 9.0, 0.1);
            is.image = pa.grumble.clone();
            itf.translation.y = 37.0 + if ((st.t * 8.0) as i32) % 2 == 0 { 0.0 } else { 1.0 };
        }
        Phase::Watch => {
            bs.image = if st.angry > 0.0 { pa.angry.clone() } else { pa.front.clone() };
            brtf.rotation = Quat::IDENTITY;
            brtf.translation = Vec3::new(9.0, 9.0, 0.1);
            if st.angry > 0.0 {
                brtf.rotation = Quat::from_rotation_z(-0.9);
                brtf.translation = Vec3::new(10.0, 18.0, 0.1);
            }
            is.image = if st.angry > 0.0 { pa.bang.clone() } else { pa.eye.clone() };
            cone_on = true;
        }
    }
    if let Ok(mut cv) = cone.single_mut() {
        *cv = if cone_on { Visibility::Inherited } else { Visibility::Hidden };
    }
}

// ---------------------------------------------------------------- игроки

#[allow(clippy::too_many_arguments)]
fn move_players(
    mut commands: Commands,
    time: Res<Time>,
    intents: Res<Intents>,
    pa: Res<PArt>,
    mut st: ResMut<PState>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut q: Query<(&mut PPlayer, &mut Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    let spotting = st.watching() && st.t > GRACE && st.end_at.is_none();
    let mut caught_any = false;
    for (mut pp, mut tf, mut c) in &mut q {
        let mut p = tf.translation.truncate();
        if pp.finished {
            // идём на своё место у подъезда
            if let Some(slot) = pp.slot {
                let d = slot - p;
                if d.length() > 1.0 {
                    p += d.clamp_length_max(40.0 * dt);
                    c.anim = Anim::Run;
                    c.facing_left = d.x < 0.0;
                } else if c.anim == Anim::Run {
                    c.anim = Anim::Idle;
                    c.facing_left = false;
                }
            }
            tf.translation.x = p.x;
            tf.translation.y = p.y;
            continue;
        }
        if let Some(t) = pp.swept {
            let t = t + dt;
            pp.swept = Some(t);
            c.anim = Anim::Fail;
            if t > 0.7 {
                // едет обратно на старт
                p.y = (p.y - SWEEP_BACK * dt).max(START_Y);
                p.x += (pp.lane_x - p.x).clamp(-SWEEP_BACK * dt * 0.5, SWEEP_BACK * dt * 0.5);
                if rng.chance(0.5) {
                    spawn_particle(&mut commands, p + Vec2::new(rng.range(-5.0, 5.0), 2.0), Vec2::new(0.0, 12.0), palette::CURB, 0.4, 0.0, 25.0, 1.0);
                }
                if p.y <= START_Y + 0.01 {
                    pp.swept = None;
                    c.anim = Anim::Idle;
                }
            }
            tf.translation.x = p.x;
            tf.translation.y = p.y;
            continue;
        }
        let it = intents.get(pp.i);
        let mv = it.mv.clamp_length_max(1.3);
        let moving = mv.length() > MOVE_EPS;
        if spotting && moving {
            // заметил!
            pp.swept = Some(0.0);
            pp.times_caught += 1;
            c.anim = Anim::Fail;
            caught_any = true;
            commands.spawn((
                SweepFx { player: pp.i, t: 0.0, from: PALYCH + Vec2::new(10.0, 12.0) },
                Sprite { image: pa.broom.clone(), ..default() },
                Transform::from_translation((PALYCH + Vec2::new(10.0, 12.0)).extend(28.0)),
                DespawnOnExit(Game::Palych),
            ));
            continue;
        }
        p += mv * SPEED * dt;
        p.x = p.x.clamp(XMIN, XMAX);
        p.y = p.y.clamp(START_Y - 4.0, FINISH_Y + 2.0);
        if moving {
            c.anim = Anim::Run;
            if mv.x.abs() > 0.2 {
                c.facing_left = mv.x < 0.0;
            }
        } else {
            c.anim = Anim::Idle;
        }
        tf.translation.x = p.x;
        tf.translation.y = p.y;
        if p.y >= FINISH_Y {
            pp.finished = true;
            let k = st.finished.len();
            st.finished.push(pp.i);
            // места на крыльце: слева от двери
            pp.slot = Some(Vec2::new(-16.0 - 13.0 * k as f32, FINISH_Y + 8.0));
            sfx.write(Sfx::Coin);
            burst(&mut commands, &mut rng, p + Vec2::new(0.0, 8.0), palette::LAMP, 10, 60.0, 25.0);
        }
    }
    if caught_any {
        st.angry = 0.8;
        sfx.write(Sfx::Fail);
        sfx.write(Sfx::Whoosh);
    }
    // толкотня тех, кто бежит
    let mut pts: Vec<(Vec2, f32)> = Vec::new();
    for (pp, tf, _) in &q {
        if !pp.finished && pp.swept.is_none() {
            pts.push((tf.translation.truncate(), R));
        }
    }
    separate(&mut pts);
    let mut k = 0;
    for (pp, mut tf, _) in &mut q {
        if !pp.finished && pp.swept.is_none() {
            if let Some((p, _)) = pts.get(k) {
                tf.translation.x = p.x.clamp(XMIN, XMAX);
                tf.translation.y = p.y.clamp(START_Y - 4.0, FINISH_Y + 2.0);
            }
            k += 1;
        }
    }
}

/// Метла летит к пойманному, метёт, совок увозит его вниз.
fn sweep_fx(
    mut commands: Commands,
    time: Res<Time>,
    pa: Res<PArt>,
    mut fx: Query<(Entity, &mut SweepFx, &mut Transform, &mut Sprite), Without<PPlayer>>,
    players: Query<(&PPlayer, &Transform), Without<SweepFx>>,
) {
    let dt = time.delta_secs();
    for (e, mut f, mut tf, mut sp) in &mut fx {
        f.t += dt;
        let Some((pp, ptf)) = players.iter().find(|(pp, _)| pp.i == f.player) else {
            commands.entity(e).despawn();
            continue;
        };
        let target = ptf.translation.truncate();
        if pp.swept.is_none() {
            commands.entity(e).despawn();
            continue;
        }
        if f.t < 0.3 {
            // летит, крутясь
            let k = f.t / 0.3;
            let p = f.from.lerp(target + Vec2::new(8.0, 10.0), k);
            tf.translation.x = p.x.round();
            tf.translation.y = p.y.round();
            tf.rotation = Quat::from_rotation_z(f.t * 20.0);
        } else {
            // метёт рядом, а потом сверху — совок
            let a = ((f.t - 0.3) * 18.0).sin() * 0.6;
            tf.translation.x = (target.x + 7.0).round();
            tf.translation.y = (target.y + 10.0).round();
            tf.rotation = Quat::from_rotation_z(a + 0.3);
            if f.t > 0.7 && sp.image != pa.pan {
                sp.image = pa.pan.clone();
            }
            if f.t > 0.7 {
                tf.rotation = Quat::IDENTITY;
                tf.translation.x = target.x.round();
                tf.translation.y = (target.y - 3.0).round();
            }
        }
    }
}

// ---------------------------------------------------------------- конец раунда

fn end_check(
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    mut st: ResMut<PState>,
    mut hud: ResMut<HudLine>,
    mut out: MessageWriter<RoundOver>,
    mut sfx: MessageWriter<Sfx>,
    mut players: Query<(&PPlayer, &Transform, &mut Critter)>,
) {
    let n = roster.len();
    let done = st.finished.len();
    let phase_txt = match st.phase {
        Phase::Sweep | Phase::TurnBack => "Палыч метёт — беги!",
        Phase::Grumble { .. } => "Палыч ворчит…",
        Phase::Watch => "СМОТРИТ! Замри!",
    };
    hud.0 = format!("{phase_txt}  Дошли: {done}/{n}");
    if st.sent {
        return;
    }
    let now = clock.elapsed;
    if st.end_at.is_none() && (done >= n || n.saturating_sub(done) <= 1 || clock.time_up()) {
        st.end_at = Some(now);
        // дошедшие по порядку прихода, остальные по пройденному пути
        let mut scores = vec![0.0f32; n];
        for (pp, tf, _) in &players {
            if pp.i >= n {
                continue;
            }
            scores[pp.i] = if pp.finished {
                let pos = st.finished.iter().position(|&j| j == pp.i).unwrap_or(0);
                1000.0 - pos as f32
            } else if pp.swept.is_some() {
                // заметаемый считается стоящим на старте
                0.0
            } else {
                (tf.translation.y - START_Y).max(0.0).round()
            };
        }
        let r = RoundOver::from_scores(&scores);
        st.places = r.places;
        sfx.write(Sfx::Win);
    }
    if let Some(t0) = st.end_at {
        let maxp = st.places.iter().copied().max().unwrap_or(0);
        for (pp, _, mut c) in &mut players {
            let pl = st.places.get(pp.i).copied().unwrap_or(0);
            if pl == 0 {
                c.anim = Anim::Win;
            } else if pl == maxp && maxp > 0 {
                c.anim = Anim::Fail;
            } else if pp.swept.is_none() && c.anim == Anim::Run && !pp.finished {
                c.anim = Anim::Idle;
            }
        }
        if now - t0 >= END_PAUSE {
            st.sent = true;
            let note = st.finished.first().and_then(|&w| roster.players.get(w)).map(|p| format!("{} первым юркнул в подъезд", p.name));
            out.write(RoundOver { places: st.places.clone(), bonus: Vec::new(), note });
        }
    }
}

// ---------------------------------------------------------------- боты

#[allow(clippy::too_many_arguments)]
fn bots(
    clock: Res<RoundClock>,
    roster: Res<Roster>,
    skill: Res<BotSkill>,
    st: Res<PState>,
    mut minds: ResMut<Bots>,
    mut intents: ResMut<Intents>,
    mut rng: ResMut<GameRng>,
    players: Query<(&PPlayer, &Transform)>,
) {
    let now = clock.elapsed;
    for (pp, tf) in &players {
        let i = pp.i;
        if i >= roster.len() || !roster.players[i].is_bot {
            continue;
        }
        if minds.0.len() <= i {
            minds.0.resize(i + 1, BotMind::default());
        }
        if pp.finished || pp.swept.is_some() || st.end_at.is_some() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let m = &mut minds.0[i];
        if m.seq != st.seq {
            m.seq = st.seq;
            match st.phase {
                Phase::Grumble { .. } => {
                    // реакция по умению; жадные тянут ещё чуть-чуть
                    let mut react = (0.58 - 0.4 * sk) + rng.range(0.0, 0.15);
                    if rng.chance(0.1 + (1.0 - sk) * 0.28) {
                        react += rng.range(0.2, 0.5);
                    }
                    m.stop_at = Some(now + react);
                    m.fidget_at = None;
                }
                Phase::Watch => {
                    // сонный может дёрнуться посреди взгляда
                    if rng.chance((1.0 - sk) * 0.12) {
                        m.fidget_at = Some(now + rng.range(0.3, 1.2));
                    }
                }
                Phase::Sweep => {
                    m.stop_at = None;
                    m.fidget_at = None;
                    m.go_at = now + rng.range(0.05, 0.15) + (1.0 - sk) * rng.range(0.0, 0.35);
                }
                Phase::TurnBack => {}
            }
        }
        let go = match st.phase {
            Phase::Sweep => now >= m.go_at,
            Phase::Grumble { .. } | Phase::Watch => m.stop_at.map(|s| now < s).unwrap_or(false),
            Phase::TurnBack => false,
        };
        let fidget = st.phase == Phase::Watch && m.fidget_at.map(|f| now >= f && now < f + 0.25).unwrap_or(false);
        let p = tf.translation.truncate();
        let mv = if go || fidget {
            let target = Vec2::new(pp.lane_x, FINISH_Y + 6.0);
            let d = bot_steer(&mut rng, p, target, sk);
            // в основном вверх, по x — к своей дорожке
            Vec2::new(d.x * 0.6, d.y.max(0.6)).clamp_length_max(1.0)
        } else {
            Vec2::ZERO
        };
        intents.set(i, Intent { mv, ..default() });
    }
}
