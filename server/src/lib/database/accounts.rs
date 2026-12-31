use crate::lib::handlers::Database;

// Database Implementation that contains all the
// functions for manipulating the sqlite db data
impl Database {
    // The account_hwid_exists() function is used to check whether
    // the provided hwid already has an account. If it does, then
    // it will return the username of the user with the provided hwid.
    pub async fn account_hwid_exists(&self, hwid: &str) -> Result<Option<String>, sqlx::Error> {
        return sqlx::query_scalar("SELECT username FROM users WHERE hwid = ?")
            .bind(hwid)
            .fetch_optional(&self.conn)
            .await;
    }

    // The register_user_to_database() function is used to register an
    // user to the sqlite database. The username is bound to the hwid, so this
    // returns false if either of them is already being used for an account.
    pub async fn register_user_to_database(
        &self,
        username: &str,
        hwid: &str,
    ) -> Result<bool, sqlx::Error> {
        // This is a single query so that two requests at the
        // same time can't both register the same username
        let query = sqlx::query(
            "INSERT INTO users (username, hwid) SELECT ?1, ?2
             WHERE NOT EXISTS (SELECT 1 FROM users WHERE username = ?1 OR hwid = ?2)",
        )
        .bind(username)
        .bind(hwid)
        .execute(&self.conn)
        .await?;
        return Ok(query.rows_affected() == 1);
    }
}

#[cfg(test)]
mod tests {
    use super::Database;

    #[actix_web::test]
    async fn usernames_and_hwids_are_unique() {
        let db = Database::in_memory().await;
        let accounts = [
            ("tristan", "hwid1", true),
            ("tristan", "hwid2", false),
            ("other", "hwid1", false),
        ];

        for (username, hwid, expected) in accounts {
            let registered = db.register_user_to_database(username, hwid).await.unwrap();
            assert_eq!(registered, expected, "{username} {hwid}");
        }

        let username = db.account_hwid_exists("hwid1").await.unwrap();
        assert_eq!(username.as_deref(), Some("tristan"));

        let username = db.account_hwid_exists("hwid2").await.unwrap();
        assert_eq!(username, None);
    }

    // Opening it a second time checks that an existing database still works
    #[actix_web::test]
    async fn creates_the_database_file() {
        let file_name = format!("reborn-{}.sqlite", std::process::id());
        let path = std::env::temp_dir().join(file_name);

        for _ in 0..2 {
            let db = Database::init(path.to_str().unwrap()).await.unwrap();
            db.account_hwid_exists("hwid").await.unwrap();
            db.conn.close().await;
        }
        std::fs::remove_file(path).unwrap();
    }
}
