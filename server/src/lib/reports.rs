// Sends the reports of the program to discord, together with what the server found
use super::address::{self, AddressHash};
use super::database::accounts::User;
use super::database::sessions::AddressCounts;
use super::discord::SendError;
use super::finding::Finding;
use super::hardware::{self, Parts};
use super::http::{self, Error, Status};
use super::message::Message;
use super::services::Services;
use super::token::Token;
use serde_json::Value;

// How long the host is told about changed hardware ids
const HARDWARE_CHANGE_DAYS: i64 = 7;

// A report of the program that was checked, but not sent yet
pub struct Report {
    pub user: User,
    token: Token,
    message: Message,
}

impl Report {
    // Check whether the user, vac token and message are valid
    pub async fn parse(
        services: &Services,
        bearer: &str,
        token: &str,
        body: &Value,
    ) -> Result<Self, Error> {
        let message: Message =
            Message::parse(body).ok_or_else(|| http::error("Invalid request body"))?;

        let user: User = services
            .db
            .get_user(bearer)
            .await
            .map_err(|e| http::server_error("Failed to fetch user", e))?
            .ok_or_else(|| http::error("Invalid user"))?;

        let token: Token = services
            .db
            .get_token_info(token)
            .await
            .map_err(|e| http::server_error("Failed to fetch token", e))?
            .ok_or_else(|| http::error("Token invalid or expired"))?;

        return Ok(Self {
            user,
            token,
            message,
        });
    }

    // Send the report and return what the server found
    pub async fn send(
        mut self,
        services: &Services,
        address: Option<&AddressHash>,
        mut findings: Vec<Finding>,
    ) -> Result<Vec<Finding>, Error> {
        let counts: AddressCounts = services
            .db
            .add_session_address(self.user.id, address)
            .await
            .map_err(|e| http::server_error("Failed to check the address", e))?;
        findings.extend(check_addresses(&counts));

        self.message.set_account(&self.user.username);
        self.message.add_findings(&findings);
        services
            .discord
            .send_message(self.token.channel, &self.message)
            .await
            .map_err(create_send_error)?;

        // If the message couldn't be sent, the same findings are sent the next time
        services
            .db
            .mark_as_reported(self.user.id, &counts)
            .await
            .map_err(|e| http::server_error("Failed to save the session", e))?;
        return Ok(findings);
    }
}

// Only check what the host doesn't know about yet
fn check_addresses(counts: &AddressCounts) -> Vec<Finding> {
    let mut findings: Vec<Finding> = Vec::new();

    if counts.addresses > counts.reported_addresses {
        findings.extend(address::check_address_count(counts.addresses));
    }

    if counts.accounts > counts.reported_accounts {
        findings.extend(address::check_shared_address(counts.accounts));
    }
    return findings;
}

fn create_send_error(error: SendError) -> Error {
    let (status, message, reason) = match error {
        SendError::Unavailable(reason) => (Status::BAD_GATEWAY, "Discord is not available", reason),
        SendError::NoAccess(reason) => (
            Status::BAD_REQUEST,
            "The bot can't send messages to the channel of this token",
            reason,
        ),
        SendError::Rejected(reason) => (Status::BAD_REQUEST, "Failed to send message", reason),
    };

    return Error {
        status,
        ..http::server_error(message, reason)
    };
}

// Compare the parts of the computer with the ones from the last time, and save them
pub async fn update_hardware(
    services: &Services,
    user: &User,
    parts: &Parts,
) -> Result<(), sqlx::Error> {
    let key_id: String = services.hasher.key_id();
    let old: Parts = services.db.get_hardware(user.id, &key_id).await?;
    let changed: Vec<String> = hardware::get_changed_parts(&old, parts);

    return services
        .db
        .save_hardware(user.id, &key_id, parts, &changed)
        .await;
}

// Check whether the computer looks like a different one, or like someone else's
pub async fn check_hardware(
    services: &Services,
    user: &User,
    parts: &Parts,
) -> Result<Vec<Finding>, sqlx::Error> {
    let mut findings: Vec<Finding> = Vec::new();

    let changed: Vec<String> = services
        .db
        .get_changed_parts(user.id, HARDWARE_CHANGE_DAYS)
        .await?;
    findings.extend(hardware::check_changes(&changed, HARDWARE_CHANGE_DAYS));

    for other in services.db.find_same_parts(user.id, parts).await? {
        if hardware::count_parts(&other.parts) >= hardware::SAME_COMPUTER {
            findings.push(hardware::create_same_computer_finding(&other.username));
        }
    }
    return Ok(findings);
}
