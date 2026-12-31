#![allow(special_module_name)]

mod lib;
use lib::{
    auth::Auth, endpoints::{self, discord::{Discord, DISCORD_API}}, handlers::Database
};
use actix_web::{
    self, web, App, HttpServer, Responder, middleware::NormalizePath
};

// The largest message that the program can send. The
// screenshot is base64 encoded, which makes it a third larger
const MAX_MESSAGE_SIZE: usize = 16 * 1024 * 1024;

// The default endpoint
#[actix_web::get("/")]
async fn main_endpoint() -> impl Responder {
    return web::Json(serde_json::json!({
        "status": "200",
        "response": "Welcome to the Reborn Anti-Cheat API!"
    }));
}

// All the endpoints of the api
fn routes(config: &mut web::ServiceConfig) {
    config
        .service(main_endpoint)

        // Send message endpoints
        .service(
            web::scope("/message")
                .app_data(web::PayloadConfig::new(MAX_MESSAGE_SIZE))
                .service(endpoints::discord::send_discord_message_endpoint)
        )

        // Account endpoints
        .service(endpoints::accounts::register_user_endpoint)
        .service(endpoints::accounts::login_user_endpoint)

        // Token Endpoints
        .service(endpoints::tokens::get_token_endpoint)
        .service(endpoints::tokens::generate_token_endpoint)
        .service(endpoints::tokens::delete_token_endpoint);
}

// Get a required environment variable
fn env(name: &str) -> std::io::Result<String> {
    return match std::env::var(name) {
        Ok(value) if !value.trim().is_empty() => Ok(value),
        _ => Err(std::io::Error::other(format!("{name} is not set. Copy .env.example to .env and fill in the values")))
    };
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    // Load the .env file if there is one
    dotenvy::dotenv().ok();
    let auth = web::Data::new(Auth::new(env("SUPER_SECRET_CODE")?));
    let discord = web::Data::new(
        Discord::new(DISCORD_API, env("DISCORD_TOKEN")?).map_err(std::io::Error::other)?
    );

    // Establish a connection to the database
    let db = Database::init("database.sqlite").await.map_err(std::io::Error::other)?;
    let db = web::Data::new(db);

    // Establish a connection to http://127.0.0.1:8080/
    let address: String = std::env::var("BIND_ADDRESS").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    println!("Listening on http://{address}");
    HttpServer::new(move || {
        App::new()
            .app_data(db.clone())
            .app_data(auth.clone())
            .app_data(discord.clone())
            .configure(routes)

            // Trim path trailing slashes
            .wrap(NormalizePath::trim())
    })
    .bind(address)?
    .run()
    .await
}

// Bearer Token Verification
//
// The bearer token is just the users sha256(hwid)
// The bearer token is only used for keeping track of the access token cache
// Thus it doesn't need to be really complicated.


// HWID Spoofers
//
// When the user logs in, it will check whether they have the
// same hwid as when they first registered. If not, then it will
// send a message to the discord channel notifying the mods
// that the user has a different hwid.
//
// It will also keep track of how many unique hwids the user
// has used. This way, mods can track whether the user is using
// a hardware id spoofer. (what cheaters use to prevent being banned)


// Account Login
//
// To make sure the user doesn't just make a different account each time
// they use the anti-cheat, there will be no signout button.
//
// When the user first installs the program, it will check if an account is
// already registered with their hwid, if one is, it will automatically sign in
// using the account registered to that hwid.
//
//
// No password. Just an username, email, and hwid.
//
// When an user registers an account, if the api request is successfully, switch
// from the register page to the actual anti-cheat page. Else, display an error.
//
// When a user launches the app, it will check if an account is already registered with
// the users hwid, if so, it will send the user to the anti-cheat page.



// Discord Channel Tokens
//
// Have an algorithm for disguising the discord channel ids.
// This is so no can just use any discord channel id and make it
// send messages with the bot.
//
// Instead, an encrypted channel id will be sent to the 
// user when they need to get a vac token. Then have a way
// to decrypt the token and get access to the channel id

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{test, http::{Method, StatusCode}};
    use serde_json::{json, Value};
    use std::sync::Mutex;

    const SECRET: &str = "secret";

    // The body of the last message that was sent to the fake discord api
    type LastMessage = web::Data<Mutex<Option<(String, String)>>>;

    async fn fake_discord(req: actix_web::HttpRequest, body: web::Bytes, last: LastMessage) -> impl Responder {
        *last.lock().unwrap() = Some((req.path().to_string(), String::from_utf8_lossy(&body).to_string()));
        return actix_web::HttpResponse::build(match req.path().contains("/404/") {
            true => StatusCode::NOT_FOUND,
            false => StatusCode::OK
        }).finish();
    }

    // Send the requests to an api that uses a database
    // in memory and a fake discord server
    macro_rules! api {
        ($last:ident, $send:ident, $app:ident) => {
            let $last: LastMessage = web::Data::new(Mutex::new(None));
            let data = $last.clone();
            let discord = HttpServer::new(move || {
                App::new().app_data(data.clone())
                    .app_data(web::PayloadConfig::new(MAX_MESSAGE_SIZE))
                    .default_service(web::to(fake_discord))
            }).workers(1).bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}", discord.addrs()[0]);
            actix_web::rt::spawn(discord.run());

            let $app = test::init_service(App::new()
                .app_data(web::Data::new(Database::in_memory().await))
                .app_data(web::Data::new(Auth::new(SECRET.to_string())))
                .app_data(web::Data::new(Discord::new(&url, "token".to_string()).unwrap()))
                .configure(routes)
                .wrap(NormalizePath::trim())
            ).await;
            let time = std::cell::Cell::new(lib::utils::get_time().as_secs());
            let $send = async |method: Method, path: &str, bearer: &str, body: Value| -> (StatusCode, Value) {
                // An access token only works once, so use a different time for every request
                let time = time.replace(time.get() - 1);
                let req = test::TestRequest::with_uri(path).method(method)
                    .insert_header(("authorization", bearer))
                    .insert_header(("access_token", sha256::digest(format!("{bearer}:{time}:{SECRET}"))))
                    .set_payload(body.to_string());
                let resp = test::call_service(&$app, req.to_request()).await;
                let status = resp.status();
                return (status, serde_json::from_slice(&test::read_body(resp).await).unwrap_or_default());
            };
        };
    }

    #[actix_web::test]
    async fn register_and_login() {
        api!(_last, send, _app);
        let login = json!({"identifier": "hwid"});
        assert_eq!(send(Method::POST, "/account/login", "hwid", login.clone()).await.0, 400);
        assert_eq!(send(Method::PUT, "/account/register/", "hwid", json!({"identifier": "hwid", "username": "tristan"})).await.0, 200);
        let (status, body) = send(Method::POST, "/account/login", "hwid", login.clone()).await;
        assert_eq!((status.as_u16(), &body["username"]), (200, &json!("tristan")));

        // The hwid has to be the same as the authorization header
        assert_eq!(send(Method::POST, "/account/login", "other", login).await.0, 400);
        assert_eq!(send(Method::PUT, "/account/register", "other", json!({"identifier": "other", "username": "@everyone"})).await.0, 400);
    }

    #[actix_web::test]
    async fn requires_an_access_token() {
        api!(_last, _send, app);
        for (method, path) in [
            (Method::PUT, "/account/register"), (Method::POST, "/account/login"), (Method::PUT, "/token"),
            (Method::GET, "/token/a"), (Method::DELETE, "/token/a"), (Method::POST, "/message/a")
        ] {
            let req = test::TestRequest::with_uri(path).method(method)
                .insert_header(("authorization", "new user"))
                .insert_header(("access_token", actix_web::http::header::HeaderValue::from_bytes(b"\xff").unwrap()))
                .set_payload("{}");
            let body: Value = test::call_and_read_body_json(&app, req.to_request()).await;
            assert_eq!(body["response"], "Invalid request", "{path}");
        }
    }

    #[actix_web::test]
    async fn tokens_and_messages() {
        api!(last, send, _app);
        assert_eq!(send(Method::PUT, "/token", "host", json!({"channel": "5"})).await.0, 400);
        let (_, body) = send(Method::PUT, "/token/", "host", json!({"channel": 5})).await;
        let path = format!("/token/{}", body["token"].as_str().unwrap());
        assert_eq!(send(Method::GET, &path, "host", json!({})).await.1["channel"], 5);

        // A screenshot is larger than the default limit of actix
        let image = format!("data:image/png;base64,{}", "AAAA".repeat(1024 * 1024));
        let message = json!({"attachments": [{"name": "screenshot.png", "url": image}]});
        let message_path = path.replace("token", "message");
        assert_eq!(send(Method::POST, &message_path, "user", message.clone()).await.0, 200);
        let (url, form) = last.lock().unwrap().take().unwrap();
        assert_eq!(url, "/channels/5/messages");
        assert!(form.contains("name=\"payload_json\"") && form.contains("name=\"files[0]\"; filename=\"screenshot.png\""));

        assert_eq!(send(Method::DELETE, &path, "user", json!({})).await.0, 400);
        assert_eq!(send(Method::DELETE, &path, "host", json!({})).await.0, 200);
        assert_eq!(send(Method::POST, &message_path, "user", message).await.0, 400);
    }

    #[actix_web::test]
    async fn discord_errors_are_returned() {
        api!(_last, send, _app);
        let (_, body) = send(Method::PUT, "/token", "host", json!({"channel": 404})).await;
        let path = format!("/message/{}", body["token"].as_str().unwrap());
        assert_eq!(send(Method::POST, &path, "user", json!({"content": "hi"})).await.0, 400);
    }
}
