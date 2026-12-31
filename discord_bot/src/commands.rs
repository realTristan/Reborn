use crate::api::Api;
use serenity::all::{
    CommandInteraction, CommandOptionType, CreateCommand, CreateCommandOption, Permissions,
    ResolvedOption, ResolvedValue,
};

const COMMAND: &str = "token";
const CREATE: &str = "create";
const DELETE: &str = "delete";
const INFO: &str = "info";

const TOKEN_LENGTH: u16 = 64;
const INVALID_COMMAND: &str = "Invalid command";

// The /token command. Only members who can manage channels are able to
// use it by default. This can be changed in the server settings on discord.
pub fn register() -> CreateCommand {
    let create = create_subcommand(CREATE, "Create a token for this channel");
    let delete = create_subcommand(DELETE, "Delete one of your tokens");
    let info = create_subcommand(INFO, "Get information about a token");

    return CreateCommand::new(COMMAND)
        .description("Manage the tokens for the Reborn Anti-Cheat")
        .default_member_permissions(Permissions::MANAGE_CHANNELS)
        .add_option(create)
        .add_option(delete.add_sub_option(create_token_option()))
        .add_option(info.add_sub_option(create_token_option()));
}

fn create_subcommand(name: &str, description: &str) -> CreateCommandOption {
    return CreateCommandOption::new(CommandOptionType::SubCommand, name, description);
}

fn create_token_option() -> CreateCommandOption {
    return CreateCommandOption::new(CommandOptionType::String, "token", "The token")
        .required(true)
        .min_length(TOKEN_LENGTH)
        .max_length(TOKEN_LENGTH);
}

// Run the /token command and return the reply
pub async fn run(api: &Api, command: &CommandInteraction) -> String {
    let user_id: u64 = command.user.id.get();
    let channel_id: u64 = command.channel_id.get();
    let options: Vec<ResolvedOption> = command.data.options();

    let Some((name, args)) = get_subcommand(&options) else {
        return String::from(INVALID_COMMAND);
    };
    let token: &str = get_token(args);

    let result: Result<String, String> = match name {
        CREATE => api.create_token(user_id, channel_id).await,
        DELETE => api.delete_token(user_id, token).await,
        INFO => api.token_info(user_id, token).await,
        _ => Err(String::from(INVALID_COMMAND)),
    };
    return result.unwrap_or_else(|e| format!("An error has occurred: {e}"));
}

// Get the name and options of the subcommand
fn get_subcommand<'a>(
    options: &'a [ResolvedOption<'a>],
) -> Option<(&'a str, &'a [ResolvedOption<'a>])> {
    let option: &ResolvedOption = options.first()?;

    return match &option.value {
        ResolvedValue::SubCommand(args) => Some((option.name, args)),
        _ => None,
    };
}

// Get the token that was typed by the user, if the subcommand has one
fn get_token<'a>(args: &[ResolvedOption<'a>]) -> &'a str {
    let Some(option) = args.first() else {
        return "";
    };

    return match option.value {
        ResolvedValue::String(token) => token,
        _ => "",
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    // An interaction in the format that discord sends
    fn create_interaction(options: Value) -> CommandInteraction {
        let interaction = json!({
            "id": "1",
            "application_id": "1",
            "type": 2,
            "token": "t",
            "version": 1,
            "channel_id": "5",
            "locale": "en-US",
            "entitlements": [],
            "attachment_size_limit": 1,
            "authorizing_integration_owners": {},
            "user": {"id": "7", "username": "host", "discriminator": "0", "avatar": null},
            "data": {"id": "2", "name": COMMAND, "type": 1, "options": options}
        });
        return serde_json::from_value(interaction).unwrap();
    }

    fn create_options(name: &str, token: Option<&str>) -> Value {
        let mut args: Vec<Value> = Vec::new();

        if let Some(token) = token {
            args.push(json!({"name": "token", "type": 3, "value": token}));
        }
        return json!([{"name": name, "type": 1, "options": args}]);
    }

    #[test]
    fn command() {
        let command = serde_json::to_value(register()).unwrap();
        let options = command["options"].as_array().unwrap();
        let names: Vec<&Value> = options.iter().map(|option| &option["name"]).collect();

        assert_eq!(names, [CREATE, DELETE, INFO]);
    }

    #[tokio::test]
    async fn reads_the_options() {
        // Nothing is running on this port
        let api = Api::new("http://127.0.0.1:1", String::from("secret")).unwrap();
        let token = "a".repeat(64);

        let commands = [
            (create_options(INFO, Some("bad")), "Invalid token"),
            (create_options(DELETE, Some(&token)), "not available"),
            (create_options(CREATE, None), "not available"),
            (json!([]), INVALID_COMMAND),
        ];

        for (options, expected) in commands {
            let reply = run(&api, &create_interaction(options)).await;
            assert!(reply.ends_with(expected), "{reply}");
        }
    }
}
