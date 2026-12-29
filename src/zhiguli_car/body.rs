//! Два старших бита в числе тюнинга задают кузов. И в гонке, и при подключении
//! посреди посадки номер модели восстанавливается без дополнительных сетевых полей.
use bevy::prelude::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Body {
    #[default]
    Zhiguli,
    Bukhanka,
    Gazelle,
    Niva,
}

impl Body {
    pub const ALL: [Self; 4] = [Self::Zhiguli, Self::Bukhanka, Self::Gazelle, Self::Niva];

    pub fn of(seed: u16) -> Self {
        Self::ALL[(seed >> 14) as usize]
    }

    pub fn with_seed(self, seed: u16) -> u16 {
        (seed & 0x3fff) | ((self as u16) << 14)
    }

    /// Каждую четвёрку перемешиваем отдельно, в том числе неполную на старте гонки.
    pub fn distribute(seeds: &mut [u16]) {
        for group in seeds.chunks_mut(Self::ALL.len()) {
            let mut bag = Self::ALL;
            for (i, seed) in group.iter_mut().enumerate() {
                let j = i + (*seed as usize * (bag.len() - i) >> 16);
                bag.swap(i, j);
                *seed = bag[i].with_seed(*seed);
            }
        }
    }

    /// Смещение передней части салона вместе с дверями, местами и приборами.
    /// Метры, оси мира. Все кузова вписаны в один игровой габарит HULL.
    pub fn cab(self) -> Vec3 {
        match self {
            Self::Zhiguli => Vec3::ZERO,
            Self::Bukhanka => Vec3::new(1.04, 0., 0.39),
            Self::Gazelle => Vec3::new(0.61, 0., 0.31),
            Self::Niva => Vec3::new(0., 0., 0.105),
        }
    }

    /// Стёкла зеркал в осях машины, м: середина и размер. Первое в салоне, дальше левое и правое — они едут с дверью.
    pub fn mirrors(self) -> [(Vec3, Vec2); 3] {
        let cab = self.cab();
        let side = |k: f32| match self {
            Self::Zhiguli => (Vec3::new(0.554, 0.875 * k, 1.035), Vec2::new(0.132, 0.076)),
            _ => {
                let (y, tall) = if self.van() { (0.956, 0.216) } else { (0.9, 0.09) };
                (Vec3::new(cab.x + 0.546, y * k, self.profile().belt + 0.1), Vec2::new(0.142, tall))
            }
        };
        [(cab + Vec3::new(0.196, 0., 1.285), Vec2::new(0.224, 0.064)), side(1.), side(-1.)]
    }

    pub fn roof(self) -> f32 {
        match self {
            Self::Zhiguli => 1.425,
            Self::Bukhanka => 2.07,
            Self::Gazelle => 2.19,
            Self::Niva => 1.61,
        }
    }

    pub fn van(self) -> bool {
        matches!(self, Self::Bukhanka | Self::Gazelle)
    }

    pub fn headlight(self) -> (f32, f32) {
        match self {
            Self::Zhiguli => (0.68, 0.52),
            Self::Bukhanka => (0.91, 0.555),
            Self::Gazelle => (0.78, 0.57),
            Self::Niva => (0.715, 0.56),
        }
    }

    pub fn taillight(self) -> (f32, f32) {
        match self {
            Self::Zhiguli => (0.7, 0.58),
            Self::Bukhanka => (0.77, 0.64),
            Self::Gazelle => (0.92, 0.69),
            Self::Niva => (0.76, 0.695),
        }
    }

    pub fn palette(self) -> &'static [u8] {
        match self {
            // Молочный, серый, защитный, песочный, серо-голубой, светло-серый.
            Self::Bukhanka => &[0, 1, 14, 15, 16, 17],
            // Фургоны и маршрутки: белый, серебро, красный, синий, охра, тёмно-синий.
            Self::Gazelle => &[0, 1, 7, 10, 17, 18, 19],
            Self::Zhiguli | Self::Niva => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19],
        }
    }
}
