//! Рисование фонов прямоугольниками в «экранных» координатах 320×180, как в сеттинге:
//! (0,0) = левый верхний угол, y вниз. Удобно переносить рисунки из JS один в один.
use bevy::prelude::*;

use crate::palette::*;

/// Мировая позиция центра прямоугольника (x, y, w, h) в экранных координатах.
pub fn screen_rect_center(x: f32, y: f32, w: f32, h: f32) -> Vec2 {
    Vec2::new(x + w / 2.0 - 160.0, 90.0 - y - h / 2.0)
}

/// Перевод экранной точки (y вниз) в мировую (y вверх, центр экрана 0,0).
pub fn screen_to_world(x: f32, y: f32) -> Vec2 {
    Vec2::new(x - 160.0, 90.0 - y)
}

/// Прямоугольник фона. `z` — слой (фон 0..5, персонажи ~10..12, эффекты 20+, интерфейс в мире 50+).
pub fn rect(commands: &mut Commands, scope: impl Bundle + Clone, x: f32, y: f32, w: f32, h: f32, color: Color, z: f32) -> Entity {
    commands
        .spawn((
            Sprite::from_color(color, Vec2::new(w, h)),
            Transform::from_translation(screen_rect_center(x, y, w, h).extend(z)),
            scope,
        ))
        .id()
}

/// Простое детерминированное «случайное» число, как в сеттинге (seed*16807).
pub struct Lcg(pub u64);
impl Lcg {
    pub fn next(&mut self) -> f32 {
        self.0 = (self.0 * 16807) % 2147483647;
        self.0 as f32 / 2147483647.0
    }
}

/// Небо полосами с дизерингом на границах (без градиентов).
pub fn sky(commands: &mut Commands, scope: impl Bundle + Clone, w: f32, h: f32, cols: &[Color], z: f32) {
    let bh = h / cols.len() as f32;
    for (i, col) in cols.iter().enumerate() {
        let y = (i as f32 * bh).floor();
        rect(commands, scope.clone(), 0.0, y, w, bh.ceil() + 1.0, *col, z);
        if i > 0 {
            let mut x = (i % 2) as f32;
            while x < w {
                rect(commands, scope.clone(), x, y - 1.0, 1.0, 1.0, *col, z + 0.01);
                x += 2.0;
            }
        }
    }
}

/// Звёзды и луна на ночном небе.
pub fn stars(commands: &mut Commands, scope: impl Bundle + Clone, seed: u64, n: usize, max_y: f32, z: f32) {
    let mut r = Lcg(seed);
    for _ in 0..n {
        let x = (r.next() * 320.0).floor();
        let y = (r.next() * max_y).floor();
        rect(commands, scope.clone(), x, y, 1.0, 1.0, Color::srgb(1.0, 0.96, 0.85), z);
    }
}

/// Задник «Двор на районе» во весь экран 320×180: небо, панелька, гаражи, фонарь, асфальт.
/// Асфальт начинается с y = 100 (экранных), игровая зона ниже.
pub fn spawn_yard_backdrop(commands: &mut Commands, scope: impl Bundle + Clone) {
    let s = scope;
    sky(commands, s.clone(), 320.0, 100.0, &[NIGHT, DUSK, PLUM, CORAL, PEACH], 0.0);
    stars(commands, s.clone(), 7, 40, 40.0, 0.1);
    // луна
    rect(commands, s.clone(), 270.0, 10.0, 8.0, 8.0, CREAM, 0.2);
    rect(commands, s.clone(), 272.0, 9.0, 4.0, 10.0, CREAM, 0.2);
    rect(commands, s.clone(), 269.0, 12.0, 10.0, 4.0, CREAM, 0.2);
    let mut r = Lcg(7);
    // дальний дом
    rect(commands, s.clone(), 150.0, 34.0, 120.0, 66.0, PANEL_DARK, 0.5);
    let mut y = 38.0;
    while y < 94.0 {
        let mut x = 154.0;
        while x < 264.0 {
            let lit = r.next() < 0.25;
            rect(commands, s.clone(), x, y, 4.0, 4.0, if lit { LAMP } else { Color::srgb(0.24, 0.22, 0.33) }, 0.6);
            x += 8.0;
        }
        y += 7.0;
    }
    // ближний дом (панелька)
    rect(commands, s.clone(), 6.0, 14.0, 120.0, 86.0, PANEL, 1.0);
    rect(commands, s.clone(), 6.0, 14.0, 120.0, 2.0, Color::srgb(0.65, 0.64, 0.72), 1.05);
    let mut y = 18.0;
    while y < 92.0 {
        rect(commands, s.clone(), 6.0, y + 7.0, 120.0, 1.0, Color::srgb(0.46, 0.46, 0.55), 1.05);
        let mut x = 11.0;
        while x < 120.0 {
            let lit = r.next() < 0.35;
            rect(commands, s.clone(), x, y, 8.0, 6.0, if lit { LAMP } else { Color::srgb(0.23, 0.25, 0.33) }, 1.1);
            if lit {
                rect(commands, s.clone(), x, y + 5.0, 8.0, 1.0, AMBER, 1.11);
            }
            x += 12.0;
        }
        y += 9.0;
    }
    // подъезд
    rect(commands, s.clone(), 54.0, 80.0, 18.0, 20.0, Color::srgb(0.29, 0.25, 0.31), 1.2);
    rect(commands, s.clone(), 56.0, 82.0, 14.0, 18.0, Color::srgb(0.17, 0.14, 0.19), 1.21);
    rect(commands, s.clone(), 51.0, 78.0, 24.0, 2.0, Color::srgb(0.36, 0.32, 0.38), 1.22);
    // гаражи
    rect(commands, s.clone(), 190.0, 72.0, 110.0, 2.0, Color::srgb(0.29, 0.23, 0.23), 1.0);
    let doors = [RUST, STEEL_BLUE, Color::srgb(0.55, 0.54, 0.24), BIN_GREEN];
    for i in 0..4 {
        let x = 192.0 + i as f32 * 27.0;
        rect(commands, s.clone(), x, 74.0, 25.0, 26.0, Color::srgb(0.48, 0.42, 0.40), 1.0);
        rect(commands, s.clone(), x + 3.0, 78.0, 19.0, 22.0, doors[i], 1.01);
        let mut yy = 80.0;
        while yy < 100.0 {
            rect(commands, s.clone(), x + 3.0, yy, 19.0, 1.0, Color::srgba(0.0, 0.0, 0.0, 0.18), 1.02);
            yy += 3.0;
        }
    }
    // фонарь со светом (дизеринг)
    rect(commands, s.clone(), 160.0, 40.0, 2.0, 60.0, Color::srgb(0.16, 0.15, 0.2), 1.3);
    rect(commands, s.clone(), 156.0, 38.0, 10.0, 3.0, Color::srgb(0.16, 0.15, 0.2), 1.3);
    rect(commands, s.clone(), 157.0, 41.0, 8.0, 2.0, LAMP, 1.31);
    // асфальт
    rect(commands, s.clone(), 0.0, 100.0, 320.0, 2.0, CURB, 1.4);
    rect(commands, s.clone(), 0.0, 102.0, 320.0, 78.0, ASPHALT, 1.4);
    let mut r2 = Lcg(11);
    for _ in 0..60 {
        let x = (r2.next() * 320.0).floor();
        let y = 104.0 + (r2.next() * 74.0).floor();
        rect(commands, s.clone(), x, y, 2.0, 1.0, ASPHALT_DARK, 1.41);
    }
    // свет фонаря на асфальте: овальное пятно у основания (дизеринг)
    for yy in 102..122 {
        for xx in 125..=197 {
            let (dx, dy) = ((xx - 161) as f32 / 36.0, (yy - 108) as f32 / 12.0);
            if dx * dx + dy * dy <= 1.0 && (xx + yy) % 3 == 0 {
                rect(commands, s.clone(), xx as f32, yy as f32, 1.0, 1.0, Color::srgba(1.0, 0.88, 0.54, 0.25), 1.42);
            }
        }
    }
}

/// Тёмные шторки за краями экрана 320×180 поверх всего мира: при окне не 16:9
/// и целочисленном масштабе не видно, что творится за кадром.
pub fn spawn_letterbox(commands: &mut Commands) {
    let c = Color::srgb(0.07, 0.06, 0.09);
    for (x, y, w, h) in [(-1160.0, 0.0, 2000.0, 4000.0), (1160.0, 0.0, 2000.0, 4000.0), (0.0, 1090.0, 320.0, 2000.0), (0.0, -1090.0, 320.0, 2000.0)] {
        commands.spawn((Sprite::from_color(c, Vec2::new(w, h)), Transform::from_xyz(x, y, 900.0)));
    }
}
