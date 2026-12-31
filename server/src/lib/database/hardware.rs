use crate::lib::{handlers::Database, hardware::Parts, utils};
use sqlx::{Error, Row};
use std::collections::BTreeMap;

// Another account, and which parts are the same
#[derive(Debug, PartialEq)]
pub struct SameParts {
    pub username: String,
    pub parts: Vec<String>,
}

impl Database {
    // Get the parts of a user. The ones that were hashed with
    // an old key are skipped, because they can't be compared
    pub async fn get_hardware(&self, user_id: i64, key_id: &str) -> Result<Parts, Error> {
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT part, hash FROM hardware WHERE user_id = ? AND key_id = ?")
                .bind(user_id)
                .bind(key_id)
                .fetch_all(&self.conn)
                .await?;
        return Ok(rows.into_iter().collect());
    }

    // Save the parts, and remember when the changed ones were changed
    pub async fn save_hardware(
        &self,
        user_id: i64,
        key_id: &str,
        parts: &Parts,
        changed: &[String],
    ) -> Result<(), Error> {
        let mut transaction = self.conn.begin().await?;

        for (part, hash) in parts {
            sqlx::query(
                "INSERT OR REPLACE INTO hardware (user_id, part, hash, key_id) VALUES (?, ?, ?, ?)",
            )
            .bind(user_id)
            .bind(part)
            .bind(hash)
            .bind(key_id)
            .execute(&mut *transaction)
            .await?;
        }

        for part in changed {
            sqlx::query("INSERT OR REPLACE INTO hardware_changes (user_id, part, changed_at) VALUES (?, ?, ?)")
                .bind(user_id)
                .bind(part)
                .bind(utils::get_time_millis())
                .execute(&mut *transaction)
                .await?;
        }
        return transaction.commit().await;
    }

    // Get the parts that were changed in the last days
    pub async fn get_changed_parts(&self, user_id: i64, days: i64) -> Result<Vec<String>, Error> {
        let oldest: i64 = utils::get_time_millis() - days * utils::MILLIS_PER_DAY;

        return sqlx::query_scalar(
            "SELECT part FROM hardware_changes WHERE user_id = ? AND changed_at > ? ORDER BY part",
        )
        .bind(user_id)
        .bind(oldest)
        .fetch_all(&self.conn)
        .await;
    }

    // Find the other accounts that have the same parts
    pub async fn find_same_parts(
        &self,
        user_id: i64,
        parts: &Parts,
    ) -> Result<Vec<SameParts>, Error> {
        let mut accounts: BTreeMap<String, Vec<String>> = BTreeMap::new();

        for (part, hash) in parts {
            let rows = sqlx::query(
                "SELECT username FROM hardware JOIN users ON users.id = hardware.user_id
                 WHERE part = ? AND hash = ? AND user_id != ?",
            )
            .bind(part)
            .bind(hash)
            .bind(user_id)
            .fetch_all(&self.conn)
            .await?;

            for row in rows {
                let username: String = row.get("username");
                accounts.entry(username).or_default().push(part.clone());
            }
        }

        let accounts = accounts
            .into_iter()
            .map(|(username, parts)| SameParts { username, parts });
        return Ok(accounts.collect());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "key";

    fn create_parts(hash: &str) -> Parts {
        let names = ["bios", "board"];
        return names
            .map(|name| (name.to_string(), hash.to_string()))
            .into();
    }

    async fn create_users(db: &Database) -> (i64, i64) {
        for (name, hwid) in [("first", "1"), ("second", "2")] {
            assert!(db.register_user_to_database(name, hwid).await.unwrap());
        }

        let first = db.get_user("1").await.unwrap().unwrap();
        let second = db.get_user("2").await.unwrap().unwrap();
        return (first.id, second.id);
    }

    #[actix_web::test]
    async fn saves_the_changes() {
        let db = Database::in_memory().await;
        let (user, _) = create_users(&db).await;
        let parts = create_parts("a");

        db.save_hardware(user, KEY, &parts, &[]).await.unwrap();
        assert_eq!(db.get_hardware(user, KEY).await.unwrap(), parts);
        assert!(db.get_hardware(user, "new key").await.unwrap().is_empty());
        assert!(db.get_changed_parts(user, 7).await.unwrap().is_empty());

        let changed = [String::from("board")];
        let new_parts = create_parts("b");
        db.save_hardware(user, KEY, &new_parts, &changed)
            .await
            .unwrap();
        assert_eq!(db.get_hardware(user, KEY).await.unwrap(), new_parts);
        assert_eq!(db.get_changed_parts(user, 7).await.unwrap(), changed);
        assert!(db.get_changed_parts(user, 0).await.unwrap().is_empty());
    }

    #[actix_web::test]
    async fn finds_the_same_computer() {
        let db = Database::in_memory().await;
        let (first, second) = create_users(&db).await;
        let parts = create_parts("a");
        db.save_hardware(first, KEY, &parts, &[]).await.unwrap();

        assert_eq!(db.find_same_parts(first, &parts).await.unwrap(), []);

        let same = SameParts {
            username: String::from("first"),
            parts: vec![String::from("bios"), String::from("board")],
        };
        assert_eq!(db.find_same_parts(second, &parts).await.unwrap(), [same]);
    }
}
