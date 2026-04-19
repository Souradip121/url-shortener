use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use sqlx::PgPool;
use std::sync::Arc;

use crate::{
    db,
    models::{ShortenRequest, ShortenResponse},
};

pub async fn shorten_url(
    State(pool): State<Arc<PgPool>>,
    Json(payload): Json<ShortenRequest>,
) -> impl IntoResponse {
    let code = nanoid::nanoid!(6);
    let base = std::env::var("BASE_URL").unwrap_or_else(|_| "http://localhost:3000".into());
    match db::insert_url(&pool, &code, &payload.url).await {
        Ok(_) => {
            let short_url = format!("{}/{}", base, code);
            (StatusCode::OK, Json(ShortenResponse { short_url })).into_response()
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub async fn redirect(
    State(pool): State<Arc<PgPool>>,
    Path(code): Path<String>,
) -> impl IntoResponse {
    match db::get_url(&pool, &code).await {
        Ok(Some(long_url)) => {
            let mut headers = HeaderMap::new();
            headers.insert(header::LOCATION, long_url.parse().unwrap());
            (StatusCode::MOVED_PERMANENTLY, headers).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
