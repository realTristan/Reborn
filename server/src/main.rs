#![allow(special_module_name)]

mod lib;
mod routes;
#[cfg(test)]
mod tests;

use actix_web::{App, HttpServer, middleware::NormalizePath, web};
use lib::{
    auth::Auth,
    discord::{DISCORD_API, Discord},
    handlers::Database,
};
use std::io::{Error, Result};

const DATABASE_PATH: &str = "database.sqlite";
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

#[actix_web::main]
async fn main() -> Result<()> {
    // Load the .env file if there is one
    dotenvy::dotenv().ok();

    let auth = Auth::new(env("SUPER_SECRET_CODE")?);
    let discord = Discord::new(DISCORD_API, env("DISCORD_TOKEN")?).map_err(Error::other)?;

    // Establish a connection to the database
    let db = Database::init(DATABASE_PATH).await.map_err(Error::other)?;

    // These are shared between all the threads of the server
    let auth = web::Data::new(auth);
    let discord = web::Data::new(discord);
    let db = web::Data::new(db);

    // Start the server on http://127.0.0.1:8080/
    let address: String =
        std::env::var("BIND_ADDRESS").unwrap_or_else(|_| DEFAULT_ADDRESS.to_string());
    println!("Listening on http://{address}");

    let server = HttpServer::new(move || {
        App::new()
            .app_data(db.clone())
            .app_data(auth.clone())
            .app_data(discord.clone())
            .configure(routes::configure)
            // Trim path trailing slashes
            .wrap(NormalizePath::trim())
    });
    return server.bind(address)?.run().await;
}

// Bearer Token Verification
//
// The bearer token is just the users sha256(hwid)
// The bearer token is only used for keeping track of the access token cache
// Thus it doesn't need to be really complicated.

// HWID Spoofers
//
// When the user logs in, it will check whether they have the
// same hwid as when they first registered. If not, then it will
// send a message to the discord channel notifying the mods
// that the user has a different hwid.
//
// It will also keep track of how many unique hwids the user
// has used. This way, mods can track whether the user is using
// a hardware id spoofer. (what cheaters use to prevent being banned)

// Account Login
//
// To make sure the user doesn't just make a different account each time
// they use the anti-cheat, there will be no signout button.
//
// When the user first installs the program, it will check if an account is
// already registered with their hwid, if one is, it will automatically sign in
// using the account registered to that hwid.
//
//
// No password. Just an username, email, and hwid.
//
// When an user registers an account, if the api request is successfully, switch
// from the register page to the actual anti-cheat page. Else, display an error.
//
// When a user launches the app, it will check if an account is already registered with
// the users hwid, if so, it will send the user to the anti-cheat page.

// Discord Channel Tokens
//
// Have an algorithm for disguising the discord channel ids.
// This is so no can just use any discord channel id and make it
// send messages with the bot.
//
// Instead, an encrypted channel id will be sent to the
// user when they need to get a vac token. Then have a way
// to decrypt the token and get access to the channel id
