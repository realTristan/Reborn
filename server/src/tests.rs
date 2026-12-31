use crate::lib::{
    address::TrustedProxies,
    discord::Discord,
    handlers::Database,
    hash::Hasher,
    services::{Secrets, Services},
    utils,
};
use crate::routes::{self, MAX_MESSAGE_SIZE};
use actix_web::{
    App, HttpRequest, HttpResponse, HttpServer,
    http::{Method, StatusCode, header::HeaderValue},
    middleware::NormalizePath,
    web,
};
use serde_json::{Value, json};
use std::sync::Mutex;

const SECRET: &str = "secret";
const DISCORD_TOKEN: &str = "discord token";

// The tests use X-Forwarded-For to send requests from different addresses
const PROXY: &str = "127.0.0.1";
const HOME: &str = "1.1.1.1";
const ANY_PORT: &str = "127.0.0.1:0";

// The fake discord api returns an error for these channels
const MISSING_CHANNEL: i64 = 404;
const BUSY_CHANNEL: i64 = 503;

// The first message in this channel has to wait
const LIMITED_CHANNEL: i64 = 429;

// A message that was sent to the fake discord api
struct SentMessage {
    path: String,
    form: String,
}

type LastMessage = web::Data<Mutex<Option<SentMessage>>>;

async fn fake_discord_endpoint(
    req: HttpRequest,
    body: web::Bytes,
    last: LastMessage,
) -> HttpResponse {
    let path: String = req.path().to_string();
    if path.contains(&format!("/{MISSING_CHANNEL}/")) {
        return HttpResponse::NotFound().finish();
    }

    if path.contains(&format!("/{BUSY_CHANNEL}/")) {
        return HttpResponse::ServiceUnavailable().finish();
    }

    let is_first: bool = last.lock().unwrap().is_none();
    if is_first && path.contains(&format!("/{LIMITED_CHANNEL}/")) {
        *last.lock().unwrap() = Some(SentMessage {
            path,
            form: String::new(),
        });
        return HttpResponse::TooManyRequests()
            .insert_header(("Retry-After", "0.2"))
            .finish();
    }

    let form: String = String::from_utf8_lossy(&body).to_string();
    *last.lock().unwrap() = Some(SentMessage { path, form });
    return HttpResponse::Ok().finish();
}

// Start a fake discord api and return its url
fn start_fake_discord(last: LastMessage) -> String {
    let server = HttpServer::new(move || {
        App::new()
            .app_data(last.clone())
            .app_data(web::PayloadConfig::new(MAX_MESSAGE_SIZE))
            .default_service(web::to(fake_discord_endpoint))
    });
    let server = server.workers(1).bind(ANY_PORT).unwrap();
    let url: String = format!("http://{}", server.addrs()[0]);

    actix_web::rt::spawn(server.run());
    return url;
}

// Start the api with the database and return its url
fn start_api(discord_url: &str, db: Database) -> String {
    let services = web::Data::new(Services::new(
        db,
        Discord::new(discord_url, DISCORD_TOKEN.to_string()).unwrap(),
        Hasher::new([0; 32]),
        TrustedProxies::parse(PROXY).unwrap(),
        Secrets::new(SECRET.to_string(), DISCORD_TOKEN),
    ));

    let server = HttpServer::new(move || {
        App::new()
            .app_data(services.clone())
            .configure(routes::configure)
            .wrap(NormalizePath::trim())
    });
    let server = server.workers(1).bind(ANY_PORT).unwrap();
    let url: String = format!("http://{}", server.addrs()[0]);

    actix_web::rt::spawn(server.run());
    return url;
}

// Sends requests to the api
struct TestApi {
    client: reqwest::Client,
    url: String,
    db: Database,
    last_message: LastMessage,

    // The time of the next access token
    time: u64,

    // The ip address that the requests are sent from
    address: String,
}

// The bearers are a hash of the hardware or discord id
fn create_bearer(id: &str) -> String {
    return sha256::digest(id);
}

// Create the hashes of the parts like the program does
fn create_hardware(names: [&str; 5]) -> Value {
    let parts = names.map(sha256::digest);
    return json!({
        "board": parts[0],
        "bios": parts[1],
        "disk": parts[2],
        "windows": parts[3],
        "network": parts[4]
    });
}

impl TestApi {
    async fn new() -> Self {
        let last_message: LastMessage = web::Data::new(Mutex::new(None));
        let discord_url: String = start_fake_discord(last_message.clone());
        let db = Database::in_memory().await;

        return Self {
            client: reqwest::Client::builder().no_proxy().build().unwrap(),
            url: start_api(&discord_url, db.clone()),
            db,
            last_message,
            time: utils::get_time().as_secs(),
            address: HOME.to_string(),
        };
    }

    // An access token only works once, so use a different time for every request
    fn create_access_token(&mut self, bearer: &str, secret: &str) -> HeaderValue {
        let token: String = sha256::digest(format!("{bearer}:{}:{secret}", self.time));
        self.time -= 1;

        // They can't be older than a few seconds
        if utils::get_time().as_secs() - self.time > 6 {
            self.time = utils::get_time().as_secs();
        }
        return HeaderValue::from_str(&token).unwrap();
    }

    async fn send_with_token(
        &self,
        method: Method,
        path: &str,
        bearer: &str,
        access_token: HeaderValue,
        body: Value,
    ) -> (StatusCode, Value) {
        let method = reqwest::Method::from_bytes(method.as_str().as_bytes()).unwrap();

        let resp = self
            .client
            .request(method, format!("{}{path}", self.url))
            .header("authorization", bearer)
            .header("access_token", access_token.as_bytes())
            .header("X-Forwarded-For", &self.address)
            .body(body.to_string())
            .send()
            .await
            .unwrap();

        let status = StatusCode::from_u16(resp.status().as_u16()).unwrap();
        return (status, resp.json().await.unwrap_or_default());
    }

    // Send a request like the program of a player
    async fn send(
        &mut self,
        method: Method,
        path: &str,
        user: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let bearer: String = create_bearer(user);
        let access_token = self.create_access_token(&bearer, SECRET);
        return self
            .send_with_token(method, path, &bearer, access_token, body)
            .await;
    }

    // Send a request like the discord bot
    async fn send_as_bot(
        &mut self,
        method: Method,
        path: &str,
        user: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let secret: String = Secrets::new(String::new(), DISCORD_TOKEN).bot;
        let bearer: String = create_bearer(user);
        let access_token = self.create_access_token(&bearer, &secret);
        return self
            .send_with_token(method, path, &bearer, access_token, body)
            .await;
    }

    // Create a vac token for a channel
    async fn create_token(&mut self, host: &str, channel: i64) -> String {
        let body = json!({"channel": channel});
        let (status, body) = self.send_as_bot(Method::PUT, "/token/", host, body).await;

        assert_eq!(status, StatusCode::OK);
        return body["token"].as_str().unwrap().to_string();
    }

    async fn register(&mut self, name: &str, hardware: Value) -> StatusCode {
        let body = json!({
            "identifier": create_bearer(name),
            "username": name,
            "hardware": hardware
        });
        return self
            .send(Method::PUT, "/account/register", name, body)
            .await
            .0;
    }

    async fn login(&mut self, name: &str, hardware: Value) -> (StatusCode, Value) {
        let body = json!({"identifier": create_bearer(name), "hardware": hardware});
        return self.send(Method::POST, "/account/login", name, body).await;
    }

    // Start a session and return the codes of what the server found
    async fn start(&mut self, name: &str, token: &str, hardware: Value) -> Vec<String> {
        let path: String = format!("/session/{token}");
        let body = json!({"content": "started", "hardware": hardware});
        let (status, body) = self.send(Method::PUT, &path, name, body).await;

        assert_eq!(status, StatusCode::OK, "{body}");
        return get_codes(&body);
    }

    async fn send_message(&mut self, name: &str, token: &str) -> Vec<String> {
        let path: String = format!("/message/{token}");
        let body = json!({"content": "hi"});
        let (status, body) = self.send(Method::POST, &path, name, body).await;

        assert_eq!(status, StatusCode::OK, "{body}");
        return get_codes(&body);
    }
}

fn get_codes(body: &Value) -> Vec<String> {
    let findings: &Vec<Value> = body["findings"].as_array().unwrap();
    return findings
        .iter()
        .map(|finding| finding["code"].as_str().unwrap().to_string())
        .collect();
}

const PARTS: [&str; 5] = ["board", "bios", "disk", "windows", "network"];
const OTHER_PARTS: [&str; 5] = ["board2", "bios2", "disk2", "windows2", "network2"];

#[actix_web::test]
async fn register_and_login() {
    let mut api = TestApi::new().await;

    let (status, body) = api.login("tristan", json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["response"], "Invalid user");

    let status = api.register("tristan", create_hardware(PARTS)).await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = api.login("tristan", create_hardware(PARTS)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["username"], "tristan");
}

#[actix_web::test]
async fn rejects_invalid_accounts() {
    let mut api = TestApi::new().await;

    // The hwid has to be the same as the authorization header
    let login = json!({"identifier": create_bearer("someone else")});
    let (status, body) = api
        .send(Method::POST, "/account/login", "tristan", login)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["response"], "Invalid request");

    let status = api.register("@everyone", json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[actix_web::test]
async fn requires_an_access_token() {
    let mut api = TestApi::new().await;
    let not_utf8 = HeaderValue::from_bytes(b"\xff").unwrap();
    let bearer = create_bearer("new user");

    let endpoints = [
        (Method::PUT, "/account/register"),
        (Method::POST, "/account/login"),
        (Method::PUT, "/session/a"),
        (Method::POST, "/session/a/stop"),
        (Method::POST, "/message/a"),
        (Method::PUT, "/token"),
        (Method::GET, "/token/a"),
        (Method::DELETE, "/token/a"),
    ];

    for (method, path) in endpoints {
        let (status, body) = api
            .send_with_token(method, path, &bearer, not_utf8.clone(), json!({}))
            .await;

        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
        assert_eq!(body["response"], "Invalid request", "{path}");
    }

    // The bearer has to be a hash
    let access_token = api.create_access_token("name", SECRET);
    let (status, _) = api
        .send_with_token(
            Method::POST,
            "/account/login",
            "name",
            access_token,
            json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// Every player has the secret of the program, so it can't be allowed to
// create tokens. The bot would send messages to any channel with those
#[actix_web::test]
async fn players_can_not_create_tokens() {
    let mut api = TestApi::new().await;
    let channel = json!({"channel": 5});

    let (status, body) = api
        .send(Method::PUT, "/token", "player", channel.clone())
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["response"], "Invalid request");

    let (status, _) = api
        .send_as_bot(Method::PUT, "/token", "host", channel)
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[actix_web::test]
async fn tokens() {
    let mut api = TestApi::new().await;

    let invalid_channel = json!({"channel": "5"});
    let (status, _) = api
        .send_as_bot(Method::PUT, "/token", "host", invalid_channel)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let token: String = api.create_token("host", 5).await;
    let path: String = format!("/token/{token}");

    let (_, body) = api.send_as_bot(Method::GET, &path, "host", json!({})).await;
    assert_eq!(body["channel"], 5);

    // Only the creator can delete the token
    let expected = [
        ("user", StatusCode::BAD_REQUEST),
        ("host", StatusCode::OK),
        ("host", StatusCode::BAD_REQUEST),
    ];
    for (user, expected_status) in expected {
        let (status, _) = api
            .send_as_bot(Method::DELETE, &path, user, json!({}))
            .await;
        assert_eq!(status, expected_status, "{user}");
    }
}

#[actix_web::test]
async fn sends_messages() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", 5).await;
    api.register("tristan", json!({})).await;

    // A screenshot is larger than the default limit of actix
    let image: String = format!("data:image/png;base64,{}", "AAAA".repeat(1024 * 1024));
    let message = json!({
        "embeds": [{"description": "User: someone else"}],
        "attachments": [{"name": "screenshot.png", "url": image}]
    });

    let path: String = format!("/message/{token}");
    let (status, _) = api.send(Method::POST, &path, "tristan", message).await;
    assert_eq!(status, StatusCode::OK);

    let sent = api.last_message.lock().unwrap().take().unwrap();
    assert_eq!(sent.path, "/channels/5/messages");
    assert!(sent.form.contains("name=\"payload_json\""));
    assert!(
        sent.form
            .contains("name=\"files[0]\"; filename=\"screenshot.png\"")
    );

    // The host always sees the real account
    assert!(sent.form.contains("\"author\":{\"name\":\"tristan\"}"));
}

#[actix_web::test]
async fn messages_require_an_account_and_token() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", 5).await;
    let message = json!({"content": "hi"});

    let path: String = format!("/message/{token}");
    let (_, body) = api
        .send(Method::POST, &path, "tristan", message.clone())
        .await;
    assert_eq!(body["response"], "Invalid user");

    api.register("tristan", json!({})).await;
    let (status, body) = api
        .send(Method::POST, "/message/abc", "tristan", message)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["response"], "Token invalid or expired");
}

#[actix_web::test]
async fn discord_errors_are_returned() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", MISSING_CHANNEL).await;
    api.register("tristan", json!({})).await;

    let path: String = format!("/message/{token}");
    let message = json!({"content": "hi"});
    let (status, body) = api.send(Method::POST, &path, "tristan", message).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["response"],
        "The bot can't send messages to the channel of this token"
    );
}

// The program only tries again if the server says that it can work later
#[actix_web::test]
async fn offline_discord_can_be_tried_again() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", BUSY_CHANNEL).await;
    api.register("tristan", json!({})).await;

    let path: String = format!("/message/{token}");
    let message = json!({"content": "hi"});
    let (status, body) = api.send(Method::POST, &path, "tristan", message).await;

    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(body["response"], "Discord is not available");
}

// Discord only accepts a few messages at once, and everyone in a
// tournament starts at the same time. The message is sent again right away
#[actix_web::test]
async fn waits_for_the_rate_limit_of_discord() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", LIMITED_CHANNEL).await;
    api.register("tristan", json!({})).await;
    api.send_message("tristan", &token).await;

    let sent = api.last_message.lock().unwrap().take().unwrap();
    assert!(sent.form.contains("\"author\":{\"name\":\"tristan\"}"));
}

#[actix_web::test]
async fn hardware_changes() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", 5).await;
    api.register("tristan", create_hardware(PARTS)).await;

    let findings = api.start("tristan", &token, create_hardware(PARTS)).await;
    assert!(findings.is_empty());

    let mut upgraded = PARTS;
    upgraded[4] = "new network card";
    let findings = api
        .start("tristan", &token, create_hardware(upgraded))
        .await;
    assert!(findings.is_empty());

    let findings = api
        .start("tristan", &token, create_hardware(OTHER_PARTS))
        .await;
    assert_eq!(findings, ["hardware_changed"]);
}

// Logging in after the change can't hide it from the host
#[actix_web::test]
async fn hardware_changes_before_the_login() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", 5).await;
    api.register("tristan", create_hardware(PARTS)).await;
    api.login("tristan", create_hardware(OTHER_PARTS)).await;

    let findings = api
        .start("tristan", &token, create_hardware(OTHER_PARTS))
        .await;
    assert_eq!(findings, ["hardware_changed"]);
}

#[actix_web::test]
async fn same_computer_with_another_account() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", 5).await;
    api.register("tristan", create_hardware(PARTS)).await;

    // The new account has another system id, but everything else is the same
    api.register("spoofer", create_hardware(PARTS)).await;
    let findings = api.start("spoofer", &token, create_hardware(PARTS)).await;
    assert_eq!(findings, ["same_computer"]);

    let sent = api.last_message.lock().unwrap().take().unwrap();
    assert!(sent.form.contains("Found by the server"));

    api.register("innocent", create_hardware(OTHER_PARTS)).await;
    let findings = api
        .start("innocent", &token, create_hardware(OTHER_PARTS))
        .await;
    assert!(!findings.contains(&"same_computer".to_string()));
}

// Accounts don't have any parts if the key of the hashes was lost
#[actix_web::test]
async fn accounts_without_hashes_get_them_when_they_login() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", 5).await;
    let hwid: String = create_bearer("tristan");
    api.db
        .register_user_to_database("tristan", &hwid)
        .await
        .unwrap();

    let (status, _) = api.login("tristan", create_hardware(PARTS)).await;
    assert_eq!(status, StatusCode::OK);

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM hardware")
        .fetch_one(&api.db.conn)
        .await
        .unwrap();
    assert_eq!(count, PARTS.len() as i64);

    let findings = api.start("tristan", &token, create_hardware(PARTS)).await;
    assert!(findings.is_empty());
}

// There can't be anything in the database that shows who someone is
#[actix_web::test]
async fn only_saves_keyed_hashes() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", 5).await;
    api.register("tristan", create_hardware(PARTS)).await;
    api.start("tristan", &token, create_hardware(PARTS)).await;

    let hashes: Vec<String> =
        sqlx::query_scalar("SELECT hash FROM hardware UNION SELECT hash FROM session_addresses")
            .fetch_all(&api.db.conn)
            .await
            .unwrap();
    assert_eq!(hashes.len(), PARTS.len() + 1);

    for value in PARTS.iter().chain(&[HOME]) {
        assert!(!hashes.contains(&value.to_string()));
        assert!(!hashes.contains(&sha256::digest(*value)));
    }
}

#[actix_web::test]
async fn changing_addresses() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", 5).await;
    api.register("tristan", json!({})).await;
    api.start("tristan", &token, json!({})).await;
    assert!(api.send_message("tristan", &token).await.is_empty());

    // The host is told about every new address once
    api.address = "2.2.2.2".to_string();
    assert_eq!(
        api.send_message("tristan", &token).await,
        ["address_changed"]
    );
    assert!(api.send_message("tristan", &token).await.is_empty());

    api.address = HOME.to_string();
    assert!(api.send_message("tristan", &token).await.is_empty());
}

// A computer can use both kinds of addresses, so a change of one can't hide the other
#[actix_web::test]
async fn changing_both_kinds_of_addresses() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", 5).await;
    api.register("tristan", json!({})).await;
    api.start("tristan", &token, json!({})).await;

    let addresses: [(&str, &[&str]); 4] = [
        ("2001:db8:1::1", &[]),
        ("2.2.2.2", &["address_changed"]),
        ("2001:db8:2::1", &["address_changed"]),
        ("2001:db8:3::1", &["address_changed"]),
    ];
    for (address, expected) in addresses {
        api.address = address.to_string();
        let findings = api.send_message("tristan", &token).await;
        assert_eq!(findings, expected, "{address}");
    }
}

#[actix_web::test]
async fn shared_addresses() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", 5).await;

    for name in ["first", "second"] {
        api.register(name, json!({})).await;
    }

    assert!(api.start("first", &token, json!({})).await.is_empty());
    let findings = api.start("second", &token, json!({})).await;
    assert_eq!(findings, ["address_shared"]);
    assert!(api.send_message("second", &token).await.is_empty());

    // It isn't shared anymore after the other player has stopped
    let path: String = format!("/session/{token}/stop");
    let body = json!({"content": "stopped"});
    let (status, _) = api.send(Method::POST, &path, "first", body).await;
    assert_eq!(status, StatusCode::OK);
    assert!(api.start("second", &token, json!({})).await.is_empty());
}

// The players at the new address aren't the ones that the host already knows about
#[actix_web::test]
async fn changing_to_another_shared_address() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", 5).await;

    for (name, address) in [("first", HOME), ("second", "2.2.2.2"), ("third", HOME)] {
        api.address = address.to_string();
        api.register(name, json!({})).await;
        api.start(name, &token, json!({})).await;
    }

    api.address = "2.2.2.2".to_string();
    let findings = api.send_message("third", &token).await;
    assert_eq!(findings, ["address_changed", "address_shared"]);
    assert!(api.send_message("third", &token).await.is_empty());
}
