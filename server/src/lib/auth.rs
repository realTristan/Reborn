// Library Usages
use std::collections::HashMap;
use std::sync::Mutex;
use subtle::ConstantTimeEq;

// How long an access token can be used for in seconds
const TOKEN_LIFETIME: u64 = 8;

//////////////////////////////////////////////////////////////////////////////////////
//                                                                                  //
//  HOW TOKENS WORK:                                                                //
//                                                                                  //
//      bearer = SHA256(hardware id) or SHA256(discord user id)                     //
//                                                                                  //
//      access_token = SHA256("{bearer}:{time_in_seconds}:{SUPER_SECRET_CODE}")     //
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
        return Self { secret, used_tokens: Mutex::new(HashMap::new()) };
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
            .insert(access_token.to_string(), time + TOKEN_LIFETIME)
            .is_none();
    }

    // Check whether the access token was generated within the past 8 seconds.
    // The tokens are compared in constant time so that the response
    // time doesn't show how much of a guessed token is correct
    fn is_signed(&self, bearer: &str, access_token: &str, time: u64) -> bool {
        return (0..TOKEN_LIFETIME).any(|i| {
            let expected = sha256::digest(format!("{}:{}:{}", bearer, time.saturating_sub(i), self.secret));
            expected.as_bytes().ct_eq(access_token.as_bytes()).into()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::Auth;

    fn token(bearer: &str, time: u64, secret: &str) -> String {
        return sha256::digest(format!("{bearer}:{time}:{secret}"));
    }

    #[test]
    fn accepts_a_token_once() {
        let auth = Auth::new("secret".into());
        let token = token("user", 100, "secret");
        assert!(auth.verify("user", &token, 101));
        for time in 101..=120 {
            assert!(!auth.verify("user", &token, time), "reused at {time}");
        }
    }

    #[test]
    fn rejects_the_first_request_without_a_valid_token() {
        let auth = Auth::new("secret".into());
        assert!(!auth.verify("user", "", 100));
        assert!(!auth.verify("user", "anything", 100));
        assert!(!auth.verify("user", &token("user", 100, "wrong"), 100));
        assert!(!auth.verify("user", &token("someone else", 100, "secret"), 100));
        assert!(!auth.verify("", &token("", 100, "secret"), 100));
    }

    #[test]
    fn rejects_expired_and_future_tokens() {
        let auth = Auth::new("secret".into());
        assert!(auth.verify("user", &token("user", 93, "secret"), 100));
        assert!(!auth.verify("user", &token("user", 92, "secret"), 100));
        assert!(!auth.verify("user", &token("user", 101, "secret"), 100));
    }

    #[test]
    fn forgets_expired_tokens() {
        let auth = Auth::new("secret".into());
        for time in 0..1000 {
            assert!(auth.verify("user", &token("user", time, "secret"), time));
        }
        assert!(auth.used_tokens.lock().unwrap().len() <= 8);
    }
}
