use chrono::{FixedOffset, NaiveDateTime, Utc};
use sqlx::{PgConnection, Row};

use super::{credential::SealedCredential, dto::{ServerFields, ServerRow}};

pub fn now_local() -> NaiveDateTime {
    let offset = FixedOffset::east_opt(8 * 3600).expect("valid offset");
    Utc::now().with_timezone(&offset).naive_local()
}

pub struct CredentialMaterial {
    pub auth_type: String,
    pub sealed: Option<SealedCredential>,
    pub host_key_fingerprint: Option<String>,
}

const SELECT_SERVER: &str = r#"
    SELECT
        id,
        name,
        host,
        port,
        login_user,
        environment,
        auth_type,
        credential_ciphertext IS NOT NULL AS has_credential,
        credential_updated_at,
        host_key_fingerprint,
        created_at,
        updated_at
    FROM servers
"#;

pub async fn find_credential_material(
    conn: &mut PgConnection,
    id: i32,
) -> Result<Option<CredentialMaterial>, sqlx::Error> {
    let Some(row) = sqlx::query(
        "SELECT auth_type, credential_ciphertext, credential_nonce, credential_key_version, host_key_fingerprint FROM servers WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(conn)
    .await?
    else {
        return Ok(None);
    };

    let ciphertext: Option<Vec<u8>> = row.try_get("credential_ciphertext")?;
    let nonce: Option<Vec<u8>> = row.try_get("credential_nonce")?;
    let key_version: Option<i16> = row.try_get("credential_key_version")?;
    let sealed = match (ciphertext, nonce, key_version) {
        (Some(ciphertext), Some(nonce), Some(key_version)) => Some(SealedCredential {
            ciphertext,
            nonce,
            key_version,
        }),
        _ => None,
    };

    Ok(Some(CredentialMaterial {
        auth_type: row.try_get("auth_type")?,
        sealed,
        host_key_fingerprint: row.try_get("host_key_fingerprint")?,
    }))
}

pub async fn store_host_key_if_empty(
    conn: &mut PgConnection,
    id: i32,
    fingerprint: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE servers SET host_key_fingerprint = $1 WHERE id = $2 AND host_key_fingerprint IS NULL")
        .bind(fingerprint)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn clear_host_key(conn: &mut PgConnection, id: i32) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("UPDATE servers SET host_key_fingerprint = NULL WHERE id = $1")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn list_servers(conn: &mut PgConnection) -> Result<Vec<ServerRow>, sqlx::Error> {
    let query = format!("{SELECT_SERVER} ORDER BY id");
    sqlx::query_as::<_, ServerRow>(&query).fetch_all(conn).await
}

pub async fn find_server(conn: &mut PgConnection, id: i32) -> Result<Option<ServerRow>, sqlx::Error> {
    let query = format!("{SELECT_SERVER} WHERE id = $1");
    sqlx::query_as::<_, ServerRow>(&query)
        .bind(id)
        .fetch_optional(conn)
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

pub async fn insert_server(
    conn: &mut PgConnection,
    fields: &ServerFields,
    now: NaiveDateTime,
) -> Result<i32, sqlx::Error> {
    let (id,): (i32,) = sqlx::query_as(
        r#"
        INSERT INTO servers (name, host, port, login_user, environment, auth_type, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $7)
        RETURNING id
        "#,
    )
    .bind(&fields.name)
    .bind(&fields.host)
    .bind(fields.port)
    .bind(&fields.login_user)
    .bind(&fields.environment)
    .bind(&fields.auth_type)
    .bind(now)
    .fetch_one(conn)
    .await?;

    Ok(id)
}

pub async fn update_server_metadata(
    conn: &mut PgConnection,
    id: i32,
    fields: &ServerFields,
    now: NaiveDateTime,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        r#"
        UPDATE servers
        SET name = $1,
            host = $2,
            port = $3,
            login_user = $4,
            environment = $5,
            auth_type = $6,
            updated_at = $7
        WHERE id = $8
        "#,
    )
    .bind(&fields.name)
    .bind(&fields.host)
    .bind(fields.port)
    .bind(&fields.login_user)
    .bind(&fields.environment)
    .bind(&fields.auth_type)
    .bind(now)
    .bind(id)
    .execute(conn)
    .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn update_server_credential(
    conn: &mut PgConnection,
    id: i32,
    sealed: &SealedCredential,
    now: NaiveDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE servers
        SET credential_ciphertext = $1,
            credential_nonce = $2,
            credential_key_version = $3,
            credential_updated_at = $4
        WHERE id = $5
        "#,
    )
    .bind(&sealed.ciphertext)
    .bind(&sealed.nonce)
    .bind(sealed.key_version)
    .bind(now)
    .bind(id)
    .execute(conn)
    .await?;

    Ok(())
}

pub async fn delete_server(conn: &mut PgConnection, id: i32) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM servers WHERE id = $1")
        .bind(id)
        .execute(conn)
        .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn is_referenced_by_software(conn: &mut PgConnection, id: i32) -> Result<bool, sqlx::Error> {
    let (exists,): (bool,) =
        sqlx::query_as("SELECT EXISTS (SELECT 1 FROM software_servers WHERE server_id = $1)")
            .bind(id)
            .fetch_one(conn)
            .await?;

    Ok(exists)
}
