use super::detection::adapters::{self, Adapter};
use super::detection::finding::Finding;
use super::detection::hardware::Hardware;
use super::detection::input::Press;
use super::detection::limiter::FindingLimiter;
use super::detection::macros::{InputSummary, MacroDetector};
use super::detection::programs;
use super::global;
use serde_json::{Value, json};
use std::time::Instant;

// Runs the checks of a session, and remembers what they found
pub struct Checks {
    started: Instant,
    macros: MacroDetector,
    limiter: FindingLimiter,

    // Everything that was found, for the copy on this computer
    history: Vec<Value>,
}

impl Checks {
    pub fn new() -> Self {
        return Self {
            started: Instant::now(),
            macros: MacroDetector::default(),
            limiter: FindingLimiter::default(),
            history: Vec::new(),
        };
    }

    pub fn add_press(&mut self, press: Press) {
        self.macros.add(press);
    }

    // Check the parts of the computer
    pub fn check_hardware(&mut self, hardware: &Hardware) -> Vec<Finding> {
        let mut findings: Vec<Finding> = hardware.check();
        findings.extend(adapters::check_vpn(&hardware.adapters));
        return self.add_new(findings);
    }

    // Check everything that happened since this was last called
    pub fn check_activity(
        &mut self,
        processes: &[String],
        adapters: &[Adapter],
    ) -> (InputSummary, Vec<Finding>) {
        let programs = programs::find_macro_programs(processes);
        let (input, mut findings) = self.macros.take(&programs);
        findings.extend(adapters::check_vpn(adapters));

        return (input, self.add_new(findings));
    }

    // Remember what the server found. It has its own limits
    pub fn add_history(&mut self, findings: &[Finding]) {
        let time: String = global::get_iso_timestamp();

        for finding in findings {
            self.history.push(json!({
                "time": time,
                "finding": finding.to_json()
            }));
        }
    }

    pub fn history(&self) -> Value {
        return json!(self.history);
    }

    // Skip the findings that the host already knows about
    fn add_new(&mut self, findings: Vec<Finding>) -> Vec<Finding> {
        let findings: Vec<Finding> = self.limiter.filter(findings, self.started.elapsed());
        self.add_history(&findings);
        return findings;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn findings_are_reported_once() {
        let mut checks = Checks::new();
        let processes = [String::from("tinytask.exe")];

        let (_, findings) = checks.check_activity(&processes, &[]);
        assert_eq!(findings.len(), 1);

        let (_, findings) = checks.check_activity(&processes, &[]);
        assert_eq!(findings, []);
        assert_eq!(checks.history().as_array().unwrap().len(), 1);
    }
}
