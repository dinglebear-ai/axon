use super::*;
use axon_api::QueryResult;

#[test]
fn projection_cli_batch_renderer_outputs_tagged_outcomes() {
    let result = BatchResult::<QueryResult> {
        batch_id: BatchId::new(uuid::Uuid::new_v4()),
        status: BatchStatus::Completed,
        items: vec![BatchItem {
            index: 0,
            input: Some("needle".to_string()),
            outcome: BatchOutcome::Completed(QueryResult {
                results: vec![],
                warnings: Vec::new(),
            }),
        }],
        summary: BatchSummary {
            total: 1,
            completed: 1,
            queued: 0,
            failed: 0,
            canceled: 0,
        },
    };
    let json = serde_json::to_value(result).unwrap();
    assert_eq!(json["items"][0]["outcome"]["status"], "completed");
}

#[test]
fn projection_output_is_atomic_and_never_clobbers() {
    let directory = std::env::temp_dir().join(format!("axon-projection-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&directory).unwrap();
    let output = directory.join("result.json");
    write_atomic_no_clobber(&output, b"first").unwrap();
    assert_eq!(fs::read(&output).unwrap(), b"first");
    assert!(write_atomic_no_clobber(&output, b"second").is_err());
    assert_eq!(fs::read(&output).unwrap(), b"first");
    fs::remove_file(output).unwrap();
    fs::remove_dir(directory).unwrap();
}

#[test]
fn scrape_config_uses_shared_projection_and_preserves_legacy_flags() {
    let cfg = Config {
        command: CommandKind::Scrape,
        positional: vec!["https://example.test/page".to_string()],
        collection: "docs".to_string(),
        embed: false,
        scrape_inline: true,
        ..Config::default()
    };

    let requests = scrape_requests_from_config(&cfg).unwrap();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.scope, Some(SourceScope::Page));
    assert_eq!(request.limits.max_pages, Some(1));
    assert_eq!(request.limits.max_items, Some(1));
    assert_eq!(request.collection.as_deref(), Some("docs"));
    assert!(!request.embed);
    assert_eq!(request.output.response_mode, ResponseMode::Inline);
    assert_eq!(request.execution.mode, ExecutionMode::Foreground);
    assert!(!request.execution.detached);
}

#[test]
fn projection_output_policy_rejects_ambiguous_or_unsafe_batch_paths() {
    let mut cfg = Config {
        output_path: Some("combined.json".into()),
        ..Config::default()
    };
    assert!(validate_output_policy(&cfg, 2).is_err());

    cfg.output_path = None;
    for template in ["fixed.json", "../{index}.json", "{unknown}.json"] {
        cfg.projection_output_template = Some(template.to_string());
        assert!(validate_output_policy(&cfg, 2).is_err(), "{template}");
    }
    cfg.projection_output_template = Some("item-{index}-{input_hash}.json".to_string());
    assert!(validate_output_policy(&cfg, 2).is_ok());
}

#[test]
fn projection_batch_directory_writes_one_no_clobber_file_per_item() {
    let directory = std::env::temp_dir().join(format!("axon-projection-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&directory).unwrap();
    let items = vec![BatchItem {
        index: 7,
        input: Some("secret-source".to_string()),
        outcome: BatchOutcome::Completed(QueryResult {
            results: vec![],
            warnings: Vec::new(),
        }),
    }];

    write_batch_directory(&directory, Some("item-{index}.json"), &items).unwrap();
    let output = directory.join("item-7.json");
    assert!(output.is_file());
    assert!(write_batch_directory(&directory, Some("item-{index}.json"), &items).is_err());

    fs::remove_file(output).unwrap();
    fs::remove_dir(directory).unwrap();
}

#[test]
fn scrape_request_file_preserves_canonical_options() {
    let directory = std::env::temp_dir().join(format!("axon-projection-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&directory).unwrap();
    let path = directory.join("request.json");
    let request = ScrapeRequest {
        inputs: vec![SourceProjectionInput {
            input: "https://example.test/page".to_string(),
            idempotency_key: None,
        }],
        options: ScrapeOptions {
            collection: Some("from-file".to_string()),
            execution: ExecutionPolicy {
                mode: ExecutionMode::Background,
                detached: true,
                ..ExecutionPolicy::default()
            },
            ..ScrapeOptions::default()
        },
    };
    fs::write(&path, serde_json::to_vec(&request).unwrap()).unwrap();
    let cfg = Config {
        command: CommandKind::Scrape,
        projection_request_file: Some(path.clone()),
        ..Config::default()
    };

    let requests = scrape_requests_from_config(&cfg).unwrap();
    assert_eq!(requests[0].collection.as_deref(), Some("from-file"));
    assert_eq!(requests[0].execution.mode, ExecutionMode::Background);
    assert!(requests[0].execution.detached);

    fs::remove_file(path).unwrap();
    fs::remove_dir(directory).unwrap();
}

#[test]
fn crawl_flags_reach_the_request_but_never_override_a_request_file() {
    let mut cfg = Config {
        command: CommandKind::Crawl,
        positional: vec!["https://example.test".to_string()],
        max_pages: 7,
        max_depth: 2,
        ..Config::default()
    };
    let requests = crawl_requests_from_config(&cfg).unwrap();
    assert_eq!(requests[0].limits.max_pages, Some(7));
    assert_eq!(requests[0].limits.max_depth, Some(2));

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("crawl.json");
    fs::write(
        &path,
        r#"{"inputs":[{"input":"https://example.test"}],"options":{"limits":{"max_pages":3}}}"#,
    )
    .unwrap();
    cfg.positional.clear();
    cfg.projection_request_file = Some(path);
    let requests = crawl_requests_from_config(&cfg).unwrap();
    assert_eq!(requests[0].limits.max_pages, Some(3));
    assert_eq!(requests[0].limits.max_depth, None);
}
