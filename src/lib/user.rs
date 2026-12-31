use super::{auth, http};
use reqwest::Method;

#[derive(Debug, Clone)]
pub struct User {
    pub name: String,
    pub bearer: String,
}

// Verify whether the provided username is valid
pub fn is_valid_name(name: &str) -> Result<(), String> {
    // If name is too short
    let length: usize = name.chars().count();
    if length < 3 {
        return Err(String::from("Username must be at least 3 characters long"));
    }

    // If name is too long
    if length > 16 {
        return Err(String::from("Username cannot be longer than 16 characters"));
    }

    // If name contains any non-alphanumeric characters
    if !name.chars().all(char::is_alphanumeric) {
        return Err(String::from("Username can only contain alphanumeric characters"));
    }
    return Ok(());
}

// The login function is used to login to the API using the
// users hwid. Returns None if the hwid isn't registered yet.
pub fn login() -> Result<Option<User>, String> {
    let bearer: String = auth::get_bearer()?;
    let body = serde_json::json!({"identifier": bearer});
    return match http::send(Method::POST, "/account/login", &bearer, &body) {
        Ok(resp) => Ok(Some(User {
            name: resp["username"].as_str().unwrap_or_default().to_string(),
            bearer,
        })),
        Err(e) if e == "Invalid user" => Ok(None),
        Err(e) => Err(e),
    };
}

// Register an account to the database
pub fn register(name: String) -> Result<User, String> {
    is_valid_name(&name)?;
    let bearer: String = auth::get_bearer()?;
    let body = serde_json::json!({"username": name, "identifier": bearer});
    http::send(Method::PUT, "/account/register", &bearer, &body)?;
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
