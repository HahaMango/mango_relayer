use sqlx::{PgConnection, Row};

use super::dto::ServerRow;

pub async fn list_servers(conn: &mut PgConnection) -> Result<Vec<ServerRow>, sqlx::Error> {
    sqlx::query_as::<_, ServerRow>(
        r#"
        SELECT id, name, host, port, login_user, environment, auth_type
        FROM servers
        ORDER BY id
        "#,
    )
    .fetch_all(conn)
    .await
}

pub async fn find_existing_server_ids(
    conn: &mut PgConnection,
    ids: &[i32],
) -> Result<Vec<i32>, sqlx::Error> {
    let rows = sqlx::query("SELECT id FROM servers WHERE id = ANY($1)")
        .bind(ids)
        .fetch_all(conn)
        .await?;

    rows.into_iter()
        .map(|row| row.try_get::<i32, _>("id"))
        .collect()
}
