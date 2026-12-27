//! Один комплект текстур для настроек, подвала и обоих стрелковых режимов.
use super::{Opt, Settings, options::RGB};
use bevy::prelude::*;

#[derive(Resource, Default)]
pub struct Reticles {
    pub cross: Handle<Image>,
    pub marks: [Handle<Image>; 2],
    pub guard: Handle<Image>,
    last: String,
}

fn image(mut pixel: impl FnMut(Vec2) -> [u8; 4]) -> Image {
    // Два отсчёта на пиксель интерфейса. Центр текстуры всегда лежит на оси выстрела.
    let mut data = Vec::with_capacity(224 * 224 * 4);
    for y in 0..224 {
        for x in 0..224 {
            let p = (Vec2::new(x as f32, y as f32) - 111.5) * 0.5;
            data.extend(pixel(p));
        }
    }
    let mut img = crate::art::rgba_image(224, 224, data);
    img.sampler = bevy::image::ImageSampler::linear();
    img
}

fn cross(s: &Settings, p: Vec2) -> [u8; 4] {
    use Opt::*;
    let v = |k| s.val(k) as f32;
    let a = p.abs();
    let width = v(Width) * 0.5;
    let dot = p.length() - v(Dot) * 0.5;
    let along = a.max_element() - v(Gap);
    let bars = (a.min_element() - width).max((-along).max(along - v(Size)));
    let d = match s.val(Shape) {
        0 => dot,
        1 => bars,
        2 => (p.length() - v(Size)).abs() - width,
        _ => bars.min(dot),
    };
    let [r, g, b] = [Red, Green, Blue].map(|k| s.val(k) as u8);
    if d <= 0. {
        [r, g, b, 255]
    } else if d <= v(Outline) {
        [0, 0, 0, 255]
    } else {
        [0; 4]
    }
}

pub fn refresh(s: Res<Settings>, mut assets: ResMut<Reticles>, mut images: ResMut<Assets<Image>>) {
    let code = s.code(s.val(Opt::Slot) as usize);
    if assets.last == code {
        return;
    }
    assets.last = code;
    assets.cross = images.add(image(|p| cross(&s, p)));
    // Бирюзовый щит. Пуля дошла, но чужой в домике.
    assets.guard = images.add(image(|p| {
        let shield = |k: f32| p.x.abs() < 32. * k && p.y > -32. * k
            && p.y < 39. * k - p.x.abs() * 0.8;
        [92, 255, 200, if s.on(Opt::Mark) && shield(1.) && !shield(0.8) { 255 } else { 0 }]
    }));
    for (i, (kind, color)) in [(Opt::Mark, Opt::HitColor), (Opt::Head, Opt::HeadColor)].into_iter().enumerate() {
        let [r, g, b] = RGB[s.val(color) as usize];
        assets.marks[i] = images.add(image(|p| {
            let r0 = p.length();
            let show = match s.val(kind) {
                1 => (p.x.abs() - p.y.abs()).abs() < 5. && (22.0..52.0).contains(&r0),
                2 => (37.0..43.0).contains(&r0),
                3 => r0 < 10.,
                _ => false,
            };
            [r, g, b, if show { 255 } else { 0 }]
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry() {
        let mut s = Settings::default();
        s.change(Opt::Shape, 1);
        assert_eq!(cross(&s, Vec2::ZERO)[3], 0);
        assert_eq!(cross(&s, Vec2::X * 8.), [255; 4]);
        assert_eq!(cross(&s, Vec2::new(8., 2.)), [0, 0, 0, 255]);
        s.change(Opt::Shape, 0);
        assert_eq!(cross(&s, Vec2::ZERO), [255; 4]);
        assert_eq!(cross(&s, Vec2::X * 8.)[3], 0);
    }
}
