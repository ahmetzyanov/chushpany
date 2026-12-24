//! Графика. Рисованная (docs/design → assets/art, встроена в бинарник): чушпаны, реквизит, фоны, афиши,
//! пиктограммы — грузится в фоне (`ArtLoader`). Пиксельные спрайты из текстовых сеток остались для мелочей мини-игр.
use std::collections::{HashMap, HashSet, VecDeque};

use bevy::asset::{AssetHandleProvider, RenderAssetUsages};
use bevy::image::{Image, ImageSampler};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;

pub use crate::art_data::{CHARACTERS, HATS};

/// Собирает картинку из сетки символов. '.' и ' ' прозрачные, 'k' без палитры = контур.
pub fn grid_image(grid: &[&str], pal: &[(char, [u8; 3])]) -> Image {
    let h = grid.len().max(1);
    let w = grid.iter().map(|r| r.chars().count()).max().unwrap_or(1).max(1);
    let mut data = vec![0u8; w * h * 4];
    for (y, row) in grid.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if ch == '.' || ch == ' ' {
                continue;
            }
            let rgb = pal
                .iter()
                .find(|(c, _)| *c == ch)
                .map(|(_, rgb)| *rgb)
                .unwrap_or([0x1e, 0x1a, 0x22]);
            let i = (y * w + x) * 4;
            data[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    rgba_image(w as u32, h as u32, data)
}

/// Картинка из RGBA-байтов (sRGB).
pub fn rgba_image(w: u32, h: u32, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}

/// Удобная обёртка: сетка → хэндл.
pub fn make(images: &mut Assets<Image>, grid: &[&str], pal: &[(char, [u8; 3])]) -> Handle<Image> {
    images.add(grid_image(grid, pal))
}

/// Все общие спрайты игры.
#[derive(Resource, Clone)]
pub struct Art {
    /// Атласы чушпанов 4×3 (кадры — `frame`), в порядке `CHARACTERS`.
    pub cast: Vec<Handle<Image>>,
    /// Сетка контуров своего чушпана и его вещей (`ArtLoader::outline`, `ArtLoader::prop_outline`):
    /// ячейка 120 px (лист вдвое мельче) плюс запас `OUTLINE_PAD` со всех сторон.
    pub outline_grid: Handle<TextureAtlasLayout>,
    /// Сетка 4×3 ячеек 240 px: атласы чушпанов и листы реквизита.
    pub grid: Handle<TextureAtlasLayout>,
    /// Листы реквизита в порядке `Sheet`.
    pub props: Vec<Handle<Image>>,
    /// Портреты 3×2 (два листа по шесть, порядок `CHARACTERS`).
    pub portraits: [Handle<Image>; 2],
    pub portrait_grid: Handle<TextureAtlasLayout>,
    /// Товары ларька 4×5 в порядке `ShopItem`.
    pub goods: Handle<Image>,
    pub goods_grid: Handle<TextureAtlasLayout>,
    /// Метки товаров у цели, 4×5.
    pub badges: Handle<Image>,
    pub badges_grid: Handle<TextureAtlasLayout>,
    /// Пиктограммы `ui::Icon`: белые красятся цветом узла, цветные — как есть.
    pub icons: Handle<Image>,
    pub icons_grid: Handle<TextureAtlasLayout>,
    /// Афиши по `GameInfo.key`.
    pub posters: HashMap<&'static str, Handle<Image>>,
    pub garages: Handle<Image>,
    pub sedan: Handle<Image>,
    pub rope: Handle<Image>,
    pub hill: Handle<Image>,
    pub goal: Handle<Image>,
    pub ticket: Handle<Image>,
    /// Билет «3D» на углу афиши.
    pub ticket3d: Handle<Image>,
    /// Плакаты выбора вида: от третьего лица, от первого.
    pub views: [Handle<Image>; 2],
    pub wordmark: Handle<Image>,
    /// Мазок кисти (белый) под выбранной строкой и главной кнопкой.
    pub brush: Handle<Image>,
    /// Обрывок бумаги под подсказкой в подвале.
    pub scrap: Handle<Image>,
    pub panel: Handle<Image>,
    /// Мягкая тень под ногами и кольцо игрока (белое, красится цветом игрока).
    pub soft_shadow: Handle<Image>,
    pub ring_hd: Handle<Image>,
    /// Стволы сбоку для интерфейса, по строке на каждый: `Art::gun`.
    pub guns: Handle<Image>,
    /// «z» над спящим чушпаном.
    pub zzz: Handle<Image>,
}

pub const K: [u8; 3] = [0x1e, 0x1a, 0x22];

pub fn build_art(images: &mut Assets<Image>, layouts: &mut Assets<TextureAtlasLayout>, ld: &mut ArtLoader) -> Art {
    let wordmark = ld.load("wordmark.webp", true);
    let grid = layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(240), 4, 3, None, None));
    let cast: Vec<_> = CHARACTERS.iter().map(|c| ld.load(&format!("cast/{}.webp", c.key), true)).collect();
    let outline_grid = layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(OUTLINE_PADDED as u32), 4, 3, None, None));
    let props: Vec<_> = Sheet::ALL.iter().map(|s| ld.load(&format!("props/{}.webp", s.file()), true)).collect();
    // из них потом собирается контур своего чушпана вместе с шапкой
    for h in cast.iter().chain(&props) {
        ld.alpha.insert(h.id(), None);
    }
    let portraits = [ld.load("portraits0.webp", true), ld.load("portraits1.webp", true)];
    let portrait_grid = layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(384), 3, 2, None, None));
    let goods = ld.load("goods.webp", true);
    let goods_grid = layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(360), 4, 5, None, None));
    let badges = ld.load("badges.webp", true);
    let badges_grid = layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(96), 4, 5, None, None));
    let icons = ld.load("icons.webp", true);
    let icons_grid = layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(96), 8, 5, None, None));
    let mut posters = HashMap::new();
    for g in crate::minigames::Game::ALL {
        let key = g.info().key;
        posters.insert(key, ld.load(&format!("posters/{key}.webp"), true));
    }
    let brush = ld.load("brush.webp", false);
    let soft_shadow = images.add(soft_ellipse(64, 24, false));
    let ring_hd = images.add(soft_ellipse(128, 44, true));

    let zzz = make(
        images,
        &["kkkkkkkkkkk", "kwwwwwwwwwk", "kkkkkkkwwkk", ".....kwwkk.", "....kwwkk..", "...kwwkk...", "..kwwkk....", ".kwwkkkkkkk", "kwwwwwwwwwk", "kkkkkkkkkkk"],
        &[('k', [0x09, 0x14, 0x16]), ('w', [0xff, 0xea, 0xc0])],
    );
    let art = Art {
        cast,
        outline_grid,
        grid,
        props,
        portraits,
        portrait_grid,
        goods,
        goods_grid,
        badges,
        badges_grid,
        icons,
        icons_grid,
        posters,
        garages: ld.load("garages.webp", true),
        sedan: ld.load("sedan.webp", true),
        rope: ld.load("rope.webp", true),
        hill: ld.load("hill.webp", true),
        goal: ld.load("goal.webp", true),
        ticket: ld.load("ticket.webp", true),
        ticket3d: ld.load("ticket3d.webp", true),
        views: VIEWS.map(|f| ld.load(f, true)),
        wordmark,
        brush,
        scrap: ld.load("scrap.webp", true),
        guns: ld.load("guns.webp", true),
        panel: ld.load("panel.webp", true),
        soft_shadow,
        ring_hd,
        zzz,
    };
    // это видно только в мини-играх, а до них подвал и голосование: качаем первым, но меню не ждёт
    for path in ["props/actors2.webp", "props/garden.webp", "props/rigging.webp", "garages.webp", "sedan.webp", "hill.webp"] {
        ld.later(path);
    }
    // до голосования, ларька и пьедестала ещё минута: меню их не ждёт (5 МБ из 13)
    for g in crate::minigames::Game::ALL {
        ld.later(&format!("posters/{}.webp", g.info().key));
    }
    for path in ["goods.webp", "maps/roof.webp", "ticket3d.webp", "guns.webp"].into_iter().chain(VIEWS) {
        ld.later(path);
    }
    for path in MENU_ART {
        ld.first(path);
    }
    art
}

/// Где ствол на `Art::guns`; у пистолета поля по бокам срезаны.
pub fn gun_rect(gun: crate::common::Weapon) -> Rect {
    let (x, y) = (if gun == crate::common::Weapon::Pistol { 112.0 } else { 0.0 }, gun as usize as f32 * 192.0);
    Rect::new(x, y, 512.0 - x, y + 192.0)
}

/// Плакаты выбора вида, в порядке `Art::views`.
pub const VIEWS: [&str; 2] = ["views/third.webp", "views/first.webp"];

/// Всё, что рисует само меню (с «Как играть» и настройками).
const MENU_ART: [&str; 5] = ["panel.webp", "icons.webp", "brush.webp", "wordmark.webp", "maps/cover.webp"];

/// Овал с мягким краем (тень) или кольцо (метка игрока), белый — цвет задаёт спрайт.
fn soft_ellipse(w: u32, h: u32, ring: bool) -> Image {
    let mut data = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = ((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, (y as f32 + 0.5) / h as f32 * 2.0 - 1.0);
            let r = (dx * dx + dy * dy).sqrt();
            // ширина пикселя в долях радиуса — сглаживание края
            let px = 2.0 / h as f32;
            let a = if ring {
                // толщина кольца ~ 0.16 радиуса
                (1.0 - ((r - 0.84).abs() - 0.08).max(0.0) / px).clamp(0.0, 1.0)
            } else {
                (1.0 - r).clamp(0.0, 1.0).powf(0.7)
            };
            let i = ((y * w + x) * 4) as usize;
            data[i..i + 4].copy_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    let mut img = rgba_image(w, h, data);
    img.sampler = ImageSampler::linear();
    img
}

// ---------------------------------------------------------------- рисованная графика

mod files {
    include!(concat!(env!("OUT_DIR"), "/art_files.rs"));
}

/// Байты файла из assets/art (в браузере их нет: там картинки качаются, см. `web`).
#[cfg(not(target_arch = "wasm32"))]
pub fn file(path: &str) -> &'static [u8] {
    files::FILES.iter().find(|(p, _)| *p == path).map(|(_, b)| *b).unwrap_or_else(|| panic!("нет файла assets/art/{path}"))
}

/// Листы реквизита props/*.webp: 4×3 ячейки, предмет в центре ячейки (состав — docs/design/ART.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Wardrobe,
    Street,
    Actors2,
    Field,
    Garden,
    Teams,
    Rigging,
    Signals,
    Traces,
    Fx,
    Hats,
}

impl Sheet {
    pub const ALL: [Sheet; 11] = [Sheet::Wardrobe, Sheet::Street, Sheet::Actors2, Sheet::Field, Sheet::Garden, Sheet::Teams, Sheet::Rigging, Sheet::Signals, Sheet::Traces, Sheet::Fx, Sheet::Hats];
    fn file(self) -> &'static str {
        match self {
            Sheet::Wardrobe => "wardrobe",
            Sheet::Street => "street",
            Sheet::Actors2 => "actors2",
            Sheet::Field => "field",
            Sheet::Garden => "garden",
            Sheet::Teams => "teams",
            Sheet::Rigging => "rigging",
            Sheet::Signals => "signals",
            Sheet::Traces => "traces",
            Sheet::Fx => "fx",
            Sheet::Hats => "hats",
        }
    }
}

/// Кадры атласа чушпана: индекс = 4 × ряд + столбец.
pub mod frame {
    pub const IDLE: usize = 0;
    pub const CARRY: usize = 1;
    pub const TRIP: usize = 2;
    pub const DOWN: usize = 3;
    /// Шесть кадров бега подряд: RUN..RUN + 6.
    pub const RUN: usize = 4;
    pub const WIN: usize = 10;
    pub const SLEEP: usize = 11;
}

/// Ячейка атласа чушпана в мире (единицы 320×180). Фигура в ней ~19 единиц ростом.
pub const CELL: f32 = 22.0;
/// Точка ног в ячейке 320 px — (160, 307); якорь спрайта от центра, y вверх.
pub const FOOT: Anchor = Anchor(Vec2::new(0.0, 0.5 - 307.0 / 320.0));

/// Опоры рук в Carry и посадка на каждом кадре. В процентах ячейки от левого верха:
/// центр края шапки (x, y), наклон по часовой в градусах и ширина головы.
struct Costume {
    hands: [(f32, f32); 2],
    head: [(u8, u8, i16, u8); 12],
}

#[rustfmt::skip]
const COSTUMES: [Costume; 12] = [
    Costume { hands: [(30.0, 17.0), (78.0, 17.0)], head: [(49, 24, 5, 46), (53, 25, 4, 43), (39, 27, -25, 42), (21, 57, -54, 42), (59, 31, 7, 42), (60, 30, 7, 42), (59, 30, 7, 42), (59, 31, 7, 42), (60, 31, 7, 42), (59, 29, 6, 42), (41, 23, -13, 43), (65, 62, 25, 43)] }, // enot
    Costume { hands: [(22.0, 13.0), (77.0, 13.0)], head: [(57, 15, 6, 34), (47, 22, 5, 32), (33, 28, -30, 31), (17, 53, -53, 32), (65, 31, 7, 33), (63, 34, 7, 33), (65, 31, 7, 33), (64, 33, 7, 33), (61, 32, 7, 33), (64, 30, 7, 33), (40, 22, -14, 34), (64, 45, 21, 36)] }, // golub
    Costume { hands: [(30.0, 14.0), (76.0, 14.0)], head: [(53, 27, 7, 34), (52, 29, 6, 32), (42, 29, -31, 33), (29, 53, -55, 31), (60, 34, 14, 32), (60, 35, 14, 32), (60, 34, 14, 32), (60, 35, 14, 32), (60, 34, 14, 32), (60, 35, 14, 32), (44, 25, -18, 32), (58, 58, 17, 32)] }, // krysa
    Costume { hands: [(30.0, 15.0), (75.0, 18.0)], head: [(40, 21, 10, 41), (45, 24, 6, 38), (29, 26, -11, 39), (22, 54, -35, 39), (51, 31, 8, 38), (49, 31, 8, 38), (51, 30, 8, 38), (50, 29, 8, 38), (50, 30, 8, 38), (51, 31, 8, 38), (36, 24, -15, 38), (56, 47, 24, 40)] }, // vorona
    Costume { hands: [(28.0, 22.0), (75.0, 22.0)], head: [(55, 23, 3, 36), (51, 35, 2, 33), (34, 34, -21, 35), (23, 53, -24, 32), (60, 34, 4, 33), (60, 37, 5, 33), (61, 34, 4, 33), (60, 34, 4, 33), (59, 35, 4, 33), (61, 31, 4, 33), (45, 30, -15, 35), (65, 56, 10, 34)] }, // zhaba
    Costume { hands: [(30.0, 16.0), (78.0, 17.0)], head: [(55, 25, 10, 37), (52, 27, 7, 34), (37, 33, -24, 35), (20, 61, -62, 33), (59, 31, 12, 34), (60, 32, 12, 34), (59, 31, 12, 34), (59, 30, 12, 34), (60, 30, 12, 34), (60, 29, 12, 34), (42, 22, -21, 35), (61, 63, 22, 35)] }, // opossum
    Costume { hands: [(30.0, 14.0), (69.0, 14.0)], head: [(48, 23, 0, 29), (45, 29, 0, 28), (33, 33, -19, 29), (20, 60, -32, 27), (54, 31, 4, 29), (53, 32, 4, 29), (53, 30, 4, 29), (53, 31, 4, 29), (52, 30, 4, 29), (52, 25, 4, 29), (33, 23, -16, 29), (61, 54, 20, 32)] }, // chayka
    Costume { hands: [(35.0, 32.0), (68.0, 31.0)], head: [(55, 41, 9, 31), (51, 37, 2, 30), (40, 40, -18, 30), (31, 55, -35, 28), (63, 46, 13, 28), (63, 43, 13, 28), (63, 43, 13, 28), (63, 45, 13, 28), (63, 44, 13, 28), (63, 43, 13, 28), (49, 35, -15, 29), (50, 76, 180, 31)] }, // mysh
    Costume { hands: [(37.0, 33.0), (77.0, 32.0)], head: [(53, 25, 8, 36), (52, 26, 8, 35), (42, 25, -20, 34), (33, 51, -48, 32), (63, 39, 12, 33), (64, 39, 12, 33), (64, 39, 12, 33), (64, 41, 12, 33), (63, 37, 12, 33), (64, 36, 12, 33), (45, 25, -17, 35), (66, 53, 20, 35)] }, // lisa
    Costume { hands: [(24.0, 17.0), (75.0, 17.0)], head: [(51, 23, 7, 37), (52, 25, 5, 36), (37, 25, -25, 36), (22, 58, -56, 32), (57, 30, 10, 34), (58, 32, 10, 34), (59, 35, 10, 34), (58, 32, 10, 34), (58, 30, 10, 34), (58, 31, 10, 34), (45, 22, -21, 36), (60, 55, 19, 36)] }, // blokha
    Costume { hands: [(27.0, 38.0), (76.0, 36.0)], head: [(55, 30, 1, 34), (52, 31, 2, 33), (43, 38, -30, 33), (22, 62, -44, 31), (61, 40, 13, 32), (63, 42, 13, 32), (63, 42, 13, 32), (63, 42, 13, 32), (63, 40, 13, 32), (63, 40, 13, 32), (50, 29, -13, 34), (57, 58, 15, 35)] }, // mol
    Costume { hands: [(23.0, 27.0), (73.0, 27.0)], head: [(46, 25, 0, 37), (46, 26, 0, 37), (28, 31, -31, 34), (20, 56, -37, 34), (51, 30, 1, 35), (52, 31, 1, 35), (52, 30, 1, 35), (52, 33, 1, 35), (52, 30, 1, 35), (53, 29, 1, 35), (38, 27, -18, 36), (51, 48, 19, 39)] }, // krot
];

/// Точка посадки в % рисунка, масштаб относительно головы, поправка наклона.
type HatFit = (f32, f32, f32, f32);
const HAT_FIT: [HatFit; HATS.len()] = [
    (50., 50., 0., 0.),    // без шапки
    (55., 52., 1.03, 0.),  // ушанка
    (48., 71., 1.09, -5.), // восьмиклинка
    (48., 74., 1.07, -5.), // кепка
    (50., 65., 1.01, 0.),  // ведро — нижний обод, без ручки
    (50., 78., 0.91, 0.),  // корона
    (50., 83., 0.98, 0.),  // отворот шапки с помпоном
    (50., 74., 1., 0.),    // сгиб пилотки
];

/// Ячейки листа hats от дальнего слоя к ближнему. См. tools/art.cjs.
pub fn hat_layers(hat: usize) -> impl Iterator<Item = (usize, f32)> {
    let back = matches!(hat, 1 | 4).then_some((hat + 7, -0.001));
    back.into_iter().chain((hat > 0).then(|| (hat - 1, 0.003)))
}

/// Перевод точки ячейки (x %, y % от левого верха) в смещение от ног в мире; `flip` — смотрит влево.
pub fn cell_point(x: f32, y: f32, flip: bool) -> Vec2 {
    let dx = (x / 100.0 - 0.5) * CELL;
    Vec2::new(if flip { -dx } else { dx }, (307.0 / 320.0 - y / 100.0) * CELL)
}

pub fn hat_pose(character: usize, hat: usize, frame: usize, flip: bool) -> (Vec2, f32, f32) {
    fit_head(character, frame, flip, HAT_FIT[hat])
}

/// У ведра-подлянки другой рисунок, обод ниже, чем у ведра из гардероба.
pub fn bucket_pose(character: usize, frame: usize, flip: bool) -> (Vec2, f32, f32) {
    fit_head(character, frame, flip, (50., 89., 1.1, 0.))
}

/// Центр спрайта от ног, поворот и размер. И UI, и мир вращают картинку вокруг центра.
/// Смещение от края до центра поворачиваем вместе с головой, затем отражаем всю позу.
fn fit_head(character: usize, frame: usize, flip: bool, fit: HatFit) -> (Vec2, f32, f32) {
    let (x, y, angle, width) = COSTUMES[character].head[frame];
    let (ax, ay, scale, tilt) = fit;
    let size = width as f32 * 0.01 * CELL * scale;
    let rot = -(angle as f32 + tilt).to_radians();
    let offset = Rot2::radians(rot) * Vec2::new(50. - ax, ay - 50.) * (size * 0.01);
    let center = cell_point(x as f32, y as f32, false) + offset;
    if flip { (Vec2::new(-center.x, center.y), -rot, size) } else { (center, rot, size) }
}

/// Ящик в лапах (Carry): точка между опорами рук, низ ящика чуть ниже неё.
pub fn carry_pose(character: usize, flip: bool) -> Vec2 {
    let [(ax, ay), (bx, by)] = COSTUMES[character].hands;
    cell_point((ax + bx) / 2.0, ay.min(by), flip)
}

impl Art {
    /// Отрезаем нужную длину от мотка (8 px на единицу мира), не растягивая витки.
    pub fn rope(&self, length: f32) -> Sprite {
        Sprite {
            image: self.rope.clone(),
            custom_size: Some(Vec2::new(length, 3.5)),
            rect: Some(Rect::new(0.0, 0.0, length * 8.0, 28.0)),
            ..default()
        }
    }

    /// Ячейка листа реквизита размером `size` единиц мира (ячейка квадратная, предмет в центре).
    pub fn prop(&self, sheet: Sheet, cell: usize, size: f32) -> Sprite {
        Sprite {
            image: self.props[sheet as usize].clone(),
            texture_atlas: Some(TextureAtlas { layout: self.grid.clone(), index: cell }),
            custom_size: Some(Vec2::splat(size)),
            ..default()
        }
    }
    /// Сменить у спрайта реквизита ячейку (и лист), размер прежний. Без изменений — не трогает.
    pub fn set_prop(&self, s: &mut Mut<Sprite>, sheet: Sheet, cell: usize) {
        let img = &self.props[sheet as usize];
        if s.image != *img {
            s.image = img.clone();
        }
        if s.texture_atlas.as_ref().is_some_and(|a| a.index != cell) {
            s.texture_atlas.as_mut().unwrap().index = cell;
        }
    }
    /// Кадр чушпана (якорь — `FOOT`).
    pub fn chushpan(&self, character: usize, frame: usize) -> Sprite {
        Sprite {
            image: self.cast[character].clone(),
            texture_atlas: Some(TextureAtlas { layout: self.grid.clone(), index: frame }),
            custom_size: Some(Vec2::splat(CELL)),
            ..default()
        }
    }
    /// Портрет чушпана для интерфейса.
    pub fn face(&self, character: usize) -> ImageNode {
        ImageNode::from_atlas_image(self.portraits[character / 6].clone(), TextureAtlas { layout: self.portrait_grid.clone(), index: character % 6 })
    }
    /// Кадр чушпана для интерфейса (фигура в рост).
    pub fn figure(&self, character: usize, frame: usize) -> ImageNode {
        ImageNode::from_atlas_image(self.cast[character].clone(), TextureAtlas { layout: self.grid.clone(), index: frame })
    }
    /// Ячейка реквизита для интерфейса.
    pub fn prop_node(&self, sheet: Sheet, cell: usize) -> ImageNode {
        ImageNode::from_atlas_image(self.props[sheet as usize].clone(), TextureAtlas { layout: self.grid.clone(), index: cell })
    }
}

// ---------------------------------------------------------------- загрузка в фоне

/// Декодирует картинки из assets/art в фоне: на компьютере — в потоках, в браузере — по одной за кадр.
/// Хэндл выдаётся сразу; пока картинки нет, спрайт просто не рисуется.
#[derive(Resource)]
pub struct ArtLoader {
    handles: AssetHandleProvider,
    queue: VecDeque<(Handle<Image>, &'static str, bool)>,
    /// Эти картинки заставка не ждёт: грузятся после остальных (`later`).
    late: HashSet<AssetId<Image>>,
    #[cfg(not(target_arch = "wasm32"))]
    running: Vec<(Handle<Image>, bevy::tasks::Task<Image>)>,
    #[cfg(target_arch = "wasm32")]
    running: Vec<(Handle<Image>, &'static str)>,
    /// Чего ещё ждёт меню: с ним оно открывается, а остальное докачивается, пока игрок в меню.
    first: HashSet<AssetId<Image>>,
    /// Сколько поставлено и сколько готово — для полоски загрузки.
    pub total: usize,
    pub done: usize,
    /// Фоны арен: грузятся по требованию и отпускаются (`keep_maps`) — каждый 6 МБ в видеопамяти.
    maps: HashMap<&'static str, Handle<Image>>,
    /// Прозрачность листов чушпанов и реквизита (второй мип-уровень, 480×360): после загрузки
    /// пикселей в памяти нет, а контур своего чушпана собирается позже, когда известна шапка.
    alpha: HashMap<AssetId<Image>, Option<Vec<u8>>>,
    /// Готовые контуры по (чушпан, шапка).
    outlines: HashMap<(usize, usize), Handle<Image>>,
    /// Готовые контуры листов реквизита.
    prop_outlines: HashMap<AssetId<Image>, Handle<Image>>,
}

impl ArtLoader {
    pub fn new(images: &Assets<Image>) -> Self {
        ArtLoader {
            handles: images.get_handle_provider(),
            queue: VecDeque::new(),
            late: HashSet::new(),
            first: HashSet::new(),
            running: vec![],
            total: 0,
            done: 0,
            maps: HashMap::new(),
            alpha: HashMap::new(),
            outlines: HashMap::new(),
            prop_outlines: HashMap::new(),
        }
    }

    /// Белый контур чушпана `character` в шапке `hat` (0 — без) на всех 12 кадрах, сетка `Art::outline_grid`.
    /// Шапка входит в силуэт, поэтому контур обходит её, а не ложится поверх. None — листы ещё грузятся.
    pub fn outline(&mut self, images: &mut Assets<Image>, art: &Art, character: usize, hat: usize) -> Option<Handle<Image>> {
        if let Some(h) = self.outlines.get(&(character, hat)) {
            return Some(h.clone());
        }
        let mut sil = padded(self.alpha.get(&art.cast[character].id())?.as_ref()?);
        if hat > 0 {
            let hats = self.alpha.get(&art.props[Sheet::Hats as usize].id())?.as_ref()?;
            put_hat(&mut sil, hats, character, hat);
        }
        let handle = images.add(outline_image(&sil));
        self.outlines.insert((character, hat), handle.clone());
        Some(handle)
    }

    /// Белый контур всех ячеек листа реквизита `sheet` (что чушпан держит в лапах), сетка `Art::outline_grid`.
    /// None — лист ещё грузится или это не лист реквизита.
    pub fn prop_outline(&mut self, images: &mut Assets<Image>, art: &Art, sheet: &Handle<Image>) -> Option<Handle<Image>> {
        if let Some(h) = self.prop_outlines.get(&sheet.id()) {
            return Some(h.clone());
        }
        if !art.props.contains(sheet) {
            return None;
        }
        let handle = images.add(outline_image(&padded(self.alpha.get(&sheet.id())?.as_ref()?)));
        self.prop_outlines.insert(sheet.id(), handle.clone());
        Some(handle)
    }

    /// Готовая картинка: в ассеты; у листов для контура — ещё и прозрачность.
    fn put(&mut self, images: &mut Assets<Image>, h: &Handle<Image>, mut img: Image) {
        // под углом (игры в объёме) без этого рисунок мылится или рябит
        if img.texture_descriptor.mip_level_count > 1 {
            img.sampler = ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor { anisotropy_clamp: 8, ..bevy::image::ImageSamplerDescriptor::linear() });
        }
        if let Some(slot) = self.alpha.get_mut(&h.id()) {
            *slot = Some(alpha_half(&img));
        }
        let _ = images.insert(h, img);
        self.first.remove(&h.id());
        self.done += !self.late.contains(&h.id()) as usize;
    }

    /// Картинка из assets/art; `mips` — для того, что рисуется мельче оригинала (атласы, афиши).
    pub fn load(&mut self, path: &str, mips: bool) -> Handle<Image> {
        let path = files::FILES.iter().find(|(p, _)| *p == path).map(|(p, _)| *p).unwrap_or_else(|| panic!("нет файла assets/art/{path}"));
        let h = self.handles.reserve_handle().typed::<Image>();
        let at = self.queue.iter().position(|q| self.late.contains(&q.0.id())).unwrap_or(self.queue.len());
        self.queue.insert(at, (h.clone(), path, mips));
        self.total += 1;
        h
    }

    /// Поставленную в очередь картинку грузить после остальных, не задерживая заставку.
    fn later(&mut self, path: &str) {
        if let Some(i) = self.queue.iter().position(|q| q.1 == path) {
            let q = self.queue.remove(i).unwrap();
            self.late.insert(q.0.id());
            self.queue.push_back(q);
            self.total -= 1;
        }
    }

    /// Отложенная картинка понадобилась вот-вот: в начало очереди.
    pub fn hurry(&mut self, path: &str) {
        if let Some(i) = self.queue.iter().position(|q| q.1 == path) {
            let q = self.queue.remove(i).unwrap();
            self.total += self.late.remove(&q.0.id()) as usize;
            self.queue.push_front(q);
        }
    }

    /// Фон арены или экрана (maps/{key}.webp).
    pub fn map(&mut self, key: &str) -> Handle<Image> {
        if let Some(h) = self.maps.get(key) {
            return h.clone();
        }
        let path: &'static str = files::FILES.iter().find(|(p, _)| p.strip_prefix("maps/").and_then(|p| p.strip_suffix(".webp")) == Some(key)).map(|(p, _)| *p).unwrap_or_else(|| panic!("нет фона {key}"));
        let h = self.load(path, false);
        self.maps.insert(&path[5..path.len() - 5], h.clone());
        h
    }

    /// Держать в памяти только эти фоны (остальные выгрузятся, когда их перестанут рисовать).
    pub fn keep_maps(&mut self, keys: &[&str]) {
        self.maps.retain(|k, _| keys.contains(k));
    }

    /// Картинка нужна уже в меню: в начало очереди.
    fn first(&mut self, path: &str) {
        self.hurry(path);
        self.first.insert(self.queue[0].0.id());
    }

    /// Доля готового из того, что нужно меню.
    pub fn menu_part(&self) -> f32 {
        1.0 - self.first.len() as f32 / MENU_ART.len() as f32
    }

    /// Следующая из очереди. Отложенные ждут, пока не готовы все нужные: иначе отбирают у них сеть.
    fn next(&mut self) -> Option<(Handle<Image>, &'static str, bool)> {
        let wait = self.done < self.total && self.late.contains(&self.queue.front()?.0.id());
        if wait { None } else { self.queue.pop_front() }
    }

    pub fn part(&self) -> f32 {
        self.done as f32 / self.total.max(1) as f32
    }

    /// Всё, кроме отложенного, уже готово.
    pub fn idle(&self) -> bool {
        self.done == self.total
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn decode(path: &str, mips: bool) -> Image {
    let ext = path.rsplit('.').next().unwrap_or("png");
    use bevy::image::{CompressedImageFormats, ImageType};
    let mut img = Image::from_buffer(file(path), ImageType::Extension(ext), CompressedImageFormats::NONE, true, ImageSampler::linear(), RenderAssetUsages::RENDER_WORLD)
        .unwrap_or_else(|e| panic!("assets/art/{path}: {e}"));
    if mips {
        add_mips(&mut img);
    }
    img.asset_usage = usage(path);
    img
}

/// Рисунки уходят видеокарте, а в «картинках» clay/ лежат числа (`clay::Model`): их читает сама игра.
fn usage(path: &str) -> RenderAssetUsages {
    if path.starts_with("clay/") { RenderAssetUsages::MAIN_WORLD } else { RenderAssetUsages::RENDER_WORLD }
}

#[cfg(test)]
pub fn raw(path: &str) -> Vec<u8> {
    decode(path, false).data.unwrap()
}

/// Ячейка контура: лист 960×720 на втором мип-уровне.
const OUTLINE_CELL: usize = 120;
/// Толщина контура своего чушпана в пикселях ячейки 120 (≈ 0,8 единицы мира).
const OUTLINE_PX: f32 = 4.5;
/// Запас вокруг ячейки контура: шапка торчит над кадром до ~8 единиц (`HAT_ROOM`), да и сам контур шире фигуры.
const OUTLINE_PAD: usize = 52;
const OUTLINE_PADDED: usize = OUTLINE_CELL + 2 * OUTLINE_PAD;
/// Во сколько раз ячейка контура больше ячейки листа: спрайт контура во столько же раз крупнее,
/// а якорь (доля размера) во столько же раз ближе к центру — тогда контур ложится ровно на предмет.
pub const OUTLINE_GROW: f32 = OUTLINE_PADDED as f32 / OUTLINE_CELL as f32;

/// Прозрачность листа 4×3 по ячейкам 120 → ячейки с запасом `OUTLINE_PAD` (пустым) со всех сторон.
fn padded(alpha: &[u8]) -> Vec<u8> {
    let (n, p, pn) = (OUTLINE_CELL, OUTLINE_PAD, OUTLINE_PADDED);
    let mut out = vec![0; 4 * pn * 3 * pn];
    for f in 0..12 {
        let (cx, cy) = (f % 4, f / 4);
        for y in 0..n {
            let src = (cy * n + y) * 4 * n + cx * n;
            let dst = (cy * pn + p + y) * 4 * pn + cx * pn + p;
            out[dst..dst + n].copy_from_slice(&alpha[src..src + n]);
        }
    }
    out
}

/// Контур по силуэту в ячейках с запасом: белый, с мипами.
fn outline_image(sil: &[u8]) -> Image {
    let (w, h) = (4 * OUTLINE_PADDED, 3 * OUTLINE_PADDED);
    let (data, levels) = white_mips(w, h, outline_alpha(w, h, 4, 3, sil, OUTLINE_PX));
    let mut img = rgba_image(w as u32, h as u32, vec![0; w * h * 4]);
    img.data = Some(data);
    img.texture_descriptor.mip_level_count = levels;
    img.asset_usage = RenderAssetUsages::RENDER_WORLD;
    img.sampler = ImageSampler::linear();
    img
}

/// Прозрачность второго мип-уровня листа 4×3 (он лежит в данных сразу за первым).
fn alpha_half(img: &Image) -> Vec<u8> {
    let (w0, h0) = (img.width() as usize, img.height() as usize);
    let (w, h) = (4 * OUTLINE_CELL, 3 * OUTLINE_CELL);
    let data = img.data.as_deref().unwrap_or_default();
    if (w0, h0) != (2 * w, 2 * h) || data.len() < (w0 * h0 + w * h) * 4 {
        return vec![0; w * h];
    }
    data[w0 * h0 * 4..].chunks_exact(4).take(w * h).map(|p| p[3]).collect()
}

/// Дорисовать шапку в силуэт каждого кадра так же, как её ставит `hat_pose` (без отражения:
/// контур отражается вместе с телом, а `hat_pose` при отражении зеркалит ровно так же).
fn put_hat(sil: &mut [u8], hats: &[u8], character: usize, hat: usize) {
    let (n, pad, pn) = (OUTLINE_CELL, OUTLINE_PAD, OUTLINE_PADDED);
    let k = n as f32 / CELL; // пикселей ячейки в единице мира
    let w = 4 * n;
    for f in 0..12 {
        let (at, rot, size) = hat_pose(character, hat, f, false);
        let (fx, fy) = (f % 4 * pn, f / 4 * pn);
        let back = Rot2::radians(-rot);
        for y in 0..pn {
            for x in 0..pn {
                // точка ячейки (с запасом) → единицы мира от ног → координаты на картинке шапки (0..1, y вниз)
                let (cx, cy) = (x as f32 - pad as f32 + 0.5, y as f32 - pad as f32 + 0.5);
                let p = Vec2::new(cx / k - CELL / 2.0, (307.0 / 320.0) * CELL - cy / k);
                let q = back * (p - at) / size;
                let (u, v) = (q.x + 0.5, 0.5 - q.y);
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    continue;
                }
                let i = (fy + y) * 4 * pn + fx + x;
                let pixel = (v * n as f32) as usize * w + (u * n as f32) as usize;
                for (cell, _) in hat_layers(hat) {
                    sil[i] = sil[i].max(hats[(cell / 4 * w + cell % 4) * n + pixel]);
                }
            }
        }
    }
}

/// Прозрачность контура толщиной `r` вокруг непрозрачного: расстояние до фигуры (два прохода
/// с шагом 1 и √2) отдельно в каждой ячейке листа `cols`×`rows`, чтобы не залезть в соседний кадр.
/// Внутри фигуры контур только подбивает полупрозрачный край. Дальше `r` от фигуры пусто, поэтому
/// считается только прямоугольник вокруг неё: контур собирается посреди игры, в браузере это видно.
fn outline_alpha(w: usize, h: usize, cols: usize, rows: usize, alpha: &[u8], r: f32) -> Vec<u8> {
    const D: f32 = std::f32::consts::SQRT_2;
    /// Строка расстояний по соседней, уже готовой (сверху или снизу).
    fn from_row(row: &mut [f32], near: &[f32]) {
        let n = row.len();
        row.iter_mut().zip(near).for_each(|(v, u)| *v = v.min(u + 1.0));
        row[1..].iter_mut().zip(near).for_each(|(v, u)| *v = v.min(u + D));
        row[..n - 1].iter_mut().zip(&near[1..]).for_each(|(v, u)| *v = v.min(u + D));
    }
    /// Расстояние по самой строке, в порядке обхода.
    fn along<'a>(row: impl Iterator<Item = &'a mut f32>) {
        let mut d = f32::MAX;
        row.for_each(|v| {
            d = v.min(d + 1.0);
            *v = d;
        });
    }
    let mut out = vec![0; w * h];
    let (cw, ch) = (w / cols, h / rows);
    let pad = r.ceil() as usize + 1;
    for (cy, cx) in (0..rows).flat_map(|cy| (0..cols).map(move |cx| (cy, cx))) {
        let cell = |y: usize| &alpha[(cy * ch + y) * w + cx * cw..][..cw];
        let (mut x0, mut x1, mut y0, mut y1) = (cw, 0, ch, 0);
        for y in 0..ch {
            if let Some(a) = cell(y).iter().position(|&a| a >= 128) {
                let b = cell(y).iter().rposition(|&a| a >= 128).unwrap();
                (x0, x1, y0, y1) = (x0.min(a), x1.max(b + 1), y0.min(y), y + 1);
            }
        }
        if x1 == 0 {
            continue;
        }
        (x0, x1, y0, y1) = (x0.saturating_sub(pad), (x1 + pad).min(cw), y0.saturating_sub(pad), (y1 + pad).min(ch));
        let n = x1 - x0;
        let mut d: Vec<f32> = (y0..y1).flat_map(|y| &cell(y)[x0..x1]).map(|&a| if a >= 128 { 0.0 } else { f32::MAX }).collect();
        for y in 0..y1 - y0 {
            let (above, row) = d.split_at_mut(y * n);
            if y > 0 {
                from_row(&mut row[..n], &above[(y - 1) * n..]);
            }
            along(row[..n].iter_mut());
        }
        for y in (0..y1 - y0).rev() {
            let (row, below) = d[y * n..].split_at_mut(n);
            if !below.is_empty() {
                from_row(row, &below[..n]);
            }
            along(row.iter_mut().rev());
        }
        for (y, d) in (y0..y1).zip(d.chunks_exact(n)) {
            let to = &mut out[(cy * ch + y) * w + cx * cw + x0..][..n];
            for ((o, &d), &a) in to.iter_mut().zip(d).zip(&cell(y)[x0..x1]) {
                *o = if a >= 128 { 255 - a } else { ((r + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8 };
            }
        }
    }
    out
}

/// Белая картинка с прозрачностью `a` и всеми мипами — как `add_mips`, но цвет считать не надо.
/// Возвращает байты всех уровней и их число.
fn white_mips(mut w: usize, mut h: usize, mut a: Vec<u8>) -> (Vec<u8>, u32) {
    let mut data = Vec::with_capacity(w * h * 16 / 3 + 16);
    a.iter().for_each(|&a| data.extend_from_slice(&[255, 255, 255, a]));
    let mut levels = 1;
    while w > 1 && h > 1 && levels < 8 {
        let (nw, nh) = (w / 2, h / 2);
        let mut next = Vec::with_capacity(nw * nh);
        for two in a.chunks_exact(2 * w).take(nh) {
            let (top, low) = two.split_at(w);
            for (t, l) in top.chunks_exact(2).zip(low.chunks_exact(2)) {
                let sum = t[0] as u32 + t[1] as u32 + l[0] as u32 + l[1] as u32;
                next.push((sum / 4) as u8);
                data.extend_from_slice(&if sum > 0 { [255, 255, 255, (sum / 4) as u8] } else { [0; 4] });
            }
        }
        (w, h, a) = (nw, nh, next);
        levels += 1;
    }
    (data, levels)
}

/// Цепочка мип-уровней (среднее 2×2 с учётом прозрачности): атласы рисуются в 2–3 раза мельче и без них рябят.
pub fn add_mips(img: &mut Image) {
    let (mut w, mut h) = (img.width() as usize, img.height() as usize);
    let Some(mut data) = img.data.take() else { return };
    let mut at = 0;
    let mut levels = 1;
    while w > 1 && h > 1 && levels < 8 {
        let (nw, nh) = (w / 2, h / 2);
        let mut next = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                let mut acc = [0u32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let i = at + ((2 * y + dy) * w + 2 * x + dx) * 4;
                    let a = data[i + 3] as u32;
                    for c in 0..3 {
                        acc[c] += data[i + c] as u32 * a;
                    }
                    acc[3] += a;
                }
                let a = acc[3];
                match [0, 1, 2].map(|c| acc[c].checked_div(a)) {
                    [Some(r), Some(g), Some(b)] => next.extend_from_slice(&[r as u8, g as u8, b as u8, (a / 4) as u8]),
                    _ => next.extend_from_slice(&[0, 0, 0, 0]),
                }
            }
        }
        at = data.len();
        data.extend_from_slice(&next);
        (w, h) = (nw, nh);
        levels += 1;
    }
    img.data = Some(data);
    img.texture_descriptor.mip_level_count = levels;
}

pub fn run_loader(mut ld: ResMut<ArtLoader>, mut images: ResMut<Assets<Image>>) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use bevy::tasks::{AsyncComputeTaskPool, futures::check_ready};
        let pool = AsyncComputeTaskPool::get();
        while let Some((h, path, mips)) = ld.next() {
            ld.running.push((h, pool.spawn(async move { decode(path, mips) })));
        }
        let mut i = 0;
        while i < ld.running.len() {
            if let Some(img) = check_ready(&mut ld.running[i].1) {
                let (h, _) = ld.running.swap_remove(i);
                ld.put(&mut images, &h, img);
            } else {
                i += 1;
            }
        }
    }
    // в браузере качает, распаковывает и уменьшает (мипы) сам браузер, по нескольку сразу
    #[cfg(target_arch = "wasm32")]
    {
        const PARALLEL: usize = 8;
        while ld.running.len() < PARALLEL
            && let Some((h, path, mips)) = ld.next()
        {
            web::start(path, mips);
            ld.running.push((h, path));
        }
        // за кадр — понемногу: пиксели лежат в памяти игры, пока не уйдут видеокарте, а раздутую память браузер назад не берёт
        const PER_FRAME: usize = 8_000_000;
        let mut bytes = 0;
        while bytes < PER_FRAME
            && let Some((i, got)) = ld.running.iter().enumerate().find_map(|(i, r)| Some((i, web::take(r.1)?)))
        {
            let (h, path) = ld.running.remove(i);
            let (w, hh, levels, data) = got.unwrap_or_else(|e| panic!("{e}"));
            bytes += data.len();
            // `rgba_image` сверяет длину с размером без мипов
            let mut img = rgba_image(0, 0, vec![]);
            img.texture_descriptor.size = Extent3d { width: w, height: hh, depth_or_array_layers: 1 };
            img.data = Some(data);
            img.texture_descriptor.mip_level_count = levels;
            img.asset_usage = usage(path);
            img.sampler = ImageSampler::linear();
            ld.put(&mut images, &h, img);
        }
    }
}

/// Картинки в браузере: файл `art-<путь через ->` из корня сайта. Качает, распаковывает и считает мипы
/// страница в фоновых потоках (`chushpanyPixels` в index.html): уменьшает на холсте, он хранит цвет
/// домноженным на прозрачность, как и `add_mips`.
#[cfg(target_arch = "wasm32")]
mod web {
    use std::{cell::RefCell, collections::HashMap};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    thread_local! {
        /// Готовое у страницы, но ещё не в памяти игры: [ширина, высота, мип-уровней, RGBA всех уровней подряд] или почему не вышло.
        static DONE: RefCell<HashMap<&'static str, Result<js_sys::Array, String>>> = RefCell::default();
    }

    pub fn start(path: &'static str, mips: bool) {
        wasm_bindgen_futures::spawn_local(async move {
            let r = rgba(path, mips).await.map_err(|e| format!("assets/art/{path}: {e:?}"));
            DONE.with_borrow_mut(|d| d.insert(path, r));
        });
    }

    /// Забрать готовую картинку в память игры.
    pub fn take(path: &str) -> Option<Result<(u32, u32, u32, Vec<u8>), String>> {
        let got = DONE.with_borrow_mut(|d| d.remove(path))?;
        Some(got.map(|a| {
            let n = |i| a.get(i).as_f64().unwrap_or_default() as u32;
            (n(0), n(1), n(2), js_sys::Uint8Array::new(&a.get(3)).to_vec())
        }))
    }

    async fn rgba(path: &str, mips: bool) -> Result<js_sys::Array, JsValue> {
        // ?v= — сумма содержимого (build.rs): изменённую картинку браузер не возьмёт из кэша, прежнюю не скачает заново
        let v = super::files::FILES.iter().find(|(p, _)| *p == path).map_or("", |(_, v)| *v);
        let url = format!("art-{}?v={v}", path.replace('/', "-"));
        let win = web_sys::window().ok_or("нет window")?;
        let f: js_sys::Function = js_sys::Reflect::get(&win, &"chushpanyPixels".into())?.dyn_into()?;
        JsFuture::from(f.call2(&JsValue::NULL, &url.into(), &mips.into())?.dyn_into::<js_sys::Promise>()?).await?.dyn_into()
    }
}

#[cfg(test)]
mod art_tests {
    use super::*;

    #[test]
    fn mips_halve_and_keep_alpha_edges_clean() {
        // 4×2: левая половина — непрозрачный красный, правая — прозрачная (чёрная)
        let mut px = vec![];
        for _ in 0..2 {
            for x in 0..4 {
                px.extend_from_slice(if x < 2 { &[200, 0, 0, 255] } else { &[0, 0, 0, 0] });
            }
        }
        let mut img = rgba_image(4, 2, px);
        add_mips(&mut img);
        assert_eq!(img.texture_descriptor.mip_level_count, 2);
        let d = img.data.unwrap();
        assert_eq!(&d[32..40], &[200, 0, 0, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn page_preloads_menu_art() {
        let mut images = Assets::default();
        let mut ld = ArtLoader::new(&images);
        ld.map("cover");
        build_art(&mut images, &mut Assets::default(), &mut ld);
        // фон подвала просит flow; логотип и обложку страница и так показывает на заставке
        let mut game: Vec<String> = ld.queue.iter().filter(|q| !ld.late.contains(&q.0.id()) && !["wordmark.webp", "maps/cover.webp"].contains(&q.1)).map(|q| q.1.replace('/', "-")).collect();
        game.push("maps-cellar.webp".into());
        let html = include_str!("../index.html");
        let list = html.split_once("const menuArt = [").unwrap().1.split_once(']').unwrap().0;
        let mut page: Vec<_> = list.split('"').filter_map(|s| s.strip_prefix("art-")?.strip_suffix("?v=dev")).collect();
        // первые три страница качает раньше остальных: с ними открывается меню
        assert!(page[..3].iter().all(|p| MENU_ART.contains(p)), "{:?}", &page[..3]);
        page.sort();
        game.sort();
        assert_eq!(page, game);
    }

    /// Отложенные картинки не начинают качаться, пока не готовы нужные, а срочная их обгоняет и ничего не ждёт.
    #[test]
    fn late_art_waits_for_menu_art() {
        let mut images = Assets::default();
        let mut ld = ArtLoader::new(&images);
        let paths = ["brush.webp", "goods.webp", "hill.webp", "rope.webp"];
        for p in paths {
            ld.load(p, false);
        }
        ld.later("goods.webp");
        ld.later("hill.webp");
        let (a, b) = (ld.next().unwrap(), ld.next().unwrap());
        assert_eq!((a.1, b.1), ("brush.webp", "rope.webp"));
        assert!(ld.next().is_none() && !ld.idle());
        ld.put(&mut images, &a.0, rgba_image(1, 1, vec![0; 4]));
        assert!(ld.next().is_none());
        ld.put(&mut images, &b.0, rgba_image(1, 1, vec![0; 4]));
        assert!(ld.idle());
        ld.hurry("hill.webp");
        assert_eq!(ld.next().unwrap().1, "hill.webp");
        assert!(ld.next().is_none(), "отложенная пропускает вперёд срочную");
    }

    #[test]
    fn white_mips_match_general() {
        let a: Vec<u8> = (0..28 * 21).map(|i| if i % 5 < 2 { 0 } else { (i * 37 % 256) as u8 }).collect();
        let mut img = rgba_image(28, 21, a.iter().flat_map(|&a| [255, 255, 255, a]).collect());
        add_mips(&mut img);
        assert_eq!(white_mips(28, 21, a), (img.data.unwrap(), img.texture_descriptor.mip_level_count));
    }

    #[test]
    fn outline_rings_the_figure_and_stays_in_its_cell() {
        // две ячейки 10×10, точка у правого края первой
        let mut a = vec![0u8; 20 * 10];
        a[5 * 20 + 8] = 255;
        let o = outline_alpha(20, 10, 2, 1, &a, 1.5);
        assert_eq!(o[5 * 20 + 8], 0, "сама фигура не закрашена");
        assert_eq!(o[5 * 20 + 9], 255, "рядом — контур");
        assert_eq!(o[5 * 20 + 5], 0, "дальше толщины — пусто");
        assert_eq!(o[5 * 20 + 10], 0, "в соседний кадр не залезает");
    }

    #[test]
    fn worn_hats_hide_the_lining_but_keep_the_brim() {
        let hats = alpha_half(&decode("props/hats.webp", true));
        let n = OUTLINE_CELL;
        // Середина отворота и сгиба по x, координаты в ячейке контура 120×120.
        for (cell, rim, inside) in [(5usize, 95, 109), (6, 87, 96)] {
            let alpha = |y: usize| hats[(cell / 4 * n + y) * 4 * n + cell % 4 * n + n / 2];
            assert!(alpha(rim) >= 128 && alpha(inside) < 128, "ячейка {cell}");
        }
    }

    #[test]
    fn hats_touch_the_character_in_every_frame() {
        let mut hats = alpha_half(&decode("props/hats.webp", true));
        // Не засчитываем касание ручкой ведра или дальним ухом ушанки.
        hats[8 * OUTLINE_CELL * OUTLINE_CELL..].fill(0);
        let n = OUTLINE_PADDED;
        for (c, character) in CHARACTERS.iter().enumerate() {
            let body = padded(&alpha_half(&decode(&format!("cast/{}.webp", character.key), true)));
            for (h, hat) in HATS.iter().enumerate().skip(1) {
                let mut layer = vec![0; body.len()];
                put_hat(&mut layer, &hats, c, h);
                for f in 0..12 {
                    let (p, angle, size) = hat_pose(c, h, f, false);
                    assert_eq!(hat_pose(c, h, f, true), (Vec2::new(-p.x, p.y), -angle, size));
                    let start = (f / 4 * 4 * n + f % 4) * n;
                    let touches = (0..n).any(|y| {
                        let row = start + y * 4 * n;
                        (row..row + n).any(|i| body[i] >= 128 && layer[i] >= 128)
                    });
                    assert!(touches, "{} / {} / кадр {f}", character.key, hat.key);
                }
            }
        }
    }

    #[test]
    fn every_file_is_known() {
        for c in CHARACTERS {
            file(&format!("cast/{}.webp", c.key));
        }
        for g in crate::minigames::Game::ALL {
            file(&format!("posters/{}.webp", g.info().key));
        }
        assert_eq!(COSTUMES.len(), CHARACTERS.len());
        // шапка Шныря в покое — над головой, в пределах ячейки
        let (at, _, w) = hat_pose(0, 2, frame::IDLE, false);
        assert!(at.y > CELL * 0.6 && at.y < CELL && w > 5.0, "{at:?} {w}");
    }
}

/// Вид для настроек: ключи чушпана и шапки через запятую.
pub fn look_key(character: usize, hat: usize) -> String {
    format!("{},{}", CHARACTERS[character].key, HATS[hat].key)
}

/// Вид из настроек; незнакомый ключ (чушпана убрали) — None.
pub fn parse_look(s: &str) -> Option<(usize, usize)> {
    let (c, h) = s.split_once(',')?;
    Some((CHARACTERS.iter().position(|x| x.key == c)?, HATS.iter().position(|x| x.key == h)?))
}

/// Сколько пикселей шапка может торчать над спрайтом 16×16 (запас в клетках гардероба; проверяет тест).
pub const HAT_ROOM: i32 = 6;

/// Шапка на спрайте чушпана: левый верхний пиксель (от левого верха 16×16, y вниз, бывает < 0) и размер.
/// Макушка чушпана `head` минус поля шапки `brim`. `flip` = смотрит влево. Без шапки — None.
pub fn hat_rect(char_idx: usize, hat_idx: usize, flip: bool) -> Option<(IVec2, IVec2)> {
    let ch = &CHARACTERS[char_idx];
    let hat = &HATS[hat_idx];
    if hat.grid.is_empty() {
        return None;
    }
    let w = hat.grid.iter().map(|r| r.len()).max().unwrap_or(0) as i32;
    let hx = if flip { 15 - ch.head.0 } else { ch.head.0 };
    Some((IVec2::new(hx - w / 2, ch.head.1 - hat.brim), IVec2::new(w, hat.grid.len() as i32)))
}

/// Позиция центра шапки относительно ног персонажа (ноги = низ спрайта 16×16, центр по x).
/// `flip` = смотрит влево.
pub fn hat_offset(char_idx: usize, hat_idx: usize, flip: bool) -> Vec2 {
    let Some((at, size)) = hat_rect(char_idx, hat_idx, flip) else { return Vec2::ZERO };
    let (at, size) = (at.as_vec2(), size.as_vec2());
    // пиксельные координаты (0,0) = левый верх спрайта; спрайт 16×16, ноги в (8,16)
    Vec2::new(at.x + size.x / 2.0 - 8.0, 16.0 - (at.y + size.y / 2.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chushpans_stand_and_hats_fit() {
        for c in CHARACTERS {
            assert!(c.grid.len() == 16 && c.grid.iter().all(|r| r.chars().count() == 16), "{}: сетка не 16×16", c.key);
            // ноги = низ спрайта: тень, кольцо и круг тела стоят там
            assert!(c.grid[15].chars().any(|ch| ch != '.'), "{} висит над землёй", c.key);
        }
        for (ci, c) in CHARACTERS.iter().enumerate() {
            for (hi, h) in HATS.iter().enumerate() {
                if let Some((at, _)) = hat_rect(ci, hi, false) {
                    assert!(at.y >= -HAT_ROOM, "{} в шапке {} не влезает в клетку гардероба", c.key, h.key);
                }
            }
        }
        assert_eq!(parse_look(&look_key(11, 7)), Some((11, 7)));
        assert_eq!(parse_look("enot,nope"), None);
        // формула та же, что была: кепка на Шныре
        assert_eq!(hat_offset(0, 3, false), Vec2::new(0.0, 14.0));
    }
}
