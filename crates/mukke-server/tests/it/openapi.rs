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

#[test]
fn openapi_has_no_dangling_refs() {
    let doc = serde_json::to_value(mukke_server::app::openapi()).unwrap();
    let schemas = doc["components"]["schemas"].as_object().unwrap();
    let text = doc.to_string();
    let missing: Vec<&str> = text
        .split("#/components/schemas/")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .filter(|name| !schemas.contains_key(*name))
        .collect();
    assert!(missing.is_empty(), "unregistered schemas: {missing:?}");
}
