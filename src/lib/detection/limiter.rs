use super::finding::{Finding, Severity};
use std::collections::HashMap;
use std::time::Duration;

// How long to wait before the same thing is reported again
const REPEAT_AFTER: Duration = Duration::from_secs(10 * 60);

struct LastReport {
    severity: Severity,
    time: Duration,
}

// Makes sure that the host doesn't get the same finding every minute
#[derive(Default)]
pub struct FindingLimiter {
    last_reports: HashMap<String, LastReport>,
}

impl FindingLimiter {
    // Remove the findings that were already reported, unless they got more
    // severe. The time is how long ago the anti-cheat was started
    pub fn filter(&mut self, findings: Vec<Finding>, time: Duration) -> Vec<Finding> {
        let mut new: Vec<Finding> = Vec::new();

        for finding in findings {
            if self.should_report(&finding, time) {
                let severity: Severity = finding.severity;
                let report = LastReport { severity, time };
                self.last_reports.insert(finding.code.clone(), report);
                new.push(finding);
            }
        }
        return new;
    }

    fn should_report(&self, finding: &Finding, time: Duration) -> bool {
        let Some(last) = self.last_reports.get(&finding.code) else {
            return true;
        };

        let is_old: bool = time.saturating_sub(last.time) >= REPEAT_AFTER;
        return is_old || finding.severity > last.severity;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_repeated_findings() {
        let mut limiter = FindingLimiter::default();
        let mut filter = |code: &str, severity: Severity, seconds: u64| {
            let findings = vec![Finding::new(code, severity, "")];
            return limiter.filter(findings, Duration::from_secs(seconds)).len();
        };

        assert_eq!(filter("macro", Severity::Suspicious, 0), 1);
        assert_eq!(filter("macro", Severity::Suspicious, 60), 0);
        assert_eq!(filter("vpn", Severity::Info, 60), 1);
        assert_eq!(filter("macro", Severity::Likely, 120), 1);
        assert_eq!(filter("macro", Severity::Suspicious, 180), 0);
        assert_eq!(filter("macro", Severity::Suspicious, 720), 1);
    }
}
