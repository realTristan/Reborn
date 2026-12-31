use super::address::{AddressHash, TrustedProxies};
use super::auth::Auth;
use super::discord::Discord;
use super::handlers::Database;
use super::hash::Hasher;
use super::rate_limit::RateLimiter;
use actix_web::HttpRequest;

// The program sends two requests a minute, and up to 12 of them at
// once when it was offline. The discord bot sends one for every command
const MAX_REQUESTS: u32 = 60;
const REQUEST_SECONDS: u64 = 60;

// A whole LAN tournament has to be able to register from the same address
const MAX_REGISTRATIONS: u32 = 200;
const REGISTRATION_SECONDS: u64 = 60 * 60;

// Everything that the endpoints use
pub struct Services {
    pub db: Database,
    pub discord: Discord,
    pub hasher: Hasher,
    pub proxies: TrustedProxies,

    // The program and the discord bot use different secrets. The one of the program is
    // inside of the .exe that every player has, so it can't be used to create tokens
    pub program_auth: Auth,
    pub bot_auth: Auth,

    pub request_limiter: RateLimiter,
    pub registration_limiter: RateLimiter,
}

impl Services {
    pub fn new(
        db: Database,
        discord: Discord,
        hasher: Hasher,
        proxies: TrustedProxies,
        secrets: Secrets,
    ) -> Self {
        return Self {
            db,
            discord,
            hasher,
            proxies,
            program_auth: Auth::new(secrets.program),
            bot_auth: Auth::new(secrets.bot),
            request_limiter: RateLimiter::new(MAX_REQUESTS, REQUEST_SECONDS),
            registration_limiter: RateLimiter::new(MAX_REGISTRATIONS, REGISTRATION_SECONDS),
        };
    }

    pub fn get_address(&self, req: &HttpRequest) -> Option<AddressHash> {
        return self.proxies.get_address(req, &self.hasher);
    }
}

pub struct Secrets {
    pub program: String,
    pub bot: String,
}

impl Secrets {
    // The server and the bot both have the discord token already, so
    // the secret of the bot is created from it instead of being another setting
    pub fn new(program: String, discord_token: &str) -> Self {
        return Self {
            program,
            bot: sha256::digest(format!("reborn:bot:{discord_token}")),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::Secrets;

    // The discord bot has the same test
    #[test]
    fn bot_secret() {
        let secrets = Secrets::new("program".to_string(), "discord token");
        assert_eq!(secrets.bot, sha256::digest("reborn:bot:discord token"));
    }
}
