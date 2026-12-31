use crate::lib::endpoints::{accounts, messages, tokens};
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

// All the endpoints of the api
pub fn configure(config: &mut web::ServiceConfig) {
    let messages = web::scope("/message")
        .app_data(web::PayloadConfig::new(MAX_MESSAGE_SIZE))
        .service(messages::send_discord_message_endpoint);

    config
        .service(main_endpoint)
        // Send message endpoints
        .service(messages)
        // Account endpoints
        .service(accounts::register_user_endpoint)
        .service(accounts::login_user_endpoint)
        // Token Endpoints
        .service(tokens::get_token_endpoint)
        .service(tokens::generate_token_endpoint)
        .service(tokens::delete_token_endpoint);
}
