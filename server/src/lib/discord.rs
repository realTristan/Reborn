use super::message::Message;
use reqwest::multipart::{Form, Part};
use std::time::Duration;

// Discord API Documentation
// https://discord.com/developers/docs/resources/message#create-message
pub const DISCORD_API: &str = "https://discord.com/api/v10";

const USER_AGENT: &str = "DiscordBot (https://github.com/realTristan/Reborn, 0.1.0)";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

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
    pub async fn send_message(&self, channel: i64, message: Message) -> Result<(), String> {
        let url: String = format!("{}/channels/{channel}/messages", self.api_url);

        // Send the http request
        let resp = self
            .client
            .post(url)
            .header("authorization", format!("Bot {}", self.token))
            .multipart(create_form(message))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        // Return whether discord accepted the message
        let status = resp.status();
        if status.is_success() {
            return Ok(());
        }

        let reason: String = resp.text().await.unwrap_or_default();
        return Err(format!("{status}: {reason}"));
    }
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
