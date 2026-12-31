use crate::lib::{auth::Auth, handlers::Database, http, utils};
use actix_web::{HttpRequest, HttpResponse, web};
use serde_json::{Value, json};

// Get the hwid from the request body. It has to be the same as the
// authorization header, or else an user could use someone else's account.
fn get_identifier(body: &Value, bearer: &str) -> Result<String, http::Error> {
    let identifier: &str = body["identifier"]
        .as_str()
        .ok_or_else(|| http::error("Invalid request body"))?;

    if identifier != bearer {
        return Err(http::error("Invalid request"));
    }
    return Ok(identifier.to_string());
}

fn get_username(body: &Value) -> Result<String, http::Error> {
    let username: &str = body["username"]
        .as_str()
        .ok_or_else(|| http::error("Invalid request body"))?;

    if !utils::is_valid_username(username) {
        return Err(http::error("Username must be 3 to 16 letters and numbers"));
    }
    return Ok(username.to_string());
}

// The register account endpoint is used to register
// an user and add them to the sqlite database.
#[actix_web::put("/account/register")]
pub async fn register_user_endpoint(
    req: HttpRequest,
    db: web::Data<Database>,
    auth: web::Data<Auth>,
    body: web::Bytes,
) -> Result<HttpResponse, http::Error> {
    // Verify the provided authorization headers
    // Authorization: sha256("hwid")
    let bearer: String = http::authorize(&req, &auth)?;

    // Get the identifier and username from the request body
    let body: Value = http::body(&body)?;
    let identifier: String = get_identifier(&body, &bearer)?;
    let username: String = get_username(&body)?;

    // Register the account to the database
    let registered: bool = db
        .register_user_to_database(&username, &identifier)
        .await
        .map_err(|e| http::log_error("Failed to register user", e))?;

    if !registered {
        return Err(http::error("Username or hardware already registered"));
    }
    return Ok(http::ok(json!({"response": "Registered user"})));
}

// The login_user() endpoint is used to check whether
// an account already exists for the provided hwid.
// If it does, then the user will automatically be logged
// into that account. This is used to prevent users from
// making multiple accounts when they don't need to.
#[actix_web::post("/account/login")]
pub async fn login_user_endpoint(
    req: HttpRequest,
    db: web::Data<Database>,
    auth: web::Data<Auth>,
    body: web::Bytes,
) -> Result<HttpResponse, http::Error> {
    // Verify the provided authorization headers
    // Authorization: sha256("hwid")
    let bearer: String = http::authorize(&req, &auth)?;

    // Get the identifier from the request body
    let body: Value = http::body(&body)?;
    let identifier: String = get_identifier(&body, &bearer)?;

    // Check if the account already exists for the provided
    // body.identifier (hwid)
    let username: String = db
        .account_hwid_exists(&identifier)
        .await
        .map_err(|e| http::Error {
            status: http::Status::INTERNAL_SERVER_ERROR,
            ..http::log_error("Failed to login", e)
        })?
        .ok_or_else(|| http::error("Invalid user"))?;

    return Ok(http::ok(json!({
        "response": "User exists",
        "username": username
    })));
}
