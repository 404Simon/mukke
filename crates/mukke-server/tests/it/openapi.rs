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

#[test]
fn openapi_properties_are_camel_case() {
    let doc = serde_json::to_value(mukke_server::app::openapi()).unwrap();
    let mut snake = Vec::new();
    collect_snake(&doc["components"], &mut snake);
    assert!(snake.is_empty(), "snake_case properties: {snake:?}");
}

fn collect_snake(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::Object(props)) = map.get("properties") {
                out.extend(props.keys().filter(|k| k.contains('_')).cloned());
            }
            map.values().for_each(|v| collect_snake(v, out));
        }
        serde_json::Value::Array(items) => items.iter().for_each(|v| collect_snake(v, out)),
        _ => {}
    }
}
