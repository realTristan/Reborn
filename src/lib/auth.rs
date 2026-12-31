use super::platform;

// The format of an uuid is 8-4-4-4-12
const UUID_LENGTH: usize = 36;
const UUID_DASHES: [usize; 4] = [8, 13, 18, 23];

// The vac tokens are a sha256 hash
const TOKEN_LENGTH: usize = 64;

// The get_bearer function is used to get the users
// hardware id. This is used to identify the user
// for sending http requests to our privated api.
pub fn get_bearer() -> Result<String, String> {
    let system_id: String = platform::read_system_id()
        .ok_or("Failed to read your hardware id. Reborn only works on Windows")?;
    let uuid: String = parse_uuid(&system_id).ok_or(
        "Your motherboard doesn't have a hardware id, so Reborn can't be used on this computer",
    )?;
    return Ok(sha256::digest(uuid));
}

// Get the uuid in uppercase, or None if it can't be used for an account
fn parse_uuid(system_id: &str) -> Option<String> {
    let uuid: String = system_id.trim().to_uppercase();

    if !is_uuid(&uuid) || is_placeholder(&uuid) {
        return None;
    }
    return Some(uuid);
}

fn is_uuid(word: &str) -> bool {
    if word.len() != UUID_LENGTH {
        return false;
    }

    for (i, c) in word.chars().enumerate() {
        let is_valid: bool = if UUID_DASHES.contains(&i) {
            c == '-'
        } else {
            c.is_ascii_hexdigit()
        };

        if !is_valid {
            return false;
        }
    }
    return true;
}

// Some motherboards don't have an uuid and return only zeros or only Fs. That
// can't be used, or else everyone with one of them would share the same account.
fn is_placeholder(uuid: &str) -> bool {
    let digits: String = uuid.replace('-', "");
    let only_zeros: bool = digits.chars().all(|c| c == '0');
    let only_fs: bool = digits.chars().all(|c| c == 'F');

    return only_zeros || only_fs;
}

// Whether the text could be a vac token
pub fn is_valid_token(token: &str) -> bool {
    return token.len() == TOKEN_LENGTH && token.chars().all(|c| c.is_ascii_hexdigit());
}

// The generate_access_token function is used to generate
// a new access token for interacting with our API that
// we privated. This is used to prevent attackers from abusing
// our API.
pub fn generate_access_token(bearer: &str, time: u64, secret: &str) -> String {
    return sha256::digest(format!("{bearer}:{time}:{secret}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: &str = "4C4C4544-0051-3010-8052-B4C04F4D4D32";

    #[test]
    fn uuid() {
        assert_eq!(parse_uuid(UUID).as_deref(), Some(UUID));

        let lowercase = format!(" {}\n", UUID.to_lowercase());
        assert_eq!(parse_uuid(&lowercase).as_deref(), Some(UUID));
    }

    #[test]
    fn invalid_uuid() {
        let system_ids = [
            "",
            "UUID",
            "00000000-0000-0000-0000-000000000000",
            "FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF",
            "4C4C4544-0051-3010-8052_B4C04F4D4D32",
        ];

        for system_id in system_ids {
            assert_eq!(parse_uuid(system_id), None, "{system_id}");
        }
    }

    #[test]
    fn tokens() {
        assert!(is_valid_token(&"a1".repeat(32)));
        assert!(!is_valid_token(&"g".repeat(64)));
        assert!(!is_valid_token("abc"));
    }

    #[test]
    fn access_token() {
        // The discord bot and server have to generate the same token
        assert_eq!(
            generate_access_token("bearer", 100, "secret"),
            sha256::digest("bearer:100:secret")
        );
    }
}
