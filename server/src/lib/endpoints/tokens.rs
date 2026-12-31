use actix_web::{ HttpRequest, web, HttpResponse};
use crate::lib::{
    handlers::Database, http, auth::Auth
};

// The get_token() endpoint is used to get infrotmation about
// the provided token. This includes the token channel_id, the
// token creation_time and expiration_date, etc.
#[actix_web::get("/token/{token}")]
pub async fn get_token_endpoint(
    req: HttpRequest, db: web::Data<Database>, auth: web::Data<Auth>, token: web::Path<String>
) -> Result<HttpResponse, http::Error> {
    // Verify the provided authorization headers
    // Authorization: sha256("user_id")
    http::authorize(&req, &auth)?;

    // Get the token information from the database
    return match db.get_token_info(&token).await {
        Ok(Some(data)) => Ok(http::response(
            http::Status::OK,
            serde_json::json!({
                "token": token.as_str(),
                "channel": data.channel,
                "created_by": data.created_by,
                "created_at": data.created_at,
                "expires_in": data.expires_in
            })
        )),
        Ok(None) => Err(http::error("Token invalid or expired")),
        Err(e) => {
            eprintln!("Failed to get token: {e}");
            Err(http::error("Failed to get token"))
        }
    };
}


// The create_token endpoint is used to generate
// a new vac token and insert it into the database along
// with it's corresponding channel id and time of its creation.
#[actix_web::put("/token")]
pub async fn generate_token_endpoint(
    req: HttpRequest, db: web::Data<Database>, auth: web::Data<Auth>, body: web::Bytes
) -> Result<HttpResponse, http::Error> {
    // Verify the provided authorization headers
    // Authorization: sha256("user_id")
    let bearer: String = http::authorize(&req, &auth)?;

    // Get the channel from the request body
    let channel: i64 = http::body(&body)?["channel"].as_i64()
        .filter(|channel| *channel > 0)
        .ok_or_else(|| http::error("Invalid channel id"))?;

    // Generate a new token
    return match db.generate_token(channel, &bearer).await {
        Ok(token) => Ok(http::response(
            http::Status::OK,
            serde_json::json!({
                "token": token
            })
        )),
        Err(e) => {
            eprintln!("Failed to create token: {e}");
            Err(http::error("Failed to create token"))
        }
    };
}


// The delete_token endpoint is used to delete
// the provided token from the database.
#[actix_web::delete("/token/{token}")]
pub async fn delete_token_endpoint(
    req: HttpRequest, db: web::Data<Database>, auth: web::Data<Auth>, token: web::Path<String>
) -> Result<HttpResponse, http::Error> {
    // Verify the provided authorization headers
    // Authorization: sha256("user_id")
    let bearer: String = http::authorize(&req, &auth)?;

    // Delete the token from the database
    return match db.delete_token(&token, &bearer).await {
        Ok(true) => Ok(http::response(
            http::Status::OK,
            serde_json::json!({
                "response": "Token deleted"
            })
        )),
        Ok(false) => Err(http::error("Token doesn't exist or was created by someone else")),
        Err(e) => {
            eprintln!("Failed to delete token: {e}");
            Err(http::error("Failed to delete token"))
        }
    }
}
