use sqlx::PgPool;

pub async fn insert_url(pool: &PgPool, code: &str, long_url: &str) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO urls (code, long_url) VALUES ($1, $2)",
        code,
        long_url
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_url(pool: &PgPool, code: &str) -> Result<Option<String>, sqlx::Error> {
    let row = sqlx::query!("SELECT long_url FROM urls WHERE code = $1", code)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|r| r.long_url))
}
