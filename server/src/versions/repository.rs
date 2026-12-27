use chrono::{FixedOffset, NaiveDateTime, Utc};
use sqlx::PgConnection;

use super::dto::{NewVersion, SoftwareVersionRow};

pub fn now_local() -> NaiveDateTime {
    let offset = FixedOffset::east_opt(8 * 3600).expect("valid offset");
    Utc::now().with_timezone(&offset).naive_local()
}

const SELECT_VERSION_COLUMNS: &str = r#"
    id,
    software_id,
    version,
    sort_key,
    notes,
    artifact_storage,
    artifact_key,
    artifact_name,
    artifact_size,
    artifact_sha256,
    artifact_ext,
    artifact_type,
    post_script,
    created_at,
    updated_at
"#;

pub async fn list_versions(
    conn: &mut PgConnection,
    software_id: i32,
) -> Result<Vec<SoftwareVersionRow>, sqlx::Error> {
    sqlx::query_as::<_, SoftwareVersionRow>(
        r#"
        SELECT
            v.id,
            v.software_id,
            v.version,
            v.sort_key,
            v.notes,
            v.artifact_storage,
            v.artifact_key,
            v.artifact_name,
            v.artifact_size,
            v.artifact_sha256,
            v.artifact_ext,
            v.artifact_type,
            v.post_script,
            v.created_at,
            v.updated_at,
            latest.batch_id AS latest_release_batch_id,
            latest.status AS latest_release_status,
            latest.created_at AS latest_release_created_at
        FROM software_versions v
        LEFT JOIN LATERAL (
            SELECT
                r.batch_id,
                CASE
                    WHEN COUNT(*) FILTER (WHERE r.status IN ('pending', 'running')) > 0 THEN 'running'
                    WHEN COUNT(*) FILTER (WHERE r.status = 'success') = COUNT(*) THEN 'success'
                    WHEN COUNT(*) FILTER (WHERE r.status = 'failed') = COUNT(*) THEN 'failed'
                    ELSE 'partial'
                END AS status,
                MIN(r.created_at) AS created_at
            FROM release_records r
            WHERE r.version_id = v.id
            GROUP BY r.batch_id
            ORDER BY MIN(r.created_at) DESC, r.batch_id DESC
            LIMIT 1
        ) latest ON TRUE
        WHERE v.software_id = $1
        ORDER BY v.sort_key DESC, v.id DESC
        "#,
    )
    .bind(software_id)
    .fetch_all(conn)
    .await
}

pub async fn find_latest_version_script(
    conn: &mut PgConnection,
    software_id: i32,
) -> Result<Option<(String, Option<String>)>, sqlx::Error> {
    sqlx::query_as::<_, (String, Option<String>)>(
        r#"
        SELECT version, post_script
        FROM software_versions
        WHERE software_id = $1
        ORDER BY sort_key DESC, id DESC
        LIMIT 1
        "#,
    )
    .bind(software_id)
    .fetch_optional(conn)
    .await
}

pub async fn find_version(
    conn: &mut PgConnection,
    software_id: i32,
    version_id: i32,
) -> Result<Option<SoftwareVersionRow>, sqlx::Error> {
    let query = format!(
        "SELECT {SELECT_VERSION_COLUMNS} FROM software_versions WHERE software_id = $1 AND id = $2"
    );
    sqlx::query_as::<_, SoftwareVersionRow>(&query)
        .bind(software_id)
        .bind(version_id)
        .fetch_optional(conn)
        .await
}

pub async fn find_version_by_id(
    conn: &mut PgConnection,
    version_id: i32,
) -> Result<Option<SoftwareVersionRow>, sqlx::Error> {
    let query = format!("SELECT {SELECT_VERSION_COLUMNS} FROM software_versions WHERE id = $1");
    sqlx::query_as::<_, SoftwareVersionRow>(&query)
        .bind(version_id)
        .fetch_optional(conn)
        .await
}

pub async fn insert_version(
    conn: &mut PgConnection,
    software_id: i32,
    input: &NewVersion,
    now: NaiveDateTime,
) -> Result<SoftwareVersionRow, sqlx::Error> {
    let query = format!(
        r#"
        INSERT INTO software_versions (
            software_id,
            version,
            sort_key,
            notes,
            artifact_storage,
            artifact_key,
            artifact_name,
            artifact_size,
            artifact_sha256,
            artifact_ext,
            artifact_type,
            post_script,
            created_at,
            updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $13)
        RETURNING {SELECT_VERSION_COLUMNS}
        "#
    );

    sqlx::query_as::<_, SoftwareVersionRow>(&query)
        .bind(software_id)
        .bind(&input.version)
        .bind(input.sort_key)
        .bind(&input.notes)
        .bind(&input.artifact_storage)
        .bind(&input.artifact_key)
        .bind(&input.artifact_name)
        .bind(input.artifact_size)
        .bind(&input.artifact_sha256)
        .bind(&input.artifact_ext)
        .bind(&input.artifact_type)
        .bind(&input.post_script)
        .bind(now)
        .fetch_one(conn)
        .await
}

pub async fn delete_version(
    conn: &mut PgConnection,
    software_id: i32,
    version_id: i32,
) -> Result<Option<SoftwareVersionRow>, sqlx::Error> {
    let query = format!(
        r#"
        DELETE FROM software_versions
        WHERE software_id = $1 AND id = $2
        RETURNING {SELECT_VERSION_COLUMNS}
        "#
    );
    sqlx::query_as::<_, SoftwareVersionRow>(&query)
        .bind(software_id)
        .bind(version_id)
        .fetch_optional(conn)
        .await
}
