//! Ключ и бампер на тех же нажатиях, что уходят в сеть.
use super::*;

fn grab_bumper(p: &mut Play, i: usize, lane: u8) {
    p.aim[i] = p.run.gaze(i, push::bar(lane));
    p.its[i].alt = true;
    p.tick();
    assert!(matches!(p.run.crew[i].grip, Some(Hold::Bumper(_))), "{:?}", p.run.hop(i));
}

#[test]
fn a_new_driver_does_not_get_a_new_start() {
    let mut p = Play::new(2);
    p.run.van = (300..p.run.road.len as i32 - 300)
        .step_by(10)
        .map(|d| Van::new(&p.run.road, d as f32, p.run.hinges))
        .find(|v| v.slope.x.abs() > 0.07 && v.spot.ground == road::Ground::Asphalt)
        .expect("на маршруте есть спуск");
    p.run.met = p.run.van.spot.piece;
    p.run.van.hand = true;
    p.hold(0, Hold::Key, 1.);
    assert!(p.run.van.dead && p.run.van.on && !p.run.van.alarms()[3]);
    p.click(0, Hold::Key);
    assert_eq!(p.run.van.health, 100.);
    p.run.crew.swap(0, 1);
    p.click(1, Hold::Key);
    assert!(p.run.van.flash > 0. && !p.run.van.on);
    assert!(p.run.fx.iter().any(|(_, fx)| *fx == Fx::Van(Clank::Click)));
    // Удержание после пустого щелчка не даёт незаметно завестись с горки.
    p.its[1].action_held = true;
    p.its[1].jump = true;
    for _ in 0..300 {
        p.tick();
        if p.run.van.speed() >= CATCH {
            break;
        }
    }
    assert!(!p.run.van.on && p.run.van.powered());
    p.hold(1, Hold::Key, 1.);
    assert!(p.run.van.on && p.run.van.dead);
    assert_eq!(p.run.fx.iter().filter(|(_, fx)| *fx == Fx::Van(Clank::Start(true))).count(), 1);
}

#[test]
fn battery_is_a_single_reserve_after_the_mechanic() {
    let mut p = Play::new(2);
    p.run.van.dead = true;
    p.put(1, Vec2::new(2.7, -0.55));
    let k = p.give(1, Ware::Battery);
    p.click(1, Hold::Battery);
    assert_eq!(p.run.things[k as usize].at, At::Gone);
    assert!(!p.run.crew[1].bag.contains(&Some(k)));
    let v = &mut p.run.van;
    v.external = true;
    v.fuel = 0.;
    let mut out = vec![];
    assert!(!v.crank(&mut out) && v.external && v.battery);
    v.fuel = 0.5;
    v.lock = 3.;
    assert!(!v.crank(&mut out) && v.external && v.battery);
    v.lock = 0.;
    assert!(v.crank(&mut out) && !v.external && v.battery);
    v.on = false;
    v.vel = Vec2::X * CATCH;
    assert!(v.crank(&mut out) && v.battery);
    v.on = false;
    v.vel = Vec2::ZERO;
    assert!(v.crank(&mut out) && !v.battery);
    v.on = false;
    assert!(!v.crank(&mut out));
}

#[test]
fn the_mechanic_stays_in_the_yard() {
    let mut p = Play::new(1);
    p.run.van = Van { dead: true, external: true, ..Van::new(&p.run.road, START + 13., p.run.hinges) };
    p.tick();
    assert!(!p.run.van.powered());
    p.run.van.pos = p.run.road.pose(0, START, 0.).0;
    p.tick();
    assert!(!p.run.van.powered(), "возврат в тот же двор не даёт второго пуска");
}

#[test]
fn leads_must_connect_to_a_live_donor() {
    let mut p = Play::new(2);
    p.run.van.dead = true;
    p.put(1, Vec2::new(2.7, -0.55));
    let wires = p.give(1, Ware::Wires);
    assert!(!p.run.spots(1).iter().any(|s| s.0 == Hold::Wire));
    let donor = *p.run.road.solids.iter().find(|o| o.what == road::What::Donor).unwrap();
    let v = &mut p.run.van;
    v.pos = donor.at + donor.t * 5.5;
    v.yaw = (-donor.t).to_angle();
    v.hand = true;
    v.spot = p.run.road.find(v.pos);
    v.settle(&p.run.road);
    assert!(p.run.road.donor(v.terminals()));
    p.run.crew[1].pos = v.world(Vec2::new(2.72, -0.55));
    p.click(1, Hold::Wire);
    assert!(p.run.van.wired == Some(wires) && p.run.van.powered());
    p.slot(1, 0);
    assert!(p.run.van.wired.is_none() && !p.run.van.powered());
    p.click(1, Hold::Wire);
    p.hold(0, Hold::Key, 1.);
    assert!(p.run.van.on && p.run.van.wired.is_none());
    p.click(0, Hold::Key);
    assert!(!p.run.van.powered());
}

#[test]
fn two_pushers_share_the_bumper_but_not_a_grip() {
    let mut p = Play::new(3);
    p.run.van.hand = true;
    p.run.van.dead = true;
    let origin = p.run.van.pos;
    p.put(1, Vec2::new(-2.8, 0.05));
    p.put(2, Vec2::new(-2.8, -0.5));
    grab_bumper(&mut p, 1, 1);
    grab_bumper(&mut p, 2, 1);
    assert_ne!(p.run.crew[1].grip, p.run.crew[2].grip);
    p.its[1].mv = Vec2::Y;
    p.its[2].mv = Vec2::Y;
    p.wait(1.8);
    assert_eq!(p.run.shove(&p.its), Vec2::X * 2.);
    assert!(p.run.van.pos.distance(origin) < 0.01 && p.run.van.alarms()[6]);
    assert!(p.run.fx.iter().any(|(_, fx)| *fx == Fx::Creak(true)));
    p.its[0].jump = true;
    p.wait(4.);
    assert!(p.run.van.speed() > CATCH);
    p.hold(0, Hold::Key, 1.);
    assert!(p.run.van.on);
    p.its[1].alt = true;
    p.its[2].mv = Vec2::NEG_Y;
    p.tick();
    assert!(p.run.crew[1..].iter().all(|m| m.grip.is_none()));
}

#[test]
fn no_body_push_or_heavy_grip_and_no_doors_needed() {
    let mut p = Play::new(1);
    p.put(0, Vec2::new(-2.65, 0.1));
    p.aim[0] = Vec2::new(p.run.van.yaw, 0.22);
    p.its[0].mv = Vec2::Y;
    p.wait(0.6);
    assert_eq!(p.run.shove(&p.its), Vec2::ZERO);
    assert!(matches!(p.run.hop(0), Some((crew::Hop::Cling(_), _))));
    p.its[0].mv = Vec2::ZERO;
    p.give(0, Ware::Case(1, 1));
    p.aim[0] = p.run.gaze(0, push::bar(1));
    p.tick();
    assert_eq!(p.run.hop(0), None);
    p.run.drop_item(0);
    p.run.van.doors[2].on = false;
    p.run.van.doors[3].on = false;
    grab_bumper(&mut p, 0, 1);
    p.run.van.vel = dir(p.run.van.yaw) * 6.;
    p.tick();
    assert_eq!(p.run.crew[0].grip, None);
    p.run.van.vel = Vec2::ZERO;
    grab_bumper(&mut p, 0, 1);
    p.run.fall(0, Vec2::ZERO);
    assert_eq!(p.run.crew[0].grip, None);
}

#[test]
fn an_open_rear_door_leaves_room_on_the_other_side() {
    let mut p = Play::new(1);
    p.put(0, Vec2::new(-2.8, 0.48));
    let d = &mut p.run.van.doors[2];
    (d.latched, d.angle) = (false, 1.25);
    grab_bumper(&mut p, 0, 2);
    assert_eq!(p.run.crew[0].grip, Some(Hold::Bumper(1)));
    p.run.van.doors[2].angle = 0.7;
    p.tick();
    assert_eq!(p.run.crew[0].grip, None);
}

#[test]
fn solo_push_run_to_door_and_start_while_rolling() {
    let mut p = Play::new(1);
    p.run.van.dead = true;
    p.put(0, Vec2::new(-2.8, 0.48));
    grab_bumper(&mut p, 0, 2);
    p.its[0].mv = Vec2::Y;
    p.wait(11.);
    assert!(p.run.van.speed() > 2.4, "{}", p.run.van.speed());
    // Отпустил, обежал левый угол, догнал и повис на ручке.
    (p.its[0].alt, p.its[0].alt_held) = (true, true);
    p.aim[0] = Vec2::new(wrap(p.run.van.yaw + PI * 0.5), 0.);
    p.wait(0.2);
    p.aim[0].x = p.run.van.yaw;
    for _ in 0..180 {
        if p.run.van.local(p.run.crew[0].pos).x > 0.2 {
            break;
        }
        p.tick();
    }
    p.aim[0].x = wrap(p.run.van.yaw - PI * 0.5);
    p.its[0] = Intent { alt: true, ..default() };
    p.tick();
    assert_eq!(p.run.crew[0].stand, Stand::Hang(0));
    p.its[0].action = true;
    p.tick();
    p.wait(0.6);
    p.its[0].alt = true;
    p.tick();
    assert_eq!(p.run.crew[0].stand, Stand::Seat(0));
    p.wait(0.4);
    p.hold(0, Hold::Key, 1.);
    assert!(p.run.van.on, "не успел, скорость {}", p.run.van.speed());
}
