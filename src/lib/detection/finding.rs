use serde_json::{Value, json};
use std::fmt::{self, Display, Formatter};

// How sure we are. A finding never blocks or bans
// anyone, the tournament host decides what to do with it
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    // Common on normal computers, but useful to know
    Info,
    // Unusual, and worth asking about
    Suspicious,
    // Can't really be explained by normal use
    Likely,
}

impl Severity {
    fn name(self) -> &'static str {
        return match self {
            Self::Info => "info",
            Self::Suspicious => "suspicious",
            Self::Likely => "likely",
        };
    }

    fn parse(name: &str) -> Self {
        return match name {
            "likely" => Self::Likely,
            "suspicious" => Self::Suspicious,
            _ => Self::Info,
        };
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    // What was found. The same code isn't reported over and over again
    pub code: String,
    pub severity: Severity,
    pub reason: String,
}

impl Finding {
    pub fn new(code: &str, severity: Severity, reason: impl Into<String>) -> Self {
        return Self {
            code: code.to_string(),
            severity,
            reason: reason.into(),
        };
    }

    pub fn to_json(&self) -> Value {
        return json!({
            "code": self.code,
            "severity": self.severity.name(),
            "reason": self.reason
        });
    }

    // Get the findings from a response of the server
    pub fn from_response(response: &Value) -> Vec<Self> {
        let mut findings: Vec<Self> = Vec::new();

        let Some(values) = response["findings"].as_array() else {
            return findings;
        };

        for value in values {
            let code: &str = value["code"].as_str().unwrap_or("server");
            let severity: &str = value["severity"].as_str().unwrap_or_default();
            let reason: &str = value["reason"].as_str().unwrap_or_default();
            findings.push(Self::new(code, Severity::parse(severity), reason));
        }
        return findings;
    }
}

impl Display for Finding {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        return write!(f, "[{}] {}", self.severity.name(), self.reason);
    }
}

// Get the highest severity of the findings
pub fn highest_severity(findings: &[Finding]) -> Option<Severity> {
    return findings.iter().map(|finding| finding.severity).max();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severities_are_ordered() {
        let findings = [
            Finding::new("a", Severity::Info, ""),
            Finding::new("b", Severity::Likely, ""),
            Finding::new("c", Severity::Suspicious, ""),
        ];
        assert_eq!(highest_severity(&findings), Some(Severity::Likely));
        assert_eq!(highest_severity(&[]), None);
    }

    #[test]
    fn json_round_trip() {
        let finding = Finding::new("address", Severity::Suspicious, "Because");
        let response = json!({"findings": [finding.to_json()]});

        assert_eq!(Finding::from_response(&response), [finding]);
        assert_eq!(Finding::from_response(&json!({})), []);
    }
}
