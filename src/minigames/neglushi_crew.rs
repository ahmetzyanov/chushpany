//! Люди «Не глуши»: ходьба, зацеп, падения, вещи и рука. Правило одно на всё: навёл точку и держишь ЛКМ — дело идёт,
//! водишь мышью — идёт быстрее. Со стволом в лапах ЛКМ стреляет, а берутся за дело на E. Кто в машине, тот живёт в её осях: место на полу не едет, как бы она ни повернула.
use super::road::{Ground as Soil, HALF, Kind, What};
use super::posts::slab;
use super::van::*;
use super::*;

#[path = "neglushi_team.rs"]
mod team;
#[path = "neglushi_throw.rs"]
mod toss;
#[cfg(test)]
#[path = "neglushi_crew_tests.rs"]
mod tests;

/// Чушпан ростом меньше метра: радиус и высота глаз.
pub(super) const R: f32 = 0.21;
pub(super) const EYE: f32 = moves::EYE / METRE;
/// Шаг, м/с. Бегом выходит 18 км/ч.
const WALK: f32 = SPEED / METRE;
/// Докуда достаёт рука от глаз.
const REACH: f32 = 1.6;
/// Насколько точка прицела может промахнуться мимо того, за что берёшься, рад.
const LOOSE: f32 = 0.1;
/// Мышь стоит столько — рука работает сама, вполсилы.
const IDLE: f32 = 0.12;
/// Пока рука работает, голова идёт за ней вчетверо медленнее.
pub(super) const LAZY: f32 = 0.25;
/// Ноги висящего: на подножке, глаза — вровень со стеклом.
pub(super) const STEP: f32 = 0.55;
/// Лестница: где на ней висят, в осях машины; крыша: высота настила и докуда по нему ходят.
pub(super) const LADDER: Vec2 = Vec2::new(crate::zhiguli_car::van::LADDER, -1.2);
pub(super) const ROOF: f32 = crate::zhiguli_car::van::ROOF;
const DECK: (Vec2, Vec2) = (Vec2::new(-1.72, -0.55), Vec2::new(0.55, 0.55));
/// Лезет, м/с.
const CLIMB: f32 = 1.5;
/// Ручки дверей и где они на полотне.
pub(super) const GRAB: (f32, f32) = (0.83, 1.1);

/// Обгон, при котором ещё можно схватиться; быстрее — рука срывается.
const CATCH_UP: f32 = 4.2;
/// С такой скорости падают, а не спрыгивают.
const TUMBLE: f32 = 4.6;
/// Сколько держать кнопку, с: поднять лежачего аптечкой, втащить в машину.
const HEAL: f32 = 2.;
const PULL: f32 = 1.2;
/// Дальше стольких метров позади фургона пеший уже отстал.
const ASTRAY: f32 = 170.;
/// Сколько в кузове держат ноги и сколько — рука, м/с².
const FEET: f32 = 3.3;
const HOLD: f32 = 8.;
/// Скачок взгляда за такт, который уже не рука.
pub(super) const REGRIP: f32 = 0.7;
/// Метров руки на радиан мыши.
const ARM: f32 = 1.15;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Stand {
    /// Пешком: место — в мире.
    Ground,
    /// В кузове, в осях машины.
    Aboard,
    /// 0 и 1 — водитель и пассажир, 2..5 — в кузове, лицом назад.
    Seat(u8),
    Hang(u8),
    /// На лестнице на правом борту: насколько поднялся — `Mate::rung`. На крыше, в осях машины.
    Ladder,
    Roof,
}

/// За что можно взяться. Первые держат, пока не отпустишь; последние случаются сразу.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Hold {
    Handle(u8),
    Key,
    Battery,
    Wire,
    Bumper(u8),
    Glove,
    Panel(super::cabin::Control),
    Desk(super::hall::Desk),
    Pump,
    Jack(u8),
    Nuts(u8),
    /// Колесо ржавой машины: номер вещи.
    Bolts(u16),
    Lamp(u8),
    Glass,
    Filler,
    Radiator,
    Hood,
    Bar(u8),
    /// За тело тянут, за крест над ним лечат.
    Mate(u8),
    Heal(u8),
    /// Короткий щелчок поднимает ящик с пола, удержание придерживает его до конца поворота.
    Brace(u16),
    /// Держит оторванную дверь в проёме; второй забивает пальцы.
    Fit(u8),
    Pins(u8),
    // сразу
    PutJack(u8),
    Off(u8),
    Mount(u8),
    Take(u16),
    /// Повесить колесо на заднюю дверь (`SPARE`), вернуть пособие в карман (`POCKET`).
    Stow(u8),
    Sit(u8),
    /// Дёрнуть рычаг игрового автомата.
    Slot(u8),
    /// Отдать товарищу то, что в лапах.
    Give(u8),
}

/// Что сделает E у машины.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Hop {
    /// Две лапы на свободное место заднего бампера.
    Push(u8),
    /// Повиснуть снаружи на двери.
    Cling(u8),
    /// Через проём внутрь; наружу на землю; с двери прочь; с сиденья в кузов.
    In(u8),
    Out(u8),
    Off,
    Up,
    /// На лестницу: с земли — на нижнюю ступеньку, с крыши — на верхнюю.
    Rungs,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum At {
    World,
    Cargo,
    /// Закреплено: `SPARE` или `POCKET`.
    Rack(u8),
    Hands(u8),
    Gone,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Thing {
    pub ware: Ware,
    pub at: At,
    pub pos: Vec2,
    pub vel: Vec2,
    pub z: f32,
    pub vz: f32,
    pub yaw: f32,
    /// Сколько прокатилось: колесо.
    pub roll: f32,
    /// Прикручено к ржавой машине: 1 — намертво.
    pub bolts: f32,
    /// Лежит на полке или на столе: `z` — её высота, пока не возьмут.
    pub still: bool,
    /// Чья рука бросила вещь. До первого приземления можно сбить с ног, но не себя.
    pub thrown: Option<u8>,
    /// Зеркало и регулировка принадлежат именно этой оторванной двери.
    pub mirror: Option<Vec2>,
}

impl Thing {
    pub fn new(ware: Ware, at: At, pos: Vec2) -> Self {
        Thing { ware, at, pos, vel: Vec2::ZERO, z: 0., vz: 0., yaw: pos.x * 1.7 + pos.y, roll: 0., bolts: 0., still: false, thrown: None, mirror: None }
    }
}

impl Ware {
    /// Занимает обе руки и в слот не лезет: с ним за ручку не взяться.
    pub fn big(self) -> bool {
        matches!(self, Ware::Wheel(_) | Ware::Door(..) | Ware::Case(..))
    }
    /// Радиус, на который вещь никого в себя не пускает, м.
    pub fn wide(self) -> f32 {
        match self {
            Ware::Case(..) => 0.19,
            Ware::Wheel(_) => 0.3,
            Ware::Door(..) => 0.35,
            Ware::Can(_) => 0.14,
            Ware::Gun(..) => 0.12,
            _ => 0.1,
        }
    }
    /// Двуручный ствол: в слот лезет, но с двери из него не стрелять.
    pub fn long(self) -> bool {
        matches!(self, Ware::Gun(Weapon::Ak | Weapon::Rifle, _))
    }
    /// Во сколько раз медленнее с ним идти.
    fn load(self) -> f32 {
        match self {
            Ware::Case(..) => 0.72,
            Ware::Wheel(_) => 0.78,
            Ware::Door(..) => 0.7,
            Ware::Can(k) | Ware::Water(k) => 0.94 - 0.1 * k,
            _ => 1.,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Mate {
    /// Едет. Ботов в экипаже нет, поэтому их номера пустуют.
    pub on: bool,
    pub stand: Stand,
    /// Метры: в мире или в осях машины — смотря где стоит.
    pub pos: Vec2,
    /// Инерция помимо ног, там же.
    pub vel: Vec2,
    /// Как быстро идёт на самом деле: по ней шагают ноги.
    pub pace: Vec2,
    pub m: Moves,
    /// Куда смотрит, в мире.
    pub look: Vec2,
    /// Последний взгляд с провода и ход руки, рад и рад/с.
    raw: Option<Vec2>,
    pub d: Vec2,
    pub hand: Vec2,
    turn: Vec2,
    /// Работает рукой прямо сейчас. Мышь стоит уже столько секунд.
    pub works: bool,
    idle: f32,
    pub grip: Option<Hold>,
    /// Взялся на E: держит, пока не нажмёт снова. Иначе — пока зажата ЛКМ.
    pub firm: bool,
    /// Этим нажатием уже взялся за дело: подобранный автомат не стреляет, пока кнопку не отпустят.
    pub spent: bool,
    /// Насколько продвинулось то, что делает рука, 0..1; наклон канистры — здесь же.
    pub work: f32,
    /// Что в лапах и что в трёх слотах. То, что в лапах, из слота не пропадает; колесо и дверь — только в лапах.
    pub item: Option<u16>,
    pub bag: [Option<u16>; 3],
    pub knife: bool,
    pub arms: Arms,
    pub shot: Option<f32>,
    /// Лежит, пока не поднимут аптечкой.
    pub down: bool,
    pub blow: Blow,
    /// Отстал и голосует впереди.
    pub away: bool,
    /// Проехали мимо голосующего: сколько секунд назад.
    lost: f32,
    /// Занесло песком, 0..1: на единице буря забирает.
    pub sand: f32,
    /// Пересаживается.
    pub busy: f32,
    /// Насколько поднялся по лестнице, 0..1.
    pub rung: f32,
    /// Монеты в кармане.
    pub coins: u32,
    /// Насколько отвёл лапу и сколько ещё длится движение после броска.
    pub wind: f32,
    pub follow: f32,
    cancelled: bool,
    /// Повис, не отпуская «вперёд»: внутрь пойдёт, только когда нажмёт заново.
    eager: bool,
}

impl Mate {
    pub fn new(on: bool, stand: Stand, pos: Vec2, yaw: f32) -> Self {
        Mate {
            on,
            stand,
            pos,
            vel: Vec2::ZERO,
            pace: Vec2::ZERO,
            m: Moves { ground: true, ..default() },
            look: Vec2::new(yaw, -0.05),
            raw: None,
            d: Vec2::ZERO,
            hand: Vec2::ZERO,
            turn: Vec2::ZERO,
            works: false,
            idle: 0.,
            grip: None,
            firm: false,
            spent: false,
            work: 0.,
            item: None,
            bag: [None; 3],
            knife: false,
            arms: Arms::new(Weapon::Knife),
            shot: None,
            down: false,
            blow: default(),
            away: false,
            lost: 0.,
            sand: 0.,
            busy: 0.,
            rung: 0.,
            coins: 0,
            wind: 0.,
            follow: 0.,
            cancelled: false,
            eager: false,
        }
    }
    pub fn paid(self, coins: u32) -> Self {
        Mate { coins, ..self }
    }
    /// Голосовал, а проехали мимо: сколько из двух секунд вышло, прежде чем встанет дальше по дороге.
    pub fn late(&self) -> f32 {
        self.lost / 2.
    }
    /// На машине или в ней: место — в её осях.
    pub fn rides(&self) -> bool {
        self.stand != Stand::Ground
    }
    /// Ноги над землёй или над полом, м.
    pub fn feet(&self) -> f32 {
        let up = self.m.z / METRE;
        match self.stand {
            Stand::Ground => up,
            Stand::Aboard => FLOOR + up,
            Stand::Seat(_) => FLOOR,
            Stand::Hang(_) => STEP,
            Stand::Ladder => STEP + self.rung * (ROOF - STEP),
            Stand::Roof => ROOF + up,
        }
    }
    pub fn tall(&self) -> f32 {
        match self.stand {
            _ if self.down => 0.24,
            Stand::Seat(_) => 1.515 - FLOOR,
            _ => EYE - self.m.sink / METRE,
        }
    }
}

/// Сколько мест: два в кабине и три в кузове, спиной к ним.
pub(super) const SEATS: u8 = 5;
/// Кузов начинается за лавкой: дальше к кабине не пройти ни ногам, ни вещам.
pub(super) const WALL: f32 = -0.76;
/// Крепления: колесо снаружи на правой задней створке, пособие в кармане на левом борту.
pub(super) const SPARE: u8 = 3;
pub(super) const POCKET: u8 = 0;
/// Запаска на створке: доля от петли, вынос наружу и высота. Карман: середина в осях машины.
pub(super) const SPARE_AT: (f32, f32, f32) = (0.47, 0.115, 0.8);
pub(super) const POCKET_AT: Vec3 = Vec3::new(-1.12, 0.67, 1.06);

pub(super) fn seat(k: u8) -> Vec2 {
    match k {
        0 => Vec2::new(0.51, 0.36),
        1 => Vec2::new(0.51, -0.36),
        _ => Vec2::new(-0.3, (k as f32 - 3.) * -0.47),
    }
}
/// Глаза сидящего: чуть из-за спинки, куда бы он ни сидел лицом.
pub(super) fn seat_eye(k: u8) -> Vec2 {
    seat(k) - Vec2::X * if k < 2 { 0.14 } else { -0.14 }
}

/// Где висят на двери: первый — ближе к ручке, второй — к петлям.
pub(super) fn hook(k: u8, angle: f32, second: bool) -> Vec2 {
    FRAMES[k as usize].at(angle, if second { 0.36 } else { 0.8 }, 0.24)
}

/// С крыши — на землю у ближнего борта.
fn overboard(p: Vec2) -> Vec2 {
    let out = |x: f32, far: f32| if x < 0. { -far } else { far };
    let far = HULL + R + 0.05;
    if p.x.abs() / HULL.x > p.y.abs() / HULL.y { Vec2::new(out(p.x, far.x), p.y) } else { Vec2::new(p.x, out(p.y, far.y)) }
}

/// Какая задняя створка закрывает это место.
fn leaf(y: f32) -> usize {
    if y > 0. { 2 } else { 3 }
}

impl Run {
    pub fn ware(&self, i: usize) -> Option<Ware> {
        self.crew[i].item.map(|k| self.things[k as usize].ware)
    }
    /// Где закреплённая вещь: место в осях машины.
    pub fn rack(&self, n: u8) -> Vec3 {
        if n == POCKET {
            return POCKET_AT;
        }
        let (part, out, z) = SPARE_AT;
        FRAMES[n as usize].at(self.van.doors[n as usize].angle, part, out).extend(z)
    }
    pub fn racked(&self, n: u8) -> Option<usize> {
        self.things.iter().position(|t| t.at == At::Rack(n))
    }
    /// Аптечка при нём, в лапах или в слоте.
    pub fn medkit(&self, i: usize) -> Option<u16> {
        self.crew[i].bag.iter().flatten().copied().find(|&k| self.things[k as usize].ware == Ware::Medkit)
    }
    /// Отстал: голосует впереди или пешком далеко позади.
    pub fn astray(&self, i: usize) -> bool {
        let m = &self.crew[i];
        m.away || !m.rides() && self.road.find(m.pos).d < self.van.spot.d - ASTRAY
    }
    /// Читает пособие: оно в лапах, и они ничем не заняты. ЛКМ тогда листает (это дело экрана), E — убирает.
    pub fn reads(&self, i: usize) -> bool {
        self.crew[i].grip.is_none() && self.crew[i].stand != Stand::Seat(0) && !self.crew[i].down && self.ware(i) == Some(Ware::Book)
    }
    /// Где чушпан, в мире.
    pub fn spot(&self, i: usize) -> Vec2 {
        let m = &self.crew[i];
        if m.rides() { self.van.world(m.pos) } else { m.pos }
    }
    /// Точка над землёй, которая не едет с машиной, — в её осях.
    pub fn off(&self, p: Vec2, z: f32) -> Vec3 {
        self.van.inside(p.extend(self.road.up(p) + z))
    }
    /// Глаз и взгляд в мире: кто в машине, наклоняется вместе с ней.
    pub fn ray(&self, i: usize, look: Vec2) -> (Vec3, Vec3) {
        let (m, v) = (&self.crew[i], &self.van);
        if m.rides() {
            return (v.out(self.eye(i).0), v.axes() * look_dir(look - Vec2::X * v.yaw));
        }
        (m.pos.extend(self.road.up(m.pos) + m.feet() + m.tall()), look_dir(look))
    }
    /// Глаз и взгляд в осях машины.
    pub fn eye(&self, i: usize) -> (Vec3, Vec2) {
        let m = &self.crew[i];
        if !m.rides() {
            let to = self.van.axes().transpose() * look_dir(m.look);
            return (self.off(m.pos, m.feet() + m.tall()), Vec2::new(to.y.atan2_x(to.x), to.z.atan2_x(to.truncate().length())));
        }
        let p = m.pos;
        // сидящий глядит чуть из-за спинки
        let p = if let Stand::Seat(k) = m.stand { seat_eye(k) } else { p };
        (p.extend(m.feet() + m.tall()), Vec2::new(wrap(m.look.x - self.van.yaw), m.look.y))
    }
    pub fn driver(&self) -> Option<usize> {
        self.crew.iter().position(|m| m.on && m.stand == Stand::Seat(0) && m.busy <= 0.)
    }
    pub fn seated(&self, k: u8) -> bool {
        self.crew.iter().any(|m| m.on && m.stand == Stand::Seat(k))
    }
    pub fn hangs(&self, k: u8) -> usize {
        self.crew.iter().filter(|m| m.on && m.stand == Stand::Hang(k)).count()
    }
    pub fn holds(&self, h: Hold) -> bool {
        self.crew.iter().any(|m| m.on && m.grip == Some(h))
    }
    pub fn foot(&self) -> usize {
        self.crew.iter().filter(|m| m.on).count()
    }

    // ------------------------------------------------------------ за что взяться

    /// Всё, за что этот чушпан мог бы взяться: точка в осях машины и её размер.
    pub(super) fn spots(&self, i: usize) -> Vec<(Hold, Vec3, f32)> {
        let (me, v) = (&self.crew[i], &self.van);
        let ware = self.ware(i);
        // мелочь и стволы на время работы сами уходят за спину, мешает только большое
        let free = !ware.is_some_and(Ware::big);
        let here = if me.rides() { me.pos } else { v.local(me.pos) };
        let walks = me.stand == Stand::Ground;
        let mut out = vec![];
        let mut add = |h: Hold, p: Vec2, z: f32, r: f32| {
            if p.distance_squared(here) < 9. {
                out.push((h, p.extend(z), r));
            }
        };
        for k in 0..4u8 {
            let (d, f) = (&v.doors[k as usize], &FRAMES[k as usize]);
            let gap = f.at(0., 0.5, 0.);
            if d.on {
                let mine = match me.stand {
                    Stand::Ground => true,
                    Stand::Hang(h) => h == k || self.hangs(k) < 2,
                    Stand::Seat(s) => s == k && s < 2,
                    Stand::Aboard => k >= 2,
                    Stand::Ladder | Stand::Roof => false,
                };
                if free && mine {
                    // сидя тянут за подлокотник: до ручки распахнутой двери не достать
                    let inside = matches!(me.stand, Stand::Seat(_));
                    add(Hold::Handle(k), f.at(d.angle, if inside { 0.42 } else { GRAB.0 }, 0.), if inside { 0.95 } else { GRAB.1 }, 0.2);
                }
            } else if walks && matches!(ware, Some(Ware::Door(n, _)) if n == k) {
                add(Hold::Fit(k), gap, 1., 0.45);
            } else if walks && free && self.holds(Hold::Fit(k)) {
                add(Hold::Pins(k), f.hinge, 1., 0.3);
            }
        }
        match me.stand {
            // мотор работает — на ключ надо смотреть нарочно, чтобы не заглушить случайно
            Stand::Seat(0) => add(Hold::Key, Vec2::new(0.88, 0.2), 1.12, if v.on { -0.01 } else { 0.14 }),
            _ => {}
        }
        if free {
            self.cabin_spots(i, &mut add);
        }
        if walks {
            self.desk_spots(i, &mut add);
            if !v.on && v.speed() < 0.5 {
                let p = push::TERMINALS;
                match ware {
                    Some(Ware::Battery) if !v.battery => add(Hold::Battery, p.truncate(), p.z, 0.24),
                    Some(Ware::Wires) if v.wired.is_none() => {
                        if let Some(donor) = self.road.donor_at(v.terminals()) {
                            // Соединить можно с любой из двух сторон.
                            let q = v.inside(donor);
                            add(Hold::Wire, p.truncate(), p.z, 0.24);
                            add(Hold::Wire, q.truncate(), q.z, 0.32);
                        }
                    }
                    _ => {}
                }
            }
            if ware == Some(Ware::Hose) && self.road.pump(me.pos) && v.fuel < 1. {
                add(Hold::Pump, FILLER, 0.86, 0.18);
            }
        }
        for k in 0..2u8 {
            let side = if k == 0 { 1. } else { -1. };
            let from = match me.stand {
                Stand::Aboard => true,
                Stand::Seat(s) => s != k,
                _ => false,
            };
            if from && !self.seated(k) {
                // поверх спинок лавки
                add(Hold::Sit(k), if matches!(me.stand, Stand::Seat(0 | 1)) { seat(k) } else { Vec2::new(0.2, 0.36 * side) }, 1.45, 0.2);
            }
            if walks && free && v.lamps[k as usize] > 0.04 {
                add(Hold::Lamp(k), Vec2::new(2.04, 0.57 * side), 0.78, 0.2);
            }
        }
        if matches!(me.stand, Stand::Aboard | Stand::Seat(2..)) {
            for k in (2..SEATS).filter(|&k| !self.seated(k)) {
                add(Hold::Sit(k), seat(k), 0.95, 0.2);
            }
            if ware == Some(Ware::Book) && self.racked(POCKET).is_none() {
                add(Hold::Stow(POCKET), POCKET_AT.truncate(), POCKET_AT.z, 0.2);
            }
        }
        if walks && matches!(ware, Some(Ware::Wheel(_))) && v.doors[SPARE as usize].on && self.racked(SPARE).is_none() {
            let p = self.rack(SPARE);
            add(Hold::Stow(SPARE), p.truncate(), p.z, 0.3);
        }
        if let Stand::Hang(k @ 0..2) = me.stand {
            let side = FRAMES[k as usize].side;
            if v.glass > 0.04 && free {
                add(Hold::Glass, Vec2::new(1.2, 0.42 * side), 1.55, 0.34);
            }
            if !v.shut && free {
                add(Hold::Hood, Vec2::new(1.45 + 0.3 * v.hood.cos_x(), 0.5 * side), 1.2 + 0.3 * v.hood.sin_x(), 0.3);
            }
        } else if walks && !v.shut && free {
            for side in [0.45, -0.45] {
                add(Hold::Hood, Vec2::new(1.45 + 0.55 * v.hood.cos_x(), side), 1.1 + 0.2 * v.hood.sin_x(), 0.35);
            }
        }
        match ware {
            Some(Ware::Can(left)) if left > 0. && (walks || me.stand == Stand::Hang(0)) => add(Hold::Filler, FILLER, 0.86, 0.18),
            Some(Ware::Water(left)) if left > 0. && walks => add(Hold::Radiator, Vec2::new(2.02, 0.), 0.85, 0.32),
            _ => {}
        }
        if walks {
            for w in 0..4u8 {
                let (hub, t) = (Van::hub(w as usize) * Vec2::new(1., 1.16), &v.wheels[w as usize]);
                let jack = v.jack.filter(|j| j.wheel == w);
                let up = jack.is_some_and(|j| j.lift > 0.55);
                if ware == Some(Ware::Jack) && v.jack.is_none() {
                    add(Hold::PutJack(w), hub, RIM, 0.34);
                }
                if free && jack.is_some() {
                    add(Hold::Jack(w), hub - Vec2::X * 0.55 * hub.x.signum(), 0.2, 0.2);
                }
                match t.tyre {
                    Some(tyre) if free => {
                        if up && t.nuts < 0.02 && tyre != Tyre::Whole {
                            add(Hold::Off(w), hub, RIM, 0.3);
                        } else if up || t.nuts < 0.95 {
                            add(Hold::Nuts(w), hub, RIM, 0.3);
                        }
                    }
                    None if up && matches!(ware, Some(Ware::Wheel(_))) => add(Hold::Mount(w), hub, RIM, 0.4),
                    _ => {}
                }
            }
            for (k, b) in self.bars.iter().enumerate() {
                if free && !b.broken {
                    let c = &self.road.posts[k];
                    let p = c.at + c.t.perp() * c.side * (HALF + 0.3);
                    if p.distance_squared(me.pos) < 16. {
                        let p = self.off(p, 0.8);
                        add(Hold::Bar(k as u8), p.truncate(), p.z, 0.3);
                    }
                }
            }
            for (k, &(at, face)) in self.road.slots.iter().enumerate() {
                // рычаг — сбоку, но дёргают, глядя на сам автомат; спереди
                if at.distance_squared(me.pos) < 9. && face.dot(me.pos - at) > 0.2 && self.slots[k].t <= 0. {
                    let p = self.off(at + face * 0.25, 0.8);
                    add(Hold::Slot(k as u8), p.truncate(), p.z, 0.4);
                }
            }
        }
        // на двери одна лапа занята: большое не взять
        let hung = |s: Stand| matches!(s, Stand::Hang(_) | Stand::Ladder);
        for (k, t) in self.things.iter().enumerate() {
            let own = v.world(here);
            let p = match t.at {
                // за стеной не видно и не достать
                At::World if t.pos.distance_squared(own) > 12. || self.walled(own, t.pos) => continue,
                At::World => self.off(t.pos, t.z + 0.15),
                At::Cargo => t.pos.extend(t.z + FLOOR + 0.15),
                At::Rack(n) => {
                    let from = if n == POCKET { matches!(me.stand, Stand::Aboard | Stand::Seat(2..)) } else { walks };
                    if from && (n == POCKET && me.bag.contains(&None) || n != POCKET && free) {
                        let p = self.rack(n);
                        add(Hold::Take(k as u16), p.truncate(), p.z, if n == POCKET { 0.14 } else { 0.28 });
                    }
                    continue;
                }
                _ => continue,
            };
            // сидя берут только то, чем стреляют
            if matches!(me.stand, Stand::Seat(_)) && !matches!(t.ware, Ware::Gun(..) | Ware::Ammo) {
                continue;
            }
            // руку сквозь борт не просунешь
            let (p, z) = (p.truncate(), p.z);
            if (t.at == At::Cargo) != matches!(me.stand, Stand::Aboard | Stand::Seat(2..)) && !self.reachable(here, p) {
                continue;
            }
            if t.bolts > 0. {
                if free {
                    add(Hold::Bolts(k as u16), p, z + 0.2, 0.3);
                }
            } else if self.holds(Hold::Brace(k as u16)) {
                continue;
            } else if matches!(t.ware, Ware::Ammo | Ware::Coins(_)) || if t.ware.big() { free && !hung(me.stand) } else { me.bag.contains(&None) || free && ware.is_some() } {
                add(Hold::Take(k as u16), p, z, 0.26);
            }
        }
        for (j, m) in self.crew.iter().enumerate().filter(|(j, m)| *j != i && m.on) {
            let tall = m.feet() + m.tall() * 0.7;
            let p = if m.rides() { m.pos.extend(tall) } else { self.off(m.pos, tall) };
            let (p, z) = (p.truncate(), p.z);
            if !self.can_touch(i, j) {
                continue;
            }
            if m.down && free {
                add(Hold::Heal(j as u8), p, z + 0.42, 0.12);
            }
            let give = !m.down && m.wind <= 0. && ware.is_some_and(|w| if w.big() {
                !self.ware(j).is_some_and(Ware::big) && !hung(m.stand) && !matches!(m.stand, Stand::Seat(_)) && m.grip.is_none()
            } else { m.bag.contains(&None) });
            if give {
                add(Hold::Give(j as u8), p, z, 0.25);
            } else if free && self.can_grab(i, j) {
                add(Hold::Mate(j as u8), p, z, 0.21);
            }
        }
        out
    }

    /// Из кузова наружу и обратно достают только через открытый проём.
    fn reachable(&self, a: Vec2, b: Vec2) -> bool {
        // Важно, через какую половину проёма проходит рука, а не у какой стоит спасатель.
        let u = if (a.x - b.x).abs() > 0.001 { ((TAIL - a.x) / (b.x - a.x)).clamp(0., 1.) } else { 0.5 };
        let y = a.lerp(b, u).y;
        a.x.min(b.x) <= TAIL + 0.02 && a.x.max(b.x) < WALL + 0.1 && y.abs() < 0.74 && self.van.doors[leaf(y)].open()
            || (0..2).any(|k| self.van.doors[k].open() && [a, b].iter().all(|p| (0.1..1.5).contains(&p.x) && p.y * FRAMES[k].side > 0.1))
    }

    /// Между точками стена дома.
    pub(super) fn walled(&self, a: Vec2, b: Vec2) -> bool {
        let (mid, way) = ((a + b) * 0.5, b - a);
        self.road.near(mid, way.length() * 0.5).filter(|s| s.what == What::Wall).any(|s| {
            let w = Vec2::new(way.dot(s.t), s.t.perp_dot(way));
            slab(s.local(a).extend(0.), w.extend(0.), (-s.half).extend(-1.), s.half.extend(1.)).is_some_and(|t| t < 1.)
        })
    }

    /// На что чушпан смотрит из того, до чего достаёт рука. Одна и та же в правилах и на экране.
    pub fn target(&self, i: usize) -> Option<Hold> {
        let (eye, look) = self.eye(i);
        let gaze = look_dir(look);
        self.spots(i)
            .into_iter()
            .filter_map(|(h, p, r)| {
                // дверь берут за любое место полотна, но мелочь перед ней важнее
                if let Hold::Handle(k) = h
                    && let Some(far) = self.leaf_hit(k, eye, gaze)
                {
                    return (far < REACH).then_some((0.6 + far * 0.05, h));
                }
                let to = p - eye;
                let far = to.length();
                let ahead = to.dot(gaze);
                let reach = if h == Hold::Desk(hall::Desk::Dispatch) && self.shift.requested { 2.5 } else { REACH };
                if far > reach || ahead < 0.05 {
                    return None;
                }
                let angle = to.cross(gaze).length() / ahead;
                let miss = angle - r / far.max(0.3);
                // рука товарища важнее ручки, за которую он держится
                let dear = match h {
                    Hold::Mate(_) | Hold::Heal(_) => 0.01,
                    Hold::Desk(hall::Desk::Dispatch) if self.shift.requested => 0.13,
                    Hold::Handle(_) => -0.6,
                    _ => 0.,
                };
                (miss < LOOSE).then_some((miss.max(0.) + angle * 0.25 + far * 0.05 - dear, h))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }

    /// Где взгляд упирается в полотно двери `k`: сколько до него.
    fn leaf_hit(&self, k: u8, eye: Vec3, gaze: Vec3) -> Option<f32> {
        let (f, d) = (&FRAMES[k as usize], &self.van.doors[k as usize]);
        let (along, n) = (f.along(d.angle), f.swing(d.angle));
        let speed = gaze.truncate().dot(n);
        if speed.abs() < 0.05 {
            return None;
        }
        let far = (f.hinge - eye.truncate()).dot(n) / speed;
        let q = eye + gaze * far;
        let u = (q.truncate() - f.hinge).dot(along) / f.long;
        (far > 0.05 && (-0.05..1.08).contains(&u) && (0.4..2.).contains(&q.z)).then_some(far)
    }

    /// Куда E посадит или высадит прямо сейчас, в осях машины. Правила и подсказка на экране спрашивают одно и то же.
    /// Со стволом в лапах E — ещё и руки: навёл точку на дело — берётся за него. Только с земли дверь — всегда посадка.
    pub fn hop(&self, i: usize) -> Option<(Hop, Vec3)> {
        let (m, v) = (&self.crew[i], &self.van);
        // с книгой в лапах E — убрать её
        if !m.on || m.down || m.busy > 0. || m.firm && m.grip.is_some() || self.reads(i) {
            return None;
        }
        if m.stand == Stand::Ground && !self.slips(i) && let Some(push) = self.bumper(i) {
            return Some(push);
        }
        if m.stand == Stand::Ground && matches!(self.target(i), Some(Hold::Desk(_))) {
            return None;
        }
        let aimed = if self.shoots(i) { self.target(i) } else { None };
        if aimed.is_some_and(|h| m.stand != Stand::Ground || !matches!(h, Hold::Handle(_))) {
            return None;
        }
        let gaze = dir(m.look.x - v.yaw);
        let free = |k: u8| v.doors[k as usize].on && self.hangs(k) < 2;
        let sits = |k: u8| k > 1 || !self.seated(k);
        // дверь распахнута, а место свободно — целятся в проём, а не в край полотна
        let step = |k: u8| {
            let a = v.doors[k as usize].angle;
            if m.stand == Stand::Ground && v.doors[k as usize].open() && sits(k) { FRAMES[k as usize].at(0., 0.6, 0.1) } else { hook(k, a, self.hangs(k) == 1) }
        };
        // подсказка — на самом полотне: за него и ухватится
        let leaf_at = |k: u8| FRAMES[k as usize].at(v.doors[k as usize].angle, 0.62, 0.).extend(1.2);
        let rolls = v.speed() > 1.5;
        match m.stand {
            Stand::Ground if self.ware(i).is_some_and(Ware::big) || self.slips(i) => None,
            Stand::Ground => {
                let here = v.local(m.pos);
                // лестница — если смотрит на неё, а не на дело рядом
                let to = LADDER - here;
                let rungs = Some(to.length()).filter(|&far| far < 1. && (far < 0.35 || to.dot(gaze) > far * 0.5) && !self.climbed() && self.target(i).is_none());
                (0..4u8)
                    .filter(|&k| free(k))
                    .map(|k| (k, step(k)))
                    .filter(|(_, p)| rungs.is_none_or(|far| p.distance(here) < far))
                    .filter(|(_, p)| { let to = *p - here; let far = to.length(); far < 1.25 && (far < 0.4 || to.dot(gaze) > far * 0.35) })
                    .min_by(|a, b| a.1.distance_squared(here).total_cmp(&b.1.distance_squared(here)))
                    .map(|(k, _)| {
                        // дверь открыта и место свободно — садится; закрыто или занято — на подножку: дверь открывают рукой
                        (if sits(k) && v.doors[k as usize].open() { Hop::In(k) } else { Hop::Cling(k) }, leaf_at(k))
                    })
                    .or(rungs.map(|_| (Hop::Rungs, Vec3::new(LADDER.x, -0.9, 1.25))))
            }
            Stand::Ladder => Some((Hop::Off, Vec3::new(LADDER.x, -1.7, 0.35))),
            // слезают там же, где залезли
            Stand::Roof => ((m.pos - Vec2::new(LADDER.x, DECK.0.y)).length() < 0.6 && gaze.y < 0.3 && !self.climbed()).then_some((Hop::Rungs, Vec3::new(LADDER.x, -0.8, ROOF + 0.15))),
            Stand::Hang(k) => {
                let f = &FRAMES[k as usize];
                let inward = if f.rear { Vec2::X } else { Vec2::NEG_Y * f.side };
                if v.doors[k as usize].open() && gaze.dot(inward) > -0.25 {
                    let to = if f.rear { Vec2::new(-1.72, 0.38 * f.side) } else { seat(k) };
                    Some((Hop::In(k), to.extend(1.25)))
                } else {
                    Some((Hop::Off, (m.pos - inward * 0.9).extend(0.35)))
                }
            }
            // из кузова встаёт туда же, куда и сел
            Stand::Seat(k @ 2..) => Some((Hop::Up, Vec3::new(WALL - 0.3, seat(k).y, 1.2))),
            Stand::Seat(k) => {
                let side = FRAMES[k as usize].side;
                if v.doors[k as usize].open() && gaze.y * side > -0.2 {
                    if rolls && free(k) {
                        return Some((Hop::Cling(k), leaf_at(k)));
                    }
                    return Some((Hop::Out(k), Vec3::new(0.75, 1.7 * side, 0.6)));
                }
                Some((Hop::Up, Vec3::new(0.05, 0.2 * side, 1.25)))
            }
            // из кузова — на заднюю створку: только на ходу, стоя выходят ногами
            Stand::Aboard => {
                let k = leaf(m.pos.y) as u8;
                (rolls && m.pos.x < -1.3 && gaze.x < -0.3 && v.doors[k as usize].open() && free(k)).then(|| (Hop::Cling(k), leaf_at(k)))
            }
        }
    }

    // ------------------------------------------------------------ руки

    /// Стреляет ли левая кнопка: ствол или нож наготове. Водителю не до того, а кто работает — убрал за спину.
    pub fn shoots(&self, i: usize) -> bool {
        let m = &self.crew[i];
        m.grip.is_none() && m.stand != Stand::Seat(0) && (m.knife || matches!(self.ware(i), Some(Ware::Gun(..))))
    }

    /// Работает ли рука, если левая кнопка зажата или нет: это же спрашивает экран, чтобы придержать голову.
    pub fn handles(&self, i: usize, held: bool) -> bool {
        let m = &self.crew[i];
        !m.down && m.grip.is_some() && (held || m.firm)
    }

    /// Ведёт ли мышь руку, а не голову. Поднимают и втаскивают просто удержанием: смотреть можно куда угодно.
    pub fn steers(&self, i: usize, held: bool) -> bool {
        self.handles(i, held) && !matches!(self.crew[i].grip, Some(Hold::Bumper(_) | Hold::Heal(_) | Hold::Brace(_) | Hold::Mate(_)))
    }

    /// Взгляд и ход руки. Пока рука работает, голова почти стоит, а мышь двигает руку.
    pub(super) fn hands(&mut self, its: &[Intent], dt: f32) {
        let ease = 1. - (-24. * dt).exp_x();
        let spin = self.van.spin * dt;
        for i in 0..self.crew.len() {
            let it = &its[i];
            if self.crew[i].grip.is_some() && !self.crew[i].firm && !it.action_held {
                // Только отпускание кнопки поднимает ящик. При падении или обрыве хвата он остаётся.
                let take = self.crew[i].grip.filter(|_| self.crew[i].work < 0.22);
                self.release(i);
                if let Some(Hold::Brace(k)) = take
                    && self.box_in_reach(i, k)
                {
                    self.pick(i, k);
                }
            }
            // кнопка, зажатая за делом, потом не выстрелит
            self.crew[i].spent |= self.crew[i].grip.is_some() && it.action_held;
            let (works, steers) = (self.handles(i, it.action_held), self.steers(i, it.action_held));
            // мышь стоит — рука работает сама
            let own = self.crew[i].grip.filter(|_| steers).map_or(Vec2::ZERO, |h| self.knack(i, h));
            let m = &mut self.crew[i];
            let now = unpack(it.aim);
            let d = match (m.raw, now) {
                // взгляд упёрся в зенит или в ноги — экран перехватывает руку скачком: это не движение
                (Some(a), Some(b)) => Some(Vec2::new(wrap(b.x - a.x), b.y - a.y)).filter(|d| d.length() < REGRIP).unwrap_or_default(),
                _ => Vec2::ZERO,
            };
            m.raw = now;
            m.works = works;
            if steers {
                m.look = Vec2::new(wrap(m.look.x + d.x * LAZY + if m.rides() { spin } else { 0. }), (m.look.y + d.y * LAZY).clamp(-1.4, 0.7));
                m.idle = if d.length() > 0.35 * dt { 0. } else { m.idle + dt };
                // водит медленнее, чем рука сама, — работа не встаёт; канистру же наклоняют и чуть-чуть
                let slow = !matches!(m.grip, Some(Hold::Filler | Hold::Radiator)) && d.length() < own.length() * dt;
                // Крышку и зеркало можно вести как угодно медленно, без доводки рукой.
                let direct = matches!(m.grip, Some(Hold::Panel(_) | Hold::Glove));
                m.d = if !direct && (slow || m.idle > IDLE) { own * dt } else { d };
            } else {
                m.look = now.unwrap_or(m.look);
                (m.d, m.idle) = (Vec2::ZERO, IDLE);
            }
            m.hand = m.hand.lerp(m.d / dt, ease);
        }
    }

    /// Как рука работает сама, рад/с: тем же движением, что и мышью, только не торопясь.
    fn knack(&self, i: usize, h: Hold) -> Vec2 {
        let round = |way: f32| { let a = self.t * 6.5 * way; Vec2::new(-a.cos_x(), a.sin_x()) * 2.4 };
        let shuttle = |v: f32| v * if (self.t * 3.4).rem_euclid(2.) < 1. { 1. } else { -1. };
        match h {
            Hold::Nuts(w) => round(if self.van.wheels[w as usize].tyre == Some(Tyre::Whole) { -1. } else { 1. }),
            Hold::Bolts(_) => round(1.),
            Hold::Lamp(_) | Hold::Glass => Vec2::X * shuttle(2.4),
            Hold::Jack(_) | Hold::Fit(_) | Hold::Pins(_) => Vec2::Y * shuttle(2.2),
            Hold::Key => Vec2::NEG_X * 1.7,
            Hold::Hood => Vec2::NEG_Y * 3.4,
            Hold::Bar(_) => Vec2::Y * 1.5,
            // канистру держит ровно под тем углом, под каким льётся в горловину
            Hold::Filler | Hold::Radiator => {
                let (Some(Ware::Can(left)) | Some(Ware::Water(left))) = self.ware(i) else { return Vec2::ZERO };
                Vec2::Y * ((self.crew[i].work - sweet(left)) * 9.).clamp(-1.1, 1.1)
            }
            _ => Vec2::ZERO,
        }
    }

    /// Куда едет рука в осях машины, м/с: вбок — вдоль экрана, вверх-вниз — от себя и на себя.
    fn stroke(&self, i: usize) -> Vec2 {
        let m = &self.crew[i];
        let ahead = dir(m.look.x - self.van.yaw);
        (ahead.perp() * m.hand.x + ahead * m.hand.y) * ARM
    }

    /// Нажали ЛКМ (ствол и нож не наготове) или E, когда садиться и слезать некуда. Дела под точкой нет — кладёт то, что в лапах. `firm` — E: дело держится само, пока не нажмут снова.
    pub(super) fn press(&mut self, i: usize, firm: bool) {
        let m = &self.crew[i];
        if m.down || m.busy > 0. {
            return;
        }
        if m.grip.is_some() {
            if firm {
                self.release(i);
            }
            return;
        }
        self.crew[i].spent |= !firm;
        if self.reads(i) {
            // в карман, если он под рукой, иначе в слот; слоты полны — просто выпустил
            let home = self.spots(i).iter().any(|s| s.0 == Hold::Stow(POCKET));
            return match self.crew[i].bag.contains(&self.crew[i].item) {
                _ if home => self.hold(i, Hold::Stow(POCKET), false),
                true => self.wield(i, None),
                false => self.drop_item(i),
            };
        }
        let m = &self.crew[i];
        // висит и смотрит мимо — толкает дверь, на которой висит
        let own = if let Stand::Hang(k) = m.stand { Some(Hold::Handle(k)) } else { None };
        if let Some(h) = self.target(i).or(own) {
            self.hold(i, h, firm);
        } else if m.item.is_some() && (firm || !matches!(self.ware(i), Some(Ware::Gun(..)))) {
            self.drop_item(i);
        }
    }

    pub(super) fn release(&mut self, i: usize) {
        let m = &mut self.crew[i];
        if let Some(Hold::Key) = m.grip {
            self.van.key = 0.;
        }
        (m.grip, m.work, m.firm) = (None, 0., false);
    }

    fn hold(&mut self, i: usize, h: Hold, firm: bool) {
        let stand = self.crew[i].stand;
        (self.crew[i].work, self.crew[i].turn, self.crew[i].firm) = (0., Vec2::ZERO, firm);
        match h {
            Hold::Handle(k) => {
                // на ходу за ручку не открывают — за неё цепляются
                if stand == Stand::Ground && self.van.speed() >= 1.2 || matches!(stand, Stand::Hang(own) if own != k) {
                    return self.cling(i, k);
                }
                // щелчок — дверь пошла сама; повёл мышью, не отпуская, — дальше рукой
                let d = &mut self.van.doors[k as usize];
                let mut leaf = d.leaf();
                leaf.click();
                d.set(leaf);
                self.say(Fx::Grab(i as u8));
                self.crew[i].grip = Some(h).filter(|_| !firm);
            }
            Hold::Key if self.van.on => {
                self.van.on = false;
                self.van.dead = true;
                self.release(i);
                self.say(Fx::Van(Clank::Off));
            }
            Hold::Key if !self.van.powered() => self.ignition(i),
            Hold::Battery => {
                let Some(k) = self.lose(i) else { return };
                self.things[k as usize].at = At::Gone;
                self.van.battery = true;
                self.release(i);
                self.say(Fx::Clunk(self.van.terminals()));
            }
            Hold::Wire => {
                self.van.wired = self.crew[i].item;
                self.wield(i, None);
                self.release(i);
                self.say(Fx::Clunk(self.van.terminals()));
            }
            Hold::PutJack(w) => {
                let k = self.lose(i).unwrap();
                self.things[k as usize].at = At::Gone;
                self.van.jack = Some(Jack { wheel: w, lift: 0.05, set: false });
                self.jack = k;
                self.crew[i].grip = Some(Hold::Jack(w));
                self.say(Fx::Clunk(self.van.world(Van::hub(w as usize))));
            }
            Hold::Jack(w) => {
                let t = self.van.wheels[w as usize];
                let j = self.van.jack.as_mut().unwrap();
                if j.set && t.tyre.is_some() && t.nuts > 0.7 {
                    // дело сделано — опускаем
                    j.set = false;
                } else {
                    self.crew[i].grip = Some(h);
                }
            }
            Hold::Off(w) => {
                let tyre = self.van.wheels[w as usize].tyre.take().unwrap();
                self.things.push(Thing::new(Ware::Wheel(tyre), At::World, Vec2::ZERO));
                self.pick(i, self.things.len() as u16 - 1);
                self.say(Fx::Clunk(self.van.world(Van::hub(w as usize))));
            }
            Hold::Mount(w) => {
                let k = self.lose(i).unwrap() as usize;
                let Ware::Wheel(tyre) = self.things[k].ware else { return };
                self.things[k].at = At::Gone;
                let t = &mut self.van.wheels[w as usize];
                (t.tyre, t.nuts, t.ran) = (Some(tyre), 0., 0.);
                self.say(Fx::Clunk(self.van.world(Van::hub(w as usize))));
            }
            Hold::Glove | Hold::Panel(_) => self.cabin_press(i, h, firm),
            Hold::Desk(desk) => self.visit(i, desk),
            Hold::Take(k) if !firm && self.box_in_reach(i, k) => {
                self.crew[i].grip = Some(Hold::Brace(k));
            }
            Hold::Take(k) => self.pick(i, k),
            Hold::Mate(_) | Hold::Heal(_) => {
                self.crew[i].grip = Some(h);
                self.say(Fx::Grab(i as u8));
            }
            Hold::Slot(k) => self.pull(i, k),
            Hold::Sit(k) => {
                self.settle(i);
                let m = &mut self.crew[i];
                // между прежним и новым водителем — секунда, когда не правит никто
                (m.stand, m.pos, m.vel, m.busy) = (Stand::Seat(k), seat(k), Vec2::ZERO, if k == 0 { 0.9 } else { 0.3 });
                m.m = Moves { ground: true, ..default() };
            }
            Hold::Stow(n) => {
                let Some(k) = self.lose(i) else { return };
                let t = &mut self.things[k as usize];
                (t.at, t.vel, t.z, t.vz) = (At::Rack(n), Vec2::ZERO, 0., 0.);
                let at = self.van.world(self.rack(n).truncate());
                self.say(if n == SPARE { Fx::Clunk(at) } else { Fx::Draw(i as u8) });
            }
            Hold::Give(j) => {
                self.stow(i);
                let Some(k) = self.lose(i) else { return };
                self.pick(j as usize, k);
            }
            _ => self.crew[i].grip = Some(h),
        }
    }

    /// Ухватиться за дверь `k` снаружи. Догоняет слишком быстро — рука срывается.
    pub(super) fn cling(&mut self, i: usize, k: u8) {
        if self.slips(i) {
            return self.say(Fx::Slip(i as u8));
        }
        self.say(Fx::Grab(i as u8));
        self.hang(i, k);
    }

    /// Машина проносится мимо быстрее, чем можно ухватиться. На стоящую с разбега — можно.
    fn slips(&self, i: usize) -> bool {
        let m = &self.crew[i];
        let (own, flow) = (m.pace + m.vel, self.van.flow(self.van.local(m.pos)));
        m.stand == Stand::Ground && flow.length() > own.length() && own.distance(flow) > CATCH_UP
    }

    // ------------------------------------------------------------ слоты

    /// Сколько патронов осталось в стволе, помнит сам ствол, а не тот, кто его держит.
    fn stow(&mut self, i: usize) {
        if !self.crew[i].knife
            && let Some(k) = self.crew[i].item
            && let Ware::Gun(_, left) = &mut self.things[k as usize].ware
        {
            let arms = &mut self.crew[i].arms;
            *left = arms.left();
            // не довставил — магазин остаётся в запасе
            self.mags = self.mags.saturating_add(arms.load.take().is_some() as u8);
        }
    }

    /// Достать из слота в лапы или, `None`, всё убрать.
    pub(super) fn wield(&mut self, i: usize, k: Option<u16>) {
        self.stow(i);
        if k.is_some() && k == self.van.wired {
            self.van.wired = None;
        }
        let ware = k.map(|k| self.things[k as usize].ware);
        let m = &mut self.crew[i];
        (m.item, m.knife) = (k, false);
        if let Some(Ware::Gun(gun, left)) = ware {
            m.arms = Arms::loaded(gun, left);
        }
    }

    /// Достанет ли вещь `k` там, где он сейчас: с двери из двуручного не стрелять, а сидя руки нужны только стволу.
    pub fn draws(&self, i: usize, k: u16) -> bool {
        let ware = self.things[k as usize].ware;
        match self.crew[i].stand {
            Stand::Hang(_) | Stand::Ladder => !ware.long() && ware != Ware::Book,
            Stand::Seat(0) => matches!(ware, Ware::Gun(..)),
            Stand::Seat(_) => matches!(ware, Ware::Gun(..) | Ware::Book),
            _ => true,
        }
    }

    /// Нажали 1, 2 или 3: достать; то же ещё раз или пустой слот — убрать. Большое при этом кладут.
    pub(super) fn draw(&mut self, i: usize, slot: usize) {
        let m = &self.crew[i];
        if m.down || m.busy > 0. || m.grip.is_some() {
            return;
        }
        let want = m.bag[slot].filter(|&k| m.item != Some(k));
        if self.ware(i).is_some_and(Ware::big) {
            self.drop_item(i);
        }
        if want.is_some_and(|k| !self.draws(i, k)) {
            return self.say(Fx::Slip(i as u8));
        }
        self.wield(i, want);
        self.say(Fx::Draw(i as u8));
    }

    /// Нож с пояса и обратно: слота не занимает.
    pub(super) fn blade(&mut self, i: usize) {
        let m = &self.crew[i];
        if m.down || m.grip.is_some() || self.ware(i).is_some_and(Ware::big) {
            return;
        }
        let out = !m.knife;
        self.wield(i, None);
        let m = &mut self.crew[i];
        (m.knife, m.arms) = (out, Arms::new(Weapon::Knife));
    }

    /// Сел: большое кладёт в кузов, мелочь убирает, ствол оставляет при себе.
    fn settle(&mut self, i: usize) {
        match self.ware(i) {
            Some(w) if w.big() => self.drop_item(i),
            Some(Ware::Gun(..) | Ware::Book) | None => {}
            _ => self.wield(i, None),
        }
    }

    pub(super) fn pick(&mut self, i: usize, k: u16) {
        let ware = self.things[k as usize].ware;
        self.say(Fx::Grab(i as u8));
        if ware == Ware::Ammo {
            self.things[k as usize].at = At::Gone;
            self.mags = self.mags.saturating_add(1);
            return;
        }
        if let Ware::Coins(n) = ware {
            self.things[k as usize].at = At::Gone;
            self.crew[i].coins = self.crew[i].coins.saturating_add(n as u32);
            return self.say(Fx::Coin(i as u8));
        }
        if !ware.big() {
            // свободного слота нет — меняет на то, что в лапах
            if !self.crew[i].bag.contains(&None) {
                self.drop_item(i);
            }
            let Some(slot) = self.crew[i].bag.iter_mut().find(|s| s.is_none()) else { return };
            *slot = Some(k);
        }
        // в лапы — если они пусты, иначе в слот; большое вытесняет остальное
        let hand = ware.big() || self.crew[i].item.is_none() && !self.crew[i].knife;
        let t = &mut self.things[k as usize];
        (t.at, t.vel, t.z, t.vz, t.still) = (At::Hands(i as u8), Vec2::ZERO, 0., 0., false);
        t.thrown = None;
        // с двери двуручный сразу за спину
        if hand && !(ware.long() && matches!(self.crew[i].stand, Stand::Hang(_))) {
            self.wield(i, Some(k));
        }
    }

    /// Расстаётся с тем, что в лапах: из слота оно тоже уходит.
    fn lose(&mut self, i: usize) -> Option<u16> {
        let m = &mut self.crew[i];
        let k = m.item.take()?;
        if self.van.wired == Some(k) {
            self.van.wired = None;
        }
        m.bag.iter_mut().filter(|s| **s == Some(k)).for_each(|s| *s = None);
        Some(k)
    }

    /// Положил или выронил то, что в лапах.
    pub(super) fn drop_item(&mut self, i: usize) {
        self.stow(i);
        self.drop_held(i);
    }

    /// Вышел из заезда: оставляет всё.
    pub(super) fn drop_all(&mut self, i: usize) {
        self.drop_item(i);
        for s in 0..3 {
            self.crew[i].item = self.crew[i].bag[s];
            self.drop_held(i);
        }
    }

    /// Из рук вещь летит со скоростью того, кто её держал.
    fn drop_held(&mut self, i: usize) {
        let Some(k) = self.lose(i) else { return };
        let ahead = dir(self.crew[i].look.x);
        let m = &self.crew[i];
        let (at, pos, vel) = match m.stand {
            Stand::Aboard | Stand::Seat(_) => {
                let p = m.pos + turn(ahead, -self.van.yaw) * 0.3;
                (At::Cargo, p.clamp(Vec2::new(-1.85, -0.6), Vec2::new(WALL, 0.6)), Vec2::ZERO)
            }
            Stand::Hang(_) | Stand::Ladder => (At::World, self.van.world(m.pos) + ahead * 0.2, self.van.flow(m.pos)),
            // с крыши — за борт
            Stand::Roof => (At::World, self.van.world(overboard(m.pos)), self.van.flow(m.pos)),
            Stand::Ground => {
                let (here, p) = (self.van.local(m.pos), self.van.local(m.pos + ahead * 0.75));
                // стоит у открытой кормы лицом внутрь — кладёт в кузов
                if here.x < TAIL && p.x > TAIL - 0.35 && p.y.abs() < 0.7 && self.van.doors[leaf(p.y)].open() {
                    (At::Cargo, Vec2::new(p.x.clamp(-1.8, -1.4), p.y.clamp(-0.5, 0.5)), Vec2::ZERO)
                } else {
                    (At::World, m.pos + ahead * 0.45, m.vel + m.pace)
                }
            }
        };
        let z = (m.feet() + 0.4 - if at == At::Cargo { FLOOR } else { 0. }).max(0.);
        let t = &mut self.things[k as usize];
        (t.at, t.pos, t.vel, t.z, t.vz, t.yaw) = (at, pos, vel, z, 0., wrap(ahead.y.atan2_x(ahead.x) - if at == At::Cargo { self.van.yaw } else { 0. }));
        if matches!(self.crew[i].grip, Some(Hold::Filler | Hold::Radiator | Hold::Fit(_))) {
            self.release(i);
        }
    }

    /// Работа рукой за такт. Возвращает, что тянет каждую дверь.
    pub(super) fn work(&mut self, dt: f32) -> [Tug; 4] {
        let mut tugs: [Tug; 4] = std::array::from_fn(|k| Tug { hand: None, hang: self.hangs(k as u8) as u8 });
        let solo = self.foot() == 1;
        for i in 0..self.crew.len() {
            let (works, d, hand) = { let m = &self.crew[i]; (m.works, m.d, m.hand) };
            if let Some(Hold::Handle(k)) = self.crew[i].grip {
                let m = &mut self.crew[i];
                m.work += d.length();
                // повёл мышью заметно — дверь слушается руки, а не щелчка
                if m.work > 0.12 {
                    self.van.doors[k as usize].push = 0.;
                }
                let f = &FRAMES[k as usize];
                let pull = self.stroke(i).dot(f.swing(self.van.doors[k as usize].angle)) / (f.long * GRAB.0);
                let t = &mut tugs[k as usize];
                t.hand = Some(t.hand.unwrap_or(0.) + pull);
                continue;
            }
            let Some(grip) = self.crew[i].grip else { continue };
            if !works {
                let m = &mut self.crew[i];
                match grip {
                    Hold::Key => self.van.key = 0.,
                    // канистра выравнивается сама
                    Hold::Filler | Hold::Radiator => m.work = (m.work - 3. * dt).max(0.),
                    _ => {}
                }
                continue;
            }
            // по кругу: насколько повернулось направление движения руки, против часовой — плюс
            let circle = {
                let m = &mut self.crew[i];
                let now = Vec2::new(-hand.x, hand.y);
                if now.length() > 1.1 {
                    let a = if m.turn == Vec2::ZERO { 0. } else { m.turn.perp_dot(now).atan2_x(m.turn.dot(now)) };
                    m.turn = now;
                    a.clamp(-0.9, 0.9) / TAU
                } else {
                    0.
                }
            };
            match grip {
                Hold::Key => {
                    self.van.key += d.length() * 1.1;
                    if self.van.key >= 1. {
                        self.ignition(i);
                    }
                    self.van.key = self.van.key.max(0.);
                }
                Hold::Pump => {
                    if !self.road.pump(self.spot(i)) || self.ware(i) != Some(Ware::Hose) || self.van.fuel >= 1. {
                        self.release(i);
                    } else {
                        self.van.fuel = (self.van.fuel + dt * 0.15).min(1.);
                        self.crew[i].work = self.van.fuel;
                    }
                }
                Hold::Jack(_) => {
                    let Some(j) = &mut self.van.jack else { continue };
                    let was = (j.lift * 8.) as i32;
                    j.lift = (j.lift + d.y.abs() * 0.15).min(1.);
                    if j.lift >= 1. {
                        j.set = true;
                    }
                    let (click, done) = ((j.lift * 8.) as i32 != was, j.lift >= 1.);
                    self.crew[i].work = j.lift;
                    if click {
                        self.say(Fx::Tick(i as u8));
                    }
                    if done {
                        self.release(i);
                    }
                }
                Hold::Nuts(w) => {
                    let t = &mut self.van.wheels[w as usize];
                    let was = (t.nuts * 12.) as i32;
                    t.nuts = (t.nuts - circle * 0.2).clamp(0., 1.);
                    let (now, whole) = (t.nuts, t.tyre == Some(Tyre::Whole));
                    self.crew[i].work = now;
                    if (now * 12.) as i32 != was {
                        self.say(Fx::Tick(i as u8));
                    }
                    if if whole { now >= 1. } else { now <= 0. } {
                        self.release(i);
                    }
                }
                Hold::Bolts(k) => {
                    let t = &mut self.things[k as usize];
                    let was = (t.bolts * 12.) as i32;
                    t.bolts = (t.bolts - circle * 0.2).min(1.);
                    let now = t.bolts;
                    self.crew[i].work = now;
                    if (now * 12.) as i32 != was {
                        self.say(Fx::Tick(i as u8));
                    }
                    if now <= 0. {
                        self.things[k as usize].bolts = 0.;
                        self.release(i);
                    }
                }
                Hold::Lamp(s) => {
                    let x = &mut self.van.lamps[s as usize];
                    *x -= d.x.abs() * 0.17;
                    if *x <= 0.04 {
                        *x = 0.;
                        self.release(i);
                    }
                }
                Hold::Glass => {
                    self.van.glass -= d.x.abs() * 0.13;
                    if self.van.glass <= 0.04 {
                        self.van.glass = 0.;
                        self.release(i);
                    }
                }
                Hold::Hood => {
                    self.van.hood = (self.van.hood + d.y * 0.4).clamp(0.05, 1.2);
                    if hand.y < -2.6 {
                        self.van.shut = true;
                        self.release(i);
                        self.say(Fx::HoodShut);
                    }
                }
                Hold::Filler | Hold::Radiator => self.pour(i, grip, dt),
                Hold::Bar(k) => {
                    let b = &mut self.bars[k as usize];
                    b.up = (b.up + d.y * 0.55).clamp(0., 1.);
                    self.crew[i].work = b.up;
                }
                Hold::Mate(j) | Hold::Heal(j) => self.help(i, j as usize, grip, dt),
                Hold::Brace(k) if self.box_in_reach(i, k) => {
                    self.crew[i].work += dt;
                    self.things[k as usize].vel = Vec2::ZERO;
                }
                Hold::Fit(k) | Hold::Pins(k) => {
                    // в одиночку сам держит и сам забивает, вдвое дольше
                    if matches!(grip, Hold::Fit(_)) && !solo {
                        continue;
                    }
                    let was = (self.pins * 6.) as i32;
                    self.pins += d.y.abs() * if solo { 0.045 } else { 0.09 };
                    self.crew[i].work = self.pins.min(1.);
                    if (self.pins * 6.) as i32 != was {
                        self.say(Fx::Strike(i as u8));
                    }
                    if self.pins >= 1. {
                        self.remount(k);
                    }
                }
                _ => {}
            }
        }
        self.cabin_tick(dt);
        for (k, t) in tugs.iter_mut().enumerate() {
            let d = &mut self.van.doors[k];
            let mut leaf = d.leaf();
            let hand = leaf.pushed(if FRAMES[k].rear { 1.9 } else { 1.1 }, dt);
            d.set(leaf);
            if !d.on {
                d.push = 0.;
                continue;
            }
            match hand {
                Ok(Some(w)) => t.hand = Some(t.hand.unwrap_or(0.) + w),
                Ok(None) => {}
                Err(()) => self.say(Fx::Van(Clank::Slam(k as u8, 0.35))),
            }
        }
        tugs
    }

    /// Дверь снова на петлях, прочность — половина прежней.
    fn remount(&mut self, k: u8) {
        self.pins = 0.;
        for i in 0..self.crew.len() {
            if matches!(self.crew[i].grip, Some(Hold::Fit(n) | Hold::Pins(n)) if n == k) {
                if self.crew[i].grip == Some(Hold::Fit(k))
                    && let Some(t) = self.lose(i)
                {
                    let door = &mut self.things[t as usize];
                    if k < 2 {
                        self.cab.mirror[k as usize] = door.mirror.take();
                    }
                    door.at = At::Gone;
                }
                self.release(i);
            }
        }
        self.van.doors[k as usize] = Door { latched: false, ..Door::new(self.hinges[k as usize] * 0.5) };
        self.say(Fx::Van(Clank::Slam(k, 0.5)));
    }

    /// Струя попадает в горловину, пока канистра наклонена ровно настолько, насколько нужно: чем она пустее, тем сильнее.
    /// На кочках и на мотающейся двери угол гуляет сам.
    fn pour(&mut self, i: usize, grip: Hold, dt: f32) {
        let shake = self.van.jolt * 0.04 + self.van.lean.x * 1.2;
        let m = &mut self.crew[i];
        m.work = (m.work - m.d.y * 0.8).clamp(0., 1.);
        let tilt = m.work;
        let Some(k) = m.item else { return };
        let (Ware::Can(left) | Ware::Water(left)) = &mut self.things[k as usize].ware else { return };
        let sweet = sweet(*left);
        self.stream = (0., false);
        if tilt < sweet - 0.22 || *left <= 0. {
            return;
        }
        let rate = 0.11 * dt;
        let hit = grip == Hold::Radiator || (tilt + shake - sweet).abs() < 0.17;
        *left = (*left - rate * if grip == Hold::Radiator { 3. } else { 1. }).max(0.);
        self.stream = (1., hit);
        let empty = *left <= 0.;
        if grip == Hold::Radiator {
            self.van.heat = (self.van.heat - 34. * dt).max(0.);
            self.van.lock = (self.van.lock - 14. * dt).max(0.);
        } else if hit {
            self.van.fuel = (self.van.fuel + rate * 0.9).min(1.);
        }
        if empty || grip == Hold::Filler && self.van.fuel >= 1. {
            self.release(i);
        }
    }

    // ------------------------------------------------------------ ноги

    /// Лестница занята: лезут по одному.
    fn climbed(&self) -> bool {
        self.crew.iter().any(|m| m.on && m.stand == Stand::Ladder)
    }

    /// Взялся за лестницу: с земли — внизу, с крыши — наверху. Руки нужны обе.
    fn rungs(&mut self, i: usize) {
        if self.slips(i) {
            return self.say(Fx::Slip(i as u8));
        }
        match self.ware(i) {
            Some(w) if w.big() => self.drop_item(i),
            Some(w) if w.long() || w == Ware::Book => self.wield(i, None),
            _ => {}
        }
        self.say(Fx::Grab(i as u8));
        let m = &mut self.crew[i];
        m.rung = if m.stand == Stand::Roof { 0.92 } else { 0. };
        (m.stand, m.pos, m.vel, m.pace, m.grip, m.away) = (Stand::Ladder, LADDER, Vec2::ZERO, Vec2::ZERO, None, false);
        m.m = Moves { ground: true, ..default() };
    }

    /// По крыше ходят, как по кузову, только стен нет: поручень по краю держит шаг, но не того, кого сорвало или кто прыгнул.
    /// Присел — держится.
    fn roam(&mut self, i: usize, way: Vec2, it: &Intent, dt: f32) {
        let (throw, lying) = (-self.van.acc, self.crew[i].down);
        let m = &mut self.crew[i];
        let hold = if lying { 1.6 } else if it.duck || m.grip.is_some_and(|h| !matches!(h, Hold::Mate(_))) { HOLD } else { FEET };
        let want = turn(way, -self.van.yaw) * WALK * 0.72 * if it.duck { 0.45 } else { 1. };
        let slips = throw.length() > hold;
        if slips {
            m.vel += throw * dt;
        }
        m.vel -= m.vel.clamp_length_max(if slips || lying { 1.8 } else { 6. } * dt);
        let ahead = turn(dir(m.look.x), -self.van.yaw);
        let on_foot = Intent { mv: want.normalize_or_zero(), jump: it.jump, duck: it.duck, ..default() };
        let (step, _) = m.m.step(&self.on, Vec2::ZERO, want * dt * METRE, ahead, &on_foot, SPEED, dt);
        let from = m.pos;
        m.pos += step / METRE + m.vel * dt;
        let inside = m.pos.clamp(DECK.0, DECK.1);
        if !slips && !lying && m.m.ground && m.vel.length() < 0.5 {
            m.pos = inside;
        } else if m.pos.distance(inside) > 0.2 {
            let vel = m.vel + want;
            return self.leave(i, vel);
        }
        m.pace = (m.pos - from) / dt;
        m.m.stride((m.pos - from) * METRE, ahead, dt);
    }

    /// Повис на двери.
    pub(super) fn hang(&mut self, i: usize, k: u8) {
        if self.hangs(k) >= 2 {
            return;
        }
        match self.ware(i) {
            Some(w) if w.big() => self.drop_item(i),
            Some(w) if w.long() => self.wield(i, None),
            _ => {}
        }
        let second = self.hangs(k) == 1;
        let at = hook(k, self.van.doors[k as usize].angle, second);
        let m = &mut self.crew[i];
        (m.stand, m.pos, m.vel, m.pace, m.grip, m.away, m.eager) = (Stand::Hang(k), at, Vec2::ZERO, Vec2::ZERO, None, false, true);
        m.m = Moves { ground: true, ..default() };
    }

    /// Оказался в кузове.
    pub(super) fn climb(&mut self, i: usize, at: Vec2) {
        let m = &mut self.crew[i];
        (m.stand, m.pos, m.vel, m.pace, m.grip, m.away) = (Stand::Aboard, at.clamp(Vec2::new(-1.8, -0.52), Vec2::new(WALL, 0.52)), Vec2::ZERO, Vec2::ZERO, None, false);
        m.m = Moves { ground: true, ..default() };
    }

    /// Через проём двери `k` — внутрь: на сиденье или в кузов.
    fn enter(&mut self, i: usize, k: u8) {
        let side = FRAMES[k as usize].side;
        self.say(Fx::Grab(i as u8));
        if k >= 2 {
            self.climb(i, Vec2::new(-1.72, 0.38 * side));
        } else if self.seated(k) || self.ware(i).is_some_and(Ware::big) {
            self.climb(i, Vec2::new(0.1, 0.4 * side));
        } else {
            self.settle(i);
            self.climb(i, Vec2::ZERO);
            let m = &mut self.crew[i];
            (m.stand, m.pos, m.busy) = (Stand::Seat(k), seat(k), 0.35);
        }
    }

    /// Покинул машину: встал на ноги или покатился — смотря на какой скорости. `push` — в осях машины.
    pub(super) fn leave(&mut self, i: usize, push: Vec2) {
        let m = &self.crew[i];
        if !m.rides() {
            return;
        }
        // с сиденья и из проёма — сразу за борт, чтобы не застрять в нём
        let mut p = m.pos;
        match m.stand {
            Stand::Seat(k @ 0..2) => p = Vec2::new(0.75, FRAMES[k as usize].side * (HULL.y + R + 0.1)),
            Stand::Aboard | Stand::Seat(_) => p.x = -HULL.x - R - 0.05,
            Stand::Roof => p = overboard(p),
            _ => {}
        }
        let vel = self.van.flow(p) + turn(push, self.van.yaw);
        let at = self.van.world(p);
        // на склоне порог с одной стороны ниже, с другой выше
        let z = (self.van.out(p.extend(m.feet())).z - self.road.up(at)).max(0.) * METRE;
        let m = &mut self.crew[i];
        (m.stand, m.pos, m.vel, m.grip, m.busy) = (Stand::Ground, at, vel, None, 0.);
        m.m = Moves { z, ground: false, ..default() };
        if vel.length() > TUMBLE {
            self.fall(i, vel);
        } else {
            // на малом ходу подхватывает ногами
            self.crew[i].vel *= 0.4;
        }
    }

    /// Свалился: лежит, пока не поднимут.
    pub(super) fn fall(&mut self, i: usize, vel: Vec2) {
        if self.crew[i].down {
            return;
        }
        if matches!(self.crew[i].stand, Stand::Hang(_) | Stand::Ladder) {
            self.leave(i, Vec2::ZERO);
            if self.crew[i].down {
                return;
            }
        }
        self.release(i);
        self.drop_item(i);
        // раненый водитель сползает в кузов: место свободно
        if let Stand::Seat(_) = self.crew[i].stand {
            let y = self.crew[i].pos.y;
            self.climb(i, Vec2::new(WALL, y));
        }
        let m = &mut self.crew[i];
        (m.down, m.vel, m.knife, m.busy) = (true, vel, false, 0.);
        m.blow = Blow { push: (vel * METRE).clamp_length_max(120.).extend(30.), head: false };
        m.m = Moves { z: m.m.z, ground: m.m.ground, ..default() };
        self.say(Fx::Fall(i as u8));
    }

    /// E у машины: повиснуть, запрыгнуть, спрыгнуть, встать с сиденья. Сделал ли что-нибудь.
    pub(super) fn leap(&mut self, i: usize) -> bool {
        let Some((what, _)) = self.hop(i) else { return false };
        match what {
            Hop::Push(k) => self.brace(i, k),
            Hop::Cling(k) => self.cling(i, k),
            Hop::In(k) => self.enter(i, k),
            Hop::Rungs => self.rungs(i),
            Hop::Off if self.crew[i].stand == Stand::Ladder => {
                self.leave(i, Vec2::NEG_Y * 1.4);
                self.crew[i].m.vz = 30.;
            }
            Hop::Off => {
                let Stand::Hang(k) = self.crew[i].stand else { return false };
                let f = &FRAMES[k as usize];
                self.leave(i, if f.rear { Vec2::NEG_X } else { Vec2::Y * f.side } * 1.4);
                self.crew[i].m.vz = 30.;
            }
            Hop::Out(k) => self.leave(i, Vec2::Y * FRAMES[k as usize].side * 1.2),
            Hop::Up => {
                let y = self.crew[i].pos.y;
                self.climb(i, Vec2::new(WALL, y));
                self.crew[i].busy = 0.35;
            }
        }
        true
    }

    /// Куда жмёт идти, в мире.
    fn way(&self, i: usize, it: &Intent) -> Vec2 {
        let ahead = dir(self.crew[i].look.x);
        (ahead * it.mv.y - ahead.perp() * it.mv.x).clamp_length_max(1.)
    }

    pub(super) fn walk(&mut self, its: &[Intent], dt: f32) {
        for i in 0..self.crew.len() {
            if !self.crew[i].on || self.table.seated(i) {
                continue;
            }
            let mut it = its[i];
            let m = &mut self.crew[i];
            m.busy = (m.busy - dt).max(0.);
            if m.down {
                it = Intent { aim: it.aim, ..default() };
            }
            // руки заняты делом у машины — не бегают и не катаются
            let tied = m.grip.is_some();
            let heavy = self.ware(i).map_or(1., Ware::load);
            let way = self.way(i, &it);
            match self.crew[i].stand {
                Stand::Ground => {
                    if let Some(Hold::Bumper(k)) = self.crew[i].grip && self.push_step(i, k, &it, dt) {
                        continue;
                    }
                    let m = &mut self.crew[i];
                    let run = it.alt_held && it.mv.y > 0.3 && !tied && heavy > 0.75;
                    let mut on_foot = Intent { mv: way, ..it };
                    if tied || heavy < 0.9 {
                        (on_foot.duck_press, on_foot.jump) = (false, false);
                    }
                    m.m.sprint(run, &on_foot, dt);
                    let load = heavy * if matches!(m.grip, Some(Hold::Mate(_))) { 0.55 } else { 1. };
                    let speed = WALK * (1. + (SPRINT - 1.) * m.m.run / moves::RAISE) * m.m.pace() * load;
                    let ahead = dir(m.look.x);
                    let (step, beat) = m.m.step(&self.on, Vec2::ZERO, way * speed * dt * METRE, ahead, &on_foot, SPEED, dt);
                    let slow = (-if m.down { 1.3 } else { 5. } * dt).exp_x();
                    // лёжа скользит по дороге и останавливается
                    let step = if m.down { Vec2::ZERO } else { step / METRE };
                    let from = m.pos;
                    m.pos += step + m.vel * dt;
                    // на отвесное не залезть, а вниз — пожалуйста
                    if self.road.up(m.pos) - self.road.up(from) > 1.2 * m.pos.distance(from) {
                        (m.pos, m.vel) = (from, Vec2::ZERO);
                    }
                    if m.m.ground {
                        m.vel *= slow;
                        if m.vel.length() < 0.05 {
                            m.vel = Vec2::ZERO;
                        }
                    }
                    if let Some(b) = beat {
                        self.say(Fx::Step(i as u8, b));
                    }
                    self.bump_into(i, way, dt);
                    let m = &mut self.crew[i];
                    m.pace = (m.pos - from) / dt - m.vel;
                    m.m.stride((m.pos - from) * METRE, ahead, dt);
                }
                Stand::Aboard => self.sway(i, way, &it, dt),
                Stand::Roof => self.roam(i, way, &it, dt),
                // W — вверх, S — вниз, куда бы ни глядел
                Stand::Ladder => {
                    let m = &mut self.crew[i];
                    m.pos = LADDER;
                    m.rung += it.mv.y * CLIMB / (ROOF - STEP) * dt;
                    if m.rung >= 1. {
                        (m.stand, m.pos, m.rung) = (Stand::Roof, Vec2::new(LADDER.x, DECK.0.y + 0.05), 0.);
                    } else if m.rung < 0. || it.jump {
                        m.rung = m.rung.max(0.);
                        self.leave(i, Vec2::NEG_Y * 1.2);
                    }
                }
                Stand::Seat(k @ 2..) => self.crew[i].pos = seat(k),
                Stand::Seat(k) => {
                    // дверь открыта, не держится — в крутом повороте вылетает; водитель держится за руль
                    let f = &FRAMES[k as usize];
                    let out = -self.van.acc.y * f.side;
                    let holds = tied || k == 0 && out < 5.2;
                    self.crew[i].pos = seat(k);
                    if self.van.doors[k as usize].open() && out > 3.9 && !holds {
                        self.leave(i, Vec2::Y * f.side * 1.5);
                    }
                }
                Stand::Hang(k) => {
                    let d = self.van.doors[k as usize];
                    if !d.on {
                        self.leave(i, Vec2::ZERO);
                        continue;
                    }
                    let second = self.crew[..i].iter().any(|m| m.on && m.stand == Stand::Hang(k));
                    self.crew[i].pos = hook(k, d.angle, second);
                    // дверь открыта и идёт внутрь — вошёл
                    let f = &FRAMES[k as usize];
                    let inward = if f.rear { Vec2::X } else { Vec2::NEG_Y * f.side };
                    self.crew[i].eager &= it.mv.y > 0.5;
                    if d.open() && it.mv.y > 0.5 && !self.crew[i].eager && !self.crew[i].works && self.crew[i].busy <= 0. && dir(self.crew[i].look.x - self.van.yaw).dot(inward) > 0.55 {
                        self.enter(i, k);
                    }
                }
            }
            self.keep_grip(i);
        }
        self.tethers(dt);
        self.crowd();
    }

    /// Отпускает само, если дотянуться уже нельзя.
    fn keep_grip(&mut self, i: usize) {
        let Some(g) = self.crew[i].grip else { return };
        let (eye, _) = self.eye(i);
        if let Hold::Handle(k) = g
            && self.crew[i].stand == Stand::Ground
            && self.van.speed() > 1.6
        {
            // машина пошла, а рука на ручке: понесло
            self.release(i);
            if self.van.doors[k as usize].on {
                self.hang(i, k);
            }
            return;
        }
        if let Hold::Mate(_) = g {
            // Оба должны закончить шаг, прежде чем измерять натяжение.
            return;
        }
        if let Hold::Brace(k) = g {
            if !self.box_in_reach(i, k) {
                self.release(i);
            }
            return;
        }
        // канистру над горловиной и дверь в проёме видно и так: проверяем только расстояние
        let near = self.spots(i).into_iter().find(|s| s.0 == g).is_some_and(|s| s.1.distance(eye) < REACH * 1.2);
        if !near {
            self.release(i);
        }
    }

    /// Пеший против деревьев, кузова и дверей.
    fn bump_into(&mut self, i: usize, way: Vec2, dt: f32) {
        let p = self.crew[i].pos;
        for s in self.road.near(p, 1.5).filter(|s| s.what != What::Branch) {
            if let Some(out) = s.push(self.crew[i].pos, R) {
                self.crew[i].pos += out;
            }
        }
        let l = self.van.local(self.crew[i].pos);
        let far = HULL + R;
        let own = self.crew[i].pace.clamp_length_max(6.);
        if l.x.abs() < far.x && l.y.abs() < far.y {
            let want = turn(way, -self.van.yaw);
            let calm = self.van.flow(l).distance(own + self.crew[i].vel) < 3.6 && !self.crew[i].down && self.crew[i].grip.is_none();
            let k = leaf(l.y);
            if calm && l.x < -1.8 && l.y.abs() < 0.78 && want.x > 0.3 && self.van.doors[k].open() {
                return self.enter(i, k as u8);
            }
            for k in 0..2 {
                let side = FRAMES[k].side;
                if calm && (0.2..1.3).contains(&l.x) && l.y * side > 0. && want.y * side < -0.3 && self.van.doors[k].open() {
                    return self.enter(i, k as u8);
                }
            }
            let deep = far - l.abs();
            let sign = |x: f32| if x < 0. { -1. } else { 1. };
            let out = if deep.x < deep.y { Vec2::X * sign(l.x) * deep.x } else { Vec2::Y * sign(l.y) * deep.y };
            let n = turn(out, self.van.yaw).normalize_or_zero();
            let hit = (self.van.flow(l) - self.crew[i].vel).dot(n);
            self.crew[i].pos = self.van.world(l + out);
            if hit > 2.7 && self.van.speed() > 2.7 {
                self.fall(i, n * hit * 1.1 + self.van.vel * 0.35);
            } else if self.crew[i].m.ground && hit > 0. {
                // машину подпирает собой, а не скользит под неё
                let along = self.crew[i].vel.dot(n).min(0.);
                self.crew[i].vel -= n * along;
            }
        }
        // распахнутая дверь: на ходу сметает, стоя — упирается
        for k in 0..4 {
            let (f, d) = (&FRAMES[k], self.van.doors[k]);
            if !d.on || d.angle < 0.15 || self.crew[i].grip == Some(Hold::Handle(k as u8)) {
                continue;
            }
            let l = self.van.local(self.crew[i].pos) - f.hinge;
            let along = f.along(d.angle);
            let t = l.dot(along);
            let gap = along.perp_dot(l);
            if !(0.12..f.long + 0.05).contains(&t) || gap.abs() > R + 0.05 {
                continue;
            }
            let n = along.perp() * if gap < 0. { -1. } else { 1. };
            let tip = turn(f.at(d.angle, t / f.long, 0.), 0.);
            let hit = (self.van.flow(tip) + turn(f.swing(d.angle), self.van.yaw) * d.vel * t - self.crew[i].vel).dot(turn(n, self.van.yaw));
            self.crew[i].pos += turn(n, self.van.yaw) * (R + 0.05 - gap.abs()).min(3. * dt + 0.04);
            if hit > 3.4 {
                self.fall(i, turn(n, self.van.yaw) * hit);
                self.van.doors[k].vel *= -0.4;
                self.say(Fx::Van(Clank::Slam(k as u8, 0.6)));
            }
        }
    }

    /// Стоит в кузове: ноги держат, пока не качнуло сильнее. Дальше едет по полу — и в открытую дверь.
    fn sway(&mut self, i: usize, way: Vec2, it: &Intent, dt: f32) {
        let (acc, lying) = (self.van.acc, self.crew[i].down);
        let hold = if lying { 1.6 } else if it.duck || self.crew[i].grip.is_some_and(|h| !matches!(h, Hold::Mate(_))) { HOLD } else { FEET };
        let load = self.ware(i).map_or(1., Ware::load);
        let m = &mut self.crew[i];
        let want = turn(way, -self.van.yaw) * WALK * 0.72 * load * if m.grip.is_some() { 0.35 } else { 1. };
        let throw = -acc;
        // сорвало с места — подошвы держат втрое хуже, пока не отпустит
        let slips = throw.length() > hold;
        if slips {
            m.vel += throw * dt;
        }
        m.vel -= m.vel.clamp_length_max(if slips || lying { 1.8 } else { 6. } * dt);
        let ahead = turn(dir(m.look.x), -self.van.yaw);
        let on_foot = Intent { mv: want.normalize_or_zero(), jump: it.jump, duck: it.duck, ..default() };
        let (step, _) = m.m.step(&self.on, Vec2::ZERO, want * dt * METRE, ahead, &on_foot, SPEED, dt);
        let from = m.pos;
        m.pos += step / METRE + m.vel * dt;
        // дошёл до лавки и жмёт дальше — сел лицом назад
        let stuck = m.pos.x > WALL && want.x > 0.4 && !slips && !lying && m.busy <= 0. && m.grip.is_none();
        m.pos.x = m.pos.x.min(WALL);
        if stuck {
            let y = m.pos.y;
            if let Some(k) = (2..SEATS).filter(|&k| !self.seated(k) && (seat(k).y - y).abs() < 0.3).min_by(|&a, &b| (seat(a).y - y).abs().total_cmp(&(seat(b).y - y).abs())) {
                return self.hold(i, Hold::Sit(k), false);
            }
        }
        let m = &mut self.crew[i];
        let side = HULL.y - 0.05 - R;
        if m.pos.y.abs() > side {
            // ударился о борт
            m.pos.y = m.pos.y.clamp(-side, side);
            m.vel.y *= -0.2;
        }
        let k = leaf(m.pos.y);
        let edge = TAIL + R;
        let d = &mut self.van.doors[k];
        if m.pos.x < edge {
            if d.open() {
                if m.pos.x < TAIL - 0.02 {
                    let vel = m.vel + want;
                    return self.leave(i, vel);
                }
            } else {
                let press = (edge - m.pos.x) / dt;
                m.pos.x = edge;
                m.vel.x *= -0.15;
                // опёрся на незащёлкнутую — распахнулась
                if !d.latched && press > 0.2 {
                    d.vel += (press * 2.4).min(16.) * dt * 6.;
                }
            }
        }
        let m = &mut self.crew[i];
        m.pace = (m.pos - from) / dt;
        m.m.stride((m.pos - from) * METRE, ahead, dt);
    }

    /// Чушпаны не стоят друг в друге.
    fn crowd(&mut self) {
        for i in 0..self.crew.len() {
            for j in 0..i {
                let (a, b) = (&self.crew[i], &self.crew[j]);
                let walks = |s: Stand| matches!(s, Stand::Ground | Stand::Aboard | Stand::Roof);
                if !a.on || !b.on || a.stand != b.stand || !walks(a.stand) || a.down || b.down {
                    continue;
                }
                let gap = a.pos - b.pos;
                let far = gap.length();
                if far < R * 1.9 {
                    let n = if far > 1e-3 { gap / far } else { Vec2::Y };
                    let by = n * (R * 1.9 - far) * 0.25;
                    if !self.table.seated(i) {
                        self.crew[i].pos += by;
                    }
                    if !self.table.seated(j) {
                        self.crew[j].pos -= by;
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ вещи

    /// Груз лежит сам по себе: колесо катается, канистры скользят, в повороте всё улетает в открытые двери.
    pub(super) fn cargo(&mut self, dt: f32) {
        let van = self.van.clone();
        self.unhook(&van);
        self.apart();
        for k in 0..self.things.len() {
            if self.things[k].thrown.is_some() {
                self.hit_with(k);
            }
            let t = &mut self.things[k];
            if t.bolts > 0. || t.still {
                continue;
            }
            let round = matches!(t.ware, Ware::Wheel(_));
            let case = matches!(t.ware, Ware::Case(..));
            let impact = |at| if case { Fx::Rattle(at) } else { Fx::Clunk(at) };
            let fall = |t: &mut Thing| {
                if t.z > 0. || t.vz > 0. {
                    t.vz -= 9.8 * dt;
                    t.z += t.vz * dt;
                    if t.z <= 0. {
                        let hard = t.vz < -1.5;
                        let bounce = if round { 0.35 } else if case { 0.28 } else { 0.16 };
                        (t.z, t.vz, t.thrown) = (0., if hard { -t.vz * bounce } else { 0. }, None);
                        return hard;
                    }
                }
                false
            };
            match t.at {
                At::Cargo => {
                    if case && self.crew.iter().any(|m| m.on && m.grip == Some(Hold::Brace(k as u16))) {
                        t.vel = Vec2::ZERO;
                        continue;
                    }
                    let mut hard = fall(t);
                    if t.z > 1.16 {
                        hard = true;
                        (t.z, t.vz) = (1.16, -t.vz.abs() * 0.25);
                    }
                    // Скользкие пломбы: ящик едет назад даже при обычном разгоне Газели.
                    let grip = if t.z > 0. { 0. } else if round { 0.35 } else if case { 1.15 } else { 2.9 };
                    t.vel -= van.acc * dt;
                    t.vel -= t.vel.clamp_length_max(grip * dt);
                    let step = t.vel * dt;
                    t.pos += step;
                    t.roll += step.dot(dir(t.yaw)) / RIM;
                    if t.vel.length() > 0.4 && round {
                        let want = t.vel.y.atan2_x(t.vel.x);
                        t.yaw = wrap(t.yaw + wrap(want - t.yaw).clamp(-4. * dt, 4. * dt));
                    }
                    let wide = if round { 0.17 } else if case { 0.1 } else { 0. };
                    if t.pos.y.abs() > 0.62 - wide {
                        hard |= t.vel.y.abs() > 0.85;
                        t.pos.y = t.pos.y.clamp(wide - 0.62, 0.62 - wide);
                        t.vel.y *= -0.3;
                    }
                    if t.pos.x > WALL + 0.1 - wide {
                        hard |= t.vel.x > 0.85;
                        (t.pos.x, t.vel.x) = (WALL + 0.1 - wide, t.vel.x * -0.3);
                    }
                    let door = &van.doors[leaf(t.pos.y)];
                    if t.pos.x < wide - 1.85 && !door.open() {
                        let press = -t.vel.x;
                        hard |= press > 0.85;
                        (t.pos.x, t.vel.x) = (wide - 1.85, t.vel.x * -0.3);
                        if !door.latched && press > 0.3 {
                            self.van.doors[leaf(t.pos.y)].vel += press * if case { 2.4 } else { 1.2 };
                        }
                    } else if t.pos.x < -2.2 {
                        // Летящий ящик сохраняет высоту, скорость замаха и качение машины.
                        let world = van.out(t.pos.extend(FLOOR + t.z));
                        t.z = (world.z - self.road.up(world.truncate())).max(0.);
                        t.vel = van.flow(t.pos) + turn(t.vel, van.yaw);
                        (t.at, t.pos, t.yaw) = (At::World, world.truncate(), wrap(t.yaw + van.yaw));
                        let at = t.pos;
                        self.say(Fx::Lost(k as u16));
                        if case {
                            self.say(Fx::Rattle(at));
                        }
                        continue;
                    }
                    if hard {
                        let at = van.world(t.pos);
                        self.say(impact(at));
                    }
                }
                At::World => {
                    if t.z > 0. && toss::catch_at_tail(&van, &self.road, t) {
                        continue;
                    }
                    let struck = keep_out(&van, t);
                    if t.vel == Vec2::ZERO && t.z <= 0. && t.vz <= 0. {
                        continue;
                    }
                    let mut hard = fall(t);
                    let grip = if t.z > 0. { 0. } else if round { 0.8 } else if case { 1.45 } else { 5. };
                    if t.z <= 0. {
                        // Компонента тяжести вдоль склона, пока вещь не остановилась.
                        let up = |x: f32, y: f32| self.road.up(t.pos + Vec2::new(x, y));
                        t.vel -= Vec2::new(up(0.5, 0.) - up(-0.5, 0.), up(0., 0.5) - up(0., -0.5)) * 8. * dt;
                    }
                    t.vel -= t.vel.clamp_length_max(grip * dt);
                    let step = t.vel * dt;
                    if t.z > 0. {
                        t.z = (t.z + self.road.up(t.pos) - self.road.up(t.pos + step)).max(0.001);
                    }
                    t.pos += step;
                    t.roll += step.length() / RIM;
                    if round && t.vel.length() > 0.3 {
                        t.yaw = t.vel.y.atan2_x(t.vel.x);
                    }
                    for s in self.road.near(t.pos, 1.) {
                        if let Some(out) = s.push(t.pos, t.ware.wide()) {
                            t.pos += out;
                            let n = out.normalize_or_zero();
                            hard |= t.vel.dot(n) < -1.5;
                            t.vel -= n * t.vel.dot(n).min(0.) * 1.4;
                        }
                    }
                    if hard || struck > 1.5 {
                        let at = t.pos;
                        self.say(impact(at));
                    }
                }
                _ => {}
            }
        }
    }

    /// Дверь сорвало — запаска падает рядом; а висит — створка об этом знает.
    fn unhook(&mut self, van: &Van) {
        let spare = self.racked(SPARE);
        self.van.doors[SPARE as usize].spare = spare.is_some();
        if let Some(k) = spare.filter(|_| !van.doors[SPARE as usize].on) {
            let p = self.rack(SPARE);
            let t = &mut self.things[k];
            (t.at, t.pos, t.vel, t.z) = (At::World, van.world(p.truncate() - Vec2::X * 0.3), van.flow(p.truncate()) * 0.7, 0.5);
        }
    }

    /// Вещи в кузове не лежат друг в друге.
    fn apart(&mut self) {
        for a in 0..self.things.len() {
            if self.things[a].at != At::Cargo {
                continue;
            }
            for b in 0..a {
                let (p, q) = (self.things[a], self.things[b]);
                if q.at != At::Cargo || (p.z - q.z).abs() > 0.25 {
                    continue;
                }
                let gap = p.pos - q.pos;
                let (far, need) = (gap.length(), p.ware.wide() + q.ware.wide());
                if far < need {
                    let n = if far > 1e-3 { gap / far } else { Vec2::Y };
                    let by = n * (need - far) * 0.15;
                    if !self.holds(Hold::Brace(a as u16)) {
                        self.things[a].pos += by;
                    }
                    if !self.holds(Hold::Brace(b as u16)) {
                        self.things[b].pos -= by;
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ отставшие

    /// Буря накрыла пешего — через километр он стоит на обочине и голосует. Машина ушла без него — не беда, пока буря не догнала.
    pub(super) fn strays(&mut self, dt: f32) {
        let van = self.van.spot.d;
        for i in 0..self.crew.len() {
            let m = &self.crew[i];
            if !m.on || m.rides() {
                (self.crew[i].lost, self.crew[i].sand) = (0., (m.sand - dt).max(0.));
                continue;
            }
            let d = self.road.find(m.pos).d;
            let near = m.pos.distance(self.van.pos);
            // подъехали — снова со всеми; проехали мимо — встанет ещё дальше
            let away = m.away && near >= 7.;
            let missed = away && van > d + 45.;
            let m = &mut self.crew[i];
            (m.away, m.lost) = (away, if missed { m.lost + dt } else { 0. });
            // в буре не конец сразу: чем глубже, тем гуще песок, а выбрался к краю — отпускает
            let deep = ((self.storm - d) / super::DEEP).clamp(0., 1.);
            m.sand = if deep > m.sand { (m.sand + dt / super::CHOKE).min(deep) } else { (m.sand - dt).max(deep) };
            let buried = m.sand >= 1.;
            if buried || m.late() >= 1. {
                // слоты при нём, а большое в лапах не удержал
                self.settle(i);
                self.wield(i, None);
                let goal = (van + 1000.).min(self.road.len - 120.);
                if goal <= d + 1. {
                    // до ворот рукой подать, дальше ставить некуда: стоит, где стоял, пока не подберут
                    let m = &mut self.crew[i];
                    let first = !std::mem::replace(&mut m.away, true);
                    m.lost = 0.;
                    if buried && first {
                        self.say(Fx::Left(i as u8));
                    }
                    continue;
                }
                let side = if i % 2 == 0 { 1. } else { -1. };
                let (at, way) = self.hitch(goal, side);
                self.crew[i] = Mate { away: true, look: self.crew[i].look, raw: self.crew[i].raw, bag: self.crew[i].bag, coins: self.crew[i].coins, ..Mate::new(true, Stand::Ground, at, way.y.atan2_x(way.x)) };
                self.say(Fx::Left(i as u8));
            }
        }
    }

    /// Место на обочине у метра `d`, где ничего не стоит и под ногами не вода.
    fn hitch(&self, d: f32, side: f32) -> (Vec2, Vec2) {
        for k in 0..160 {
            // с одной стороны бывает отбойник над обрывом
            let (at, way) = self.road.pose(0, d - (k / 2) as f32 * 4., side * (HALF + 0.9) * if k % 2 == 0 { 1. } else { -1. });
            let s = self.road.find(at);
            let bad = matches!(self.road.pieces[s.piece].kind, Kind::Bridge | Kind::Post | Kind::Fork) || matches!(s.ground, Soil::Water(_));
            if !bad && self.road.near(at, 1.).all(|o| o.push(at, R + 0.3).is_none()) {
                return (at, way);
            }
        }
        self.road.pose(0, d, 0.)
    }
}

/// Вещь на дороге против фургона: борт, морда и распахнутая дверь отталкивают её и уносят с собой. С какой силой стукнуло.
/// Плоское — дверь, ствол, патроны — на земле проходит под днищем.
fn keep_out(van: &Van, t: &mut Thing) -> f32 {
    let r = t.ware.wide();
    let l = van.local(t.pos);
    if l.length_squared() > 12. || t.z > ROOF || t.z < 0.25 && matches!(t.ware, Ware::Door(..) | Ware::Gun(..) | Ware::Ammo | Ware::Book | Ware::Coins(_)) {
        return 0.;
    }
    let mut most = 0f32;
    let mut push = |t: &mut Thing, out: Vec2, flow: Vec2| {
        let n = turn(out, van.yaw).normalize_or_zero();
        t.pos += turn(out, van.yaw);
        let hit = (flow - t.vel).dot(n);
        if hit > 0. {
            // сбитое отлетает чуть вбок, а не едет перед бампером
            t.vel += n * hit * 1.15 + turn(Vec2::Y * if l.y < 0. { -0.25 } else { 0.25 } * hit, van.yaw);
            t.vz = t.vz.max((hit * 0.12).min(1.6));
            most = most.max(hit);
        }
    };
    let far = HULL + r;
    if l.abs().cmplt(far).all() {
        let deep = far - l.abs();
        let sign = |x: f32| if x < 0. { -1. } else { 1. };
        push(t, if deep.x < deep.y { Vec2::X * sign(l.x) * deep.x } else { Vec2::Y * sign(l.y) * deep.y }, van.flow(l));
    }
    for (f, d) in FRAMES.iter().zip(&van.doors) {
        if !d.on || d.angle < 0.15 {
            continue;
        }
        let q = van.local(t.pos) - f.hinge;
        let along = f.along(d.angle);
        let (u, gap) = (q.dot(along), along.perp_dot(q));
        if (0.1..f.long + r * 0.5).contains(&u) && gap.abs() < r {
            let n = along.perp() * if gap < 0. { -1. } else { 1. };
            push(t, n * (r - gap.abs()), van.flow(f.hinge + along * u) + turn(f.swing(d.angle), van.yaw) * d.vel * u);
        }
    }
    most
}

/// Горловина бака: слева, сразу за водительской дверью.
pub(super) const FILLER: Vec2 = Vec2::new(0.06, 0.83);

/// При каком наклоне из канистры льётся ровно в горловину.
pub(super) fn sweet(left: f32) -> f32 {
    0.36 + 0.44 * (1. - left)
}
