//! What careless orders lead to, and what is refused before it can. Whatever goes wrong the operator hears about, once, and pays for.

mod shared;

use hd_sim::log::{Fact, Mark};
use hd_sim::order::{Order, Refusal};
use hd_sim::people::{Stage, Tag, Work};
use hd_sim::physics::{Fixed, Hull, Pose, Quat, Vec2, Vec3};
use hd_sim::scenario::{Event, Posture, Scenario};
use hd_sim::site::props::tree_size;
use hd_sim::unit::{Craft, Harm, Item, Why};
use hd_sim::vehicle::{Fix, Mode};
use hd_sim::{Sim, Surface, layer};
use shared::*;
use std::sync::Arc;

/// With its guard on, an aircraft that is sent through a house finds a way past. Without, it is lost.
#[test]
fn an_aircraft_flies_into_a_house() {
    for guard in [true, false] {
        let mut s = open("minase/quake", |_| {});
        let from = s.units[0].nav.pos.truncate();
        let house = s.site.buildings.iter().find(|b| b.spec.id == "h51").expect("a house that stands").spec.at;
        aloft(&mut s, "tobi", 3.0);
        s.order(Order::Guard { unit: "tobi".into(), on: guard }).expect("fitted");
        s.order(go("tobi", stop(house + (house - from) * 0.5, 3.0, 9.0))).expect("a way");
        s.run(20.0);
        let lost = count(&s, |f| matches!(f, Fact::Harmed { harm: Harm::Crashed, .. }));
        println!("guard {guard}: {:?} at {:.1}, {} propellers lost", s.units[0].harm, s.units[0].nav.pos, count(&s, |f| matches!(f, Fact::PropellerLost { .. })));
        assert_eq!((lost, s.units[0].harm.is_some()), (!guard as usize, !guard));
        if !guard {
            assert!(count(&s, |f| matches!(f, Fact::PropellerLost { .. })) > 0);
            assert_eq!(s.order(Order::Hold { unit: "tobi".into() }), Err(Refusal::Broken));
            assert_eq!(costs(&s, "harmed"), 8.0);
        }
    }
}

/// Nothing it flies towards is too thin for its sensors, nor does it fly too fast for them: steered by hand it slips past a
/// lone pole and stops short of the trees, on a route it rises over what stands in the way.
#[test]
fn an_aircraft_meets_a_lone_pole() {
    for by_hand in [true, false] {
        let mut s = open("field/start", |_| {});
        aloft(&mut s, "tsubame", 3.0);
        let nav = s.units[0].nav;
        let (from, ahead) = (nav.pos, Vec2::from_angle(nav.yaw()));
        // Not quite straight ahead.
        let foot = from.truncate() + ahead * 25.0 + ahead.perp() * 0.3;
        s.world.fix(Fixed {
            hull: Arc::new(Hull::cuboid(Vec3::new(0.06, 0.06, 4.0))),
            pose: Pose::at(foot.extend(s.footing(foot) + 4.0)),
            material: Surface::Metal.material(),
            layer: layer::SCENERY,
            tag: 0,
        });
        let goal = from.truncate() + ahead * 45.0;
        if !by_hand {
            s.order(go("tsubame", stop(goal, 3.0, 9.0))).expect("a way");
        }
        let mut closest = f64::INFINITY;
        for _ in 0..80 {
            if by_hand {
                s.order(push("tsubame", 1.0)).expect("in the air");
            }
            s.run(0.25);
            let at = s.units[0].nav.pos;
            if at.z - from.z < 5.0 {
                closest = closest.min((at.truncate() - foot).length());
            }
        }
        let left = (s.units[0].nav.pos.truncate() - goal).length();
        println!("{}: {closest:.1} m from the pole at least, {left:.1} m from the goal", if by_hand { "by hand" } else { "on a route" });
        assert!(s.units[0].harm.is_none() && closest > 1.2);
        assert!(by_hand || left < 1.0);
    }
}

/// Where it sinks at an angle it looks as well: sent down through a treetop, steeply or not, it passes over it.
#[test]
fn an_aircraft_sinks_towards_a_treetop() {
    let base = open("field/start", |_| {});
    let (species, trees) = base.site.spec.trees.iter().max_by_key(|(_, list)| list.len()).expect("a wood");
    let (_, trunk, _, crown) = tree_size(species);
    let mut near: Vec<Vec2> = trees.iter().map(|t| Vec2::new(t[0], t[1])).filter(|p| p.abs().max_element() < 100.0).collect();
    near.sort_by(|a, b| a.distance(base.base.truncate()).total_cmp(&b.distance(base.base.truncate())));
    for (k, far) in [4.0, 8.0, 16.0, 32.0].into_iter().enumerate() {
        let mut s = open("field/start", |_| {});
        let home = s.units[0].nav.pos;
        let tree = near[k * 7];
        let top = s.footing(tree) + trunk + crown - 0.6 - home.z;
        let way = Vec2::from_angle(k as f64);
        aloft(&mut s, "tsubame", top + 12.0);
        s.order(go("tsubame", stop(tree - way * far, top + 9.0, 10.0))).expect("a way");
        s.run(20.0);
        s.order(go("tsubame", stop(tree + way * far * 0.2, top - 2.5, 9.0))).expect("a way");
        s.run(12.0);
        let (at, lost) = (s.units[0].nav.pos - home, count(&s, |f| matches!(f, Fact::PropellerLost { .. })));
        println!(
            "9 m down over {far} m: {:.1} m above the top in the end, {:.1} m from the tree, {lost} propellers lost, {:?}",
            at.z - top,
            (s.units[0].nav.pos.truncate() - tree).length(),
            s.units[0].harm
        );
        assert!(s.units[0].harm.is_none() && lost == 0);
    }
}

/// Short of power or out of reach an aircraft comes back by itself and says why.
#[test]
fn an_aircraft_comes_home_by_itself() {
    for reason in [Why::LowBattery, Why::LinkLost] {
        let mut s = open("minase/quake", |_| {});
        let home = s.units[0].nav.pos;
        aloft(&mut s, "tobi", 30.0);
        s.order(go("tobi", stop(Vec2::new(-60.0, 40.0), 30.0, 10.0))).expect("a way");
        s.run(20.0);
        match reason {
            Why::LowBattery => s.units[0].battery_mut().charge = 0.08,
            // The antenna is gone.
            Why::LinkLost => s.base = Vec3::new(60e3, 60e3, 2.0),
        }
        s.run(5.0);
        if reason == Why::LinkLost {
            assert_eq!(s.order(Order::Hold { unit: "tobi".into() }), Err(Refusal::NoLink));
        }
        s.run(120.0);
        let off = (s.units[0].nav.pos - home).length();
        println!("{reason:?}: {off:.1} m from where it began, {:.0} % left", s.units[0].battery().charge * 100.0);
        assert_eq!(count(&s, |f| matches!(f, Fact::Returning { unit, why } if unit == "tobi" && *why == reason)), 1);
        assert!(count(&s, |f| matches!(f, Fact::Landed { .. })) == 1 && off < 2.0 && s.units[0].harm.is_none());
    }
}

#[test]
fn a_robot_drives_off_the_quay() {
    let mut s = open("minase/fire", |_| {});
    let k = s.unit("mogura").expect("a robot");
    let at = s.units[k].frame(&s.world).p;
    // Where the sea begins, straight out from the quay.
    let edge = (0..80).map(|i| at.truncate() - Vec2::Y * i as f64 * 0.5).find(|p| s.water.as_ref().is_some_and(|w| w.at(*p).is_some_and(|h| h.depth > 1.0))).expect("the sea");
    place(&mut s, k, (edge + Vec2::Y * 3.0).extend(at.z), facing(-Vec2::Y));
    for _ in 0..40 {
        s.order(push("mogura", 1.0)).ok();
        s.run(0.25);
    }
    println!("{:?} at {:.1}", s.units[k].harm, s.units[k].frame(&s.world).p);
    assert_eq!(count(&s, |f| matches!(f, Fact::Harmed { harm: Harm::Drowned, .. })), 1);
}

/// Left in the heat, and driven until nothing is left in its battery.
#[test]
fn a_robot_gives_up() {
    let mut s = open("minase/fire", |_| {});
    let k = s.unit("mogura").expect("a robot");
    let oven = s.fires.fuels.iter().max_by(|a, b| a.power.total_cmp(&b.power)).expect("a fire").at;
    let z = s.units[k].frame(&s.world).p.z;
    place(&mut s, k, (oven.truncate() - Vec2::X * 1.4).extend(z), facing(Vec2::X));
    let mut minutes = 0.0;
    while s.units[k].harm.is_none() && minutes < 12.0 {
        s.run(15.0);
        minutes += 0.25;
    }
    println!("{:?} after {minutes} min in front of the fire", s.units[k].harm);
    assert_eq!(count(&s, |f| matches!(f, Fact::Harmed { harm: Harm::Overheated, .. })), 1);

    let mut s = open("minase/fire", |_| {});
    s.units[k].battery_mut().charge = 1e-4;
    s.run(30.0);
    assert_eq!(count(&s, |f| matches!(f, Fact::Harmed { harm: Harm::Drained, .. })), 1);
}

/// Passengers go overboard in their life jackets, and are still there to be helped.
#[test]
fn a_boat_turns_over() {
    let mut s = open("minase/flood", |_| {});
    let k = s.unit("kawauso").expect("a boat");
    let i = who(&s, "mitsuko");
    s.order(push("kawauso", 1.0)).expect("afloat");
    s.run(8.0);
    s.people[i].aboard = Some(k);
    s.run(0.5);
    // Held down by the current against something it cannot get off.
    let capsized = |s: &mut Sim| {
        let at = s.units[k].frame(&s.world).p;
        place(s, k, at, Quat::from_rotation_x(3.0));
    };
    for _ in 0..60 {
        capsized(&mut s);
        s.run(0.1);
    }
    assert_eq!(count(&s, |f| matches!(f, Fact::Overboard { person, .. } if person == "mitsuko")), 1);
    assert_eq!(count(&s, |f| matches!(f, Fact::Harmed { harm: Harm::Capsized, .. })), 1);
    let p = &s.people[i];
    assert!(p.aboard.is_none() && p.posture == Posture::Floating && p.kit.contains(&Item::LifeBuoy) && p.stage < Stage::Safe);
    assert_eq!(costs(&s, "overboard"), 5.0);
}

/// Let go in full flight instead of being let down on the line.
#[test]
fn a_parcel_falls_from_a_height() {
    for (item, bursts) in [(Item::Medicine, 1), (Item::LifeBuoy, 0)] {
        let mut s = open("minase/quake", |scenario| scenario.units[0].cargo = vec![item]);
        aloft(&mut s, "tobi", 25.0);
        s.order(Order::Release { unit: "tobi".into(), item }).expect("aboard");
        s.order(go("tobi", stop(Vec2::new(20.0, 15.0), 25.0, 10.0))).expect("a way");
        s.run(12.0);
        assert!(s.drops[0].landed || item == Item::LifeBuoy);
        assert_eq!(count(&s, |f| matches!(f, Fact::Burst { .. })), bursts, "{item:?}");
        assert_eq!(s.drops[0].broken, bursts > 0);
    }
}

/// Next to somebody in the water the jets stay off, and nobody is driven into.
#[test]
fn a_vehicle_comes_too_close_to_somebody() {
    let mut s = open("minase/flood", |_| {});
    let k = s.unit("kawauso").expect("a boat");
    let i = who(&s, "ryo");
    s.order(push("kawauso", 1.0)).expect("afloat");
    s.run(6.0);
    for _ in 0..20 {
        let frame = s.units[k].frame(&s.world);
        (s.people[i].posture, s.people[i].at) = (Posture::Floating, frame.point(Vec3::new(-1.9, 0.4, 0.0)));
        s.order(push("kawauso", 1.0)).expect("afloat");
        s.run(0.1);
    }
    assert_eq!(count(&s, |f| matches!(f, Fact::JetNear { person, .. } if person == "ryo")), 1);
    assert_eq!(costs(&s, "jet_near"), 3.0);

    let mut s = open("minase/fire", |_| {});
    let k = s.unit("mogura").expect("a robot");
    let man = s.people[who(&s, "shigeru")].at;
    let floor = s.world.ray(man + Vec3::new(0.2, 3.0, 2.0), -Vec3::Z, 5.0, layer::SOLID, None).expect("a floor").point;
    place(&mut s, k, floor + Vec3::Z * 0.2, facing(-Vec2::Y));
    for _ in 0..16 {
        s.order(push("mogura", 1.0)).expect("a link");
        s.run(0.25);
    }
    println!("the robot at {:.2}, the man at {man:.2}", s.units[k].frame(&s.world).p);
    assert_eq!(count(&s, |f| matches!(f, Fact::Bumped { person, .. } if person == "shigeru")), 1);
    assert_eq!(costs(&s, "bumped"), 5.0);
}

/// Where nobody is, a crew looks round and comes back; while it is out, it takes no other orders.
#[test]
fn a_crew_is_sent_for_nothing() {
    let mut s = open("minase/quake", |_| {});
    s.twin.reveal(Vec2::ZERO, 400.0, 0.0);
    s.order(Order::Pin { mark: Mark::Person, at: Vec3::new(96.0, 40.0, 0.0) }).expect("a place");
    s.order(Order::Send { crew: "alpha".into(), report: 0 }).expect("a way");
    s.run(1.0);
    assert_eq!(s.order(Order::Send { crew: "alpha".into(), report: 0 }), Err(Refusal::CrewBusy));
    s.run(90.0);
    assert_eq!(count(&s, |f| matches!(f, Fact::NothingThere { crew, .. } if crew == "alpha")), 1);
    assert_eq!(s.crews[0].work, Work::Standby);
    assert_eq!(costs(&s, "false_report"), 2.0);
}

/// A crew that nobody has warned smells the gas and turns back, and whoever leads it there though it was known pays.
#[test]
fn a_crew_walks_into_gas() {
    for warned in [false, true] {
        let mut s = open("minase/quake", |scenario| {
            scenario.leaks[0].at = Vec2::new(96.0, 40.0);
            scenario.leaks[0].radius = 14.0;
        });
        s.twin.reveal(Vec2::ZERO, 400.0, 0.0);
        s.run(1.0);
        if warned {
            // Noticed on its far side, it reaches further than anybody thought.
            let id = s.report(Mark::Hazard, Vec3::new(110.0, 46.0, 0.0), None);
            s.reports[id].gas = true;
            s.run(12.0);
        }
        let id = s.report(Mark::Person, Vec3::new(92.0, 40.0, 0.0), None);
        s.order(Order::Send { crew: "alpha".into(), report: id }).expect("a way");
        s.run(60.0);
        let [met, ignored] = [count(&s, |f| matches!(f, Fact::GasMet { .. })), count(&s, |f| matches!(f, Fact::GasIgnored { .. }))];
        println!("warned {warned}: met {met}, ignored {ignored}");
        assert_eq!([met, ignored], if warned { [0, 1] } else { [1, 0] });
        assert_eq!(costs(&s, "gas_ignored"), if warned { 5.0 } else { 0.0 });
        assert!(s.reports.iter().any(|r| r.mark == Mark::Hazard && r.gas), "now everybody knows");
    }
}

/// The ruins move again. Whoever has called the crew out when the warning came has everybody back unhurt.
#[test]
fn the_ground_shakes_with_a_crew_in_a_ruin() {
    for withdrawn in [false, true] {
        let mut s = open("minase/quake", |scenario| {
            scenario.leaks.clear();
            scenario.events.push(Event::Aftershock { at: 200.0, peak: 3.6, seconds: 14.0, warning: 12.0, debris: Vec::new() });
        });
        s.twin.reveal(Vec2::ZERO, 400.0, 0.0);
        let at = s.people[who(&s, "haruko")].at;
        s.order(Order::Pin { mark: Mark::Person, at }).expect("a place");
        s.run(1.0);
        s.order(Order::Send { crew: "alpha".into(), report: 0 }).expect("a way");
        s.run(188.5);
        assert!(matches!(s.crews[0].work, Work::Freeing { .. }), "{:?}", s.crews[0].work);
        assert_eq!(count(&s, |f| matches!(f, Fact::ShakeWarning { .. })), 1);
        if withdrawn {
            s.order(Order::Withdraw { crew: None }).expect("understood");
        }
        s.run(40.0);
        assert_eq!(count(&s, |f| matches!(f, Fact::CrewHurt { .. })), !withdrawn as usize, "withdrawn {withdrawn}");
        assert_eq!(costs(&s, "crew_hurt"), if withdrawn { 0.0 } else { 10.0 });
    }
}

/// Its way home leads close past another ruin. A crew waits in the open until the shaking is over.
#[test]
fn a_crew_on_its_way_out_stays_in_the_open() {
    let mut s = open("minase/quake", |scenario| scenario.events.push(Event::Aftershock { at: 20.0, peak: 3.6, seconds: 14.0, warning: 10.0, debris: Vec::new() }));
    s.run(9.0);
    let ruin = s.site.buildings.iter().find(|b| b.spec.id == "h14").expect("a ruin");
    let beside = |along: f64| ruin.frame.point(Vec3::new(along, ruin.spec.size.y * 0.5 + 1.0, 0.0)).truncate();
    // Ten metres short of it when the warning comes, and beside it at the strongest shock if nobody thinks.
    let (from, to) = (beside(18.0), beside(-12.0));
    assert!(!s.site.ruined(from, 3.0) && s.site.ruined(beside(0.0), 1.9));
    let crew = &mut s.crews[0];
    (crew.at, crew.work, crew.hurry) = (from.extend(0.0), Work::Returning, false);
    crew.path = [to].into();
    s.run(26.0);
    assert_eq!(count(&s, |f| matches!(f, Fact::CrewHurt { .. })), 0);
    assert!((s.crews[0].at.truncate() - from).length() > 5.0 && matches!(s.crews[0].work, Work::Returning));
    s.run(40.0);
    assert_eq!(s.crews[0].work, Work::Standby);
}

/// Every order that makes no sense at the moment is refused with its reason.
#[test]
fn what_cannot_be_done_is_refused() {
    let unit = || "tobi".to_string();
    let person = |at: Vec3| Order::Pin { mark: Mark::Person, at };
    let mut s = open("minase/quake", |scenario| {
        scenario.events.push(Event::Helicopter {
            at: 200.0,
            warning: 10.0,
            seconds: 60.0,
            line: [Vec3::new(-300.0, 300.0, 150.0), Vec3::new(-300.0, -300.0, 160.0)],
            lift: Vec::new(),
        });
    });
    s.run(0.5);
    let refused = |s: &mut Sim, order: Order| s.order(order).expect_err("nonsense");

    assert_eq!(refused(&mut s, Order::Hold { unit: "nobody".into() }), Refusal::NoSuch { name: "nobody".into() });
    assert_eq!(refused(&mut s, Order::Unmark { report: 7 }), Refusal::NoSuch { name: "7".into() });
    assert_eq!(refused(&mut s, Order::Hose { unit: unit(), on: true, at: None, auto: false }), Refusal::NotFitted);
    assert_eq!(refused(&mut s, Order::Mode { unit: unit(), mode: Mode::Home }), Refusal::NotFlying);
    assert_eq!(refused(&mut s, Order::Release { unit: unit(), item: Item::LifeBuoy }), Refusal::NotCarried);
    assert!(matches!(refused(&mut s, Order::Service { unit: unit(), cargo: vec![Item::Relief; 9] }), Refusal::TooHeavy { .. }));

    // Nobody has looked at the ground in between, or at who lies there.
    let yuna = s.people[who(&s, "yuna")].at;
    s.order(person(yuna)).expect("a place");
    assert!(matches!(refused(&mut s, Order::Send { crew: "alpha".into(), report: 0 }), Refusal::NoRoute { look: Some(_) }));
    assert_eq!(refused(&mut s, Order::Triage { report: 0, tag: Tag::Minor }), Refusal::Unassessed);
    assert_eq!(refused(&mut s, Order::Send { crew: "charlie".into(), report: 0 }), Refusal::NoSuch { name: "charlie".into() });

    // Before a flight.
    let take_off = || Order::TakeOff { unit: unit(), height: 10.0 };
    s.units[0].nav.fix = Fix::None;
    assert_eq!(refused(&mut s, take_off()), Refusal::NoFix);
    s.run(0.5);
    let charge = std::mem::replace(&mut s.units[0].battery_mut().charge, 0.1);
    assert_eq!(refused(&mut s, take_off()), Refusal::LowBattery);
    s.units[0].battery_mut().charge = charge;
    let gust = std::mem::replace(&mut s.scenario.weather.gust, 30.0);
    assert!(matches!(refused(&mut s, take_off()), Refusal::TooWindy { .. }));
    s.scenario.weather.gust = gust;

    // In the air.
    aloft(&mut s, "tobi", 10.0);
    assert_eq!(refused(&mut s, Order::Check { unit: unit() }), Refusal::NotLanded);
    assert_eq!(refused(&mut s, Order::Mode { unit: unit(), mode: Mode::Off }), Refusal::NotLanded);
    assert_eq!(refused(&mut s, Order::Service { unit: unit(), cargo: Vec::new() }), Refusal::NotAtBase);
    s.order(Order::Look { unit: unit(), yaw: 0.0, pitch: 0.4, fov: Some(0.3), pan: 0.0 }).expect("a camera");
    s.run(3.0);
    assert_eq!(refused(&mut s, Order::Mark { unit: unit(), mark: Mark::Hazard, at: Vec2::new(0.0, 0.9) }), Refusal::NothingInView);

    // Back on the ground.
    s.order(Order::Mode { unit: unit(), mode: Mode::Home }).expect("in the air");
    s.run(40.0);
    s.order(Order::Service { unit: unit(), cargo: Vec::new() }).expect("at the command post");
    assert_eq!(refused(&mut s, take_off()), Refusal::Busy);
    s.run(200.0 - s.time);
    assert_eq!(refused(&mut s, take_off()), Refusal::AirspaceClosed);
    s.order(Order::Finish).expect("allowed at any time");
    assert_eq!(refused(&mut s, take_off()), Refusal::Finished);
    assert!(matches!(s.units[0].craft, Craft::Air(_)) && count(&s, |f| matches!(f, Fact::Over { done: true })) == 1);
}

/// Whoever writes a mission is told what is wrong with it.
#[test]
fn a_mission_nobody_could_play_is_refused() {
    let try_out = |change: fn(&mut Scenario)| {
        let mut scenario = Scenario::read(&sites(), "field/start").expect("a scenario");
        change(&mut scenario);
        Sim::build(&sites(), scenario).err().map(|e| e.to_string()).unwrap_or_default()
    };
    assert_eq!(try_out(|_| {}), "");
    assert!(try_out(|s| s.units.clear()).contains("no vehicles"));
    assert!(try_out(|s| s.units[0].at = Vec2::splat(1e4)).contains("tsubame: [10000, 10000] is outside"));
    assert!(try_out(|s| s.base = Vec2::splat(-1e4)).contains("base"));
    assert!(try_out(|s| s.people[1].id = s.units[0].id.clone()).contains("tsubame: this name is used twice"));
    assert!(try_out(|s| s.people[0].building = Some("castle".into())).contains("no building castle"));
}
