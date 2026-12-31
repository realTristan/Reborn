use actix_web::{ HttpRequest, web, HttpResponse};
use crate::lib::{
    handlers::Database, auth::Auth, http, utils
};

// Get the hwid from the request body. It has to be the same as the
// authorization header, or else an user could use someone else's account.
fn identifier(body: &serde_json::Value, bearer: &str) -> Result<String, http::Error> {
    return match body["identifier"].as_str() {
        Some(id) if id == bearer => Ok(id.to_string()),
        Some(_) => Err(http::error("Invalid request")),
        None => Err(http::error("Invalid request body"))
    };
}

// The register account endpoint is used to register
// an user and add them to the sqlite database.
#[actix_web::put("/account/register")]
pub async fn register_user_endpoint(
    req: HttpRequest, db: web::Data<Database>, auth: web::Data<Auth>, body: web::Bytes
) -> Result<HttpResponse, http::Error> {
    // Verify the provided authorization headers
    // Authorization: sha256("hwid")
    let bearer: String = http::authorize(&req, &auth)?;

    // Get the identifier and username from the request body
    let body: serde_json::Value = http::body(&body)?;
    let identifier: String = identifier(&body, &bearer)?;
    let username: &str = body["username"].as_str().ok_or_else(|| http::error("Invalid request body"))?;
    if !utils::is_valid_username(username) {
        return Err(http::error("Username must be 3 to 16 letters and numbers"));
    }

    // Register the account to the database
    return match db.register_user_to_database(username, &identifier).await {
        Ok(true) => Ok(http::response(
            http::Status::OK,
            serde_json::json!({
                "response": "Registered user"
            })
        )),
        Ok(false) => Err(http::error("Username or hardware already registered")),
        Err(e) => {
            eprintln!("Failed to register user: {e}");
            Err(http::error("Failed to register user"))
        }
    }
}


// The login_user() endpoint is used to check whether
// an account already exists for the provided hwid. 
// If it does, then the user will automatically be logged 
// into that account. This is used to prevent users from
// making mulitple accounts when they don't need to.
#[actix_web::post("/account/login")]
pub async fn login_user_endpoint(
    req: HttpRequest, db: web::Data<Database>, auth: web::Data<Auth>, body: web::Bytes
) -> Result<HttpResponse, http::Error> {
    // Verify the provided authorization headers
    // Authorization: sha256("hwid")
    let bearer: String = http::authorize(&req, &auth)?;
    let identifier: String = identifier(&http::body(&body)?, &bearer)?;

    // Check if the account already exists for the provided
    // body.identifier (hwid)
    return match db.account_hwid_exists(&identifier).await {
        Ok(Some(username)) => Ok(http::response(
            http::Status::OK,
            serde_json::json!({
                "response": "User exists",
                "username": username
            })
        )),
        Ok(None) => Err(http::error("Invalid user")),
        Err(e) => {
            eprintln!("Failed to login user: {e}");
            Err(http::Error { status: http::Status::INTERNAL_SERVER_ERROR, message: "Failed to login" })
        }
    };
}
