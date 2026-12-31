use super::{auth::Auth, utils};
use actix_web::{HttpRequest, HttpResponse, web};
use serde_json::{Value, json};
use std::fmt::{self, Display, Formatter};

pub type Status = actix_web::http::StatusCode;

// The error that an endpoint responds with
#[derive(Debug)]
pub struct Error {
    pub status: Status,
    pub message: &'static str,
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        return f.write_str(self.message);
    }
}

impl actix_web::ResponseError for Error {
    fn status_code(&self) -> Status {
        return self.status;
    }

    fn error_response(&self) -> HttpResponse {
        return response(self.status, json!({"response": self.message}));
    }
}

// The header() function is used to bypass
// any missing or invalid header errors.
fn header<'a>(req: &'a HttpRequest, key: &str) -> &'a str {
    return match req.headers().get(key) {
        Some(value) => value.to_str().unwrap_or(""),
        None => "",
    };
}

// The authorize() function is used to verify the authorization
// headers of a request. It returns the bearer token of the user, or
// an error if the headers are invalid.
pub fn authorize(req: &HttpRequest, auth: &Auth) -> Result<String, Error> {
    let bearer: &str = header(req, "authorization");
    let access_token: &str = header(req, "access_token");
    let time: u64 = utils::get_time().as_secs();

    if !auth.verify(bearer, access_token, time) {
        return Err(error("Invalid request"));
    }
    return Ok(bearer.to_string());
}

// The body() function is used to get the request
// body as an accessible serde_json::Value.
pub fn body(body: &web::Bytes) -> Result<Value, Error> {
    return serde_json::from_slice(body).map_err(|_| error("Invalid request body"));
}

// The error() function is used to return
// a bad request with the provided message
pub fn error(message: &'static str) -> Error {
    return Error {
        status: Status::BAD_REQUEST,
        message,
    };
}

// The log_error() function is used to print the reason why something
// failed. The user only sees the provided message.
pub fn log_error(message: &'static str, reason: impl Display) -> Error {
    eprintln!("{message}: {reason}");
    return error(message);
}

// The ok() function is used to return a
// successful response with the provided json data.
pub fn ok(data: Value) -> HttpResponse {
    return response(Status::OK, data);
}

// The response() function is used to quickly
// and cleanly return a response with the
// provided json data.
fn response(status: Status, data: Value) -> HttpResponse {
    return HttpResponse::build(status).json(data);
}
