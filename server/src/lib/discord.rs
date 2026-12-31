use super::message::Message;
use reqwest::StatusCode;
use reqwest::multipart::{Form, Part};
use std::time::Duration;

// Discord API Documentation
// https://discord.com/developers/docs/resources/message#create-message
pub const DISCORD_API: &str = "https://discord.com/api/v10";

const USER_AGENT: &str = "DiscordBot (https://github.com/realTristan/Reborn, 0.1.0)";

// This has to be shorter than the timeout of the program (30 seconds). It
// would send the report again otherwise, and the host would get it twice
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

// Why a message couldn't be sent
#[derive(Debug, PartialEq)]
pub enum SendError {
    // Discord is offline or too busy, so it can be sent later
    Unavailable(String),
    // The channel was deleted, or the bot isn't allowed to use it
    NoAccess(String),
    Rejected(String),
}

// The Discord struct is used to send messages with the discord bot
pub struct Discord {
    client: reqwest::Client,
    api_url: String,
    token: String,
}

impl Discord {
    pub fn new(api_url: &str, token: String) -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .user_agent(USER_AGENT)
            .build()?;

        return Ok(Self {
            client,
            api_url: api_url.to_string(),
            token,
        });
    }

    // The send_message() function is used to send the
    // anti-cheat data to the provided discord channel.
    // The data includes the users running programs and
    // a screenshot of the users screen.
    pub async fn send_message(&self, channel: i64, message: Message) -> Result<(), SendError> {
        let url: String = format!("{}/channels/{channel}/messages", self.api_url);

        // Send the http request
        let resp = self
            .client
            .post(url)
            .header("authorization", format!("Bot {}", self.token))
            .multipart(create_form(message))
            .send()
            .await
            .map_err(|e| SendError::Unavailable(e.to_string()))?;

        // Return whether discord accepted the message
        let status = resp.status();
        if status.is_success() {
            return Ok(());
        }

        let text: String = resp.text().await.unwrap_or_default();
        return Err(create_error(status, format!("{status}: {text}")));
    }
}

fn create_error(status: StatusCode, reason: String) -> SendError {
    if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
        return SendError::Unavailable(reason);
    }

    if matches!(status, StatusCode::FORBIDDEN | StatusCode::NOT_FOUND) {
        return SendError::NoAccess(reason);
    }
    return SendError::Rejected(reason);
}

// The files have to be sent along with the message as a form
fn create_form(message: Message) -> Form {
    let mut form = Form::new().text("payload_json", message.payload.to_string());

    for (i, file) in message.files.into_iter().enumerate() {
        let part = Part::bytes(file.data).file_name(file.name);
        form = form.part(format!("files[{i}]"), part);
    }
    return form;
}
