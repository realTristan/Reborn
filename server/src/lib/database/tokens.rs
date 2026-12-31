use crate::lib::{handlers::Database, token::Token, utils};
use sqlx::{Row, sqlite::SqliteRow};

// The tokens expire after 24 hours (in milliseconds)
const TOKEN_LIFETIME: i64 = 24 * 60 * 60 * 1000;

impl Database {
    // The get_token_info() function is used to get the channel id,
    // creator_id, and creation time of a token from the database
    // using the provided token.
    pub async fn get_token_info(&self, token: &str) -> Result<Option<Token>, sqlx::Error> {
        self.delete_expired_tokens().await?;

        // Query the database for the token
        let row = sqlx::query("SELECT channel, created_by, created_at FROM tokens WHERE token = ?")
            .bind(token)
            .fetch_optional(&self.conn)
            .await?;

        // Return the token
        return Ok(row.map(create_token));
    }

    // Delete the tokens that were created over 24 hours ago
    async fn delete_expired_tokens(&self) -> Result<(), sqlx::Error> {
        let expired_before: i64 = utils::get_time_millis() - TOKEN_LIFETIME;

        sqlx::query("DELETE FROM tokens WHERE created_at <= ?")
            .bind(expired_before)
            .execute(&self.conn)
            .await?;
        return Ok(());
    }

    // The generate_token() function is used to generate a new token
    // and insert it into the database.
    pub async fn generate_token(&self, channel: i64, user: &str) -> Result<String, sqlx::Error> {
        let token: String = utils::generate_token();
        let created_at: i64 = utils::get_time_millis();

        sqlx::query(
            "INSERT INTO tokens (token, channel, created_by, created_at) VALUES (?, ?, ?, ?)",
        )
        .bind(&token)
        .bind(channel)
        .bind(user)
        .bind(created_at)
        .execute(&self.conn)
        .await?;
        return Ok(token);
    }

    // The delete_token() function is used to delete the
    // provided token from the database. Only the user who created
    // the token can delete it. Returns whether a token was deleted.
    pub async fn delete_token(&self, token: &str, user: &str) -> Result<bool, sqlx::Error> {
        let query = sqlx::query("DELETE FROM tokens WHERE token = ? AND created_by = ?")
            .bind(token)
            .bind(user)
            .execute(&self.conn)
            .await?;
        return Ok(query.rows_affected() > 0);
    }
}

// Convert a row of the database to a token
fn create_token(row: SqliteRow) -> Token {
    let created_at: i64 = row.get("created_at");
    let expires_at: i64 = created_at + TOKEN_LIFETIME;

    return Token {
        channel: row.get("channel"),
        created_by: row.get("created_by"),
        created_at,
        expires_in: expires_at - utils::get_time_millis(),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE_MINUTE: i64 = 60 * 1000;

    #[actix_web::test]
    async fn only_the_creator_can_delete() {
        let db = Database::in_memory().await;
        let token = db.generate_token(5, "me").await.unwrap();

        assert!(!db.delete_token(&token, "someone").await.unwrap());
        assert!(db.delete_token(&token, "me").await.unwrap());
        assert!(!db.delete_token(&token, "me").await.unwrap());
    }

    #[actix_web::test]
    async fn token_info() {
        let db = Database::in_memory().await;
        let token = db.generate_token(5, "me").await.unwrap();
        let info = db.get_token_info(&token).await.unwrap().unwrap();

        assert_eq!(info.channel, 5);
        assert_eq!(info.created_by, "me");
        assert!(info.expires_in <= TOKEN_LIFETIME);
        assert!(info.expires_in > TOKEN_LIFETIME - ONE_MINUTE);
    }

    #[actix_web::test]
    async fn tokens_expire_after_a_day() {
        let db = Database::in_memory().await;
        let token = db.generate_token(5, "me").await.unwrap();

        sqlx::query("UPDATE tokens SET created_at = created_at - ?")
            .bind(TOKEN_LIFETIME)
            .execute(&db.conn)
            .await
            .unwrap();

        let info = db.get_token_info(&token).await.unwrap();
        assert!(info.is_none());
    }
}
