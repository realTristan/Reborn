use super::{global, http, user::User};
use reqwest::Method;
use serde_json::{json, Value};

const GREEN: u32 = 0x00ff00;
const RED: u32 = 0xff0000;

// Send an embed to the discord channel notifying
// the staff that this user has started the anti-cheat
pub fn send_start_message(user: &User, token: &str) -> Result<(), String> {
    return send(user, token, &json!({
        "embeds": [embed(&format!("{} has started the anti-cheat.", user.name), GREEN)]
    }));
}

// Send an embed to the discord channel notifying
// the staff that this user has stopped the anti-cheat
pub fn send_stop_message(user: &User, token: &str) -> Result<(), String> {
    return send(user, token, &json!({
        "embeds": [embed(&format!("{} has stopped the anti-cheat!", user.name), RED)]
    }));
}

// The send_files() function is used to send a request
// to our api which will send the provided files to
// the channel id provided in by token. The files are data urls
pub fn send_files(user: &User, token: &str, image: Option<&str>, sysinfo: &str) -> Result<(), String> {
    return send(user, token, &files_message(user, image, sysinfo));
}

// Create the message for send_files()
fn files_message(user: &User, image: Option<&str>, sysinfo: &str) -> Value {
    let mut embed: Value = embed(&format!("User: {}", user.name), GREEN);
    let mut attachments: Vec<Value> = vec![json!({"name": "sysinfo.json", "url": sysinfo})];
    if let Some(image) = image {
        embed["thumbnail"] = json!({"url": "attachment://screenshot.png"});
        attachments.push(json!({"name": "screenshot.png", "url": image}));
    }
    return json!({"embeds": [embed], "attachments": attachments});
}

// The embed that's used for every message
fn embed(description: &str, color: u32) -> Value {
    return json!({
        "title": "Reborn Anti-Cheat",
        "description": description,
        "color": color,
        "timestamp": global::get_iso_timestamp()
    });
}

// Send the message to the channel of the token
fn send(user: &User, token: &str, body: &Value) -> Result<(), String> {
    return http::send(Method::POST, &format!("/message/{token}"), &user.bearer, body).map(|_| ());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message() {
        let user = User { name: String::from("tristan"), bearer: String::new() };
        let message = files_message(&user, Some("image"), "sysinfo");
        assert_eq!(message["attachments"], json!([
            {"name": "sysinfo.json", "url": "sysinfo"}, {"name": "screenshot.png", "url": "image"}
        ]));
        assert_eq!(message["embeds"][0]["thumbnail"]["url"], "attachment://screenshot.png");
        assert_eq!(message["embeds"][0]["description"], "User: tristan");

        let message = files_message(&user, None, "sysinfo");
        assert_eq!(message["attachments"].as_array().unwrap().len(), 1);
        assert!(message["embeds"][0].get("thumbnail").is_none());
    }
}
