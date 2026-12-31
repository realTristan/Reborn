use std::process::Command;

// The get_bearer function is used to get the users
// hardware id. This is used to identify the user
// for sending http requests to our privated api.
pub fn get_bearer() -> Result<String, String> {
    // wmic isn't installed by default on newer versions
    // of Windows 11, so get the same value with powershell
    let commands: [(&str, &[&str]); 2] = [
        ("wmic", &["csproduct", "get", "uuid"]),
        ("powershell", &["-NoProfile", "-Command", "(Get-CimInstance Win32_ComputerSystemProduct).UUID"]),
    ];
    for (program, args) in commands {
        if let Ok(output) = Command::new(program).args(args).output()
            && let Some(uuid) = parse_uuid(&String::from_utf8_lossy(&output.stdout)) {
            return Ok(sha256::digest(uuid));
        }
    }
    return Err(String::from("Failed to get your hardware id. Reborn only works on Windows"));
}

// Get the hardware uuid from the output of the commands above. Some
// motherboards don't have one and return only zeros or only Fs. That can't
// be used, or else everyone with one of them would share the same account.
fn parse_uuid(output: &str) -> Option<String> {
    let uuid = output.split_whitespace().find(|word| {
        word.len() == 36 && word.chars().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
    })?.to_uppercase();
    return match uuid.chars().all(|c| c == '0' || c == '-') || uuid.chars().all(|c| c == 'F' || c == '-') {
        true => None,
        false => Some(uuid),
    };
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

    #[test]
    fn uuid() {
        let uuid = Some(String::from("4C4C4544-0051-3010-8052-B4C04F4D4D32"));
        assert_eq!(parse_uuid("UUID                                  \r\r\n4C4C4544-0051-3010-8052-B4C04F4D4D32  \r\r\n\r\r\n"), uuid);
        assert_eq!(parse_uuid("4c4c4544-0051-3010-8052-b4c04f4d4d32\r\n"), uuid);
    }

    #[test]
    fn invalid_uuid() {
        for output in ["", "UUID", "00000000-0000-0000-0000-000000000000", "FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF", "Error: Alias not found"] {
            assert_eq!(parse_uuid(output), None, "{output}");
        }
    }

    #[test]
    fn access_token() {
        // The discord bot and server have to generate the same token
        assert_eq!(generate_access_token("bearer", 100, "secret"), sha256::digest("bearer:100:secret"));
    }
}
