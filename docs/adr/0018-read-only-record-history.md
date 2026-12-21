ADR-018: Read-only record history for CLI reports

Status: proposed

Context: ADR-016 calls for a report on a stored Decision Record and requires the dry run to leave the store untouched. Store::open creates a blob directory, opens a writable SQLite connection, and runs schema setup. Report generation only needs stored record history.

Decision: Add oxidise_store::read_record_history(db_path: &Path, id: &str) -> Result<Vec<String>, StoreError>. It reads an existing store database and returns the requested record's JSON rows in existing sequence order, oldest first. It uses the current record history query and returns StoreError::Missing for an id with no rows. The report command uses the last row to render the current Decision Record.

The reader uses a read-only SQLite connection and works with the rollback-journal databases the store creates. Missing or malformed databases and schemas fail without initialization or recovery. The reader leaves the database, its directory, and the blob directory untouched. Connections retain SQLite locking so a report sees committed records even when another process is appending. WAL-mode stores require a separate review before support because a read-only SQLite connection can create WAL auxiliary files.

Alternatives considered: Opening the CLI report database through Store::open. Adding SQLite to the CLI to read rows directly. Copying the database before running the report.

Consequences: A report can read record history from a store located on read-only media. The CLI needs no new SQLite dependency. The store test must cover history order, a missing record, a nonexistent database, and no files written when reading a populated database. The CLI acceptance test additionally checks that dry-run output contains the expected record and leaves the store unchanged.

Evidence: ADR-016 for Issue 6, FR-CLI-002 in the PRD, and Issue 20. [SQLite documentation on read-only WAL databases](https://sqlite.org/wal.html#read_only_databases).
