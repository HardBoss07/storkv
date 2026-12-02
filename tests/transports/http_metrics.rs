use storkv_proto::WirePutCondition;

use super::http::http_get;
use super::support;

fn metric_value(body: &str, metric: &str) -> Option<f64> {
    body.lines()
        .find_map(|line| line.strip_prefix(metric))
        .and_then(|rest| rest.trim().parse().ok())
}

#[tokio::test]
async fn http_metrics_reports_operations_and_engine_state() {
    let transports = support::spawn_all("transports_http_metrics").await;
    support::crud_roundtrip(&transports.http_uri).await;

    let client = support::connect(&transports.http_uri).await;
    let scope = support::make_scope(&client, "metrics_ops").await;
    client
        .put_if(&scope, b"cond", &WirePutCondition::Absent, b"value", None)
        .await
        .expect("put if over http");
    client
        .delete(&scope, b"cond")
        .await
        .expect("delete over http");

    let _watch = transports.server.db().watch().expect("watch subscription");
    let (status, head, body) = http_get(&transports.http_uri, "/metrics").await;
    assert_eq!(status, 200);
    assert!(head.contains("text/plain"));

    assert!(metric_value(&body, "storkv_requests_total{op=\"get\"} ").unwrap_or(0.0) > 0.0);
    assert!(metric_value(&body, "storkv_requests_total{op=\"put\"} ").unwrap_or(0.0) > 0.0);
    assert!(metric_value(&body, "storkv_requests_total{op=\"put_if\"} ").unwrap_or(0.0) > 0.0);
    assert!(metric_value(&body, "storkv_requests_total{op=\"delete\"} ").unwrap_or(0.0) > 0.0);
    assert!(metric_value(&body, "storkv_requests_total{op=\"scan\"} ").unwrap_or(0.0) > 0.0);
    assert!(metric_value(&body, "storkv_requests_total{op=\"txn\"} ").unwrap_or(0.0) > 0.0);
    assert!(body.contains("storkv_request_duration_seconds_bucket{op=\"get\",le=\"+Inf\"}"));
    assert!(
        metric_value(
            &body,
            "storkv_request_duration_seconds_bucket{op=\"put_if\",le=\"+Inf\"} "
        )
        .unwrap_or(0.0)
            > 0.0
    );
    assert!(
        metric_value(
            &body,
            "storkv_request_duration_seconds_bucket{op=\"delete\",le=\"+Inf\"} "
        )
        .unwrap_or(0.0)
            > 0.0
    );
    assert!(metric_value(&body, "storkv_request_duration_seconds_sum{op=\"put_if\"} ").is_some());
    assert!(
        metric_value(
            &body,
            "storkv_request_duration_seconds_count{op=\"put_if\"} "
        )
        .is_some()
    );
    assert!(metric_value(&body, "storkv_request_duration_seconds_sum{op=\"delete\"} ").is_some());
    assert!(
        metric_value(
            &body,
            "storkv_request_duration_seconds_count{op=\"delete\"} "
        )
        .is_some()
    );
    assert!(metric_value(&body, "storkv_watch_subscribers ").unwrap_or(0.0) >= 1.0);
    assert!(body.contains("storkv_wal_pinned_bytes "));
    assert!(metric_value(&body, "storkv_wal_total_bytes ").unwrap_or(0.0) > 0.0);
    assert!(body.contains("storkv_sst_files{level=\"L0\"} "));
    assert!(body.contains("storkv_sst_bytes{level=\"L6\"} "));
    assert!(body.contains("storkv_compaction_bytes_written_total "));
    assert!(body.contains("storkv_block_cache_hits_total "));
    assert!(body.contains("storkv_block_cache_misses_total "));
}
