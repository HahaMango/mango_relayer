use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, FromRow)]
pub struct ServerRow {
    pub id: i32,
    pub name: String,
    pub host: String,
    pub port: i32,
    pub login_user: String,
    pub environment: String,
    pub auth_type: String,
    pub has_credential: bool,
    pub credential_updated_at: Option<NaiveDateTime>,
    pub host_key_fingerprint: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Serialize)]
pub struct ServerResponse {
    pub id: i32,
    pub name: String,
    pub host: String,
    pub port: i32,
    pub login_user: String,
    pub environment: String,
    pub auth_type: String,
    pub has_credential: bool,
    pub credential_updated_at: Option<NaiveDateTime>,
    pub host_key_fingerprint: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl From<ServerRow> for ServerResponse {
    fn from(row: ServerRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            host: row.host,
            port: row.port,
            login_user: row.login_user,
            environment: row.environment,
            auth_type: row.auth_type,
            has_credential: row.has_credential,
            credential_updated_at: row.credential_updated_at,
            host_key_fingerprint: row.host_key_fingerprint,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug)]
pub struct ServerFields {
    pub name: String,
    pub host: String,
    pub port: i32,
    pub login_user: String,
    pub environment: String,
    pub auth_type: String,
}

#[derive(Deserialize)]
pub struct ServerRequest {
    pub name: String,
    pub host: String,
    pub port: i32,
    pub login_user: String,
    pub environment: String,
    pub auth_type: String,
    pub password: Option<String>,
    pub private_key: Option<String>,
    pub passphrase: Option<String>,
}
