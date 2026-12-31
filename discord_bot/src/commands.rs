use crate::api::Api;
use serenity::all::{
    CommandInteraction, CommandOptionType, CreateCommand, CreateCommandOption, Permissions,
    ResolvedOption, ResolvedValue,
};

// The /token command. Only members who can manage channels are able to
// use it by default. This can be changed in the server settings on discord.
pub fn register() -> CreateCommand {
    let token = || {
        CreateCommandOption::new(CommandOptionType::String, "token", "The token")
            .required(true)
            .min_length(64)
            .max_length(64)
    };
    return CreateCommand::new("token")
        .description("Manage the tokens for the Reborn Anti-Cheat")
        .default_member_permissions(Permissions::MANAGE_CHANNELS)
        .add_option(CreateCommandOption::new(
            CommandOptionType::SubCommand, "create", "Create a token for this channel"
        ))
        .add_option(CreateCommandOption::new(
            CommandOptionType::SubCommand, "delete", "Delete one of your tokens"
        ).add_sub_option(token()))
        .add_option(CreateCommandOption::new(
            CommandOptionType::SubCommand, "info", "Get information about a token"
        ).add_sub_option(token()));
}

// Run the /token command and return the reply
pub async fn run(api: &Api, command: &CommandInteraction) -> String {
    let user_id: u64 = command.user.id.get();
    let options = command.data.options();

    // Get the subcommand and its token
    let Some(ResolvedOption { name, value: ResolvedValue::SubCommand(args), .. }) = options.first() else {
        return String::from("Invalid command");
    };
    let token: &str = match args.first() {
        Some(ResolvedOption { value: ResolvedValue::String(token), .. }) => token,
        _ => "",
    };

    let result = match *name {
        "create" => api.create_token(user_id, command.channel_id.get()).await,
        "delete" => api.delete_token(user_id, token).await,
        "info" => api.token_info(user_id, token).await,
        _ => Err(String::from("Invalid command")),
    };
    return result.unwrap_or_else(|e| format!("An error has occurred: {e}"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // An interaction in the format that discord sends
    fn interaction(options: serde_json::Value) -> CommandInteraction {
        return serde_json::from_value(json!({
            "id": "1", "application_id": "1", "type": 2, "token": "t", "version": 1,
            "channel_id": "5", "locale": "en-US", "entitlements": [], "attachment_size_limit": 1,
            "authorizing_integration_owners": {},
            "user": {"id": "7", "username": "host", "discriminator": "0", "avatar": null},
            "data": {"id": "2", "name": "token", "type": 1, "options": options}
        })).unwrap();
    }

    #[test]
    fn command() {
        let command = serde_json::to_value(register()).unwrap();
        let names: Vec<_> = command["options"].as_array().unwrap().iter().map(|o| &o["name"]).collect();
        assert_eq!(names, ["create", "delete", "info"]);
    }

    #[tokio::test]
    async fn reads_the_options() {
        let api = Api::new("http://127.0.0.1:1", String::from("secret")).unwrap();
        let options = |name: &str, token: &str| json!([{"name": name, "type": 1, "options": [{"name": "token", "type": 3, "value": token}]}]);
        assert!(run(&api, &interaction(options("info", "bad"))).await.ends_with("Invalid token"));
        assert!(run(&api, &interaction(options("delete", &"a".repeat(64)))).await.ends_with("not available"));
        assert!(run(&api, &interaction(json!([{"name": "create", "type": 1, "options": []}]))).await.ends_with("not available"));
        assert_eq!(run(&api, &interaction(json!([]))).await, "Invalid command");
    }
}
