//! Графика. Рисованная (docs/design → assets/art, встроена в бинарник): чушпаны, реквизит, фоны, афиши,
//! пиктограммы — грузится в фоне (`ArtLoader`). Пиксельные спрайты из текстовых сеток остались для мелочей мини-игр.
use std::collections::{HashMap, VecDeque};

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
    /// Пиктограммы `ui::Icon`, белые — красятся цветом узла.
    pub icons: Handle<Image>,
    pub icons_grid: Handle<TextureAtlasLayout>,
    /// Афиши по `GameInfo.key` и «victory».
    pub posters: HashMap<&'static str, Handle<Image>>,
    pub garages: Handle<Image>,
    pub sedan: Handle<Image>,
    pub rope: Handle<Image>,
    pub hill: Handle<Image>,
    pub goal: Handle<Image>,
    pub ticket: Handle<Image>,
    pub wordmark: Handle<Image>,
    /// Мазок кисти (белый) под выбранной строкой и главной кнопкой.
    pub brush: Handle<Image>,
    pub panel: Handle<Image>,
    /// Мягкая тень под ногами и кольцо игрока (белое, красится цветом игрока).
    pub soft_shadow: Handle<Image>,
    pub ring_hd: Handle<Image>,
    /// «z» над спящим чушпаном.
    pub zzz: Handle<Image>,
}

pub const K: [u8; 3] = [0x1e, 0x1a, 0x22];

pub fn build_art(images: &mut Assets<Image>, layouts: &mut Assets<TextureAtlasLayout>, ld: &mut ArtLoader) -> Art {
    let wordmark = ld.load("wordmark.png", true);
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
    let badges = ld.load("badges.png", true);
    let badges_grid = layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(96), 4, 5, None, None));
    let icons = ld.load("icons.png", true);
    let icons_grid = layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(64), 21, 1, None, None));
    let mut posters = HashMap::new();
    for g in crate::minigames::Game::ALL {
        let key = g.info().key;
        posters.insert(key, ld.load(&format!("posters/{key}.webp"), true));
    }
    posters.insert("victory", ld.load("posters/victory.webp", true));
    let brush = ld.load("brush.png", false);
    let soft_shadow = images.add(soft_ellipse(64, 24, false));
    let ring_hd = images.add(soft_ellipse(128, 44, true));

    let zzz = make(
        images,
        &["kkkkkkkkkkk", "kwwwwwwwwwk", "kkkkkkkwwkk", ".....kwwkk.", "....kwwkk..", "...kwwkk...", "..kwwkk....", ".kwwkkkkkkk", "kwwwwwwwwwk", "kkkkkkkkkkk"],
        &[('k', [0x09, 0x14, 0x16]), ('w', [0xff, 0xea, 0xc0])],
    );
    Art {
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
        rope: ld.load("rope.png", true),
        hill: ld.load("hill.png", true),
        goal: ld.load("goal.png", true),
        ticket: ld.load("ticket.png", true),
        wordmark,
        brush,
        panel: ld.load("panel.webp", true),
        soft_shadow,
        ring_hd,
        zzz,
    }
}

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
}

impl Sheet {
    pub const ALL: [Sheet; 10] = [Sheet::Wardrobe, Sheet::Street, Sheet::Actors2, Sheet::Field, Sheet::Garden, Sheet::Teams, Sheet::Rigging, Sheet::Signals, Sheet::Traces, Sheet::Fx];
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

/// Привязки к кадрам (docs/design/costumes.js): ширина шапки в % ячейки, опоры рук в Carry,
/// край шапки на каждом кадре — x %, y % от левого верха ячейки и наклон в градусах по часовой.
pub struct Costume {
    pub width: f32,
    pub hands: [(f32, f32); 2],
    pub head: [(f32, f32, f32); 12],
}

#[rustfmt::skip]
pub const COSTUMES: [Costume; 12] = [
    Costume { width: 44.0, hands: [(30.0, 17.0), (78.0, 17.0)], head: [(52.0, 23.0, 0.0), (54.0, 24.0, 0.0), (41.0, 26.0, -17.0), (20.0, 51.0, -62.0), (61.0, 32.0, 6.0), (63.0, 31.0, 7.0), (62.0, 31.0, 6.0), (60.0, 31.0, 6.0), (62.0, 31.0, 6.0), (62.0, 31.0, 6.0), (42.0, 23.0, -14.0), (67.0, 61.0, 22.0)] }, // enot
    Costume { width: 36.0, hands: [(22.0, 13.0), (77.0, 13.0)], head: [(59.0, 15.0, 0.0), (47.0, 21.0, 0.0), (38.0, 19.0, -25.0), (20.0, 46.0, -46.0), (66.0, 33.0, 0.0), (64.0, 34.0, 0.0), (66.0, 31.0, 0.0), (66.0, 34.0, 0.0), (62.0, 33.0, 0.0), (64.0, 33.0, 0.0), (41.0, 19.0, -14.0), (68.0, 45.0, 23.0)] }, // golub
    Costume { width: 34.0, hands: [(30.0, 14.0), (76.0, 14.0)], head: [(55.0, 25.0, 0.0), (54.0, 28.0, 0.0), (43.0, 26.0, -27.0), (25.0, 54.0, -65.0), (61.0, 35.0, 0.0), (61.0, 35.0, 0.0), (62.0, 35.0, 0.0), (62.0, 35.0, 0.0), (62.0, 34.0, 0.0), (62.0, 35.0, 0.0), (44.0, 24.0, -23.0), (68.0, 62.0, 16.0)] }, // krysa
    Costume { width: 38.0, hands: [(30.0, 15.0), (75.0, 18.0)], head: [(42.0, 18.0, 0.0), (46.0, 21.0, 0.0), (29.0, 24.0, -12.0), (18.0, 50.0, -50.0), (52.0, 31.0, 0.0), (51.0, 30.0, 0.0), (53.0, 31.0, 0.0), (51.0, 30.0, 0.0), (51.0, 31.0, 0.0), (51.0, 32.0, 0.0), (36.0, 23.0, -16.0), (56.0, 51.0, 15.0)] }, // vorona
    Costume { width: 35.0, hands: [(28.0, 22.0), (75.0, 22.0)], head: [(60.0, 26.0, 0.0), (54.0, 38.0, 0.0), (40.0, 36.0, -29.0), (21.0, 56.0, -52.0), (66.0, 37.0, 0.0), (66.0, 43.0, 0.0), (65.0, 40.0, 0.0), (62.0, 37.0, 0.0), (65.0, 39.0, 0.0), (66.0, 39.0, 0.0), (45.0, 33.0, -23.0), (59.0, 55.0, 14.0)] }, // zhaba
    Costume { width: 36.0, hands: [(30.0, 16.0), (78.0, 17.0)], head: [(60.0, 24.0, 0.0), (54.0, 27.0, 0.0), (39.0, 32.0, -29.0), (18.0, 65.0, -69.0), (63.0, 31.0, 6.0), (63.0, 30.0, 6.0), (63.0, 31.0, 5.0), (64.0, 31.0, 6.0), (62.0, 31.0, 5.0), (64.0, 31.0, 6.0), (43.0, 23.0, -25.0), (67.0, 55.0, 26.0)] }, // opossum
    Costume { width: 33.0, hands: [(30.0, 14.0), (69.0, 14.0)], head: [(48.0, 26.0, 0.0), (47.0, 33.0, 0.0), (36.0, 30.0, -19.0), (19.0, 60.0, -49.0), (54.0, 35.0, 0.0), (54.0, 34.0, 0.0), (53.0, 34.0, 0.0), (54.0, 35.0, 0.0), (54.0, 36.0, 0.0), (54.0, 36.0, 0.0), (33.0, 23.0, -13.0), (59.0, 55.0, 16.0)] }, // chayka
    Costume { width: 29.0, hands: [(35.0, 32.0), (68.0, 31.0)], head: [(58.0, 40.0, 0.0), (54.0, 39.0, 0.0), (41.0, 38.0, -24.0), (26.0, 59.0, -55.0), (66.0, 49.0, 8.0), (66.0, 44.0, 8.0), (66.0, 44.0, 8.0), (65.0, 47.0, 8.0), (67.0, 47.0, 8.0), (65.0, 47.0, 8.0), (48.0, 34.0, -20.0), (50.0, 71.0, 180.0)] }, // mysh
    Costume { width: 37.0, hands: [(37.0, 33.0), (77.0, 32.0)], head: [(54.0, 24.0, 0.0), (54.0, 26.0, 0.0), (40.0, 26.0, -23.0), (35.0, 50.0, -57.0), (66.0, 41.0, 8.0), (66.0, 42.0, 10.0), (65.0, 42.0, 8.0), (66.0, 41.0, 9.0), (66.0, 40.0, 8.0), (66.0, 40.0, 8.0), (47.0, 30.0, -18.0), (68.0, 52.0, 30.0)] }, // lisa
    Costume { width: 39.0, hands: [(24.0, 17.0), (75.0, 17.0)], head: [(56.0, 21.0, 0.0), (57.0, 24.0, 0.0), (45.0, 21.0, -22.0), (19.0, 57.0, -71.0), (58.0, 28.0, 7.0), (58.0, 31.0, 7.0), (59.0, 28.0, 7.0), (59.0, 29.0, 7.0), (60.0, 28.0, 7.0), (58.0, 30.0, 7.0), (43.0, 22.0, -19.0), (65.0, 56.0, 22.0)] }, // blokha
    Costume { width: 31.0, hands: [(27.0, 38.0), (76.0, 36.0)], head: [(59.0, 29.0, 0.0), (58.0, 31.0, 0.0), (45.0, 36.0, -28.0), (22.0, 61.0, -54.0), (63.0, 40.0, 12.0), (64.0, 39.0, 12.0), (64.0, 41.0, 12.0), (64.0, 42.0, 12.0), (64.0, 38.0, 10.0), (64.0, 40.0, 12.0), (52.0, 31.0, -14.0), (63.0, 55.0, 24.0)] }, // mol
    Costume { width: 36.0, hands: [(23.0, 27.0), (73.0, 27.0)], head: [(50.0, 27.0, 0.0), (49.0, 30.0, 0.0), (33.0, 33.0, -33.0), (18.0, 57.0, -62.0), (53.0, 36.0, 0.0), (54.0, 35.0, 0.0), (53.0, 35.0, 0.0), (54.0, 36.0, 0.0), (53.0, 35.0, 0.0), (54.0, 35.0, 0.0), (40.0, 31.0, -24.0), (53.0, 46.0, 20.0)] }, // krot
];

/// Где у рисунка шапки её край (в % высоты ячейки гардероба), по `HATS`; у ведра-подлянки — как у ведра.
const HAT_BRIM: [f32; 8] = [0.0, 76.0, 78.0, 82.0, 89.0, 83.0, 91.0, 81.0];
/// Насколько шапка садится глубже края головы у каждого чушпана, % ячейки.
const HAT_INSET: [f32; 12] = [0.0, 4.0, 2.0, 0.0, 5.0, 1.0, 4.0, 2.0, 1.0, 1.0, 1.0, 2.0];

/// Перевод точки ячейки (x %, y % от левого верха) в смещение от ног в мире; `flip` — смотрит влево.
pub fn cell_point(x: f32, y: f32, flip: bool) -> Vec2 {
    let dx = (x / 100.0 - 0.5) * CELL;
    Vec2::new(if flip { -dx } else { dx }, (307.0 / 320.0 - y / 100.0) * CELL)
}

/// Шапка (ячейка гардероба `hat - 1`) на кадре: смещение края от ног, поворот (рад, как у Bevy), размер и якорь.
pub fn hat_pose(character: usize, hat: usize, frame: usize, flip: bool) -> (Vec2, f32, f32, Anchor) {
    let c = &COSTUMES[character];
    let (x, y, a) = c.head[frame];
    let at = cell_point(x, y - HAT_INSET[character], flip);
    let rot = if flip { a } else { -a }.to_radians();
    (at, rot, c.width / 100.0 * CELL, Anchor(Vec2::new(0.0, 0.5 - HAT_BRIM[hat.min(7)] / 100.0)))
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
    #[cfg(not(target_arch = "wasm32"))]
    running: Vec<(Handle<Image>, bevy::tasks::Task<Image>)>,
    #[cfg(target_arch = "wasm32")]
    running: Vec<(Handle<Image>, web::Slot)>,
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
            let wardrobe = self.alpha.get(&art.props[Sheet::Wardrobe as usize].id())?.as_ref()?;
            put_hat(&mut sil, wardrobe, character, hat);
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
    fn put(&mut self, images: &mut Assets<Image>, h: &Handle<Image>, img: Image) {
        if let Some(slot) = self.alpha.get_mut(&h.id()) {
            *slot = Some(alpha_half(&img));
        }
        let _ = images.insert(h, img);
        self.done += 1;
    }

    /// Картинка из assets/art; `mips` — для того, что рисуется мельче оригинала (атласы, афиши).
    pub fn load(&mut self, path: &str, mips: bool) -> Handle<Image> {
        let path = files::FILES.iter().find(|(p, _)| *p == path).map(|(p, _)| *p).unwrap_or_else(|| panic!("нет файла assets/art/{path}"));
        let h = self.handles.reserve_handle().typed::<Image>();
        self.queue.push_back((h.clone(), path, mips));
        self.total += 1;
        h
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

    /// Всё поставленное уже готово.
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
    img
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
    let rgba = outline_alpha(w, h, 4, 3, sil, OUTLINE_PX).into_iter().flat_map(|a| [255, 255, 255, a]).collect();
    let mut img = rgba_image(w as u32, h as u32, rgba);
    add_mips(&mut img);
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
fn put_hat(sil: &mut [u8], wardrobe: &[u8], character: usize, hat: usize) {
    let (n, pad, pn) = (OUTLINE_CELL, OUTLINE_PAD, OUTLINE_PADDED);
    let k = n as f32 / CELL; // пикселей ячейки в единице мира
    let w = 4 * n;
    let (hc, hr) = ((hat - 1) % 4, (hat - 1) / 4);
    for f in 0..12 {
        let (at, rot, size, anchor) = hat_pose(character, hat, f, false);
        let (fx, fy) = (f % 4 * pn, f / 4 * pn);
        let back = Rot2::radians(-rot);
        for y in 0..pn {
            for x in 0..pn {
                // точка ячейки (с запасом) → единицы мира от ног → координаты на картинке шапки (0..1, y вниз)
                let (cx, cy) = (x as f32 - pad as f32 + 0.5, y as f32 - pad as f32 + 0.5);
                let p = Vec2::new(cx / k - CELL / 2.0, (307.0 / 320.0) * CELL - cy / k);
                let q = back * (p - at) / size + anchor.0;
                let (u, v) = (q.x + 0.5, 0.5 - q.y);
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    continue;
                }
                let a = wardrobe[(hr * n + (v * n as f32) as usize) * w + hc * n + (u * n as f32) as usize];
                let i = (fy + y) * 4 * pn + fx + x;
                sil[i] = sil[i].max(a);
            }
        }
    }
}

/// Прозрачность контура толщиной `r` вокруг непрозрачного: расстояние до фигуры (два прохода
/// с шагом 1 и √2) отдельно в каждой ячейке листа `cols`×`rows`, чтобы не залезть в соседний кадр.
/// Внутри фигуры контур только подбивает полупрозрачный край.
fn outline_alpha(w: usize, h: usize, cols: usize, rows: usize, alpha: &[u8], r: f32) -> Vec<u8> {
    const D: f32 = std::f32::consts::SQRT_2;
    let mut d: Vec<f32> = alpha.iter().map(|&a| if a >= 128 { 0.0 } else { f32::MAX }).collect();
    let (cw, ch) = (w / cols, h / rows);
    for cy in 0..rows {
        for cx in 0..cols {
            let (x0, y0, x1, y1) = (cx * cw, cy * ch, (cx + 1) * cw, (cy + 1) * ch);
            let near = |d: &[f32], x: usize, y: usize, dx: isize, dy: isize, step: f32| -> f32 {
                let (nx, ny) = (x as isize + dx, y as isize + dy);
                if nx < x0 as isize || ny < y0 as isize || nx >= x1 as isize || ny >= y1 as isize { f32::MAX } else { d[ny as usize * w + nx as usize] + step }
            };
            for y in y0..y1 {
                for x in x0..x1 {
                    let v = [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, D), (1, -1, D)].iter().fold(d[y * w + x], |v, &(dx, dy, s)| v.min(near(&d, x, y, dx, dy, s)));
                    d[y * w + x] = v;
                }
            }
            for y in (y0..y1).rev() {
                for x in (x0..x1).rev() {
                    let v = [(1, 0, 1.0), (0, 1, 1.0), (1, 1, D), (-1, 1, D)].iter().fold(d[y * w + x], |v, &(dx, dy, s)| v.min(near(&d, x, y, dx, dy, s)));
                    d[y * w + x] = v;
                }
            }
        }
    }
    alpha.iter().zip(&d).map(|(&a, &d)| if a >= 128 { 255 - a } else { ((r + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8 }).collect()
}

/// Цепочка мип-уровней (среднее 2×2 с учётом прозрачности): атласы рисуются в 2–3 раза мельче и без них рябят.
fn add_mips(img: &mut Image) {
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
        while let Some((h, path, mips)) = ld.queue.pop_front() {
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
            && let Some((h, path, mips)) = ld.queue.pop_front()
        {
            ld.running.push((h, web::start(path, mips)));
        }
        while let Some(i) = ld.running.iter().position(|r| r.1.lock().unwrap().is_some()) {
            let (h, slot) = ld.running.remove(i);
            let (w, hh, levels, data) = slot.lock().unwrap().take().unwrap().unwrap_or_else(|e| panic!("{e}"));
            let mut img = rgba_image(w, hh, vec![0; (w * hh * 4) as usize]);
            img.data = Some(data);
            img.texture_descriptor.mip_level_count = levels;
            img.asset_usage = RenderAssetUsages::RENDER_WORLD;
            img.sampler = ImageSampler::linear();
            ld.put(&mut images, &h, img);
        }
    }
}

/// Картинки в браузере: файл `art-<путь через ->` из корня сайта, распаковка — `createImageBitmap`
/// (вне потока игры), мипы — уменьшением на холсте (он хранит цвет домноженным на прозрачность,
/// как и `add_mips`), пиксели — `getImageData`.
#[cfg(target_arch = "wasm32")]
mod web {
    use std::sync::{Arc, Mutex};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    /// Сюда кладётся готовая картинка (ширина, высота, мип-уровней, RGBA всех уровней подряд) или почему не вышло.
    pub type Slot = Arc<Mutex<Option<Result<(u32, u32, u32, Vec<u8>), String>>>>;

    pub fn start(path: &'static str, mips: bool) -> Slot {
        let slot: Slot = Arc::new(Mutex::new(None));
        let out = slot.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let r = rgba(path, mips).await.map_err(|e| format!("assets/art/{path}: {e:?}"));
            *out.lock().unwrap() = Some(r);
        });
        slot
    }

    async fn rgba(path: &str, mips: bool) -> Result<(u32, u32, u32, Vec<u8>), JsValue> {
        let win = web_sys::window().ok_or("нет window")?;
        // ?v= — новая выкладка не берёт из кэша старые картинки
        let url = format!("art-{}?v={}", path.replace('/', "-"), option_env!("GITHUB_SHA").unwrap_or("dev"));
        let resp: web_sys::Response = JsFuture::from(win.fetch_with_str(&url)).await?.dyn_into()?;
        if !resp.ok() {
            return Err(format!("{url}: HTTP {}", resp.status()).into());
        }
        let blob: web_sys::Blob = JsFuture::from(resp.blob()?).await?.dyn_into()?;
        let opts = web_sys::ImageBitmapOptions::new();
        opts.set_premultiply_alpha(web_sys::PremultiplyAlpha::None);
        opts.set_color_space_conversion(web_sys::ColorSpaceConversion::None);
        let bmp: web_sys::ImageBitmap = JsFuture::from(win.create_image_bitmap_with_blob_and_image_bitmap_options(&blob, &opts)?).await?.dyn_into()?;
        let (w0, h0) = (bmp.width(), bmp.height());
        let doc = win.document().ok_or("нет document")?;
        let layer = |w: u32, h: u32| -> Result<(web_sys::HtmlCanvasElement, web_sys::CanvasRenderingContext2d), JsValue> {
            let c: web_sys::HtmlCanvasElement = doc.create_element("canvas")?.dyn_into()?;
            c.set_width(w);
            c.set_height(h);
            let ctx: web_sys::CanvasRenderingContext2d = c.get_context("2d")?.ok_or("нет 2d")?.dyn_into()?;
            Ok((c, ctx))
        };
        let (mut prev, ctx) = layer(w0, h0)?;
        ctx.draw_image_with_image_bitmap(&bmp, 0.0, 0.0)?;
        bmp.close();
        let mut data = ctx.get_image_data(0.0, 0.0, w0 as f64, h0 as f64)?.data().0;
        // уровни — как в `add_mips`: пополам, пока обе стороны больше 1, не больше 8
        let (mut w, mut h, mut levels) = (w0, h0, 1);
        while mips && w > 1 && h > 1 && levels < 8 {
            (w, h) = (w / 2, h / 2);
            let (c, ctx) = layer(w, h)?;
            ctx.set_image_smoothing_enabled(true);
            ctx.draw_image_with_html_canvas_element_and_dw_and_dh(&prev, 0.0, 0.0, w as f64, h as f64)?;
            data.extend_from_slice(&ctx.get_image_data(0.0, 0.0, w as f64, h as f64)?.data().0);
            prev = c;
            levels += 1;
        }
        Ok((w0, h0, levels, data))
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
    fn every_file_is_known() {
        for c in CHARACTERS {
            file(&format!("cast/{}.webp", c.key));
        }
        for g in crate::minigames::Game::ALL {
            file(&format!("posters/{}.webp", g.info().key));
        }
        assert_eq!(COSTUMES.len(), CHARACTERS.len());
        // шапка Шныря в покое — над головой, в пределах ячейки
        let (at, _, w, _) = hat_pose(0, 2, frame::IDLE, false);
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
