mod api;
mod commands;

use api::Api;
use serenity::all::{
    Client, Command, CommandInteraction, Context, CreateInteractionResponse,
    CreateInteractionResponseMessage, EditInteractionResponse, EventHandler, GatewayIntents,
    Interaction, Ready,
};
use std::process::ExitCode;

const DEFAULT_API_URL: &str = "http://localhost:8080";

struct Handler {
    api: Api,
}

impl Handler {
    async fn reply(&self, ctx: &Context, command: &CommandInteraction) -> serenity::Result<()> {
        // Discord only waits 3 seconds for a reply, so
        // tell it that the reply is coming before using the api.
        // The reply is only shown to the user who used the command
        let message = CreateInteractionResponseMessage::new().ephemeral(true);
        let defer = CreateInteractionResponse::Defer(message);
        command.create_response(&ctx.http, defer).await?;

        let reply: String = commands::run(&self.api, command).await;
        let reply = EditInteractionResponse::new().content(reply);
        command.edit_response(&ctx.http, reply).await?;
        return Ok(());
    }
}

#[serenity::async_trait]
impl EventHandler for Handler {
    // Register the commands once the bot is online
    async fn ready(&self, ctx: Context, ready: Ready) {
        println!("Launched: {}", ready.user.name);

        let commands = vec![commands::register()];
        if let Err(e) = Command::set_global_commands(&ctx.http, commands).await {
            eprintln!("Failed to register the commands: {e}");
        }
    }

    // Reply to the commands
    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        let Interaction::Command(command) = interaction else {
            return;
        };

        if let Err(e) = self.reply(&ctx, &command).await {
            eprintln!("Failed to reply: {e}");
        }
    }
}

// Get a required environment variable
fn env(name: &str) -> Result<String, String> {
    let value: String = std::env::var(name).unwrap_or_default();

    if value.trim().is_empty() {
        return Err(format!(
            "{name} is not set. Copy .env.example to .env and fill in the values"
        ));
    }
    return Ok(value);
}

// Start the discord bot
async fn run() -> Result<(), String> {
    // Load the .env file if there is one
    dotenvy::dotenv().ok();

    let token: String = env("DISCORD_TOKEN")?;
    let secret: String = env("SUPER_SECRET_CODE")?;
    let url: String = std::env::var("API_URL").unwrap_or_else(|_| DEFAULT_API_URL.to_string());

    let api = Api::new(&url, secret).map_err(|e| e.to_string())?;
    let handler = Handler { api };

    // The bot only uses slash commands, which don't need any message intents
    let mut client: Client = Client::builder(token, GatewayIntents::empty())
        .event_handler(handler)
        .await
        .map_err(|e| format!("Failed to create the client: {e}"))?;

    return client
        .start()
        .await
        .map_err(|e| format!("Failed to run the client: {e}"));
}

// Main function
#[tokio::main]
async fn main() -> ExitCode {
    if let Err(e) = run().await {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }
    return ExitCode::SUCCESS;
}
