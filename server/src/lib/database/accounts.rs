use crate::lib::handlers::Database;

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct User {
    pub id: i64,
    pub username: String,
}

// Database Implementation that contains all the
// functions for manipulating the sqlite db data
impl Database {
    // The get_user() function is used to get the
    // account of the provided hwid, if there is one.
    pub async fn get_user(&self, hwid: &str) -> Result<Option<User>, sqlx::Error> {
        return sqlx::query_as("SELECT id, username FROM users WHERE hwid = ?")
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
        // Someone could look like another player with different letter cases, so
        // those are ignored. This is a single query so that two requests at the
        // same time can't both register the same username
        let query = sqlx::query(
            "INSERT INTO users (username, hwid) SELECT ?1, ?2
             WHERE NOT EXISTS (SELECT 1 FROM users WHERE username = ?1 COLLATE IGNORE_CASE OR hwid = ?2)",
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
            ("Tristan", "hwid2", false),
            ("other", "hwid1", false),
            ("élodie", "hwid3", true),
            ("Élodie", "hwid4", false),
        ];

        for (username, hwid, expected) in accounts {
            let registered = db.register_user_to_database(username, hwid).await.unwrap();
            assert_eq!(registered, expected, "{username} {hwid}");
        }

        let user = db.get_user("hwid1").await.unwrap().unwrap();
        assert_eq!(user.username, "tristan");
        assert_eq!(db.get_user("hwid2").await.unwrap(), None);
    }

    // Opening it a second time checks that an existing database still works
    #[actix_web::test]
    async fn creates_the_database_file() {
        let file_name = format!("reborn-{}.sqlite", std::process::id());
        let path = std::env::temp_dir().join(file_name);

        for _ in 0..2 {
            let db = Database::init(path.to_str().unwrap()).await.unwrap();
            db.get_user("hwid").await.unwrap();
            db.conn.close().await;
        }
        std::fs::remove_file(path).unwrap();
    }
}
