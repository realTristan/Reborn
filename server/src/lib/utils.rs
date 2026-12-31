// The get_time() function is used to quickly
// and cleanly get the time since the unix epoch.
pub fn get_time() -> std::time::Duration {
    return std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
}

// The generate_token() function is used to generate a new vac token.
// Anyone with the token can send messages to its channel, so it has to
// be completely random and not based on the user or the time.
pub fn generate_token() -> String {
    return sha256::digest(&rand::random::<[u8; 32]>());
}

// Whether the username only has 3 to 16 letters and numbers.
// The program checks this too, but anyone can send a request to the api.
pub fn is_valid_username(username: &str) -> bool {
    return (3..=16).contains(&username.chars().count())
        && username.chars().all(char::is_alphanumeric);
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
        for name in ["", "ab", "12345678901234567", "a b c", "@everyone", "\"abc\""] {
            assert!(!is_valid_username(name), "{name}");
        }
    }
}
