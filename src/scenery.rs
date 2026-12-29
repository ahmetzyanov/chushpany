//! Рисование фонов прямоугольниками в «экранных» координатах 320×180, как в сеттинге:
//! (0,0) = левый верхний угол, y вниз. Удобно переносить рисунки из JS один в один.
use bevy::prelude::*;


/// Рисованный фон во весь экран 320×180 (assets/art/maps/{key}.webp), слой 0.
/// Картинку берёт из `ArtLoader` командой: системам не нужен лишний параметр.
pub fn backdrop(commands: &mut Commands, key: &'static str, scope: impl Bundle) -> Entity {
    let e = commands.spawn((Sprite { custom_size: Some(Vec2::new(320.0, 180.0)), ..default() }, Transform::default(), scope)).id();
    commands.queue(move |w: &mut World| {
        let Some(image) = w.get_resource_mut::<crate::art::ArtLoader>().map(|mut ld| ld.map(key)) else { return };
        if let Some(mut s) = w.get_mut::<Sprite>(e) {
            s.image = image;
        }
    });
    e
}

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


/// Тёмные шторки за краями экрана 320×180 поверх всего мира: при окне не 16:9
/// и целочисленном масштабе не видно, что творится за кадром.
pub fn spawn_letterbox(camera: &mut ChildSpawnerCommands) {
    let c = Color::srgb(0.07, 0.06, 0.09);
    for (x, y, w, h) in [(-1160.0, 0.0, 2000.0, 4000.0), (1160.0, 0.0, 2000.0, 4000.0), (0.0, 1090.0, 320.0, 2000.0), (0.0, -1090.0, 320.0, 2000.0)] {
        // в объёме поля висят у камеры за спиной: зеркалам их видеть незачем
        camera.spawn((Sprite::from_color(c, Vec2::new(w, h)), Transform::from_xyz(x, y, 900.0), bevy::camera::visibility::RenderLayers::layer(crate::mirrors::EYES)));
    }
}
