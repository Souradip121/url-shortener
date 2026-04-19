use axum::{
    body::Body,
    http::{Request, StatusCode},
    routing::{get, post},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt;
use url_shortener::{db, handlers};

async fn test_app() -> Router {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = PgPool::connect(&database_url)
        .await
        .expect("Failed to connect to test DB");
    let shared_pool = Arc::new(pool);
    Router::new()
        .route("/shorten", post(handlers::shorten_url))
        .route("/:code", get(handlers::redirect))
        .with_state(shared_pool)
}

#[tokio::test]
async fn test_shorten_returns_short_url() {
    let app = test_app().await;
    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/shorten")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"url": "https://example.com"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert!(json["short_url"].as_str().unwrap().contains("/"));
}

#[tokio::test]
async fn test_redirect_unknown_code_returns_404() {
    let app = test_app().await;
    let response = app
        .oneshot(
            Request::builder()
                .uri("/zzzzzz_no_such_code")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_redirect_valid_code_returns_301() {
    dotenvy::dotenv().ok();
    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = PgPool::connect(&database_url)
        .await
        .expect("Failed to connect to test DB");

    let code = "tstcd1";
    db::insert_url(&pool, code, "https://example.com")
        .await
        .unwrap();

    let shared_pool = Arc::new(pool);
    let app = Router::new()
        .route("/shorten", post(handlers::shorten_url))
        .route("/:code", get(handlers::redirect))
        .with_state(shared_pool);

    let response = app
        .oneshot(
            Request::builder()
                .uri(format!("/{}", code))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::MOVED_PERMANENTLY);
    assert_eq!(
        response.headers().get("location").unwrap(),
        "https://example.com"
    );
}
