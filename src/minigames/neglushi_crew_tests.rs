use super::*;

const DT: f32 = 1. / 60.;

fn scene(n: usize) -> Run {
    let mut rng = GameRng(rand::SeedableRng::seed_from_u64(42));
    let mut run = Run::new(42, &vec![true; n], &mut rng);
    for i in 0..n {
        let p = run.van.world(Vec2::new(-6., i as f32 * 0.8));
        run.crew[i] = Mate::new(true, Stand::Ground, p, run.van.yaw);
    }
    run
}

fn take(run: &mut Run, i: usize, w: Ware) -> usize {
    let k = run.things.len();
    run.things.push(Thing::new(w, At::World, run.spot(i)));
    run.pick(i, k as u16);
    k
}

fn grab(run: &mut Run, i: usize, h: Hold) {
    let at = run.spots(i).into_iter().find(|s| s.0 == h).expect("должен дотянуться");
    run.crew[i].look = run.gaze(i, at.1);
    assert_eq!(run.target(i), Some(h));
    run.press(i, false);
}

fn spin(run: &mut Run, dt: f32) {
    let its = vec![Intent { action_held: true, ..default() }; run.crew.len()];
    run.hands(&its, dt);
    run.work(dt);
    run.walk(&its, dt);
    run.under();
}

#[test]
fn handover_at_the_open_tail_preserves_the_medkit() {
    let mut run = scene(3);
    let kit = take(&mut run, 0, Ware::Medkit);
    run.crew[0].pos = run.van.world(Vec2::new(-3.25, 0.3));
    run.crew[1].pos = run.van.world(Vec2::new(-2.46, 0.26));
    run.fall(1, Vec2::ZERO);
    run.climb(2, Vec2::new(-1.65, 0.25));
    grab(&mut run, 0, Hold::Mate(1));
    assert!(!run.spots(2).iter().any(|s| s.0 == Hold::Mate(1)));
    run.press(2, false);
    assert_eq!(run.crew[0].grip, Some(Hold::Mate(1)));
    run.release(2);
    run.van.doors[2].on = false;
    grab(&mut run, 2, Hold::Mate(1));
    spin(&mut run, DT);
    for k in [0, 2] {
        assert_eq!(run.crew[k].grip, Some(Hold::Mate(1)));
    }
    run.release(0);
    for _ in 0..90 {
        spin(&mut run, DT);
    }
    assert_eq!(run.crew[1].stand, Stand::Aboard);
    assert!(run.crew[1].down);
    assert_eq!(run.things[kit].at, At::Hands(0));
}

#[test]
fn chain_can_be_broken_but_never_closes_or_grabs_the_driver() {
    let mut run = scene(4);
    run.crew[2].pos = run.van.world(Vec2::new(-6.7, 0.4));
    grab(&mut run, 0, Hold::Mate(1));
    grab(&mut run, 1, Hold::Mate(2));
    assert!(!run.spots(2).iter().any(|s| s.0 == Hold::Mate(0)));
    let mut its = [Intent::default(); 4];
    its[1].alt = true;
    run.throws(&mut its, DT);
    assert_eq!(run.crew[0].grip, None);
    assert_eq!(run.crew[1].grip, Some(Hold::Mate(2)));
    assert!(!its[1].alt);
    run.crew[0] = Mate::new(true, Stand::Seat(0), seat(0), run.van.yaw);
    run.crew[3].pos = run.van.world(Vec2::new(0.5, 1.26));
    run.van.doors[0].on = false;
    assert!(!run.spots(3).iter().any(|s| s.0 == Hold::Mate(0)));
}

#[test]
fn quick_click_lifts_the_case_but_holding_braces_it() {
    let mut run = scene(8);
    run.climb(0, Vec2::new(-1.56, 0.));
    let k = run.things.iter().position(|t| matches!(t.ware, Ware::Case(_, 2))).unwrap();
    grab(&mut run, 0, Hold::Take(k as u16));
    let from = run.things[k].pos;
    for _ in 0..25 {
        run.hands(&[Intent { action_held: true, ..default() }; 8], DT);
        run.work(DT);
        run.van.acc = Vec2::new(4., 2.);
        run.cargo(DT);
    }
    run.hands(&[Intent::default(); 8], DT);
    assert_eq!((run.things[k].pos, run.things[k].at), (from, At::Cargo));
    grab(&mut run, 0, Hold::Take(k as u16));
    run.hands(&[Intent::default(); 8], DT);
    assert_eq!(run.things[k].at, At::Hands(0));
    assert_eq!(run.crew[0].bag, [None; 3]);
}

#[test]
fn full_load_leaves_every_item_and_door_accessible() {
    let mut rng = GameRng(rand::SeedableRng::seed_from_u64(42));
    let mut run = Run::new(42, &[true; 8], &mut rng);
    let mut goals = vec![Hold::Handle(2), Hold::Handle(3)];
    for (k, t) in run.things.iter().enumerate() {
        if matches!(t.at, At::Cargo | At::Rack(POCKET)) {
            goals.push(Hold::Take(k as u16));
        }
    }
    for h in goals {
        assert!(
            (5..8).any(|i| {
                let Some((_, p, _)) = run.spots(i).into_iter().find(|s| s.0 == h) else { return false };
                run.crew[i].look = run.gaze(i, p);
                run.target(i) == Some(h)
            }),
            "{h:?}"
        );
    }
}

fn launch(run: &mut Run) {
    let mut its = vec![Intent::default(); run.crew.len()];
    its[0].throw_held = true;
    for _ in 0..45 {
        run.throws(&mut its, DT);
    }
    its[0].throw_held = false;
    run.throws(&mut its, DT);
}

#[test]
fn throw_cancels_until_release_and_preserves_inventory() {
    let mut run = scene(1);
    let gun = take(&mut run, 0, Ware::Gun(Weapon::Pistol, 3));
    let mut its = [Intent { throw_held: true, ..default() }];
    run.throws(&mut its, DT);
    its[0].alt = true;
    run.throws(&mut its, DT);
    assert!(!its[0].alt);
    run.throws(&mut its, DT);
    its[0].throw_held = false;
    run.throws(&mut its, DT);
    assert_eq!(run.crew[0].item, Some(gun as u16));
    launch(&mut run);
    assert_eq!(run.crew[0].bag, [None; 3]);
    assert_eq!(run.things[gun].ware, Ware::Gun(Weapon::Pistol, 3));
    assert_eq!(run.things[gun].at, At::World);
    let can = take(&mut run, 0, Ware::Can(0.6));
    launch(&mut run);
    assert_eq!(run.things[can].ware, Ware::Can(0.6));
    assert!(run.things[can].vel.length() < run.things[gun].vel.length());
}

#[test]
fn thrown_box_inherits_motion_and_passes_both_ways_only_through_the_open_tail() {
    for open in [false, true] {
        let mut run = scene(1);
        run.things.retain(|t| t.at != At::Cargo);
        run.van.doors[2].on = !open;
        run.climb(0, Vec2::new(-1.32, 0.3));
        run.crew[0].look = Vec2::new(wrap(run.van.yaw + PI), 0.);
        let k = take(&mut run, 0, Ware::Case(1, 1));
        run.van.vel = dir(run.van.yaw) * 9.;
        launch(&mut run);
        for _ in 0..11 {
            run.cargo(DT);
        }
        assert_eq!(run.things[k].at, if open { At::World } else { At::Cargo });
        assert!(run.fx.iter().any(|(_, fx)| matches!(fx, Fx::Rattle(_))));
        if open {
            assert!(run.things[k].vel.dot(dir(run.van.yaw)) > 2.);
        }
        run.van.vel = Vec2::ZERO;
        run.crew[0] = Mate::new(true, Stand::Ground, run.van.world(Vec2::new(-3.2, 0.26)), run.van.yaw);
        run.crew[0].look.y = 0.16;
        run.pick(0, k as u16);
        launch(&mut run);
        for _ in 0..17 {
            run.cargo(DT);
        }
        assert_eq!(run.things[k].at, if open { At::Cargo } else { At::World });
    }
}

#[test]
fn a_catch_prevents_the_impact() {
    for catch in [true, false] {
        let mut run = scene(2);
        run.crew[1].pos = run.van.world(Vec2::new(-4., 0.));
        let k = take(&mut run, 0, Ware::Case(1, 1));
        launch(&mut run);
        for _ in 0..10 {
            run.cargo(DT);
        }
        if catch {
            grab(&mut run, 1, Hold::Take(k as u16));
        }
        for _ in 0..25 {
            run.cargo(DT);
        }
        assert_eq!(run.crew[1].down, !catch);
        if catch {
            assert_eq!(run.things[k].at, At::Hands(1));
        }
    }
}

#[test]
fn pharmacy_cross_heals_only_after_two_seconds_without_spending_a_kit() {
    let mut run = scene(2);
    let site = run.road.sites.iter().find(|s| s.place == road::Place::Pharmacy).unwrap();
    run.crew[0].pos = site.on(0., -1.65);
    run.crew[1].pos = site.on(0., -0.75);
    run.fall(1, Vec2::ZERO);
    let k = take(&mut run, 0, Ware::Medkit);
    grab(&mut run, 0, Hold::Heal(1));
    for _ in 0..119 {
        spin(&mut run, DT);
    }
    assert!(run.crew[1].down);
    spin(&mut run, DT);
    assert!(!run.crew[1].down);
    assert_eq!(run.medkit(0), Some(k as u16));
}

#[test]
fn a_jerk_snaps_the_line_but_a_normal_pull_moves_both_friends() {
    let mut run = scene(2);
    grab(&mut run, 0, Hold::Mate(1));
    run.tethers(DT);
    let toward = (run.spot(1) - run.spot(0)).normalize();
    assert!(run.crew[0].vel.dot(toward) > 0.);
    assert!(run.crew[1].vel.dot(toward) < 0.);
    run.crew[1].vel = toward * 12.;
    run.tethers(DT);
    assert!(run.crew[0].grip.is_none());
}

#[test]
fn a_loose_latch_yields_to_a_case_but_a_locked_one_holds() {
    for latched in [true, false] {
        let mut run = scene(1);
        let d = &mut run.van.doors[3];
        d.latched = latched;
        run.things.clear();
        let mut t = Thing::new(Ware::Case(12, 3), At::Cargo, Vec2::new(-1.67, -0.32));
        t.vel = Vec2::NEG_X * 6.;
        run.things.push(t);
        run.cargo(DT);
        assert_eq!(run.van.doors[3].vel > 0., !latched);
        assert_eq!(run.things[0].at, At::Cargo);
        assert!(run.things[0].vel.x > 0.);
        assert!(run.fx.iter().any(|(_, fx)| matches!(fx, Fx::Rattle(_))));
    }
}

#[test]
fn the_door_supports_the_hanger_until_the_rescuer_pulls_them_in() {
    for (k, side) in [(2, 1.), (3, -1.)] {
        let mut run = scene(2);
        run.van.doors[k] = Door { angle: 1.5, latched: false, ..Door::new(100.) };
        run.climb(0, Vec2::new(-1.6, 0.2 * side));
        run.hang(1, k as u8);
        grab(&mut run, 0, Hold::Mate(1));
        for _ in 0..70 {
            spin(&mut run, DT);
            assert_eq!(run.crew[0].stand, Stand::Aboard);
            assert_eq!(run.crew[1].stand, Stand::Hang(k as u8));
            assert_eq!(run.crew[0].grip, Some(Hold::Mate(1)));
        }
        for _ in 0..5 {
            spin(&mut run, DT);
        }
        assert!(run.crew.iter().all(|m| m.stand == Stand::Aboard));
    }
}
