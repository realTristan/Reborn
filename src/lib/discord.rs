use super::data_url;
use super::detection::finding::{Finding, Severity, highest_severity};
use super::detection::macros::{Counts, InputSummary};
use super::global;
use serde_json::{Value, json};

const TITLE: &str = "Reborn Anti-Cheat";
const REPORT_NAME: &str = "sysinfo.json";
const SCREENSHOT_NAME: &str = "screenshot.png";

// The colors of the embeds
const GREEN: u32 = 0x00ff00;
const ORANGE: u32 = 0xffa500;
const RED: u32 = 0xff0000;

// Discord's limit for the text of a field
const MAX_FIELD_LENGTH: usize = 1024;
const MORE_FINDINGS: &str = "More findings are in sysinfo.json";
const NO_FINDINGS: &str = "Nothing new";

// Create the message that notifies the staff
// that this user has started the anti-cheat
pub fn create_start_message(name: &str, findings: &[Finding]) -> Value {
    let description: String = format!("{name} has started the anti-cheat.");
    let fields: Vec<Value> = vec![create_findings_field(findings)];

    let embed: Value = create_embed(&description, get_color(findings), fields);
    return json!({"embeds": [embed]});
}

// Create the message that notifies the staff
// that this user has stopped the anti-cheat
pub fn create_stop_message(name: &str, input: &InputSummary, findings: &[Finding]) -> Value {
    let description: String = format!("{name} has stopped the anti-cheat!");

    let embed: Value = create_embed(&description, RED, create_fields(input, findings));
    return json!({"embeds": [embed]});
}

// Create the message with the report of the last minute
pub fn create_data_message(
    name: &str,
    input: &InputSummary,
    findings: &[Finding],
    report: &[u8],
    screenshot: Option<&[u8]>,
) -> Value {
    let description: String = format!("User: {name}");
    let mut embed: Value = create_embed(
        &description,
        get_color(findings),
        create_fields(input, findings),
    );
    let mut attachments: Vec<Value> = vec![json!({
        "name": REPORT_NAME,
        "url": data_url::encode_json(report)
    })];

    if let Some(screenshot) = screenshot {
        embed["thumbnail"] = json!({"url": format!("attachment://{SCREENSHOT_NAME}")});
        attachments.push(json!({
            "name": SCREENSHOT_NAME,
            "url": data_url::encode_png(screenshot)
        }));
    }

    return json!({
        "embeds": [embed],
        "attachments": attachments
    });
}

// The embed that's used for every message
fn create_embed(description: &str, color: u32, fields: Vec<Value>) -> Value {
    return json!({
        "title": TITLE,
        "description": description,
        "color": color,
        "fields": fields,
        "timestamp": global::get_iso_timestamp()
    });
}

fn get_color(findings: &[Finding]) -> u32 {
    return match highest_severity(findings) {
        Some(Severity::Likely) => RED,
        Some(Severity::Suspicious) => ORANGE,
        Some(Severity::Info) | None => GREEN,
    };
}

fn create_fields(input: &InputSummary, findings: &[Finding]) -> Vec<Value> {
    return vec![
        create_field("Mouse clicks", &describe_counts(&input.mouse), true),
        create_field("Key presses", &describe_counts(&input.keyboard), true),
        create_findings_field(findings),
    ];
}

fn create_field(name: &str, value: &str, inline: bool) -> Value {
    return json!({"name": name, "value": value, "inline": inline});
}

fn describe_counts(counts: &Counts) -> String {
    return format!(
        "{} (at most {:.1} a second)",
        counts.presses, counts.fastest_rate
    );
}

// Put every finding on its own line, for as long as there's enough space
fn create_findings_field(findings: &[Finding]) -> Value {
    let max_length: usize = MAX_FIELD_LENGTH - MORE_FINDINGS.len();
    let mut text = String::new();

    for finding in findings {
        let line: String = format!("{finding}\n");

        if text.len() + line.len() > max_length {
            text.push_str(MORE_FINDINGS);
            break;
        }
        text.push_str(&line);
    }

    if text.is_empty() {
        text.push_str(NO_FINDINGS);
    }
    return create_field("Findings", text.trim_end(), false);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_finding(severity: Severity) -> Finding {
        return Finding::new("macro_mouse", severity, "Because");
    }

    #[test]
    fn data_message() {
        let input = InputSummary::default();
        let findings = [create_finding(Severity::Likely)];
        let message = create_data_message("tristan", &input, &findings, b"{}", Some(b"image"));
        let embed = &message["embeds"][0];

        assert_eq!(embed["description"], "User: tristan");
        assert_eq!(embed["color"], RED);
        assert_eq!(embed["thumbnail"]["url"], "attachment://screenshot.png");
        assert_eq!(embed["fields"][2]["value"], "[likely] Because");
        assert_eq!(message["attachments"][0]["name"], "sysinfo.json");
        assert_eq!(message["attachments"][1]["name"], "screenshot.png");
    }

    #[test]
    fn data_message_without_a_screenshot() {
        let input = InputSummary::default();
        let message = create_data_message("tristan", &input, &[], b"{}", None);
        let embed = &message["embeds"][0];

        assert!(embed.get("thumbnail").is_none());
        assert_eq!(embed["color"], GREEN);
        assert_eq!(embed["fields"][2]["value"], NO_FINDINGS);
        assert_eq!(message["attachments"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn long_findings_fit_in_the_field() {
        let findings = vec![create_finding(Severity::Info); 100];
        let message = create_start_message("tristan", &findings);
        let text = message["embeds"][0]["fields"][0]["value"].as_str().unwrap();

        assert!(text.len() <= MAX_FIELD_LENGTH);
        assert!(text.ends_with(MORE_FINDINGS));
    }
}
