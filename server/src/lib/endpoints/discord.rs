use actix_web::{ HttpRequest, web, HttpResponse};
use base64::{Engine as _, engine::general_purpose};
use serde_json::{json, Value};
use crate::lib::{
    handlers::Database, http, auth::Auth
};

// Discord API Documentation
// https://discord.com/developers/docs/resources/message#create-message
pub const DISCORD_API: &str = "https://discord.com/api/v10";

// Discord's limit for the files of a message
const MAX_ATTACHMENTS: usize = 10;

// The Discord struct is used to send messages with the discord bot
pub struct Discord {
    client: reqwest::Client,
    api_url: String,
    token: String
}

impl Discord {
    pub fn new(api_url: &str, token: String) -> Result<Self, reqwest::Error> {
        return Ok(Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .user_agent("DiscordBot (https://github.com/realTristan/Reborn, 0.1.0)")
                .build()?,
            api_url: api_url.to_string(),
            token
        });
    }

    // The send_message() function is used to send the
    // anti-cheat data to the provided discord channel.
    // The data includes the users running programs, the
    // a screenshot of the users screen, the users hwid, etc.
    async fn send_message(&self, channel: i64, message: Message) -> Result<(), String> {
        // The files have to be sent along with the message as a form
        let mut form = reqwest::multipart::Form::new().text("payload_json", message.payload.to_string());
        for (i, file) in message.files.into_iter().enumerate() {
            let part = reqwest::multipart::Part::bytes(file.data).file_name(file.name);
            form = form.part(format!("files[{i}]"), part);
        }

        // Send the http request
        let resp = self.client
            .post(format!("{}/channels/{}/messages", self.api_url, channel))
            .header("authorization", format!("Bot {}", self.token))
            .multipart(form)
            .send().await.map_err(|e| e.to_string())?;

        // Return whether discord accepted the message
        let status = resp.status();
        return match status.is_success() {
            true => Ok(()),
            false => Err(format!("{status}: {}", resp.text().await.unwrap_or_default()))
        };
    }
}

// The message that will be sent to discord
#[derive(Debug, PartialEq)]
struct Message {
    payload: Value,
    files: Vec<File>
}

#[derive(Debug, PartialEq)]
struct File {
    name: String,
    data: Vec<u8>
}

// The build_message() function is used to convert the request body to a
// discord message. Discord doesn't accept data urls as attachments, so they
// are decoded into files. Only the content, embeds and attachments are used, so
// that the program can't do anything else with the bot such as pinging everyone.
fn build_message(body: &Value) -> Option<Message> {
    let mut files: Vec<File> = Vec::new();
    if let Some(attachments) = body.get("attachments") {
        for attachment in attachments.as_array()? {
            files.push(decode_file(attachment)?);
        }
    }

    let mut payload = json!({
        "allowed_mentions": {"parse": []},
        "attachments": files.iter().enumerate().map(|(i, file)| {
            json!({"id": i, "filename": file.name})
        }).collect::<Vec<Value>>()
    });
    if let Some(content) = body.get("content") {
        payload["content"] = json!(content.as_str()?);
    }
    if let Some(embeds) = body.get("embeds") {
        payload["embeds"] = json!(embeds.as_array()?);
    }

    // Discord doesn't allow empty messages
    let is_empty = files.is_empty() && body.get("content").is_none() && body.get("embeds").is_none();
    if is_empty || files.len() > MAX_ATTACHMENTS {
        return None;
    }
    return Some(Message { payload, files });
}

// Convert an attachment ({"name": "", "url": "data:{type};base64,{data}"}) to a file
fn decode_file(attachment: &Value) -> Option<File> {
    let name = attachment["name"].as_str()?;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
        return None;
    }
    let (_, data) = attachment["url"].as_str()?.strip_prefix("data:")?.split_once(";base64,")?;
    return Some(File {
        name: name.to_string(),
        data: general_purpose::STANDARD.decode(data).ok()?
    });
}

// The send message to a channel with the reborn
// discord bot endpoint. This is different from the
// original Versa Anti Cheat which used a discord webhook.
// Discord webhooks are not secure and can be easily tampered with
// thus having our own private api and using a discord bot is
// much more secure.
#[actix_web::post("/{token}")]
pub async fn send_discord_message_endpoint(
    req: HttpRequest, db: web::Data<Database>, auth: web::Data<Auth>, discord: web::Data<Discord>,
    token: web::Path<String>, body: web::Bytes
) -> Result<HttpResponse, http::Error> {
    // Verify the provided authorization headers
    // Authorization: sha256("hwid")
    http::authorize(&req, &auth)?;

    // Get the message from the request body
    let message: Message = build_message(&http::body(&body)?)
        .ok_or_else(|| http::error("Invalid request body"))?;

    // Get the token information from the database
    let token = match db.get_token_info(&token).await {
        Ok(Some(token)) => token,
        Ok(None) => return Err(http::error("Token invalid or expired")),
        Err(e) => {
            eprintln!("Failed to get token: {e}");
            return Err(http::error("Failed to fetch token"));
        }
    };

    // Send the message to the discord channel via their api
    return match discord.send_message(token.channel, message).await {
        Ok(_) => Ok(http::response(
            http::Status::OK,
            json!({
                "response": "Message sent"
            })
        )),
        Err(e) => {
            eprintln!("Failed to send message: {e}");
            Err(http::error("Failed to send message"))
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_attachments() {
        let message = build_message(&json!({
            "embeds": [{"title": "Reborn Anti-Cheat"}],
            "attachments": [{"name": "sysinfo.json", "url": "data:application/json;base64,e30="}],
            "tts": true,
            "allowed_mentions": {"parse": ["everyone"]}
        })).unwrap();
        assert_eq!(message.files, [File { name: "sysinfo.json".into(), data: b"{}".to_vec() }]);
        assert_eq!(message.payload, json!({
            "embeds": [{"title": "Reborn Anti-Cheat"}],
            "attachments": [{"id": 0, "filename": "sysinfo.json"}],
            "allowed_mentions": {"parse": []}
        }));
    }

    #[test]
    fn rejects_invalid_messages() {
        let file = json!({"name": "a.txt", "url": "data:text/plain;base64,YQ=="});
        for body in [
            json!({}),
            json!([]),
            json!({"content": 5}),
            json!({"embeds": "text"}),
            json!({"attachments": [{"name": "a.txt", "url": "https://example.com"}]}),
            json!({"attachments": [{"name": "a.txt", "url": "data:text/plain;base64,%"}]}),
            json!({"attachments": [{"name": "../a.txt", "url": "data:text/plain;base64,YQ=="}]}),
            json!({"attachments": vec![file; 11]}),
        ] {
            assert_eq!(build_message(&body), None, "{body}");
        }
    }
}
