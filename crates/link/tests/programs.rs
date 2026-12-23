//! What programs on the network get to do, as they would do it.

use hd_link::{Host, Source, State};
use hd_sim::Sim;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn sites() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sites")
}

struct Program(BufReader<TcpStream>);

impl Program {
    /// Calls a server that finds its missions at `source`.
    fn at(source: Source) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = listener.local_addr().expect("an address");
        std::thread::spawn(move || hd_link::serve(&listener, &source));
        Self(BufReader::new(TcpStream::connect(address).expect("it answers")))
    }

    fn ask(&mut self, what: &Value) -> Result<Value, String> {
        writeln!(self.0.get_ref(), "{what}").expect("sent");
        let mut line = String::new();
        self.0.read_line(&mut line).expect("answered");
        let mut answer: Value = serde_json::from_str(&line).expect("JSON");
        match answer["error"].take() {
            Value::String(why) => Err(why),
            _ => Ok(answer["ok"].take()),
        }
    }

    fn get(&mut self, what: Value) -> Value {
        self.ask(&what).unwrap_or_else(|why| panic!("{what}: {why}"))
    }
}

#[test]
fn a_program_flies_a_mission_of_its_own() {
    let mut p = Program::at(Source::Own(sites()));
    assert!(p.get(json!({ "do": "list" })).as_array().expect("missions").iter().any(|m| m["name"] == "minase/quake"));
    assert!(p.ask(&json!({ "do": "step" })).unwrap_err().contains("open"));
    assert!(p.ask(&json!({ "do": "open", "scenario": "minase/nothing" })).is_err());
    assert!(p.ask(&json!({ "do": "open", "scenario": "../sites/field" })).is_err());

    let opening = p.get(json!({ "do": "open", "scenario": "field/start", "seed": 5 }));
    assert_eq!(opening["board"]["units"][0]["id"], "tsubame");
    let step = p.get(json!({ "do": "step", "seconds": 12, "orders": [
        { "do": "check", "unit": "tsubame" }, { "do": "take_off", "unit": "tsubame", "height": 20 }, { "do": "take_off", "unit": "mogura" },
        { "do": "look", "unit": "tsubame", "yaw": 0, "pitch": -std::f64::consts::FRAC_PI_2 },
    ] }));
    assert_eq!((&step["answers"][1], &step["answers"][2]["why"]), (&Value::Null, &json!("not_fitted")));
    assert!((step["board"]["time"].as_f64().expect("time") - 12.0).abs() < 0.02);
    assert!(step["facts"].as_array().expect("facts").iter().any(|f| f["what"] == "took_off"));
    // The same facts are not told twice.
    let later = p.get(json!({ "do": "step" }));
    assert_eq!((later["facts"].as_array().map(Vec::len), &later["board"]["time"]), (Some(0), &step["board"]["time"]));

    let truth = p.get(json!({ "do": "truth" }));
    let height = truth["units"][0]["at"][2].as_f64().expect("height");
    assert!(truth["people"].as_array().is_some_and(|a| a.len() == 2) && height > 20.0, "{height}");
    // Straight down is the ground, about as far as it says it is high.
    let depth = p.get(json!({ "do": "depth", "unit": "tsubame", "width": 9, "height": 7, "fov": 0.5 }));
    let middle = depth["distance"][31].as_f64().expect("the ground");
    let says = later["board"]["units"][0]["height"].as_f64().expect("height");
    assert!((middle - says).abs() < 1.0, "{middle} and {says}");
    let seen = p.get(json!({ "do": "chart", "layer": "seen" }));
    let known = seen["values"].as_array().expect("cells").iter().filter(|v| !v.is_null()).count();
    assert!((100..seen["nx"].as_u64().unwrap_or(0) as usize * 70).contains(&known), "{known}");
    // What it is advised to do it can order as it stands.
    let advice = p.get(json!({ "do": "advice" }))[0].take();
    assert!(advice["step"].is_string() && advice["orders"].as_array().is_some_and(|a| !a.is_empty()), "{advice}");
    let done = p.get(json!({ "do": "step", "orders": advice["orders"] }));
    assert!(done["answers"].as_array().is_some_and(|a| a.iter().all(Value::is_null)), "{advice} {}", done["answers"]);

    // With somebody else at the controls the mission goes on by itself.
    p.get(json!({ "do": "coach", "on": true }));
    let end = p.get(json!({ "do": "step", "seconds": 900 }));
    assert!(end["board"]["over"] == true && end["board"]["score"]["total"].as_f64() > Some(90.0), "{}", end["board"]["score"]);
}

#[test]
fn a_mission_can_be_rewritten() {
    let mut p = Program::at(Source::Own(sites()));
    let mut s = p.get(json!({ "do": "scenario", "name": "field/start" }));
    s["people"][0]["at"] = json!([-60.0, 60.0]);
    s["falls"] = json!({});
    s["people"].as_array_mut().expect("people").truncate(1);
    p.get(json!({ "do": "open", "scenario": s }));
    let truth = p.get(json!({ "do": "truth" }));
    assert_eq!((&truth["people"][0]["at"][0], truth["people"].as_array().map(Vec::len)), (&json!(-60.0), Some(1)));
    s["site"] = json!("../sites/field");
    assert!(p.ask(&json!({ "do": "open", "scenario": s })).is_err());
}

#[test]
fn a_stand_in_goes_where_the_real_one_is() {
    let mut p = Program::at(Source::Own(sites()));
    p.get(json!({ "do": "open", "scenario": "minase/quake" }));
    for k in 0..40 {
        let x = 70.0 + 0.8 * k as f64;
        let real = json!({ "at": [x, 15.0, 40.0], "velocity": [4.0, 0.0, 0.0], "heading": 90, "pitch": -0.1, "running": true, "charge": 0.6 });
        p.get(json!({ "do": "mirror", "unit": "tobi", "real": real }));
        p.get(json!({ "do": "step", "seconds": 0.2 }));
    }
    let step = p.get(json!({ "do": "step", "orders": [{ "do": "hold", "unit": "tobi" }] }));
    let (u, at) = (&step["board"]["units"][0], |k: usize| step["board"]["units"][0]["at"][k].as_f64().unwrap_or(0.0));
    assert!((at(0) - 102.0).abs() < 0.3 && (at(2) - 40.0).abs() < 0.3, "{}", u["at"]);
    assert!((u["heading"].as_f64().unwrap_or(0.0) - 90.0).abs() < 2.0 && u["charge"].as_f64() < Some(0.601) && u["remote"] == true, "{u}");
    assert_eq!(step["answers"][0]["why"], "remote");
}

/// A firmware so simple that it only holds its height: enough to check the exchange, the axes and the order of the motors.
#[test]
fn an_autopilot_outside_flies_it() {
    let mut p = Program::at(Source::Own(sites()));
    p.get(json!({ "do": "open", "scenario": "minase/quake" }));
    let port = UdpSocket::bind("127.0.0.1:0").and_then(|s| s.local_addr()).expect("a free port").port();
    p.get(json!({ "do": "ardupilot", "unit": "tobi", "port": port }));
    let firmware = std::thread::spawn(move || {
        let me = UdpSocket::bind("127.0.0.1:0").expect("a socket");
        me.set_read_timeout(Some(Duration::from_secs(20))).expect("set");
        me.connect(("127.0.0.1", port)).expect("connected");
        let mut heard = Vec::new();
        let (mut rolls, mut start, mut hover) = (0.0_f64, None, 0.62);
        for count in 0..4000_u32 {
            let state: Value = heard.pop().unwrap_or(Value::Null);
            let number = |v: &Value| v.as_f64().unwrap_or(0.0);
            let (down, sink) = (number(&state["position"][2]), number(&state["velocity"][2]));
            // The first call goes out before anything is known.
            let ground = if count == 0 { down } else { *start.get_or_insert(down) };
            // Five metres up; leaning is put right by the three motors on either side, turning is left alone.
            let short = (down - (ground - 5.0)).clamp(-3.0, 3.0);
            hover += 2e-5 * (short + sink);
            let lift = hover + 0.08 * short + 0.08 * sink.clamp(-3.0, 3.0);
            let [w, x, y, z] = [0, 1, 2, 3].map(|i| number(&state["quaternion"][i]));
            let (roll, pitch) = ((2.0 * (w * x + y * z)).atan2(1.0 - 2.0 * (x * x + y * y)), (2.0 * (w * y - z * x)).clamp(-1.0, 1.0).asin());
            rolls = rolls.max(roll.abs()).max(pitch.abs());
            let right = 0.10 * roll + 0.05 * number(&state["imu"]["gyro"][0]);
            let nose = 0.10 * pitch + 0.05 * number(&state["imu"]["gyro"][1]);
            // Motors as ArduPilot numbers them, by their angle clockwise from the nose: more thrust on a side lifts it.
            let motors = [90.0_f64, -90.0, -30.0, 150.0, 30.0, -150.0].map(|a| lift + right * a.to_radians().sin() - nose * a.to_radians().cos());
            let mut call = [18458_u16, 400].iter().flat_map(|w| w.to_le_bytes()).chain(count.to_le_bytes()).collect::<Vec<u8>>();
            call.extend((0..16).flat_map(|i| motors.get(i).map_or(0_u16, |m| (1000.0 + 1000.0 * m.clamp(0.0, 1.0)) as u16).to_le_bytes()));
            me.send(&call).expect("sent");
            let mut answer = [0_u8; 2048];
            let n = me.recv(&mut answer).expect("sensors");
            assert!(answer[0] == b'\n' && answer[n - 1] == b'\n');
            heard.push(serde_json::from_slice(&answer[..n]).expect("JSON"));
        }
        rolls
    });
    // It goes no faster than the firmware does.
    while !firmware.is_finished() {
        p.get(json!({ "do": "step", "seconds": 0.05 }));
    }
    let lean = firmware.join().expect("it kept flying");
    let u = &p.get(json!({ "do": "step" }))["board"]["units"][0];
    let climbed = u["height"].as_f64().expect("height");
    assert!((climbed - 5.0).abs() < 1.0 && lean < 0.25, "{climbed} m up, leaning {lean}");
}

#[test]
fn a_program_joins_the_mission_somebody_sits_at() {
    let host = Host::start(|| Sim::open(&sites(), "field/start"));
    let now = Arc::new(Mutex::new(None));
    let mut p = Program::at(Source::Shared(now.clone()));
    assert!(p.ask(&json!({ "do": "step" })).unwrap_err().contains("no mission"));
    *now.lock().expect("whole") = Some(host.line());
    while host.state() == State::Loading {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(p.ask(&json!({ "do": "open", "scenario": "minase/quake" })).is_err());
    host.set_speed(8.0);
    let step = p.get(json!({ "do": "step", "seconds": 4, "orders": [{ "do": "check", "unit": "tsubame" }] }));
    assert!(step["board"]["time"].as_f64() > Some(3.9) && step["board"]["units"][0]["checked"] == true);
    // What a program had in its hands when it left stays in the air by itself.
    let mut leaver = Program::at(Source::Shared(now));
    leaver.get(json!({ "do": "mirror", "unit": "tsubame", "real": { "at": [-63, 16, 15], "heading": 0, "running": true } }));
    assert_eq!(leaver.get(json!({ "do": "step", "seconds": 1 }))["board"]["units"][0]["remote"], true);
    drop(leaver);
    std::thread::sleep(Duration::from_secs(1));
    let left = &p.get(json!({ "do": "step" }))["board"]["units"][0];
    assert!(left["remote"] == false && left["mode"] == "hold" && left["flying"] == true, "{left}");
    assert!(left["at"][2].as_f64().is_some_and(|z| (z - 15.0).abs() < 0.5), "{}", left["at"]);
    drop(host);
    assert!(p.ask(&json!({ "do": "step" })).unwrap_err().contains("closed"));
}
