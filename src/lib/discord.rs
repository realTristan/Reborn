use super::{global, http, user::User};
use reqwest::Method;
use serde_json::{Value, json};

const TITLE: &str = "Reborn Anti-Cheat";
const SYSINFO_NAME: &str = "sysinfo.json";
const SCREENSHOT_NAME: &str = "screenshot.png";

// The colors of the embeds
const GREEN: u32 = 0x00ff00;
const RED: u32 = 0xff0000;

// Send an embed to the discord channel notifying
// the staff that this user has started the anti-cheat
pub fn send_start_message(user: &User, token: &str) -> Result<(), String> {
    let description: String = format!("{} has started the anti-cheat.", user.name);
    return send_embed(user, token, &description, GREEN);
}

// Send an embed to the discord channel notifying
// the staff that this user has stopped the anti-cheat
pub fn send_stop_message(user: &User, token: &str) -> Result<(), String> {
    let description: String = format!("{} has stopped the anti-cheat!", user.name);
    return send_embed(user, token, &description, RED);
}

// The send_files() function is used to send a request
// to our api which will send the provided files to
// the channel id provided in by token. The files are data urls
pub fn send_files(
    user: &User,
    token: &str,
    image: Option<&str>,
    sysinfo: &str,
) -> Result<(), String> {
    let message: Value = create_files_message(user, image, sysinfo);
    return send(user, token, &message);
}

// Create the message for send_files()
fn create_files_message(user: &User, image: Option<&str>, sysinfo: &str) -> Value {
    let mut embed: Value = create_embed(&format!("User: {}", user.name), GREEN);
    let mut attachments: Vec<Value> = vec![json!({"name": SYSINFO_NAME, "url": sysinfo})];

    if let Some(image) = image {
        let url: String = format!("attachment://{SCREENSHOT_NAME}");
        embed["thumbnail"] = json!({"url": url});
        attachments.push(json!({"name": SCREENSHOT_NAME, "url": image}));
    }

    return json!({
        "embeds": [embed],
        "attachments": attachments
    });
}

// The embed that's used for every message
fn create_embed(description: &str, color: u32) -> Value {
    return json!({
        "title": TITLE,
        "description": description,
        "color": color,
        "timestamp": global::get_iso_timestamp()
    });
}

fn send_embed(user: &User, token: &str, description: &str, color: u32) -> Result<(), String> {
    let embed: Value = create_embed(description, color);
    return send(user, token, &json!({"embeds": [embed]}));
}

// Send the message to the channel of the token
fn send(user: &User, token: &str, body: &Value) -> Result<(), String> {
    let path: String = format!("/message/{token}");
    http::send(Method::POST, &path, &user.bearer, body)?;
    return Ok(());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_user() -> User {
        return User {
            name: String::from("tristan"),
            bearer: String::new(),
        };
    }

    #[test]
    fn message_with_a_screenshot() {
        let message = create_files_message(&create_user(), Some("image"), "sysinfo");
        let embed = &message["embeds"][0];

        assert_eq!(embed["description"], "User: tristan");
        assert_eq!(embed["thumbnail"]["url"], "attachment://screenshot.png");
        assert_eq!(
            message["attachments"],
            json!([
                {"name": "sysinfo.json", "url": "sysinfo"},
                {"name": "screenshot.png", "url": "image"}
            ])
        );
    }

    #[test]
    fn message_without_a_screenshot() {
        let message = create_files_message(&create_user(), None, "sysinfo");
        let attachments = message["attachments"].as_array().unwrap();

        assert_eq!(attachments.len(), 1);
        assert!(message["embeds"][0].get("thumbnail").is_none());
    }
}
