use axon_api::source::*;
use axon_core::redact::{MAX_REDACTABLE_TEXT_BYTES, REDACTION_VERSION};
use std::future::{Future, poll_fn};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;
use tokio_util::sync::CancellationToken;

use crate::boundary::{JobDeleteResult, JobStore};
use crate::store::open_sqlite_pool;
use crate::unified::SqliteUnifiedJobStore;

#[test]
fn malformed_persisted_job_id_is_an_integrity_error_not_nil_uuid() {
    let error = crate::unified_codec::parse_uuid("not-a-uuid".into()).unwrap_err();
    assert_eq!(error.code.to_string(), "job.uuid_invalid");
}

#[tokio::test]
async fn recovery_rejects_a_malformed_persisted_job_id_even_in_dry_run() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    store
        .update_status(JobStatusUpdate {
            job_id: job.job_id,
            source_id: None,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Embedding,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("running");

    let mut connection = store.pool.acquire().await.expect("connection");
    sqlx::query("PRAGMA foreign_keys = OFF")
        .execute(&mut *connection)
        .await
        .expect("disable foreign keys for corruption injection");
    sqlx::query("UPDATE jobs SET job_id = 'not-a-uuid' WHERE job_id = ?")
        .bind(job.job_id.0.to_string())
        .execute(&mut *connection)
        .await
        .expect("inject corrupt durable row");
    drop(connection);

    let error = store
        .recover(JobRecoveryRequest {
            kind: None,
            stale_before: None,
            limit: None,
            older_than_seconds: None,
            dry_run: true,
            allow_without_cutoff: true,
        })
        .await
        .expect_err("corrupt job id must fail closed");
    assert_eq!(error.code.to_string(), "job.uuid_invalid");
}

fn snapshot_test_db_path() -> (tempfile::TempDir, std::path::PathBuf) {
    let directory = tempfile::tempdir().expect("private snapshot test directory");
    let path = directory.path().join("jobs.db");
    (directory, path)
}

#[tokio::test]
async fn public_status_update_reserves_writer_before_reading_snapshot() {
    let (_directory, path) = snapshot_test_db_path();
    let path_string = path.to_string_lossy().to_string();
    let pool = open_sqlite_pool(&path_string).await.expect("open job pool");
    seed_source(&pool).await;
    let store = Arc::new(SqliteUnifiedJobStore::new(pool));
    let job = store.create(create_request()).await.expect("create job");
    let writer = axon_core::sqlite::open_pool_unlocked(&path_string)
        .await
        .expect("open independent writer pool");
    let (entered, resume) = super::snapshot_test_hook::install(job.job_id);
    let entered_wait = entered.notified();
    let updating_store = Arc::clone(&store);
    let updating = tokio::spawn(async move {
        updating_store
            .update_status(JobStatusUpdate {
                job_id: job.job_id,
                source_id: None,
                status: LifecycleStatus::Running,
                phase: PipelinePhase::Leasing,
                stage_id: None,
                counts: None,
                current: None,
                message: Some("start".to_string()),
                error: None,
            })
            .await
    });

    entered_wait.await;
    let mut competing_write = Box::pin(
        sqlx::query("UPDATE jobs SET updated_at = updated_at WHERE job_id = ?")
            .bind(job.job_id.0.to_string())
            .execute(&writer),
    );
    poll_fn(|cx| {
        assert!(
            competing_write.as_mut().poll(cx).is_pending(),
            "BEGIN IMMEDIATE must reserve the writer before the status read"
        );
        Poll::Ready(())
    })
    .await;
    resume.notify_one();

    updating
        .await
        .expect("status task joins")
        .expect("public JobStore retry recovers SQLITE_BUSY_SNAPSHOT");
    assert_eq!(
        store
            .get(job.job_id)
            .await
            .expect("read job")
            .expect("job")
            .status,
        LifecycleStatus::Running
    );

    competing_write
        .await
        .expect("competing writer commits after status transaction");
    writer.close().await;
    store.pool_for_tests().close().await;
}

#[tokio::test]
async fn job_store_write_boundary_restarts_busy_snapshot_operation() {
    let calls = AtomicUsize::new(0);
    let result = super::retry_job_write("test job mutation", || {
        let call = calls.fetch_add(1, Ordering::SeqCst);
        async move {
            if call == 0 {
                Err(ApiError::new(
                    "job.sqlite_error",
                    ErrorStage::Publishing,
                    "error returned from database: (code: 517) database is locked",
                ))
            } else {
                Ok(())
            }
        }
    })
    .await;

    assert!(result.is_ok());
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn concurrent_status_updates_serialize_without_busy_errors() {
    let (_directory, path) = snapshot_test_db_path();
    let path_string = path.to_string_lossy().to_string();
    let pool = open_sqlite_pool(&path_string).await.expect("open job pool");
    seed_source(&pool).await;
    let store = Arc::new(SqliteUnifiedJobStore::new(pool));
    let mut jobs = Vec::new();
    for index in 0..16 {
        let mut request = create_request();
        request.request_id = Some(format!("concurrent-{index}"));
        request.idempotency_key = Some(format!("concurrent-idem-{index}"));
        jobs.push(store.create(request).await.expect("create job").job_id);
    }

    let mut updates = tokio::task::JoinSet::new();
    for job_id in jobs {
        let store = Arc::clone(&store);
        updates.spawn(async move {
            store
                .update_status(JobStatusUpdate {
                    job_id,
                    source_id: None,
                    status: LifecycleStatus::Running,
                    phase: PipelinePhase::Publishing,
                    stage_id: None,
                    counts: None,
                    current: None,
                    message: Some("concurrent publish".to_string()),
                    error: None,
                })
                .await
        });
    }
    while let Some(result) = updates.join_next().await {
        result
            .expect("status task joins")
            .expect("concurrent status update succeeds");
    }

    store.pool_for_tests().close().await;
}

async fn store() -> SqliteUnifiedJobStore {
    let pool = open_sqlite_pool(":memory:").await.expect("open sqlite");
    seed_source(&pool).await;
    SqliteUnifiedJobStore::new(pool)
}

async fn seed_source(pool: &sqlx::SqlitePool) {
    // jobs.source_id FKs to the contract `sources` table (axon-ledger). Seed a
    // minimal row so a job with source_id set satisfies the FK at INSERT.
    sqlx::query(
        "INSERT OR IGNORE INTO sources (
            source_id, committed_generation, summary_json, created_at, updated_at
        ) VALUES ('src_local', NULL, '{}', '1970-01-01T00:00:00Z', '1970-01-01T00:00:00Z')",
    )
    .execute(pool)
    .await
    .expect("seed source row");
}

fn create_request() -> JobCreateRequest {
    JobCreateRequest {
        request_id: Some("req_local".to_string()),
        job_kind: JobKind::Source,
        job_intent: JobIntent::Run,
        source_id: Some(SourceId::new("src_local")),
        watch_id: None,
        parent_job_id: None,
        root_job_id: None,
        attempt: 1,
        priority: JobPriority::Normal,
        idempotency_key: Some("idem-local".to_string()),
        stage_plan: vec![
            JobStagePlan::required(PipelinePhase::Embedding).with_estimated_items(Some(3)),
        ],
        request: Some(serde_json::json!({"source": "/tmp/project"})),
        auth_snapshot: AuthSnapshot::default(),
        config_snapshot_id: Some(ConfigSnapshotId::new("cfg_test")),
        requirements: MetadataMap::new(),
        result_schema: Some("source_result".to_string()),
        warnings: Vec::new(),
        error: None,
        metadata: MetadataMap::new(),
        deadline_at: None,
    }
}

#[tokio::test]
async fn retry_compare_and_swap_rejects_a_job_claimed_after_retry_read() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    let original = store.get(job.job_id).await.unwrap().unwrap();
    sqlx::query("UPDATE jobs SET status = 'running' WHERE job_id = ?")
        .bind(job.job_id.0.to_string())
        .execute(&store.pool)
        .await
        .expect("simulate concurrent claim");
    let mut tx = axon_core::sqlite::ImmediateTx::begin(&store.pool)
        .await
        .expect("retry transaction");
    let error = super::control_helpers::reset_job_for_retry(
        &mut tx,
        job.job_id,
        original.status,
        original.attempt,
        original.attempt + 1,
        None,
        Some("{}"),
        &MetadataMap::new(),
        &[JobStagePlan::required(PipelinePhase::Embedding)],
    )
    .await
    .expect_err("stale retry must not reset a claimed job");
    assert_eq!(error.code.0, "job_retry.concurrent_change");
    tx.rollback().await;
    let stored = store.get(job.job_id).await.unwrap().unwrap();
    assert_eq!(stored.status, LifecycleStatus::Running);
    assert_eq!(stored.attempt, original.attempt);
}

#[tokio::test]
async fn recovery_compare_and_swap_rechecks_heartbeat_freshness_in_transaction() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    sqlx::query("UPDATE jobs SET status = 'running', updated_at = ? WHERE job_id = ?")
        .bind("2026-07-01T12:10:00Z")
        .bind(job.job_id.0.to_string())
        .execute(&store.pool)
        .await
        .expect("simulate fresh worker heartbeat");
    let mut tx = axon_core::sqlite::ImmediateTx::begin(&store.pool)
        .await
        .expect("recovery transaction");
    let reset = super::control_helpers::reset_stale_job_for_recovery(
        &mut tx,
        job.job_id,
        1,
        2,
        Some("{}"),
        &MetadataMap::new(),
        &[JobStagePlan::required(PipelinePhase::Embedding)],
        Some(&Timestamp("2026-07-01T12:05:00Z".to_string())),
    )
    .await
    .expect("freshness check");
    assert!(
        !reset,
        "fresh heartbeat must defeat stale recovery selection"
    );
    tx.rollback().await;
}

#[tokio::test]
async fn immediate_force_cancel_signals_the_registered_running_attempt() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    store
        .update_status(JobStatusUpdate {
            job_id: job.job_id,
            source_id: None,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Fetching,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("start job");
    let parent = CancellationToken::new();
    let attempt_token = crate::workers::cancel_registry::register(job.job_id, 1, &parent);

    let result = store
        .cancel(
            job.job_id,
            JobCancelRequest {
                reason: Some("force".to_string()),
                force_after_ms: Some(0),
                actor: None,
            },
        )
        .await
        .expect("force cancel");

    assert_eq!(result.status, LifecycleStatus::Canceled);
    assert!(attempt_token.is_cancelled());
    crate::workers::cancel_registry::unregister(job.job_id, 1);
}

/// A source job created with no `source_id` can be stamped with one via a
/// status update ONLY after that source row exists. `jobs.source_id` FKs to
/// `sources(source_id)` with `PRAGMA foreign_keys = ON`, so stamping an
/// unknown source_id fails with a FOREIGN KEY error — NOT an invalid
/// transition. This is the store-level invariant behind the live git-index
/// bug: the canonical source pipeline stamped `jobs.source_id` in its first
/// Running update before upserting the source, and the resulting FK failure
/// left the job Queued so the terminal handler's Queued -> Failed masked the
/// real cause. The fix upserts the source first; this test pins why order
/// matters.
#[tokio::test]
async fn status_update_stamping_unknown_source_id_fails_foreign_key_not_transition() {
    let pool = open_sqlite_pool(":memory:").await.expect("open sqlite");
    // Deliberately do NOT seed the source row.
    let store = SqliteUnifiedJobStore::new(pool.clone());
    let mut request = create_request();
    request.source_id = None;
    request.idempotency_key = None;
    let job = store.create(request).await.expect("create job");

    let error = store
        .update_status(JobStatusUpdate {
            source_id: Some(SourceId::new("src_missing")),
            job_id: job.job_id,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Leasing,
            stage_id: None,
            counts: None,
            current: None,
            message: Some("acquiring source lease".to_string()),
            error: None,
        })
        .await
        .expect_err("stamping an unknown source_id must fail the foreign key");
    let rendered = error.to_string().to_lowercase();
    assert!(
        rendered.contains("foreign key"),
        "expected a foreign-key error, got: {error}"
    );
    // The transition itself is legal; the failure is purely the missing FK
    // target, and the job stays Queued.
    let summary = store
        .get(job.job_id)
        .await
        .expect("get job")
        .expect("job exists");
    assert_eq!(summary.status, LifecycleStatus::Queued);

    // Once the source row exists, the same update succeeds and the job runs.
    seed_source_row(&pool, "src_missing").await;
    store
        .update_status(JobStatusUpdate {
            source_id: Some(SourceId::new("src_missing")),
            job_id: job.job_id,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Leasing,
            stage_id: None,
            counts: None,
            current: None,
            message: Some("acquiring source lease".to_string()),
            error: None,
        })
        .await
        .expect("stamping a known source_id succeeds");
    let summary = store.get(job.job_id).await.unwrap().unwrap();
    assert_eq!(summary.status, LifecycleStatus::Running);
}

async fn seed_source_row(pool: &sqlx::SqlitePool, source_id: &str) {
    sqlx::query(
        "INSERT OR IGNORE INTO sources (
            source_id, committed_generation, summary_json, created_at, updated_at
        ) VALUES (?, NULL, '{}', '1970-01-01T00:00:00Z', '1970-01-01T00:00:00Z')",
    )
    .bind(source_id)
    .execute(pool)
    .await
    .expect("seed source row");
}

#[tokio::test]
async fn migration_creates_canonical_job_tables() {
    let pool = open_sqlite_pool(":memory:").await.expect("open sqlite");
    let tables = [
        "jobs",
        "job_attempts",
        "job_stages",
        "job_events",
        "job_heartbeats",
        "provider_reservations",
        "job_artifacts",
    ];
    for table in tables {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name = ?",
        )
        .bind(table)
        .fetch_one(&pool)
        .await
        .expect("sqlite_master query");
        assert_eq!(count, 1, "{table} should exist");
    }
}

#[tokio::test]
async fn unified_job_tables_have_contract_indexes() {
    let pool = open_sqlite_pool(":memory:").await.expect("open sqlite");
    let indexes: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master
         WHERE (type='index' AND name LIKE 'idx_axon_jobs_%')
            OR (type='index' AND name LIKE 'idx_axon_job_%')
            OR (type='index' AND name LIKE 'idx_projection_%')
         ORDER BY name",
    )
    .fetch_all(&pool)
    .await
    .expect("list indexes");

    for required in super::schema::CONTRACT_INDEXES {
        assert!(
            indexes.iter().any(|name| name == required),
            "missing {required}"
        );
    }
}

#[tokio::test]
async fn create_is_idempotent_and_get_returns_summary() {
    let store = store().await;
    let first = store.create(create_request()).await.expect("create job");
    let second = store
        .create(create_request())
        .await
        .expect("idempotent create");
    assert_eq!(first.job_id, second.job_id);

    let summary = store
        .get(first.job_id)
        .await
        .expect("get job")
        .expect("job exists");
    assert_eq!(summary.kind, JobKind::Source);
    assert_eq!(summary.intent, Some(JobIntent::Run));
    assert_eq!(summary.status, LifecycleStatus::Queued);
    assert_eq!(summary.phase, PipelinePhase::Queued);
    assert_eq!(summary.source_id, Some(SourceId::new("src_local")));

    store
        .create(JobCreateRequest {
            idempotency_key: Some("idem-local-second".to_string()),
            ..create_request()
        })
        .await
        .expect("create second job");
    let page = store
        .list(JobListRequest {
            status: Some(LifecycleStatus::Queued),
            kind: Some(JobKind::Source),
            source_id: None,
            watch_id: None,
            limit: Some(1),
            cursor: None,
        })
        .await
        .expect("list jobs");
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.total, Some(2));
}

#[tokio::test]
async fn create_with_config_snapshot_is_atomic_and_content_addressed() {
    let store = store().await;
    let json = r#"{"collection":"axon"}"#;
    let id = crate::config_snapshot_store::config_snapshot_id_from_json(json);
    let mut request = create_request();
    request.idempotency_key = Some("snapshot-atomic-create".to_string());
    request.config_snapshot_id = Some(ConfigSnapshotId::new(id.clone()));

    let job = store
        .create_with_config_snapshot(request, Some(json))
        .await
        .expect("job and snapshot commit together");
    assert!(store.get(job.job_id).await.unwrap().is_some());
    assert_eq!(
        crate::config_snapshot_store::get_config_snapshot(store.pool_for_tests(), &id)
            .await
            .unwrap()
            .as_deref(),
        Some(json)
    );

    let mut invalid = create_request();
    invalid.idempotency_key = Some("snapshot-invalid-create".to_string());
    invalid.config_snapshot_id = Some(ConfigSnapshotId::new("cfg_000000000000"));
    let error = store
        .create_with_config_snapshot(invalid, Some(json))
        .await
        .expect_err("invalid snapshot provenance must prevent job creation");
    assert_eq!(error.code.to_string(), "config_snapshot.digest_mismatch");
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM jobs WHERE idempotency_key = 'snapshot-invalid-create'",
    )
    .fetch_one(store.pool_for_tests())
    .await
    .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn watch_run_creation_rolls_back_job_when_watch_link_fails() {
    let store = store().await;
    let mut request = create_request();
    request.idempotency_key = Some("missing-watch-atomic-create".to_string());
    let error = store
        .create_watch_run_atomic(request, &WatchId::new("watch_missing"))
        .await
        .expect_err("missing watch must roll back the inserted job");
    assert_eq!(error.code.to_string(), "watch.not_found");
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM jobs WHERE idempotency_key = 'missing-watch-atomic-create'",
    )
    .fetch_one(store.pool_for_tests())
    .await
    .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn job_events_page_after_sequence_reads_only_next_page() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    for sequence in 1..=25 {
        store
            .append_event(progress_event(job.job_id, sequence, Visibility::Public))
            .await
            .expect("append event");
    }

    let page = store
        .events(JobEventListRequest {
            job_id: job.job_id,
            after_sequence: Some(10),
            limit: Some(5),
            severity: None,
            visibility: None,
            phase: None,
            since_sequence: None,
            cursor: None,
        })
        .await
        .expect("event page");

    assert_eq!(page.events.len(), 5);
    assert_eq!(page.events[0].sequence, 11);
    assert_eq!(page.events[4].sequence, 15);
    assert!(page.next_cursor.is_some());
}

#[tokio::test]
async fn terminal_status_collects_durable_warnings_from_job_events() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    store
        .update_status(JobStatusUpdate {
            job_id: job.job_id,
            source_id: None,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Vectorizing,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("start job");

    let expected = SourceWarning {
        code: "source.vectorize.redaction_skipped_chunks".to_string(),
        severity: Severity::Warning,
        message: "skipped 2 chunks".to_string(),
        source_item_key: Some(SourceItemKey::new("servers/authorization")),
        retryable: false,
    };
    let mut event = progress_event(job.job_id, 1, Visibility::Public);
    event.phase = PipelinePhase::Publishing;
    event.status = LifecycleStatus::CompletedDegraded;
    event.severity = Severity::Degraded;
    event.warning = Some(expected.clone());
    store
        .append_event(event)
        .await
        .expect("append warning event");

    store
        .update_status(JobStatusUpdate {
            job_id: job.job_id,
            source_id: None,
            status: LifecycleStatus::CompletedDegraded,
            phase: PipelinePhase::Complete,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("complete job");

    let summary = store.get(job.job_id).await.unwrap().unwrap();
    assert_eq!(summary.warnings, vec![expected]);
}

#[tokio::test]
async fn terminal_warning_preparation_releases_writer_and_fences_concurrent_events() {
    let store = Arc::new(store().await);
    let job = store.create(create_request()).await.unwrap();
    let (entered, resume) = super::terminal_warnings::tests::install(job.job_id);
    let updating_store = store.clone();
    let updating = tokio::spawn(async move {
        updating_store
            .update_status(JobStatusUpdate {
                job_id: job.job_id,
                source_id: None,
                status: LifecycleStatus::Failed,
                phase: PipelinePhase::Complete,
                stage_id: None,
                counts: None,
                current: None,
                message: None,
                error: None,
            })
            .await
    });
    tokio::time::timeout(std::time::Duration::from_secs(1), entered.notified())
        .await
        .unwrap();
    let warning = SourceWarning {
        code: "late.warning".into(),
        severity: Severity::Warning,
        message: "arrived during warning preparation".into(),
        source_item_key: None,
        retryable: false,
    };
    let mut event = progress_event(job.job_id, 1, Visibility::Public);
    event.warning = Some(warning.clone());
    let appended = tokio::time::timeout(
        std::time::Duration::from_millis(200),
        store.append_event(event),
    )
    .await;
    resume.notify_one();
    updating.await.unwrap().unwrap();
    appended
        .expect("warning preparation must leave the shared writer available")
        .unwrap();
    assert_eq!(
        store.get(job.job_id).await.unwrap().unwrap().warnings,
        vec![warning]
    );
}

#[tokio::test]
async fn terminal_warnings_page_and_deduplicate_across_attempts() {
    let store = store().await;
    let job = store.create(create_request()).await.unwrap();
    for index in 0..600_u64 {
        if index == 300 {
            sqlx::query("UPDATE jobs SET attempt = 2 WHERE job_id = ?")
                .bind(job.job_id.0.to_string())
                .execute(&store.pool)
                .await
                .unwrap();
        }
        let mut event = progress_event(job.job_id, index + 1, Visibility::Public);
        event.attempt = if index < 300 { 0 } else { 2 };
        if index % 2 == 0 {
            event.warning = Some(SourceWarning {
                code: format!("warning-{}", (index / 2) % 200),
                severity: Severity::Warning,
                message: "same warning across attempts".into(),
                source_item_key: None,
                retryable: false,
            });
        }
        store.append_event(event).await.unwrap();
    }
    store
        .update_status(JobStatusUpdate {
            job_id: job.job_id,
            source_id: None,
            status: LifecycleStatus::Failed,
            phase: PipelinePhase::Complete,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .unwrap();
    let warnings = store.get(job.job_id).await.unwrap().unwrap().warnings;
    assert_eq!(warnings.len(), 200);
    assert_eq!(warnings.first().unwrap().code, "warning-0");
    assert_eq!(warnings.last().unwrap().code, "warning-199");
}

#[tokio::test]
async fn status_update_enforces_state_machine_and_persists_progress() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");

    let invalid = store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: job.job_id,
            status: LifecycleStatus::Completed,
            phase: PipelinePhase::Complete,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await;
    assert!(invalid.is_err(), "queued -> completed should be rejected");

    let counts = StageCounts {
        items_total: Some(2),
        items_done: 1,
        documents_total: Some(1),
        documents_done: 1,
        chunks_total: Some(4),
        chunks_done: 2,
        bytes_total: None,
        bytes_done: 0,
    };
    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: job.job_id,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Embedding,
            stage_id: None,
            counts: Some(counts.clone()),
            current: Some(ProgressCurrent {
                source_item_key: Some(SourceItemKey::new("src/lib.rs")),
                document_id: None,
                chunk_id: None,
                adapter: Some("local".to_string()),
                provider: Some(ProviderId::new("tei")),
                message: Some("embedding src/lib.rs".to_string()),
            }),
            message: Some("running".to_string()),
            error: None,
        })
        .await
        .expect("queued -> running");

    let summary = store
        .get(job.job_id)
        .await
        .expect("get job")
        .expect("job exists");
    assert_eq!(summary.status, LifecycleStatus::Running);
    assert_eq!(summary.phase, PipelinePhase::Embedding);
    assert_eq!(summary.counts, Some(counts.clone()));
    assert!(summary.started_at.is_some());

    let stage = store
        .stages(job.job_id)
        .await
        .expect("stages")
        .into_iter()
        .next()
        .expect("stage plan created");
    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: job.job_id,
            status: LifecycleStatus::Waiting,
            phase: PipelinePhase::Embedding,
            stage_id: Some(stage.stage_id),
            counts: Some(counts.clone()),
            current: None,
            message: Some("waiting on provider".to_string()),
            error: None,
        })
        .await
        .expect("running -> waiting updates stage");

    let stage = store
        .stages(job.job_id)
        .await
        .expect("stages")
        .into_iter()
        .next()
        .expect("stage exists");
    assert_eq!(stage.status, LifecycleStatus::Waiting);
    assert_eq!(stage.counts, counts);
}

#[tokio::test]
async fn terminal_counts_recovers_historical_counts_from_progress_events() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    store
        .update_status(JobStatusUpdate {
            job_id: job.job_id,
            source_id: None,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Publishing,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("queued -> running");

    let expected = StageCounts {
        items_total: Some(344),
        items_done: 344,
        documents_total: Some(344),
        documents_done: 344,
        chunks_total: Some(7_608),
        chunks_done: 7_608,
        bytes_total: None,
        bytes_done: 0,
    };
    let mut published = progress_event(job.job_id, 1, Visibility::Public);
    published.phase = PipelinePhase::Publishing;
    published.status = LifecycleStatus::Completed;
    published.counts = expected.clone();
    store
        .append_event(published)
        .await
        .expect("append completion event");
    store
        .update_status(JobStatusUpdate {
            job_id: job.job_id,
            source_id: None,
            status: LifecycleStatus::Completed,
            phase: PipelinePhase::Complete,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("running -> completed without durable counts");

    assert!(
        store
            .get(job.job_id)
            .await
            .unwrap()
            .unwrap()
            .counts
            .is_none()
    );
    assert_eq!(
        store.terminal_counts(job.job_id).await.unwrap(),
        Some(expected)
    );
}

#[tokio::test]
async fn terminal_counts_uses_only_the_latest_attempt() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");

    let mut first_attempt = progress_event(job.job_id, 1, Visibility::Public);
    first_attempt.attempt = 1;
    first_attempt.counts = StageCounts {
        items_total: None,
        items_done: 0,
        documents_total: Some(100),
        documents_done: 100,
        chunks_total: Some(1_000),
        chunks_done: 1_000,
        bytes_total: None,
        bytes_done: 0,
    };
    store
        .append_event(first_attempt)
        .await
        .expect("append first-attempt event");

    sqlx::query("UPDATE jobs SET attempt = 2 WHERE job_id = ?")
        .bind(job.job_id.0.to_string())
        .execute(&store.pool)
        .await
        .expect("advance durable job to second attempt");

    let expected = StageCounts {
        items_total: None,
        items_done: 0,
        documents_total: Some(2),
        documents_done: 2,
        chunks_total: Some(24),
        chunks_done: 24,
        bytes_total: None,
        bytes_done: 0,
    };
    let mut second_attempt = progress_event(job.job_id, 2, Visibility::Public);
    second_attempt.attempt = 2;
    second_attempt.counts = expected.clone();
    store
        .append_event(second_attempt)
        .await
        .expect("append second-attempt event");

    assert_eq!(
        store.terminal_counts(job.job_id).await.unwrap(),
        Some(expected)
    );
}

#[tokio::test]
async fn invalid_transition_fails_without_mutating_job() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    store
        .update_status(JobStatusUpdate {
            job_id: job.job_id,
            source_id: None,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Fetching,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("queued -> running");

    let err = store
        .update_status(JobStatusUpdate {
            job_id: job.job_id,
            source_id: None,
            status: LifecycleStatus::Queued,
            phase: PipelinePhase::Resolving,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect_err("running -> queued invalid");
    assert_eq!(err.code.to_string(), "job.invalid_transition");
    assert_eq!(
        store
            .get(job.job_id)
            .await
            .expect("get job")
            .expect("job exists")
            .status,
        LifecycleStatus::Running
    );
}

#[tokio::test]
async fn append_events_assigns_monotonic_per_job_sequence() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");

    for idx in 0..3 {
        let mut event = progress_event(job.job_id, 0, Visibility::Public);
        event.event_id = format!("assigned-event-{idx}");
        store
            .append_event(event)
            .await
            .unwrap_or_else(|error| panic!("append event {idx}: {error:?}"));
    }

    let page = store
        .events(JobEventListRequest {
            job_id: job.job_id,
            after_sequence: None,
            limit: Some(10),
            severity: None,
            visibility: Some(Visibility::Public),
            phase: None,
            since_sequence: None,
            cursor: None,
        })
        .await
        .expect("event page");
    assert_eq!(
        page.events
            .iter()
            .map(|event| event.sequence)
            .collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
}

#[tokio::test]
async fn job_event_preserves_structured_provider_cooling_fields() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");

    let error = ApiError::new(
        "provider.cooling",
        ErrorStage::Embedding,
        "provider cooling",
    )
    .with_retry_after_ms(30_000)
    .with_cooldown_until(
        chrono::DateTime::parse_from_rfc3339("2026-07-04T12:30:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc),
    )
    .with_provider_id("tei");
    let mut event = progress_event(job.job_id, 1, Visibility::Public);
    event.error = Some(error);
    store.append_event(event).await.expect("append event");

    let page = store
        .events(JobEventListRequest {
            job_id: job.job_id,
            after_sequence: None,
            limit: Some(10),
            severity: None,
            visibility: Some(Visibility::Public),
            phase: None,
            since_sequence: None,
            cursor: None,
        })
        .await
        .expect("event page");

    // `JobEvent` has no top-level typed `error` field — the full
    // `SourceProgressEvent` (including its structured `ApiError`) is
    // preserved verbatim under `details["source_progress_event"]["error"]`
    // so retry/cooling metadata is never silently dropped, even though it
    // isn't hoisted to a first-class field.
    let stored_event = page
        .events
        .last()
        .unwrap()
        .details
        .get("source_progress_event")
        .expect("source_progress_event detail present");
    let stored_error = &stored_event["error"];
    assert_eq!(stored_error["code"], "provider.cooling");
    assert_eq!(stored_error["retry_after_ms"], 30_000);
    assert_eq!(stored_error["cooldown_until"], "2026-07-04T12:30:00Z");
    assert_eq!(stored_error["provider_id"], "tei");
}

#[tokio::test]
async fn append_event_redacts_secrets_from_message_and_details_before_persisting() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");

    let mut event = progress_event(job.job_id, 1, Visibility::Public);
    event.message = "failed: Authorization: Bearer abcdef0123456789abcdef".to_string();
    store.append_event(event).await.expect("append event");

    let page = store
        .events(JobEventListRequest {
            job_id: job.job_id,
            after_sequence: None,
            limit: Some(10),
            severity: None,
            visibility: Some(Visibility::Public),
            phase: None,
            since_sequence: None,
            cursor: None,
        })
        .await
        .expect("event page");

    let stored = page.events.last().unwrap();
    assert!(!stored.message.contains("abcdef0123456789abcdef"));
    assert_eq!(
        stored.details["redaction_status"].as_str(),
        Some("redacted")
    );
    assert_eq!(
        stored.details["redaction_version"].as_str(),
        Some(REDACTION_VERSION)
    );
    assert_eq!(stored.details["redacted_field_count"].as_u64(), Some(1));
    let stored_event_detail = stored
        .details
        .get("source_progress_event")
        .expect("source_progress_event detail present");
    assert!(
        !stored_event_detail["message"]
            .as_str()
            .unwrap()
            .contains("abcdef0123456789abcdef")
    );
}

#[tokio::test]
async fn append_event_blocks_oversized_message_before_persisting() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");

    let mut event = progress_event(job.job_id, 1, Visibility::Public);
    event.message = "x".repeat(MAX_REDACTABLE_TEXT_BYTES + 1);
    let err = store.append_event(event).await.unwrap_err();
    assert_eq!(err.code.to_string(), "job_event.redaction_failed");

    let page = store
        .events(JobEventListRequest {
            job_id: job.job_id,
            after_sequence: None,
            limit: Some(10),
            severity: None,
            visibility: Some(Visibility::Public),
            phase: None,
            since_sequence: None,
            cursor: None,
        })
        .await
        .expect("event page");
    assert!(page.events.is_empty());
}

#[tokio::test]
async fn append_event_requires_monotonic_sequences_and_filters_events() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");

    let skipped = store
        .append_event(progress_event(job.job_id, 2, Visibility::Public))
        .await;
    assert!(skipped.is_err(), "first event must be sequence 1");

    store
        .append_event(progress_event(job.job_id, 1, Visibility::Internal))
        .await
        .expect("append first event");
    store
        .append_event(progress_event(job.job_id, 2, Visibility::Public))
        .await
        .expect("append second event");

    let public_events = store
        .events(JobEventListRequest {
            job_id: job.job_id,
            phase: None,
            severity: None,
            visibility: Some(Visibility::Public),
            after_sequence: None,
            since_sequence: None,
            limit: Some(10),
            cursor: None,
        })
        .await
        .expect("list events");
    assert_eq!(public_events.events.len(), 1);
    assert_eq!(public_events.events[0].sequence, 2);
    assert_eq!(public_events.last_sequence, 2);

    let default_events = store
        .events(JobEventListRequest {
            job_id: job.job_id,
            phase: None,
            severity: None,
            visibility: None,
            after_sequence: None,
            since_sequence: None,
            limit: Some(u32::MAX),
            cursor: None,
        })
        .await
        .expect("list default-visible events");
    assert_eq!(default_events.events.len(), 1);
    assert_eq!(default_events.events[0].visibility, Visibility::Public);
    assert_eq!(default_events.limit, crate::limits::MAX_PAGE_LIMIT);

    let mut duplicate = progress_event(job.job_id, 3, Visibility::Public);
    duplicate.event_id = "event-dedupe-a".to_string();
    duplicate.dedupe_key = Some("embedding:src/lib.rs".to_string());
    store
        .append_event(duplicate.clone())
        .await
        .expect("append dedupe event");
    duplicate.event_id = "event-dedupe-b".to_string();
    store
        .append_event(duplicate)
        .await
        .expect("duplicate dedupe event is idempotent");
    let mut next_duplicate = progress_event(job.job_id, 4, Visibility::Public);
    next_duplicate.event_id = "event-dedupe-c".to_string();
    next_duplicate.dedupe_key = Some("embedding:src/lib.rs".to_string());
    store
        .append_event(next_duplicate)
        .await
        .expect("duplicate dedupe event is coalesced");

    let public_events = store
        .events(JobEventListRequest {
            job_id: job.job_id,
            phase: None,
            severity: None,
            visibility: Some(Visibility::Public),
            after_sequence: None,
            since_sequence: None,
            limit: Some(10),
            cursor: None,
        })
        .await
        .expect("list events");
    assert_eq!(public_events.events.len(), 2);
    assert_eq!(public_events.events[1].sequence, 3);
    let mut gap_duplicate = progress_event(job.job_id, 99, Visibility::Public);
    gap_duplicate.event_id = "event-dedupe-gap".to_string();
    gap_duplicate.dedupe_key = Some("embedding:src/lib.rs".to_string());
    store
        .append_event(gap_duplicate)
        .await
        .expect("dedupe key coalesces before sequence validation");
}

#[tokio::test]
async fn progress_event_bounds_fail_before_persistence() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    let mut event = progress_event(job.job_id, 1, Visibility::Public);
    event.message = "x".repeat(MAX_PROGRESS_MESSAGE_BYTES + 1);

    let error = store
        .append_event(event)
        .await
        .expect_err("oversized event");
    assert_eq!(error.code.to_string(), "job_event.too_large");
    assert_eq!(store.latest_sequence(job.job_id).await.unwrap(), None);
}

#[tokio::test]
async fn heartbeat_updates_summary_without_overwriting_scheduler_reservations() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    let heartbeat = JobHeartbeat {
        job_id: job.job_id,
        attempt: 1,
        worker_id: Some("worker-a".to_string()),
        phase: PipelinePhase::Embedding,
        status: LifecycleStatus::Running,
        stage_id: None,
        heartbeat_at: Timestamp("2026-07-01T12:00:00Z".to_string()),
        sequence: 0,
        last_progress_at: None,
        last_event_sequence: Some(7),
        counts: None,
        provider_reservations: vec![ProviderReservationSnapshot {
            reservation_id: ReservationId::new("res_test"),
            provider_kind: ProviderKind::Embedding,
            provider_id: Some(ProviderId::new("tei")),
            priority: JobPriority::Background,
            requested_units: 2,
            granted_units: 1,
            acquired_at: Some(Timestamp("2026-07-01T11:59:59Z".to_string())),
            expires_at: Some(Timestamp("2026-07-01T12:05:00Z".to_string())),
            status: ProviderReservationStatus::Active,
            queue_depth: Some(3),
            cooling: None,
        }],
    };

    store.heartbeat(heartbeat.clone()).await.expect("heartbeat");

    let summary = store
        .get(job.job_id)
        .await
        .expect("get job")
        .expect("job exists");
    assert_eq!(summary.phase, PipelinePhase::Embedding);
    assert_eq!(summary.status, LifecycleStatus::Running);
    assert_eq!(summary.attempt, 1);
    assert_eq!(summary.heartbeat, Some(heartbeat));
    let reservation_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM provider_reservations WHERE job_id = ?")
            .bind(job.job_id.0.to_string())
            .fetch_one(&store.pool)
            .await
            .expect("reservation count");
    assert_eq!(reservation_count, 0);
}

#[tokio::test]
async fn heartbeat_cannot_resurrect_terminal_job() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: job.job_id,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Embedding,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("running");

    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: job.job_id,
            status: LifecycleStatus::Completed,
            phase: PipelinePhase::Complete,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("completed");

    let err = store
        .heartbeat(JobHeartbeat {
            job_id: job.job_id,
            attempt: 1,
            worker_id: Some("late-worker".to_string()),
            phase: PipelinePhase::Embedding,
            status: LifecycleStatus::Running,
            stage_id: None,
            heartbeat_at: Timestamp("2026-07-01T12:05:00Z".to_string()),
            sequence: 0,
            last_progress_at: None,
            last_event_sequence: None,
            counts: None,
            provider_reservations: Vec::new(),
        })
        .await
        .unwrap_err();

    assert_eq!(err.code.to_string(), "job.invalid_transition");
    assert_eq!(
        store.get(job.job_id).await.unwrap().unwrap().status,
        LifecycleStatus::Completed
    );
}

#[tokio::test]
async fn recovery_honors_staleness_cutoff() {
    let store = store().await;
    let job = store
        .create(JobCreateRequest {
            idempotency_key: Some("fresh-recovery-cutoff".to_string()),
            ..create_request()
        })
        .await
        .expect("create job");
    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: job.job_id,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Embedding,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("running");
    store
        .heartbeat(JobHeartbeat {
            job_id: job.job_id,
            attempt: 1,
            worker_id: Some("fresh-worker".to_string()),
            phase: PipelinePhase::Embedding,
            status: LifecycleStatus::Running,
            stage_id: None,
            heartbeat_at: Timestamp::from(chrono::Utc::now()),
            sequence: 0,
            last_progress_at: None,
            last_event_sequence: None,
            counts: None,
            provider_reservations: Vec::new(),
        })
        .await
        .expect("fresh heartbeat");

    let recovery = store
        .recover(JobRecoveryRequest {
            kind: Some(JobKind::Source),
            stale_before: None,
            limit: None,
            older_than_seconds: Some(360),
            dry_run: false,
            allow_without_cutoff: false,
        })
        .await
        .expect("recover");

    assert_eq!(recovery.jobs_scanned, 0);
    assert_eq!(
        store.get(job.job_id).await.unwrap().unwrap().status,
        LifecycleStatus::Running
    );
}

#[tokio::test]
async fn recovery_does_not_cancel_attempt_when_precommit_rollback_is_injected() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    sqlx::query("UPDATE jobs SET status = 'running', updated_at = ? WHERE job_id = ?")
        .bind("2026-07-01T12:00:00Z")
        .bind(job.job_id.0.to_string())
        .execute(store.pool_for_tests())
        .await
        .expect("make stale");
    let parent = CancellationToken::new();
    let attempt_token = crate::workers::cancel_registry::register(job.job_id, 1, &parent);
    super::recovery::recovery_test_hook::install_precommit_failure(job.job_id);

    let error = store
        .recover_jobs_with_attempt_limit_once(
            JobRecoveryRequest {
                kind: None,
                stale_before: Some(Timestamp("2026-07-01T12:05:00Z".to_string())),
                limit: None,
                older_than_seconds: None,
                dry_run: false,
                allow_without_cutoff: false,
            },
            None,
        )
        .await
        .unwrap_err();

    assert_eq!(error.code.to_string(), "job_recovery.precommit_failed");
    assert!(!attempt_token.is_cancelled());
    let summary = store.get(job.job_id).await.unwrap().unwrap();
    assert_eq!(summary.status, LifecycleStatus::Running);
    assert_eq!(summary.attempt, 1);
    crate::workers::cancel_registry::unregister(job.job_id, 1);
}

#[tokio::test]
async fn recovery_cancels_attempt_after_successful_commit() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    sqlx::query("UPDATE jobs SET status = 'running', updated_at = ? WHERE job_id = ?")
        .bind("2026-07-01T12:00:00Z")
        .bind(job.job_id.0.to_string())
        .execute(store.pool_for_tests())
        .await
        .expect("make stale");
    let parent = CancellationToken::new();
    let attempt_token = crate::workers::cancel_registry::register(job.job_id, 1, &parent);

    let result = store
        .recover_jobs_with_attempt_limit_once(
            JobRecoveryRequest {
                kind: None,
                stale_before: Some(Timestamp("2026-07-01T12:05:00Z".to_string())),
                limit: None,
                older_than_seconds: None,
                dry_run: false,
                allow_without_cutoff: false,
            },
            None,
        )
        .await
        .expect("recover");

    assert_eq!(result.jobs_requeued, 1);
    assert!(attempt_token.is_cancelled());
    let summary = store.get(job.job_id).await.unwrap().unwrap();
    assert_eq!(summary.status, LifecycleStatus::Queued);
    assert_eq!(summary.attempt, 2);
    crate::workers::cancel_registry::unregister(job.job_id, 1);
}

#[tokio::test]
async fn recovery_fails_stale_job_when_attempt_limit_is_exhausted() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: job.job_id,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Embedding,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("running");
    let stale = Timestamp::from(chrono::Utc::now() - chrono::Duration::hours(1));
    sqlx::query("UPDATE jobs SET updated_at = ? WHERE job_id = ?")
        .bind(stale.0.as_str())
        .bind(job.job_id.0.to_string())
        .execute(store.pool_for_tests())
        .await
        .expect("make stale");

    let recovery = store
        .recover_jobs_with_attempt_limit(
            JobRecoveryRequest {
                kind: None,
                stale_before: Some(Timestamp::from(chrono::Utc::now())),
                limit: None,
                older_than_seconds: None,
                dry_run: false,
                allow_without_cutoff: false,
            },
            Some(1),
        )
        .await
        .expect("recover");

    assert_eq!(recovery.jobs_requeued, 0);
    assert_eq!(recovery.jobs_failed, 1);
    let summary = store.get(job.job_id).await.expect("get").expect("job");
    assert_eq!(summary.status, LifecycleStatus::Failed);
    assert_eq!(summary.attempt, 1);
}

#[tokio::test]
async fn control_operations_cancel_retry_recover_cleanup_and_list_artifacts() {
    let store = store().await;
    let queued = store
        .create(JobCreateRequest {
            idempotency_key: Some("cancel-queued".to_string()),
            ..create_request()
        })
        .await
        .expect("create queued job");
    let queued_cancel = store
        .cancel(
            queued.job_id,
            JobCancelRequest {
                reason: Some("queued no longer needed".to_string()),
                force_after_ms: None,
                actor: None,
            },
        )
        .await
        .expect("cancel queued");
    assert_eq!(queued_cancel.status, LifecycleStatus::Canceled);
    assert!(queued_cancel.canceled_at.is_some());

    let retry_auth_snapshot = AuthSnapshot::panel("retry-policy-v1");
    let job = store
        .create(JobCreateRequest {
            auth_snapshot: retry_auth_snapshot.clone(),
            ..create_request()
        })
        .await
        .expect("create job");
    let original_stage_id = store.stages(job.job_id).await.expect("original stages")[0].stage_id;
    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: job.job_id,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Embedding,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("running");

    sqlx::query(
        "INSERT INTO cleanup_debt (
            debt_id, job_id, source_id, generation, generation_key, kind,
            selector_hash, status, debt_json, attempts, created_at
         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?)",
    )
    .bind("debt-cancel-partial")
    .bind(job.job_id.0.to_string())
    .bind("src_local")
    .bind("gen-partial")
    .bind("gen-partial")
    .bind("vector_delete")
    .bind("selector-cancel-partial")
    .bind("pending")
    .bind("{}")
    .bind(Timestamp::from(chrono::Utc::now()).0)
    .execute(store.test_pool())
    .await
    .expect("seed partial-publication cleanup debt");

    let cancel = store
        .cancel(
            job.job_id,
            JobCancelRequest {
                reason: Some("user requested".to_string()),
                force_after_ms: None,
                actor: None,
            },
        )
        .await
        .expect("cancel");
    assert_eq!(cancel.status, LifecycleStatus::Canceling);
    assert_eq!(cancel.reason.as_deref(), Some("user requested"));
    assert_eq!(cancel.cleanup_debt_ids, ["debt-cancel-partial"]);
    assert_eq!(cancel.side_effects, ["cleanup_debt:vector_delete"]);

    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: job.job_id,
            status: LifecycleStatus::Canceled,
            phase: PipelinePhase::Canceled,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("canceled");
    let retry = store
        .retry(
            job.job_id,
            JobRetryRequest {
                mode: JobRetryMode::SameConfig,
                from_phase: None,
                idempotency_key: None,
                overrides: MetadataMap::new(),
            },
        )
        .await
        .expect("retry");
    assert_eq!(retry.original_job_id, job.job_id);
    assert_eq!(retry.retry_job.status, LifecycleStatus::Queued);
    let retry_stages = store
        .stages(retry.retry_job.job_id)
        .await
        .expect("retry stages");
    assert_eq!(retry_stages.len(), 1);
    assert_eq!(
        retry_stages[0].stage_id, original_stage_id,
        "retry must preserve canonical stage identity"
    );
    let retry_request: Option<String> =
        sqlx::query_scalar("SELECT request_json FROM jobs WHERE job_id = ?")
            .bind(retry.retry_job.job_id.0.to_string())
            .fetch_one(&store.pool)
            .await
            .expect("retry request");
    assert_eq!(
        retry_request.as_deref(),
        Some("{\"source\":\"/tmp/project\"}")
    );
    let retry_auth_json: String =
        sqlx::query_scalar("SELECT auth_snapshot_json FROM jobs WHERE job_id = ?")
            .bind(retry.retry_job.job_id.0.to_string())
            .fetch_one(&store.pool)
            .await
            .expect("retry auth snapshot");
    let retry_auth: AuthSnapshot =
        serde_json::from_str(&retry_auth_json).expect("deserialize retry auth snapshot");
    assert_eq!(
        retry_auth, retry_auth_snapshot,
        "retry must preserve the exact caller auth snapshot"
    );

    sqlx::query(
        "INSERT INTO job_artifacts (
            artifact_id, job_id, artifact_kind, uri, size_bytes, content_hash, created_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind("artifact-local-path")
    .bind(job.job_id.0.to_string())
    .bind("report")
    .bind("file:///home/jmagar/.axon/artifacts/private/report.json")
    .bind(128_i64)
    .bind("sha256:abc")
    .bind("2026-07-01T12:30:00Z")
    .execute(&store.pool)
    .await
    .expect("insert artifact");
    let artifacts = store
        .artifacts(JobArtifactListRequest {
            job_id: job.job_id,
            kind: None,
            limit: Some(7),
            cursor: None,
        })
        .await
        .expect("artifacts");
    assert_eq!(artifacts.artifacts.len(), 1);
    assert_eq!(artifacts.artifacts[0].uri, "artifact://artifact-local-path");
    assert_eq!(artifacts.limit, 7);

    let running = store
        .create(JobCreateRequest {
            idempotency_key: Some("recover-running".to_string()),
            ..create_request()
        })
        .await
        .expect("create running job");
    let running_stage_id = store
        .stages(running.job_id)
        .await
        .expect("running stages before recovery")[0]
        .stage_id;
    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: running.job_id,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Embedding,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("running");
    store
        .heartbeat(JobHeartbeat {
            job_id: running.job_id,
            attempt: 1,
            worker_id: Some("recover-worker".to_string()),
            phase: PipelinePhase::Embedding,
            status: LifecycleStatus::Running,
            stage_id: None,
            heartbeat_at: Timestamp("2026-07-01T12:00:00Z".to_string()),
            sequence: 0,
            last_progress_at: None,
            last_event_sequence: None,
            counts: None,
            provider_reservations: Vec::new(),
        })
        .await
        .expect("running heartbeat");
    let recovery = store
        .recover(JobRecoveryRequest {
            kind: Some(JobKind::Source),
            stale_before: None,
            limit: None,
            older_than_seconds: None,
            dry_run: false,
            allow_without_cutoff: true,
        })
        .await
        .expect("recover");
    assert_eq!(recovery.jobs_scanned, 1);
    assert_eq!(recovery.jobs_requeued, 1);
    assert_eq!(recovery.jobs_failed, 0);
    let attempts = store.attempts(running.job_id).await.expect("attempts");
    assert_eq!(attempts[0].status, LifecycleStatus::Failed);
    assert!(attempts[0].finished_at.is_some());
    assert_eq!(attempts[1].status, LifecycleStatus::Queued);
    let recovered = store
        .get(running.job_id)
        .await
        .expect("get recovered")
        .expect("recovered job");
    assert_eq!(recovered.status, LifecycleStatus::Queued);
    assert_eq!(recovered.attempt, 2);
    assert_eq!(
        recovered
            .heartbeat
            .as_ref()
            .map(|heartbeat| heartbeat.status),
        None
    );
    let recovered_stages = store
        .stages(running.job_id)
        .await
        .expect("recovered stages");
    assert!(
        recovered_stages
            .iter()
            .all(|stage| stage.status == LifecycleStatus::Queued)
    );
    assert_eq!(
        recovered_stages[0].stage_id, running_stage_id,
        "stale recovery must preserve canonical stage identity across attempts"
    );
    store
        .cancel(
            running.job_id,
            JobCancelRequest {
                reason: Some("cleanup fixture".to_string()),
                force_after_ms: Some(0),
                actor: None,
            },
        )
        .await
        .expect("terminalize recovered job for cleanup");
    sqlx::query(
        "INSERT INTO job_artifacts (
            artifact_id, job_id, artifact_kind, uri, size_bytes, content_hash, created_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind("artifact-recovered-job")
    .bind(running.job_id.0.to_string())
    .bind("report")
    .bind("file:///home/jmagar/.axon/artifacts/private/recovered.json")
    .bind(64_i64)
    .bind("sha256:def")
    .bind("2026-07-01T12:31:00Z")
    .execute(&store.pool)
    .await
    .expect("insert recovered artifact");

    let cleanup = store
        .cleanup(JobCleanupRequest {
            kind: None,
            older_than: None,
            status: None,
            limit: None,
            older_than_seconds: None,
            dry_run: false,
            confirm_all_terminal: true,
        })
        .await
        .expect("cleanup");
    assert_eq!(cleanup.jobs_pruned, 2);
    assert_eq!(cleanup.artifacts_pruned, 1);
    for table in [
        "job_events",
        "job_heartbeats",
        "job_attempts",
        "job_stages",
        "job_artifacts",
    ] {
        let sql = format!("SELECT COUNT(*) FROM {table} WHERE job_id = ?");
        let remaining = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql))
            .bind(running.job_id.0.to_string())
            .fetch_one(&store.pool)
            .await
            .expect("count child rows");
        assert_eq!(remaining, 0, "{table} rows should be pruned");
    }
}

#[tokio::test]
async fn retry_accepts_historical_compact_stage_errors() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    let compact_error = serde_json::json!({
        "code": "job_runner.source_failed",
        "severity": "failed",
        "message": "historical failure",
        "retryable": false
    });

    sqlx::query(
        "UPDATE jobs SET status = 'failed', phase = 'complete', last_error_json = ? \
         WHERE job_id = ?",
    )
    .bind(compact_error.to_string())
    .bind(job.job_id.0.to_string())
    .execute(&store.pool)
    .await
    .expect("seed historical job error");
    sqlx::query("UPDATE job_stages SET status = 'failed', error_json = ? WHERE job_id = ?")
        .bind(compact_error.to_string())
        .bind(job.job_id.0.to_string())
        .execute(&store.pool)
        .await
        .expect("seed historical stage error");

    let historical = store
        .get(job.job_id)
        .await
        .expect("historical compact job error remains readable")
        .expect("historical job exists");
    assert_eq!(
        historical
            .last_error
            .as_ref()
            .map(|error| error.message.as_str()),
        Some("historical failure")
    );

    let retry = store
        .retry(
            job.job_id,
            JobRetryRequest {
                mode: JobRetryMode::SameConfig,
                from_phase: None,
                idempotency_key: None,
                overrides: MetadataMap::new(),
            },
        )
        .await
        .expect("historical job remains retryable");

    assert_eq!(retry.retry_job.status, LifecycleStatus::Queued);
}

#[tokio::test]
async fn delete_jobs_deletes_terminal_rows_skips_live_rows_and_reports_missing() {
    let store = store().await;

    // A terminal job — eligible for delete. Give it a full row set (event,
    // heartbeat, artifact, plus the stage `create()` always plans) so the
    // cascade-delete assertion below actually exercises every child table.
    let terminal = store
        .create(JobCreateRequest {
            idempotency_key: Some("delete-terminal".to_string()),
            ..create_request()
        })
        .await
        .expect("create terminal job");
    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: terminal.job_id,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Embedding,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("queued -> running");
    store
        .append_event(progress_event(terminal.job_id, 1, Visibility::Public))
        .await
        .expect("append event");
    store
        .heartbeat(JobHeartbeat {
            job_id: terminal.job_id,
            attempt: 1,
            worker_id: Some("delete-worker".to_string()),
            phase: PipelinePhase::Embedding,
            status: LifecycleStatus::Running,
            stage_id: None,
            heartbeat_at: Timestamp("2026-07-01T12:00:00Z".to_string()),
            sequence: 0,
            last_progress_at: None,
            last_event_sequence: None,
            counts: None,
            provider_reservations: Vec::new(),
        })
        .await
        .expect("heartbeat");
    sqlx::query(
        "INSERT INTO job_artifacts (
            artifact_id, job_id, artifact_kind, uri, size_bytes, content_hash, created_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind("artifact-delete-terminal")
    .bind(terminal.job_id.0.to_string())
    .bind("report")
    .bind("file:///home/jmagar/.axon/artifacts/private/delete.json")
    .bind(32_i64)
    .bind("sha256:xyz")
    .bind("2026-07-01T12:30:00Z")
    .execute(&store.pool)
    .await
    .expect("insert artifact");
    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: terminal.job_id,
            status: LifecycleStatus::Completed,
            phase: PipelinePhase::Complete,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("running -> completed");

    // A live job — must be refused.
    let live = store
        .create(JobCreateRequest {
            idempotency_key: Some("delete-live".to_string()),
            ..create_request()
        })
        .await
        .expect("create live job");
    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: live.job_id,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Embedding,
            stage_id: None,
            counts: None,
            current: None,
            message: None,
            error: None,
        })
        .await
        .expect("queued -> running");

    let missing = JobId::new(uuid::Uuid::from_u128(999_999));

    let result = store
        .delete_jobs(&[terminal.job_id, live.job_id, missing])
        .await
        .expect("delete_jobs");
    assert_eq!(result.deleted, vec![terminal.job_id]);
    assert_eq!(result.skipped_live, vec![live.job_id]);
    assert_eq!(result.missing, vec![missing]);

    assert!(
        store
            .get(terminal.job_id)
            .await
            .expect("get terminal")
            .is_none(),
        "terminal job row should be deleted"
    );
    assert!(
        store.get(live.job_id).await.expect("get live").is_some(),
        "live job row must not be touched"
    );

    for table in [
        "job_events",
        "job_heartbeats",
        "job_attempts",
        "job_stages",
        "job_artifacts",
    ] {
        let sql = format!("SELECT COUNT(*) FROM {table} WHERE job_id = ?");
        let remaining = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql))
            .bind(terminal.job_id.0.to_string())
            .fetch_one(&store.pool)
            .await
            .expect("count child rows");
        assert_eq!(
            remaining, 0,
            "{table} rows for the deleted job should cascade"
        );
    }

    // The live job's stage row (planted by `create()`) must survive untouched.
    let live_stages: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM job_stages WHERE job_id = ?")
        .bind(live.job_id.0.to_string())
        .fetch_one(&store.pool)
        .await
        .expect("count live job stages");
    assert_eq!(live_stages, 1, "live job's own rows must not be touched");
}

#[tokio::test]
async fn delete_jobs_is_noop_for_empty_input() {
    let store = store().await;
    let result = store.delete_jobs(&[]).await.expect("delete_jobs empty");
    assert_eq!(result, JobDeleteResult::default());
}

fn progress_event(job_id: JobId, sequence: u64, visibility: Visibility) -> SourceProgressEvent {
    SourceProgressEvent {
        event_id: format!("event-{sequence}"),
        sequence,
        job_id,
        attempt: 0,
        stage_id: None,
        batch_id: None,
        reservation_id: None,
        checkpoint_id: None,
        dedupe_key: None,
        phase: PipelinePhase::Embedding,
        status: LifecycleStatus::Running,
        severity: Severity::Info,
        visibility,
        message: format!("event {sequence}"),
        timestamp: Timestamp(format!("2026-07-01T00:00:0{sequence}Z")),
        source_id: None,
        canonical_uri: None,
        adapter: None,
        scope: None,
        generation: None,
        counts: StageCounts {
            items_total: None,
            items_done: 0,
            documents_total: None,
            documents_done: 0,
            chunks_total: None,
            chunks_done: 0,
            bytes_total: None,
            bytes_done: 0,
        },
        timing: None,
        current: None,
        throughput: None,
        retry: None,
        warning: None,
        error: None,
    }
}

#[tokio::test]
async fn stale_attempt_cannot_append_progress_events() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    sqlx::query("UPDATE jobs SET attempt = 2 WHERE job_id = ?")
        .bind(job.job_id.0.to_string())
        .execute(&store.pool)
        .await
        .expect("advance attempt");
    let mut event = progress_event(job.job_id, 1, Visibility::Public);
    event.attempt = 1;

    let error = store
        .append_event(event)
        .await
        .expect_err("stale attempt must be fenced");

    assert_eq!(error.code.to_string(), "job_event.stale_attempt");
    let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM job_events WHERE job_id = ?")
        .bind(job.job_id.0.to_string())
        .fetch_one(&store.pool)
        .await
        .expect("count events");
    assert_eq!(count, 0);
}

#[tokio::test]
async fn stale_attempt_cannot_record_artifacts() {
    let store = store().await;
    let job = store.create(create_request()).await.expect("create job");
    sqlx::query("UPDATE jobs SET attempt = 2 WHERE job_id = ?")
        .bind(job.job_id.0.to_string())
        .execute(&store.pool)
        .await
        .expect("advance attempt");
    let artifact = ArtifactRef {
        artifact_id: ArtifactId::new("stale-artifact"),
        artifact_kind: ArtifactKind::Report,
        uri: "artifact://stale-artifact".to_string(),
        size_bytes: Some(1),
        content_hash: None,
        created_at: Timestamp("2026-09-07T00:00:00Z".to_string()),
    };

    let error = store
        .record_job_artifacts_for_attempt(job.job_id, 1, &[artifact])
        .await
        .expect_err("stale attempt must be fenced");

    assert_eq!(error.code.to_string(), "job_artifact.stale_attempt");
    let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM job_artifacts WHERE job_id = ?")
        .bind(job.job_id.0.to_string())
        .fetch_one(&store.pool)
        .await
        .expect("count artifacts");
    assert_eq!(count, 0);
}

/// Build a store that also routes transitions into a durable
/// [`SqliteObservabilitySink`] on the SAME migrated pool (the observability
/// tables are created by `apply_all_migrations` in `open_sqlite_pool`).
async fn store_with_observe() -> (
    SqliteUnifiedJobStore,
    Arc<axon_observe::sink::SqliteObservabilitySink>,
) {
    let pool = open_sqlite_pool(":memory:").await.expect("open sqlite");
    seed_source(&pool).await;
    let sink =
        Arc::new(axon_observe::sink::SqliteObservabilitySink::from_migrated_pool(pool.clone()));
    let store = SqliteUnifiedJobStore::with_observe_sink(pool, Arc::clone(&sink));
    (store, sink)
}

#[tokio::test]
async fn status_transitions_land_in_observe_sink_with_monotonic_sequence() {
    let (store, sink) = store_with_observe().await;
    let mut request = create_request();
    request.attempt = 2;
    let job = store.create(request).await.expect("create job");

    // Queued -> Running -> Completed, plus a mid-run progress transition.
    for (status, phase) in [
        (LifecycleStatus::Running, PipelinePhase::Embedding),
        (LifecycleStatus::Running, PipelinePhase::Upserting),
        (LifecycleStatus::Completed, PipelinePhase::Complete),
    ] {
        store
            .update_status(JobStatusUpdate {
                source_id: None,
                job_id: job.job_id,
                status,
                phase,
                stage_id: None,
                counts: None,
                current: None,
                message: Some(format!("{phase:?}")),
                error: None,
            })
            .await
            .expect("status transition");
    }

    // Every transition is durably recorded in axon_observe_events, in strictly
    // increasing per-job sequence order starting at 1.
    let events = sink
        .events_for(job.job_id)
        .await
        .expect("read observe events");
    assert_eq!(events.len(), 3, "one observe event per status transition");
    let sequences: Vec<u64> = events.iter().map(|e| e.sequence).collect();
    assert_eq!(
        sequences,
        vec![1, 2, 3],
        "monotonic per-job sequence from 1"
    );
    assert!(
        sequences.windows(2).all(|w| w[1] > w[0]),
        "sequences strictly increase"
    );
    assert!(
        events.iter().all(|e| e.job_id == job.job_id),
        "all events carry the job id"
    );
    assert_eq!(events[2].status, LifecycleStatus::Completed);
    assert!(events.iter().all(|event| event.attempt == 2));

    // The heartbeat row was upserted for the job too.
    let hb = sink
        .heartbeat_for(job.job_id)
        .await
        .expect("read observe heartbeat");
    assert!(hb.is_some(), "observe heartbeat row exists for the job");
    assert_eq!(hb.expect("heartbeat").attempt, 2);
}

#[tokio::test]
async fn observe_sink_absent_leaves_status_updates_working() {
    // The bare `new` constructor disables the observe supplement; status writes
    // still succeed and nothing is persisted to the observe tables.
    let pool = open_sqlite_pool(":memory:").await.expect("open sqlite");
    seed_source(&pool).await;
    let sink =
        Arc::new(axon_observe::sink::SqliteObservabilitySink::from_migrated_pool(pool.clone()));
    let store = SqliteUnifiedJobStore::new(pool);
    let job = store.create(create_request()).await.expect("create job");

    store
        .update_status(JobStatusUpdate {
            source_id: None,
            job_id: job.job_id,
            status: LifecycleStatus::Running,
            phase: PipelinePhase::Embedding,
            stage_id: None,
            counts: None,
            current: None,
            message: Some("running".to_string()),
            error: None,
        })
        .await
        .expect("status transition without sink");

    let events = sink
        .events_for(job.job_id)
        .await
        .expect("read observe events");
    assert!(events.is_empty(), "no observe events without a wired sink");
}

// ── unified worker loop: wakeup latency + bounded concurrency ──────────────
//
// These exercise `crate::workers::unified::unified_worker_loop*` directly
// (not just the store), proving Task 0's two infra fixes: enqueue wakes the
// worker immediately instead of waiting a full poll interval, and multiple
// claimed jobs run concurrently instead of serially.

async fn unified_test_harness() -> (
    Arc<sqlx::SqlitePool>,
    Arc<tokio::sync::Notify>,
    CancellationToken,
) {
    let pool = open_sqlite_pool(":memory:").await.expect("open sqlite");
    seed_source(&pool).await;
    (
        Arc::new(pool),
        Arc::new(tokio::sync::Notify::new()),
        CancellationToken::new(),
    )
}

/// Observe `store.get(job_id)` until its status is no longer `Queued`.
async fn wait_for_status_change(
    store: &SqliteUnifiedJobStore,
    job_id: JobId,
    timeout: std::time::Duration,
) {
    tokio::time::timeout(timeout, async {
        loop {
            if let Ok(Some(summary)) = store.get(job_id).await
                && summary.status != LifecycleStatus::Queued
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("job should leave Queued after one explicit wakeup");
}

#[tokio::test]
async fn enqueued_job_is_claimed_within_one_wakeup_not_a_full_poll_interval() {
    let (pool, notify, shutdown) = unified_test_harness().await;
    let handle = tokio::spawn(crate::workers::unified::unified_worker_loop(
        Arc::clone(&pool),
        Arc::clone(&notify),
        shutdown.clone(),
        None,
    ));
    let store = SqliteUnifiedJobStore::new((*pool).clone());
    let job = store.create(create_request()).await.unwrap();
    notify.notify_one();
    wait_for_status_change(&store, job.job_id, std::time::Duration::from_secs(1)).await;
    shutdown.cancel();
    let _ = handle.await;
}

/// A fake [`UnifiedJobRunner`] that announces admission and waits for an
/// explicit test-owned release permit.
struct SlowConcurrentRunner {
    entered: Arc<tokio::sync::Semaphore>,
    release: Arc<tokio::sync::Semaphore>,
}

#[async_trait::async_trait]
impl crate::workers::UnifiedJobRunner for SlowConcurrentRunner {
    async fn run(
        &self,
        _claimed: &crate::workers::unified::UnifiedClaimedJob,
        _store: &SqliteUnifiedJobStore,
        _shutdown: &CancellationToken,
    ) -> Result<crate::workers::UnifiedJobOutcome, ApiError> {
        self.entered.add_permits(1);
        self.release
            .acquire()
            .await
            .expect("test release semaphore remains open")
            .forget();
        Ok(crate::workers::UnifiedJobOutcome::completed_without_counts())
    }
}

fn registry_with_slow_concurrent_runner(
    entered: Arc<tokio::sync::Semaphore>,
    release: Arc<tokio::sync::Semaphore>,
) -> Arc<crate::workers::JobRunnerRegistry> {
    let mut registry = crate::workers::JobRunnerRegistry::new();
    registry.register(
        JobKind::Source,
        Arc::new(SlowConcurrentRunner { entered, release }),
    );
    Arc::new(registry)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unified_worker_claims_and_runs_multiple_jobs_concurrently() {
    let (pool, notify, shutdown) = unified_test_harness().await;
    let entered = Arc::new(tokio::sync::Semaphore::new(0));
    let release = Arc::new(tokio::sync::Semaphore::new(0));
    let registry = registry_with_slow_concurrent_runner(Arc::clone(&entered), Arc::clone(&release));
    let handle = tokio::spawn(
        crate::workers::unified::unified_worker_loop_with_concurrency_limits(
            Arc::clone(&pool),
            Arc::clone(&notify),
            shutdown.clone(),
            Some(registry),
            4,
            4,
        ),
    );
    let store = SqliteUnifiedJobStore::new((*pool).clone());
    for i in 0..4 {
        store
            .create(JobCreateRequest {
                idempotency_key: Some(format!("idem-local-{i}")),
                ..create_request()
            })
            .await
            .unwrap();
    }
    notify.notify_one();

    let admitted =
        tokio::time::timeout(std::time::Duration::from_secs(10), entered.acquire_many(2))
            .await
            .expect("at least two jobs should be admitted concurrently")
            .expect("admission semaphore remains open");
    admitted.forget();

    release.add_permits(4);
    shutdown.cancel();
    let _ = handle.await;
}
