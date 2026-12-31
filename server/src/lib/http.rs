use super::finding::Finding;
use actix_web::{HttpResponse, web};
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

// The server_error() function is used when something is wrong with the server,
// which isn't the fault of the user. The reason is printed, and the
// user only sees the provided message.
pub fn server_error(message: &'static str, reason: impl Display) -> Error {
    eprintln!("{message}: {reason}");
    return Error {
        status: Status::INTERNAL_SERVER_ERROR,
        message,
    };
}

pub fn too_many_requests() -> Error {
    return Error {
        status: Status::TOO_MANY_REQUESTS,
        message: "Too many requests, wait a moment and try again",
    };
}

// The findings() function is used to tell the
// program what the server found, so that it's in the zip file
pub fn findings(message: &str, findings: &[Finding]) -> HttpResponse {
    let findings: Vec<Value> = findings.iter().map(Finding::to_json).collect();
    return ok(json!({"response": message, "findings": findings}));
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
