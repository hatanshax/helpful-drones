//! A hosted mission is the same mission.

use hd_link::{Host, State};
use hd_sim::order::Order;
use hd_sim::{Refusal, Sim};
use std::path::Path;
use std::time::{Duration, Instant};

fn sites() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sites")
}

fn wait(what: &str, limit: f64, mut done: impl FnMut() -> bool) {
    let clock = Instant::now();
    while !done() {
        assert!(clock.elapsed().as_secs_f64() < limit, "{what} took too long");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn runs_against_the_clock_and_answers() {
    let mut host = Host::start(|| Sim::open(&sites(), "minase/quake"));
    wait("loading", 60.0, || host.state() != State::Loading);
    assert_eq!(host.state(), State::Running);

    host.order(Order::TakeOff { unit: "mogura".into(), height: 10.0 });
    host.order(Order::Check { unit: "tobi".into() });
    host.order(Order::TakeOff { unit: "tobi".into(), height: 12.0 });
    let mut refused = Vec::new();
    wait("a refusal", 5.0, || {
        refused.extend(host.refused());
        !refused.is_empty()
    });
    assert_eq!(refused[0].1, Refusal::NotFitted);

    host.set_speed(8.0);
    wait("climbing", 20.0, || host.board().is_some_and(|b| b.units[0].height > 11.0));
    assert!(host.facts(0).iter().any(|e| serde_json::to_string(e).unwrap().contains("took_off")));

    // Drawn time only moves forward, and smoothly.
    let mut before = host.frame(0.0).unwrap().time;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(8));
        let now = host.frame(0.008).unwrap().time;
        assert!(now >= before, "went back from {before} to {now}");
        before = now;
    }

    host.set_speed(0.0);
    std::thread::sleep(Duration::from_millis(50));
    let paused = host.with(|s| s.time).recv().unwrap();
    std::thread::sleep(Duration::from_millis(80));
    assert_eq!(paused, host.with(|s| s.time).recv().unwrap());
}

#[test]
fn reports_a_missing_site() {
    let host = Host::start(|| Sim::open(&sites(), "nowhere/nothing"));
    wait("failing", 5.0, || host.state() != State::Loading);
    assert!(matches!(host.state(), State::Failed(why) if why.contains("nothing.json")));
}
