use super::{auth, global};
use reqwest::blocking::{Client, Response};
use reqwest::header::DATE;
use reqwest::{Method, StatusCode};
use serde_json::Value;
use std::fmt::{self, Display, Formatter};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

const DEFAULT_API_URL: &str = "http://localhost:8080";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

// A report with a large screenshot has to fit in this with an upload speed of 1 Mbit/s
const REQUEST_TIMEOUT: Duration = Duration::from_secs(90);

const OFFLINE: &str = "Could not connect to the Reborn server";
const WRONG_CLOCK: &str = "The clock of your computer is wrong. Turn on \"Set time automatically\" in the Windows settings and try again";
const INVALID_RESPONSE: &str = "The Reborn server returned an error";

// The response of the server when it doesn't accept the access token
const INVALID_REQUEST: &str = "Invalid request";

// If the clock is this many seconds off, the server doesn't accept the access tokens
const MAX_CLOCK_DIFFERENCE: i64 = 3;

// How often to check whether the next second has started
const TIME_CHECK_INTERVAL: Duration = Duration::from_millis(50);

static CLIENT: LazyLock<Client> = LazyLock::new(create_client);

// The time that was used for the last access token
static LAST_TIME: Mutex<u64> = Mutex::new(0);

// How many seconds the clock of the server is ahead of this computer
static CLOCK_OFFSET: AtomicI64 = AtomicI64::new(0);

// Why a request failed. The message can be shown to the user
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    // The server can't be reached or has a problem, so try again later
    Unavailable(String),
    // The server doesn't accept the request, so trying again won't help
    Rejected(String),
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        return match self {
            Self::Unavailable(message) | Self::Rejected(message) => f.write_str(message),
        };
    }
}

fn create_client() -> Client {
    let client = Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .build();

    // This only fails if Windows has no TLS support
    return client.unwrap_or_default();
}

// The get_config() function is used to get a value from the environment (or
// the .env file). If it isn't set, use the value from when the program was built
fn get_config(name: &str, built_in: Option<&str>) -> Option<String> {
    let value: String = std::env::var(name).unwrap_or_default();
    return find_value([&value, built_in.unwrap_or_default()]);
}

// Get the first value that isn't empty, such as an unused line of the .env file
fn find_value(values: [&str; 2]) -> Option<String> {
    let value = values.into_iter().find(|value| !value.trim().is_empty())?;
    return Some(value.to_string());
}

fn get_api_url() -> String {
    let url: Option<String> = get_config("API_URL", option_env!("API_URL"));
    let url: String = url.unwrap_or_else(|| DEFAULT_API_URL.to_string());

    return url.trim_end_matches('/').to_string();
}

fn get_secret() -> Result<String, Error> {
    let secret: Option<String> = get_config("SUPER_SECRET_CODE", option_env!("SUPER_SECRET_CODE"));
    return secret.ok_or_else(|| {
        Error::Rejected(String::from(
            "SUPER_SECRET_CODE is not set, check the .env file",
        ))
    });
}

// Get the time of the server in seconds since the unix epoch
fn get_server_time() -> u64 {
    let offset: i64 = CLOCK_OFFSET.load(Ordering::Relaxed);
    return global::get_unix_time()
        .as_secs()
        .saturating_add_signed(offset);
}

// Use the time of the server from now on. Returns false if the time was already correct
fn update_clock(date: Option<&str>) -> bool {
    let Some(server_time) = date.and_then(parse_date) else {
        return false;
    };

    let difference: i64 = server_time - get_server_time() as i64;
    if difference.abs() < MAX_CLOCK_DIFFERENCE {
        return false;
    }
    CLOCK_OFFSET.fetch_add(difference, Ordering::Relaxed);
    return true;
}

// Parse the Date header, such as "Sat, 28 Jan 2023 15:46:13 GMT"
fn parse_date(date: &str) -> Option<i64> {
    let date = jiff::fmt::rfc2822::parse(date).ok()?;
    return Some(date.timestamp().as_second());
}

// The access token only changes once a second and can only be used once.
// If a request was already sent this second, wait for the next one.
fn next_unix_time() -> u64 {
    // If another thread panicked the time is still valid, so it's safe to keep going
    let mut last_time = LAST_TIME.lock().unwrap_or_else(|e| e.into_inner());

    while get_server_time() == *last_time {
        std::thread::sleep(TIME_CHECK_INTERVAL);
    }

    *last_time = get_server_time();
    return *last_time;
}

// The send() function is used to send a request to our api. It
// returns the response body. If the server didn't accept the access token, it's sent
// again with a new one. The clock of this computer can be wrong, or another
// computer with the same hardware id sent a request during the same second.
pub fn send(method: Method, path: &str, bearer: &str, body: &Value) -> Result<Value, Error> {
    let resp: Response = send_request(method.clone(), path, bearer, body)?;
    let is_clock_wrong: bool = update_clock(get_date(&resp).as_deref());
    let result = read_response(resp);

    if !is_invalid_request(&result) {
        return result;
    }

    let result = read_response(send_request(method, path, bearer, body)?);
    if is_clock_wrong && is_invalid_request(&result) {
        return Err(Error::Rejected(WRONG_CLOCK.to_string()));
    }
    return result;
}

fn send_request(method: Method, path: &str, bearer: &str, body: &Value) -> Result<Response, Error> {
    let url: String = format!("{}{path}", get_api_url());
    let secret: String = get_secret()?;

    // Generate a new access token
    let access_token: String = auth::generate_access_token(bearer, next_unix_time(), &secret);

    // Send the http request
    return CLIENT
        .request(method, url)
        .header("authorization", bearer)
        .header("access_token", access_token)
        .json(body)
        .send()
        .map_err(|_| Error::Unavailable(OFFLINE.to_string()));
}

fn get_date(resp: &Response) -> Option<String> {
    let date = resp.headers().get(DATE)?.to_str().ok()?;
    return Some(date.to_string());
}

fn is_invalid_request(result: &Result<Value, Error>) -> bool {
    return match result {
        Err(Error::Rejected(message)) => message == INVALID_REQUEST,
        _ => false,
    };
}

// Get the response body, or the error message from the server
fn read_response(resp: Response) -> Result<Value, Error> {
    let status: StatusCode = resp.status();
    let body = resp.json::<Value>();

    // The login page of a public Wi-Fi network also returns a successful response
    if status.is_success() {
        return body.map_err(|_| Error::Unavailable(INVALID_RESPONSE.to_string()));
    }

    let body: Value = body.unwrap_or_default();
    let message: String = body["response"]
        .as_str()
        .unwrap_or(INVALID_RESPONSE)
        .to_string();
    if can_try_again(status) {
        return Err(Error::Unavailable(message));
    }
    return Err(Error::Rejected(message));
}

fn can_try_again(status: StatusCode) -> bool {
    return status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    // This is a single test because the clock is shared with the other tests
    #[test]
    fn clock() {
        assert_ne!(next_unix_time(), next_unix_time());

        assert_eq!(
            parse_date("Sat, 28 Jan 2023 15:46:13 GMT"),
            Some(1674920773)
        );
        assert!(!update_clock(None));
        assert!(!update_clock(Some("not a date")));

        // The clock of this computer is years ahead of the server
        assert!(update_clock(Some("Sat, 28 Jan 2023 15:46:13 GMT")));
        assert!(get_server_time().abs_diff(1674920773) <= 1);
        assert!(!update_clock(Some("Sat, 28 Jan 2023 15:46:13 GMT")));
        CLOCK_OFFSET.store(0, Ordering::Relaxed);
    }

    #[test]
    fn config() {
        assert_eq!(
            get_config("REBORN_NOT_SET", Some("built in")).as_deref(),
            Some("built in")
        );
        assert_eq!(get_config("REBORN_NOT_SET", Some("")), None);
        assert_eq!(get_config("REBORN_NOT_SET", None), None);
        assert_eq!(find_value([" ", "built in"]).as_deref(), Some("built in"));
        assert_eq!(find_value(["set", "built in"]).as_deref(), Some("set"));
    }

    // Start a server that returns the response once, and read it
    fn read_raw(raw: &'static str) -> Result<Value, Error> {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());

        let thread = std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let _ = stream.read(&mut [0; 1024]);
            stream.write_all(raw.as_bytes()).unwrap();
        });

        let client = Client::builder().no_proxy().build().unwrap();
        let resp = client.get(url).send().unwrap();
        thread.join().unwrap();
        return read_response(resp);
    }

    #[test]
    fn responses() {
        let ok = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}";
        assert_eq!(read_raw(ok), Ok(serde_json::json!({})));

        // The report didn't arrive, so it has to be sent again
        let other_website = "HTTP/1.1 200 OK\r\ncontent-length: 6\r\n\r\n<html>";
        assert!(matches!(
            read_raw(other_website),
            Err(Error::Unavailable(_))
        ));

        let rejected = "HTTP/1.1 400 Bad Request\r\ncontent-length: 0\r\n\r\n";
        assert!(matches!(read_raw(rejected), Err(Error::Rejected(_))));
    }
}
