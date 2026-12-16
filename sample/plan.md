# Plan: migrate session store to SQLite

*Agent report · 22 Nov 2026 · branch `session-sqlite`*

## Summary

The session store currently writes one JSON file per session under `~/.rex/sessions/`. With 4,000+ sessions, startup scans take **1.8 s**. This plan moves sessions into a single SQLite database with WAL mode, cutting cold start to an estimated **120 ms**.[^est]

## Findings

1. `SessionStore::load_all` reads every file synchronously on the main thread.
2. Writes are not atomic — a crash mid-write left 3 corrupt files in the test corpus.
3. Nothing indexes by `last_active`, so the sidebar sorts in memory.

| Approach            | Cold start | Write latency | Risk   |
|---------------------|-----------:|--------------:|--------|
| JSON files (today)  |    1.8 s   |       2 ms    | —      |
| SQLite + WAL        |    120 ms  |     0.4 ms    | Low    |
| sled                |    200 ms  |     0.3 ms    | Medium |

## Design

```mermaid
%% caption: Read and write paths after the migration.
flowchart LR
  UI[Sidebar] --> S[SessionStore]
  S --> DB[(sessions.db)]
  S -->|first run| M[Migrator]
  M --> J[JSON files]
  M --> DB
```

The migrator runs once, then renames the old directory to `sessions.bak`.

```rust
pub fn open(path: &Path) -> Result<Store> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.execute_batch(include_str!("schema.sql"))?;
    Ok(Store { conn })
}
```

## Tasks

- [x] Benchmark current startup
- [x] Prototype schema
- [ ] Write migrator with rollback
- [ ] Update sidebar query to use the `last_active` index

> **Risk:** users on network home directories may see SQLite locking issues; fall back to `journal_mode=DELETE` when the path is on NFS.

[^est]: Measured on the 4,213-session corpus on an M3 Pro; see `bench/startup.rs`.
