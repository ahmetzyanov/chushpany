//! Проверки правил: всё делается теми же нажатиями, что у игрока, — навёл точку, нажал кнопку, повёл мышью.
use super::van::*;
use super::*;
use crate::common::GameRng;

#[path = "neglushi_push_tests.rs"]
mod push_tests;

const DT: f32 = 1. / 60.;

struct Play {
    run: Run,
    its: Vec<Intent>,
    /// Куда смотрит мышь каждого: в мире.
    aim: Vec<Vec2>,
    rng: GameRng,
}

impl Play {
    fn new(n: usize) -> Play {
        Play::on(n, 7)
    }
    fn on(n: usize, seed: u32) -> Play {
        let mut rng = GameRng(rand::SeedableRng::seed_from_u64(seed as u64));
        let mut run = Run::new(seed, &vec![true; n], &mut rng);
        run.storm = -1e6;
        let aim = run.crew.iter().map(|m| m.look).collect();
        Play { run, its: vec![Intent::default(); n], aim, rng }
    }
    fn tick(&mut self) {
        for (it, aim) in self.its.iter_mut().zip(&self.aim) {
            it.aim = paintball::pack(*aim);
        }
        self.run.tick(&self.its, &mut self.rng, DT);
        for it in &mut self.its {
            *it = it.held();
        }
        assert!(self.run.van.pos.is_finite() && self.run.crew.iter().all(|m| m.pos.is_finite()), "считаем не числа");
    }
    fn wait(&mut self, s: f32) {
        for _ in 0..(s / DT) as usize {
            self.tick();
        }
    }
    /// Поставить пешком в точку в осях машины, лицом к ней.
    fn put(&mut self, i: usize, at: Vec2) {
        let v = &self.run.van;
        let pos = v.world(at);
        let to = v.pos - pos;
        self.aim[i] = Vec2::new(to.y.atan2_x(to.x), -0.2);
        self.run.crew[i] = Mate::new(true, Stand::Ground, pos, self.aim[i].x);
        self.tick();
    }
    fn look(&mut self, i: usize, h: Hold) {
        let spot = self.run.spots(i).into_iter().find(|s| s.0 == h).unwrap_or_else(|| panic!("{i}: рядом нет {h:?}, есть {:?}", self.run.spots(i)));
        self.aim[i] = self.run.gaze(i, spot.1);
        self.its[i].action_held = false;
        self.tick();
    }
    /// Навёл точку и нажал левую кнопку; держит, пока не отпустит `work`, `hold` или следующий взгляд.
    fn grab(&mut self, i: usize, h: Hold) {
        self.look(i, h);
        assert_eq!(self.run.target(i), Some(h), "смотрит не туда");
        (self.its[i].action, self.its[i].action_held) = (true, true);
        self.tick();
    }
    fn click(&mut self, i: usize, h: Hold) {
        self.grab(i, h);
        self.its[i].action_held = false;
        self.tick();
    }
    /// Держит кнопку, а мышь не трогает.
    fn hold(&mut self, i: usize, h: Hold, s: f32) {
        self.grab(i, h);
        self.work(i, s, |_| Vec2::ZERO);
    }
    /// Кладёт вещь ему в карман.
    fn give(&mut self, i: usize, w: Ware) -> u16 {
        self.run.things.push(Thing::new(w, At::World, Vec2::ZERO));
        let k = self.run.things.len() as u16 - 1;
        self.run.pick(i, k);
        k
    }
    fn slot(&mut self, i: usize, n: usize) {
        (self.its[i].main, self.its[i].side) = (n != 1, n != 0);
        self.tick();
    }
    /// Рука: мышь идёт так, сдвиг за секунду в радианах.
    fn work(&mut self, i: usize, s: f32, f: impl Fn(f32) -> Vec2) {
        self.its[i].action_held = true;
        for k in 0..(s / DT) as usize {
            self.aim[i] = regrip(self.aim[i] + f(k as f32 * DT) * DT);
            self.tick();
            if self.run.crew[i].grip.is_none() && !matches!(self.run.crew[i].stand, Stand::Hang(_)) {
                break;
            }
        }
        self.its[i].action_held = false;
    }
    fn nut(&mut self, i: usize, s: f32, way: f32) {
        // по кругу: против часовой — отпускать
        self.work(i, s, move |t| { let a = t * 9. * way; Vec2::new(-a.cos_x(), a.sin_x()) * 3.2 });
    }
}

/// Как экран: у края взгляда рука перехватывает.
fn regrip(a: Vec2) -> Vec2 {
    let y = if a.y < -1.3 { a.y + 1.2 } else if a.y > 0.65 { a.y - 1.2 } else { a.y };
    Vec2::new(wrap(a.x), y)
}

fn updown(t: f32) -> Vec2 {
    Vec2::new(0., if (t * 3.).rem_euclid(2.) < 1. { 3. } else { -3. })
}

#[test]
fn everything_is_within_reach_from_outside() {
    let mut p = Play::new(1);
    p.run.van.doors.iter_mut().for_each(|d| d.latched = true);
    // к каждой ручке подходят спереди от неё и берутся
    for (k, at) in [(0u8, Vec2::new(0.4, 1.5)), (1, Vec2::new(0.4, -1.5)), (2, Vec2::new(-2.7, 0.2)), (3, Vec2::new(-2.7, -0.2))] {
        p.put(0, at);
        p.grab(0, Hold::Handle(k));
        assert_eq!(p.run.crew[0].grip, Some(Hold::Handle(k)));
    }
    for w in 0..4u8 {
        p.run.van.wheels[w as usize].nuts = 0.5;
        let hub = Van::hub(w as usize);
        p.put(0, Vec2::new(hub.x, hub.y.signum() * 1.45));
        p.look(0, Hold::Nuts(w));
        assert_eq!(p.run.target(0), Some(Hold::Nuts(w)), "колесо {w}");
    }
    p.run.van.shut = false;
    p.run.van.hood = 1.;
    p.put(0, Vec2::new(2.6, 0.4));
    p.look(0, Hold::Hood);
    assert_eq!(p.run.target(0), Some(Hold::Hood));
    p.run.van.lamps = [1.; 2];
    p.look(0, Hold::Lamp(0));
    assert_eq!(p.run.target(0), Some(Hold::Lamp(0)));
}

/// Щёлкнул по закрытой двери — открылась сама; вошёл, сел, щёлкнул изнутри — захлопнулась.
#[test]
fn door_opens_by_click_and_lets_in() {
    let mut p = Play::new(1);
    p.run.van.doors.iter_mut().for_each(|d| d.latched = true);
    // точка на полотне, а не на ручке
    p.put(0, Vec2::new(0.8, 1.6));
    p.aim[0] = Vec2::new(wrap(p.run.van.yaw - 1.57), 0.1);
    p.tick();
    assert_eq!(p.run.target(0), Some(Hold::Handle(0)), "за полотно не взяться");
    (p.its[0].action, p.its[0].action_held) = (true, true);
    p.tick();
    p.its[0].action_held = false;
    p.wait(1.);
    let d = p.run.van.doors[0];
    assert!(d.open() && !p.run.crew[0].down, "щелчок не открыл: {d:?}");
    // входит сам, просто шагая в проём
    p.put(0, Vec2::new(0.75, 1.5));
    p.its[0].mv = Vec2::Y;
    p.wait(1.);
    p.its[0].mv = Vec2::ZERO;
    assert_eq!(p.run.crew[0].stand, Stand::Seat(0), "{:?}", p.run.crew[0].pos);
    p.click(0, Hold::Handle(0));
    p.wait(1.2);
    assert!(p.run.van.doors[0].latched, "изнутри не захлопнул: {:?}", p.run.van.doors[0]);
}

/// Начало для людей: из-за фургона дошёл до двери, открыл, сел, завёл — и поехали. Вдесятером никто ни в ком не стоит.
#[test]
fn from_behind_the_van_to_the_road() {
    let mut p = Play::new(8);
    p.run.gather();
    p.run.storm = p.run.van.spot.d - 260.;
    for a in 0..8 {
        assert!(p.run.van.local(p.run.crew[a].pos).x < TAIL - 1.3, "{a}: задние двери не открыть");
        assert!((0..a).all(|b| p.run.crew[a].pos.distance(p.run.crew[b].pos) > 0.6), "{a}: стоит в соседе");
    }
    assert!(!p.run.van.on && p.run.starting() && p.run.driver().is_none());
    for at in [Vec2::new(-2.6, 1.9), Vec2::new(0.55, 1.6)] {
        for _ in 0..60 * 5 {
            let to = p.run.van.world(at) - p.run.crew[0].pos;
            if to.length() < 0.2 {
                break;
            }
            (p.aim[0], p.its[0].mv) = (Vec2::new(to.to_angle(), 0.), Vec2::Y);
            p.tick();
        }
    }
    p.its[0].mv = Vec2::ZERO;
    p.click(0, Hold::Handle(0));
    p.wait(1.);
    p.aim[0] = Vec2::new(wrap(p.run.van.yaw - 1.57), 0.);
    p.its[0].mv = Vec2::Y;
    p.wait(1.);
    p.its[0].mv = Vec2::ZERO;
    assert_eq!(p.run.crew[0].stand, Stand::Seat(0), "не сел: {:?}", p.run.van.local(p.run.crew[0].pos));
    p.wait(0.6);
    p.hold(0, Hold::Key, 4.);
    assert!(p.run.van.on, "не завёлся");
    p.its[0].mv = Vec2::Y;
    p.wait(6.);
    assert!(!p.run.starting() && p.run.t < HEAD_START * 0.5, "{} за {}", p.run.van.spot.d, p.run.t);
}

/// Значок над поломкой зовёт то, что нужно следующим: домкрат, потом запаску, а пустой бак — канистру.
#[test]
fn needs_come_one_by_one() {
    let mut p = Play::new(1);
    let ware = |p: &Play| p.run.need().map(|n| n.0);
    assert_eq!(ware(&p), None);
    p.run.van.wheels[1].tyre = Some(Tyre::Flat);
    assert_eq!(ware(&p), Some(Ware::Jack));
    p.run.van.jack = Some(Jack { wheel: 1, lift: 1., set: true });
    assert_eq!(ware(&p), None);
    p.run.van.wheels[1].tyre = None;
    assert_eq!(ware(&p), Some(Ware::Wheel(Tyre::Whole)));
    p.run.van.wheels[1].tyre = Some(Tyre::Whole);
    p.run.van.fuel = 0.05;
    assert_eq!(ware(&p), Some(Ware::Can(1.)));
}

/// Повёл мышью, не отпуская кнопку, — дверь слушается руки, а не щелчка.
#[test]
fn door_follows_the_hand() {
    let mut p = Play::new(1);
    p.put(0, Vec2::new(0.45, 1.5));
    p.grab(0, Hold::Handle(0));
    // приоткрыл и держит: дальше сама не идёт
    p.work(0, 0.9, |t| if t < 0.15 { Vec2::new(0., -2.2) } else { Vec2::ZERO });
    let d = p.run.van.doors[0];
    assert!((0.1..1.).contains(&d.angle) && d.push == 0. && d.vel.abs() < 0.2, "{d:?}");
}

/// E у открытой двери — сел, сзади — в кузов, а дверь осталась, как была. У закрытой — повис: открывают её рукой.
#[test]
fn e_takes_the_seat() {
    for (at, k, want) in [(Vec2::new(0.6, 1.6), 0u8, Stand::Seat(0)), (Vec2::new(0.6, -1.6), 1, Stand::Seat(1)), (Vec2::new(-2.8, 0.3), 2, Stand::Aboard)] {
        for open in [true, false] {
            let mut p = Play::new(1);
            if open {
                p.run.van.doors[k as usize] = Door { angle: 1.1, latched: false, ..Door::new(100.) };
            }
            p.put(0, at);
            p.aim[0] = Vec2::new(wrap(p.run.van.yaw + [-1.57, 1.57, 0.][k as usize]), -0.1);
            p.tick();
            p.its[0].alt = true;
            p.wait(1.5);
            assert_eq!(p.run.crew[0].stand, if open { want } else { Stand::Hang(k) }, "{k} {open}");
            assert_eq!(p.run.van.doors[k as usize].latched, !open, "E не трогает дверь");
        }
    }
    // едет: открытая дверь — садится, закрытая — виснет
    for (door, want) in [(Door { angle: 1.1, latched: false, ..Door::new(100.) }, Stand::Seat(1)), (Door::new(100.), Stand::Hang(1))] {
        let mut p = Play::new(1);
        p.run.van.doors[1] = door;
        p.put(0, Vec2::new(0.4, -1.75));
        let way = dir(p.run.van.yaw) * 2.5;
        (p.run.van.vel, p.run.crew[0].vel) = (way, way);
        p.aim[0] = Vec2::new(wrap(p.run.van.yaw + 1.4), -0.1);
        p.its[0].alt = true;
        p.tick();
        assert_eq!(p.run.crew[0].stand, want);
    }
}

/// Три места в кузове: садятся на E или просто дойдя до лавки, встают на E, а передние двери их не касаются.
#[test]
fn rear_seats_look_back() {
    let mut p = Play::new(3);
    p.run.crew[2].on = false;
    p.run.climb(0, Vec2::new(-1.2, 0.47));
    p.grab(0, Hold::Sit(2));
    assert_eq!(p.run.crew[0].stand, Stand::Seat(2));
    p.wait(0.4);
    assert!(p.run.spots(0).iter().all(|s| !matches!(s.0, Hold::Handle(_))), "до задней двери с лавки не достать");
    // дверь оторвало, машину крутит — сидит, как сидел
    p.run.van.doors[1].on = false;
    p.run.van.acc = Vec2::new(0., 9.);
    p.its[0].alt = false;
    p.wait(0.3);
    assert_eq!(p.run.crew[0].stand, Stand::Seat(2));
    p.aim[0] = Vec2::new(wrap(p.run.van.yaw + PI), -0.1);
    p.tick();
    p.its[0].alt = true;
    p.tick();
    assert_eq!(p.run.crew[0].stand, Stand::Aboard);
    // шёл по кузову вперёд — сел
    p.run.climb(1, Vec2::new(-1.6, -0.4));
    p.aim[1] = Vec2::new(p.run.van.yaw, 0.);
    p.its[1].mv = Vec2::Y;
    p.wait(1.2);
    assert_eq!(p.run.crew[1].stand, Stand::Seat(4), "{:?}", p.run.crew[1].pos);
}

/// Запаска висит на задней двери, снимается и вешается обратно; сорвало дверь — падает. Пособие — в кармане.
#[test]
fn spare_rides_on_the_door() {
    let mut p = Play::new(2);
    let (spare, book) = (p.run.racked(crew::SPARE).unwrap() as u16, p.run.racked(crew::POCKET).unwrap() as u16);
    assert_eq!((p.run.things[spare as usize].ware, p.run.things[book as usize].ware), (Ware::Wheel(Tyre::Whole), Ware::Book));
    p.put(1, Vec2::new(-3., -0.4));
    p.click(1, Hold::Take(spare));
    assert_eq!((p.run.crew[1].item, p.run.racked(crew::SPARE)), (Some(spare), None));
    p.click(1, Hold::Stow(crew::SPARE));
    assert_eq!((p.run.crew[1].item, p.run.racked(crew::SPARE)), (None, Some(spare as usize)));
    // с колесом дверь до борта не доходит
    p.run.van.doors[3] = Door { angle: 1., vel: 5., latched: false, ..Door::new(100.) };
    p.wait(1.);
    assert!(p.run.van.doors[3].angle <= 2.11);
    p.run.van.doors[3].on = false;
    p.tick();
    assert_eq!((p.run.racked(crew::SPARE), p.run.things[spare as usize].at), (None, At::World));
    // книжку берут с лавки, читают и кладут обратно
    p.run.climb(0, Vec2::new(-0.8, 0.4));
    p.run.crew[0].stand = Stand::Seat(2);
    p.tick();
    p.click(0, Hold::Take(book));
    assert!(p.run.reads(0));
    // ЛКМ листает и ничего не хватает, E убирает: у кармана — в карман, вдали — в слот
    p.its[0].action = true;
    p.wait(0.3);
    assert!(p.run.reads(0) && p.run.crew[0].grip.is_none());
    p.its[0].alt = true;
    p.wait(0.2);
    assert!(!p.run.reads(0) && p.run.racked(crew::POCKET) == Some(book as usize));
    assert_eq!(p.run.crew[0].stand, Stand::Seat(2));
    p.click(0, Hold::Take(book));
    (p.run.crew[0].stand, p.run.crew[0].pos) = (Stand::Ground, p.run.van.world(Vec2::new(0., 6.)));
    p.tick();
    p.its[0].alt = true;
    p.wait(0.2);
    assert!(!p.run.reads(0) && p.run.crew[0].bag.contains(&Some(book)));
}

/// Вещи не проходят сквозь машину: ни когда катятся в неё, ни когда она едет на них, ни сквозь открытую дверь.
#[test]
fn things_bounce_off_the_van() {
    // за такт быстрая вещь успевает зайти на ладонь, дальше — нет
    let inside = |p: &Play, k: usize| {
        let (l, r) = (p.run.van.local(p.run.things[k].pos).abs(), p.run.things[k].ware.wide());
        l.cmplt(HULL + r - 0.13).all()
    };
    for (ware, from, vel) in [(Ware::Wheel(Tyre::Whole), Vec2::new(0., 3.), Vec2::new(0., -7.)), (Ware::Can(1.), Vec2::new(4., 0.2), Vec2::new(-8., 0.)), (Ware::Jack, Vec2::new(-1., -1.5), Vec2::new(0., 5.))] {
        let mut p = Play::new(1);
        let (at, vel) = (p.run.van.world(from), turn(vel, p.run.van.yaw));
        p.run.things.push(Thing { vel, ..Thing::new(ware, At::World, at) });
        let k = p.run.things.len() - 1;
        for _ in 0..120 {
            p.tick();
            assert!(!inside(&p, k), "{ware:?} внутри: {}", p.run.van.local(p.run.things[k].pos));
        }
        assert!(p.run.van.local(p.run.things[k].pos).dot(from) > 0., "{ware:?} прошло насквозь");
    }
    // едет на канистру — отлетела вперёд или вбок
    let mut p = Play::new(1);
    p.run.van.vel = dir(p.run.van.yaw) * 12.;
    let at = p.run.van.world(Vec2::new(6., 0.3));
    p.run.things.push(Thing::new(Ware::Can(1.), At::World, at));
    let k = p.run.things.len() - 1;
    for _ in 0..90 {
        p.tick();
        assert!(!inside(&p, k));
    }
    assert!(p.run.things[k].pos.distance(at) > 0.5);
    // распахнутая дверь останавливает катящееся колесо
    let mut p = Play::new(1);
    p.run.van.doors[0] = Door { angle: 1.2, latched: false, ..Door::new(100.) };
    let (at, vel) = (p.run.van.world(Vec2::new(-1., 1.45)), dir(p.run.van.yaw) * 5.);
    p.run.things.push(Thing { vel, ..Thing::new(Ware::Wheel(Tyre::Whole), At::World, at) });
    let k = p.run.things.len() - 1;
    p.wait(1.5);
    assert!(p.run.van.local(p.run.things[k].pos).x < 1.1, "{}", p.run.van.local(p.run.things[k].pos));
    // в кузове друг в друге не лежат
    let mut p = Play::new(1);
    for _ in 0..3 {
        p.run.things.push(Thing::new(Ware::Can(1.), At::Cargo, Vec2::new(-1.4, 0.1)));
    }
    p.wait(1.);
    let cans: Vec<Vec2> = p.run.things.iter().filter(|t| t.at == At::Cargo && matches!(t.ware, Ware::Can(_))).map(|t| t.pos).collect();
    assert!((0..cans.len()).all(|a| (0..a).all(|b| cans[a].distance(cans[b]) > 0.24)), "{cans:?}");
}

/// Что сломано, то и горит на приборке, а починил — погасло.
#[test]
fn dash_tells_what_is_wrong() {
    let mut p = Play::new(1);
    assert_eq!(p.run.van.alarms(), [false; 7]);
    let v = &mut p.run.van;
    (v.wheels[2].tyre, v.heat, v.fuel, v.dead, v.shut, v.doors[2].on) = (Some(Tyre::Flat), STEAM, 0.1, true, false, false);
    assert_eq!(v.alarms()[..6], [true; 6]);
    // распахнутая дверь на стоянке — не беда, на ходу — беда
    let v = &mut Play::new(1).run.van;
    v.doors[0].latched = false;
    assert!(!v.alarms()[5]);
    v.vel = Vec2::X * 8.;
    assert!(v.alarms()[5]);
}

/// Место занято — E вешает на дверь; щёлкнул — открыл под собой, E — внутрь. Пробел не сажает.
#[test]
fn e_clings_to_the_van() {
    let mut p = Play::new(2);
    p.put(1, Vec2::new(0.4, 1.7));
    p.look(1, Hold::Handle(0));
    assert!(matches!(p.run.hop(1), Some((crew::Hop::Cling(0), _))), "{:?}", p.run.hop(1));
    p.its[1].jump = true;
    p.tick();
    assert_eq!(p.run.crew[1].stand, Stand::Ground, "пробел — только прыжок");
    p.wait(1.);
    p.its[1].alt = true;
    p.tick();
    assert_eq!(p.run.crew[1].stand, Stand::Hang(0));
    // машина пошла — висит и дальше
    p.run.van.on = true;
    p.its[0].mv = Vec2::Y;
    p.wait(3.);
    assert_eq!(p.run.crew[1].stand, Stand::Hang(0));
    p.aim[1] = Vec2::new(wrap(p.run.van.yaw - 1.57), 0.);
    p.tick();
    (p.its[1].action, p.its[1].action_held) = (true, true);
    p.tick();
    p.its[1].action_held = false;
    p.wait(0.6);
    assert!(p.run.van.doors[0].open(), "{:?}", p.run.van.doors[0]);
    p.its[1].alt = true;
    p.tick();
    assert_eq!(p.run.crew[1].stand, Stand::Aboard, "за рулём занято — в кузов");
    // далеко от машины садиться некуда
    p.put(1, Vec2::new(0.4, 4.));
    assert_eq!(p.run.hop(1), None);
}

/// С сиденья на ходу E в открытую дверь вешает на неё, а не бросает на дорогу.
#[test]
fn leaves_the_seat_onto_the_door() {
    let mut p = Play::new(2);
    p.run.van.doors[1] = Door { angle: 1.1, latched: false, ..Door::new(100.) };
    p.aim[1] = Vec2::new(wrap(p.run.van.yaw - 1.5), 0.);
    p.tick();
    assert!(matches!(p.run.hop(1), Some((crew::Hop::Out(1), _))));
    p.run.van.vel = dir(p.run.van.yaw) * 6.;
    p.its[1].alt = true;
    p.tick();
    assert_eq!(p.run.crew[1].stand, Stand::Hang(1));
}

/// Со стволом в лапах E с земли садит или вешает на дверь, а в кабине берётся за то, на что навёл точку.
#[test]
fn e_with_a_gun_boards_first() {
    let mut p = Play::new(2);
    p.run.things.push(Thing::new(Ware::Gun(Weapon::Ak, 30), At::World, Vec2::ZERO));
    let gun = p.run.things.len() as u16 - 1;
    p.put(1, Vec2::new(0.4, 1.7));
    p.run.pick(1, gun);
    p.look(1, Hold::Handle(0));
    assert!(p.run.shoots(1) && p.run.target(1) == Some(Hold::Handle(0)));
    p.its[1].alt = true;
    p.tick();
    // автомат на двери сам уходит за спину
    assert_eq!((p.run.crew[1].stand, p.run.crew[1].bag[0]), (Stand::Hang(0), Some(gun)));
    let mut p = Play::new(2);
    p.run.things.push(Thing::new(Ware::Gun(Weapon::Pistol, 8), At::World, Vec2::ZERO));
    p.run.pick(1, p.run.things.len() as u16 - 1);
    p.look(1, Hold::Glove);
    assert!(p.run.shoots(1));
    p.its[1].alt = true;
    p.tick();
    assert_eq!((p.run.crew[1].stand, p.run.crew[1].grip), (Stand::Seat(1), Some(Hold::Glove)));
    // отпустил — и той же клавишей встал
    p.its[1].alt = true;
    p.tick();
    assert_eq!(p.run.crew[1].grip, None);
    p.aim[1] = Vec2::new(p.run.van.yaw, 0.5);
    p.tick();
    assert_eq!(p.run.target(1), None);
    p.its[1].alt = true;
    p.tick();
    assert_eq!(p.run.crew[1].stand, Stand::Aboard);
}

/// Бегом догоняет машину на 15 км/ч и виснет, на 30 рука срывается.
#[test]
fn hang_on_the_run() {
    let mut p = Play::new(2);
    p.run.van = Van { on: true, ..Van::new(&p.run.road, 60., [100.; 4]) };
    let run = |p: &mut Play, v: f32| {
        p.put(1, Vec2::new(-2.55, 0.25));
        let way = p.run.van.vel.normalize_or(dir(p.run.van.yaw));
        p.run.van.vel = way * v;
        p.run.crew[1].vel = way * v.min(4.9);
        p.look(1, Hold::Handle(2));
        p.its[1].alt = true;
        p.tick();
        p.run.crew[1].stand
    };
    assert_eq!(run(&mut p, 9.7), Stand::Ground, "на 35 км/ч не схватиться");
    assert_eq!(run(&mut p, 4.1), Stand::Hang(2));
    // спрыгнул на ходу помедленнее — на ногах, на большой скорости — лежит
    p.aim[1].x = wrap(p.run.van.yaw + PI);
    p.its[1].alt = true;
    p.tick();
    assert_eq!(p.run.crew[1].stand, Stand::Ground);
    assert!(!p.run.crew[1].down);
}

/// К стоящей машине подбегают со всех ног и не отпуская «вперёд»: E вешает, а внутрь — когда нажмут заново.
#[test]
fn e_catches_the_sprinter() {
    let mut p = Play::new(2);
    p.run.van.doors[0] = Door { angle: 1.1, latched: false, ..Door::new(100.) };
    p.put(1, Vec2::new(0.7, 4.));
    p.aim[1] = Vec2::new(wrap(p.run.van.yaw - 1.57), 0.);
    (p.its[1].mv, p.its[1].alt_held) = (Vec2::Y, true);
    for _ in 0..180 {
        p.tick();
        if matches!(p.run.hop(1), Some((crew::Hop::Cling(0), _))) {
            break;
        }
    }
    assert!(p.run.crew[1].pace.length() > 4.3, "не разбежался: {}", p.run.crew[1].pace.length());
    p.its[1].alt = true;
    p.tick();
    assert_eq!(p.run.crew[1].stand, Stand::Hang(0), "обещали повесить");
    p.wait(1.);
    assert_eq!(p.run.crew[1].stand, Stand::Hang(0), "W ещё с разбега");
    p.its[1].mv = Vec2::ZERO;
    p.tick();
    p.its[1].mv = Vec2::Y;
    p.wait(0.2);
    assert_eq!(p.run.crew[1].stand, Stand::Aboard);
    // пролетает мимо — не обещаем
    p.put(1, Vec2::new(0.4, 1.7));
    p.run.van.vel = dir(p.run.van.yaw) * 20.;
    assert_eq!(p.run.hop(1), None);
}

/// Взялся на E со стволом в лапах и держит левую кнопку: доделал — ствол молчит, пока её не отпустят.
#[test]
fn finished_job_does_not_fire() {
    let mut p = Play::new(1);
    (p.run.van.wheels[3].tyre, p.run.van.wheels[3].nuts) = (Some(Tyre::Whole), 0.8);
    p.put(0, Vec2::new(-1.21, -1.45));
    p.run.things.push(Thing::new(Ware::Gun(Weapon::Ak, 30), At::World, Vec2::ZERO));
    p.run.pick(0, p.run.things.len() as u16 - 1);
    p.look(0, Hold::Nuts(3));
    p.its[0].alt = true;
    p.tick();
    assert!(p.run.crew[0].firm);
    (p.its[0].action, p.its[0].action_held) = (true, true);
    p.wait(4.);
    assert_eq!((p.run.crew[0].grip, p.run.van.wheels[3].tyre, p.run.crew[0].arms.left()), (None, Some(Tyre::Whole), 30));
    assert!(p.run.van.wheels[3].nuts > 0.95);
    // и следующее дело на E, пока кнопка всё ещё зажата, — тоже без выстрела
    p.run.van.jack = Some(Jack { wheel: 3, lift: 1., set: true });
    p.look(0, Hold::Jack(3));
    assert_eq!(p.run.target(0), Some(Hold::Jack(3)));
    (p.its[0].action_held, p.its[0].alt) = (true, true);
    p.run.crew[0].spent = true;
    p.tick();
    assert_eq!(p.run.crew[0].arms.left(), 30);
    p.its[0].action_held = false;
    p.tick();
    (p.its[0].action, p.its[0].action_held) = (true, true);
    p.wait(0.3);
    assert!(p.run.crew[0].arms.left() < 30, "отпустил и нажал — стреляет");
}

/// Поднимали вдвоём: опоздавший отпускает, а не закидывает поднятого в фургон через полдороги.
#[test]
fn second_helper_lets_go() {
    let mut p = Play::new(4);
    p.put(1, Vec2::new(-14., 0.));
    p.put(2, Vec2::new(-14.8, 0.));
    p.put(3, Vec2::new(-14., 0.8));
    p.run.fall(1, Vec2::ZERO);
    let [used, spare] = [2, 3].map(|i| p.give(i, Ware::Medkit));
    p.grab(2, Hold::Heal(1));
    p.wait(0.2);
    p.grab(3, Hold::Heal(1));
    p.its[2].action_held = true;
    p.wait(4.);
    assert_eq!((p.run.crew[1].down, p.run.crew[1].stand), (false, Stand::Ground));
    assert!(p.run.crew[3].grip.is_none());
    assert_eq!((p.run.things[used as usize].at, p.run.medkit(2), p.run.medkit(3)), (At::Gone, None, Some(spare)), "аптечка тратится одна");
    // тянул висящего из кузова, а тот залез сам — отпускает
    p.run.van.doors[2] = Door { angle: 1.5, latched: false, ..Door::new(100.) };
    p.run.climb(0, Vec2::new(-1.6, 0.2));
    p.run.hang(1, 2);
    p.tick();
    p.grab(0, Hold::Mate(1));
    p.its[0].action_held = true;
    p.wait(0.4);
    assert_eq!(p.run.crew[0].grip, Some(Hold::Mate(1)));
    p.aim[1] = Vec2::new(p.run.van.yaw, 0.);
    p.tick();
    p.its[1].alt = true;
    p.tick();
    assert_eq!(p.run.crew[1].stand, Stand::Aboard);
    p.wait(0.2);
    assert_eq!(p.run.crew[0].grip, None);
}

/// Домкрат за минуту оседает — его докачивают, и мышь при этом может гулять.
#[test]
fn jack_is_topped_up() {
    let mut p = Play::new(1);
    p.run.van.wheels[3].nuts = 0.;
    p.run.van.jack = Some(Jack { wheel: 3, lift: 0.7, set: true });
    p.put(0, Vec2::new(-1.21, -1.45));
    p.grab(0, Hold::Jack(3));
    p.work(0, 4., |t| Vec2::new(0.6 * (t * 7.).sin_x(), 0.));
    let j = p.run.van.jack.unwrap();
    assert!(j.set && j.lift > 0.95, "{j:?}");
}

/// Прыжок с подножки в открытый кузов.
#[test]
fn climbs_inside_from_the_door() {
    let mut p = Play::new(2);
    p.run.van.doors[2] = Door { angle: 1.6, latched: false, ..Door::new(100.) };
    p.run.crew[1].stand = Stand::Hang(2);
    p.aim[1] = Vec2::new(p.run.van.yaw, 0.);
    p.tick();
    p.its[1].alt = true;
    p.tick();
    assert_eq!(p.run.crew[1].stand, Stand::Aboard);
    // а сидящий рядом встаёт в кузов и садится обратно
    p.aim[0] = Vec2::new(p.run.van.yaw, 0.);
    p.its[0].alt = true;
    p.tick();
    assert_eq!(p.run.crew[0].stand, Stand::Aboard);
    p.wait(0.5);
    p.grab(0, Hold::Sit(1));
    assert_eq!(p.run.crew[0].stand, Stand::Seat(1));
}

/// Смена колеса в одиночку — около минуты, и всё руками.
#[test]
fn wheel_change_alone_takes_a_minute() {
    let mut p = Play::new(1);
    p.run.van.wheels[3].tyre = Some(Tyre::Flat);
    let side = Vec2::new(-1.21, -1.45);
    let hand = |p: &mut Play, ware: Ware| {
        let k = p.run.things.iter().position(|t| t.ware == ware).unwrap() as u16;
        p.run.things[k as usize].at = At::Hands(0);
        p.run.crew[0].item = Some(k);
    };
    let from = p.run.t;
    p.put(0, side);
    hand(&mut p, Ware::Jack);
    p.grab(0, Hold::PutJack(3));
    p.work(0, 9., updown);
    assert!(p.run.van.jack.is_some_and(|j| j.set), "{:?}", p.run.van.jack);
    p.grab(0, Hold::Nuts(3));
    p.nut(0, 9., 1.);
    assert!(p.run.van.wheels[3].nuts < 0.02, "не открутил: {}", p.run.van.wheels[3].nuts);
    // отвернул — ключ отпускается сам
    assert_eq!(p.run.crew[0].grip, None);
    p.grab(0, Hold::Off(3));
    assert!(p.run.van.wheels[3].tyre.is_none());
    p.run.crew[0].look = Vec2::new(p.run.van.yaw - 1.57, 0.3);
    p.aim[0] = p.run.crew[0].look;
    p.its[0].alt = true;
    p.tick();
    p.tick();
    assert_eq!(p.run.crew[0].item, None, "снятое не положил");
    hand(&mut p, Ware::Wheel(Tyre::Whole));
    p.put(0, side);
    hand(&mut p, Ware::Wheel(Tyre::Whole));
    p.grab(0, Hold::Mount(3));
    p.grab(0, Hold::Nuts(3));
    p.nut(0, 9., -1.);
    let w = p.run.van.wheels[3];
    assert!(w.tyre == Some(Tyre::Whole) && w.nuts > 0.9, "{w:?}");
    let spent = p.run.t - from;
    println!("в одиночку, не считая ходьбы: {spent:.0} с");
    assert!((9. ..60.).contains(&spent), "{spent}");
}

/// Мышь можно и не трогать: кнопку держат — рука работает сама, только медленнее.
#[test]
fn hand_works_by_itself() {
    let mut p = Play::new(1);
    p.run.van.wheels[3].tyre = Some(Tyre::Flat);
    p.put(0, Vec2::new(-1.21, -1.45));
    p.run.pick(0, 2);
    let from = p.run.t;
    p.hold(0, Hold::PutJack(3), 9.);
    assert!(p.run.van.jack.is_some_and(|j| j.set), "{:?}", p.run.van.jack);
    p.hold(0, Hold::Nuts(3), 12.);
    assert!(p.run.van.wheels[3].nuts <= 0.02, "{}", p.run.van.wheels[3].nuts);
    p.click(0, Hold::Off(3));
    // колесо ложится там, где щёлкнули мимо
    p.aim[0] = Vec2::new(p.run.van.yaw - 1.57, 0.3);
    p.wait(0.1);
    p.its[0].action = true;
    p.tick();
    assert_eq!(p.run.crew[0].item, None);
    p.run.pick(0, 0);
    p.click(0, Hold::Mount(3));
    p.hold(0, Hold::Nuts(3), 12.);
    assert!(p.run.van.wheels[3].nuts > 0.95);
    println!("сама рука: {:.0} с", p.run.t - from);
    assert!((9. ..40.).contains(&(p.run.t - from)));
    // остальное тоже: ключ в обе стороны, бардачок, стекло, капот, бензин
    let mut p = Play::new(2);
    p.hold(0, Hold::Key, 1.);
    assert!(p.run.van.on);
    p.click(0, Hold::Key);
    assert!(!p.run.van.on && p.run.van.dead && p.run.van.health == 100., "заглушить можно без потерь");
    p.hold(0, Hold::Key, 1.);
    assert!(!p.run.van.on && p.run.van.flash > 0., "штатный стартер уже отработал");
    p.hold(1, Hold::Glove, 1.);
    p.click(1, Hold::Panel(cabin::Control::Pistol));
    assert_eq!(p.run.ware(1), Some(Ware::Gun(Weapon::Pistol, 8)));
    (p.run.van.glass, p.run.van.shut, p.run.van.hood) = (1., false, 1.);
    p.run.crew[1] = Mate::new(true, Stand::Hang(0), Vec2::ZERO, p.run.van.yaw);
    p.tick();
    p.hold(1, Hold::Glass, 8.);
    assert_eq!(p.run.van.glass, 0.);
    p.hold(1, Hold::Hood, 1.);
    assert!(p.run.van.shut);
    p.run.pick(1, 1);
    p.run.van.fuel = 0.1;
    p.hold(1, Hold::Filler, 9.);
    assert!(p.run.van.fuel > 0.6, "{}", p.run.van.fuel);
}

/// Домкрат бросили раньше времени — осел.
#[test]
fn jack_sinks_when_let_go() {
    let mut p = Play::new(1);
    p.put(0, Vec2::new(-1.21, 1.45));
    p.run.van.jack = Some(Jack { wheel: 2, lift: 0.6, set: false });
    p.run.jack = 2;
    p.run.things[2].at = At::Gone;
    p.wait(1.2);
    assert!(p.run.van.jack.is_none());
    assert_eq!(p.run.things[2].at, At::World);
}

/// Канистра с подножки на ходу: бак растёт, пока наклон верный.
#[test]
fn petrol_goes_in_from_the_step() {
    let mut p = Play::new(2);
    p.run.van.fuel = 0.1;
    p.run.crew[1].stand = Stand::Hang(0);
    let can = p.run.things.iter().position(|t| matches!(t.ware, Ware::Can(_))).unwrap();
    p.run.things[can].at = At::Hands(1);
    p.run.crew[1].item = Some(can as u16);
    p.tick();
    p.grab(1, Hold::Filler);
    p.its[1].action_held = true;
    for _ in 0..(15. / DT) as usize {
        let Ware::Can(left) = p.run.things[can].ware else { panic!() };
        let want = crew::sweet(left) - p.run.crew[1].work;
        p.aim[1].y = (p.aim[1].y - (want / 0.8).clamp(-0.02, 0.02)).clamp(-1.4, 0.7);
        p.tick();
    }
    assert!(p.run.van.fuel > 0.7, "{} {:?}", p.run.van.fuel, p.run.things[can].ware);
}

/// Ключ, капот, фара, стекло, бардачок — всё одной мышью.
#[test]
fn small_jobs() {
    let mut p = Play::new(2);
    p.run.van.on = false;
    p.run.van.heat = 0.;
    p.run.van.dead = false;
    p.grab(0, Hold::Key);
    p.work(0, 1., |_| Vec2::new(-3., 0.));
    assert!(p.run.van.on, "не завёл: {}", p.run.van.key);
    p.grab(1, Hold::Glove);
    p.work(1, 1.5, |_| Vec2::new(0., -2.));
    p.click(1, Hold::Panel(cabin::Control::Pistol));
    assert!(matches!(p.run.ware(1), Some(Ware::Gun(Weapon::Pistol, 8))), "{:?}", p.run.ware(1));
    p.run.crew[1].item = None;
    p.run.van.lamps = [1.; 2];
    p.put(1, Vec2::new(2.7, 0.5));
    p.grab(1, Hold::Lamp(0));
    p.work(1, 4., |t| Vec2::new(if (t * 4.).rem_euclid(2.) < 1. { 3. } else { -3. }, 0.));
    assert_eq!(p.run.van.lamps[0], 0.);
    (p.run.van.shut, p.run.van.hood) = (false, 1.);
    p.grab(1, Hold::Hood);
    p.work(1, 1., |_| Vec2::new(0., -6.));
    assert!(p.run.van.shut);
    p.run.van.glass = 1.;
    p.run.crew[1].stand = Stand::Hang(0);
    p.tick();
    p.grab(1, Hold::Glass);
    p.work(1, 5., |t| Vec2::new(if (t * 4.).rem_euclid(2.) < 1. { 3. } else { -3. }, 0.));
    assert!(p.run.van.glass < 0.1, "{}", p.run.van.glass);
}

/// Упал — поднимают аптечкой, одной на раз; без неё только тащат. Всё — удержанием, мышь ни при чём.
#[test]
fn mates_lift_and_pull_in() {
    let mut p = Play::new(3);
    p.put(1, Vec2::new(-4., 0.));
    p.put(2, Vec2::new(-4.8, 0.));
    p.run.fall(1, Vec2::ZERO);
    assert!(p.run.crew[1].down);
    // голыми руками не поднять, как ни води
    p.grab(2, Hold::Mate(1));
    p.work(2, 3., updown);
    assert!(p.run.crew[1].down && p.run.crew[2].work == 0.);
    // а оттащить можно
    let from = p.run.crew[1].pos;
    p.its[2].action_held = true;
    p.aim[2].x = wrap(p.run.van.yaw + 3.1);
    p.its[2].mv = Vec2::Y;
    p.wait(2.);
    (p.its[2].mv, p.its[2].action_held) = (Vec2::ZERO, false);
    assert!(p.run.crew[1].pos.distance(from) > 1., "не тащится");
    p.tick();
    // с аптечкой — просто держит; отпустил раньше — всё сначала
    p.give(2, Ware::Medkit);
    p.hold(2, Hold::Heal(1), 1.5);
    p.tick();
    assert!(p.run.crew[1].down && p.run.medkit(2).is_some() && p.run.crew[2].work == 0.);
    p.hold(2, Hold::Heal(1), 2.2);
    assert!(!p.run.crew[1].down && p.run.medkit(2).is_none() && p.run.crew[2].item.is_none());
    p.run.van.doors[2] = Door { angle: 1.5, latched: false, ..Door::new(100.) };
    p.run.crew[1].stand = Stand::Hang(2);
    p.run.climb(2, Vec2::new(-1.6, 0.2));
    p.tick();
    p.grab(2, Hold::Mate(1));
    p.work(2, 1.4, |_| Vec2::ZERO);
    assert_eq!(p.run.crew[1].stand, Stand::Aboard);
}

/// Сам не встаёт. Пока кто-то на ногах — едут дальше, легли все — конец; в одиночку хватает одного падения.
#[test]
fn nobody_stands_up_alone() {
    let mut p = Play::new(2);
    p.run.foes.clear();
    p.put(1, Vec2::new(-4., 0.));
    p.run.fall(1, Vec2::ZERO);
    p.wait(30.);
    assert!(p.run.crew[1].down && p.run.verdict().is_none());
    p.run.fall(0, Vec2::ZERO);
    assert_eq!(p.run.verdict(), Some(false));
    let mut p = Play::new(1);
    assert!(p.run.verdict().is_none());
    p.run.fall(0, Vec2::ZERO);
    assert_eq!(p.run.verdict(), Some(false));
}

/// Левая кнопка мимо дела кладёт то, что в лапах, — и на землю, и в кузов; ствол при этом стреляет, а не падает.
#[test]
fn click_puts_things_down() {
    let mut p = Play::new(1);
    p.put(0, Vec2::new(-12., 0.));
    let click = |p: &mut Play| {
        assert_eq!(p.run.target(0), None);
        (p.its[0].action, p.its[0].action_held) = (true, true);
        p.tick();
        p.its[0].action_held = false;
        p.tick();
    };
    for w in [Ware::Can(1.), Ware::Water(0.5), Ware::Jack, Ware::Medkit, Ware::Wheel(Tyre::Whole)] {
        p.put(0, Vec2::new(-12., 0.));
        p.aim[0] = Vec2::new(p.run.van.yaw + 3.1, 0.3);
        let k = p.give(0, w);
        p.tick();
        click(&mut p);
        assert_eq!((p.run.crew[0].item, p.run.crew[0].bag, p.run.things[k as usize].at), (None, [None; 3], At::World), "{w:?}");
    }
    let k = p.give(0, Ware::Gun(Weapon::Pistol, 5));
    p.wait(0.8);
    click(&mut p);
    assert_eq!((p.run.crew[0].item, p.run.crew[0].arms.left()), (Some(k), 4));
    // стоя в кузове — в кузов
    p.run.wield(0, None);
    p.run.climb(0, Vec2::new(-1.4, 0.));
    p.aim[0] = Vec2::new(p.run.van.yaw - 1.57, 0.6);
    let k = p.give(0, Ware::Can(1.));
    p.tick();
    click(&mut p);
    assert_eq!(p.run.things[k as usize].at, At::Cargo);
    // водителю пистолет щелчком не выронить
    p.run.crew[0] = Mate::new(true, Stand::Seat(0), crew::seat(0), p.run.van.yaw);
    let k = p.give(0, Ware::Gun(Weapon::Pistol, 5));
    p.aim[0] = Vec2::new(p.run.van.yaw, 0.6);
    p.tick();
    click(&mut p);
    assert_eq!(p.run.crew[0].item, Some(k));
}

/// Одна аптечка уже в кузове. В аптеках запас, в домах и магазинах бывают одиночные.
#[test]
fn medkits_are_around() {
    use road::Place;
    let mut occasional = [false; 2];
    for seed in 0..12 {
        let p = Play::on(1, seed);
        let kits = || p.run.things.iter().filter(|t| t.ware == Ware::Medkit);
        assert_eq!(kits().filter(|t| t.at == At::Cargo).count(), 1);
        let mut total = 0;
        for site in &p.run.road.sites {
            let n = kits().filter(|t| t.at == At::World && site.holds(t.pos)).count();
            match site.place {
                Place::Pharmacy => assert_eq!(n, 3),
                Place::House | Place::Shop => {
                    assert!(n <= 1);
                    occasional[n] = true;
                }
                _ => assert_eq!(n, 0),
            }
            total += n;
        }
        assert_eq!(total, kits().filter(|t| t.at == At::World).count());
        assert!(total > 0);
    }
    assert_eq!(occasional, [true, true]);
}

/// Незащёлкнутая задняя дверь в крутом повороте отпускает и груз, и людей.
#[test]
fn hard_turn_empties_the_van() {
    let mut p = Play::new(3);
    p.run.crew[2].stand = Stand::Aboard;
    p.run.van.doors[2] = Door { angle: 2., latched: false, ..Door::new(100.) };
    p.run.van.doors[3] = Door { angle: 2., latched: false, ..Door::new(100.) };
    p.run.van.on = true;
    let lost = p.run.things.iter().filter(|t| t.at == At::Cargo).count();
    for _ in 0..240 {
        p.run.van.vel = dir(p.run.van.yaw) * 9.;
        p.run.crew[2].pos = p.run.crew[2].pos.min(Vec2::new(-1.6, 1.));
        // резко газует: всё едет назад
        p.run.van.acc = Vec2::new(5., 0.);
        p.run.cargo(DT);
        p.run.walk(&p.its.clone(), DT);
    }
    let left = p.run.things.iter().filter(|t| t.at == At::Cargo).count();
    assert!(left < lost, "груз не выпал: {left} из {lost}");
    assert!(!p.run.crew[2].rides(), "стоявший у дверей удержался");
}

/// Дверь оторвали — подняли — поставили.
#[test]
fn torn_door_comes_back() {
    let mut p = Play::new(2);
    let angle = Some(Vec2::new(0.16, -0.11));
    p.run.cab.mirror[0] = angle;
    p.run.van.doors[0].hinge = 0.;
    p.tick();
    let k = p.run.things.iter().position(|t| matches!(t.ware, Ware::Door(0, _))).unwrap();
    assert_eq!((p.run.cab.mirror[0], p.run.things[k].mirror), (None, angle));
    p.put(0, Vec2::new(0.6, 1.6));
    p.run.pick(0, k as u16);
    p.put(1, Vec2::new(1.35, 1.6));
    p.grab(0, Hold::Fit(0));
    p.grab(1, Hold::Pins(0));
    p.work(1, 8., updown);
    assert!(p.run.van.doors[0].on && p.run.crew[0].item.is_none());
    assert_eq!(p.run.cab.mirror[0], angle);
}

/// Пули: шина, дверь, кузов, люди внутри за железом и снаружи.
#[test]
fn bullets_find_their_marks() {
    use posts::Who;
    let mut p = Play::new(2);
    p.run.van.yaw = 0.;
    p.run.van.doors.iter_mut().for_each(|d| (d.angle, d.latched) = (0., true));
    let at = |p: &Play, from: Vec3, to: Vec3| {
        let w = |q: Vec3| p.run.van.world(q.truncate()).extend(q.z);
        let (a, b) = (w(from), w(to));
        p.run.trace(a, (b - a).normalize(), Who::Foe(999), 40.).1
    };
    assert_eq!(at(&p, Vec3::new(-1.21, 6., 0.4), Vec3::new(-1.21, 0.7, 0.35)), Struck::Tyre(2));
    assert_eq!(at(&p, Vec3::new(0.7, 6., 0.9), Vec3::new(0.7, 0., 0.9)), Struck::Door(0));
    assert_eq!(at(&p, Vec3::new(-0.6, 6., 1.), Vec3::new(-0.6, 0., 1.)), Struck::Body);
    // водителя достают через окно
    assert_eq!(at(&p, Vec3::new(0.51, 6., 1.5), Vec3::new(0.51, 0.36, 1.4)), Struck::Mate(0));
    p.put(1, Vec2::new(0., 3.));
    assert_eq!(at(&p, Vec3::new(0., 6., 0.6), Vec3::new(0., 0., 0.6)), Struck::Mate(1));
    // дверь в руках держит пулю, если повёрнут к стрелку
    p.run.things.push(Thing::new(Ware::Door(1, 0.), At::Hands(1), Vec2::ZERO));
    p.run.crew[1].item = Some(p.run.things.len() as u16 - 1);
    p.run.crew[1].look.x = 1.5708;
    assert_eq!(at(&p, Vec3::new(0., 6., 0.6), Vec3::new(0., 0., 0.6)), Struck::Shield(1));
}

/// Шлагбаум: на тихом ходу держит, с разгона ломается и бьёт здоровье, поднятый пропускает.
#[test]
fn barrier_blocks_or_breaks() {
    for (v, up, broken, passes) in [(2., 0., false, false), (9., 0., true, true), (3., 1., false, true)] {
        let mut p = Play::new(1);
        let post = p.run.road.posts[0].clone();
        p.run.foes.clear();
        p.run.van = Van { on: true, ..Van::new(&p.run.road, post.d - 9., [100.; 4]) };
        p.run.bars[0].up = up;
        let way = dir(p.run.van.yaw);
        p.run.van.vel = way * v;
        for _ in 0..500 {
            // упёртого не сносит вдоль палки в деревья
            if !broken { p.run.van.vel = way * v; }
            if up > 0. { p.run.bars[0].up = 1.; }
            p.tick();
        }
        let ahead = (p.run.van.pos - post.at).dot(post.t) > 0.;
        assert_eq!((p.run.bars[0].broken, ahead), (broken, passes), "ход {v}, поднят {up}");
        assert_eq!(p.run.van.health < 90., broken, "{}", p.run.van.health);
    }
}

/// Стрелки не мажут вечно и не валят всех за секунду.
#[test]
fn guards_shoot_at_people() {
    let mut p = Play::new(2);
    let post = p.run.road.posts[0].clone();
    p.run.van = Van::new(&p.run.road, post.d - 28., [100.; 4]);
    p.put(1, Vec2::new(4., 0.));
    let mut hurt = None;
    for k in 0..1800 {
        p.its[1].mv = Vec2::ZERO;
        p.tick();
        if hurt.is_none() && p.run.crew[1].down {
            hurt = Some(k as f32 * DT);
        }
    }
    println!("стоя в поле под огнём простоял {hurt:?} с, здоровье {}", p.run.van.health);
    assert!(hurt.is_none_or(|t| t > 1.), "{hurt:?}");
    assert!(p.run.count > 5, "не стреляют");
}

/// Патроны: пистолет перезаряжают из общих, автомат — нет.
#[test]
fn magazines_are_shared() {
    let mut p = Play::new(1);
    p.put(0, Vec2::new(-5., 0.));
    p.run.things.push(Thing::new(Ware::Gun(Weapon::Pistol, 2), At::Hands(0), Vec2::ZERO));
    p.run.crew[0].item = Some(p.run.things.len() as u16 - 1);
    p.run.crew[0].arms = Arms::loaded(Weapon::Pistol, 2);
    p.run.mags = 1;
    p.its[0].reload = true;
    p.wait(4.);
    assert_eq!((p.run.crew[0].arms.left(), p.run.mags), (8, 0));
    p.run.crew[0].arms = Arms::loaded(Weapon::Pistol, 1);
    p.its[0].reload = true;
    p.wait(4.);
    assert_eq!(p.run.crew[0].arms.left(), 1, "запасных больше нет");
    // на геймпаде X — и «взять», и магазин: пустой пистолет заряжает, а не роняет
    p.run.mags = 1;
    p.run.crew[0].arms = Arms::loaded(Weapon::Pistol, 0);
    p.aim[0] = Vec2::new(wrap(p.run.van.yaw + PI), 0.3);
    p.tick();
    (p.its[0].alt, p.its[0].reload) = (true, true);
    p.wait(4.);
    assert_eq!((p.run.ware(0).is_some(), p.run.crew[0].arms.left(), p.run.mags), (true, 8, 0));
    p.run.crew[0].arms = Arms::loaded(Weapon::Pistol, 1);
    // убрал ствол посреди перезарядки — магазин не пропал
    p.run.mags = 1;
    p.its[0].reload = true;
    p.wait(0.3);
    assert_eq!(p.run.mags, 0);
    p.its[0].knife = true;
    p.tick();
    assert_eq!((p.run.mags, p.run.ware(0)), (1, None));
}

/// Буксовал — закопался; двое подтолкнули или подложили дверь — выехал.
#[test]
fn stuck_in_the_swamp_needs_help() {
    let road = Road::new(7);
    let swamp = road.pieces.iter().find(|p| p.kind == Kind::Swamp).unwrap();
    // самое топкое место болота
    let d = (swamp.from as i32..swamp.to as i32).max_by_key(|&d| match road.find(road.pose(0, d as f32, 0.7).0).ground { road::Ground::Mud(k) => (k * 1000.) as i32, _ => 0 }).unwrap() as f32;
    let ride = |shove: f32, pads: [bool; 4]| {
        let mut v = Van { on: true, ..Van::new(&road, d, [100.; 4]) };
        let from = v.pos;
        for k in 0..120 * 20 {
            v.drive(&road, Vec2::Y, if k > 600 { Vec2::X * shove } else { Vec2::ZERO }, if k > 600 { pads } else { [false; 4] }, DT / 2., &mut vec![]);
        }
        println!("болото, толкают {shove}, подложено {}: уехал на {:.1}, колёса {:.2}", pads[2], v.pos.distance(from), v.wheels[2].sink);
        v.pos.distance(from)
    };
    let alone = ride(0., [false; 4]);
    assert!(alone < 6., "выехал сам: {alone}");
    assert!(ride(3., [false; 4]) > alone * 2.);
    assert!(ride(0., [false, false, true, true]) > alone * 2.);
}

/// Отставшего накрывает буря — и он голосует впереди, вне дороги, а не под водой.
#[test]
fn storm_moves_the_stray_ahead() {
    for seed in 0..12 {
        let mut p = Play::on(2, seed);
        p.run.van = Van::new(&p.run.road, 900., [100.; 4]);
        p.put(1, Vec2::new(-40., 0.));
        p.run.storm = p.run.road.find(p.run.crew[1].pos).d + DEEP;
        p.run.t = 10.;
        p.wait(CHOKE + 0.1);
        let m = &p.run.crew[1];
        let d = p.run.road.find(m.pos).d;
        assert!(m.away && (1700. ..2000.).contains(&d), "{seed}: {d}");
        assert!(p.run.verdict().is_none());
    }
    // догоняет тех, кто уехал далеко, и отпускает тех, кто рядом
    let mut p = Play::new(1);
    p.run.storm = p.run.van.spot.d - 50.;
    p.run.t = 200.;
    let from = p.run.storm;
    p.wait(6.);
    assert!((p.run.storm - from - 6. * STORM[2].1).abs() < 1.);
}

/// В буре не конец сразу: пешего заносит постепенно, у самого места гибели не видно ничего, а к краю светлеет — и можно выбежать.
#[test]
fn storm_buries_gradually() {
    let meet = |v: f32| {
        let mut p = Play::new(2);
        p.run.van = Van::new(&p.run.road, 900., [100.; 4]);
        p.put(1, Vec2::new(-40., 0.));
        p.run.storm = p.run.road.find(p.run.crew[1].pos).d;
        let mut seen = vec![];
        while !p.run.crew[1].away {
            p.run.storm += v * DT;
            p.tick();
            seen.push(p.run.sand(1));
            assert!(seen.len() < 1200, "не забирает");
        }
        // до самого конца густеет без скачков, и последнее, что видно, — почти единица
        let all = &seen[..seen.len() - 1];
        assert!(all.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] < 0.02) && all[all.len() - 1] > 0.98, "{:?}", all.last());
        assert_eq!(*seen.last().unwrap(), 0., "на новом месте чисто");
        seen.len() as f32 * DT
    };
    for v in STORM.map(|s| s.1) {
        let t = meet(v);
        println!("буря {:.0} км/ч забирает за {t:.1} с", v * 3.6);
        assert!((CHOKE - 0.1..9.).contains(&t), "{t}");
    }
    // постоял пять секунд, побежал — выбрался, и по дороге только светлело
    let mut p = Play::new(2);
    p.run.van = Van::new(&p.run.road, 900., [100.; 4]);
    p.put(1, Vec2::new(-130., 0.));
    p.run.crew[1].pos = p.run.road.pose(0, 770., 0.).0;
    p.run.storm = 770.;
    let step = |p: &mut Play| { p.run.storm += STORM[2].1 * DT; p.tick(); p.run.sand(1) };
    let most = (0..300).map(|_| step(&mut p)).fold(0., f32::max);
    (p.its[1].mv, p.its[1].alt_held) = (Vec2::Y, true);
    // бежит по дороге, а не напрямик через поле
    let all: Vec<f32> = (0..1500)
        .map(|_| {
            let (at, spot) = (p.run.crew[1].pos, p.run.road.find(p.run.crew[1].pos));
            let to = p.run.road.pose(spot.path, spot.d + 5., 0.).0 - at;
            p.aim[1] = Vec2::new(to.y.atan2_x(to.x), 0.);
            step(&mut p)
        })
        .collect();
    assert!(most > 0.6 && !p.run.crew[1].away && all[1499] < 0.1, "{most} {}", all[1499]);
    assert!(all[60..].windows(2).all(|w| w[1] <= w[0] + 1e-4), "к краю светлеет");
}

/// Кто в фургоне, тому по фургону: вошли — лёгкая пыль, глубже — гуще, под конец здоровья — ничего не видно; выехали — чисто.
#[test]
fn storm_buries_the_van_with_its_health() {
    let mut p = Play::new(2);
    let at = p.run.van.spot.d;
    p.run.storm = at - 1.;
    p.tick();
    assert_eq!(p.run.sand(0), 0.);
    (p.run.storm, p.run.van.health) = (at + 2., 100.);
    p.tick();
    assert!((0.01..0.1).contains(&p.run.sand(0)));
    p.run.storm = at + 90.;
    p.tick();
    assert_eq!(p.run.sand(0), 0.5);
    let mut was = 0.5;
    while p.run.verdict().is_none() {
        p.tick();
        assert!(p.run.sand(1) >= was);
        was = p.run.sand(1);
    }
    assert!(p.run.van.health == 0. && was == 1.);
    p.run.storm = at - 5.;
    assert_eq!(p.run.sand(0), 0.);
}

/// Машина ушла — пешего это не губит, пока не дошла буря. Забирает только то, что было видно: и того, мимо кого проехали,
/// и когда спрыгнул уже внутри; у самых ворот — один раз.
#[test]
fn storm_never_takes_from_clear_air() {
    let mut p = Play::new(2);
    p.run.van = Van::new(&p.run.road, 900., [100.; 4]);
    p.put(1, Vec2::new(-200., 0.));
    p.run.storm = 300.;
    let from = p.run.crew[1].pos;
    for _ in 0..(40. / DT) as usize {
        p.tick();
        assert!(!p.run.crew[1].away && p.run.sand(1) == 0.);
    }
    assert!(p.run.crew[1].pos.distance(from) < 0.1 && p.run.astray(1) && !p.run.astray(0));
    // голосует, а мимо проехали — темнеет, и он уже дальше по дороге
    p.run.crew[1].away = true;
    let (mut was, mut n) = (0., 0);
    while p.run.crew[1].pos.distance(from) < 1. {
        was = p.run.sand(1);
        p.tick();
        n += 1;
        assert!(n < 200, "так и стоит");
    }
    assert!(was > 0.98 && p.run.crew[1].away && !p.run.verdict().is_some_and(|w| !w), "{was}");
    // в кузове в глубине бури — и на землю
    let mut p = Play::new(2);
    p.run.storm = p.run.van.spot.d + 35.;
    p.tick();
    let inside = p.run.sand(1);
    p.put(1, Vec2::new(-3., 0.));
    p.tick();
    assert!(inside > 0.4 && (p.run.sand(1) - inside).abs() < 0.1, "{inside} {}", p.run.sand(1));
    // ставить дальше некуда
    let mut p = Play::new(2);
    let end = p.run.road.len;
    p.run.van = Van::new(&p.run.road, end - 40., [100.; 4]);
    p.put(1, Vec2::new(-20., 0.));
    p.run.storm = end;
    let from = p.run.crew[1].pos;
    let mut took = std::collections::BTreeSet::new();
    for _ in 0..1200 {
        p.tick();
        took.extend(p.run.fx.iter().filter(|f| matches!(f.1, Fx::Left(1))).map(|f| f.0));
    }
    assert!(took.len() == 1 && p.run.crew[1].away && p.run.crew[1].pos.distance(from) < 1. && p.run.sand(1) == 1., "{took:?}");
}

/// Самый простой водитель доезжает сам — на разных дорогах, без помощи и без единого выстрела.
#[test]
fn road_can_be_driven_to_the_end() {
    for seed in 0..10 {
        let mut p = Play::on(1, seed);
        let mut stuck = 0;
        while p.run.van.spot.d < p.run.road.len && p.run.verdict().is_none() && p.run.t < 1500. {
            // беды разбирает команда, здесь проверяется сама дорога
            let v = &mut p.run.van;
            (v.fuel, v.heat, v.health, v.shut, v.lock, v.dead) = (1., 0., 100., true, 0., false);
            v.wheels.iter_mut().for_each(|w| w.tyre = Some(Tyre::Whole));
            p.run.bars.iter_mut().for_each(|b| b.broken = true);
            p.run.foes.clear();
            p.run.crew[0].down = false;
            if p.run.crew[0].stand != Stand::Seat(0) {
                p.run.crew[0].stand = Stand::Seat(0);
            }
            let mut it = p.run.pilot(0);
            stuck = if p.run.van.speed() < 0.3 { stuck + 1 } else { 0 };
            if stuck > 60 * 4 {
                it.mv = Vec2::new(-it.mv.x, -1.);
                stuck = if stuck > 60 * 7 { 0 } else { stuck };
            }
            let its = [it];
            p.run.tick(&its, &mut p.rng, DT);
        }
        println!("{seed}: {:?} за {:.0} с, метр {:.0} из {:.0}, фары {:?}", p.run.verdict(), p.run.t, p.run.van.spot.d, p.run.road.len, p.run.van.lamps);
        assert!(p.run.van.spot.d >= p.run.road.len, "зерно {seed}: встал на {:?}", p.run.van.spot);
        assert_eq!(p.run.verdict(), None, "ворота не завершают смену");
    }
}

/// Десятеро жмут что попало: никто не проваливается в «не число», и два прогона совпадают до бита.
#[test]
fn ten_hands_at_random_stay_in_step() {
    let go = |seed: u32| {
        let mut p = Play::on(10, seed);
        p.run.van = Van { on: true, ..Van::new(&p.run.road, 1200., p.run.hinges) };
        for (i, m) in p.run.crew.iter_mut().enumerate() {
            (m.stand, m.pos) = match i {
                0 | 1 => (Stand::Seat(i as u8), crew::seat(i as u8)),
                2..6 => (Stand::Aboard, Vec2::new(-0.3 * i as f32, 0.)),
                _ => (Stand::Ground, p.run.van.world(Vec2::new(-3. - i as f32, 1.5))),
            };
        }
        let mut n = seed as u64 * 7919 + 1;
        let mut roll = || {
            n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (n >> 33) as f32 / (1u64 << 31) as f32
        };
        for k in 0..60 * 40 {
            for i in 0..10 {
                if (k + i * 7) % 20 == 0 {
                    let it = &mut p.its[i];
                    it.mv = Vec2::new((roll() * 3.).floor() - 1., if i == 0 { 1. } else { (roll() * 3.).floor() - 1. });
                    (it.alt, it.jump, it.action, it.action_held) = (roll() < 0.4, roll() < 0.1, roll() < 0.3, roll() < 0.6);
                }
                p.aim[i] = Vec2::new(wrap(p.aim[i].x + (roll() - 0.5) * 0.5), (p.aim[i].y + (roll() - 0.5) * 0.3).clamp(-1.4, 1.2));
            }
            p.tick();
        }
        let bits = |v: Vec2| [v.x.to_bits(), v.y.to_bits()];
        let all: Vec<_> = p.run.crew.iter().map(|m| bits(m.pos)).chain([bits(p.run.van.pos)]).chain(p.run.things.iter().map(|t| bits(t.pos))).collect();
        (all, p.run.van.health.to_bits(), p.run.count)
    };
    for seed in 0..4 {
        assert_eq!(go(seed), go(seed), "зерно {seed}");
    }
}

/// Пауза без сети: такты идут, время стоит. Рука и двери после неё живы.
#[test]
fn pause_breaks_nothing() {
    let mut p = Play::new(1);
    p.run.van.doors[2] = Door { angle: 1.2, latched: false, ..Door::new(100.) };
    p.put(0, Vec2::new(0.45, 1.5));
    p.run.van.doors[0].latched = true;
    p.grab(0, Hold::Handle(0));
    for _ in 0..5 {
        p.run.tick(&p.its, &mut p.rng, 0.);
    }
    assert!(p.run.crew[0].hand.is_finite() && p.run.van.doors.iter().all(|d| d.angle.is_finite()));
    p.work(0, 0.8, |_| Vec2::new(0., -3.2));
    assert!(p.run.van.doors[0].open(), "после паузы дверь не открыть");
}

/// Три слота: найденное складывают и достают, четвёртое меняет то, что в лапах; ствол помнит патроны.
#[test]
fn three_slots_hold_the_finds() {
    let mut p = Play::new(1);
    p.put(0, Vec2::new(-4., 3.));
    let at = p.run.crew[0].pos + dir(p.aim[0].x) * 0.6;
    let first = p.run.things.len() as u16;
    for w in [Ware::Gun(Weapon::Ak, 30), Ware::Gun(Weapon::Pistol, 5), Ware::Water(1.), Ware::Gun(Weapon::Rifle, 10)] {
        p.run.things.push(Thing::new(w, At::World, at));
    }
    p.click(0, Hold::Take(first));
    assert_eq!(p.run.ware(0), Some(Ware::Gun(Weapon::Ak, 30)));
    // пока кнопку не отпустили, подобранный автомат молчит
    p.its[0].action_held = true;
    // теперь в лапах ствол: берут на E, и находка уходит в слот
    for k in 1..3 {
        p.look(0, Hold::Take(first + k));
        p.its[0].alt = true;
        p.tick();
        assert_eq!(p.run.things[(first + k) as usize].at, At::Hands(0));
    }
    assert_eq!(p.run.crew[0].bag, [Some(first), Some(first + 1), Some(first + 2)]);
    assert_eq!(p.run.crew[0].item, Some(first), "находка вытеснила автомат");
    // достал пистолет, выстрелил, убрал, достал снова — патрон потрачен один
    p.slot(0, 1);
    assert_eq!(p.run.ware(0), Some(Ware::Gun(Weapon::Pistol, 5)));
    p.wait(1.);
    p.aim[0].y = 0.4;
    (p.its[0].action, p.its[0].action_held) = (true, true);
    p.tick();
    p.its[0].action_held = false;
    p.wait(0.5);
    p.slot(0, 1);
    assert_eq!((p.run.crew[0].item, p.run.crew[0].bag[1]), (None, Some(first + 1)), "то же ещё раз — убрал");
    p.its[0].knife = true;
    p.tick();
    assert!(p.run.crew[0].knife);
    p.slot(0, 1);
    assert_eq!((p.run.ware(0), p.run.crew[0].arms.left()), (Some(Ware::Gun(Weapon::Pistol, 4)), 4));
    // слоты полны: винтовка меняется на то, что в лапах
    p.look(0, Hold::Take(first + 3));
    p.its[0].alt = true;
    p.tick();
    assert_eq!(p.run.ware(0), Some(Ware::Gun(Weapon::Rifle, 10)));
    assert_eq!((p.run.things[first as usize + 1].at, p.run.things[first as usize + 1].ware), (At::World, Ware::Gun(Weapon::Pistol, 4)));
    // колесо в слот не лезет: берут в обе лапы, а стволы остаются при себе
    p.run.pick(0, 0);
    assert_eq!((p.run.crew[0].item, p.run.crew[0].bag[0]), (Some(0), Some(first)));
    p.slot(0, 0);
    assert_eq!((p.run.crew[0].item, p.run.things[0].at), (Some(first), At::World), "колесо не положил");
    // упал — теряет только то, что в лапах; вышел — оставляет всё
    p.run.fall(0, Vec2::ZERO);
    assert_eq!(p.run.crew[0].bag, [None, Some(first + 3), Some(first + 2)]);
    p.run.roll_call(|_| false);
    assert!(p.run.things.iter().all(|t| t.at != At::Hands(0)), "унёс с собой");
}

/// Отстал — стволы при нём; с геймпада «взять» магазин не тратит.
#[test]
fn bag_survives_the_storm() {
    let mut p = Play::new(2);
    p.run.things.push(Thing::new(Ware::Gun(Weapon::Pistol, 3), At::World, Vec2::ZERO));
    let k = p.run.things.len() as u16 - 1;
    p.put(1, Vec2::new(-40., 0.));
    p.run.pick(1, k);
    let mags = p.run.mags;
    p.wait(0.6);
    (p.its[1].alt, p.its[1].reload) = (true, true);
    p.tick();
    assert_eq!(p.run.mags, mags);
    p.run.crew[1].item = None;
    p.run.pick(1, k);
    p.run.storm = p.run.road.find(p.run.crew[1].pos).d + DEEP;
    p.run.crew[1].sand = 0.999;
    p.run.strays(DT);
    assert!(p.run.crew[1].away && p.run.crew[1].bag.contains(&Some(k)), "{:?}", p.run.crew[1].bag);
}

/// На двери одна лапа: колесо туда не взять, а автомат висит за спиной, пока не слезет.
#[test]
fn nothing_big_on_the_door() {
    let mut p = Play::new(2);
    p.run.van.doors[0].latched = true;
    p.put(0, Vec2::new(0.45, 1.3));
    p.run.hang(0, 0);
    let near = p.run.van.world(p.run.crew[0].pos + Vec2::new(0., 0.5));
    p.run.things.push(Thing::new(Ware::Wheel(Tyre::Whole), At::World, near));
    let k = p.run.things.len() as u16 - 1;
    let spots = |p: &Play, i: usize, h: Hold| p.run.spots(i).iter().any(|s| s.0 == h);
    assert!(!spots(&p, 0, Hold::Take(k)), "поднял колесо");
    p.put(1, p.run.crew[0].pos + Vec2::new(0., 1.1));
    p.run.pick(1, k);
    assert!(!spots(&p, 1, Hold::Give(0)), "отдал висящему колесо");
    p.run.drop_item(1);
    p.run.things[k as usize].ware = Ware::Gun(Weapon::Ak, 30);
    p.run.pick(1, k);
    p.click(1, Hold::Give(0));
    assert!(p.run.crew[1].item == Some(k), "со стволом левая кнопка стреляет");
    p.look(1, Hold::Give(0));
    p.its[1].alt = true;
    p.tick();
    assert_eq!((p.run.crew[0].item, p.run.crew[0].bag[0]), (None, Some(k)));
    p.slot(0, 0);
    assert_eq!(p.run.crew[0].item, None, "с двери из автомата не стреляют");
}

/// Все вышли — заезд кончен, а не едет сам; домкрат по дороге найдётся.
#[test]
fn empty_van_is_over_and_jacks_lie_around() {
    let mut p = Play::new(2);
    p.run.roll_call(|_| false);
    assert_eq!(p.run.verdict(), Some(false));
    for seed in 0..20 {
        let road = Road::new(seed);
        assert!(road.loot.iter().any(|l| l.0 == Ware::Jack), "зерно {seed}: ни одного домкрата");
    }
}

/// По лестнице — на крышу и обратно; поручень держит шаг, на вираже присевшего держит, а стоящего сбрасывает.
#[test]
fn ladder_leads_to_the_roof() {
    let mut p = Play::new(2);
    p.put(0, Vec2::new(crew::LADDER.x, -1.5));
    assert_eq!(p.run.hop(0).map(|h| h.0), Some(crew::Hop::Rungs));
    p.its[0].alt = true;
    p.tick();
    assert_eq!(p.run.crew[0].stand, Stand::Ladder);
    // вдвоём на лестницу не лезут
    p.put(1, Vec2::new(crew::LADDER.x, -1.5));
    assert_ne!(p.run.hop(1).map(|h| h.0), Some(crew::Hop::Rungs));
    p.its[0].mv = Vec2::Y;
    p.wait(1.6);
    assert_eq!(p.run.crew[0].stand, Stand::Roof);
    // дошёл до края и упёрся
    for a in [0., 1.57, 3.1, -1.57] {
        p.aim[0].x = wrap(p.run.van.yaw + a);
        p.wait(1.5);
        assert_eq!(p.run.crew[0].stand, Stand::Roof, "{a}");
    }
    p.its[0].mv = Vec2::ZERO;
    let mut turned = |duck: bool| {
        p.run.crew[0].pos = Vec2::ZERO;
        p.its[0].duck = duck;
        for _ in 0..90 {
            p.run.van.acc = Vec2::Y * 5.;
            p.run.walk(&p.its.clone(), DT);
        }
        p.run.crew[0].stand
    };
    assert_eq!(turned(true), Stand::Roof);
    assert_eq!(turned(false), Stand::Ground);
    assert!(p.run.van.local(p.run.crew[0].pos).y.abs() > HULL.y);
    // спуск
    p.its[0].duck = false;
    p.run.crew[0] = Mate::new(true, Stand::Roof, Vec2::new(crew::LADDER.x, -0.5), wrap(p.run.van.yaw - 1.57));
    p.aim[0] = Vec2::new(wrap(p.run.van.yaw - 1.57), -0.5);
    p.run.van.acc = Vec2::ZERO;
    p.tick();
    p.its[0].alt = true;
    p.tick();
    assert_eq!(p.run.crew[0].stand, Stand::Ladder);
    p.its[0].mv = Vec2::NEG_Y;
    p.wait(1.6);
    assert_eq!((p.run.crew[0].stand, p.run.crew[0].down), (Stand::Ground, false));
}

/// Ручник: нажал — затянут, нажал — отпущен. С ним не уехать и не столкать, и держится он без водителя.
#[test]
fn handbrake_is_pressed_not_held() {
    let mut p = Play::new(1);
    let k = p.run.driver().unwrap_or_else(|| { p.run.crew[0] = Mate::new(true, Stand::Seat(0), crew::seat(0), p.run.van.yaw); 0 });
    (p.run.van.on, p.run.van.vel) = (true, Vec2::ZERO);
    let press = |p: &mut Play| { (p.its[k].jump, p.its[k].jump_held) = (true, true); p.tick(); p.its[k].jump_held = false; };
    press(&mut p);
    p.its[k].mv = Vec2::Y;
    let from = p.run.van.pos;
    p.wait(2.);
    assert!(p.run.van.hand && p.run.van.alarms()[6] && p.run.van.pos.distance(from) < 0.1);
    p.its[k].mv = Vec2::ZERO;
    p.run.crew[k].stand = Stand::Aboard;
    p.wait(0.3);
    assert!(p.run.van.hand);
    (p.run.crew[k].stand, p.run.crew[k].busy) = (Stand::Seat(0), 0.);
    press(&mut p);
    p.its[k].mv = Vec2::Y;
    p.wait(2.);
    assert!(!p.run.van.hand && p.run.van.pos.distance(from) > 2., "{} {} {:?}", p.run.van.hand, p.run.van.pos.distance(from), p.run.crew[k].stand);
    // на ходу задние колёса схватывают
    let fast = p.run.van.speed();
    press(&mut p);
    p.wait(0.8);
    assert!(p.run.van.speed() < fast * 0.7, "{fast} -> {}", p.run.van.speed());
}

/// На склоне без ручника фургон укатывается, а с ручником стоит.
#[test]
fn slope_needs_the_handbrake() {
    let road = Road::new(7);
    let steep = |d: i32| Van::new(&road, d as f32, [100.; 4]).slope.x.abs();
    let d = (300..road.len as i32 - 300).step_by(5).filter(|&d| !matches!(road.pieces[road.find(road.pose(0, d as f32, 0.).0).piece].kind, Kind::Swamp | Kind::Ford | Kind::Cut)).max_by(|&a, &b| steep(a).total_cmp(&steep(b))).unwrap();
    assert!(steep(d) > 0.06, "дорога плоская: {}", steep(d));
    let rolled = |hand: bool| {
        let mut v = Van { hand, ..Van::new(&road, d as f32, [100.; 4]) };
        let from = v.pos;
        (0..120 * 6).for_each(|_| v.drive(&road, Vec2::ZERO, Vec2::ZERO, [false; 4], DT / 2., &mut vec![]));
        v.pos.distance(from)
    };
    assert!(rolled(false) > 3., "не покатился: {}", rolled(false));
    assert!(rolled(true) < 0.1, "ручник не держит: {}", rolled(true));
}

/// Подобрал монеты — в кошелёк, а не в карман; каждая крутит автомат один раз, без монет он молчит.
#[test]
fn coins_go_to_the_machine() {
    let mut p = Play::new(1);
    let (at, face) = p.run.road.slots[0];
    p.run.crew[0] = Mate::new(true, Stand::Ground, at + face * 0.9, 0.);
    p.run.things.push(crew::Thing::new(Ware::Coins(2), crew::At::World, at + face * 0.9 + face.perp() * 0.5));
    let k = p.run.things.len() as u16 - 1;
    p.click(0, Hold::Take(k));
    assert_eq!((p.run.crew[0].coins, p.run.crew[0].bag), (2, [None; 3]));
    p.click(0, Hold::Slot(0));
    assert!(p.run.crew[0].coins == 1 && p.run.slots[0].t > 0.);
    p.wait(slots::SPIN + 0.1);
    assert!(p.run.slots[0].t == 0. && p.run.crew[0].coins >= 1);
    // и ещё, и ещё: крутить можно, пока есть монеты
    for _ in 0..8 {
        p.run.crew[0].coins = 3;
        p.click(0, Hold::Slot(0));
        assert!(p.run.crew[0].coins == 2 && p.run.slots[0].t > 0., "второй раз не крутится");
        p.wait(slots::SPIN + 0.1);
    }
    p.run.crew[0].coins = 0;
    p.click(0, Hold::Slot(0));
    assert_eq!((p.run.slots[0].t, p.run.crew[0].coins), (0., 0));
}

/// У каждого со старта от нуля до десяти монет, и не у всех поровну.
#[test]
fn purses_differ() {
    let all: Vec<u32> = (0..20).flat_map(|s| Play::on(8, s).run.crew.iter().map(|m| m.coins).collect::<Vec<_>>()).collect();
    assert!(all.iter().all(|&c| c <= 10) && all.contains(&0) && all.contains(&10));
}

/// Выигрыш падает сбоку: автомат крутится дальше, а патроны берутся и с пустыми лапами, и с полными карманами.
#[test]
fn prize_does_not_block_the_machine() {
    for k in 0..Play::on(1, 7).run.slots.len() {
        let mut p = Play::on(1, 7);
        let (at, face) = p.run.road.slots[k];
        p.run.crew[0] = Mate::new(true, Stand::Ground, at + face * 0.9, 0.);
        p.run.crew[0].coins = 2;
        (p.run.slots[k].t, p.run.slots[k].reels) = (0.01, [3; 3]);
        let n = p.run.things.len();
        p.wait(1.5);
        assert!(p.run.things[n].pos.distance(p.run.crew[0].pos) > 0.45, "{k}: упало под ноги");
        p.click(0, Hold::Slot(k as u8));
        assert_eq!(p.run.crew[0].coins, 1);
        let mags = p.run.mags;
        assert!(p.run.ware(0).is_none());
        p.click(0, Hold::Take(n as u16));
        assert_eq!((p.run.mags, p.run.things[n].at), (mags + 1, At::Gone), "{k}: патроны не взялись");
    }
}

#[path = "neglushi_casino_tests.rs"]
mod casino_tests;
