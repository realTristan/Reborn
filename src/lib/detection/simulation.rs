// Simulated players and macros, to check that the limits
// in timing.rs find macros without accusing real people
use super::finding::{Finding, Severity};
use super::input::{Device, Press};
use super::macros::MacroDetector;
use std::f64::consts::TAU;
use std::time::Duration;

// Set the SIMULATED_SESSIONS environment variable to try more of them:
// SIMULATED_SESSIONS=5000 cargo test --release players -- --nocapture
const SESSIONS_PER_PLAYER: u64 = 50;
const SESSION_SECONDS: f64 = 600.0;
const REPORT_SECONDS: f64 = 60.0;

const MACRO_SESSIONS: u64 = 200;

// A range that a random value is picked from
type Range = (f64, f64);

// A small random number generator (SplitMix64), so
// that every run uses exactly the same sessions
struct Random {
    state: u64,
}

impl Random {
    fn next(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value: u64 = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^= value >> 31;
        return (value >> 11) as f64 / (1_u64 << 53) as f64;
    }

    fn between(&mut self, range: Range) -> f64 {
        return range.0 + (range.1 - range.0) * self.next();
    }

    fn normal(&mut self) -> f64 {
        let radius: f64 = (-2.0 * (1.0 - self.next()).ln()).sqrt();
        return radius * (TAU * self.next()).cos();
    }
}

// A person who presses a button over and over again
struct Player {
    name: &'static str,
    presses_per_second: Range,

    // How much every interval changes on its own, and how much the speed drifts
    variation: Range,
    drift: f64,

    // How many presses there are before a pause, and how long the pause is
    burst: Range,
    pause: Range,

    // How often a worn out button presses twice
    bounce_chance: f64,
}

impl Player {
    fn simulate(&self, random: &mut Random) -> Vec<f64> {
        let interval: f64 = 1.0 / random.between(self.presses_per_second);
        let variation: f64 = random.between(self.variation);

        let mut times: Vec<f64> = Vec::new();
        let mut time: f64 = 0.0;
        let mut drift: f64 = 0.0;
        let mut remaining: f64 = random.between(self.burst);

        while time < SESSION_SECONDS {
            // The speed changes slowly, because people get tired
            drift = drift * 0.95 + random.normal() * self.drift;
            let change: f64 = 1.0 + drift + random.normal() * variation;
            time += interval * change.max(0.4);
            times.push(time);

            if random.next() < self.bounce_chance {
                times.push(time + random.between((0.002, 0.02)));
            }

            remaining -= 1.0;
            if remaining <= 0.0 {
                time += random.between(self.pause);
                remaining = random.between(self.burst);
            }
        }

        // A bounce can be after the next press
        times.sort_by(f64::total_cmp);
        return times;
    }
}

const PLAYERS: [Player; 7] = [
    Player {
        name: "normal clicking",
        presses_per_second: (1.0, 8.0),
        variation: (0.08, 0.35),
        drift: 0.02,
        burst: (5.0, 60.0),
        pause: (0.3, 8.0),
        bounce_chance: 0.0,
    },
    Player {
        name: "the fastest clickers, almost without resting",
        presses_per_second: (12.0, 16.0),
        variation: (0.06, 0.2),
        drift: 0.01,
        burst: (200.0, 2000.0),
        pause: (0.5, 2.0),
        bounce_chance: 0.0,
    },
    Player {
        name: "clicking with two fingers",
        presses_per_second: (16.0, 21.0),
        variation: (0.15, 0.4),
        drift: 0.02,
        burst: (50.0, 400.0),
        pause: (0.3, 2.0),
        bounce_chance: 0.1,
    },
    Player {
        name: "dragging a finger over the button",
        presses_per_second: (45.0, 90.0),
        variation: (0.2, 0.5),
        drift: 0.02,
        burst: (15.0, 45.0),
        pause: (0.5, 1.5),
        bounce_chance: 0.2,
    },
    Player {
        name: "a worn out mouse that presses twice",
        presses_per_second: (3.0, 10.0),
        variation: (0.08, 0.25),
        drift: 0.02,
        burst: (10.0, 100.0),
        pause: (0.3, 4.0),
        bounce_chance: 0.6,
    },
    Player {
        name: "clicking to the beat like a trained drummer",
        presses_per_second: (1.0, 4.0),
        variation: (0.03, 0.05),
        drift: 0.005,
        burst: (100.0, 1000.0),
        pause: (1.0, 4.0),
        bounce_chance: 0.0,
    },
    Player {
        name: "typing or walking",
        presses_per_second: (0.5, 6.0),
        variation: (0.2, 0.6),
        drift: 0.03,
        burst: (3.0, 30.0),
        pause: (0.2, 10.0),
        bounce_chance: 0.0,
    },
];

// Report the presses every minute like the program does
fn get_findings(times: &[f64], injected: bool) -> Vec<Finding> {
    let mut detector = MacroDetector::default();
    let mut findings: Vec<Finding> = Vec::new();
    let mut next_report: f64 = REPORT_SECONDS;

    for time in times {
        if *time > next_report {
            findings.extend(detector.take(&[]).1);
            next_report += REPORT_SECONDS;
        }

        detector.add(Press {
            device: Device::Mouse,
            slot: 0,
            time: Duration::from_secs_f64(*time),
            injected,
        });
    }
    findings.extend(detector.take(&[]).1);
    return findings;
}

fn get_session_count() -> u64 {
    return match std::env::var("SIMULATED_SESSIONS") {
        Ok(count) => count.parse().unwrap(),
        Err(_) => SESSIONS_PER_PLAYER,
    };
}

#[test]
fn players_are_not_accused() {
    let sessions: u64 = get_session_count();
    let mut seed: u64 = 0;

    for player in &PLAYERS {
        let mut flagged: u64 = 0;

        for _ in 0..sessions {
            seed += 1;
            let times = player.simulate(&mut Random { state: seed });

            if !get_findings(&times, false).is_empty() {
                flagged += 1;
            }
        }

        let name: &str = player.name;
        println!("{name}: {flagged} of {sessions} sessions were flagged");
        assert_eq!(flagged, 0, "{name}");
    }
}

// Create the presses of a macro that waits for the same intervals over and
// over again. The jitter is how many seconds every press is early or late
fn simulate_macro(random: &mut Random, intervals: &[f64], jitter: f64) -> Vec<f64> {
    let mut times: Vec<f64> = Vec::new();
    let mut time: f64 = 0.0;

    for interval in intervals.iter().cycle() {
        time += interval + random.normal() * jitter;
        times.push(time);

        if time > REPORT_SECONDS {
            break;
        }
    }
    return times;
}

#[test]
fn auto_clickers_are_found() {
    for seed in 0..MACRO_SESSIONS {
        let mut random = Random { state: seed };

        // 5 to 20 clicks a second, that are up to a millisecond off
        let interval: f64 = 1.0 / random.between((5.0, 20.0));
        let jitter: f64 = random.between((0.0, 0.0005));
        let times = simulate_macro(&mut random, &[interval], jitter);

        let findings = get_findings(&times, false);
        assert_eq!(findings[0].severity, Severity::Suspicious, "{interval}");

        let findings = get_findings(&times, true);
        assert_eq!(findings[0].severity, Severity::Likely, "{interval}");
    }
}

#[test]
fn recorded_macros_are_found() {
    for seed in 0..MACRO_SESSIONS {
        let mut random = Random { state: seed };
        let length: usize = random.between((3.0, 10.0)) as usize;
        let recording: Vec<f64> = (0..length).map(|_| random.between((0.05, 0.5))).collect();

        let jitter: f64 = random.between((0.0, 0.0005));
        let times = simulate_macro(&mut random, &recording, jitter);
        assert!(!get_findings(&times, false).is_empty(), "{recording:?}");
    }
}

// The random delays make it look like a person,
// so only the flag from Windows can find this one
#[test]
fn random_delays_need_the_injected_flag() {
    let mut random = Random { state: 1 };
    let times = simulate_macro(&mut random, &[0.1], 0.015);

    assert_eq!(get_findings(&times, false), []);
    assert_eq!(get_findings(&times, true)[0].severity, Severity::Suspicious);
}
