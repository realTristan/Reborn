// Library Usages
use std::collections::HashMap;
use std::sync::Mutex;
use subtle::ConstantTimeEq;

// How long an access token can be used for in seconds
const TOKEN_LIFETIME: u64 = 8;

// How many seconds the clock of an user can be ahead of ours
const MAX_CLOCK_AHEAD: u64 = 5;

//////////////////////////////////////////////////////////////////////////////////////
//                                                                                  //
//  HOW TOKENS WORK:                                                                //
//                                                                                  //
//      bearer = SHA256(hardware id) or SHA256(discord user id)                     //
//                                                                                  //
//      access_token = SHA256("{bearer}:{time_in_seconds}:{secret}")                //
//                                                                                  //
//      secret = SUPER_SECRET_CODE for the program                                  //
//      secret = SHA256("reborn:bot:{DISCORD_TOKEN}") for the discord bot           //
//                                                                                  //
//////////////////////////////////////////////////////////////////////////////////////
pub struct Auth {
    // The secret code is what's used to prevent
    // users trying to abuse the api from being able
    // to generate their own auth tokens
    secret: String,

    // The access tokens that were already used, and when they can
    // be forgotten. This is so that abusers can't access the api
    // using a previous token.
    used_tokens: Mutex<HashMap<String, u64>>,
}

impl Auth {
    pub fn new(secret: String) -> Self {
        return Self {
            secret,
            used_tokens: Mutex::default(),
        };
    }

    // The verify() function is used to check whether the provided
    // auth token is valid. The token has to be created within the
    // past 8 seconds with the correct secret code, and can only
    // be used once.
    pub fn verify(&self, bearer: &str, access_token: &str, time: u64) -> bool {
        if bearer.is_empty() || !self.is_signed(bearer, access_token, time) {
            return false;
        }

        // Lock the used tokens. If another thread panicked while using
        // them the data is still valid, so it's safe to keep going
        let mut used_tokens = self.used_tokens.lock().unwrap_or_else(|e| e.into_inner());

        // Remove the expired tokens so that the storage can't overflow
        used_tokens.retain(|_, expires_at| *expires_at > time);

        // If the token was already used, insert() returns the previous value
        return used_tokens
            .insert(
                access_token.to_string(),
                time + TOKEN_LIFETIME + MAX_CLOCK_AHEAD,
            )
            .is_none();
    }

    // Check whether the access token was generated within the past 8 seconds.
    // The tokens are compared in constant time so that the response
    // time doesn't show how much of a guessed token is correct
    fn is_signed(&self, bearer: &str, access_token: &str, time: u64) -> bool {
        let oldest: u64 = time.saturating_sub(TOKEN_LIFETIME - 1);

        for created_at in oldest..=time + MAX_CLOCK_AHEAD {
            let expected: String = generate_access_token(bearer, created_at, &self.secret);
            let is_equal: bool = expected.as_bytes().ct_eq(access_token.as_bytes()).into();

            if is_equal {
                return true;
            }
        }
        return false;
    }
}

// Generate the access token for a bearer at the provided time in seconds
fn generate_access_token(bearer: &str, time: u64, secret: &str) -> String {
    return sha256::digest(format!("{bearer}:{time}:{secret}"));
}

#[cfg(test)]
mod tests {
    use super::{Auth, MAX_CLOCK_AHEAD, TOKEN_LIFETIME, generate_access_token};

    const SECRET: &str = "secret";

    fn create_auth() -> Auth {
        return Auth::new(SECRET.to_string());
    }

    // The bot and program have to generate the same token
    #[test]
    fn access_token() {
        assert_eq!(
            generate_access_token("bearer", 100, "secret"),
            sha256::digest("bearer:100:secret")
        );
    }

    #[test]
    fn accepts_a_token_once() {
        let auth = create_auth();
        let token = generate_access_token("user", 100, SECRET);
        assert!(auth.verify("user", &token, 101));

        for time in 101..=120 {
            assert!(!auth.verify("user", &token, time), "reused at {time}");
        }
    }

    // A token from the future is valid for longer, so it has to be remembered for longer
    #[test]
    fn accepts_a_token_from_the_future_once() {
        let auth = create_auth();
        let token = generate_access_token("user", 100 + MAX_CLOCK_AHEAD, SECRET);
        assert!(auth.verify("user", &token, 100));

        for time in 101..=120 {
            assert!(!auth.verify("user", &token, time), "reused at {time}");
        }
    }

    #[test]
    fn rejects_the_first_request_without_a_valid_token() {
        let auth = create_auth();
        let wrong_secret = generate_access_token("user", 100, "wrong");
        let wrong_user = generate_access_token("someone else", 100, SECRET);
        let no_user = generate_access_token("", 100, SECRET);

        assert!(!auth.verify("user", "", 100));
        assert!(!auth.verify("user", "anything", 100));
        assert!(!auth.verify("user", &wrong_secret, 100));
        assert!(!auth.verify("user", &wrong_user, 100));
        assert!(!auth.verify("", &no_user, 100));
    }

    #[test]
    fn rejects_expired_and_future_tokens() {
        let auth = create_auth();
        let oldest = generate_access_token("user", 93, SECRET);
        let expired = generate_access_token("user", 92, SECRET);
        let clock_ahead = generate_access_token("user", 105, SECRET);
        let future = generate_access_token("user", 106, SECRET);

        assert!(auth.verify("user", &oldest, 100));
        assert!(auth.verify("user", &clock_ahead, 100));
        assert!(!auth.verify("user", &expired, 100));
        assert!(!auth.verify("user", &future, 100));
    }

    #[test]
    fn forgets_expired_tokens() {
        let auth = create_auth();

        for time in 0..1000 {
            let token = generate_access_token("user", time, SECRET);
            assert!(auth.verify("user", &token, time));
        }

        let used_tokens = auth.used_tokens.lock().unwrap().len();
        assert!(used_tokens as u64 <= TOKEN_LIFETIME + MAX_CLOCK_AHEAD);
    }
}
