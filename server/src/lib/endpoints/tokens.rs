use crate::lib::{access::Bearer, http, services::Services};
use actix_web::{HttpResponse, web};
use serde_json::{Value, json};

fn get_channel(body: &Value) -> Result<i64, http::Error> {
    let channel: i64 = body["channel"].as_i64().unwrap_or(0);

    if channel <= 0 {
        return Err(http::error("Invalid channel id"));
    }
    return Ok(channel);
}

// The get_token() endpoint is used to get information about
// the provided token. This includes the token channel_id, the
// token creation_time and expiration_date, etc.
#[actix_web::get("/{token}")]
pub async fn get_token_endpoint(
    services: web::Data<Services>,
    token: web::Path<String>,
) -> Result<HttpResponse, http::Error> {
    // Get the token information from the database
    let info = services
        .db
        .get_token_info(&token)
        .await
        .map_err(|e| http::server_error("Failed to get token", e))?
        .ok_or_else(|| http::error("Token invalid or expired"))?;

    return Ok(http::ok(json!({
        "token": token.as_str(),
        "channel": info.channel,
        "created_by": info.created_by,
        "created_at": info.created_at,
        "expires_in": info.expires_in
    })));
}

// The create_token endpoint is used to generate
// a new vac token and insert it into the database along
// with its corresponding channel id and time of its creation.
#[actix_web::put("")]
pub async fn generate_token_endpoint(
    services: web::Data<Services>,
    bearer: Bearer,
    body: web::Bytes,
) -> Result<HttpResponse, http::Error> {
    // Get the channel from the request body
    let body: Value = http::body(&body)?;
    let channel: i64 = get_channel(&body)?;

    // Generate a new token
    let token: String = services
        .db
        .generate_token(channel, &bearer.0)
        .await
        .map_err(|e| http::server_error("Failed to create token", e))?;

    return Ok(http::ok(json!({"token": token})));
}

// The delete_token endpoint is used to delete
// the provided token from the database.
#[actix_web::delete("/{token}")]
pub async fn delete_token_endpoint(
    services: web::Data<Services>,
    bearer: Bearer,
    token: web::Path<String>,
) -> Result<HttpResponse, http::Error> {
    // Delete the token from the database
    let deleted: bool = services
        .db
        .delete_token(&token, &bearer.0)
        .await
        .map_err(|e| http::server_error("Failed to delete token", e))?;

    if !deleted {
        return Err(http::error(
            "Token doesn't exist or was created by someone else",
        ));
    }
    return Ok(http::ok(json!({"response": "Token deleted"})));
}
