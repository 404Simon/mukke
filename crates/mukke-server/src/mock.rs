use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{MatchedPath, Request};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use serde_json::{Map, Value, json};
use utoipa::openapi::path::{Operation, PathItem};
use utoipa::openapi::schema::{ArrayItems, Object, SchemaType, Type};
use utoipa::openapi::{OpenApi, RefOr, Schema};

use crate::app::{AppState, openapi};

pub fn layer(router: Router<AppState>) -> Router<AppState> {
    let examples = Arc::new(MockExamples::new(&openapi()));
    router.layer(middleware::from_fn(move |req, next| {
        let examples = Arc::clone(&examples);
        async move { mock_response(examples, req, next).await }
    }))
}

struct MockResponse {
    status: u16,
    content_type: String,
    body: Vec<u8>,
}

struct MockExamples {
    routes: HashMap<(String, String), MockResponse>,
}

impl MockExamples {
    fn new(doc: &OpenApi) -> Self {
        let mut routes = HashMap::new();
        for (path, item) in &doc.paths.paths {
            for (method, operation) in operations(item) {
                let Some(operation) = operation else { continue };
                let Some(response) = best_response(doc, &operation.responses) else {
                    continue;
                };
                routes.insert(
                    (method.to_owned(), path.clone()),
                    MockResponse {
                        status: response.0,
                        content_type: response.1,
                        body: response.2,
                    },
                );
            }
        }
        Self { routes }
    }
}

fn operations(item: &PathItem) -> [(&'static str, Option<&Operation>); 8] {
    [
        ("GET", item.get.as_ref()),
        ("PUT", item.put.as_ref()),
        ("POST", item.post.as_ref()),
        ("DELETE", item.delete.as_ref()),
        ("OPTIONS", item.options.as_ref()),
        ("HEAD", item.head.as_ref()),
        ("PATCH", item.patch.as_ref()),
        ("TRACE", item.trace.as_ref()),
    ]
}

fn best_response(
    doc: &OpenApi,
    responses: &utoipa::openapi::response::Responses,
) -> Option<(u16, String, Vec<u8>)> {
    let mut candidates: Vec<(u16, &RefOr<utoipa::openapi::response::Response>)> = responses
        .responses
        .iter()
        .filter_map(|(code, response)| code.parse::<u16>().ok().map(|code| (code, response)))
        .filter(|(code, _)| (200..300).contains(code))
        .collect();
    candidates.sort_by_key(|(code, _)| *code);
    let (status, response) = candidates.into_iter().next()?;
    let response = match response {
        RefOr::Ref(reference) => {
            let name = reference
                .ref_location
                .rsplit('/')
                .next()
                .unwrap_or_default();
            match doc.components.as_ref().and_then(|c| c.responses.get(name)) {
                Some(RefOr::T(response)) => response,
                _ => return Some((status, "application/json".to_owned(), Vec::new())),
            }
        }
        RefOr::T(response) => response,
    };
    let Some((content_type, content)) = response.content.iter().next() else {
        return Some((status, "application/json".to_owned(), Vec::new()));
    };
    let content = match content {
        RefOr::T(content) => content,
        RefOr::Ref(_) => return Some((status, content_type.clone(), Vec::new())),
    };
    if let Some(example) = &content.example {
        return Some((
            status,
            content_type.clone(),
            encode_example(example, content_type),
        ));
    }
    let Some(schema) = &content.schema else {
        return Some((status, content_type.clone(), Vec::new()));
    };
    let value = sample(doc, schema, 0);
    Some((
        status,
        content_type.clone(),
        encode_example(&value, content_type),
    ))
}

fn encode_example(value: &Value, content_type: &str) -> Vec<u8> {
    if content_type.contains("json") {
        serde_json::to_vec(value).unwrap_or_default()
    } else {
        match value {
            Value::String(text) => text.clone().into_bytes(),
            other => other.to_string().into_bytes(),
        }
    }
}

fn sample(doc: &OpenApi, schema: &RefOr<Schema>, depth: u8) -> Value {
    if depth > 16 {
        return Value::Null;
    }
    match schema {
        RefOr::Ref(reference) => {
            let name = reference
                .ref_location
                .rsplit('/')
                .next()
                .unwrap_or_default();
            doc.components
                .as_ref()
                .and_then(|components| components.schemas.get(name))
                .map_or(Value::Null, |schema| sample(doc, schema, depth + 1))
        }
        RefOr::T(schema) => sample_schema(doc, schema, depth),
    }
}

fn sample_schema(doc: &OpenApi, schema: &Schema, depth: u8) -> Value {
    match schema {
        Schema::Array(array) => {
            let item = match &array.items {
                ArrayItems::RefOrSchema(schema) => sample(doc, schema, depth + 1),
                ArrayItems::False => Value::Null,
            };
            if item.is_null() {
                json!([])
            } else {
                json!([item])
            }
        }
        Schema::Object(object) => sample_object(doc, object, depth),
        Schema::OneOf(one_of) => one_of
            .items
            .first()
            .map_or(Value::Null, |schema| sample(doc, schema, depth + 1)),
        Schema::AllOf(all_of) => all_of
            .items
            .first()
            .map_or(Value::Null, |schema| sample(doc, schema, depth + 1)),
        Schema::AnyOf(any_of) => any_of
            .items
            .first()
            .map_or(Value::Null, |schema| sample(doc, schema, depth + 1)),
        _ => Value::Null,
    }
}

fn sample_object(doc: &OpenApi, object: &Object, depth: u8) -> Value {
    if let Some(example) = &object.example {
        return example.clone();
    }
    if let Some(default) = &object.default {
        return default.clone();
    }
    let schema_type = match &object.schema_type {
        SchemaType::Type(t) => Some(t),
        SchemaType::Array(types) => types.iter().find(|t| !matches!(t, Type::Null)),
        SchemaType::AnyValue => None,
    };
    match schema_type {
        Some(Type::Object) => {
            let mut map = Map::new();
            for (key, property) in &object.properties {
                map.insert(key.clone(), sample(doc, property, depth + 1));
            }
            Value::Object(map)
        }
        Some(Type::Array) => json!([]),
        Some(Type::Integer) => object
            .enum_values
            .as_ref()
            .and_then(|values| values.first())
            .cloned()
            .unwrap_or(json!(0)),
        Some(Type::Number) => object
            .enum_values
            .as_ref()
            .and_then(|values| values.first())
            .cloned()
            .unwrap_or(json!(0.0)),
        Some(Type::Boolean) => object
            .enum_values
            .as_ref()
            .and_then(|values| values.first())
            .cloned()
            .unwrap_or(json!(false)),
        Some(Type::String) => object
            .enum_values
            .as_ref()
            .and_then(|values| values.first())
            .cloned()
            .unwrap_or_else(|| json!("string")),
        Some(Type::Null) | None => Value::Null,
    }
}

async fn mock_response(examples: Arc<MockExamples>, request: Request, next: Next) -> Response {
    let key = request.extensions().get::<MatchedPath>().map(|path| {
        (
            request.method().as_str().to_owned(),
            path.as_str().to_owned(),
        )
    });
    let response = next.run(request).await;
    if !matches!(
        response.status(),
        StatusCode::NOT_IMPLEMENTED | StatusCode::UNAUTHORIZED
    ) {
        return response;
    }
    let Some(key) = key else { return response };
    match examples.routes.get(&key) {
        Some(mock) => {
            let status = mock.status;
            let content_type = mock.content_type.clone();
            let body = mock.body.clone();
            Response::builder()
                .status(status)
                .header(header::CONTENT_TYPE, content_type)
                .body(Body::from(body))
                .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
        }
        None => response,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response_sample(path: &str) -> Value {
        let doc = openapi();
        let operation = doc
            .paths
            .paths
            .get(path)
            .and_then(|item| item.get.as_ref())
            .expect("operation");
        let response = operation.responses.responses.get("200").expect("response");
        let RefOr::T(response) = response else {
            panic!("response ref");
        };
        let content = response.content.get("application/json").expect("content");
        let RefOr::T(content) = content else {
            panic!("content ref");
        };
        let schema = content.schema.as_ref().expect("schema");
        sample(&doc, schema, 0)
    }

    #[test]
    fn mock_samples_resolve_nested_unions() {
        let sync = response_sample("/api/v1/sync");
        assert!(sync["changes"][0]["data"].is_object());
        assert!(sync["changes"][0]["id"].is_string());
        let track = response_sample("/api/v1/tracks/{id}");
        assert_eq!(track["title"], "string");
        assert!(track["albumId"].is_string());
    }
}
