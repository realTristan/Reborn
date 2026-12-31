use super::finding::Finding;
use base64::{Engine as _, engine::general_purpose};
use serde_json::{Map, Value, json};

// Discord's limit for the files of a message
const MAX_ATTACHMENTS: usize = 10;

// Discord's limits for the embeds of a message
const MAX_FIELDS: usize = 25;
const MAX_FIELD_LENGTH: usize = 1024;

// The symbols that can be used in a file name
const FILE_NAME_SYMBOLS: &str = "._-";

// The message that will be sent to discord
#[derive(Debug, PartialEq)]
pub struct Message {
    pub payload: Value,
    pub files: Vec<File>,
}

#[derive(Debug, PartialEq)]
pub struct File {
    pub name: String,
    pub data: Vec<u8>,
}

impl Message {
    // The parse() function is used to convert the request body to a discord
    // message. It returns None if the body isn't a valid message.
    //
    // Discord doesn't accept data urls as attachments, so they are decoded into
    // files. Only the content, embeds and attachments are used, so that the program
    // can't do anything else with the bot such as pinging everyone.
    pub fn parse(body: &Value) -> Option<Self> {
        let files: Vec<File> = decode_files(body)?;
        if is_empty(body, &files) || files.len() > MAX_ATTACHMENTS {
            return None;
        }

        let mut payload = json!({
            "allowed_mentions": {"parse": []},
            "attachments": list_attachments(&files)
        });

        if let Some(content) = body.get("content") {
            payload["content"] = json!(content.as_str()?);
        }

        if let Some(embeds) = body.get("embeds") {
            payload["embeds"] = json!(parse_embeds(embeds)?);
        }
        return Some(Self { payload, files });
    }

    // Show who sent the message. The rest of it is written by the program,
    // so someone who changed the program could use someone else's name there
    pub fn set_account(&mut self, username: &str) {
        if let Some(embed) = self.first_embed() {
            embed.insert("author".to_string(), json!({"name": username}));
        }
    }

    // Add what the server found to the message
    pub fn add_findings(&mut self, findings: &[Finding]) {
        if findings.is_empty() {
            return;
        }

        let lines: Vec<String> = findings.iter().map(Finding::to_string).collect();
        let text: String = lines.join("\n").chars().take(MAX_FIELD_LENGTH).collect();
        let field = json!({"name": "Found by the server", "value": text});

        let Some(embed) = self.first_embed() else {
            return;
        };

        let fields: &mut Value = embed.entry("fields").or_insert_with(|| json!([]));
        if let Some(fields) = fields.as_array_mut() {
            fields.truncate(MAX_FIELDS - 1);
            fields.push(field);
        }
    }

    // Get the first embed, and create it if there isn't one
    fn first_embed(&mut self) -> Option<&mut Map<String, Value>> {
        let is_empty: bool = self.payload["embeds"][0].is_null();
        if is_empty {
            self.payload["embeds"] = json!([{}]);
        }
        return self.payload["embeds"][0].as_object_mut();
    }
}

fn parse_embeds(embeds: &Value) -> Option<&Vec<Value>> {
    let embeds: &Vec<Value> = embeds.as_array()?;

    if !embeds.iter().all(Value::is_object) {
        return None;
    }
    return Some(embeds);
}

// Discord doesn't allow empty messages
fn is_empty(body: &Value, files: &[File]) -> bool {
    let has_content: bool = body.get("content").is_some();
    let has_embeds: bool = body.get("embeds").is_some();

    return files.is_empty() && !has_content && !has_embeds;
}

// The names of the files in the order that they're sent in
fn list_attachments(files: &[File]) -> Vec<Value> {
    let mut attachments: Vec<Value> = Vec::new();

    for (i, file) in files.iter().enumerate() {
        attachments.push(json!({"id": i, "filename": file.name}));
    }
    return attachments;
}

fn decode_files(body: &Value) -> Option<Vec<File>> {
    let mut files: Vec<File> = Vec::new();

    let Some(attachments) = body.get("attachments") else {
        return Some(files);
    };

    for attachment in attachments.as_array()? {
        files.push(decode_file(attachment)?);
    }
    return Some(files);
}

// Convert an attachment ({"name": "", "url": "data:{type};base64,{data}"}) to a file
fn decode_file(attachment: &Value) -> Option<File> {
    let name: &str = attachment["name"].as_str()?;
    if !is_valid_file_name(name) {
        return None;
    }

    let url: &str = attachment["url"].as_str()?;
    let (_, data) = url.strip_prefix("data:")?.split_once(";base64,")?;

    return Some(File {
        name: name.to_string(),
        data: general_purpose::STANDARD.decode(data).ok()?,
    });
}

fn is_valid_file_name(name: &str) -> bool {
    let has_valid_characters: bool = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || FILE_NAME_SYMBOLS.contains(c));

    return !name.is_empty() && has_valid_characters;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lib::finding::Severity;

    #[test]
    fn decodes_the_attachments() {
        let body = json!({
            "embeds": [{"title": "Reborn Anti-Cheat"}],
            "attachments": [{"name": "sysinfo.json", "url": "data:application/json;base64,e30="}],
            "tts": true,
            "allowed_mentions": {"parse": ["everyone"]}
        });
        let message = Message::parse(&body).unwrap();

        let file = File {
            name: String::from("sysinfo.json"),
            data: b"{}".to_vec(),
        };
        assert_eq!(message.files, [file]);

        let payload = json!({
            "embeds": [{"title": "Reborn Anti-Cheat"}],
            "attachments": [{"id": 0, "filename": "sysinfo.json"}],
            "allowed_mentions": {"parse": []}
        });
        assert_eq!(message.payload, payload);
    }

    #[test]
    fn rejects_invalid_messages() {
        let file = json!({"name": "a.txt", "url": "data:text/plain;base64,YQ=="});
        let too_many_files = vec![file; MAX_ATTACHMENTS + 1];

        let bodies = [
            json!({}),
            json!([]),
            json!({"content": 5}),
            json!({"embeds": "text"}),
            json!({"embeds": ["text"]}),
            json!({"attachments": [{"name": "a.txt", "url": "https://example.com"}]}),
            json!({"attachments": [{"name": "a.txt", "url": "data:text/plain;base64,%"}]}),
            json!({"attachments": [{"name": "../a.txt", "url": "data:text/plain;base64,YQ=="}]}),
            json!({"attachments": too_many_files}),
        ];

        for body in bodies {
            assert_eq!(Message::parse(&body), None, "{body}");
        }
    }

    #[test]
    fn adds_the_account_and_findings() {
        let body = json!({"embeds": [{"author": {"name": "someone else"}, "fields": [{}]}]});
        let mut message = Message::parse(&body).unwrap();
        message.set_account("tristan");
        message.add_findings(&[]);
        assert_eq!(message.payload["embeds"][0]["author"]["name"], "tristan");
        assert_eq!(
            message.payload["embeds"][0]["fields"]
                .as_array()
                .unwrap()
                .len(),
            1
        );

        let finding = Finding::new("a", Severity::Info, "é".repeat(2000));
        message.add_findings(&[finding]);
        let text = message.payload["embeds"][0]["fields"][1]["value"]
            .as_str()
            .unwrap();
        assert!(text.starts_with("[info] é"));
        assert_eq!(text.chars().count(), MAX_FIELD_LENGTH);
    }

    #[test]
    fn messages_without_an_embed_show_the_account() {
        for body in [
            json!({"content": "hi"}),
            json!({"content": "hi", "embeds": []}),
        ] {
            let mut message = Message::parse(&body).unwrap();
            message.set_account("tristan");
            assert_eq!(message.payload["embeds"][0]["author"]["name"], "tristan");
        }
    }
}
