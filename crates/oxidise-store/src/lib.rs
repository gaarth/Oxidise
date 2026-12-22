//! SQLite store for IR units and append-only Decision Record rows.

#![deny(missing_docs)]

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use oxidise_ir::{IrBundle, TranslationUnit, codec};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use thiserror::Error;

/// Store failure. A missing row is an error, not an empty success.
#[derive(Debug, Error)]
pub enum StoreError {
    /// SQLite rejected the statement.
    #[error("FR-IR-004: sqlite: {detail}")]
    Sqlite {
        /// SQLite or rusqlite text.
        detail: String,
    },
    /// A blob or directory could not be read or written.
    #[error("FR-IR-004: io: {detail}")]
    Io {
        /// OS error text.
        detail: String,
    },
    /// IR JSON could not be sealed or parsed.
    #[error("FR-IR-003: {detail}")]
    Codec {
        /// Codec error text.
        detail: String,
    },
    /// The requested unit or record id is absent.
    #[error("FR-IR-004: no row for {id}")]
    Missing {
        /// Requested id.
        id: String,
    },
}

impl From<rusqlite::Error> for StoreError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Sqlite {
            detail: err.to_string(),
        }
    }
}

impl From<std::io::Error> for StoreError {
    fn from(err: std::io::Error) -> Self {
        Self::Io {
            detail: err.to_string(),
        }
    }
}

/// Open database plus the blob directory beside it.
pub struct Store {
    conn: Connection,
    blob_dir: PathBuf,
}

impl Store {
    /// Opens or creates `db_path` and `blob_dir`.
    pub fn open(db_path: &Path, blob_dir: &Path) -> Result<Self, StoreError> {
        fs::create_dir_all(blob_dir)?;
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS units (
                id TEXT PRIMARY KEY,
                content_hash TEXT NOT NULL,
                json TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS records (
                seq INTEGER PRIMARY KEY AUTOINCREMENT,
                id TEXT NOT NULL,
                json TEXT NOT NULL
            );",
        )?;
        Ok(Self {
            conn,
            blob_dir: blob_dir.to_path_buf(),
        })
    }

    /// Writes every unit in `bundle` and a content-addressed blob of the bundle JSON.
    pub fn put_bundle(&self, bundle: &IrBundle) -> Result<String, StoreError> {
        bundle.check_version().map_err(|err| StoreError::Codec {
            detail: err.to_string(),
        })?;
        let json = codec::to_json(bundle).map_err(|err| StoreError::Codec {
            detail: err.to_string(),
        })?;
        let hash = blake3::hash(&json).to_hex().to_string();
        fs::write(self.blob_dir.join(&hash), &json)?;
        let tx = self.conn.unchecked_transaction()?;
        for unit in &bundle.units {
            put_unit_row(&tx, unit)?;
        }
        tx.commit()?;
        Ok(hash)
    }

    /// Inserts or replaces one translation unit by id. The previous blob stays on disk.
    pub fn put_unit(&self, unit: &TranslationUnit) -> Result<(), StoreError> {
        put_unit_row(&self.conn, unit)
    }

    /// Loads one unit by id.
    pub fn get_unit(&self, id: &str) -> Result<TranslationUnit, StoreError> {
        let json: Option<String> = self
            .conn
            .query_row("SELECT json FROM units WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?;
        let json = json.ok_or_else(|| StoreError::Missing { id: id.to_string() })?;
        serde_json::from_str(&json).map_err(|err| StoreError::Codec {
            detail: err.to_string(),
        })
    }

    /// Reads a previously stored bundle blob by content hash.
    ///
    /// `hash` must be 64 lowercase hex characters. Any other value is [`StoreError::Missing`].
    pub fn get_blob(&self, hash: &str) -> Result<IrBundle, StoreError> {
        if !is_blob_hash(hash) {
            return Err(StoreError::Missing {
                id: hash.to_string(),
            });
        }
        let path = self.blob_dir.join(hash);
        if !path.is_file() {
            return Err(StoreError::Missing {
                id: hash.to_string(),
            });
        }
        let bytes = fs::read(path)?;
        codec::from_json(&bytes).map_err(|err| StoreError::Codec {
            detail: err.to_string(),
        })
    }

    /// Appends a Decision Record JSON row. A later write with the same id inserts a new row.
    ///
    /// The JSON must name the same `id` and `schema_version` `1.0.0`.
    pub fn append_record(&self, id: &str, json: &str) -> Result<i64, StoreError> {
        check_record_json(id, json)?;
        self.conn.execute(
            "INSERT INTO records (id, json) VALUES (?1, ?2)",
            rusqlite::params![id, json],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Returns every stored JSON body for `id`, oldest first.
    pub fn record_history(&self, id: &str) -> Result<Vec<String>, StoreError> {
        query_record_history(&self.conn, id)
    }
}

/// Reads the stored JSON for `id`, oldest first, without initializing or writing the store.
///
/// Only existing rollback-journal SQLite databases are supported. Do not change a live
/// store's journal mode outside Oxidise while commands are running.
pub fn read_record_history(db_path: &Path, id: &str) -> Result<Vec<String>, StoreError> {
    check_rollback_journal_header(db_path)?;
    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    query_record_history(&conn, id)
}

fn check_rollback_journal_header(db_path: &Path) -> Result<(), StoreError> {
    let mut header = [0; 20];
    fs::File::open(db_path)?.read_exact(&mut header)?;
    if &header[..16] != b"SQLite format 3\0" {
        return Err(StoreError::Sqlite {
            detail: format!("{} is not a SQLite database", db_path.display()),
        });
    }

    // A read-only SQLite connection can still create sidecars for a WAL-mode database.
    if header[18..20] != [1, 1] {
        return Err(StoreError::Sqlite {
            detail: format!(
                "{} must use SQLite rollback journaling to read record history",
                db_path.display()
            ),
        });
    }
    Ok(())
}

fn query_record_history(conn: &Connection, id: &str) -> Result<Vec<String>, StoreError> {
    let mut stmt = conn.prepare("SELECT json FROM records WHERE id = ?1 ORDER BY seq ASC")?;
    let rows = stmt.query_map([id], |row| row.get(0))?;
    let history = rows.collect::<Result<Vec<_>, _>>()?;
    if history.is_empty() {
        return Err(StoreError::Missing { id: id.to_string() });
    }
    Ok(history)
}

fn put_unit_row(conn: &Connection, unit: &TranslationUnit) -> Result<(), StoreError> {
    let json = serde_json::to_string(unit).map_err(|err| StoreError::Codec {
        detail: err.to_string(),
    })?;
    conn.execute(
        "INSERT INTO units (id, content_hash, json) VALUES (?1, ?2, ?3)
         ON CONFLICT(id) DO UPDATE SET content_hash = excluded.content_hash, json = excluded.json",
        rusqlite::params![unit.id, unit.content_hash, json],
    )?;
    Ok(())
}

fn is_blob_hash(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn check_record_json(id: &str, json: &str) -> Result<(), StoreError> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|err| StoreError::Codec {
        detail: err.to_string(),
    })?;
    if value.get("id").and_then(serde_json::Value::as_str) != Some(id) {
        return Err(StoreError::Codec {
            detail: format!("record id does not match {id}"),
        });
    }
    if value
        .get("schema_version")
        .and_then(serde_json::Value::as_str)
        != Some("1.0.0")
    {
        return Err(StoreError::Codec {
            detail: "record schema_version is not 1.0.0".to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxidise_ir::{
        BasicBlock, Function, IrBundle, PointerFact, PointerKind, SourceLocation, TranslationUnit,
        id::stable_id, seal,
    };

    fn sample_unit() -> TranslationUnit {
        let location = SourceLocation {
            file: "demo.c".to_string(),
            line: 3,
            column: 1,
        };
        seal(TranslationUnit {
            id: stable_id("tu", "demo", "demo.c", 3, 1),
            path: "demo.c".to_string(),
            failure: None,
            functions: vec![Function {
                id: stable_id("function", "demo", "demo.c", 3, 1),
                name: "demo".to_string(),
                location,
                parameters: vec![],
                return_type: "int".to_string(),
                blocks: vec![BasicBlock {
                    id: "b0".to_string(),
                    successors: vec![],
                }],
                macro_chain: vec![],
                memory_ops: vec![],
                pointers: vec![PointerFact {
                    id: stable_id("pointer", "p", "demo.c", 3, 1),
                    name: "p".to_string(),
                    kind: PointerKind::Unknown,
                    length_param: None,
                }],
                lifts: vec![],
                unsafe_blocks: vec![],
                source_facts: None,
            }],
            structs: vec![],
            includes: vec![],
            gnu_flags: vec![],
            macro_chain_missing: false,
            content_hash: String::new(),
        })
        .unwrap()
    }

    fn open_temp() -> (Store, PathBuf) {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!("oxidise-store-{nanos}"));
        fs::create_dir_all(&root).unwrap();
        let store = Store::open(&root.join("store.sqlite"), &root.join("blobs")).unwrap();
        (store, root)
    }

    #[test]
    fn a_bundle_round_trips_through_the_store() {
        let (store, root) = open_temp();
        let unit = sample_unit();
        let bundle = IrBundle::new(vec![unit.clone()]);
        let hash = store.put_bundle(&bundle).unwrap();
        assert_eq!(store.get_unit(&unit.id).unwrap(), unit);
        assert_eq!(store.get_blob(&hash).unwrap(), bundle);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_second_record_write_appends_and_keeps_the_first_row() {
        let (store, root) = open_temp();
        let first = store
            .append_record(
                "dr_1",
                "{\"schema_version\":\"1.0.0\",\"id\":\"dr_1\",\"chosen\":\"raw\"}",
            )
            .unwrap();
        let second = store
            .append_record(
                "dr_1",
                "{\"schema_version\":\"1.0.0\",\"id\":\"dr_1\",\"chosen\":\"slice\"}",
            )
            .unwrap();
        assert!(second > first);
        let history = store.record_history("dr_1").unwrap();
        assert_eq!(history.len(), 2);
        assert!(history[0].contains("raw"));
        assert!(history[1].contains("slice"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn read_only_history_keeps_order_and_does_not_create_store_files() {
        let (store, root) = open_temp();
        let database = root.join("store.sqlite");
        let blobs = root.join("blobs");
        let first = r#"{"schema_version":"1.0.0","id":"dr_1","chosen":"raw"}"#;
        let second = r#"{"schema_version":"1.0.0","id":"dr_1","chosen":"slice"}"#;
        store.append_record("dr_1", first).unwrap();
        store.append_record("dr_1", second).unwrap();
        fs::remove_dir(&blobs).unwrap();
        let before = fs::read(&database).unwrap();

        assert_eq!(
            read_record_history(&database, "dr_1").unwrap(),
            [first, second]
        );
        assert!(matches!(
            read_record_history(&database, "missing"),
            Err(StoreError::Missing { .. })
        ));

        assert_eq!(fs::read(&database).unwrap(), before);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        drop(store);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn read_only_history_leaves_a_missing_database_missing() {
        let (store, root) = open_temp();
        let database = root.join("missing.sqlite");

        assert!(matches!(
            read_record_history(&database, "dr_1"),
            Err(StoreError::Io { .. })
        ));
        assert!(!database.exists());

        drop(store);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn read_only_history_does_not_initialize_a_database_with_no_record_schema() {
        let (store, root) = open_temp();
        let database = root.join("unrelated.sqlite");
        let conn = Connection::open(&database).unwrap();
        conn.execute("CREATE TABLE unrelated (value INTEGER)", [])
            .unwrap();
        drop(conn);
        let before = fs::read(&database).unwrap();

        assert!(matches!(
            read_record_history(&database, "dr_1"),
            Err(StoreError::Sqlite { .. })
        ));
        assert_eq!(fs::read(&database).unwrap(), before);

        drop(store);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn read_only_history_rejects_wal_without_creating_sidecars() {
        let (store, root) = open_temp();
        let database = root.join("store.sqlite");
        let wal = root.join("store.sqlite-wal");
        let shm = root.join("store.sqlite-shm");
        let mode: String = store
            .conn
            .query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        drop(store);
        assert!(!wal.exists() && !shm.exists());

        let error = read_record_history(&database, "dr_1").unwrap_err();

        assert!(
            error
                .to_string()
                .contains("must use SQLite rollback journaling")
        );
        assert!(!wal.exists() && !shm.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_missing_unit_is_an_error() {
        let (store, root) = open_temp();
        let err = store.get_unit("no-such-unit").unwrap_err();
        assert!(err.to_string().contains("FR-IR-004"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_blob_hash_with_dot_dot_is_missing_and_does_not_leave_the_store() {
        let (store, root) = open_temp();
        fs::write(root.join("oxidise.toml"), "secret = true\n").unwrap();
        let err = store.get_blob("../oxidise.toml").unwrap_err();
        assert!(matches!(err, StoreError::Missing { .. }));
        let outside = store.get_blob("..\\oxidise.toml").unwrap_err();
        assert!(matches!(outside, StoreError::Missing { .. }));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn append_record_rejects_a_mismatched_id_or_schema_version() {
        let (store, root) = open_temp();
        let bad_id = store
            .append_record("dr_1", "{\"schema_version\":\"1.0.0\",\"id\":\"dr_other\"}")
            .unwrap_err();
        assert!(matches!(bad_id, StoreError::Codec { .. }));
        let bad_schema = store
            .append_record("dr_1", "{\"schema_version\":\"0.9.0\",\"id\":\"dr_1\"}")
            .unwrap_err();
        assert!(matches!(bad_schema, StoreError::Codec { .. }));
        let _ = fs::remove_dir_all(root);
    }
}
