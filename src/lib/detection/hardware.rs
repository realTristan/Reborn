use super::adapters::{self, Adapter};
use super::finding::{Finding, Severity};
use super::placeholders::{is_placeholder, normalize};
use serde_json::{Map, Value, json};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    System,
    Board,
    Bios,
    Disk,
    Windows,
}

impl Part {
    // The name that's used by the server
    fn key(self) -> &'static str {
        return match self {
            Self::System => "system",
            Self::Board => "board",
            Self::Bios => "bios",
            Self::Disk => "disk",
            Self::Windows => "windows",
        };
    }

    fn description(self) -> &'static str {
        return match self {
            Self::System => "system id",
            Self::Board => "motherboard serial number",
            Self::Bios => "BIOS serial number",
            Self::Disk => "disk serial number",
            Self::Windows => "Windows installation id",
        };
    }
}

const NETWORK_KEY: &str = "network";

// A value that identifies the computer
#[derive(Debug, Clone)]
pub struct Reading {
    pub part: Part,
    pub value: Option<String>,

    // The same value, but read from the BIOS directly. Programs that change
    // the hardware id often only change what one of them returns
    pub from_bios: Vec<String>,
}

impl Reading {
    pub fn new(part: Part, value: Option<String>, from_bios: Vec<String>) -> Self {
        return Self {
            part,
            value,
            from_bios,
        };
    }

    // Get the value if it can be used to identify the computer
    fn identifier(&self) -> Option<String> {
        let value: String = normalize(self.value.as_deref()?);

        if is_placeholder(&value) {
            return None;
        }
        return Some(value);
    }

    fn check(&self) -> Option<Finding> {
        let value: &str = self.value.as_deref()?;
        let name: &str = self.part.description();
        let key: &str = self.part.key();

        if self.is_different_from_bios(value) {
            return Some(Finding::new(
                &format!("hardware_mismatch_{key}"),
                Severity::Suspicious,
                format!("Windows and the BIOS don't return the same {name}"),
            ));
        }

        if is_placeholder(value) {
            return Some(Finding::new(
                &format!("hardware_empty_{key}"),
                Severity::Info,
                format!("The {name} isn't filled in. This is normal for some motherboards"),
            ));
        }
        return None;
    }

    fn is_different_from_bios(&self, value: &str) -> bool {
        // Different ways to say that there's no serial number aren't a mismatch
        let is_empty: bool = is_placeholder(value);

        for bios_value in &self.from_bios {
            let is_same: bool = get_characters(bios_value) == get_characters(value);
            let are_both_empty: bool = is_empty && is_placeholder(bios_value);

            if is_same || are_both_empty {
                return false;
            }
        }
        return !self.from_bios.is_empty();
    }
}

#[derive(Debug, Clone, Default)]
pub struct Hardware {
    pub readings: Vec<Reading>,
    pub adapters: Vec<Adapter>,
}

impl Hardware {
    pub fn check(&self) -> Vec<Finding> {
        let mut findings: Vec<Finding> = Vec::new();

        for reading in &self.readings {
            findings.extend(reading.check());
        }

        for adapter in &self.adapters {
            findings.extend(adapters::check_mac(adapter));
        }
        return findings;
    }

    // Hash the parts so that the serial numbers never leave the computer. The
    // system id isn't included, because the account is already bound to it
    pub fn hash_parts(&self) -> Value {
        let mut parts: Map<String, Value> = Map::new();
        if self.has_shared_system_id() {
            return Value::Object(parts);
        }

        for reading in &self.readings {
            let Some(value) = reading.identifier() else {
                continue;
            };

            if reading.part != Part::System {
                let key: &str = reading.part.key();
                parts.insert(key.to_string(), hash_part(key, &value));
            }
        }

        if let Some(mac) = adapters::get_identifying_mac(&self.adapters) {
            let mac: String = adapters::format_mac(mac);
            parts.insert(NETWORK_KEY.to_string(), hash_part(NETWORK_KEY, &mac));
        }
        return Value::Object(parts);
    }

    // Different computers with the same system id also share an account,
    // so their parts can't be compared without accusing the other player
    fn has_shared_system_id(&self) -> bool {
        return self
            .readings
            .iter()
            .any(|reading| reading.part == Part::System && reading.identifier().is_none());
    }
}

// Get the letters and numbers of a serial number. Windows and the BIOS don't
// always return the other symbols the same way, which isn't the player's fault
fn get_characters(value: &str) -> String {
    let characters = value.chars().filter(char::is_ascii_alphanumeric);
    return characters.collect::<String>().to_uppercase();
}

fn hash_part(key: &str, value: &str) -> Value {
    return json!(sha256::digest(format!("reborn:{key}:{value}")));
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: &str = "4C4C4544-0051-3010-8052-B4C04F4D4D32";

    fn create_reading(part: Part, value: &str, from_bios: &str) -> Reading {
        return Reading::new(part, Some(value.to_string()), vec![from_bios.to_string()]);
    }

    fn create_hardware() -> Hardware {
        return Hardware {
            readings: vec![
                create_reading(Part::System, UUID, &UUID.to_lowercase()),
                create_reading(Part::Board, "BOARD1", " BOARD1 "),
                create_reading(Part::Bios, "PF2ABCD1", "PF2ABCD1"),
                Reading::new(Part::Disk, Some(String::from("S4EWNX0M")), Vec::new()),
                Reading::new(Part::Windows, None, Vec::new()),
            ],
            adapters: Vec::new(),
        };
    }

    #[test]
    fn normal_computer() {
        assert_eq!(create_hardware().check(), []);
    }

    #[test]
    fn sources_that_disagree() {
        let mut hardware = create_hardware();
        hardware.readings[1].value = Some(String::from("SPOOFED1"));
        hardware.readings[2].value = Some(String::from("0"));

        let findings = hardware.check();
        let codes: Vec<&str> = findings.iter().map(|f| f.code.as_str()).collect();
        assert_eq!(codes, ["hardware_mismatch_board", "hardware_mismatch_bios"]);
        assert_eq!(findings[0].severity, Severity::Suspicious);
    }

    // Windows and the BIOS don't use the same character set for the other symbols
    #[test]
    fn only_compares_letters_and_numbers() {
        let mut hardware = create_hardware();
        hardware.readings[1] = create_reading(Part::Board, "ÿBOARD-1 ", "\u{fffd}board 1");
        assert_eq!(hardware.check(), []);
    }

    #[test]
    fn more_than_one_board() {
        let mut hardware = create_hardware();
        hardware.readings[1].from_bios = vec![String::from("OTHER"), String::from("BOARD1")];
        assert_eq!(hardware.check(), []);
    }

    #[test]
    fn placeholders_are_only_info() {
        let mut hardware = create_hardware();
        hardware.readings[1] = create_reading(Part::Board, "Default string", "");

        let findings = hardware.check();
        assert_eq!(findings[0].severity, Severity::Info);
        assert!(hardware.hash_parts().get("board").is_none());
    }

    #[test]
    fn parts_are_hashed() {
        let parts = create_hardware().hash_parts();
        let keys: Vec<&String> = parts.as_object().unwrap().keys().collect();

        assert_eq!(keys, ["bios", "board", "disk"]);
        assert_eq!(parts["disk"], sha256::digest("reborn:disk:S4EWNX0M"));
        assert!(!parts.to_string().contains("S4EWNX0M"));
    }

    #[test]
    fn shared_system_ids_are_not_compared() {
        let mut hardware = create_hardware();
        let shared = "03000200-0400-0500-0006-000700080009";
        hardware.readings[0] = create_reading(Part::System, shared, shared);
        assert_eq!(hardware.hash_parts(), json!({}));
    }
}
