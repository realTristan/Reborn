use super::{auth, http, platform};
use reqwest::Method;
use serde_json::json;

const MIN_NAME_LENGTH: usize = 3;
const MAX_NAME_LENGTH: usize = 16;

// The response of the server when the hwid isn't registered
const NOT_REGISTERED: &str = "Invalid user";

#[derive(Debug, Clone)]
pub struct User {
    pub name: String,
    pub bearer: String,
}

// Verify whether the provided username is valid
pub fn is_valid_name(name: &str) -> Result<(), String> {
    // If name is too short
    let length: usize = name.chars().count();
    if length < MIN_NAME_LENGTH {
        return Err(format!(
            "Username must be at least {MIN_NAME_LENGTH} characters long"
        ));
    }

    // If name is too long
    if length > MAX_NAME_LENGTH {
        return Err(format!(
            "Username cannot be longer than {MAX_NAME_LENGTH} characters"
        ));
    }

    // If name contains any non-alphanumeric characters
    if !name.chars().all(char::is_alphanumeric) {
        return Err(String::from(
            "Username can only contain alphanumeric characters",
        ));
    }
    return Ok(());
}

// The login function is used to login to the API using the
// users hwid. Returns None if the hwid isn't registered yet.
pub fn login() -> Result<Option<User>, String> {
    let bearer: String = auth::get_bearer()?;
    let body = json!({"identifier": bearer, "hardware": platform::read_hardware().hash_parts()});

    let resp = match http::send(Method::POST, "/account/login", &bearer, &body) {
        Ok(resp) => resp,
        Err(e) if e.to_string() == NOT_REGISTERED => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };

    let name: String = resp["username"].as_str().unwrap_or_default().to_string();
    return Ok(Some(User { name, bearer }));
}

// Register an account to the database
pub fn register(name: String) -> Result<User, String> {
    is_valid_name(&name)?;
    let bearer: String = auth::get_bearer()?;
    let body = json!({
        "username": name,
        "identifier": bearer,
        "hardware": platform::read_hardware().hash_parts()
    });
    http::send(Method::PUT, "/account/register", &bearer, &body).map_err(|e| e.to_string())?;
    return Ok(User { name, bearer });
}

#[cfg(test)]
mod tests {
    use super::is_valid_name;

    #[test]
    fn names() {
        for name in ["abc", "1234567890123456", "éèê"] {
            assert!(is_valid_name(name).is_ok(), "{name}");
        }
        for name in ["", "ab", "éè", "12345678901234567", "a b c"] {
            assert!(is_valid_name(name).is_err(), "{name}");
        }
    }
}
