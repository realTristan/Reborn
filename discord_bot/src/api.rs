use reqwest::Method;
use serde_json::{json, Value};
use std::{collections::HashSet, sync::Mutex, time::Duration};

// The Api struct is used to send requests to our
// private api with the bearer of a discord user
pub struct Api {
    client: reqwest::Client,
    url: String,
    secret: String,

    // The current second, and the users that already sent a request during it
    last_requests: Mutex<(u64, HashSet<u64>)>,
}

impl Api {
    pub fn new(url: &str, secret: String) -> Result<Self, reqwest::Error> {
        return Ok(Self {
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()?,
            url: url.trim_end_matches('/').to_string(),
            secret,
            last_requests: Mutex::default(),
        });
    }

    // Create a new token for the provided channel. This token is
    // used in the VAC program to send discord messages.
    pub async fn create_token(&self, user_id: u64, channel_id: u64) -> Result<String, String> {
        let body = self.send(Method::PUT, "/token", user_id, Some(json!({"channel": channel_id}))).await?;
        return match body["token"].as_str() {
            Some(token) => Ok(format!("New token: `{token}`\nIt expires in 24 hours.")),
            None => Err(String::from("Invalid response from the server")),
        };
    }

    // Delete a token that was created by the provided user
    pub async fn delete_token(&self, user_id: u64, token: &str) -> Result<String, String> {
        self.send(Method::DELETE, &token_path(token)?, user_id, None).await?;
        return Ok(String::from("Deleted token"));
    }

    // Get the data of a token
    pub async fn token_info(&self, user_id: u64, token: &str) -> Result<String, String> {
        let body = self.send(Method::GET, &token_path(token)?, user_id, None).await?;
        return Ok(format_info(&body));
    }

    // The access token of an user only changes once a second and can only be
    // used once. If they already sent a request this second, wait for the next one.
    async fn next_unix_time(&self, user_id: u64) -> u64 {
        loop {
            let time: u64 = unix_time();
            {
                let mut last = self.last_requests.lock().unwrap_or_else(|e| e.into_inner());
                if last.0 != time {
                    *last = (time, HashSet::new());
                }
                if last.1.insert(user_id) {
                    return time;
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    // Send a request to the api and return the response body,
    // or the reason why the request failed
    async fn send(&self, method: Method, path: &str, user_id: u64, body: Option<Value>) -> Result<Value, String> {
        // Get the bearer token for the discord user
        let bearer: String = sha256::digest(user_id.to_string());
        let time: u64 = self.next_unix_time(user_id).await;
        let mut req = self.client
            .request(method, format!("{}{path}", self.url))
            .header("access_token", generate_access_token(&bearer, time, &self.secret))
            .header("authorization", bearer);
        if let Some(body) = body {
            req = req.json(&body);
        }

        let resp = req.send().await.map_err(|e| {
            eprintln!("Failed to send request: {e}");
            String::from("The Reborn server is not available")
        })?;
        let success: bool = resp.status().is_success();
        let body: Value = resp.json().await.unwrap_or_default();
        return match success {
            true => Ok(body),
            false => Err(body["response"].as_str().unwrap_or("The Reborn server returned an error").to_string()),
        };
    }
}

// The path of a token. The token is typed by an user, so
// make sure that it can't be used to access another endpoint
fn token_path(token: &str) -> Result<String, String> {
    let token: &str = token.trim();
    return match token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
        true => Ok(format!("/token/{token}")),
        false => Err(String::from("Invalid token")),
    };
}

// Format the token data as a discord message
fn format_info(body: &Value) -> String {
    let expires_in: i64 = body["expires_in"].as_i64().unwrap_or(0) / 60000;
    return format!(
        "Channel: <#{}>\nCreated: <t:{}:f>\nExpires in: {} hours and {} minutes",
        body["channel"], body["created_at"].as_i64().unwrap_or(0) / 1000, expires_in / 60, expires_in % 60
    );
}

// Get the time in seconds since the unix epoch
fn unix_time() -> u64 {
    return std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default().as_secs();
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

    #[test]
    fn access_token() {
        // The program and server have to generate the same token
        assert_eq!(
            generate_access_token("bearer", 100, "secret"),
            sha256::digest("bearer:100:secret")
        );
    }

    #[test]
    fn token_paths() {
        let token = "a1".repeat(32);
        assert_eq!(token_path(&format!(" {token} ")), Ok(format!("/token/{token}")));
        for token in ["", "abc", "../account/login", &"g".repeat(64), &"é".repeat(32)] {
            assert!(token_path(token).is_err(), "{token}");
        }
    }

    #[test]
    fn info() {
        assert_eq!(
            format_info(&json!({"channel": 5, "created_at": 1700000000000_i64, "expires_in": 5400000})),
            "Channel: <#5>\nCreated: <t:1700000000:f>\nExpires in: 1 hours and 30 minutes"
        );
    }

    #[tokio::test]
    async fn times_are_not_reused() {
        let api = Api::new("http://127.0.0.1:1", String::from("secret")).unwrap();
        assert_ne!(api.next_unix_time(1).await, api.next_unix_time(1).await);
    }

    #[tokio::test]
    async fn server_not_running() {
        let api = Api::new("http://127.0.0.1:1/", String::from("secret")).unwrap();
        assert_eq!(api.create_token(1, 2).await, Err(String::from("The Reborn server is not available")));
    }
}
