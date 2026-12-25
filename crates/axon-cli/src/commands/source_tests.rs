use super::*;

use crate::commands::wait_progress::ProgressMode;
use axon_api::source::SourceItemKey;

fn warning(message: &str, severity: Severity) -> SourceWarning {
    SourceWarning {
        code: "test.warning".to_string(),
        severity,
        message: message.to_string(),
        source_item_key: Some(SourceItemKey::from("item")),
        retryable: false,
    }
}

#[test]
fn waited_source_uses_progress_but_json_and_quiet_do_not() {
    let mut cfg = Config {
        command: CommandKind::Source,
        wait: true,
        ..Config::default()
    };
    assert_eq!(
        ProgressMode::for_config(&cfg, true),
        ProgressMode::Interactive
    );
    cfg.json_output = true;
    assert_eq!(ProgressMode::for_config(&cfg, true), ProgressMode::Silent);
    cfg.json_output = false;
    cfg.quiet = true;
    assert_eq!(ProgressMode::for_config(&cfg, true), ProgressMode::Silent);
}

#[test]
fn scrape_projection_is_foreground_progress_capable() {
    let cfg = Config {
        command: CommandKind::Scrape,
        ..Config::default()
    };
    assert!(!should_detach(&cfg));
}

#[test]
fn grouped_warnings_collapses_repeats_in_first_seen_order() {
    let warnings = vec![
        warning("requested parser is not registered: web", Severity::Warning),
        warning(
            "pre-chunk redaction pass scrubbed sensitive values before chunking",
            Severity::Warning,
        ),
        warning("requested parser is not registered: web", Severity::Warning),
        warning("one-off", Severity::Warning),
        warning("requested parser is not registered: web", Severity::Warning),
    ];

    assert_eq!(
        grouped_warnings(&warnings),
        vec![
            ("Warning:", "requested parser is not registered: web", 3),
            (
                "Warning:",
                "pre-chunk redaction pass scrubbed sensitive values before chunking",
                1
            ),
            ("Warning:", "one-off", 1),
        ]
    );
}

#[test]
fn grouped_warnings_labels_informational_severities_as_notes() {
    let warnings = vec![
        warning("hint fell back", Severity::Info),
        warning("degraded", Severity::Warning),
        warning("hint fell back", Severity::Info),
        warning("verbose detail", Severity::Debug),
    ];

    assert_eq!(
        grouped_warnings(&warnings),
        vec![
            ("Note:", "hint fell back", 2),
            ("Warning:", "degraded", 1),
            ("Note:", "verbose detail", 1),
        ]
    );
}

#[test]
fn sanitize_terminal_text_strips_control_characters() {
    assert_eq!(
        sanitize_terminal_text("clean \x1b[31mred\x1b[0m\r\nline\t!"),
        "clean [31mred[0mline!"
    );
    assert_eq!(sanitize_terminal_text("untouched"), "untouched");
}

#[test]
fn source_inputs_accept_urls_without_a_positional_source() {
    let cfg = Config {
        urls_csv: Some("https://example.com/one,https://example.com/two".to_string()),
        positional: Vec::new(),
        ..Config::default()
    };

    assert_eq!(
        resolve_source_inputs(&cfg).unwrap(),
        vec![
            "https://example.com/one".to_string(),
            "https://example.com/two".to_string()
        ]
    );
}

#[test]
fn source_inputs_reject_an_empty_source_surface() {
    let cfg = Config {
        positional: Vec::new(),
        urls_csv: None,
        url_glob: Vec::new(),
        ..Config::default()
    };

    assert!(
        resolve_source_inputs(&cfg)
            .unwrap_err()
            .to_string()
            .contains("--urls")
    );
}

#[test]
fn source_request_projects_scheduler_priority() {
    let cfg = Config {
        source_priority: Some("high".to_string()),
        ..Config::default()
    };

    let request = build_source_request(&cfg, "https://example.com".to_string()).unwrap();

    assert_eq!(request.execution.priority, JobPriority::High);
}

#[test]
fn source_request_rejects_unknown_scheduler_priority() {
    let cfg = Config {
        source_priority: Some("urgent-ish".to_string()),
        ..Config::default()
    };

    let error = build_source_request(&cfg, "https://example.com".to_string()).unwrap_err();
    assert!(error.to_string().contains("unknown --priority value"));
}

#[test]
fn source_request_carries_page_and_depth_flags_for_the_worker() {
    let mut cfg = Config {
        command: CommandKind::Source,
        max_pages: 7,
        max_depth: 2,
        ..Config::default()
    };
    let request = build_source_request(&cfg, "https://example.test".to_string()).unwrap();
    assert_eq!(request.limits.max_pages, Some(7));
    assert_eq!(request.limits.max_depth, Some(2));

    // 0 is the parsed form of "flag not given": leave the server default.
    cfg.max_pages = 0;
    let request = build_source_request(&cfg, "https://example.test".to_string()).unwrap();
    assert_eq!(request.limits.max_pages, None);
}
