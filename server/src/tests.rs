use crate::lib::{auth::Auth, discord::Discord, handlers::Database, utils};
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
const ANY_PORT: &str = "127.0.0.1:0";

// The fake discord api returns an error for this channel
const MISSING_CHANNEL: i64 = 404;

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

// Start the api with a database in memory and return its url
async fn start_api(discord_url: &str) -> String {
    let db = web::Data::new(Database::in_memory().await);
    let auth = web::Data::new(Auth::new(SECRET.to_string()));
    let discord = web::Data::new(Discord::new(discord_url, "token".to_string()).unwrap());

    let server = HttpServer::new(move || {
        App::new()
            .app_data(db.clone())
            .app_data(auth.clone())
            .app_data(discord.clone())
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
    last_message: LastMessage,

    // The time of the next access token
    time: u64,
}

impl TestApi {
    async fn new() -> Self {
        let last_message: LastMessage = web::Data::new(Mutex::new(None));
        let discord_url: String = start_fake_discord(last_message.clone());

        return Self {
            client: reqwest::Client::builder().no_proxy().build().unwrap(),
            url: start_api(&discord_url).await,
            last_message,
            time: utils::get_time().as_secs(),
        };
    }

    // An access token only works once, so use a different time for every request
    fn create_access_token(&mut self, bearer: &str) -> HeaderValue {
        let token: String = sha256::digest(format!("{bearer}:{}:{SECRET}", self.time));
        self.time -= 1;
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
            .body(body.to_string())
            .send()
            .await
            .unwrap();

        let status = StatusCode::from_u16(resp.status().as_u16()).unwrap();
        return (status, resp.json().await.unwrap_or_default());
    }

    async fn send(
        &mut self,
        method: Method,
        path: &str,
        bearer: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let access_token = self.create_access_token(bearer);
        return self
            .send_with_token(method, path, bearer, access_token, body)
            .await;
    }

    // Create a vac token for a channel
    async fn create_token(&mut self, bearer: &str, channel: i64) -> String {
        let body = json!({"channel": channel});
        let (status, body) = self.send(Method::PUT, "/token/", bearer, body).await;

        assert_eq!(status, StatusCode::OK);
        return body["token"].as_str().unwrap().to_string();
    }
}

#[actix_web::test]
async fn register_and_login() {
    let mut api = TestApi::new().await;
    let login = json!({"identifier": "hwid"});
    let register = json!({"identifier": "hwid", "username": "tristan"});

    let (status, body) = api
        .send(Method::POST, "/account/login", "hwid", login.clone())
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["response"], "Invalid user");

    let (status, _) = api
        .send(Method::PUT, "/account/register/", "hwid", register)
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = api
        .send(Method::POST, "/account/login", "hwid", login)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["username"], "tristan");
}

#[actix_web::test]
async fn rejects_invalid_accounts() {
    let mut api = TestApi::new().await;

    // The hwid has to be the same as the authorization header
    let login = json!({"identifier": "hwid"});
    let (status, body) = api
        .send(Method::POST, "/account/login", "other", login)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["response"], "Invalid request");

    let register = json!({"identifier": "other", "username": "@everyone"});
    let (status, _) = api
        .send(Method::PUT, "/account/register", "other", register)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[actix_web::test]
async fn requires_an_access_token() {
    let api = TestApi::new().await;
    let not_utf8 = HeaderValue::from_bytes(b"\xff").unwrap();

    let endpoints = [
        (Method::PUT, "/account/register"),
        (Method::POST, "/account/login"),
        (Method::PUT, "/token"),
        (Method::GET, "/token/a"),
        (Method::DELETE, "/token/a"),
        (Method::POST, "/message/a"),
    ];

    for (method, path) in endpoints {
        let (status, body) = api
            .send_with_token(method, path, "new user", not_utf8.clone(), json!({}))
            .await;

        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
        assert_eq!(body["response"], "Invalid request", "{path}");
    }
}

#[actix_web::test]
async fn tokens() {
    let mut api = TestApi::new().await;

    let invalid_channel = json!({"channel": "5"});
    let (status, _) = api
        .send(Method::PUT, "/token", "host", invalid_channel)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let token: String = api.create_token("host", 5).await;
    let path: String = format!("/token/{token}");

    let (_, body) = api.send(Method::GET, &path, "host", json!({})).await;
    assert_eq!(body["channel"], 5);

    // Only the creator can delete the token
    let (status, _) = api.send(Method::DELETE, &path, "user", json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = api.send(Method::DELETE, &path, "host", json!({})).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = api.send(Method::GET, &path, "host", json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[actix_web::test]
async fn sends_messages() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", 5).await;

    // A screenshot is larger than the default limit of actix
    let image: String = format!("data:image/png;base64,{}", "AAAA".repeat(1024 * 1024));
    let message = json!({"attachments": [{"name": "screenshot.png", "url": image}]});

    let path: String = format!("/message/{token}");
    let (status, _) = api.send(Method::POST, &path, "user", message).await;
    assert_eq!(status, StatusCode::OK);

    let sent = api.last_message.lock().unwrap().take().unwrap();
    assert_eq!(sent.path, "/channels/5/messages");
    assert!(sent.form.contains("name=\"payload_json\""));
    assert!(
        sent.form
            .contains("name=\"files[0]\"; filename=\"screenshot.png\"")
    );
}

#[actix_web::test]
async fn messages_require_a_valid_token() {
    let mut api = TestApi::new().await;
    let message = json!({"content": "hi"});

    let (status, body) = api
        .send(Method::POST, "/message/abc", "user", message)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["response"], "Token invalid or expired");
}

#[actix_web::test]
async fn discord_errors_are_returned() {
    let mut api = TestApi::new().await;
    let token: String = api.create_token("host", MISSING_CHANNEL).await;

    let path: String = format!("/message/{token}");
    let message = json!({"content": "hi"});
    let (status, body) = api.send(Method::POST, &path, "user", message).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["response"], "Failed to send message");
}
