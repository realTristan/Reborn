#![allow(special_module_name)]

mod lib;
mod routes;
#[cfg(test)]
mod tests;

use actix_web::{App, HttpServer, middleware::NormalizePath, web};
use lib::{
    address::TrustedProxies,
    discord::{DISCORD_API, Discord},
    handlers::Database,
    hash::Hasher,
    services::{Secrets, Services},
};
use std::io::{Error, Result};
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

const DATABASE_PATH: &str = "database.sqlite";
const HASH_KEY_PATH: &str = "hash.key";
const CLEANUP_INTERVAL: Duration = Duration::from_secs(60 * 60);
const DEFAULT_ADDRESS: &str = "127.0.0.1:8080";

// Get a required environment variable
fn env(name: &str) -> Result<String> {
    let value: String = std::env::var(name).unwrap_or_default();

    if value.trim().is_empty() {
        let message =
            format!("{name} is not set. Copy .env.example to .env and fill in the values");
        return Err(Error::other(message));
    }
    return Ok(value);
}

// Connect to everything that the endpoints use
async fn create_services() -> Result<Services> {
    let discord_token: String = env("DISCORD_TOKEN")?;
    let secrets = Secrets::new(env("SUPER_SECRET_CODE")?, &discord_token);

    let proxies: String = std::env::var("TRUSTED_PROXIES").unwrap_or_default();
    let proxies = TrustedProxies::parse(&proxies).map_err(Error::other)?;

    let db = Database::init(DATABASE_PATH).await.map_err(Error::other)?;
    let discord = Discord::new(DISCORD_API, discord_token).map_err(Error::other)?;
    let hasher = Hasher::from_file(Path::new(HASH_KEY_PATH))
        .map_err(|e| Error::other(format!("Failed to read {HASH_KEY_PATH}: {e}")))?;

    return Ok(Services::new(db, discord, hasher, proxies, secrets));
}

// Delete the hashes of old addresses, even if nobody is using the server
async fn delete_old_addresses(services: web::Data<Services>) {
    loop {
        if let Err(e) = services.db.delete_old_addresses().await {
            eprintln!("Failed to delete the old addresses: {e}");
        }
        actix_web::rt::time::sleep(CLEANUP_INTERVAL).await;
    }
}

// Start the server, and wait until it's stopped
async fn run() -> Result<()> {
    // Load the .env file if there is one
    dotenvy::dotenv().ok();

    // The services are shared between all the threads of the server
    let services = web::Data::new(create_services().await?);
    actix_web::rt::spawn(delete_old_addresses(services.clone()));

    // Start the server on http://127.0.0.1:8080/
    let address: String =
        std::env::var("BIND_ADDRESS").unwrap_or_else(|_| DEFAULT_ADDRESS.to_string());

    let server = HttpServer::new(move || {
        App::new()
            .app_data(services.clone())
            .configure(routes::configure)
            // Trim path trailing slashes
            .wrap(NormalizePath::trim())
    })
    .bind(&address)
    .map_err(|e| Error::other(format!("Failed to listen on {address}: {e}")))?;

    println!("Listening on http://{address}");
    return server.run().await;
}

#[actix_web::main]
async fn main() -> ExitCode {
    if let Err(e) = run().await {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }
    return ExitCode::SUCCESS;
}
