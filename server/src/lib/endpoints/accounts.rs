use crate::lib::{
    access::Bearer,
    database::accounts::User,
    hardware::{self, Parts},
    http, reports,
    services::Services,
    utils,
};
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

// This also happens after every login, because the parts have to be
// saved again if the key of the hashes was lost
async fn save_hardware(services: &Services, user: &User, body: &Value) -> Result<(), http::Error> {
    let parts: Parts = hardware::parse_parts(body, &services.hasher);

    return reports::update_hardware(services, user, &parts)
        .await
        .map_err(|e| http::server_error("Failed to save the hardware", e));
}

async fn get_user(services: &Services, hwid: &str) -> Result<User, http::Error> {
    return services
        .db
        .get_user(hwid)
        .await
        .map_err(|e| http::server_error("Failed to login", e))?
        .ok_or_else(|| http::error("Invalid user"));
}

// Someone could register a lot of names so that nobody else can use them
fn check_registration_limit(services: &Services, req: &HttpRequest) -> Result<(), http::Error> {
    let time: u64 = utils::get_time().as_secs();

    let Some(address) = services.get_address(req) else {
        return Ok(());
    };

    if !services.registration_limiter.allow(&address.hash, time) {
        return Err(http::too_many_requests());
    }
    return Ok(());
}

// The register account endpoint is used to register
// an user and add them to the sqlite database.
#[actix_web::put("/account/register")]
pub async fn register_user_endpoint(
    req: HttpRequest,
    services: web::Data<Services>,
    bearer: Bearer,
    body: web::Bytes,
) -> Result<HttpResponse, http::Error> {
    // Get the identifier and username from the request body
    let body: Value = http::body(&body)?;
    let identifier: String = get_identifier(&body, &bearer.0)?;
    let username: String = get_username(&body)?;
    check_registration_limit(&services, &req)?;

    // Register the account to the database
    let registered: bool = services
        .db
        .register_user_to_database(&username, &identifier)
        .await
        .map_err(|e| http::server_error("Failed to register user", e))?;

    if !registered {
        return Err(http::error("Username or hardware already registered"));
    }

    let user: User = get_user(&services, &identifier).await?;
    save_hardware(&services, &user, &body).await?;
    return Ok(http::ok(json!({"response": "Registered user"})));
}

// The login_user() endpoint is used to check whether
// an account already exists for the provided hwid.
// If it does, then the user will automatically be logged
// into that account. This is used to prevent users from
// making multiple accounts when they don't need to.
#[actix_web::post("/account/login")]
pub async fn login_user_endpoint(
    services: web::Data<Services>,
    bearer: Bearer,
    body: web::Bytes,
) -> Result<HttpResponse, http::Error> {
    // Get the identifier from the request body
    let body: Value = http::body(&body)?;
    let identifier: String = get_identifier(&body, &bearer.0)?;

    // Check if the account already exists for the provided
    // body.identifier (hwid)
    let user: User = get_user(&services, &identifier).await?;
    save_hardware(&services, &user, &body).await?;

    return Ok(http::ok(json!({
        "response": "User exists",
        "username": user.username
    })));
}
