//! SQLite schema for the SourceGraph store.
//!
//! Creates the durable graph tables owned by this crate:
//! `graph_nodes`, `graph_edges`, `graph_evidence`, `graph_aliases`, and
//! `graph_conflicts`. The schema is created idempotently with
//! `CREATE TABLE IF NOT EXISTS`, so [`ensure_schema`] is safe to call on every
//! store construction.
//!
//! Provenance columns (`source_ids`, evidence links, `job_id`) satisfy the
//! contract requirement that "graph evidence always links back to
//! source/item/document/chunk when available".

use axon_api::migration::{MigrationSet, SqlMigration};
use sqlx::SqlitePool;

use crate::error::graph_storage_error;

/// Namespace under which the composed cross-crate runner tracks graph
/// migrations.
pub const MIGRATION_NAMESPACE: &str = "graph";

/// Ordered graph migration set for the composed cross-crate runner.
///
/// The `.sql` body is the durable projection of [`SCHEMA`]; both are idempotent
/// (`CREATE ... IF NOT EXISTS`). The standalone `SqliteGraphStore::connect`
/// path still calls [`ensure_schema`], but the production runtime shares one
/// SQLite pool and gets these tables from the unified runner in `axon-jobs`.
pub const MIGRATIONS: &[SqlMigration] = &[
    SqlMigration {
        version: 1,
        name: "0001_create_graph_tables",
        sql: include_str!("migrations/0001_create_graph_tables.sql"),
    },
    SqlMigration {
        version: 2,
        name: "0002_publication_state",
        sql: include_str!("migrations/0002_publication_state.sql"),
    },
    SqlMigration {
        version: 3,
        name: "0003_write_checkpoints",
        sql: include_str!("migrations/0003_write_checkpoints.sql"),
    },
    SqlMigration {
        version: 4,
        name: "0004_item_evidence_index",
        sql: include_str!("migrations/0004_item_evidence_index.sql"),
    },
    SqlMigration {
        version: 5,
        name: "0005_node_retirement_index",
        sql: include_str!("migrations/0005_node_retirement_index.sql"),
    },
    SqlMigration {
        version: 6,
        name: "0006_graph_stages",
        sql: include_str!("migrations/0006_graph_stages.sql"),
    },
];

/// The graph [`MigrationSet`] for composition into the unified runner.
pub fn migration_set() -> MigrationSet {
    MigrationSet::new(MIGRATION_NAMESPACE, MIGRATIONS)
}

/// DDL for the graph store, run in order.
const SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS graph_write_checkpoints (job_id TEXT NOT NULL, candidate_id TEXT NOT NULL, next_edge_index INTEGER NOT NULL, updated_at TEXT NOT NULL, PRIMARY KEY (job_id, candidate_id))",
    // Durable nodes, keyed by generated node_id. `stable_key` is the merge key
    // and is unique per (kind, stable_key) — enforced by the unique index below.
    "CREATE TABLE IF NOT EXISTS graph_nodes (
        node_id       TEXT PRIMARY KEY NOT NULL,
        kind          TEXT NOT NULL,
        stable_key    TEXT NOT NULL,
        canonical_uri TEXT NOT NULL,
        display_name  TEXT NOT NULL,
        authority     TEXT NOT NULL,
        confidence    REAL NOT NULL,
        metadata_json TEXT NOT NULL DEFAULT '{}',
        source_ids_json TEXT NOT NULL DEFAULT '[]',
        created_at    TEXT NOT NULL,
        updated_at    TEXT NOT NULL
    )",
    "CREATE UNIQUE INDEX IF NOT EXISTS idx_graph_nodes_stable_key
        ON graph_nodes (kind, stable_key)",
    // Durable edges, keyed by generated edge_id. The (kind, from, to) tuple is
    // unique so repeated candidates merge evidence onto one edge (edge_tuple
    // strategy).
    "CREATE TABLE IF NOT EXISTS graph_edges (
        edge_id       TEXT PRIMARY KEY NOT NULL,
        kind          TEXT NOT NULL,
        from_node_id  TEXT NOT NULL,
        to_node_id    TEXT NOT NULL,
        authority     TEXT NOT NULL,
        confidence    REAL NOT NULL,
        metadata_json TEXT NOT NULL DEFAULT '{}',
        created_at    TEXT NOT NULL,
        updated_at    TEXT NOT NULL,
        FOREIGN KEY (from_node_id) REFERENCES graph_nodes (node_id) ON DELETE CASCADE,
        FOREIGN KEY (to_node_id) REFERENCES graph_nodes (node_id) ON DELETE CASCADE
    )",
    "CREATE UNIQUE INDEX IF NOT EXISTS idx_graph_edges_tuple
        ON graph_edges (kind, from_node_id, to_node_id)",
    "CREATE INDEX IF NOT EXISTS idx_graph_edges_from ON graph_edges (from_node_id)",
    "CREATE INDEX IF NOT EXISTS idx_graph_edges_to ON graph_edges (to_node_id)",
    "CREATE INDEX IF NOT EXISTS idx_graph_nodes_retirement_key ON graph_nodes (stable_key)",
    // Evidence records, linked to the edge they justify plus their originating
    // source/item/document/chunk. One row per (edge_id, evidence_id).
    "CREATE TABLE IF NOT EXISTS graph_evidence (
        evidence_id     TEXT NOT NULL,
        edge_id         TEXT NOT NULL,
        evidence_kind   TEXT NOT NULL,
        source_id       TEXT NOT NULL,
        source_item_key TEXT NOT NULL,
        document_id     TEXT,
        chunk_id        TEXT,
        range_json      TEXT,
        quote           TEXT,
        confidence      REAL NOT NULL,
        metadata_json   TEXT NOT NULL DEFAULT '{}',
        PRIMARY KEY (edge_id, evidence_id),
        FOREIGN KEY (edge_id) REFERENCES graph_edges (edge_id) ON DELETE CASCADE
    )",
    "CREATE INDEX IF NOT EXISTS idx_graph_evidence_source ON graph_evidence (source_id)",
    // LEARNED: source-only evidence lookup scans every source contribution for
    // each retired item. Match the effective item expression used by retirement.
    "CREATE INDEX IF NOT EXISTS idx_graph_evidence_item ON graph_evidence (source_id, coalesce(json_extract(metadata_json, '$.contained_source_item_key'), source_item_key))",
    // Alias resolution: a value/uri under a given kind maps to a node_id.
    // Populated from node stable_keys and canonical URIs so `resolve` can find a
    // node by any of its known identifiers.
    "CREATE TABLE IF NOT EXISTS graph_aliases (
        alias_kind  TEXT NOT NULL,
        alias_value TEXT NOT NULL,
        node_id     TEXT NOT NULL,
        PRIMARY KEY (alias_kind, alias_value),
        FOREIGN KEY (node_id) REFERENCES graph_nodes (node_id) ON DELETE CASCADE
    )",
    "CREATE INDEX IF NOT EXISTS idx_graph_aliases_node ON graph_aliases (node_id)",
    // Explicit conflict records. Written when competing authoritative claims
    // disagree; never silently overwritten (source-graph.md "Conflict Rules").
    "CREATE TABLE IF NOT EXISTS graph_conflicts (
        conflict_id   TEXT PRIMARY KEY NOT NULL,
        target_kind   TEXT NOT NULL,
        target_id     TEXT NOT NULL,
        field         TEXT NOT NULL,
        existing_value TEXT NOT NULL,
        incoming_value TEXT NOT NULL,
        existing_authority TEXT NOT NULL,
        incoming_authority TEXT NOT NULL,
        detected_at   TEXT NOT NULL
    )",
    "CREATE INDEX IF NOT EXISTS idx_graph_conflicts_target
        ON graph_conflicts (target_kind, target_id)",
    "CREATE TABLE IF NOT EXISTS graph_publication_state (
        source_id            TEXT PRIMARY KEY NOT NULL,
        committed_epoch      INTEGER NOT NULL DEFAULT 0,
        previous_epoch       INTEGER,
        finalizer_lease_id   TEXT,
        finalizer_owner_id   TEXT,
        finalizer_expires_at TEXT,
        updated_at           TEXT NOT NULL DEFAULT (datetime('now'))
    )",
    "CREATE INDEX IF NOT EXISTS idx_graph_publication_state_finalizer_expiry
        ON graph_publication_state (finalizer_expires_at)",
];

/// Create the graph schema if it does not already exist, and enable foreign
/// keys for this connection pool.
pub async fn ensure_schema(pool: &SqlitePool) -> Result<(), axon_api::source::ApiError> {
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(pool)
        .await
        .map_err(|e| graph_storage_error(format!("failed to enable foreign keys: {e}")))?;
    for stmt in SCHEMA {
        sqlx::query(*stmt)
            .execute(pool)
            .await
            .map_err(|e| graph_storage_error(format!("failed to run graph migration: {e}")))?;
    }
    sqlx::raw_sql(include_str!("migrations/0006_graph_stages.sql"))
        .execute(pool)
        .await
        .map_err(|e| graph_storage_error(format!("graph stage schema: {e}")))?;
    Ok(())
}
