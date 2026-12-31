pub const MILLIS_PER_MINUTE: i64 = 60 * 1000;
pub const MILLIS_PER_DAY: i64 = 24 * 60 * MILLIS_PER_MINUTE;

const SHA256_LENGTH: usize = 64;

const MIN_USERNAME_LENGTH: usize = 3;
const MAX_USERNAME_LENGTH: usize = 16;

// How many random bytes are used to generate a vac token
const TOKEN_BYTES: usize = 32;

// The get_time() function is used to quickly
// and cleanly get the time since the unix epoch.
pub fn get_time() -> std::time::Duration {
    return std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
}

// The time since the unix epoch in milliseconds,
// which is how it's saved in the database
pub fn get_time_millis() -> i64 {
    return get_time().as_millis() as i64;
}

// The generate_token() function is used to generate a new vac token.
// Anyone with the token can send messages to its channel, so it has to
// be completely random and not based on the user or the time.
pub fn generate_token() -> String {
    let bytes: [u8; TOKEN_BYTES] = rand::random();
    return sha256::digest(&bytes);
}

// Whether the text is the result of sha256
pub fn is_sha256(text: &str) -> bool {
    return text.len() == SHA256_LENGTH && text.chars().all(|c| c.is_ascii_hexdigit());
}

// Whether the username only has 3 to 16 letters and numbers.
// The program checks this too, but anyone can send a request to the api.
pub fn is_valid_username(username: &str) -> bool {
    let length: usize = username.chars().count();
    if !(MIN_USERNAME_LENGTH..=MAX_USERNAME_LENGTH).contains(&length) {
        return false;
    }
    return username.chars().all(char::is_alphanumeric);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_unique() {
        assert_eq!(generate_token().len(), 64);
        assert_ne!(generate_token(), generate_token());
    }

    #[test]
    fn usernames() {
        for name in ["abc", "Tristan", "1234567890123456", "éèê"] {
            assert!(is_valid_username(name), "{name}");
        }
        for name in [
            "",
            "ab",
            "12345678901234567",
            "a b c",
            "@everyone",
            "\"abc\"",
        ] {
            assert!(!is_valid_username(name), "{name}");
        }
    }
}
