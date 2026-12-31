use crate::lib::{access::Bearer, http, reports::Report, services::Services};
use actix_web::{HttpRequest, HttpResponse, web};
use serde_json::Value;

// The send message to a channel with the reborn
// discord bot endpoint. This is different from the
// original Versa Anti Cheat which used a discord webhook.
// Discord webhooks are not secure and can be easily tampered with
// thus having our own private api and using a discord bot is
// much more secure.
#[actix_web::post("/message/{token}")]
pub async fn send_discord_message_endpoint(
    req: HttpRequest,
    services: web::Data<Services>,
    bearer: Bearer,
    token: web::Path<String>,
    body: web::Bytes,
) -> Result<HttpResponse, http::Error> {
    let body: Value = http::body(&body)?;
    let report = Report::parse(&services, &bearer.0, &token, &body).await?;

    let address = services.get_address(&req);
    let findings = report.send(&services, address.as_ref(), Vec::new()).await?;
    return Ok(http::findings("Message sent", &findings));
}
