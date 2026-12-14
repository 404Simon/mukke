#[test]
fn openapi_json_is_current() {
    let current = serde_json::to_string_pretty(&mukke_server::app::openapi()).unwrap();
    let committed =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../openapi.json"))
            .unwrap_or_default();
    assert!(
        current.trim() == committed.trim(),
        "openapi.json is stale, run `just gen-api`"
    );
}
