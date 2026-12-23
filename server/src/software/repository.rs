use chrono::{FixedOffset, NaiveDateTime, Utc};
use sqlx::PgConnection;

use super::dto::SoftwareRow;

fn now_local() -> NaiveDateTime {
    let offset = FixedOffset::east_opt(8 * 3600).expect("valid offset");
    Utc::now().with_timezone(&offset).naive_local()
}

const SELECT_SOFTWARE: &str = r#"
    SELECT
        s.id,
        s.software_key,
        s.name,
        s.description,
        s.deploy_path,
        s.deploy_mode,
        s.created_at,
        s.updated_at,
        COALESCE(
            (
                SELECT ARRAY_AGG(ss.server_id ORDER BY ss.server_id)
                FROM software_servers ss
                WHERE ss.software_id = s.id
            ),
            ARRAY[]::INTEGER[]
        ) AS server_ids,
        (
            SELECT COUNT(*)
            FROM software_versions v
            WHERE v.software_id = s.id
        ) AS version_count,
        (
            SELECT v.version
            FROM software_versions v
            WHERE v.software_id = s.id
            ORDER BY v.sort_key DESC, v.id DESC
            LIMIT 1
        ) AS latest_version
    FROM softwares s
"#;

pub async fn list_softwares(conn: &mut PgConnection) -> Result<Vec<SoftwareRow>, sqlx::Error> {
    let query = format!("{SELECT_SOFTWARE} ORDER BY s.id");
    sqlx::query_as::<_, SoftwareRow>(&query)
        .fetch_all(conn)
        .await
}

pub async fn find_software(
    conn: &mut PgConnection,
    id: i32,
) -> Result<Option<SoftwareRow>, sqlx::Error> {
    let query = format!("{SELECT_SOFTWARE} WHERE s.id = $1");
    sqlx::query_as::<_, SoftwareRow>(&query)
        .bind(id)
        .fetch_optional(conn)
        .await
}

pub async fn insert_software(
    conn: &mut PgConnection,
    software_key: &str,
    name: &str,
    description: Option<&str>,
    deploy_path: Option<&str>,
    deploy_mode: &str,
) -> Result<i32, sqlx::Error> {
    let now = now_local();
    let (id,): (i32,) = sqlx::query_as(
        r#"
        INSERT INTO softwares (software_key, name, description, deploy_path, deploy_mode, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, $6)
        RETURNING id
        "#,
    )
    .bind(software_key)
    .bind(name)
    .bind(description)
    .bind(deploy_path)
    .bind(deploy_mode)
    .bind(now)
    .fetch_one(conn)
    .await?;

    Ok(id)
}

pub async fn update_software(
    conn: &mut PgConnection,
    id: i32,
    software_key: Option<&str>,
    name: Option<&str>,
    description: Option<Option<&str>>,
    deploy_path: Option<Option<&str>>,
    deploy_mode: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        r#"
        UPDATE softwares
        SET software_key = COALESCE($1, software_key),
            name = COALESCE($2, name),
            description = CASE WHEN $7 THEN $3 ELSE description END,
            deploy_path = CASE WHEN $8 THEN $4 ELSE deploy_path END,
            deploy_mode = COALESCE($5, deploy_mode),
            updated_at = $6
        WHERE id = $9
        "#,
    )
    .bind(software_key)
    .bind(name)
    .bind(description.flatten())
    .bind(deploy_path.flatten())
    .bind(deploy_mode)
    .bind(now_local())
    .bind(description.is_some())
    .bind(deploy_path.is_some())
    .bind(id)
    .execute(conn)
    .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn replace_software_servers(
    conn: &mut PgConnection,
    software_id: i32,
    server_ids: &[i32],
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM software_servers WHERE software_id = $1")
        .bind(software_id)
        .execute(&mut *conn)
        .await?;

    for server_id in server_ids {
        sqlx::query("INSERT INTO software_servers (software_id, server_id) VALUES ($1, $2)")
            .bind(software_id)
            .bind(server_id)
            .execute(&mut *conn)
            .await?;
    }

    Ok(())
}
