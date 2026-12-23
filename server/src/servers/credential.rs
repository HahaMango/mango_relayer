use aes_gcm::{
    aead::{Aead, AeadCore, KeyInit, OsRng, Payload},
    Aes256Gcm,
};
use serde_json::{json, Value};

use crate::error::AppError;

pub const KEY_VERSION: i16 = 1;

pub enum CredentialPayload {
    Password {
        password: String,
    },
    Key {
        private_key: String,
        passphrase: Option<String>,
    },
}

pub struct SealedCredential {
    pub ciphertext: Vec<u8>,
    pub nonce: Vec<u8>,
    pub key_version: i16,
}

impl CredentialPayload {
    fn to_json(&self) -> Vec<u8> {
        let value = match self {
            Self::Password { password } => json!({ "password": password }),
            Self::Key {
                private_key,
                passphrase,
            } => json!({ "private_key": private_key, "passphrase": passphrase }),
        };
        value.to_string().into_bytes()
    }

    fn from_json(auth_type: &str, bytes: &[u8]) -> Result<Self, AppError> {
        let value: Value = serde_json::from_slice(bytes)
            .map_err(|_| AppError::Internal("stored credential is corrupted".to_owned()))?;
        let text = |name: &str| value.get(name).and_then(Value::as_str).map(str::to_owned);
        match auth_type {
            "password" => Ok(Self::Password {
                password: text("password").ok_or_else(corrupted)?,
            }),
            "key" => Ok(Self::Key {
                private_key: text("private_key").ok_or_else(corrupted)?,
                passphrase: text("passphrase"),
            }),
            _ => Err(corrupted()),
        }
    }
}

fn corrupted() -> AppError {
    AppError::Internal("stored credential is corrupted".to_owned())
}

fn associated_data(id: i32, auth_type: &str) -> String {
    format!("server:{id}:{auth_type}")
}

fn cipher(key: &[u8; 32]) -> Result<Aes256Gcm, AppError> {
    Aes256Gcm::new_from_slice(key)
        .map_err(|_| AppError::Internal("invalid credential key".to_owned()))
}

pub fn seal(
    key: &[u8; 32],
    id: i32,
    auth_type: &str,
    payload: &CredentialPayload,
) -> Result<SealedCredential, AppError> {
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let aad = associated_data(id, auth_type);
    let plaintext = payload.to_json();
    let ciphertext = cipher(key)?
        .encrypt(
            &nonce,
            Payload {
                msg: &plaintext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| AppError::Internal("failed to encrypt credential".to_owned()))?;

    Ok(SealedCredential {
        ciphertext,
        nonce: nonce.to_vec(),
        key_version: KEY_VERSION,
    })
}

#[allow(dead_code)]
pub fn open(
    key: &[u8; 32],
    id: i32,
    auth_type: &str,
    sealed: &SealedCredential,
) -> Result<CredentialPayload, AppError> {
    if sealed.key_version != KEY_VERSION || sealed.nonce.len() != 12 {
        return Err(corrupted());
    }
    let aad = associated_data(id, auth_type);
    let plaintext = cipher(key)?
        .decrypt(
            sealed.nonce.as_slice().into(),
            Payload {
                msg: &sealed.ciphertext,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| corrupted())?;
    CredentialPayload::from_json(auth_type, &plaintext)
}
