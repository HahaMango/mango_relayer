use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs, path::Path};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};

#[derive(Clone)]
pub struct Config {
    pub addr: SocketAddr,
    pub database_url: String,
    pub auth_username: String,
    pub auth_password_hash: String,
    pub jwt_secret: String,
    pub credential_key: [u8; 32],
    pub artifact_dir: PathBuf,
    pub cors_origins: Vec<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let addr = env::var("MANGO_RELAYER_ADDR")
            .unwrap_or_else(|_| "127.0.0.1:8080".to_owned())
            .parse()?;

        let database_url = required_var("DATABASE_URL")?;
        let auth_username = required_var("MANGO_RELAYER_AUTH_USERNAME")?;
        let auth_password_hash = required_var("MANGO_RELAYER_AUTH_PASSWORD_HASH")?;
        bcrypt::verify("", &auth_password_hash)
            .map_err(|error| format!("invalid MANGO_RELAYER_AUTH_PASSWORD_HASH: {error}"))?;

        let jwt_secret = required_var("MANGO_RELAYER_JWT_SECRET")?;
        if jwt_secret.len() < 32 {
            return Err("MANGO_RELAYER_JWT_SECRET must be at least 32 bytes".into());
        }

        let credential_key = parse_credential_key(&required_var("MANGO_RELAYER_CREDENTIAL_KEY")?)?;
        let artifact_dir = prepare_artifact_dir(&required_var("MANGO_RELAYER_ARTIFACT_DIR")?)?;

        let cors_origins = env::var("MANGO_RELAYER_CORS_ORIGINS")
            .unwrap_or_else(|_| {
                [
                    "http://tauri.localhost",
                    "https://tauri.localhost",
                    "http://127.0.0.1:1420",
                    "http://localhost:1420",
                ]
                .join(",")
            })
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(str::to_owned)
            .collect();

        Ok(Self {
            addr,
            database_url,
            auth_username,
            auth_password_hash,
            jwt_secret,
            credential_key,
            artifact_dir,
            cors_origins,
        })
    }
}

fn prepare_artifact_dir(value: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let path = Path::new(value.trim());
    fs::create_dir_all(path)
        .map_err(|error| format!("invalid MANGO_RELAYER_ARTIFACT_DIR: {error}"))?;
    let canonical = fs::canonicalize(path)
        .map_err(|error| format!("invalid MANGO_RELAYER_ARTIFACT_DIR: {error}"))?;
    if !canonical.is_dir() {
        return Err("MANGO_RELAYER_ARTIFACT_DIR must be a directory".into());
    }

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let probe = canonical.join(format!(
        ".mango-relayer-write-test-{}-{nanos}",
        std::process::id()
    ));
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .map_err(|error| format!("MANGO_RELAYER_ARTIFACT_DIR is not writable: {error}"))?;
    let _ = fs::remove_file(&probe);

    Ok(canonical)
}

fn parse_credential_key(value: &str) -> Result<[u8; 32], Box<dyn std::error::Error>> {
    let decoded = BASE64
        .decode(value.trim())
        .map_err(|error| format!("invalid MANGO_RELAYER_CREDENTIAL_KEY: {error}"))?;
    decoded
        .try_into()
        .map_err(|_| "MANGO_RELAYER_CREDENTIAL_KEY must decode to 32 bytes".into())
}

fn required_var(name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let value = env::var(name).map_err(|_| format!("missing required environment variable {name}"))?;
    if value.trim().is_empty() {
        return Err(format!("environment variable {name} must not be empty").into());
    }
    Ok(value)
}
