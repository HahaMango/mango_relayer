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
    let query = format!(
        "SELECT {SELECT_VERSION_COLUMNS} FROM software_versions WHERE software_id = $1 ORDER BY sort_key DESC, id DESC"
    );
    sqlx::query_as::<_, SoftwareVersionRow>(&query)
        .bind(software_id)
        .fetch_all(conn)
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
