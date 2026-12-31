use crate::lib::access;
use crate::lib::endpoints::{accounts, messages, sessions, tokens};
use actix_web::middleware::from_fn;
use actix_web::{Responder, web};

// The largest message that the program can send. The
// screenshot is base64 encoded, which makes it a third larger
pub const MAX_MESSAGE_SIZE: usize = 16 * 1024 * 1024;

// The default endpoint
#[actix_web::get("/")]
async fn main_endpoint() -> impl Responder {
    return web::Json(serde_json::json!({
        "status": "200",
        "response": "Welcome to the Reborn Anti-Cheat API!"
    }));
}

// All the endpoints of the api. The access
// is checked before the body of a request is read
pub fn configure(config: &mut web::ServiceConfig) {
    let bot_endpoints = web::scope("/token")
        .wrap(from_fn(access::require_bot))
        .service(tokens::get_token_endpoint)
        .service(tokens::generate_token_endpoint)
        .service(tokens::delete_token_endpoint);

    let program_endpoints = web::scope("")
        .wrap(from_fn(access::require_program))
        .app_data(web::PayloadConfig::new(MAX_MESSAGE_SIZE))
        .service(accounts::register_user_endpoint)
        .service(accounts::login_user_endpoint)
        .service(sessions::start_session_endpoint)
        .service(sessions::stop_session_endpoint)
        .service(messages::send_discord_message_endpoint);

    config
        .service(main_endpoint)
        .service(bot_endpoints)
        .service(program_endpoints);
}
