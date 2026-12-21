use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::json;
use tower::ServiceExt;

use crate::support::{Stub, app, body_json};

#[tokio::test]
async fn health_returns_expected_json() {
    let stub = Stub::ok("unused");
    let app = app(&stub);
    let request = Request::builder()
        .method(Method::GET)
        .uri("/health")
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    let body = body_json(response).await;
    assert_eq!(
        body,
        json!({
            "status": "ok",
            "model": "tinyasr-en-ru-uk",
            "languages": ["en", "ru", "uk"]
        })
    );
}

#[tokio::test]
async fn models_returns_expected_json() {
    let stub = Stub::ok("unused");
    let app = app(&stub);
    let request = Request::builder()
        .method(Method::GET)
        .uri("/v1/models")
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    let body = body_json(response).await;
    assert_eq!(
        body,
        json!({
            "object": "list",
            "data": [{
                "id": "tinyasr-en-ru-uk",
                "object": "model",
                "owned_by": "tinyasr"
            }]
        })
    );
}
