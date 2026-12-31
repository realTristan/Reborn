use crate::lib::{
    access::Bearer,
    finding::Finding,
    hardware::{self, Parts},
    http,
    reports::{self, Report},
    services::Services,
};
use actix_web::{HttpRequest, HttpResponse, web};
use serde_json::Value;

// The start_session endpoint is used when a player presses start. It compares
// the hardware with the last time, and sends the first message to discord
#[actix_web::put("/session/{token}")]
pub async fn start_session_endpoint(
    req: HttpRequest,
    services: web::Data<Services>,
    bearer: Bearer,
    token: web::Path<String>,
    body: web::Bytes,
) -> Result<HttpResponse, http::Error> {
    let body: Value = http::body(&body)?;
    let report = Report::parse(&services, &bearer.0, &token, &body).await?;
    let parts: Parts = hardware::parse_parts(&body, &services.hasher);

    services
        .db
        .start_session(report.user.id)
        .await
        .map_err(|e| http::server_error("Failed to start the session", e))?;

    reports::update_hardware(&services, &report.user, &parts)
        .await
        .map_err(|e| http::server_error("Failed to save the hardware", e))?;
    let findings: Vec<Finding> = reports::check_hardware(&services, &report.user, &parts)
        .await
        .map_err(|e| http::server_error("Failed to check the hardware", e))?;

    let address = services.get_address(&req);
    let findings = report.send(&services, address.as_ref(), findings).await?;
    return Ok(http::findings("Session started", &findings));
}

// The stop_session endpoint is used when a player presses
// stop. It sends the last message to discord
#[actix_web::post("/session/{token}/stop")]
pub async fn stop_session_endpoint(
    req: HttpRequest,
    services: web::Data<Services>,
    bearer: Bearer,
    token: web::Path<String>,
    body: web::Bytes,
) -> Result<HttpResponse, http::Error> {
    let body: Value = http::body(&body)?;
    let report = Report::parse(&services, &bearer.0, &token, &body).await?;
    let user_id: i64 = report.user.id;

    let address = services.get_address(&req);
    let findings = report.send(&services, address.as_ref(), Vec::new()).await?;

    services
        .db
        .stop_session(user_id)
        .await
        .map_err(|e| http::server_error("Failed to stop the session", e))?;
    return Ok(http::findings("Session stopped", &findings));
}
