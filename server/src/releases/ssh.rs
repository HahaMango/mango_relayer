use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use russh::{
    client,
    keys::{decode_secret_key, HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate},
    ChannelMsg, Disconnect,
};
use russh_sftp::client::SftpSession;
use tokio::time::timeout;

use crate::{
    limits::{SSH_CONNECT_TIMEOUT_SECS, SSH_INACTIVITY_TIMEOUT_SECS},
    servers::credential::CredentialPayload,
};

pub const HOST_KEY_MISMATCH: &str =
    "主机指纹不匹配，已中止发布（确认服务器可信后可在服务器页面重置主机指纹）";

pub struct TrustHandler {
    expected: Option<String>,
    observed: Arc<Mutex<Option<String>>>,
    mismatched: Arc<AtomicBool>,
}

impl client::Handler for TrustHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let fingerprint = server_public_key
            .public_key()
            .fingerprint(HashAlg::Sha256)
            .to_string();
        if let Ok(mut observed) = self.observed.lock() {
            *observed = Some(fingerprint.clone());
        }
        match &self.expected {
            Some(expected) if expected != &fingerprint => {
                self.mismatched.store(true, Ordering::SeqCst);
                Ok(false)
            }
            _ => Ok(true),
        }
    }
}

pub struct ExecOutput {
    pub code: Option<u32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

pub struct Connection {
    handle: client::Handle<TrustHandler>,
    pub fingerprint: String,
}

pub async fn connect(
    host: &str,
    port: u16,
    login_user: &str,
    credential: CredentialPayload,
    expected_fingerprint: Option<String>,
) -> Result<Connection, String> {
    let observed = Arc::new(Mutex::new(None));
    let mismatched = Arc::new(AtomicBool::new(false));
    let handler = TrustHandler {
        expected: expected_fingerprint,
        observed: Arc::clone(&observed),
        mismatched: Arc::clone(&mismatched),
    };
    let mut config = client::Config::default();
    config.inactivity_timeout = Some(Duration::from_secs(SSH_INACTIVITY_TIMEOUT_SECS));
    let config = Arc::new(config);

    let connecting = client::connect(config, (host, port), handler);
    let mut handle = match timeout(Duration::from_secs(SSH_CONNECT_TIMEOUT_SECS), connecting).await {
        Ok(Ok(handle)) => handle,
        Ok(Err(error)) => {
            if mismatched.load(Ordering::SeqCst) {
                return Err(HOST_KEY_MISMATCH.to_owned());
            }
            return Err(format!("SSH 连接失败: {error}"));
        }
        Err(_) => return Err("SSH 连接超时".to_owned()),
    };

    let authenticated = match credential {
        CredentialPayload::Password { password } => handle
            .authenticate_password(login_user, password)
            .await
            .map_err(|error| format!("SSH 认证失败: {error}"))?
            .success(),
        CredentialPayload::Key {
            private_key,
            passphrase,
        } => {
            let key = decode_secret_key(&private_key, passphrase.as_deref())
                .map_err(|error| format!("私钥无法解析: {error}"))?;
            let hash = handle
                .best_supported_rsa_hash()
                .await
                .map_err(|error| format!("SSH 协商失败: {error}"))?
                .flatten();
            handle
                .authenticate_publickey(
                    login_user,
                    PrivateKeyWithHashAlg::new(Arc::new(key), hash),
                )
                .await
                .map_err(|error| format!("SSH 认证失败: {error}"))?
                .success()
        }
    };
    if !authenticated {
        return Err("SSH 认证失败".to_owned());
    }

    let fingerprint = observed
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
        .ok_or_else(|| "未获取到主机指纹".to_owned())?;
    Ok(Connection {
        handle,
        fingerprint,
    })
}

impl Connection {
    pub async fn exec(&self, command: &str) -> Result<ExecOutput, String> {
        let mut channel = self
            .handle
            .channel_open_session()
            .await
            .map_err(|error| format!("SSH 通道打开失败: {error}"))?;
        channel
            .exec(true, command)
            .await
            .map_err(|error| format!("SSH 命令执行失败: {error}"))?;

        let mut output = ExecOutput {
            code: None,
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        while let Some(message) = channel.wait().await {
            match message {
                ChannelMsg::Data { ref data } => output.stdout.extend_from_slice(data),
                ChannelMsg::ExtendedData { ref data, ext: 1 } => {
                    output.stderr.extend_from_slice(data)
                }
                ChannelMsg::ExitStatus { exit_status } => output.code = Some(exit_status),
                _ => {}
            }
        }
        Ok(output)
    }

    pub async fn sftp(&self) -> Result<SftpSession, String> {
        let channel = self
            .handle
            .channel_open_session()
            .await
            .map_err(|error| format!("SFTP 通道打开失败: {error}"))?;
        channel
            .request_subsystem(true, "sftp")
            .await
            .map_err(|error| format!("SFTP 启动失败: {error}"))?;
        SftpSession::new(channel.into_stream())
            .await
            .map_err(|error| format!("SFTP 初始化失败: {error}"))
    }

    pub async fn close(&self) {
        let _ = self
            .handle
            .disconnect(Disconnect::ByApplication, "", "English")
            .await;
    }
}
