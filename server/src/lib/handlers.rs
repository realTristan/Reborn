use sqlx::{Error, SqlitePool, sqlite::SqliteConnectOptions};

// Compares text without the letter case. NOCASE of SQLite only knows the letters from A to Z
const IGNORE_CASE: &str = "IGNORE_CASE";

// The options that every connection uses
fn create_options() -> SqliteConnectOptions {
    return SqliteConnectOptions::new().collation(IGNORE_CASE, |a, b| {
        return a.to_lowercase().cmp(&b.to_lowercase());
    });
}

// Database Struct for globalizing it's
// connection variable
#[derive(Clone)]
pub struct Database {
    pub conn: SqlitePool,
}

// Database Implementation that contains all the
// functions for manipulating the sqlite db data
impl Database {
    // Initialize a new database connection. The file and
    // its tables are created if they don't already exist
    pub async fn init(path: &str) -> Result<Self, Error> {
        let options = create_options().filename(path).create_if_missing(true);

        let conn = SqlitePool::connect_with(options).await?;
        sqlx::migrate!("./migrations").run(&conn).await?;
        return Ok(Self { conn });
    }

    // Initialize a database in memory for the tests. It only exists
    // for a single connection, so the pool can't open or close any others
    #[cfg(test)]
    pub async fn in_memory() -> Self {
        let conn = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
            .connect_with(create_options())
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&conn).await.unwrap();
        return Self { conn };
    }
}
