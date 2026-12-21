//! A file database with several connections, for tests that run
//! deliveries in parallel.

use super::*;

/// A file database with the given number of independent connections.
pub(super) struct FileDb {
    pub(super) pools: Vec<SqlitePool>,
    _directory: Directory,
}

struct Directory(PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) async fn file_db(connections: usize) -> FileDb {
    let mut bytes = [0_u8; 8];
    getrandom::fill(&mut bytes).unwrap();
    let name: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    let directory = Directory(std::env::temp_dir().join(format!("payments-sqlite-{name}")));
    std::fs::create_dir(&directory.0).unwrap();
    let path = directory.0.join("payments.sqlite3");
    let mut pools = Vec::new();
    for _ in 0..connections {
        let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))
            .unwrap()
            .create_if_missing(true)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(10));
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        pools.push(pool);
    }
    prepare(&pools[0]).await;
    FileDb {
        pools,
        _directory: directory,
    }
}
