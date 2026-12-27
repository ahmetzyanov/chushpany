//! Вырезки листа balkon.webp. Пишет tools/balkon.cjs — руками не править.
use crate::space::Cut;
use bevy::math::Vec2;

pub const LEAF: Vec2 = Vec2::new(2048., 2688.);
pub const WALL_DARK: Cut = [733.0, 1245.0, 1053.0, 1509.0];
pub const WALL_LIT: Cut = [339.0, 1482.0, 659.0, 1746.0];
pub const WALL_CAT: Cut = [5.0, 1555.0, 325.0, 1819.0];
pub const WALL_TV: Cut = [1063.0, 1309.0, 1383.0, 1573.0];
pub const WALL_FOIL: Cut = [669.0, 1519.0, 989.0, 1783.0];
pub const WALL_MAN: Cut = [335.0, 1756.0, 655.0, 2020.0];
pub const WALL_BLIND: Cut = [5.0, 1829.0, 325.0, 2093.0];
pub const DOOR_DARK: Cut = [1393.0, 1347.0, 1713.0, 1611.0];
pub const DOOR_LIT: Cut = [999.0, 1583.0, 1319.0, 1847.0];
pub const GROUND_NET: Cut = [1693.0, 601.0, 2013.0, 991.0];
pub const GROUND_LIT: Cut = [463.0, 845.0, 783.0, 1235.0];
pub const ENTRY: Cut = [793.0, 845.0, 1113.0, 1235.0];
pub const CORNICE: Cut = [665.0, 1793.0, 985.0, 1917.0];
pub const RAIL_SLATE: Cut = [1723.0, 1347.0, 2043.0, 1467.0];
pub const RAIL_BARS: Cut = [1723.0, 1477.0, 2043.0, 1597.0];
pub const RAIL_WOOD: Cut = [1723.0, 1607.0, 2043.0, 1727.0];
pub const RAIL_NEST: Cut = [1329.0, 1621.0, 1649.0, 1741.0];
pub const SLAB: Cut = [1659.0, 1737.0, 1979.0, 1755.0];
pub const CANOPY: Cut = [207.0, 423.0, 607.0, 459.0];
pub const BOX_SIDE: Cut = [207.0, 191.0, 703.0, 379.0];
pub const BOX_END: Cut = [1064.0, 2491.0, 1248.0, 2679.0];
pub const BOX_TOP: Cut = [713.0, 191.0, 1209.0, 375.0];
pub const BLOCK_SIDE: Cut = [1123.0, 981.0, 1491.0, 1073.0];
pub const BLOCK_TOP: Cut = [1501.0, 1001.0, 1869.0, 1073.0];
pub const BLOCK_END: Cut = [1950.0, 1877.0, 2022.0, 1969.0];
pub const KIOSK_FRONT: Cut = [5.0, 667.0, 453.0, 875.0];
pub const KIOSK_SIDE: Cut = [1814.0, 2161.0, 2038.0, 2369.0];
pub const KIOSK_SIGN: Cut = [207.0, 389.0, 679.0, 413.0];
pub const AWNING: Cut = [1501.0, 1083.0, 1861.0, 1147.0];
pub const ROOF: Cut = [713.0, 385.0, 1193.0, 657.0];
pub const GATE_RED: Cut = [1612.0, 1983.0, 1884.0, 2151.0];
pub const GATE_BLUE: Cut = [1564.0, 2161.0, 1804.0, 2329.0];
pub const TIN: Cut = [1282.0, 2075.0, 1554.0, 2243.0];
pub const TIN_ROOF: Cut = [889.0, 667.0, 1193.0, 803.0];
pub const GABLE: Cut = [1725.0, 508.0, 1997.0, 564.0];
pub const BUS_SIDE: Cut = [5.0, 479.0, 549.0, 657.0];
pub const BUS_FACE: Cut = [550.0, 2487.0, 750.0, 2665.0];
pub const BUS_TAIL: Cut = [273.0, 2502.0, 473.0, 2680.0];
pub const BUS_ROOF: Cut = [207.0, 5.0, 751.0, 181.0];
pub const CRATE_X: Cut = [559.0, 469.0, 703.0, 613.0];
pub const CRATE_Z: Cut = [1879.0, 151.0, 2023.0, 295.0];
pub const CRATE_UP: Cut = [1548.0, 2508.0, 1692.0, 2652.0];
pub const BIN_FRONT: Cut = [1258.0, 2569.0, 1382.0, 2681.0];
pub const BIN_LID: Cut = [1736.0, 2379.0, 1860.0, 2483.0];
pub const BIN_OPEN: Cut = [1840.0, 2493.0, 1964.0, 2597.0];
pub const CAR_SIDE: Cut = [761.0, 5.0, 1193.0, 69.0];
pub const CAR_FACE: Cut = [1871.0, 1083.0, 2039.0, 1147.0];
pub const CAR_TAIL: Cut = [854.0, 2619.0, 1022.0, 2683.0];
pub const CAR_HOOD: Cut = [1894.0, 1983.0, 2038.0, 2151.0];
pub const CAR_ROOF: Cut = [1879.0, 5.0, 2039.0, 141.0];
pub const CAR_WINDOWS: Cut = [1211.0, 2253.0, 1451.0, 2309.0];
pub const CAR_GLASS: Cut = [1879.0, 1001.0, 2023.0, 1073.0];
pub const HUB: Cut = [1064.0, 2382.0, 1160.0, 2478.0];
pub const TREAD: Cut = [1879.0, 305.0, 2023.0, 353.0];
pub const TYRE: Cut = [1517.0, 883.0, 1661.0, 919.0];
pub const TYRE_PAINT: Cut = [1517.0, 929.0, 1661.0, 965.0];
pub const CARPET: Cut = [1329.0, 1751.0, 1649.0, 1955.0];
pub const CABINET: Cut = [1847.0, 1157.0, 2039.0, 1317.0];
pub const CABINET_SIDE: Cut = [1450.0, 2503.0, 1538.0, 2663.0];
pub const CABINET_TOP: Cut = [5.0, 2583.0, 197.0, 2671.0];
pub const FENCE: Cut = [5.0, 885.0, 389.0, 1053.0];
pub const HEDGE: Cut = [463.0, 667.0, 879.0, 835.0];
pub const CROWN: Cut = [1702.0, 2508.0, 1830.0, 2636.0];
pub const BENCH: Cut = [995.0, 1857.0, 1315.0, 2041.0];
pub const LAMP: Cut = [5.0, 5.0, 197.0, 469.0];
pub const BOOTH: Cut = [1203.0, 601.0, 1683.0, 873.0];
pub const BOILER: Cut = [1219.0, 5.0, 1715.0, 261.0];
pub const CHIMNEY: Cut = [1461.0, 2253.0, 1541.0, 2493.0];
pub const SLIDE: Cut = [399.0, 1245.0, 723.0, 1472.0];
pub const SWING: Cut = [5.0, 1329.0, 329.0, 1545.0];
pub const ROCKET: Cut = [870.0, 2382.0, 1054.0, 2609.0];
pub const MUSHROOM: Cut = [1211.0, 2319.0, 1449.0, 2481.0];
pub const GRASS: Cut = [335.0, 2030.0, 635.0, 2330.0];
pub const SLABS: Cut = [5.0, 1063.0, 389.0, 1319.0];
pub const KERB: Cut = [1501.0, 981.0, 1621.0, 991.0];
pub const HOPSCOTCH: Cut = [1725.0, 5.0, 1869.0, 389.0];
pub const CHALK: Cut = [929.0, 2164.0, 1201.0, 2372.0];
pub const HATCH: Cut = [1952.0, 1765.0, 2032.0, 1845.0];
pub const PATCH: Cut = [665.0, 1927.0, 985.0, 2151.0];
pub const RUG: Cut = [1219.0, 271.0, 1715.0, 591.0];
pub const BOOMBOX: Cut = [1501.0, 1157.0, 1837.0, 1337.0];
pub const BOOMBOX_SIDE: Cut = [760.0, 2487.0, 844.0, 2667.0];
pub const BOARD_BLUE: Cut = [761.0, 79.0, 1145.0, 167.0];
pub const BOARD_RED: Cut = [1123.0, 883.0, 1507.0, 971.0];
pub const TURF: Cut = [5.0, 2103.0, 305.0, 2403.0];
pub const INSIDE: Cut = [1123.0, 1083.0, 1491.0, 1299.0];
/// Надписи на `GROUND_NET`: вырезка и её место на стене, в точках от левого верха.
pub const SAYINGS: [(Cut, Cut); 10] = [
    ([5.0, 2413.0, 272.0, 2480.0], [11.0, 234.0, 278.0, 301.0]),
    ([1725.0, 399.0, 2022.0, 498.0], [9.0, 223.0, 306.0, 322.0]),
    ([1325.0, 1965.0, 1602.0, 2065.0], [17.0, 225.0, 294.0, 325.0]),
    ([995.0, 2051.0, 1272.0, 2154.0], [9.0, 225.0, 286.0, 328.0]),
    ([595.0, 2379.0, 860.0, 2477.0], [13.0, 225.0, 278.0, 323.0]),
    ([315.0, 2340.0, 585.0, 2406.0], [25.0, 233.0, 295.0, 299.0]),
    ([1659.0, 1765.0, 1942.0, 1867.0], [13.0, 225.0, 296.0, 327.0]),
    ([645.0, 2161.0, 919.0, 2259.0], [11.0, 225.0, 285.0, 323.0]),
    ([645.0, 2269.0, 916.0, 2369.0], [13.0, 225.0, 284.0, 325.0]),
    ([1659.0, 1877.0, 1940.0, 1973.0], [9.0, 225.0, 290.0, 321.0]),
];
/// Надписи на `BOX_SIDE`: вырезка и её место на стене, в точках от левого верха.
pub const BOX_SAYINGS: [(Cut, Cut); 2] = [
    ([282.0, 2416.0, 540.0, 2492.0], [123.0, 53.0, 381.0, 129.0]),
    ([5.0, 2490.0, 263.0, 2573.0], [123.0, 53.0, 381.0, 136.0]),
];
/// Надписи на `BOOTH`: вырезка и её место на стене, в точках от левого верха.
pub const BOOTH_SAYINGS: [(Cut, Cut); 2] = [
    ([1258.0, 2491.0, 1440.0, 2559.0], [283.0, 107.0, 465.0, 175.0]),
    ([1551.0, 2339.0, 1726.0, 2498.0], [281.0, 83.0, 456.0, 242.0]),
];
