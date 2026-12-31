use super::{auth::Auth, utils};
use actix_web::{web, HttpRequest, HttpResponse};

pub type Status = actix_web::http::StatusCode;

// The error that an endpoint responds with
#[derive(Debug)]
pub struct Error {
    pub status: Status,
    pub message: &'static str,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        return f.write_str(self.message);
    }
}

impl actix_web::ResponseError for Error {
    fn status_code(&self) -> Status {
        return self.status;
    }
    fn error_response(&self) -> HttpResponse {
        return response(self.status, serde_json::json!({"response": self.message}));
    }
}

// The header() function is used to bypass
// any missing or invalid header errors.
pub fn header<'a>(req: &'a HttpRequest, key: &str) -> &'a str {
    return req.headers().get(key).and_then(|v| v.to_str().ok()).unwrap_or("");
}

// The authorize() function is used to verify the authorization
// headers of a request. It returns the bearer token of the user, or
// an error if the headers are invalid.
pub fn authorize(req: &HttpRequest, auth: &Auth) -> Result<String, Error> {
    let bearer: &str = header(req, "authorization");
    let access_token: &str = header(req, "access_token");
    return match auth.verify(bearer, access_token, utils::get_time().as_secs()) {
        true => Ok(bearer.to_string()),
        false => Err(error("Invalid request")),
    };
}

// The body() function is used to get the request
// body as an accessible serde_json::Value.
pub fn body(body: &web::Bytes) -> Result<serde_json::Value, Error> {
    return serde_json::from_slice(body).map_err(|_| error("Invalid request body"));
}

// The error() function is used to return
// a bad request with the provided message
pub fn error(message: &'static str) -> Error {
    return Error { status: Status::BAD_REQUEST, message };
}

// The response() function is used to quickly
// and cleanly return a response with the
// provided json data.
pub fn response(status: Status, json: serde_json::Value) -> HttpResponse {
    return HttpResponse::build(status).json(json);
}
