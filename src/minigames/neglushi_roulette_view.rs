//! Вид сверху на общий стол. Часы и шарик берут время только из симуляции, местная лапа
//! идёт за мышью сразу. Текстуры сукна, дерева и металла создаются один раз при первой посадке.
use super::super::roulette::{self, ARC, BETTING, DENOMS, Field, Phase, REVEAL, SECTORS, SIZE, SPIN, Table};
use super::*;
use crate::art::rgba_image;

const GOLD: Color = Color::srgb_u8(245, 184, 61);
const CREAM: Color = Color::srgb_u8(255, 240, 206);
const WINE: Color = Color::srgb_u8(101, 28, 50);
const NIGHT: Color = Color::srgb_u8(29, 16, 28);
const RED: Color = Color::srgb_u8(192, 36, 51);
const BLACK: Color = Color::srgb_u8(28, 26, 37);
const GREEN: Color = Color::srgb_u8(20, 106, 84);
const CENTER: Vec2 = Vec2::new(340., 408.);
const RADIUS: f32 = 280.;

fn ink(n: u8) -> Color {
    if n == 0 || n == 37 {
        GREEN
    } else if roulette::red(n) {
        RED
    } else {
        BLACK
    }
}

fn number(n: u8) -> String {
    if n == 37 { "00".to_owned() } else { n.to_string() }
}

fn caption(field: Field) -> String {
    match field {
        Field::Number(n) => number(n),
        Field::Column(_) => "2:1".to_owned(),
        Field::Dozen(k) => format!("{}–{}", 12 * k + 1, 12 * (k + 1)),
        Field::Low => "1–18".to_owned(),
        Field::High => "19–36".to_owned(),
        Field::Odd => "НЕЧЁТ".to_owned(),
        Field::Even => "ЧЁТ".to_owned(),
        Field::Red => "КРАСНОЕ".to_owned(),
        Field::Black => "ЧЁРНОЕ".to_owned(),
    }
}

pub(super) struct Prints {
    felt: Handle<Image>,
    rim: Handle<Image>,
    rotor: Handle<Image>,
    marble: Handle<Image>,
    paw: Handle<Image>,
    chips: Vec<Handle<Image>>,
}

fn texture(images: &mut Assets<Image>, w: u32, h: u32, mut paint: impl FnMut(Vec2) -> [u8; 4]) -> Handle<Image> {
    let mut bytes = Vec::with_capacity((w * h * 4) as usize);
    let half = Vec2::new(w as f32, h as f32) * 0.5;
    for y in 0..h {
        for x in 0..w {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / half - 1.;
            bytes.extend(paint(p));
        }
    }
    let mut image = rgba_image(w, h, bytes);
    image.sampler = bevy::image::ImageSampler::linear();
    images.add(image)
}

fn rgb(c: Color) -> Vec3 {
    let c = c.to_srgba();
    Vec3::new(c.red, c.green, c.blue) * 255.
}

fn rgba(c: Vec3, alpha: f32) -> [u8; 4] {
    [c.x as u8, c.y as u8, c.z as u8, (alpha * 255.) as u8]
}

/// Металлический блик вдоль обода и радиальные полосы лака на скосах.
fn wheel(p: Vec2, rotor: bool) -> [u8; 4] {
    let p = if rotor { p * 0.8 } else { p };
    let r = p.length();
    if r > 1. || rotor && r > 0.8 {
        return [0; 4];
    }
    let a = p.x.atan2(-p.y);
    let sector = (a / ARC).rem_euclid(38.);
    let k = sector.round();
    let highlight = (a * 2. + 1.3).cos();
    let shine = 0.78 + 0.18 * highlight + 0.35 * highlight.powi(12);
    let gold = Vec3::new(255., 197., 92.) * shine;
    let wood = Vec3::new(129., 52., 28.) * (0.95 - p.y * 0.22 + (r * 282. + (a * 8.).sin() * 0.7).sin() * 0.085);
    let c = if !rotor {
        if r > 0.988 {
            rgb(NIGHT)
        } else if r > 0.968 || (r - 0.92).abs() < 0.006 || (r - 0.807).abs() < 0.009 {
            gold
        } else if r > 0.92 {
            wood * (1. + ((r - 0.92) * 60.).sin() * 0.7)
        } else if r > 0.8 {
            let peg = ((a * 8. + PI).rem_euclid(TAU) - PI).abs();
            if (r - 0.843).abs() + peg * 0.11 < 0.017 { gold } else { wood * (0.25 + (0.92 - r) * 6.) }
        } else {
            rgb(NIGHT)
        }
    } else if r > 0.79 || (r - 0.66).abs() < 0.006 || (r - 0.555).abs() < 0.009 {
        gold
    } else if r > 0.55 {
        if (sector - k).abs() > 0.465 {
            gold * 0.88
        } else {
            let base = rgb(ink(SECTORS[k as usize % SECTORS.len()]));
            if r < 0.66 { base * (0.15 + (r - 0.55) * 4.) } else { base * (1.02 - 0.1 * p.y) }
        }
    } else if r > 0.51 || (r - 0.32).abs() < 0.014 || (r - 0.15).abs() < 0.03 {
        gold * (0.88 + (r * 230.).sin() * 0.22)
    } else if r < 0.12 {
        gold * (0.9 - 4. * p.y)
    } else {
        let arm = p.abs().min_element();
        let tip = Vec2::new(p.abs().max_element() - 0.39, arm).length();
        if arm < 0.018 && r < 0.39 || tip < 0.043 { gold * (1.16 - 15. * arm) } else { wood * (0.25 + 0.72 * r + 0.17 * (8. * a).cos().abs()) }
    };
    rgba(c, 1.)
}

fn chip(images: &mut Assets<Image>, color: Color) -> Handle<Image> {
    texture(images, 128, 128, |p| {
        let r = p.length();
        let stripe = (p.x.atan2(p.y) * 8.).cos() > 0.25;
        let c = if r > 0.95 || (r - 0.64).abs() < 0.026 {
            rgb(NIGHT)
        } else if (r - 0.89).abs() < 0.016 || (r - 0.70).abs() < 0.016 {
            rgb(GOLD)
        } else if r < 0.64 || stripe {
            rgb(CREAM)
        } else {
            rgb(color)
        };
        rgba(c * (1. - 0.11 * p.y), (1. - r) * 60.)
    })
}

impl Prints {
    fn make(images: &mut Assets<Image>) -> Self {
        let mut noise = 5u32;
        let felt = texture(images, 800, 450, |p| {
            noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
            let grain = ((noise >> 24) as f32 - 128.) / 2400.;
            let q = p * SIZE * 0.5;
            let d = block(q, Vec2::new(0., -54.), Vec2::new(789., 377.), 152.);
            let light = 1.18 - (p * Vec2::new(0.44, 0.55)).length_squared() + grain;
            let c = if d < -34. {
                rgb(NIGHT) * light
            } else if (d + 31.).abs() < 1.5 || d.abs() < 2.5 || (d - 11.).abs() < 1. {
                rgb(GOLD) * light
            } else if d < 0. {
                Vec3::new(66., 31., 28.) * (1. + 0.36 * (d * 0.2).sin() + grain)
            } else {
                rgb(WINE) * light * (0.78 + 0.22 * (d / 60.).min(1.))
            };
            rgba(c, 1.)
        });
        let rim = texture(images, 576, 576, |p| wheel(p, false));
        let rotor = texture(images, 576, 576, |p| wheel(p, true));
        let marble = texture(images, 48, 48, |p| {
            let r = p.length();
            let c = rgb(CREAM) * (1. - 0.35 * r * r - 0.22 * p.y) + Vec3::splat(66. * (1. - (p + 0.28).length() * 2.).max(0.));
            rgba(c, (1. - r) * 24.)
        });
        let paw = texture(images, 112, 112, |p| {
            // Два пальца согнуты вокруг фишки, один вытянут к месту ставки.
            let v = Vec2::new;
            let a = stick(p, v(-0.23, 0.03), v(-0.23, -0.72), 0.177);
            let b = stick(p, v(0.09, 0.05), v(0.09, -0.41), 0.17);
            let c = stick(p, v(0.38, 0.10), v(0.38, -0.27), 0.16);
            let d = stick(p, v(-0.21, 0.31), v(-0.6, -0.05), 0.18);
            let palm = 0.48 - (p - v(0.03, 0.18)).length();
            let wrist = block(p, v(0.12, 0.68), v(0.32, 0.22), 0.1);
            let dist = a.max(b).max(c).max(d).max(palm).max(wrist);
            let shade = if dist < 0. {
                0.11
            } else if wrist > 0. && palm < 0. {
                0.28
            } else {
                0.73 - 0.23 * p.y + 0.3 * dist
            };
            rgba(Vec3::splat(shade * 255.), (dist + 0.065) * 50.)
        });
        let chips = crate::palette::PLAYER_COLORS.into_iter().map(|color| chip(images, color)).collect();
        Self { felt, rim, rotor, marble, paw, chips }
    }
}

pub(super) fn sim_types(r: &mut crate::net::shadow::Reg) {
    // Сначала копируем в тень сукно (Piece::Board), на которое ссылается Cover.
    r.comp::<Piece>();
    r.comp_mapped::<Cover>(|cover, map| cover.canvas = map[&cover.canvas]);
}

#[derive(Component, Clone)]
pub(super) struct Cover {
    canvas: Entity,
    piles: usize,
}

#[derive(Component, Clone, Copy)]
pub(super) enum Piece {
    Board,
    Disk,
    Ball,
    Dealer(f32),
    State,
    Timer,
    TimeBar,
    Recent(usize),
    Digit(usize),
    Tile(usize),
    Tip,
    Award,
    Wallet,
    Stake,
    DenominationHelp,
    Chip(usize),
    Player(usize),
    Paw(usize),
    Pile(usize),
    Amount(usize),
}

fn at(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(x - w * 0.5),
        top: Val::Px(y - h * 0.5),
        width: Val::Px(w),
        height: Val::Px(h),
        flex_shrink: 0.,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) -> impl Bundle {
    (Node { border_radius: BorderRadius::all(Val::Px(radius)), ..at(x, y, w, h) }, BackgroundColor(color))
}

fn dynamic(piece: Piece) -> impl Bundle {
    (piece, UiTransform::IDENTITY, Visibility::Hidden)
}

fn label(p: &mut ChildSpawnerCommands, center: Vec2, w: f32, size: f32, color: Color, part: Piece) {
    p.spawn(at(center.x, center.y, w, size * 1.3)).with_child((ui::big("", size, color), dynamic(part)));
}

fn picture(img: &Handle<Image>) -> ImageNode {
    ImageNode { image_mode: NodeImageMode::Stretch, ..ImageNode::new(img.clone()) }
}

fn draw_wheel(p: &mut ChildSpawnerCommands, ink: &Prints) {
    let v = Vec2::new;
    let d = 2. * RADIUS;
    p.spawn(rect(CENTER.x, CENTER.y + 9., d + 6., d + 6., d, NIGHT.with_alpha(0.75)));
    p.spawn((at(CENTER.x, CENTER.y, d, d), picture(&ink.rim)));
    p.spawn((at(CENTER.x, CENTER.y, d * 0.8, d * 0.8), picture(&ink.rotor), dynamic(Piece::Disk))).with_children(|disk| {
        for (k, &n) in SECTORS.iter().enumerate() {
            let a = ARC * k as f32;
            let pos = Vec2::splat(RADIUS * 0.8) + v(a.sin(), -a.cos()) * RADIUS * 0.725;
            disk.spawn((at(pos.x, pos.y, 34., 31.), UiTransform::from_rotation(Rot2::radians(a)))).with_child(ui::big(number(n), 18., CREAM));
        }
    });
    p.spawn((at(CENTER.x, CENTER.y, 19., 19.), picture(&ink.marble), dynamic(Piece::Ball)));
}

fn draw_layout(p: &mut ChildSpawnerCommands) {
    for (k, (field, r)) in roulette::tiles().enumerate() {
        let c = r.center();
        let size = r.size();
        let frame = |stroke| Node { border: UiRect::all(Val::Px(stroke)), ..at(c.x, c.y, size.x, size.y) };
        let color = match field {
            Field::Number(n) => ink(n),
            _ => NIGHT.with_alpha(0.34),
        };
        p.spawn((frame(1.25), BackgroundColor(color), BorderColor::all(CREAM))).with_children(|cell| {
            if matches!(field, Field::Red | Field::Black) {
                cell.spawn((
                    Node { width: Val::Px(36.), height: Val::Px(36.), border: UiRect::all(Val::Px(2.)), ..default() },
                    BackgroundColor(if field == Field::Red { RED } else { BLACK }),
                    BorderColor::all(CREAM),
                    UiTransform { rotation: Rot2::degrees(45.), ..default() },
                ));
            } else {
                let size = if matches!(field, Field::Number(_)) { 30. } else { 22. };
                cell.spawn(ui::big(caption(field), size, CREAM));
            }
        });
        p.spawn((frame(4.), BackgroundColor(GOLD.with_alpha(0.19)), BorderColor::all(GOLD), dynamic(Piece::Tile(k))));
    }
}

fn croupier(p: &mut ChildSpawnerCommands, art: &Art, prints: &Prints) {
    let cx = 738.;
    p.spawn(rect(cx, 30., 209., 100., 45., BLACK));
    for side in [-1., 1.] {
        p.spawn((rect(cx + 117. * side, 33., 57., 103., 23., BLACK), UiTransform::from_rotation(Rot2::degrees(-side * 23.))));
        p.spawn((rect(cx + 136. * side, 78., 54., 21., 7., CREAM), UiTransform::from_rotation(Rot2::degrees(-side * 23.))));
        p.spawn((at(cx + 139. * side, 109., 74., 74.), picture(&prints.paw).with_color(CREAM), dynamic(Piece::Dealer(side))));
    }
    p.spawn((Node { border_radius: BorderRadius::MAX, border: UiRect::all(Val::Px(3.)), ..at(cx, 59., 112., 112.) }, BorderColor::all(GOLD), art.face(0)));
    p.spawn(rect(cx, 13., 77., 29., 6., NIGHT));
    p.spawn(rect(cx, 22., 77., 9., 1., WINE));
    p.spawn(rect(cx, 29., 104., 8., 4., NIGHT));
    for side in [-1., 1.] {
        p.spawn((rect(cx + 12. * side, 112., 20., 21., 5., RED), UiTransform::from_rotation(Rot2::degrees(-side * 25.))));
    }
    p.spawn(rect(cx, 112., 13., 13., 7., GOLD));
}

fn controls(p: &mut ChildSpawnerCommands, me: usize, prints: &Prints) {
    let v = Vec2::new;
    p.spawn(rect(800., 837., 1600., 126., 0., NIGHT));
    p.spawn(rect(800., 776., 1600., 3., 0., GOLD));
    for (x, label) in [(137., "КОШЕЛЁК"), (342., "НА СТОЛЕ")] {
        p.spawn(at(x, 805., 385., 24.)).with_child(ui::text(label, 17., GOLD));
    }
    p.spawn(at(655., 805., 385., 24.)).with_child((ui::text("", 17., GOLD), dynamic(Piece::DenominationHelp)));
    label(p, v(137., 848.), 215., 36., CREAM, Piece::Wallet);
    label(p, v(342., 848.), 176., 36., CREAM, Piece::Stake);
    for x in [247., 438., 868.] {
        p.spawn(rect(x, 838., 2., 73., 1., GOLD.with_alpha(0.42)));
    }
    for (k, n) in DENOMS.into_iter().enumerate() {
        let x = 655. + (k as f32 - 2.) * 72.;
        p.spawn((at(x, 856., 52., 52.), picture(&prints.chips[me]), dynamic(Piece::Chip(k)))).with_child(ui::big(n.to_string(), 18., NIGHT));
    }
    for (x, ctl, name) in [(1002., Ctl::Paw, "Поставить"), (1240., Ctl::Aim, "Вернуть"), (1456., Ctl::Take, "Встать")] {
        p.spawn(Node { column_gap: Val::Px(14.), ..at(x, 837., 226., 53.) }).with_children(|c| {
            c.spawn(cue_big(Press::Do(ctl), 1.08));
            c.spawn(ui::text(name, 23., CREAM));
        });
    }
}

fn chair(i: usize, n: usize) -> Vec2 {
    Vec2::new(800. + (i as f32 - (n as f32 - 1.) * 0.5) * 155., 712.)
}

fn layout(commands: &mut Commands, roster: &Roster, me: usize, art: &Art, prints: &Prints, badge: &Handle<Image>) {
    let v = Vec2::new;
    let canvas = commands
        .spawn((Node { width: Val::Px(SIZE.x), height: Val::Px(SIZE.y), flex_shrink: 0., ..default() }, picture(&prints.felt), dynamic(Piece::Board)))
        .with_children(|p| {
            draw_wheel(p, prints);
            draw_layout(p);
            croupier(p, art, prints);
            p.spawn((at(173., 72., 72., 72.), picture(badge)));
            p.spawn(at(365., 71., 315., 55.)).with_child(ui::hud_title("Семь вёрст", 38., GOLD));

            p.spawn(at(1040., 72., 172., 26.)).with_child(ui::text("ПОСЛЕДНИЕ", 17., CREAM));
            for k in 0..7 {
                let x = 1150. + k as f32 * 53.;
                p.spawn(rect(x, 72., 45., 45., 23., NIGHT.with_alpha(0.42)));
                p.spawn((
                    Node { border_radius: BorderRadius::MAX, border: UiRect::all(Val::Px(1.8)), ..at(x, 72., 45., 45.) },
                    BorderColor::all(if k == 0 { GOLD } else { CREAM }),
                    BackgroundColor(NIGHT),
                    dynamic(Piece::Recent(k)),
                ))
                .with_child((ui::big("", 22., CREAM), dynamic(Piece::Digit(k))));
            }
            label(p, v(917., 168.), 514., 26., CREAM, Piece::State);
            p.spawn(rect(1309., 167., 255., 11., 6., NIGHT));
            p.spawn((rect(1309., 167., 255., 11., 6., GOLD), dynamic(Piece::TimeBar)));
            label(p, v(1471., 168.), 92., 32., GOLD, Piece::Timer);
            label(p, v(1080., 654.), 855., 26., CREAM, Piece::Tip);
            p.spawn((
                Node { border: UiRect::all(Val::Px(4.)), border_radius: BorderRadius::MAX, ..at(CENTER.x, CENTER.y, 150., 150.) },
                BorderColor::all(GOLD),
                BackgroundColor(NIGHT),
                dynamic(Piece::Award),
            ))
            .with_child((ui::big("", 60., CREAM), dynamic(Piece::Digit(7))));

            // Своё место отмечено портретом и стопкой с тем же ободком, что у фишки в лапе.
            for i in roster.ids() {
                let at_rail = chair(i, roster.len());
                p.spawn((at(at_rail.x, at_rail.y, 132., 62.), dynamic(Piece::Player(i)))).with_children(|c| {
                    c.spawn((at(28., 32., 60., 60.), art.face(roster.players[i].character)));
                    for j in 0..3 {
                        c.spawn((at(88., 41. - j as f32 * 6., 43., 43.), picture(&prints.chips[i])));
                    }
                    c.spawn((at(113., 41., 47., 47.), picture(&prints.paw).with_color(roster.players[i].color), UiTransform::from_rotation(Rot2::degrees(-22.))));
                });
            }
            controls(p, me, prints);
            for i in roster.ids() {
                let mine = i == me;
                let color = roster.players[i].color.with_alpha(if mine { 1. } else { 0.62 });
                p.spawn((at(0., 0., 1., 1.), dynamic(Piece::Paw(i)), ZIndex(if mine { 5 } else { 4 }))).with_children(|c| {
                    c.spawn((at(17., 31., 67., 67.), picture(&prints.paw).with_color(color), UiTransform::from_rotation(Rot2::degrees(-17.))));
                    c.spawn((Node { border: UiRect::all(Val::Px(2.)), border_radius: BorderRadius::MAX, ..at(0., 0., 13., 13.) }, BorderColor::all(NIGHT), BackgroundColor(color)));
                });
            }
        })
        .id();
    let backdrop = Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.),
        height: Val::Percent(100.),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        overflow: Overflow::clip(),
        ..default()
    };
    commands.spawn((Cover { canvas, piles: 0 }, backdrop, ZIndex(3), BackgroundColor(NIGHT), DespawnOnExit(G))).add_child(canvas);
}

/// Дребезг шарика замедляется по мере вращения. В зале его слышно и стоя рядом со столом.
#[derive(Default)]
pub(super) struct Sounds {
    previous: Phase,
    pile: u32,
    denom: usize,
    refused: bool,
}

impl Sounds {
    fn listen(&mut self, run: &Run, me: usize, sfx: &mut MessageWriter<SfxAt>) {
        let t = &run.table;
        if self.previous == Phase::Ready && t.phase == Phase::Ready && !t.seated(me) {
            return;
        }
        let yard = hall::Yard::finish(&run.road);
        let gain = if t.seated(me) { 1. } else { (1. - yard.local(run.spot(me)).distance(hall::TABLE) / 15.).max(0.) };
        let mut play = |s, pan, k| {
            if gain > 0.01 {
                sfx.write(SfxAt { s, pan, gain: gain * k });
            }
        };
        let pile: u32 = run.crew.iter().enumerate().map(|(i, _)| t.stake(i)).sum();
        if pile != self.pile && matches!(t.phase, Phase::Open(_)) {
            play(if pile > self.pile { Sfx::Coin } else { Sfx::Click }, 0.35, 0.52);
        }
        if self.denom != t.denomination(me) && t.seated(me) {
            play(Sfx::Click, 0., 0.4);
        }
        if t.refused(me) && !self.refused {
            play(Sfx::Slip, 0., 0.5);
        }
        match (self.previous, t.phase) {
            (Phase::Open(a), Phase::Open(b)) if b < 4. && b.ceil() < a.ceil() => play(Sfx::Beep, 0., 0.32),
            (Phase::Open(_), Phase::Spin(..)) => play(Sfx::Bell, -0.4, 0.62),
            (Phase::Spin(a, _), Phase::Spin(b, _)) if (a * a * 1.4).floor() != (b * b * 1.4).floor() => {
                play(Sfx::Click, -0.45 + 0.18 * t.wheel().1.sin(), 0.34);
            }
            (Phase::Spin(..), Phase::Result(_)) => {
                play(Sfx::Bell, -0.36, 0.63);
                if t.payout(me) > 0 {
                    play(Sfx::Cap, 0., 0.86);
                }
            }
            _ => {}
        }
        *self = Self { previous: t.phase, pile, denom: t.denomination(me), refused: t.refused(me) };
    }
}

fn tip(t: &Table, me: usize, aim: Vec2) -> String {
    if let Phase::Result(_) = t.phase {
        let n = t.result().unwrap_or_default();
        let color = match n {
            0 | 37 => "Зелёное",
            _ if roulette::red(n) => "Красное",
            _ => "Чёрное",
        };
        let result = format!("{}   ·   {color}", number(n));
        return if t.stake(me) > 0 { format!("{result}   ·   Выплата  {}", t.payout(me)) } else { result };
    }
    if !t.accepting() {
        return String::new();
    }
    if t.refused(me) {
        return "Не хватает монет".to_owned();
    }
    if let Some(k) = roulette::hit(aim) {
        let field = roulette::tile(k).0;
        let value = DENOMS[t.denomination(me)];
        let name = if let Field::Column(n) = field { format!("Колонка {}", n + 1) } else { caption(field) };
        return format!("{name}    ·    {} × {} = {}", value, field.multiplier(), value * field.multiplier());
    }
    "Число ×36    ·    Дюжина и колонка ×3    ·    Остальные ×2".to_owned()
}

fn translate(p: Vec2) -> Val2 {
    Val2::px(p.x, p.y)
}

// Стопок столько, сколько реально поставлено. Даже если все восемь заняли одно число,
// видны все восемь ободков. Пул нужен только до выхода из вида стола.
fn show_piles(commands: &mut Commands, cover: &mut Cover, t: &Table, players: usize) -> Vec<(usize, Vec2, f32, u32)> {
    let mut stacks: Vec<_> = t.piles().collect();
    stacks.sort_by_key(|p| p.1);
    if stacks.len() > cover.piles {
        commands.entity(cover.canvas).with_children(|p| {
            for k in cover.piles..stacks.len() {
                p.spawn((at(0., 0., 33., 33.), ImageNode::default(), dynamic(Piece::Pile(k)), ZIndex(1)));
                p.spawn((at(0., 0., 48., 29.), ZIndex(2))).with_child((ui::big("", 13., NIGHT), dynamic(Piece::Amount(k))));
            }
        });
        cover.piles = stacks.len();
    }
    let mut pieces = Vec::with_capacity(stacks.len());
    for group in stacks.chunk_by(|a, b| a.1 == b.1) {
        let n = group.len();
        for (j, &(i, k, value)) in group.iter().enumerate() {
            let (field, rect) = roulette::tile(k);
            let a = j as f32 * TAU / n as f32;
            let (offset, size) = if matches!(field, Field::Dozen(_)) {
                // В центре оставляем свободным весь диапазон чисел. По бокам помещаются две группы по четыре стопки.
                let side = if j % 2 == 0 { 1. } else { -1. };
                let count = (n + 1 - j % 2) / 2;
                let x = if count == 1 { 80. } else { 64. + 32. * ((j / 2) % 2) as f32 };
                let y = if count <= 2 { 0. } else { -15. + 30. * (j / 4) as f32 };
                (Vec2::new(x * side, y), if count == 1 { 1. } else { 0.82 })
            } else if n == 1 {
                (Vec2::new(12., 17.), 1.)
            } else if n == 2 {
                (Vec2::new(a.cos() * 13., 17.), 0.84)
            } else {
                (Vec2::new(a.cos() * 19., a.sin() * 25.), if n > 5 { 0.52 } else { 0.68 })
            };
            let mut at = rect.center() + offset;
            let mut scale = size;
            if t.tap(i) > 0. && roulette::hit(t.cursor(i)) == Some(k) {
                let lift = smooth(t.tap(i));
                at.y -= 17. * lift;
                scale *= 1. + 0.36 * lift;
            }
            if let Phase::Result(left) = t.phase
                && let Some(result) = t.result()
            {
                // Выигравшие стопки едут к своим хозяевам, остальные крупье сгребает в банк.
                let win = field.wins(result);
                let progress = smooth((1.75 - left - 0.05 * i as f32) / 0.85);
                let to = if win { chair(i, players) } else { Vec2::new(738., 110.) };
                at = at.lerp(to, progress);
                scale *= (1. - progress).max(0.001);
            }
            pieces.push((i, at, scale, value));
        }
    }
    pieces
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn show(
    mut commands: Commands,
    run: Res<Run>,
    roster: Res<Roster>,
    art: Res<Art>,
    sight: Res<Sight>,
    ui_scale: Res<UiScale>,
    device: Res<ui::Device>,
    state: Res<State<AppState>>,
    cams: Query<&Camera, With<Camera2d>>,
    mut images: ResMut<Assets<Image>>,
    mut cache: Local<Option<Prints>>,
    mut sound: Local<Sounds>,
    mut sfx: MessageWriter<SfxAt>,
    mut roots: Query<(Entity, &mut Cover)>,
    mut pieces: Query<(&Piece, &mut Visibility, &mut UiTransform, Option<&mut Text>, Option<&mut BackgroundColor>, Option<&mut ImageNode>)>,
) {
    let t = &run.table;
    let me = sight.who;
    sound.listen(&run, me, &mut sfx);
    if !t.seated(me) || run.end.over() || *state.get() != AppState::MiniGame {
        for (e, _) in &mut roots {
            commands.entity(e).despawn();
        }
        return;
    }
    let Some(viewport) = cams.single().ok().and_then(|c| c.logical_viewport_size()) else { return };
    let prints = cache.get_or_insert_with(|| Prints::make(&mut images));
    let Ok((_, mut cover)) = roots.single_mut() else {
        layout(&mut commands, &roster, me, &art, prints, &sight.pics.brand);
        return;
    };
    let piles = show_piles(&mut commands, &mut cover, t, roster.len());
    let aim = if roster.me() == Some(me) { sight.bet_aim } else { t.cursor(me) };
    let hover = roulette::hit(aim).filter(|_| t.accepting());
    let (angle, ball, radius) = t.wheel();
    let (state, secs, duration) = match t.phase {
        Phase::Ready if t.closed => ("К выезду", 0., BETTING),
        Phase::Ready => ("Делайте ставки", BETTING, BETTING),
        Phase::Open(left) => ("Принимаю ставки", left, BETTING),
        Phase::Spin(left, _) => ("Ставок больше нет", left, SPIN),
        Phase::Result(left) => ("Итог круга", left, REVEAL),
    };
    let outcome = t.result().filter(|_| matches!(t.phase, Phase::Result(_)));
    let time = run.t;
    for (piece, mut visibility, mut transform, text, bg, img) in &mut pieces {
        let mut tf = UiTransform::IDENTITY;
        let mut show = true;
        let mut content = None;
        match *piece {
            Piece::Board => tf.scale = Vec2::splat((viewport / SIZE).min_element() / ui_scale.0.max(0.01)),
            Piece::Disk => tf.rotation = Rot2::radians(angle),
            Piece::Ball => tf.translation = translate(Vec2::new(ball.sin(), -ball.cos()) * radius * RADIUS),
            Piece::Dealer(side) => {
                let toss = if let Phase::Spin(left, _) = t.phase { ((SPIN - left) * 4.).min(PI).sin() } else { 0. };
                tf.rotation = Rot2::radians(PI + side * (0.32 + 0.08 * (time * 3.).sin() + toss * 0.6));
                tf.translation = Val2::px(-18. * toss, 7. * toss + 2. * (time * 3. + side).cos());
            }
            Piece::State => content = Some(state.to_owned()),
            Piece::Timer => content = Some(format!("{} с", secs.ceil() as u32)),
            Piece::TimeBar => {
                let f = (secs / duration).clamp(0., 1.);
                tf.scale.x = f.max(0.001);
                tf.translation = Val2::px(-127.5 * (1. - f), 0.);
                if let Some(mut bg) = bg {
                    bg.set_if_neq(BackgroundColor(if secs < 4. { ui::T_RED } else { GOLD }));
                }
            }
            Piece::Award => {
                show = outcome.is_some();
                if let Some(n) = outcome
                    && let Some(mut bg) = bg
                {
                    bg.set_if_neq(BackgroundColor(ink(n)));
                }
                if let Phase::Result(left) = t.phase {
                    tf.scale = Vec2::splat(1. + (left - (REVEAL - 0.25)).max(0.));
                }
            }
            Piece::Recent(k) | Piece::Digit(k) => {
                let n = if k == 7 { outcome } else { t.history.get(k).copied() };
                show = n.is_some();
                if let Some(n) = n {
                    if let Some(mut bg) = bg {
                        bg.set_if_neq(BackgroundColor(ink(n)));
                    }
                    content = Some(number(n));
                }
            }
            Piece::Tile(k) => {
                show = hover == Some(k) || outcome.is_some_and(|n| roulette::tile(k).0.wins(n));
                if let Some(mut bg) = bg
                    && show
                {
                    let opacity = if k < 38 && outcome.is_some() { 0.48 } else { 0.19 };
                    bg.set_if_neq(BackgroundColor(GOLD.with_alpha(opacity + 0.08 * (time * 8.).sin())));
                }
            }
            Piece::Tip => content = Some(tip(t, me, aim)),
            Piece::Wallet => {
                if t.refused(me) {
                    tf.translation = Val2::px(3. * (time * 48.).cos(), 0.);
                }
                content = Some(run.crew[me].coins.to_string());
            }
            Piece::Stake => content = Some(t.stake(me).to_string()),
            Piece::DenominationHelp => {
                content = Some(
                    match *device {
                        ui::Device::Pad => "ФИШКА   ·   КРЕСТОВИНА ↑↓",
                        ui::Device::Keys => "ФИШКА   ·   КОЛЕСО МЫШИ",
                    }
                    .to_owned(),
                )
            }
            Piece::Chip(k) => {
                if t.denomination(me) == k {
                    tf.scale = Vec2::splat(1.28);
                    tf.translation = Val2::px(0., -5.);
                }
            }
            Piece::Player(i) => show = t.seated(i) || t.stake(i) > 0,
            Piece::Paw(i) => {
                show = t.seated(i);
                let pos = if i == me { aim } else { t.cursor(i) };
                tf.translation = translate((pos + 1.) * SIZE * 0.5);
                tf.scale = Vec2::splat((if i == me { 1. } else { 0.73 }) - 0.13 * t.tap(i));
            }
            Piece::Pile(k) | Piece::Amount(k) => {
                if let Some(&(i, p, size, value)) = piles.get(k) {
                    tf.translation = translate(p);
                    tf.scale = Vec2::splat(size);
                    if let Some(mut img) = img {
                        if img.image != prints.chips[i] {
                            *img = picture(&prints.chips[i]);
                        }
                    } else {
                        content = Some(value.to_string());
                        if value > 99 {
                            tf.scale *= if value > 999 { 0.6 } else { 0.78 };
                        }
                    }
                } else {
                    show = false;
                }
            }
        }
        visibility.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
        transform.set_if_neq(tf);
        if let (Some(mut text), Some(value)) = (text, content)
            && text.0 != value
        {
            text.0 = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn eight_players_see_all_stacks_and_leaving_only_removes_the_overlay() {
        let mut run = Run::new(47, &[true; 8], &mut GameRng(rand::rngs::StdRng::seed_from_u64(21)));
        run.stage("roulette");
        let roster = Roster {
            players: (0..8)
                .map(|i| PlayerInfo {
                    name: i.to_string(),
                    character: i,
                    hat: 0,
                    is_bot: false,
                    caps: 0,
                    mess: 0,
                    color: crate::palette::player_color(i),
                    slot: Some(i as u8),
                    you: i == 0,
                })
                .collect(),
        };
        let mut images = Assets::default();
        let mut loader = ArtLoader::new(&images);
        let art = crate::art::build_art(&mut images, &mut default(), &mut loader);
        let mut app = App::new();
        app.insert_resource(run)
            .insert_resource(art)
            .insert_resource(roster)
            .insert_resource(images)
            .insert_resource(UiScale(1.))
            .init_resource::<ui::Device>()
            .insert_resource(State::new(AppState::MiniGame))
            .init_resource::<Sight>()
            .add_message::<SfxAt>()
            .add_systems(Update, show);
        let mut camera = Camera::default();
        camera.computed.target_info = Some(bevy::camera::RenderTargetInfo { physical_size: UVec2::new(1280, 720), scale_factor: 1. });
        app.world_mut().spawn((Camera2d, camera));
        // Сукно, затем стопки, затем их положения.
        for _ in 0..3 {
            app.update();
        }
        let world = app.world_mut();
        let mut pieces = world.query::<(&Piece, &Visibility, &UiTransform)>();
        let seen: Vec<_> = pieces.iter(world).filter(|(_, v, _)| **v != Visibility::Hidden).collect();
        assert_eq!(seen.iter().filter(|(part, ..)| matches!(part, Piece::Paw(_))).count(), 8);
        assert_eq!(seen.iter().filter(|(part, ..)| matches!(part, Piece::Pile(_))).count(), 24);
        let (_, _, board) = seen.iter().find(|(part, ..)| matches!(part, Piece::Board)).unwrap();
        assert_eq!(board.scale, Vec2::splat(0.8));
        world.resource_mut::<Run>().table.leave(0);
        app.update();
        assert_eq!(pieces.iter(app.world()).count(), 0);
        let run = app.world().resource::<Run>();
        assert!(run.table.busy());
        assert_eq!((run.crew[0].coins, run.table.stake(0)), (60, 40));
    }
}
