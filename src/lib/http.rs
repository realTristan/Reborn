use super::{auth, global};
use reqwest::Method;
use reqwest::blocking::{Client, Response};
use serde_json::Value;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

const DEFAULT_API_URL: &str = "http://localhost:8080";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

// How often to check whether the next second has started
const TIME_CHECK_INTERVAL: Duration = Duration::from_millis(50);

static CLIENT: LazyLock<Client> = LazyLock::new(Client::new);

// The time that was used for the last access token
static LAST_TIME: Mutex<u64> = Mutex::new(0);

// The get_config() function is used to get a value from the environment (or
// the .env file). If it isn't set, use the value from when the program was built
fn get_config(name: &str, built_in: Option<&str>) -> Option<String> {
    let value: String = match std::env::var(name) {
        Ok(value) => value,
        Err(_) => built_in?.to_string(),
    };

    if value.trim().is_empty() {
        return None;
    }
    return Some(value);
}

fn get_api_url() -> String {
    let url: Option<String> = get_config("API_URL", option_env!("API_URL"));
    let url: String = url.unwrap_or_else(|| DEFAULT_API_URL.to_string());

    return url.trim_end_matches('/').to_string();
}

fn get_secret() -> Result<String, String> {
    let secret: Option<String> = get_config("SUPER_SECRET_CODE", option_env!("SUPER_SECRET_CODE"));
    return secret.ok_or_else(|| String::from("SUPER_SECRET_CODE is not set, check the .env file"));
}

// The access token only changes once a second and can only be used once.
// If a request was already sent this second, wait for the next one.
fn next_unix_time() -> u64 {
    // If another thread panicked the time is still valid, so it's safe to keep going
    let mut last_time = LAST_TIME.lock().unwrap_or_else(|e| e.into_inner());

    while global::get_unix_time().as_secs() == *last_time {
        std::thread::sleep(TIME_CHECK_INTERVAL);
    }

    *last_time = global::get_unix_time().as_secs();
    return *last_time;
}

// The send() function is used to send a request to our api. It returns the
// response body, or a message that can be shown to the user if it failed.
pub fn send(method: Method, path: &str, bearer: &str, body: &Value) -> Result<Value, String> {
    let url: String = format!("{}{path}", get_api_url());
    let secret: String = get_secret()?;

    // Generate a new access token
    let access_token: String = auth::generate_access_token(bearer, next_unix_time(), &secret);

    // Send the http request
    let resp: Response = CLIENT
        .request(method, url)
        .timeout(REQUEST_TIMEOUT)
        .header("authorization", bearer)
        .header("access_token", access_token)
        .json(body)
        .send()
        .map_err(|_| "Could not connect to the Reborn server")?;
    return read_response(resp);
}

// Get the response body, or the error message from the server
fn read_response(resp: Response) -> Result<Value, String> {
    let success: bool = resp.status().is_success();
    let body: Value = resp.json().unwrap_or_default();

    if success {
        return Ok(body);
    }

    let message: &str = body["response"]
        .as_str()
        .unwrap_or("The Reborn server returned an error");
    return Err(message.to_string());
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
        assert_eq!(
            get_config("REBORN_NOT_SET", Some("built in")).as_deref(),
            Some("built in")
        );
        assert_eq!(get_config("REBORN_NOT_SET", Some("")), None);
        assert_eq!(get_config("REBORN_NOT_SET", None), None);
    }
}
