//! REST handlers for key metadata, conditional writes, and TTL refresh.

use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response as HttpResponse;
use bytes::Bytes as ProtoBytes;
use serde_json::Value;
use storkv_proto::{Request, Response, WirePutCondition};

use super::super::HttpState;
use super::super::json::{decode_base64, json_error, response_payload};
use super::support::{ScopeQuery, key_from, resolve_scope};

pub(crate) async fn key_meta(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path((scope, key)): Path<(String, String)>,
    Query(query): ScopeQuery,
) -> HttpResponse {
    let scope_id = match resolve_scope(&state, &scope) {
        Ok(scope_id) => scope_id,
        Err(response) => return *response,
    };
    let Some(key) = key_from(&key, &query) else {
        return json_error(StatusCode::BAD_REQUEST, "invalid_key", "invalid base64 key");
    };
    response_payload(state.dispatch(Request::KeyMeta { scope_id, key }, &headers))
}

pub(crate) async fn get_and_touch(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path((scope, key)): Path<(String, String)>,
    Query(query): ScopeQuery,
) -> HttpResponse {
    let scope_id = match resolve_scope(&state, &scope) {
        Ok(scope_id) => scope_id,
        Err(response) => return *response,
    };
    let Some(key) = key_from(&key, &query) else {
        return json_error(StatusCode::BAD_REQUEST, "invalid_key", "invalid base64 key");
    };
    let Some(ttl) = positive_ttl(&query) else {
        return json_error(
            StatusCode::BAD_REQUEST,
            "invalid_query",
            "ttl_ms must be a positive integer",
        );
    };
    let value = match state.dispatch(
        Request::Get {
            scope_id,
            key: key.clone(),
        },
        &headers,
    ) {
        Response::Value(value) => value,
        other => return response_payload(other),
    };
    match value {
        Some(value) => {
            let request = Request::PutWithTtl {
                scope_id,
                key,
                val: value.clone(),
                ttl: Duration::from_millis(ttl),
            };
            match state.dispatch(request, &headers) {
                Response::Empty => response_payload(Response::Value(Some(value))),
                other => response_payload(other),
            }
        }
        None => response_payload(Response::Value(None)),
    }
}

pub(crate) async fn put_if(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path((scope, key)): Path<(String, String)>,
    Query(query): ScopeQuery,
    body: Bytes,
) -> HttpResponse {
    let scope_id = match resolve_scope(&state, &scope) {
        Ok(scope_id) => scope_id,
        Err(response) => return *response,
    };
    let Some(key) = key_from(&key, &query) else {
        return json_error(StatusCode::BAD_REQUEST, "invalid_key", "invalid base64 key");
    };
    let parsed = match serde_json::from_slice::<Value>(&body) {
        Ok(parsed) => parsed,
        Err(_) => {
            return json_error(StatusCode::BAD_REQUEST, "invalid_body", "invalid JSON body");
        }
    };
    let Some(value) = parsed
        .get("value_b64")
        .and_then(Value::as_str)
        .and_then(decode_base64)
    else {
        return json_error(
            StatusCode::BAD_REQUEST,
            "invalid_body",
            "missing or invalid value_b64",
        );
    };
    let condition = match condition_from(&parsed) {
        Ok(condition) => condition,
        Err(message) => return json_error(StatusCode::BAD_REQUEST, "invalid_body", message),
    };
    let ttl = match parsed.get("ttl_ms") {
        None | Some(Value::Null) => None,
        Some(raw) => match raw.as_u64() {
            Some(ttl) if ttl > 0 => Some(Duration::from_millis(ttl)),
            _ => {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_body",
                    "ttl_ms must be a positive integer",
                );
            }
        },
    };
    response_payload(state.dispatch(
        Request::PutIf {
            scope_id,
            key,
            condition,
            val: ProtoBytes::from(value),
            ttl,
        },
        &headers,
    ))
}

fn condition_from(parsed: &Value) -> Result<WirePutCondition, &'static str> {
    let condition = parsed.get("condition").unwrap_or(&Value::Null);
    match condition.get("kind").and_then(Value::as_str) {
        Some("absent") => Ok(WirePutCondition::Absent),
        Some("present") => Ok(WirePutCondition::Present),
        Some("expected_seq") => condition
            .get("seq")
            .and_then(Value::as_u64)
            .map(WirePutCondition::ExpectedSeq)
            .ok_or("missing or invalid condition.seq"),
        Some("expected_value") => condition
            .get("value_b64")
            .and_then(Value::as_str)
            .and_then(decode_base64)
            .map(|value| WirePutCondition::ExpectedValue(ProtoBytes::from(value)))
            .ok_or("missing or invalid condition.value_b64"),
        _ => Err("missing or unrecognized condition.kind"),
    }
}

fn positive_ttl(query: &std::collections::HashMap<String, String>) -> Option<u64> {
    match query.get("ttl_ms") {
        Some(raw) => raw.parse::<u64>().ok().filter(|ttl| *ttl > 0),
        None => None,
    }
}
