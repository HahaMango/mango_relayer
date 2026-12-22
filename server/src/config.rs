use std::net::SocketAddr;
use std::env;

#[derive(Clone)]
pub struct Config {
    pub addr: SocketAddr,
    pub database_url: String,
    pub auth_username: String,
    pub auth_password_hash: String,
    pub jwt_secret: String,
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
            cors_origins,
        })
    }
}

fn required_var(name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let value = env::var(name).map_err(|_| format!("missing required environment variable {name}"))?;
    if value.trim().is_empty() {
        return Err(format!("environment variable {name} must not be empty").into());
    }
    Ok(value)
}
