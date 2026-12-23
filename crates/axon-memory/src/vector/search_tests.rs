use super::*;

#[test]
fn logical_memory_filters_match_published_payload_keys() {
    let mut filters = MetadataMap::new();
    for (key, value) in [
        ("project", "harbor"),
        ("repo", "harbor/notes"),
        ("file", "dock.md"),
        ("status", "active"),
        ("scope", "dock.md"),
        ("memory_type", "fact"),
    ] {
        filters.insert(key.to_string(), json!(value));
    }

    let payload = vector_payload_filters(&filters);
    assert_eq!(
        serde_json::to_value(payload).unwrap(),
        json!({
            "memory_project": "harbor",
            "memory_repo": "harbor/notes",
            "memory_file": "dock.md",
            "memory_status": "active",
            "memory_scope_value": "dock.md",
            "memory_type": "fact"
        })
    );
}
