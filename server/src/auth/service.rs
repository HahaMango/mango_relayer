use chrono::Utc;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

use crate::{config::Config, error::AppError};

pub const TOKEN_TTL_SECONDS: i64 = 7200;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub iat: i64,
    pub exp: i64,
}

pub fn verify_credentials(config: &Config, username: &str, password: &str) -> bool {
    if !constant_time_eq(username.as_bytes(), config.auth_username.as_bytes()) {
        return false;
    }

    bcrypt::verify(password, &config.auth_password_hash).unwrap_or(false)
}

pub fn issue_token(config: &Config) -> Result<String, AppError> {
    let now = Utc::now().timestamp();
    let claims = Claims {
        sub: config.auth_username.clone(),
        iat: now,
        exp: now + TOKEN_TTL_SECONDS,
    };

    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(config.jwt_secret.as_bytes()),
    )
    .map_err(|error| {
        tracing::error!(%error, "failed to sign access token");
        AppError::Internal("failed to issue access token".to_owned())
    })
}

pub fn decode_token(config: &Config, token: &str) -> Result<Claims, AppError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.leeway = 0;
    validation.set_required_spec_claims(&["sub", "exp"]);

    let claims = decode::<Claims>(
        token,
        &DecodingKey::from_secret(config.jwt_secret.as_bytes()),
        &validation,
    )
    .map_err(|_| AppError::Unauthorized("invalid or expired access token".to_owned()))?
    .claims;

    if !constant_time_eq(claims.sub.as_bytes(), config.auth_username.as_bytes()) {
        return Err(AppError::Unauthorized(
            "invalid or expired access token".to_owned(),
        ));
    }

    Ok(claims)
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut diff = left.len() ^ right.len();
    let max_len = left.len().max(right.len());
    for index in 0..max_len {
        let a = left.get(index).copied().unwrap_or(0);
        let b = right.get(index).copied().unwrap_or(0);
        diff |= usize::from(a ^ b);
    }
    diff == 0
}
