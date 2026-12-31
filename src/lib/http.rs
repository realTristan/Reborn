use super::{auth, global};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

static CLIENT: LazyLock<reqwest::blocking::Client> = LazyLock::new(reqwest::blocking::Client::new);

// The get_config() function is used to get a value from the environment (or
// the .env file). If it isn't set, use the value from when the program was built
fn get_config(name: &str, built_in: Option<&str>) -> Option<String> {
    return std::env::var(name).ok()
        .or(built_in.map(String::from))
        .filter(|value| !value.trim().is_empty());
}

// The access token only changes once a second and can only be used once.
// If a request was already sent this second, wait for the next one.
fn next_unix_time() -> u64 {
    static LAST_TIME: Mutex<u64> = Mutex::new(0);
    let mut last_time = LAST_TIME.lock().unwrap_or_else(|e| e.into_inner());
    while global::get_unix_time().as_secs() == *last_time {
        std::thread::sleep(Duration::from_millis(50));
    }
    *last_time = global::get_unix_time().as_secs();
    return *last_time;
}

// The send() function is used to send a request to our api. It returns the
// response body, or a message that can be shown to the user if it failed.
pub fn send(
    method: reqwest::Method, path: &str, bearer: &str, body: &serde_json::Value
) -> Result<serde_json::Value, String> {
    let url: String = get_config("API_URL", option_env!("API_URL"))
        .unwrap_or_else(|| String::from("http://localhost:8080"));
    let secret: String = get_config("SUPER_SECRET_CODE", option_env!("SUPER_SECRET_CODE"))
        .ok_or("SUPER_SECRET_CODE is not set, check the .env file")?;

    // Generate a new access token
    let access_token: String = auth::generate_access_token(bearer, next_unix_time(), &secret);

    // Send the http request
    let resp = CLIENT
        .request(method, format!("{}{path}", url.trim_end_matches('/')))
        .timeout(Duration::from_secs(30))
        .header("authorization", bearer)
        .header("access_token", access_token)
        .json(body)
        .send()
        .map_err(|_| "Could not connect to the Reborn server")?;

    // Return the response body or the error message from the server
    let success: bool = resp.status().is_success();
    let body: serde_json::Value = resp.json().unwrap_or_default();
    return match success {
        true => Ok(body),
        false => Err(body["response"].as_str().unwrap_or("The Reborn server returned an error").to_string()),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_not_reused() {
        assert_ne!(next_unix_time(), next_unix_time());
    }

    #[test]
    fn config() {
        assert_eq!(get_config("REBORN_NOT_SET", Some("built in")).as_deref(), Some("built in"));
        assert_eq!(get_config("REBORN_NOT_SET", Some("")), None);
        assert_eq!(get_config("REBORN_NOT_SET", None), None);
    }
}
