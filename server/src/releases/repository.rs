use chrono::{FixedOffset, NaiveDateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::dto::{BatchSummaryRow, NewRelease, ReleaseRow, RowSnapshot};

pub fn now_local() -> NaiveDateTime {
    let offset = FixedOffset::east_opt(8 * 3600).expect("valid offset");
    Utc::now().with_timezone(&offset).naive_local()
}

const SELECT_RELEASE: &str = r#"
    SELECT
        id,
        batch_id,
        software_id,
        version_id,
        server_id,
        trigger,
        status,
        software_name,
        deploy_path,
        server_name,
        host,
        port,
        login_user,
        current_step,
        uploaded_bytes,
        total_bytes,
        completed_files,
        total_files,
        error_message,
        log_tail,
        created_at,
        started_at,
        finished_at
    FROM release_records
"#;

pub async fn insert_pending(conn: &mut PgConnection, record: &NewRelease<'_>) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        r#"
        INSERT INTO release_records (
            batch_id, software_id, version_id, server_id, trigger, status,
            software_name, deploy_path, server_name, host, port, login_user,
            uploaded_bytes, total_bytes, completed_files, total_files, created_at
        )
        VALUES ($1, $2, $3, $4, $5, 'pending', $6, $7, $8, $9, $10, $11, 0, 0, 0, 0, $12)
        ON CONFLICT (software_id, server_id) WHERE status IN ('pending', 'running') DO NOTHING
        "#,
    )
    .bind(record.batch_id)
    .bind(record.software_id)
    .bind(record.version_id)
    .bind(record.server_id)
    .bind(record.trigger)
    .bind(record.software_name)
    .bind(record.deploy_path)
    .bind(record.server_name)
    .bind(record.host)
    .bind(record.port)
    .bind(record.login_user)
    .bind(record.created_at)
    .execute(conn)
    .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn insert_failed(
    conn: &mut PgConnection,
    record: &NewRelease<'_>,
    message: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO release_records (
            batch_id, software_id, version_id, server_id, trigger, status,
            software_name, deploy_path, server_name, host, port, login_user,
            uploaded_bytes, total_bytes, completed_files, total_files,
            current_step, error_message, created_at, finished_at
        )
        VALUES ($1, $2, $3, $4, $5, 'failed', $6, $7, $8, $9, $10, $11, 0, 0, 0, 0, 'failed', $12, $13, $13)
        "#,
    )
    .bind(record.batch_id)
    .bind(record.software_id)
    .bind(record.version_id)
    .bind(record.server_id)
    .bind(record.trigger)
    .bind(record.software_name)
    .bind(record.deploy_path)
    .bind(record.server_name)
    .bind(record.host)
    .bind(record.port)
    .bind(record.login_user)
    .bind(message)
    .bind(record.created_at)
    .execute(conn)
    .await?;

    Ok(())
}

pub async fn list_pending(conn: &mut PgConnection, batch_id: Uuid) -> Result<Vec<ReleaseRow>, sqlx::Error> {
    let query = format!("{SELECT_RELEASE} WHERE batch_id = $1 AND status = 'pending' ORDER BY id");
    sqlx::query_as::<_, ReleaseRow>(&query)
        .bind(batch_id)
        .fetch_all(conn)
        .await
}

pub async fn batch_rows(conn: &mut PgConnection, batch_id: Uuid) -> Result<Vec<ReleaseRow>, sqlx::Error> {
    let query = format!("{SELECT_RELEASE} WHERE batch_id = $1 ORDER BY id");
    sqlx::query_as::<_, ReleaseRow>(&query)
        .bind(batch_id)
        .fetch_all(conn)
        .await
}

pub async fn mark_batch_running(pool: &PgPool, batch_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE release_records SET status = 'running', started_at = $2 WHERE batch_id = $1 AND status = 'pending'",
    )
    .bind(batch_id)
    .bind(now_local())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn fail_unfinished(pool: &PgPool, batch_id: Uuid, message: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE release_records
        SET status = 'failed', current_step = 'failed', error_message = $2, finished_at = $3
        WHERE batch_id = $1 AND status IN ('pending', 'running')
        "#,
    )
    .bind(batch_id)
    .bind(message)
    .bind(now_local())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn mark_interrupted(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        r#"
        UPDATE release_records
        SET status = 'failed', current_step = 'failed', error_message = '服务重启，发布中断', finished_at = $1
        WHERE status IN ('pending', 'running')
        "#,
    )
    .bind(now_local())
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub async fn save_progress(pool: &PgPool, id: i32, snapshot: &RowSnapshot<'_>) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE release_records
        SET current_step = $2, uploaded_bytes = $3, total_bytes = $4,
            completed_files = $5, total_files = $6, log_tail = $7
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(snapshot.step)
    .bind(snapshot.uploaded_bytes)
    .bind(snapshot.total_bytes)
    .bind(snapshot.completed_files)
    .bind(snapshot.total_files)
    .bind(snapshot.log_tail)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn finish_row(
    pool: &PgPool,
    id: i32,
    success: bool,
    error: Option<&str>,
    snapshot: &RowSnapshot<'_>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE release_records
        SET status = $2, current_step = $3, uploaded_bytes = $4, total_bytes = $5,
            completed_files = $6, total_files = $7, log_tail = $8,
            error_message = $9, finished_at = $10
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(if success { "success" } else { "failed" })
    .bind(snapshot.step)
    .bind(snapshot.uploaded_bytes)
    .bind(snapshot.total_bytes)
    .bind(snapshot.completed_files)
    .bind(snapshot.total_files)
    .bind(snapshot.log_tail)
    .bind(error)
    .bind(now_local())
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn has_release_records(conn: &mut PgConnection, version_id: i32) -> Result<bool, sqlx::Error> {
    let (exists,): (bool,) =
        sqlx::query_as("SELECT EXISTS (SELECT 1 FROM release_records WHERE version_id = $1)")
            .bind(version_id)
            .fetch_one(conn)
            .await?;
    Ok(exists)
}

pub async fn list_batches(
    conn: &mut PgConnection,
    software_id: Option<i32>,
    version_id: Option<i32>,
) -> Result<Vec<BatchSummaryRow>, sqlx::Error> {
    sqlx::query_as::<_, BatchSummaryRow>(
        r#"
        SELECT
            r.batch_id,
            MIN(r.software_id) AS software_id,
            MIN(r.software_name) AS software_name,
            r.version_id,
            v.version,
            MIN(r.trigger) AS trigger,
            MIN(r.created_at) AS created_at,
            COUNT(*) AS total,
            COUNT(*) FILTER (WHERE r.status = 'success') AS success_count,
            COUNT(*) FILTER (WHERE r.status = 'failed') AS failed_count,
            COUNT(*) FILTER (WHERE r.status IN ('pending', 'running')) AS active_count,
            ARRAY_AGG(r.server_name ORDER BY r.id) AS server_names,
            COALESCE(
                ARRAY_AGG(r.error_message ORDER BY r.id) FILTER (WHERE r.status = 'failed' AND r.error_message IS NOT NULL),
                ARRAY[]::TEXT[]
            ) AS error_messages
        FROM release_records r
        JOIN software_versions v ON v.id = r.version_id
        WHERE ($1::INTEGER IS NULL OR r.software_id = $1)
          AND ($2::INTEGER IS NULL OR r.version_id = $2)
        GROUP BY r.batch_id, r.version_id, v.version
        ORDER BY MIN(r.created_at) DESC, r.batch_id
        "#,
    )
    .bind(software_id)
    .bind(version_id)
    .fetch_all(conn)
    .await
}
