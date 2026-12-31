use super::finding::{Finding, Severity};
use super::hash::Hasher;
use super::utils;
use serde_json::Value;
use std::collections::BTreeMap;

// The parts that the program sends a hash of
const PART_NAMES: [&str; 5] = [BOARD, BIOS, DISK, WINDOWS, NETWORK];
const BOARD: &str = "board";
const BIOS: &str = "bios";
const DISK: &str = "disk";
const WINDOWS: &str = "windows";
const NETWORK: &str = "network";

// One changed part is a normal upgrade, and two of them can still be a coincidence
const UNUSUAL_CHANGES: usize = 2;
const SUSPICIOUS_CHANGES: usize = 3;

// How many parts have to be the same to say that it's the same computer
pub const SAME_COMPUTER: usize = 3;

// The hash of every part by its name
pub type Parts = BTreeMap<String, String>;

// Get the parts from the request body. The hashes of the program
// are hashed again with a key that only the server has
pub fn parse_parts(body: &Value, hasher: &Hasher) -> Parts {
    let mut parts = Parts::new();

    for name in PART_NAMES {
        let hash: &str = body["hardware"][name].as_str().unwrap_or_default();

        if utils::is_sha256(hash) {
            parts.insert(name.to_string(), hasher.hash(name, hash));
        }
    }
    return parts;
}

// Get the names of the parts that aren't the same anymore. A part
// that can't be read right now, such as a disabled network card, is skipped
pub fn get_changed_parts(old: &Parts, new: &Parts) -> Vec<String> {
    let mut changed: Vec<String> = Vec::new();

    for (name, hash) in new {
        if old.get(name).is_some_and(|old_hash| old_hash != hash) {
            changed.push(name.clone());
        }
    }
    return changed;
}

// Count the parts. A new disk also has a new Windows
// installation, so those two only count as one
pub fn count_parts(names: &[String]) -> usize {
    let has_disk: bool = names.iter().any(|name| name == DISK);
    let has_windows: bool = names.iter().any(|name| name == WINDOWS);

    if has_disk && has_windows {
        return names.len() - 1;
    }
    return names.len();
}

// Check the parts that were recently changed
pub fn check_changes(changed: &[String], days: i64) -> Option<Finding> {
    let severity: Severity = match count_parts(changed) {
        SUSPICIOUS_CHANGES.. => Severity::Suspicious,
        UNUSUAL_CHANGES => Severity::Info,
        _ => return None,
    };

    let names: String = changed.join(", ");
    return Some(Finding::new(
        "hardware_changed",
        severity,
        format!("These hardware ids of the computer changed in the last {days} days: {names}"),
    ));
}

// The computer is already used by another account
pub fn create_same_computer_finding(username: &str) -> Finding {
    return Finding::new(
        "same_computer",
        Severity::Suspicious,
        format!(
            "This looks like the same computer as the one of the account {username}, but with another system id"
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const DAYS: i64 = 7;

    fn create_parts(hashes: [&str; 5]) -> Parts {
        let mut parts = Parts::new();

        for (name, hash) in PART_NAMES.iter().zip(hashes) {
            if !hash.is_empty() {
                parts.insert(name.to_string(), hash.to_string());
            }
        }
        return parts;
    }

    fn get_severity(old: [&str; 5], new: [&str; 5]) -> Option<Severity> {
        let changed = get_changed_parts(&create_parts(old), &create_parts(new));
        return check_changes(&changed, DAYS).map(|finding| finding.severity);
    }

    #[test]
    fn upgrades_are_normal() {
        let old = ["a", "b", "c", "d", "e"];
        assert_eq!(get_severity(old, old), None);
        assert_eq!(get_severity(old, ["a", "b", "c", "d", "new"]), None);

        // A new disk with a new installation of Windows
        assert_eq!(get_severity(old, ["a", "b", "new", "new", "e"]), None);
    }

    #[test]
    fn several_changes() {
        let old = ["a", "b", "c", "d", "e"];
        let two = get_severity(old, ["new", "b", "c", "d", "new"]);
        assert_eq!(two, Some(Severity::Info));

        let all = get_severity(old, ["new", "new", "new", "new", "new"]);
        assert_eq!(all, Some(Severity::Suspicious));
    }

    #[test]
    fn missing_parts_are_not_changes() {
        let old = ["a", "b", "c", "d", ""];
        assert_eq!(get_severity(old, ["", "", "", "", "e"]), None);
    }

    #[test]
    fn only_accepts_known_parts_and_hashes() {
        let hash = "a".repeat(64);
        let body = json!({"hardware": {"board": hash, "bios": "serial", "disk": 5, "other": hash}});
        let hasher = Hasher::new([0; 32]);

        let parts = parse_parts(&body, &hasher);
        assert_eq!(parts.len(), 1);
        assert_eq!(parts["board"], hasher.hash("board", &hash));
        assert!(parse_parts(&json!({}), &hasher).is_empty());
    }
}
