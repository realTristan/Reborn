use super::finding::{Finding, Severity};
use super::input::{Device, Press};
use super::programs::{MacroProgram, ProgramKind};
use super::timing::{Signal, Timing};
use serde_json::{Value, json};
use std::collections::HashMap;

// Programs such as password managers and accessibility tools also
// press keys once in a while, so a few of them are ignored
const MIN_INJECTED: u32 = 20;

// What was counted since the last report
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Counts {
    pub presses: u32,
    pub injected: u32,
    pub fastest_rate: f64,
}

impl Counts {
    fn to_json(&self) -> Value {
        return json!({
            "presses": self.presses,
            "sent_by_a_program": self.injected,
            "fastest_per_second": round(self.fastest_rate)
        });
    }
}

// The only thing about the mouse and keyboard that's saved or sent
#[derive(Debug, Default, Clone, PartialEq)]
pub struct InputSummary {
    pub mouse: Counts,
    pub keyboard: Counts,
}

impl InputSummary {
    pub fn to_json(&self) -> Value {
        return json!({
            "mouse": self.mouse.to_json(),
            "keyboard": self.keyboard.to_json()
        });
    }
}

#[derive(Default)]
struct DeviceActivity {
    counts: Counts,
    signal: Option<Signal>,

    // Whether a program sent the presses that the signal is about
    is_signal_injected: bool,
}

// Finds macros and auto clickers from the timing of the presses
#[derive(Default)]
pub struct MacroDetector {
    timings: HashMap<(Device, u8), Timing>,
    mouse: DeviceActivity,
    keyboard: DeviceActivity,
}

impl MacroDetector {
    pub fn add(&mut self, press: Press) {
        let timing = self.timings.entry((press.device, press.slot)).or_default();
        let signal: Option<Signal> = timing.add(press.time);
        let rate: f64 = timing.rate();

        let activity = match press.device {
            Device::Mouse => &mut self.mouse,
            Device::Keyboard => &mut self.keyboard,
        };

        activity.counts.presses += 1;
        activity.counts.injected += u32::from(press.injected);
        activity.counts.fastest_rate = activity.counts.fastest_rate.max(rate);
        activity.signal = get_strongest(activity.signal, signal);
        activity.is_signal_injected |= signal.is_some() && press.injected;
    }

    // Get what was counted and found since this was last called
    pub fn take(&mut self, programs: &[MacroProgram]) -> (InputSummary, Vec<Finding>) {
        let mouse: DeviceActivity = std::mem::take(&mut self.mouse);
        let keyboard: DeviceActivity = std::mem::take(&mut self.keyboard);
        let has_auto_clicker: bool = programs
            .iter()
            .any(|program| program.kind == ProgramKind::AutoClicker);

        let mut findings: Vec<Finding> = Vec::new();
        findings.extend(check_activity(Device::Mouse, &mouse, has_auto_clicker));
        findings.extend(check_activity(
            Device::Keyboard,
            &keyboard,
            has_auto_clicker,
        ));

        for program in programs {
            findings.push(program.to_finding());
        }

        let summary = InputSummary {
            mouse: mouse.counts,
            keyboard: keyboard.counts,
        };
        return (summary, findings);
    }
}

// An impossible rate is stronger than the other signals
fn get_strongest(current: Option<Signal>, new: Option<Signal>) -> Option<Signal> {
    if matches!(current, Some(Signal::ImpossibleRate { .. })) {
        return current;
    }
    return new.or(current);
}

fn check_activity(
    device: Device,
    activity: &DeviceActivity,
    has_auto_clicker: bool,
) -> Option<Finding> {
    if let Some(signal) = activity.signal {
        return Some(create_timing_finding(
            device,
            signal,
            activity.is_signal_injected,
            has_auto_clicker,
        ));
    }

    if activity.counts.injected >= MIN_INJECTED {
        return Some(create_injected_finding(device, activity.counts.injected));
    }
    return None;
}

fn create_timing_finding(
    device: Device,
    signal: Signal,
    is_injected: bool,
    has_auto_clicker: bool,
) -> Finding {
    let mut reason: String = describe_signal(device, signal);
    if is_injected {
        reason.push_str(". The presses were sent by a program");
    }

    // One sign on its own can be a coincidence
    let is_impossible: bool = matches!(signal, Signal::ImpossibleRate { .. });
    let severity: Severity = if is_impossible || is_injected || has_auto_clicker {
        Severity::Likely
    } else {
        Severity::Suspicious
    };
    return Finding::new(&get_code("macro", device), severity, reason);
}

fn describe_signal(device: Device, signal: Signal) -> String {
    let button: &str = match device {
        Device::Mouse => "mouse button",
        Device::Keyboard => "key",
    };

    return match signal {
        Signal::ImpossibleRate { per_second } => {
            format!("The same {button} was pressed {per_second:.0} times a second for 5 seconds")
        }
        Signal::HighRate { per_second } => format!(
            "The same {button} was pressed {per_second:.0} times a second for 5 seconds, which is faster than most people can"
        ),
        Signal::ConstantIntervals { milliseconds } => format!(
            "The same {button} was pressed every {milliseconds:.0} milliseconds, too evenly for a person"
        ),
        Signal::RepeatingPattern { length } => format!(
            "The same {button} was pressed with exactly the same {length} pauses over and over again"
        ),
    };
}

// Programs that remap keys send all of them, so
// for the keyboard this is nothing unusual on its own
fn create_injected_finding(device: Device, injected: u32) -> Finding {
    let code: String = get_code("injected", device);

    return match device {
        Device::Mouse => Finding::new(
            &code,
            Severity::Suspicious,
            format!(
                "{injected} mouse clicks were sent by a program instead of a mouse. Controller and accessibility software does this too"
            ),
        ),
        Device::Keyboard => Finding::new(
            &code,
            Severity::Info,
            format!(
                "{injected} key presses were sent by a program instead of a keyboard. This is normal for software that remaps keys"
            ),
        ),
    };
}

fn get_code(name: &str, device: Device) -> String {
    return match device {
        Device::Mouse => format!("{name}_mouse"),
        Device::Keyboard => format!("{name}_keyboard"),
    };
}

fn round(value: f64) -> f64 {
    return (value * 10.0).round() / 10.0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const AUTO_CLICKER: MacroProgram = MacroProgram {
        name: "OP Auto Clicker",
        kind: ProgramKind::AutoClicker,
    };

    // Press the button with the same time between every press
    fn click(device: Device, count: u32, injected: bool) -> MacroDetector {
        let mut detector = MacroDetector::default();

        for i in 0..count {
            detector.add(Press {
                device,
                slot: 0,
                time: Duration::from_millis(100) * i,
                injected,
            });
        }
        return detector;
    }

    fn get_severities(findings: &[Finding]) -> Vec<Severity> {
        return findings.iter().map(|finding| finding.severity).collect();
    }

    #[test]
    fn two_signs_are_stronger_than_one() {
        let (_, findings) = click(Device::Mouse, 100, false).take(&[]);
        assert_eq!(get_severities(&findings), [Severity::Suspicious]);

        let (_, findings) = click(Device::Mouse, 100, true).take(&[]);
        assert_eq!(get_severities(&findings), [Severity::Likely]);

        let (_, findings) = click(Device::Mouse, 100, false).take(&[AUTO_CLICKER]);
        assert_eq!(findings[0].severity, Severity::Likely);
    }

    // Software that remaps other keys doesn't say anything about this one
    #[test]
    fn other_injected_presses_are_not_a_second_sign() {
        let mut detector = click(Device::Keyboard, 100, false);

        for i in 0..MIN_INJECTED {
            detector.add(Press {
                device: Device::Keyboard,
                slot: 1,
                time: Duration::from_secs(20) + Duration::from_millis(700) * i * i,
                injected: true,
            });
        }

        let (_, findings) = detector.take(&[]);
        assert_eq!(findings[0].severity, Severity::Suspicious);
        assert!(!findings[0].reason.contains("sent by a program"));
    }

    #[test]
    fn injected_presses() {
        let (_, findings) = click(Device::Mouse, MIN_INJECTED, true).take(&[]);
        assert_eq!(get_severities(&findings), [Severity::Suspicious]);

        // Software that remaps keys is common
        let (_, findings) = click(Device::Keyboard, MIN_INJECTED, true).take(&[]);
        assert_eq!(get_severities(&findings), [Severity::Info]);

        let (_, findings) = click(Device::Mouse, MIN_INJECTED - 1, true).take(&[]);
        assert_eq!(findings, []);
    }

    #[test]
    fn counts_start_over() {
        let mut detector = click(Device::Mouse, 30, false);
        let (summary, _) = detector.take(&[]);
        assert_eq!(summary.mouse.presses, 30);
        assert_eq!(summary.keyboard.presses, 0);

        let (summary, _) = detector.take(&[]);
        assert_eq!(summary, InputSummary::default());
    }

    // Only these numbers can leave the computer
    #[test]
    fn summary_only_has_counts() {
        let (summary, _) = click(Device::Keyboard, 30, false).take(&[]);
        let expected = json!({
            "presses": 30,
            "sent_by_a_program": 0,
            "fastest_per_second": 6.0
        });
        assert_eq!(summary.to_json()["keyboard"], expected);
    }
}
