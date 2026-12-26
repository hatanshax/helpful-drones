//! What the control station keeps for an operator who has only two eyes and two hands.

mod shared;

use std::sync::Arc;

use hd_sim::log::{Fact, Mark};
use hd_sim::order::{Order, Stop};
use hd_sim::people::Stage;
use hd_sim::physics::{Fixed, Hull, Pose, Quat, Vec2, Vec3};
use hd_sim::scenario::{Event, Posture, Scenario};
use hd_sim::twin::{PERCH, bearings, beside};
use hd_sim::unit::Model;
use hd_sim::view::{Board, ClueView};
use hd_sim::{Sim, Surface, layer};
use shared::{open, place, sites, who};

fn quake() -> Sim {
    Sim::open(&sites(), "minase/quake").expect("scenario loads")
}

/// The aircraft over somebody and on, while nobody looks at its picture.
fn passes(s: &mut Sim, at: Vec3) {
    let unit = || "tobi".to_string();
    let over = |dx: f64| Stop { x: at.x + dx, y: at.y, z: Some(38.0), speed: Some(8.0), heading: None, pause: 0.0 };
    s.order(Order::Check { unit: unit() }).expect("ready");
    s.order(Order::Look { unit: unit(), yaw: 0.0, pitch: -1.15, fov: Some(0.96), pan: 0.0 }).expect("a camera");
    s.order(Order::Go { unit: unit(), route: vec![over(-60.0), over(90.0)], over: false }).expect("cleared");
}

#[test]
fn what_showed_in_passing_is_kept_until_it_is_dealt_with() {
    let mut s = quake();
    let at = s.people[who(&s, "yuna")].at;
    passes(&mut s, at);
    s.run(75.0);
    let b = Board::of(&s);
    assert!(!b.units[0].sightings.iter().any(|v| (v.at - at).length() < 5.0), "still in the picture");
    let clue = b.clues.iter().find(|c| (c.at - at).length() < 3.0).expect("a clue is left");
    println!("seen {:.0} s ago with {:.0} %", b.time - clue.time, clue.confidence * 100.0);
    assert!(clue.confidence > 0.6 && clue.unit == "tobi" && !clue.heard);

    s.order(Order::Pin { mark: Mark::Person, at: clue.at }).expect("a place");
    s.run(0.5);
    assert_eq!(s.people[who(&s, "yuna")].stage, Stage::Located);
    assert!(!Board::of(&s).clues.iter().any(|c| c.id == clue.id), "nothing left to look into");
}

/// Laundry beside somebody who has been found looks like a second person for a moment; the first one does not confirm it.
#[test]
fn whoever_has_been_found_vouches_for_nobody_else() {
    let mut s = quake();
    let yuna = s.people[who(&s, "yuna")].at;
    let unit = || "tobi".to_string();
    s.order(Order::Pin { mark: Mark::Person, at: yuna }).expect("a place");
    s.order(Order::Check { unit: unit() }).expect("ready");
    s.order(Order::Go { unit: unit(), route: vec![Stop { x: yuna.x - 8.0, y: yuna.y, z: Some(26.0), speed: Some(9.0), heading: Some(90.0), pause: 0.0 }], over: false })
        .expect("cleared");
    s.order(Order::Look { unit: unit(), yaw: 0.0, pitch: -1.2, fov: Some(0.3), pan: 0.0 }).expect("a camera");
    s.order(Order::Track { unit: unit(), at: Some(yuna) }).expect("a camera");
    s.run(40.0);
    let (mut shapes, mut best) = (Vec::new(), 0.0_f64);
    while s.time < 460.0 {
        s.run(0.2);
        let b = Board::of(&s);
        shapes.extend(b.units[0].sightings.iter().filter(|v| v.person.is_none() && (v.at - yuna).length() < 4.0).map(|v| (v.at.x * 10.0) as i64));
        best = b.clues.iter().filter(|c| (c.at - yuna).length() < 8.0).map(|c| c.confidence).fold(best, f64::max);
    }
    shapes.dedup();
    println!("{} such shapes, taken for somebody with {:.0} % at most", shapes.len(), best * 100.0);
    assert!(shapes.len() > 1 && best < 0.6);

    for side in [-1.5, 0.0, 1.5] {
        s.order(Order::Pin { mark: Mark::Person, at: yuna + Vec3::new(side, 1.0, 0.0) }).expect("a place");
    }
    assert_eq!(s.reports.len(), 1, "the same person again");
    assert!((s.reports[0].at - yuna).length() < 0.1);
}

/// A vehicle knows where the people in its picture are only as well as it knows its own place.
#[test]
fn a_sighting_is_as_far_off_as_the_vehicle() {
    let mut s = open("field/start", |_| {});
    let who = s.people[0].at;
    s.order(Order::Check { unit: "mogura".into() }).expect("ready");
    s.run(8.0);
    let from = who.truncate() + Vec2::new(-6.0, 0.0);
    let ground = s.footing(from);
    place(&mut s, 1, from.extend(ground + 0.12), Quat::IDENTITY);
    s.order(Order::Track { unit: "mogura".into(), at: Some(who) }).expect("a camera");
    s.run(4.0);
    let (u, b) = (&s.units[1], Board::of(&s));
    let off = u.nav.pos - u.frame(&s.world).p;
    let shown = b.units[1].sightings.iter().find(|v| v.person == Some(0)).expect("in the picture").at;
    println!("{off:.3} m off, and they {:.3} m", shown - who);
    assert!(off.length() > 0.01 && (shown - who - off).length() < 0.1);
}

/// A mark made by hand is moved to where a camera shows somebody for certain, once: two vehicles do not agree to the last
/// metre, and the mark does not go back and forth between them.
#[test]
fn a_camera_corrects_a_mark_made_by_hand() {
    let mut s = open("field/start", |_| {});
    let who = s.people[0].at;
    let ground = s.footing(who.truncate() - Vec2::X * 6.0);
    place(&mut s, 1, (who.truncate() - Vec2::X * 6.0).extend(ground + 0.12), Quat::IDENTITY);
    let mark = who + Vec3::new(1.5, 2.0, 0.0);
    s.order(Order::Pin { mark: Mark::Person, at: mark }).expect("a place");
    let placed = |s: &Sim| Board::of(s).people[0].at;
    assert_eq!(placed(&s), mark);
    s.order(Order::Check { unit: "mogura".into() }).expect("ready");
    s.run(8.0);
    s.order(Order::Track { unit: "mogura".into(), at: Some(mark) }).expect("a camera");
    s.run(4.0);
    let (at, off) = (placed(&s), s.units[1].nav.pos - s.units[1].frame(&s.world).p);
    println!("{:.2} m off, the vehicle {:.2} m", (at - who).length(), off.length());
    assert!((at - who).length() < 2.0 && s.reports.len() == 1);
    s.units[1].gnss.error += Vec3::X * 3.0;
    s.run(0.4);
    assert_eq!(placed(&s), at);
}

/// Struck off by mistake, somebody in the stream is put back where the map had them, and they are nobody else although they have
/// drifted on.
#[test]
fn somebody_who_has_drifted_on_is_known_again() {
    let mut s = open("minase/flood", |_| {});
    let ryo = who(&s, "ryo");
    s.people[ryo].posture = Posture::Floating;
    let pin = |at: Vec3| Order::Pin { mark: Mark::Person, at };
    let was = s.people[ryo].at;
    s.order(pin(was)).expect("a place");
    s.order(Order::Unmark { report: 0 }).expect("a mark");
    while (s.people[ryo].at - was).length() < 8.0 && s.time < 60.0 {
        s.run(1.0);
    }
    s.order(pin(was)).expect("a place");
    println!("{:.1} m farther on after {:.0} s: {:?}", (s.people[ryo].at - was).length(), s.time, s.reports.iter().map(|r| (r.person, r.gone)).collect::<Vec<_>>());
    assert!((s.people[ryo].at - was).length() >= 8.0);
    assert_eq!(s.reports.last().map(|r| (r.person, r.gone)), Some((Some(ryo), false)));
}

/// Over the flood, where Kota on the roof of his truck behind a block of flats has just shown for a moment; the camera has turned
/// away again.
fn glimpse() -> (Sim, Vec3) {
    let mut s = Sim::open(&sites(), "minase/flood").expect("scenario loads");
    let kota = s.people[who(&s, "kota")].at;
    s.order(Order::Check { unit: "tobi".into() }).expect("ready");
    s.order(over(&s, kota + Vec3::new(-11.0, 16.0, 26.0))).expect("cleared");
    s.order(Order::Track { unit: "tobi".into(), at: Some(kota) }).expect("a camera");
    while clue(&s, kota).is_none() {
        assert!(s.time < 90.0, "never showed");
        s.run(0.2);
    }
    s.order(Order::Track { unit: "tobi".into(), at: None }).expect("a camera");
    s.order(Order::Look { unit: "tobi".into(), yaw: 3.0, pitch: -0.3, fov: Some(0.3), pan: 0.0 }).expect("a camera");
    (s, kota)
}

fn over(s: &Sim, p: Vec3) -> Order {
    let stop = Stop { x: p.x, y: p.y, z: Some(p.z - s.units[0].home.z), speed: Some(9.0), heading: None, pause: 0.0 };
    Order::Go { unit: "tobi".into(), route: vec![stop], over: false }
}

/// Where an aircraft looks at a place from a given side.
fn perch(at: Vec3, way: Vec2) -> Vec3 {
    at + (way * PERCH[0]).extend(PERCH[1])
}

fn clue(s: &Sim, at: Vec3) -> Option<ClueView> {
    Board::of(s).clues.into_iter().find(|c| (c.at - at).length() < 3.0)
}

/// From over the flats nobody shows, and that says nothing about who is behind them.
#[test]
fn a_house_in_the_way_rules_nobody_out() {
    let (mut s, kota) = glimpse();
    let blind: Vec<f64> = bearings(s.twin.hidden(kota)).collect();
    println!("blind sides {blind:?}");
    assert!(blind.contains(&180.0) && !blind.contains(&0.0) && s.twin.hidden(s.people[who(&s, "goro")].at) == 0);
    assert!(s.twin.overlooks(perch(kota, beside(Vec2::NEG_Y, &blind)), kota));

    s.order(over(&s, perch(kota, Vec2::NEG_Y))).expect("cleared");
    s.run(25.0);
    s.order(Order::Track { unit: "tobi".into(), at: Some(kota) }).expect("a camera");
    s.run(30.0);
    let c = clue(&s, kota).expect("still to be looked into");
    println!("{:.0} % sure, last shown {:.0} s ago", c.confidence * 100.0, s.time - c.time);
    assert!(s.time - c.time > 45.0 && c.hidden.contains(&180.0));
}

/// Nor does what no map shows, here an awning: whoever has looked from one side in vain tries the next.
#[test]
fn something_in_the_way_sends_the_aircraft_round() {
    let (mut s, kota) = glimpse();
    let hull = Arc::new(Hull::cuboid(Vec3::new(3.0, 5.0, 0.05)));
    s.world.fix(Fixed { hull, pose: Pose::at(kota + Vec3::new(4.6, 0.0, 6.0)), material: Surface::Wood.material(), layer: layer::SCENERY, tag: 0 });
    let (mut side, mut tried) = (Vec2::X, 0);
    loop {
        s.order(over(&s, perch(kota, side))).expect("cleared");
        s.run(15.0);
        let hidden = clue(&s, kota).expect("a clue").hidden;
        assert!(tried > 0 || !hidden.contains(&90.0), "on the map");
        s.order(Order::Track { unit: "tobi".into(), at: Some(kota) }).expect("a camera");
        s.run(5.0);
        let c = clue(&s, kota).expect("still to be looked into");
        println!("{:.0} % sure, hidden from {:?}", c.confidence * 100.0, c.hidden);
        if c.confidence > 0.6 {
            break;
        }
        tried += 1;
        assert!(tried < 4 && c.hidden.contains(&90.0));
        side = beside(side, &c.hidden);
        s.order(Order::Track { unit: "tobi".into(), at: None }).expect("a camera");
    }
    assert!(tried > 0, "nothing in the way");
}

/// Whoever is found too late for the helicopter is fetched all the same.
#[test]
fn a_helicopter_comes_back_for_somebody_found_later() {
    let mut s = quake();
    s.run(1000.0);
    let fumi = who(&s, "fumi");
    assert!(s.visitor.is_none() && s.people[fumi].stage < Stage::Located);
    s.order(Order::Pin { mark: Mark::Person, at: s.people[fumi].at }).expect("a place");
    s.run(1.0);
    let due = Board::of(&s).helicopter.expect("on its way");
    println!("back in {due:.0} s");
    s.run(due + 100.0);
    assert_eq!(s.people[fumi].stage, Stage::Safe);
}

/// Somebody in the flood who has lost consciousness can no longer climb into a boat, and no crew can walk to them.
#[test]
fn a_helicopter_fetches_whoever_is_too_weak_for_the_boat() {
    let sites = sites();
    for planned in [true, false] {
        let mut scenario = Scenario::read(&sites, "minase/flood").expect("a scenario");
        scenario.events.retain(|e| planned && matches!(e, Event::Helicopter { .. }));
        for e in &mut scenario.events {
            if let Event::Helicopter { at, .. } = e {
                *at = 420.0;
            }
        }
        let mut s = Sim::build(&sites, scenario).expect("a site");
        let (ryo, sayuri) = (who(&s, "ryo"), who(&s, "sayuri"));
        s.run(10.0);
        for i in [ryo, sayuri] {
            s.order(Order::Pin { mark: Mark::Person, at: s.people[i].at }).expect("a place");
        }
        s.run(1.0);
        assert!(s.people[ryo].stage == Stage::Located && Board::of(&s).helicopter.is_none(), "a boat can still take him");
        s.people[ryo].vitality = 0.3;
        s.people[ryo].advance(Stage::Contacted, s.time);
        s.run(3.0);
        let b = Board::of(&s);
        let due = b.helicopter.expect("on its way");
        assert!(b.people.iter().find(|p| p.id == "ryo").expect("on the board").air);
        s.run(due + 100.0);
        println!("planned {planned}: due in {due:.0} s, {:?} at {:.0} s", s.people[ryo].stage, s.time);
        assert_eq!(s.people[ryo].stage, Stage::Safe);
        assert_eq!(s.log.count(|f| matches!(f, Fact::Faded { person } if person == "ryo")), 1);
        // The scenario's own helicopter still comes for whom it was meant.
        s.run(300.0);
        assert_eq!(s.people[sayuri].stage == Stage::Safe, planned);
    }
}

/// Where neither a crew nor a boat gets to somebody the helicopter comes, though not at once; and never for whoever has a roof
/// above them.
#[test]
fn a_helicopter_fetches_whoever_is_cut_off() {
    for (name, id, boat, comes) in
        [("minase/flood", "kota", true, false), ("minase/flood", "kota", false, true), ("minase/fire", "daiki", false, false), ("field/start", "shota", false, false)]
    {
        let mut s = open(name, |s| {
            s.events.clear();
            s.units.retain(|u| boat || u.model != Model::Boat);
        });
        let i = who(&s, id);
        s.order(Order::Pin { mark: Mark::Person, at: s.people[i].at }).expect("a place");
        if id == "shota" {
            // Under a low roof that has come down, and out of reach for the crews.
            s.order(Order::Pin { mark: Mark::Hazard, at: s.people[i].at }).expect("a place");
        }
        s.people[i].advance(Stage::Contacted, s.time);
        s.run(60.0);
        assert!(!s.people[i].open && s.visitor.is_none(), "a way may still turn up");
        s.run(60.0);
        let due = Board::of(&s).helicopter;
        println!("{id}, boat {boat}: cut off since {:?}, helicopter in {due:?} s", s.people[i].cut);
        assert_eq!(due.is_some(), comes);
        s.run(due.map_or(0.0, |t| t + 100.0));
        assert_eq!(s.people[i].stage == Stage::Safe, comes);
    }
}

/// On the way out on foot somebody passes out. They lie where they are then, for a crew to fetch.
#[test]
fn whoever_collapses_on_the_way_is_fetched() {
    let mut s = open("field/start", |s| {
        s.people.retain(|p| p.id == "mika");
        let mika = &mut s.people[0];
        (mika.walks, mika.pinned, mika.posture) = (true, 0.0, Posture::Standing);
    });
    s.twin.reveal(s.people[0].at.truncate(), 200.0, 0.0);
    s.order(Order::Pin { mark: Mark::Person, at: s.people[0].at }).expect("a place");
    s.people[0].advance(Stage::Contacted, s.time);
    s.people[0].told = s.people[0].spec.story.len();
    s.run(20.0);
    let set_out = s.people[0].at;
    assert_eq!((s.people[0].stage, s.people[0].posture), (Stage::Extracting, Posture::Walking));
    // Little by little, as it happens.
    (s.people[0].vitality, s.people[0].spec.decline) = (0.351, 0.06);
    s.run(6.0);
    let b = Board::of(&s);
    println!("lies {:.1} m from where they were, open {}", (b.people[0].at - set_out).length(), b.people[0].open);
    assert_eq!((s.people[0].stage, s.people[0].posture), (Stage::Contacted, Posture::Lying), "vitality {:.3}", s.people[0].vitality);
    assert!((b.people[0].at - s.people[0].at).length() < 0.1 && b.people[0].open);
    s.order(Order::Send { crew: "alpha".into(), report: b.people[0].report.expect("on the map") }).expect("a way");
    s.run(200.0);
    assert_eq!(s.people[0].stage, Stage::Safe);
}

/// A crewed helicopter has the air to itself. Whoever stays up beside it hears about it once, and pays for it.
#[test]
fn nobody_flies_beside_a_helicopter() {
    let sites = sites();
    let mut scenario = Scenario::read(&sites, "minase/flood").expect("a scenario");
    for e in &mut scenario.events {
        if let Event::Helicopter { at, warning, .. } = e {
            (*at, *warning) = (30.0, 20.0);
        }
    }
    let mut s = Sim::build(&sites, scenario).expect("a site");
    let conflicts = |s: &Sim| s.log.count(|f| matches!(f, Fact::Conflict { .. }));
    s.order(Order::Pin { mark: Mark::Person, at: s.people[who(&s, "sayuri")].at }).expect("a place");
    s.order(Order::Check { unit: "tobi".into() }).expect("ready");
    s.order(Order::TakeOff { unit: "tobi".into(), height: 20.0 }).expect("cleared");
    s.run(25.0);
    assert!(Board::of(&s).helicopter.is_some_and(|t| t > 0.0) && conflicts(&s) == 0, "announced, not here yet");
    s.run(80.0);
    assert_eq!(conflicts(&s), 1);
    let losses = s.score().losses;
    assert!(losses.iter().any(|l| (l.what, l.count, l.points) == ("conflict", 1, 7.0)), "{losses:?}");
}

/// Two spots in one quarter of the town, the smaller one easily forgotten: both are named.
#[test]
fn every_spot_that_was_missed_is_named() {
    let mut s = Sim::open(&sites(), "minase/flood").expect("scenario loads");
    let town = s.scenario.sectors.iter().position(|k| k.name.en == "Nakamachi").expect("a sector");
    let gaps = |s: &mut Sim| {
        s.run(1.5);
        Board::of(s).sectors[town].gaps.clone()
    };
    s.twin.reveal(Vec2::new(30.0, -30.0), 400.0, 0.0);
    assert!(gaps(&mut s).is_empty());
    let missed = [(Vec2::new(105.0, -15.0), 10.0), (Vec2::new(80.0, -54.0), 4.0)];
    for (at, r) in missed {
        let cells = s.twin.inside(&[Vec2::new(-r, -r), Vec2::new(r, -r), Vec2::new(r, r), Vec2::new(-r, r)].map(|d| at + d));
        s.twin.doubt(&cells);
    }
    let found = gaps(&mut s);
    println!("{found:?}");
    assert!(found.len() == 2 && found.iter().zip(missed).all(|(p, (at, r))| (*p - at).length() < 1.5 * r));
}

/// A robot that hears, but whose picture does not get through the walls, goes on to the next place after a while: it does not stand
/// there for ever, busy with looking round.
#[test]
fn a_dark_picture_does_not_hold_a_robot() {
    let mut s = open("minase/fire", |s| s.blaze = None);
    let hall = s.scenario.sectors.iter().position(|k| k.inside).expect("a hall");
    s.units[1].nozzle = None;
    s.run(1.5);
    let first = Board::of(&s).sectors[hall].gaps.first().copied().expect("somewhere to look");
    let floor = s.footing(first);
    s.base = first.extend(floor) + Vec3::new(627.0, 0.0, 6.0);
    s.run(3.0);
    // Put it where it should look from, until that place is also the best place to look from there.
    let mut at = first;
    let mut gap = None;
    for _ in 0..4 {
        place(&mut s, 1, at.extend(floor + 0.12), Quat::IDENTITY);
        s.run(1.0);
        let here = s.units[1].nav.pos.truncate();
        let now = Board::of(&s).sectors[hall].gaps.first().copied().expect("still somewhere to look");
        if (now - here).length() < 0.2 {
            gap = Some(now);
            break;
        }
        at = now;
    }
    let before = gap.expect("a place to look from");
    assert!(s.units[1].link.video < 0.03 && s.units[1].link.control > 0.05, "no picture, still heard");
    s.run(20.0);
    let after = Board::of(&s).sectors[hall].gaps.first().copied();
    println!("from {before:.1?} on to {after:.1?}");
    assert!(after.is_none_or(|at| (at - before).length() > 1.0), "it stays for ever where it stood");
}

/// Whoever has been brought in sits well away from where an aircraft lands, and does not walk past there from the boat either.
#[test]
fn nobody_is_seated_beside_an_aircraft() {
    for name in ["minase/quake", "minase/flood", "minase/fire", "field/start", "rtf/joint"] {
        let plan = Scenario::read(&sites(), name).expect("a mission");
        let seats: Vec<Vec2> = (0..plan.people.len()).map(|n| plan.seat(n).0).collect();
        let ways = plan.landings.iter().filter(|l| l.distance(seats[0]) < 60.0).flat_map(|l| (0..=20).map(|k| l.lerp(seats[0], k as f64 / 20.0)));
        let ways: Vec<Vec2> = ways.collect();
        for u in plan.units.iter().filter(|u| u.model.flies()) {
            let nearest = |of: &[Vec2]| of.iter().map(|p| p.distance(u.at)).fold(f64::INFINITY, f64::min);
            println!("{name}: {} stands {:.1} m from the seats, {:.1} m from the way there", u.id, nearest(&seats), nearest(&ways));
            assert!(nearest(&seats) > 8.0 && nearest(&ways) > 6.0);
        }
    }
}

/// Whoever is on the map is given room by whatever passes on its way to somewhere else: by a boat in the water; on a roof by
/// an aircraft, whose downwash reaches 3 m to the side and 7 m down, and a gust may take some height.
#[test]
fn ways_keep_clear_of_people() {
    for (unit, id, from, to, room) in
        [("kawauso", "ryo", Vec2::new(-57.0, -74.0), Vec2::new(-51.0, -53.0), 3.0), ("tobi", "sayuri", Vec2::new(70.0, -28.0), Vec2::new(88.0, -76.0), 9.0)]
    {
        let passes = |known: bool| {
            let mut s = open("minase/flood", |scenario| {
                let spec = scenario.units.iter_mut().find(|u| u.id == unit).expect("there");
                if unit == "kawauso" {
                    (spec.at, spec.yaw) = (from, 90.0);
                }
            });
            let (k, i) = (s.unit(unit).expect("there"), who(&s, id));
            let at = s.people[i].at;
            if known {
                s.order(Order::Pin { mark: Mark::Person, at }).expect("a place");
            }
            s.order(Order::Check { unit: unit.into() }).expect("ready");
            if unit == "tobi" {
                let z = Some(26.0 - s.units[k].nav.pos.z);
                s.order(Order::Go { unit: unit.into(), route: vec![Stop { x: from.x, y: from.y, z, speed: None, heading: None, pause: 0.0 }], over: false }).expect("cleared");
                s.run(40.0);
            }
            s.order(Order::Reach { unit: unit.into(), x: to.x, y: to.y, z: Some(4.0), speed: Some(3.2), near: None }).expect("a way");
            let mut nearest = f64::INFINITY;
            for _ in 0..400 {
                s.run(0.1);
                let off = s.units[k].frame(&s.world).p - at;
                let beside = off.truncate().length();
                nearest = nearest.min(if unit == "kawauso" {
                    beside
                } else if beside < 3.0 {
                    off.z
                } else {
                    f64::INFINITY
                });
            }
            let left = (s.units[k].nav.pos.truncate() - to).length();
            let harmed = s.log.count(|f| matches!(f, Fact::Bumped { .. } | Fact::Downwash { .. }));
            println!("{unit} past {id}, {}: {nearest:.1} m off, harmed {harmed} times, {left:.1} m to go", if known { "on the map" } else { "unknown" });
            assert!(left < 3.0);
            (nearest, harmed)
        };
        assert!(passes(false).0 < room, "or this shows nothing");
        let (nearest, harmed) = passes(true);
        assert!(nearest > room && harmed == 0);
    }
}
