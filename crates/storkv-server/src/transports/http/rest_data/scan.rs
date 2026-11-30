//! REST handlers for range and prefix scans.

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response as HttpResponse;
use bytes::Bytes as ProtoBytes;
use serde_json::Value;
use storkv_proto::Request;

use super::super::HttpState;
use super::super::json::{decode_base64, json_error, response_payload};
use super::support::{ScopeQuery, field_bytes, resolve_scope};

/// Read `limit`, `reverse`, and `keys_only` from a query string.
///
/// # Errors
///
/// Returns a 400 response when `limit` is not a positive integer.
fn scan_controls(
    query: &std::collections::HashMap<String, String>,
) -> Result<ScanControls, Box<HttpResponse>> {
    let limit = match query.get("limit") {
        None => None,
        Some(raw) => match raw.parse::<u32>() {
            Ok(limit) if limit > 0 => Some(limit),
            _ => {
                return Err(Box::new(json_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_query",
                    "limit must be a positive integer",
                )));
            }
        },
    };
    Ok(ScanControls {
        limit,
        reverse: query
            .get("reverse")
            .is_some_and(|raw| raw == "true" || raw == "1"),
        keys_only: query
            .get("keys_only")
            .is_some_and(|raw| raw == "true" || raw == "1"),
    })
}

struct ScanControls {
    limit: Option<u32>,
    reverse: bool,
    keys_only: bool,
}

pub(crate) async fn delete_range(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(scope): Path<String>,
    body: Bytes,
) -> HttpResponse {
    let scope_id = match resolve_scope(&state, &scope) {
        Ok(scope_id) => scope_id,
        Err(response) => return *response,
    };
    let parsed = match serde_json::from_slice::<Value>(&body) {
        Ok(parsed) => parsed,
        Err(_) => {
            return json_error(StatusCode::BAD_REQUEST, "invalid_body", "invalid JSON body");
        }
    };
    let Some(start_key) = field_bytes(&parsed, "start_b64") else {
        return json_error(StatusCode::BAD_REQUEST, "invalid_body", "missing start_b64");
    };
    let Some(end_key) = field_bytes(&parsed, "end_b64") else {
        return json_error(StatusCode::BAD_REQUEST, "invalid_body", "missing end_b64");
    };
    response_payload(state.dispatch(
        Request::DeleteRange {
            scope_id,
            start_key,
            end_key,
        },
        &headers,
    ))
}

/// Decode one base64 query parameter.
///
/// # Errors
///
/// Returns a 400 response when the value is not valid base64.
fn decode_param(
    query: &std::collections::HashMap<String, String>,
    name: &str,
) -> Result<Option<ProtoBytes>, Box<HttpResponse>> {
    match query.get(name) {
        None => Ok(None),
        Some(raw) => match decode_base64(raw) {
            Some(bytes) => Ok(Some(ProtoBytes::from(bytes))),
            None => Err(Box::new(json_error(
                StatusCode::BAD_REQUEST,
                "invalid_query",
                &format!("invalid base64 in {name}"),
            ))),
        },
    }
}

pub(crate) async fn scan(
    State(state): State<HttpState>,
    headers: HeaderMap,
    Path(scope): Path<String>,
    Query(query): ScopeQuery,
) -> HttpResponse {
    let scope_id = match resolve_scope(&state, &scope) {
        Ok(scope_id) => scope_id,
        Err(response) => return *response,
    };
    let controls = match scan_controls(&query) {
        Ok(controls) => controls,
        Err(response) => return *response,
    };
    if query.contains_key("prefix_b64") {
        let prefix = match decode_param(&query, "prefix_b64") {
            Ok(Some(prefix)) => prefix,
            Ok(None) => ProtoBytes::new(),
            Err(response) => return *response,
        };
        return response_payload(state.dispatch(
            Request::ScanPrefix {
                scope_id,
                prefix,
                limit: controls.limit,
                reverse: controls.reverse,
                keys_only: controls.keys_only,
            },
            &headers,
        ));
    }
    if let Some(prefix) = query.get("prefix").filter(|prefix| !prefix.is_empty()) {
        return response_payload(state.dispatch(
            Request::ScanPrefix {
                scope_id,
                prefix: ProtoBytes::from(prefix.as_bytes().to_vec()),
                limit: controls.limit,
                reverse: controls.reverse,
                keys_only: controls.keys_only,
            },
            &headers,
        ));
    }
    let start_key = match decode_param(&query, "start_b64") {
        Ok(Some(start)) => Some(start),
        Ok(None) => query
            .get("start")
            .filter(|raw| !raw.is_empty())
            .map(|raw| ProtoBytes::from(raw.as_bytes().to_vec())),
        Err(response) => return *response,
    };
    let end_key = match decode_param(&query, "end_b64") {
        Ok(Some(end)) => Some(end),
        Ok(None) => query
            .get("end")
            .filter(|raw| !raw.is_empty())
            .map(|raw| ProtoBytes::from(raw.as_bytes().to_vec())),
        Err(response) => return *response,
    };
    response_payload(state.dispatch(
        Request::Scan {
            scope_id,
            start_key,
            end_key,
            limit: controls.limit,
            reverse: controls.reverse,
            keys_only: controls.keys_only,
        },
        &headers,
    ))
}
