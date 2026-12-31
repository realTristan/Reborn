use serenity::all::{
    Client, Command, Context, CreateInteractionResponse, CreateInteractionResponseMessage,
    EditInteractionResponse, EventHandler, GatewayIntents, Interaction, Ready,
};
mod api;
mod commands;
use api::Api;

struct Handler {
    api: Api,
}

#[serenity::async_trait]
impl EventHandler for Handler {
    // Register the commands once the bot is online
    async fn ready(&self, ctx: Context, ready: Ready) {
        println!("Launched: {}", ready.user.name);
        if let Err(e) = Command::set_global_commands(&ctx.http, vec![commands::register()]).await {
            eprintln!("Failed to register the commands: {e}");
        }
    }

    // Reply to the commands
    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        let Interaction::Command(command) = interaction else { return };

        // Discord only waits 3 seconds for a reply, so
        // tell it that the reply is coming before using the api.
        // The reply is only shown to the user who used the command
        let defer = CreateInteractionResponse::Defer(
            CreateInteractionResponseMessage::new().ephemeral(true)
        );
        if let Err(e) = command.create_response(&ctx.http, defer).await {
            return eprintln!("Failed to reply: {e}");
        }
        let reply: String = commands::run(&self.api, &command).await;
        let reply = EditInteractionResponse::new().content(reply);
        if let Err(e) = command.edit_response(&ctx.http, reply).await {
            eprintln!("Failed to reply: {e}");
        }
    }
}

// Get a required environment variable
fn env(name: &str) -> Result<String, String> {
    return match std::env::var(name) {
        Ok(value) if !value.trim().is_empty() => Ok(value),
        _ => Err(format!("{name} is not set. Copy .env.example to .env and fill in the values"))
    };
}

// Start the discord bot
async fn run() -> Result<(), String> {
    // Load the .env file if there is one
    dotenvy::dotenv().ok();
    let token: String = env("DISCORD_TOKEN")?;
    let url: String = std::env::var("API_URL").unwrap_or_else(|_| String::from("http://localhost:8080"));
    let api = Api::new(&url, env("SUPER_SECRET_CODE")?).map_err(|e| e.to_string())?;

    // The bot only uses slash commands, which don't need any message intents
    let mut client: Client = Client::builder(token, GatewayIntents::empty())
        .event_handler(Handler { api })
        .await.map_err(|e| format!("Failed to create the client: {e}"))?;
    return client.start().await.map_err(|e| format!("Failed to run the client: {e}"));
}

// Main function
#[tokio::main]
async fn main() -> std::process::ExitCode {
    return match run().await {
        Ok(_) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    };
}
