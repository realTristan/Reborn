use serde_json::{Value, json};
use std::fmt::{self, Display, Formatter};

// How sure we are. These are the same as in the program. Nothing that the
// server checks can be more than suspicious
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Severity {
    Info,
    Suspicious,
}

impl Severity {
    fn name(self) -> &'static str {
        return match self {
            Self::Info => "info",
            Self::Suspicious => "suspicious",
        };
    }
}

// Something that the tournament host should know. It never
// blocks or bans anyone, the host decides what to do with it
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub code: &'static str,
    pub severity: Severity,
    pub reason: String,
}

impl Finding {
    pub fn new(code: &'static str, severity: Severity, reason: String) -> Self {
        return Self {
            code,
            severity,
            reason,
        };
    }

    pub fn to_json(&self) -> Value {
        return json!({
            "code": self.code,
            "severity": self.severity.name(),
            "reason": self.reason
        });
    }
}

impl Display for Finding {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        return write!(f, "[{}] {}", self.severity.name(), self.reason);
    }
}
