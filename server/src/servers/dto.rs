use serde::Serialize;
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
        }
    }
}
