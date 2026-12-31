use super::message::Message;
use actix_web::rt::time::sleep;
use reqwest::header::RETRY_AFTER;
use reqwest::multipart::{Form, Part};
use reqwest::{Response, StatusCode};
use std::time::Duration;

// Discord API Documentation
// https://discord.com/developers/docs/resources/message#create-message
pub const DISCORD_API: &str = "https://discord.com/api/v10";

const USER_AGENT: &str = "DiscordBot (https://github.com/realTristan/Reborn, 0.1.0)";

// This has to be a lot shorter than the timeout of the program (90 seconds). It
// would send the report again otherwise, and the host would get it twice
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

// Discord only accepts around one message a second in a channel. When there
// are too many of them it says how long to wait, which is usually a few seconds
const MAX_ATTEMPTS: usize = 3;
const DEFAULT_WAIT: Duration = Duration::from_secs(1);
const MAX_WAIT: Duration = Duration::from_secs(5);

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
    pub async fn send_message(&self, channel: i64, message: &Message) -> Result<(), SendError> {
        let mut resp: Response = self.post_message(channel, message).await?;

        for _ in 1..MAX_ATTEMPTS {
            if resp.status() != StatusCode::TOO_MANY_REQUESTS {
                break;
            }
            sleep(get_wait(&resp)).await;
            resp = self.post_message(channel, message).await?;
        }

        // Return whether discord accepted the message
        let status = resp.status();
        if status.is_success() {
            return Ok(());
        }

        let text: String = resp.text().await.unwrap_or_default();
        return Err(create_error(status, format!("{status}: {text}")));
    }

    async fn post_message(&self, channel: i64, message: &Message) -> Result<Response, SendError> {
        return self
            .client
            .post(format!("{}/channels/{channel}/messages", self.api_url))
            .header("authorization", format!("Bot {}", self.token))
            .multipart(create_form(message))
            .send()
            .await
            .map_err(|e| SendError::Unavailable(e.to_string()));
    }
}

// How long discord wants us to wait before sending the message again
fn get_wait(resp: &Response) -> Duration {
    let seconds: Option<f64> = resp
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok()?.parse().ok());

    let wait: Option<Duration> =
        seconds.and_then(|seconds| Duration::try_from_secs_f64(seconds).ok());
    return wait.unwrap_or(DEFAULT_WAIT).min(MAX_WAIT);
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
fn create_form(message: &Message) -> Form {
    let mut form = Form::new().text("payload_json", message.payload.to_string());

    for (i, file) in message.files.iter().enumerate() {
        let part = Part::bytes(file.data.clone()).file_name(file.name.clone());
        form = form.part(format!("files[{i}]"), part);
    }
    return form;
}
