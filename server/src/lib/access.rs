use super::auth::Auth;
use super::http::{self, Error};
use super::services::Services;
use super::utils;
use actix_web::body::MessageBody;
use actix_web::dev::{Payload, ServiceRequest, ServiceResponse};
use actix_web::middleware::Next;
use actix_web::{FromRequest, HttpMessage, HttpRequest, web};
use std::future::{Ready, ready};

// The user who sent a request. An endpoint can only
// get this if the headers were checked by the functions below
#[derive(Debug, Clone)]
pub struct Bearer(pub String);

impl FromRequest for Bearer {
    type Error = Error;
    type Future = Ready<Result<Self, Error>>;

    fn from_request(req: &HttpRequest, _: &mut Payload) -> Self::Future {
        let bearer: Option<Self> = req.extensions().get::<Self>().cloned();
        return ready(bearer.ok_or_else(|| http::error("Invalid request")));
    }
}

// Only allow requests from the program.
// Authorization: sha256("hwid")
pub async fn require_program(
    services: web::Data<Services>,
    req: ServiceRequest,
    next: Next<impl MessageBody>,
) -> Result<ServiceResponse<impl MessageBody>, actix_web::Error> {
    authorize(&services, &services.program_auth, &req)?;
    return next.call(req).await;
}

// Only allow requests from the discord bot.
// Authorization: sha256("user_id")
pub async fn require_bot(
    services: web::Data<Services>,
    req: ServiceRequest,
    next: Next<impl MessageBody>,
) -> Result<ServiceResponse<impl MessageBody>, actix_web::Error> {
    authorize(&services, &services.bot_auth, &req)?;
    return next.call(req).await;
}

// Check the headers. This happens before the body is read, so that
// nobody else can fill up the memory with large messages
fn authorize(services: &Services, auth: &Auth, req: &ServiceRequest) -> Result<(), Error> {
    let bearer: &str = get_header(req, "authorization");
    let access_token: &str = get_header(req, "access_token");
    let time: u64 = utils::get_time().as_secs();

    if !utils::is_sha256(bearer) || !auth.verify(bearer, access_token, time) {
        return Err(http::error("Invalid request"));
    }

    if !services.request_limiter.allow(bearer, time) {
        return Err(http::too_many_requests());
    }

    req.extensions_mut().insert(Bearer(bearer.to_string()));
    return Ok(());
}

// A missing or invalid header is the same as an empty one
fn get_header<'a>(req: &'a ServiceRequest, name: &str) -> &'a str {
    return match req.headers().get(name) {
        Some(value) => value.to_str().unwrap_or(""),
        None => "",
    };
}
