use std::process::Command;

// The commands that print the hardware uuid. wmic isn't installed by default
// on newer versions of Windows 11, so get the same value with powershell
const UUID_COMMANDS: [(&str, &[&str]); 2] = [
    ("wmic", &["csproduct", "get", "uuid"]),
    (
        "powershell",
        &[
            "-NoProfile",
            "-Command",
            "(Get-CimInstance Win32_ComputerSystemProduct).UUID",
        ],
    ),
];

// The format of an uuid is 8-4-4-4-12
const UUID_LENGTH: usize = 36;
const UUID_DASHES: [usize; 4] = [8, 13, 18, 23];

// The vac tokens are a sha256 hash
const TOKEN_LENGTH: usize = 64;

// The get_bearer function is used to get the users
// hardware id. This is used to identify the user
// for sending http requests to our privated api.
pub fn get_bearer() -> Result<String, String> {
    for (program, args) in UUID_COMMANDS {
        let output: String = run_command(program, args);

        if let Some(uuid) = parse_uuid(&output) {
            return Ok(sha256::digest(uuid));
        }
    }
    return Err(String::from(
        "Failed to get your hardware id. Reborn only works on Windows",
    ));
}

// Get the output of a command. It's empty if the command isn't installed
fn run_command(program: &str, args: &[&str]) -> String {
    return match Command::new(program).args(args).output() {
        Ok(output) => String::from_utf8_lossy(&output.stdout).to_string(),
        Err(_) => String::new(),
    };
}

// Get the hardware uuid from the output of the commands above
fn parse_uuid(output: &str) -> Option<String> {
    let uuid: String = output
        .split_whitespace()
        .find(|word| is_uuid(word))?
        .to_uppercase();

    if is_placeholder(&uuid) {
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
        let wmic_output =
            format!("UUID                                  \r\r\n{UUID}  \r\r\n\r\r\n");
        assert_eq!(parse_uuid(&wmic_output).as_deref(), Some(UUID));

        let powershell_output = format!("{}\r\n", UUID.to_lowercase());
        assert_eq!(parse_uuid(&powershell_output).as_deref(), Some(UUID));
    }

    #[test]
    fn invalid_uuid() {
        let outputs = [
            "",
            "UUID",
            "00000000-0000-0000-0000-000000000000",
            "FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF",
            "Error: Alias not found",
        ];

        for output in outputs {
            assert_eq!(parse_uuid(output), None, "{output}");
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
