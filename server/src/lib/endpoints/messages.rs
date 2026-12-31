use crate::lib::{auth::Auth, discord::Discord, handlers::Database, http, message::Message};
use actix_web::{HttpRequest, HttpResponse, web};
use serde_json::{Value, json};

// The send message to a channel with the reborn
// discord bot endpoint. This is different from the
// original Versa Anti Cheat which used a discord webhook.
// Discord webhooks are not secure and can be easily tampered with
// thus having our own private api and using a discord bot is
// much more secure.
#[actix_web::post("/{token}")]
pub async fn send_discord_message_endpoint(
    req: HttpRequest,
    db: web::Data<Database>,
    auth: web::Data<Auth>,
    discord: web::Data<Discord>,
    token: web::Path<String>,
    body: web::Bytes,
) -> Result<HttpResponse, http::Error> {
    // Verify the provided authorization headers
    // Authorization: sha256("hwid")
    http::authorize(&req, &auth)?;

    // Get the message from the request body
    let body: Value = http::body(&body)?;
    let message: Message =
        Message::parse(&body).ok_or_else(|| http::error("Invalid request body"))?;

    // Get the token information from the database
    let token = db
        .get_token_info(&token)
        .await
        .map_err(|e| http::log_error("Failed to fetch token", e))?
        .ok_or_else(|| http::error("Token invalid or expired"))?;

    // Send the message to the discord channel via their api
    discord
        .send_message(token.channel, message)
        .await
        .map_err(|e| http::log_error("Failed to send message", e))?;

    return Ok(http::ok(json!({"response": "Message sent"})));
}
