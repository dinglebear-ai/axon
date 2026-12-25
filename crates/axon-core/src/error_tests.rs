use super::*;
use crate::config::Config;

#[test]
fn vector_dispatch_failure_redacts_qdrant_url_userinfo_and_query() {
    let mut cfg = Config::test_default();
    cfg.qdrant_url = "https://user:secret@example.com:6333/path?token=secret#frag".to_string();

    let err = std::io::Error::other("boom");
    let service_error = ServiceError::vector_dispatch_failure(
        "query_vector_search_dispatch",
        &cfg,
        12,
        json!({"command": "query"}),
        &err,
    );

    let diag = service_error.diagnostics().expect("diagnostics");
    assert_eq!(diag["qdrant_url"], "https://redacted@example.com:6333/path");
    assert!(!diag.to_string().contains("secret"));
}

#[test]
fn error_chain_joins_every_source() {
    #[derive(Debug)]
    struct Outer(std::io::Error);
    impl Display for Outer {
        fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
            f.write_str("error sending request")
        }
    }
    impl StdError for Outer {
        fn source(&self) -> Option<&(dyn StdError + 'static)> {
            Some(&self.0)
        }
    }
    let outer = Outer(std::io::Error::other("connection refused"));
    assert_eq!(
        error_chain(&outer),
        "error sending request: connection refused"
    );
}
