//! One plan per scenario.

use crate::duty::Duty;
use crate::steps::*;
use hd_sim::order::Order;
use hd_sim::people::Tag;
use hd_sim::unit::Item;
use hd_sim::vehicle::Mode;

pub fn plan(scenario: &str) -> Option<(Duty, Vec<Lane>)> {
    match scenario {
        "minase/quake" => Some(quake()),
        _ => None,
    }
}

fn chain(parts: Vec<Vec<Step>>) -> Lane {
    Lane::new(parts.into_iter().flatten().collect())
}

/// Look from the air first, listen on the ground, and let crews follow the ground that has been seen.
fn quake() -> (Duty, Vec<Lane>) {
    let duty = Duty::new(
        &["yuna", "haruko", "kenji"],
        &[("haruko", Tag::Delayed), ("kenji", Tag::Delayed), ("yuna", Tag::Immediate), ("naoki", Tag::Minor), ("fumi", Tag::Delayed)],
        true,
    );
    let air = chain(vec![
        launch("tobi", 38.0),
        vec![
            // Streets and houses of Nakamachi, looking steeply down.
            look("tobi", 0.0, -68.0, 55.0),
            go("tobi", &[(58.0, 6.0, 38.0), (57.0, -24.0, 38.0), (-30.0, -28.0, 38.0), (-52.0, -40.0, 38.0), (-52.0, -74.0, 38.0), (56.0, -74.0, 38.0), (56.0, -52.0, 38.0), (0.0, -52.0, 38.0)], 7.0),
            // The man on the roof.
            look("tobi", 0.0, -40.0, 40.0),
            go_facing("tobi", (-9.0, -26.0, 20.0), 6.0, 180.0),
            speaker("tobi", true),
            met("kenji", 30.0),
            // The woman lying beside the collapsed house: zoom in rather than fly low.
            go_facing("tobi", (25.0, -92.0, 24.0), 6.0, 0.0),
            look("tobi", 0.0, -48.0, 9.0),
            met("yuna", 40.0),
            speaker("tobi", false),
            // Along the hillfoot road to the slide.
            look("tobi", 0.0, -60.0, 55.0),
            go("tobi", &[(112.0, -20.0, 40.0), (115.0, 40.0, 40.0), (112.0, 62.0, 34.0)], 8.0),
            go_facing("tobi", (112.0, 54.0, 24.0), 5.0, 0.0),
            look("tobi", 0.0, -42.0, 35.0),
            speaker("tobi", true),
            met("naoki", 40.0),
            wait(8.0),
            // Medicine across the river.
            look("tobi", 0.0, -45.0, 55.0),
            go("tobi", &[(0.0, 80.0, 45.0), (-170.0, 82.0, 45.0)], 11.0),
            go_facing("tobi", (-178.0, 82.0, 22.0), 5.0, 285.0),
            met("fumi", 40.0),
            wait(6.0),
            go_facing("tobi", (-187.4, 85.0, 14.0), 2.0, 285.0),
            drop("tobi", Item::Medicine),
            until(40.0, |b| b.people.iter().any(|p| p.id == "fumi" && !p.kit.is_empty())),
            mode("tobi", Mode::Home),
            until(120.0, |b| unit(b, "tobi").is_some_and(|u| !u.flying)),
        ],
    ]);
    let ground = Lane::new(vec![
        give(Order::Check { unit: "mogura".into() }),
        look("mogura", 0.0, 0.0, 60.0),
        go("mogura", &[(58.0, 14.0, 0.0), (57.0, -26.0, 0.0), (45.0, -27.5, 0.0), (32.0, -28.0, 0.0), (30.2, -33.0, 0.0)], 1.3),
        // Everything still, to hear.
        give(Order::Quiet { seconds: 25.0 }),
        wait(14.0),
        speaker("mogura", true),
        go("mogura", &[(29.9, -37.5, 0.0), (29.9, -42.0, 0.0)], 0.5),
        look("mogura", 60.0, 0.0, 60.0),
        met("haruko", 60.0),
        wait(12.0),
    ]);
    (duty, vec![air, ground])
}
