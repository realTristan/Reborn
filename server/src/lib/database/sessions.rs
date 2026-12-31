use crate::lib::{address::AddressHash, handlers::Database, utils};
use sqlx::Error;

// The program sends a report every minute. After three
// of them are missing, the session isn't active anymore
const ACTIVE_TIME: i64 = 3 * utils::MILLIS_PER_MINUTE;

// How long the hashes of the addresses are kept
const ADDRESS_LIFETIME: i64 = utils::MILLIS_PER_DAY;

// What's known about the addresses of a session
#[derive(Debug, PartialEq)]
pub struct AddressCounts {
    // How many addresses of the same family were used in the session, and
    // whether the host was already told about the current one
    pub addresses: i64,
    pub is_address_reported: bool,

    // How many other accounts use the current address, and how
    // many of them the host was already told about
    pub accounts: i64,
    pub reported_accounts: i64,
}

impl Default for AddressCounts {
    // The first address is nothing to report
    fn default() -> Self {
        return Self {
            addresses: 1,
            is_address_reported: true,
            accounts: 0,
            reported_accounts: 0,
        };
    }
}

impl Database {
    // Start a new session, which replaces the last one of the user
    pub async fn start_session(&self, user_id: i64) -> Result<(), Error> {
        let mut transaction = self.conn.begin().await?;

        sqlx::query("DELETE FROM session_addresses WHERE user_id = ?")
            .bind(user_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query(
            "INSERT OR REPLACE INTO sessions (user_id, last_seen, is_active) VALUES (?, ?, 1)",
        )
        .bind(user_id)
        .bind(utils::get_time_millis())
        .execute(&mut *transaction)
        .await?;
        return transaction.commit().await;
    }

    pub async fn stop_session(&self, user_id: i64) -> Result<(), Error> {
        sqlx::query("UPDATE sessions SET is_active = 0 WHERE user_id = ?")
            .bind(user_id)
            .execute(&self.conn)
            .await?;
        return Ok(());
    }

    // Remember that a report of the session was sent from the address
    pub async fn add_session_address(
        &self,
        user_id: i64,
        address: Option<&AddressHash>,
    ) -> Result<AddressCounts, Error> {
        let time: i64 = utils::get_time_millis();

        let session = sqlx::query("UPDATE sessions SET last_seen = ? WHERE user_id = ?")
            .bind(time)
            .bind(user_id)
            .execute(&self.conn)
            .await?;

        let (1, Some(address)) = (session.rows_affected(), address) else {
            return Ok(AddressCounts::default());
        };

        let (is_address_reported, reported_accounts): (bool, i64) = sqlx::query_as(
            "INSERT INTO session_addresses (user_id, family, hash, last_seen) VALUES (?, ?, ?, ?)
             ON CONFLICT DO UPDATE SET last_seen = excluded.last_seen
             RETURNING is_reported, reported_accounts",
        )
        .bind(user_id)
        .bind(address.family)
        .bind(&address.hash)
        .bind(time)
        .fetch_one(&self.conn)
        .await?;

        return Ok(AddressCounts {
            addresses: self.count_addresses(user_id, address.family).await?,
            is_address_reported,
            accounts: self.count_accounts(user_id, &address.hash).await?,
            reported_accounts,
        });
    }

    async fn count_addresses(&self, user_id: i64, family: &str) -> Result<i64, Error> {
        return sqlx::query_scalar(
            "SELECT COUNT(*) FROM session_addresses WHERE user_id = ? AND family = ?",
        )
        .bind(user_id)
        .bind(family)
        .fetch_one(&self.conn)
        .await;
    }

    // Count the other accounts that are using the address right now
    async fn count_accounts(&self, user_id: i64, hash: &str) -> Result<i64, Error> {
        let oldest: i64 = utils::get_time_millis() - ACTIVE_TIME;

        return sqlx::query_scalar(
            "SELECT COUNT(*) FROM session_addresses
             JOIN sessions ON sessions.user_id = session_addresses.user_id
             WHERE hash = ? AND sessions.user_id != ? AND is_active = 1
             AND session_addresses.last_seen > ?",
        )
        .bind(hash)
        .bind(user_id)
        .bind(oldest)
        .fetch_one(&self.conn)
        .await;
    }

    // Remember what the host was told about
    pub async fn mark_as_reported(
        &self,
        user_id: i64,
        address: Option<&AddressHash>,
        counts: &AddressCounts,
    ) -> Result<(), Error> {
        let Some(address) = address else {
            return Ok(());
        };

        // The finding has the number of addresses, so this includes the older ones
        sqlx::query(
            "UPDATE session_addresses SET is_reported = 1 WHERE user_id = ? AND family = ?",
        )
        .bind(user_id)
        .bind(address.family)
        .execute(&self.conn)
        .await?;

        sqlx::query(
            "UPDATE session_addresses SET reported_accounts = MAX(reported_accounts, ?)
             WHERE user_id = ? AND hash = ?",
        )
        .bind(counts.accounts)
        .bind(user_id)
        .bind(&address.hash)
        .execute(&self.conn)
        .await?;
        return Ok(());
    }

    // Delete the hashes of the old addresses
    pub async fn delete_old_addresses(&self) -> Result<(), Error> {
        let oldest: i64 = utils::get_time_millis() - ADDRESS_LIFETIME;

        sqlx::query("DELETE FROM session_addresses WHERE last_seen <= ?")
            .bind(oldest)
            .execute(&self.conn)
            .await?;
        return Ok(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_address(hash: &str) -> AddressHash {
        return AddressHash {
            family: "v4",
            hash: hash.to_string(),
        };
    }

    async fn create_session(db: &Database, name: &str) -> i64 {
        db.register_user_to_database(name, name).await.unwrap();
        let user = db.get_user(name).await.unwrap().unwrap();
        db.start_session(user.id).await.unwrap();
        return user.id;
    }

    async fn add_address(db: &Database, user_id: i64, hash: &str) -> (i64, i64) {
        let address = create_address(hash);
        let counts = db
            .add_session_address(user_id, Some(&address))
            .await
            .unwrap();
        return (counts.addresses, counts.accounts);
    }

    #[actix_web::test]
    async fn counts_the_addresses() {
        let db = Database::in_memory().await;
        let user = create_session(&db, "first").await;
        assert_eq!(add_address(&db, user, "a").await, (1, 0));
        assert_eq!(add_address(&db, user, "a").await, (1, 0));
        assert_eq!(add_address(&db, user, "b").await, (2, 0));

        // Going back to an old address isn't a new one
        assert_eq!(add_address(&db, user, "a").await, (2, 0));

        db.start_session(user).await.unwrap();
        assert_eq!(add_address(&db, user, "a").await, (1, 0));
    }

    #[actix_web::test]
    async fn counts_active_accounts() {
        let db = Database::in_memory().await;
        let first = create_session(&db, "first").await;
        let second = create_session(&db, "second").await;

        assert_eq!(add_address(&db, first, "a").await, (1, 0));
        assert_eq!(add_address(&db, second, "a").await, (1, 1));

        db.stop_session(first).await.unwrap();
        assert_eq!(add_address(&db, second, "a").await, (1, 0));
    }

    #[actix_web::test]
    async fn without_a_session_or_address() {
        let db = Database::in_memory().await;
        db.register_user_to_database("first", "first")
            .await
            .unwrap();
        let user = db.get_user("first").await.unwrap().unwrap();

        assert_eq!(add_address(&db, user.id, "a").await, (1, 0));
        let counts = db.add_session_address(user.id, None).await.unwrap();
        assert_eq!(counts, AddressCounts::default());
    }

    #[actix_web::test]
    async fn addresses_are_deleted_after_a_day() {
        let db = Database::in_memory().await;
        let user = create_session(&db, "first").await;
        add_address(&db, user, "a").await;

        let count = "SELECT COUNT(*) FROM session_addresses";
        db.delete_old_addresses().await.unwrap();
        let kept: i64 = sqlx::query_scalar(count).fetch_one(&db.conn).await.unwrap();
        assert_eq!(kept, 1);

        sqlx::query("UPDATE session_addresses SET last_seen = last_seen - ?")
            .bind(ADDRESS_LIFETIME)
            .execute(&db.conn)
            .await
            .unwrap();
        db.delete_old_addresses().await.unwrap();
        let kept: i64 = sqlx::query_scalar(count).fetch_one(&db.conn).await.unwrap();
        assert_eq!(kept, 0);
    }
}
