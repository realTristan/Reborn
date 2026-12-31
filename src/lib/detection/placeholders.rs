// What manufacturers put in the serial numbers that they didn't fill in
const PLACEHOLDERS: [&str; 19] = [
    "NONE",
    "N/A",
    "NA",
    "NULL",
    "INVALID",
    "UNKNOWN",
    "OEM",
    "DEFAULT STRING",
    "NOT APPLICABLE",
    "NOT SPECIFIED",
    "NOT AVAILABLE",
    "TO BE FILLED BY O.E.M.",
    "SYSTEM SERIAL NUMBER",
    "BASE BOARD SERIAL NUMBER",
    "CHASSIS SERIAL NUMBER",
    "SERIAL NUMBER",
    "123456789",
    "0123456789",
    "1234567890",
];

// An uuid that's used by a lot of motherboards from different brands
const SHARED_UUID: &str = "03000200-0400-0500-0006-000700080009";

// The same value can be read with different spacing and letter cases
pub fn normalize(value: &str) -> String {
    return value.trim().to_uppercase();
}

// Whether the value doesn't identify a computer
pub fn is_placeholder(value: &str) -> bool {
    let value: String = normalize(value);

    if value == SHARED_UUID || PLACEHOLDERS.contains(&value.as_str()) {
        return true;
    }
    return is_one_character(&value);
}

// Whether it's empty or only has the same character, such as 0000-0000
fn is_one_character(value: &str) -> bool {
    let mut characters = value
        .chars()
        .filter(|c| !matches!(c, '-' | ':' | '.' | ' '));

    let Some(first) = characters.next() else {
        return true;
    };
    return characters.all(|c| c == first);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders() {
        for value in [
            "",
            "  ",
            "0",
            "none",
            "Default string",
            "To be filled by O.E.M.",
            "00000000-0000-0000-0000-000000000000",
            "FF:FF:FF:FF:FF:FF",
            SHARED_UUID,
        ] {
            assert!(is_placeholder(value), "{value}");
        }

        for value in [
            "PF2ABCD1",
            "S4EWNX0M",
            "4C4C4544-0051-3010-8052-B4C04F4D4D32",
        ] {
            assert!(!is_placeholder(value), "{value}");
        }
    }
}
