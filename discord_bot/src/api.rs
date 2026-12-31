use reqwest::{Method, Response};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

// How often to check whether the next second has started
const TIME_CHECK_INTERVAL: Duration = Duration::from_millis(50);

// The vac tokens are a sha256 hash
const TOKEN_LENGTH: usize = 64;

const MILLIS_PER_SECOND: i64 = 1000;

// The users that already sent a request during the current second
#[derive(Default)]
struct LastRequests {
    time: u64,
    users: HashSet<u64>,
}

impl LastRequests {
    // Returns false if the user already sent a request at the provided time
    fn add(&mut self, user_id: u64, time: u64) -> bool {
        if self.time != time {
            self.time = time;
            self.users.clear();
        }
        return self.users.insert(user_id);
    }
}

// The Api struct is used to send requests to our
// private api with the bearer of a discord user
pub struct Api {
    client: reqwest::Client,
    url: String,
    secret: String,
    last_requests: Mutex<LastRequests>,
}

impl Api {
    pub fn new(url: &str, discord_token: &str) -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()?;

        return Ok(Self {
            client,
            url: url.trim_end_matches('/').to_string(),
            secret: create_secret(discord_token),
            last_requests: Mutex::default(),
        });
    }

    // Create a new token for the provided channel. This token is
    // used in the VAC program to send discord messages.
    pub async fn create_token(&self, user_id: u64, channel_id: u64) -> Result<String, String> {
        let body: Value = json!({"channel": channel_id});
        let resp: Value = self
            .send(Method::PUT, "/token", user_id, Some(body))
            .await?;

        let token: &str = resp["token"]
            .as_str()
            .ok_or("Invalid response from the server")?;
        return Ok(format!(
            "New token: `{token}`\nGive this to the players. Their reports are sent to this channel for the next 24 hours, so the bot needs the Send Messages, Embed Links and Attach Files permissions in here."
        ));
    }

    // Delete a token that was created by the provided user
    pub async fn delete_token(&self, user_id: u64, token: &str) -> Result<String, String> {
        let path: String = get_token_path(token)?;
        self.send(Method::DELETE, &path, user_id, None).await?;
        return Ok(String::from("Deleted token"));
    }

    // Get the data of a token
    pub async fn token_info(&self, user_id: u64, token: &str) -> Result<String, String> {
        let path: String = get_token_path(token)?;
        let resp: Value = self.send(Method::GET, &path, user_id, None).await?;
        return Ok(format_info(&resp));
    }

    // The access token of an user only changes once a second and can only be
    // used once. If they already sent a request this second, wait for the next one.
    async fn next_unix_time(&self, user_id: u64) -> u64 {
        loop {
            let time: u64 = get_unix_time();

            if self.add_request(user_id, time) {
                return time;
            }
            tokio::time::sleep(TIME_CHECK_INTERVAL).await;
        }
    }

    // This is a separate function so that the lock isn't kept while waiting
    fn add_request(&self, user_id: u64, time: u64) -> bool {
        // If another thread panicked the data is still valid, so it's safe to keep going
        let mut last_requests = self.last_requests.lock().unwrap_or_else(|e| e.into_inner());
        return last_requests.add(user_id, time);
    }

    // Send a request to the api and return the response body,
    // or the reason why the request failed
    async fn send(
        &self,
        method: Method,
        path: &str,
        user_id: u64,
        body: Option<Value>,
    ) -> Result<Value, String> {
        // Get the bearer token for the discord user
        let bearer: String = sha256::digest(user_id.to_string());
        let time: u64 = self.next_unix_time(user_id).await;
        let access_token: String = generate_access_token(&bearer, time, &self.secret);

        let mut req = self
            .client
            .request(method, format!("{}{path}", self.url))
            .header("access_token", access_token)
            .header("authorization", bearer);

        if let Some(body) = body {
            req = req.json(&body);
        }

        return match req.send().await {
            Ok(resp) => read_response(resp).await,
            Err(e) => {
                eprintln!("Failed to send request: {e}");
                Err(String::from("The Reborn server is not available"))
            }
        };
    }
}

// Get the response body, or the error message from the server
async fn read_response(resp: Response) -> Result<Value, String> {
    let success: bool = resp.status().is_success();
    let body: Value = resp.json().await.unwrap_or_default();

    if success {
        return Ok(body);
    }

    let message: &str = body["response"]
        .as_str()
        .unwrap_or("The Reborn server returned an error");
    return Err(message.to_string());
}

// The server creates the same secret. It isn't the one from the
// program, because every player could create tokens with that
fn create_secret(discord_token: &str) -> String {
    return sha256::digest(format!("reborn:bot:{discord_token}"));
}

// The path of a token. The token is typed by an user, so
// make sure that it can't be used to access another endpoint
fn get_token_path(token: &str) -> Result<String, String> {
    let token: &str = token.trim();
    let is_hex: bool = token.chars().all(|c| c.is_ascii_hexdigit());

    if token.len() != TOKEN_LENGTH || !is_hex {
        return Err(String::from("Invalid token"));
    }
    return Ok(format!("/token/{token}"));
}

// Format the token data as a discord message
fn format_info(body: &Value) -> String {
    let channel: &Value = &body["channel"];
    let created_at: i64 = body["created_at"].as_i64().unwrap_or(0) / MILLIS_PER_SECOND;

    let expires_in: i64 = body["expires_in"].as_i64().unwrap_or(0) / MILLIS_PER_SECOND;
    let expires_at: i64 = get_unix_time() as i64 + expires_in;

    let lines = [
        format!("Channel: <#{channel}>"),
        format!("Created: <t:{created_at}:f>"),
        format!("Expires: <t:{expires_at}:R>"),
    ];
    return lines.join("\n");
}

// Get the time in seconds since the unix epoch
fn get_unix_time() -> u64 {
    return SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
}

// The generate_access_token function is used to generate
// a new access token for interacting with our API that
// we privated. This is used to prevent attackers from abusing
// our API.
fn generate_access_token(bearer: &str, time: u64, secret: &str) -> String {
    return sha256::digest(format!("{bearer}:{time}:{secret}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    // Nothing is running on this port
    const OFFLINE_URL: &str = "http://127.0.0.1:1/";

    fn create_api() -> Api {
        return Api::new(OFFLINE_URL, "discord token").unwrap();
    }

    #[test]
    fn access_token() {
        // The program and server have to generate the same token
        assert_eq!(
            generate_access_token("bearer", 100, "secret"),
            sha256::digest("bearer:100:secret")
        );
    }

    // The server has the same test
    #[test]
    fn secret() {
        assert_eq!(
            create_secret("discord token"),
            sha256::digest("reborn:bot:discord token")
        );
    }

    #[test]
    fn token_paths() {
        let token = "a1".repeat(32);
        let path = get_token_path(&format!(" {token} "));
        assert_eq!(path, Ok(format!("/token/{token}")));

        let not_hex = "g".repeat(TOKEN_LENGTH);
        let not_ascii = "é".repeat(TOKEN_LENGTH / 2);

        for token in ["", "abc", "../account/login", &not_hex, &not_ascii] {
            assert!(get_token_path(token).is_err(), "{token}");
        }
    }

    #[test]
    fn info() {
        let body = json!({
            "channel": 5,
            "created_at": 1700000000000_i64,
            "expires_in": MILLIS_PER_SECOND
        });
        let info = format_info(&body);

        // Discord shows how long it takes until this time
        assert!(info.starts_with("Channel: <#5>\nCreated: <t:1700000000:f>\nExpires: <t:"));
        assert!(info.ends_with(":R>"));
    }

    #[tokio::test]
    async fn times_are_not_reused() {
        let api = create_api();
        let first = api.next_unix_time(1).await;
        let second = api.next_unix_time(1).await;
        assert_ne!(first, second);
    }

    #[tokio::test]
    async fn server_not_running() {
        let error = create_api().create_token(1, 2).await.unwrap_err();
        assert_eq!(error, "The Reborn server is not available");
    }
}
