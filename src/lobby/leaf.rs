//! Вырезки листа `podval.webp`: пишет tools/podval.py, руками не править.
use bevy::math::Vec2;

use crate::space::Cut;

pub const LEAF: Vec2 = Vec2::new(2048., 2112.);
pub const FLOOR: Cut = [4., 940., 1676., 1312.];
pub const WALL: Cut = [4., 4., 1004., 524.];
pub const BRICKS: Cut = [4., 532., 644., 932.];
pub const LEATHER: Cut = [959., 1648., 1259., 1848.];
pub const ENAMEL: Cut = [1267., 1648., 1387., 1848.];
pub const RUST: Cut = [572., 1648., 772., 1908.];
pub const STAIRWELL: Cut = [1253., 1320., 1493., 1620.];
pub const FRIDGE: Cut = [1012., 4., 1272., 434.];
pub const BOARD: Cut = [759., 1320., 1245., 1622.];
pub const POSTER: Cut = [508., 1320., 751., 1638.];
pub const PHOTO: Cut = [990., 1936., 1150., 2064.];
pub const WINDOW: Cut = [4., 1936., 432., 2108.];
pub const GATE: Cut = [1280., 4., 1470., 424.];
pub const PLANKS: Cut = [4., 1648., 564., 1928.];
pub const CRATE: Cut = [514., 1936., 658., 2080.];
pub const CRATE_UP: Cut = [666., 1936., 810., 2080.];
pub const RUG: Cut = [4., 1320., 500., 1640.];
pub const BOOMBOX: Cut = [1598., 1648., 1934., 1828.];
pub const TREAD: Cut = [1158., 1936., 1302., 1984.];
pub const TYRE: Cut = [1310., 1936., 1454., 1972.];
pub const TANK: Cut = [1395., 1648., 1518., 1848.];
pub const PANTS: Cut = [818., 1936., 982., 2074.];
pub const SOCK_A: Cut = [440., 1936., 506., 2101.];
pub const SOCK_B: Cut = [1526., 1648., 1590., 1830.];
pub const TOWEL: Cut = [780., 1648., 951., 1896.];
pub const WHITE: Cut = [1462., 1936., 1474., 1948.];
