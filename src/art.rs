//! Пиксельные спрайты: собираются при запуске из текстовых сеток (как в сеттинге).
use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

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
    pub chars: Vec<Handle<Image>>,
    /// None для «Без шапки».
    pub hats: Vec<Option<Handle<Image>>>,
    pub hat_sizes: Vec<UVec2>,
    pub star: Handle<Image>,
    pub zzz: Handle<Image>,
    pub cap: Handle<Image>,
    pub crate_box: Handle<Image>,
    pub shadow: Handle<Image>,
    pub ring: Handle<Image>,
    pub arrow: Handle<Image>,
    pub banana: Handle<Image>,
    pub bucket: Handle<Image>,
    pub can: Handle<Image>,
    pub mud: Handle<Image>,
    /// Галочка «готов» (белая, красится цветом узла или спрайта).
    pub check: Handle<Image>,
}

pub const K: [u8; 3] = [0x1e, 0x1a, 0x22];

pub fn build_art(images: &mut Assets<Image>) -> Art {
    let chars = CHARACTERS.iter().map(|c| make(images, c.grid, c.pal)).collect();
    let mut hats = Vec::new();
    let mut hat_sizes = Vec::new();
    for h in HATS {
        if h.grid.is_empty() {
            hats.push(None);
            hat_sizes.push(UVec2::ZERO);
        } else {
            hats.push(Some(make(images, h.grid, h.pal)));
            let w = h.grid.iter().map(|r| r.len()).max().unwrap_or(0) as u32;
            hat_sizes.push(UVec2::new(w, h.grid.len() as u32));
        }
    }
    let y = [0xff, 0xd6, 0x6b];
    let star = make(images, &[".y.", "yyy", ".y."], &[('y', y)]);
    let zzz = make(images, &["wwww", "..w.", ".w..", "wwww"], &[('w', [0xf1, 0xe9, 0xdf])]);
    let cap = make(
        images,
        &[".kkk.", "kyoyk", "kooyk", "kyook", ".kkk."],
        &[('k', K), ('y', [0xff, 0xd6, 0x6b]), ('o', [0xe0, 0xa9, 0x4a])],
    );
    let crate_box = make(
        images,
        &["kkkkkkkkkkkk", "krrrrrrrrrrk", "krrrrrrrrrrk", "kddddddddddk", "krrrrrrrrrrk", "krrrrrrrrrrk", "kkkkkkkkkkkk"],
        &[('k', K), ('r', [0xa8, 0x57, 0x4a]), ('d', [0x7a, 0x3a, 0x30])],
    );
    let shadow = make(
        images,
        &["..ssssssss..", "ssssssssssss", "..ssssssss.."],
        &[('s', [0x1e, 0x1a, 0x22])],
    );
    let ring = make(
        images,
        &["..wwwwwwww..", "ww........ww", "..wwwwwwww.."],
        &[('w', [255, 255, 255])],
    );
    let arrow = make(images, &["wwwww", ".www.", "..w.."], &[('w', [255, 255, 255])]);
    let banana = make(
        images,
        &["....kk", "...kyk", "kkkyyk", "kyyyk.", ".kkk.."],
        &[('k', K), ('y', [0xf2, 0xd2, 0x4a])],
    );
    let bucket = make(
        images,
        &["..kkkkkk..", ".kbhbbbbk.", ".kbhbbbbk.", "kbbhbbbbbk", "kkkkkkkkkk"],
        &[('k', K), ('b', [0x4f, 0x7c, 0x8a]), ('h', [0x7a, 0xa8, 0xb8])],
    );
    let can = make(
        images,
        &["kkkk", "krrk", "kwwk", "krrk", "kkkk"],
        &[('k', K), ('r', [0xd8, 0x40, 0x40]), ('w', [0xf0, 0xec, 0xe6])],
    );
    let mud = make(images, &[".mm.", "mmmm", ".m.."], &[('m', [0x6b, 0x5a, 0x4a])]);
    // в подмножестве Unifont нет ✓ — рисуем
    let check = make(images, &["......w", ".....ww", "w...ww.", "ww.ww..", ".www...", "..w...."], &[('w', [255, 255, 255])]);
    Art { chars, hats, hat_sizes, star, zzz, cap, crate_box, shadow, ring, arrow, banana, bucket, can, mud, check }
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
