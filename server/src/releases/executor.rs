use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use russh_sftp::protocol::{FileAttributes, OpenFlags};
use sqlx::PgPool;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};

use crate::{
    limits::{
        LOG_TAIL_BYTES, PROGRESS_MIN_INTERVAL_SECS, REMOTE_COMMAND_BATCH, SCRIPT_TIMEOUT_SECS,
        UPLOAD_CHUNK_BYTES,
    },
    servers::{credential, repository as servers_repository},
    state::AppState,
};

use super::{
    dto::{ReleaseRow, RowSnapshot},
    repository,
    ssh::{self, Connection},
};

pub struct PlannedFile {
    pub local: PathBuf,
    pub remote: String,
    pub mode: u32,
    pub size: u64,
    pub sha256: String,
}

pub struct ReleasePlan {
    pub dirs: Vec<String>,
    pub files: Vec<PlannedFile>,
    pub total_bytes: u64,
    pub post_script: Option<String>,
    pub has_artifact: bool,
}

impl ReleasePlan {
    pub fn new(
        mut dirs: BTreeSet<String>,
        files: Vec<PlannedFile>,
        post_script: Option<String>,
        has_artifact: bool,
    ) -> Self {
        for file in &files {
            add_ancestor_dirs(&mut dirs, &file.remote, false);
        }
        let total_bytes = files.iter().map(|file| file.size).sum();
        Self {
            dirs: dirs.into_iter().collect(),
            files,
            total_bytes,
            post_script,
            has_artifact,
        }
    }
}

pub fn add_ancestor_dirs(dirs: &mut BTreeSet<String>, path: &str, include_self: bool) {
    let parts: Vec<&str> = path.split('/').collect();
    let count = if include_self {
        parts.len()
    } else {
        parts.len() - 1
    };
    for end in 1..=count {
        dirs.insert(parts[..end].join("/"));
    }
}

pub async fn run_row(state: AppState, row: ReleaseRow, plan: Arc<ReleasePlan>) {
    let mut reporter = Reporter::new(state.db.clone(), row.id, &plan);
    match deploy(&state, &row, &plan, &mut reporter).await {
        Ok(()) => {
            reporter.log("发布完成");
            reporter.finish(true, None).await;
        }
        Err(message) => {
            reporter.log(format!("发布失败: {message}"));
            reporter.finish(false, Some(&message)).await;
        }
    }
}

async fn deploy(
    state: &AppState,
    row: &ReleaseRow,
    plan: &ReleasePlan,
    reporter: &mut Reporter,
) -> Result<(), String> {
    if !row.deploy_path.starts_with('/') {
        return Err("部署路径未配置或不是绝对路径".to_owned());
    }

    reporter.step("connecting").await;
    reporter.log(format!("连接 {}@{}:{}", row.login_user, row.host, row.port));

    let material = {
        let mut conn = state.db.acquire().await.map_err(db_error)?;
        servers_repository::find_credential_material(&mut conn, row.server_id)
            .await
            .map_err(db_error)?
            .ok_or_else(|| "服务器不存在".to_owned())?
    };
    let sealed = material
        .sealed
        .as_ref()
        .ok_or_else(|| "服务器缺少可用凭据".to_owned())?;
    let payload = credential::open(
        &state.config.credential_key,
        row.server_id,
        &material.auth_type,
        sealed,
    )
    .map_err(|_| "凭据解密失败".to_owned())?;

    let connection = ssh::connect(
        &row.host,
        row.port as u16,
        &row.login_user,
        payload,
        material.host_key_fingerprint.clone(),
    )
    .await?;

    if material.host_key_fingerprint.is_none() {
        let mut conn = state.db.acquire().await.map_err(db_error)?;
        servers_repository::store_host_key_if_empty(&mut conn, row.server_id, &connection.fingerprint)
            .await
            .map_err(db_error)?;
        reporter.log(format!("已记录主机指纹 {}", connection.fingerprint));
    }

    let deploy_dir = match row.deploy_path.trim_end_matches('/') {
        "" => "/".to_owned(),
        path => path.to_owned(),
    };
    let staging_dir = format!(
        "{}/.mango-release-{}",
        row.deploy_path.trim_end_matches('/'),
        row.id
    );

    let outcome = if plan.has_artifact {
        transfer(&connection, plan, &deploy_dir, &staging_dir, reporter).await
    } else {
        run_script_only(&connection, plan, &deploy_dir, reporter).await
    };

    let _ = connection
        .exec(&format!("rm -rf {}", quote(&staging_dir)))
        .await;
    connection.close().await;
    outcome
}

async fn transfer(
    connection: &Connection,
    plan: &ReleasePlan,
    deploy_dir: &str,
    staging_dir: &str,
    reporter: &mut Reporter,
) -> Result<(), String> {
    reporter.step("preparing").await;
    reporter.log(format!("准备目录 {deploy_dir} 与临时目录"));
    run_checked(
        connection,
        &format!(
            "mkdir -p {} && rm -rf {} && mkdir -p {}",
            quote(deploy_dir),
            quote(staging_dir),
            quote(staging_dir)
        ),
    )
    .await?;

    reporter.step("uploading").await;
    reporter.log(format!(
        "上传 {} 个文件，共 {} 字节",
        plan.files.len(),
        plan.total_bytes
    ));
    let sftp_directories: Vec<String> = plan
        .dirs
        .iter()
        .map(|dir| format!("{staging_dir}/{dir}"))
        .collect();
    for chunk in sftp_directories.chunks(REMOTE_COMMAND_BATCH) {
        let command = chunk
            .iter()
            .map(|dir| format!("mkdir -p {}", quote(dir)))
            .collect::<Vec<_>>()
            .join(" && ");
        run_checked(connection, &command).await?;
    }

    let sftp = connection.sftp().await?;
    let mut uploaded: u64 = 0;
    let mut completed: u32 = 0;
    for file in &plan.files {
        let remote_path = format!("{staging_dir}/{}", file.remote);
        let mut local = tokio::fs::File::open(&file.local)
            .await
            .map_err(|error| format!("读取产物失败: {error}"))?;
        let mut remote = sftp
            .open_with_flags(
                remote_path.as_str(),
                OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
            )
            .await
            .map_err(|error| format!("创建远端文件失败 {}: {error}", file.remote))?;

        let mut buffer = vec![0u8; UPLOAD_CHUNK_BYTES];
        loop {
            let read = local
                .read(&mut buffer)
                .await
                .map_err(|error| format!("读取产物失败: {error}"))?;
            if read == 0 {
                break;
            }
            remote
                .write_all(&buffer[..read])
                .await
                .map_err(|error| format!("上传文件失败 {}: {error}", file.remote))?;
            uploaded += read as u64;
            reporter.upload(uploaded, completed).await;
        }
        remote
            .shutdown()
            .await
            .map_err(|error| format!("上传文件失败 {}: {error}", file.remote))?;

        sftp.set_metadata(
            remote_path.as_str(),
            FileAttributes {
                permissions: Some(file.mode),
                ..Default::default()
            },
        )
        .await
        .map_err(|error| format!("设置文件权限失败 {}: {error}", file.remote))?;

        completed += 1;
        reporter.upload(uploaded, completed).await;
    }
    let _ = sftp.close().await;

    reporter.step("verifying").await;
    reporter.log("校验远端 SHA-256");
    let hashes = remote_hashes(connection, staging_dir).await?;
    for file in &plan.files {
        match hashes.get(&file.remote) {
            Some(hash) if hash == &file.sha256 => {}
            _ => {
                return Err(format!(
                    "校验失败: {} 的 SHA-256 与清单不一致",
                    file.remote
                ))
            }
        }
    }

    reporter.step("installing").await;
    reporter.log(format!("安装到 {deploy_dir}"));
    let mut commands: Vec<(String, bool)> = plan
        .dirs
        .iter()
        .map(|dir| (format!("mkdir -p {}", quote(&join_remote(deploy_dir, dir))), false))
        .collect();
    for file in &plan.files {
        commands.push((
            format!(
                "mv -f {} {}",
                quote(&format!("{staging_dir}/{}", file.remote)),
                quote(&join_remote(deploy_dir, &file.remote))
            ),
            true,
        ));
    }
    let total_files = plan.files.len();
    let mut installed = 0usize;
    for chunk in commands.chunks(REMOTE_COMMAND_BATCH) {
        let command = chunk
            .iter()
            .map(|(command, _)| command.as_str())
            .collect::<Vec<_>>()
            .join(" && ");
        let output = connection.exec(&command).await?;
        if output.code != Some(0) {
            return Err(format!(
                "安装失败（已安装 {installed}/{total_files} 个文件）: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        installed += chunk.iter().filter(|(_, is_file)| *is_file).count();
    }

    run_post_script(connection, plan, deploy_dir, reporter).await?;

    Ok(())
}

async fn run_script_only(
    connection: &Connection,
    plan: &ReleasePlan,
    deploy_dir: &str,
    reporter: &mut Reporter,
) -> Result<(), String> {
    reporter.step("preparing").await;
    reporter.log(format!("版本仅包含后置脚本，确保部署目录 {deploy_dir} 存在"));
    run_checked(connection, &format!("mkdir -p {}", quote(deploy_dir))).await?;
    run_post_script(connection, plan, deploy_dir, reporter).await
}

async fn run_post_script(
    connection: &Connection,
    plan: &ReleasePlan,
    deploy_dir: &str,
    reporter: &mut Reporter,
) -> Result<(), String> {
    if let Some(script) = plan.post_script.as_deref() {
        reporter.step("running_script").await;
        reporter.log("执行后置脚本");
        let script = format!("set -e\n{script}");
        let command = format!("cd {} && sh -c {}", quote(deploy_dir), quote(&script));
        let output = timeout(Duration::from_secs(SCRIPT_TIMEOUT_SECS), connection.exec(&command))
            .await
            .map_err(|_| format!("后置脚本执行超时（{SCRIPT_TIMEOUT_SECS} 秒）"))??;
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        reporter.append_output(&text);
        match output.code {
            Some(0) => {}
            Some(code) => return Err(format!("后置脚本退出码 {code}")),
            None => return Err("后置脚本执行时连接中断".to_owned()),
        }
    }

    Ok(())
}

async fn remote_hashes(
    connection: &Connection,
    staging_dir: &str,
) -> Result<HashMap<String, String>, String> {
    let output = connection
        .exec(&format!(
            "cd {} && find . -type f -exec sha256sum {{}} +",
            quote(staging_dir)
        ))
        .await?;
    if output.code != Some(0) {
        return Err(format!(
            "远端校验失败: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let mut hashes = HashMap::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if let Some((hash, path)) = line.split_once("  ") {
            let relative = path.strip_prefix("./").unwrap_or(path);
            hashes.insert(relative.to_owned(), hash.trim().to_owned());
        }
    }
    Ok(hashes)
}

async fn run_checked(connection: &Connection, command: &str) -> Result<(), String> {
    let output = connection.exec(command).await?;
    if output.code != Some(0) {
        return Err(format!(
            "远端命令失败: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

fn join_remote(base: &str, relative: &str) -> String {
    format!("{}/{relative}", base.trim_end_matches('/'))
}

fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn db_error(error: sqlx::Error) -> String {
    tracing::error!(%error, "release database error");
    "数据库错误".to_owned()
}

struct Reporter {
    db: PgPool,
    id: i32,
    step: &'static str,
    uploaded: i64,
    total_bytes: i64,
    completed: i32,
    total_files: i32,
    log: String,
    last_written_bytes: i64,
    last_written_at: Instant,
}

impl Reporter {
    fn new(db: PgPool, id: i32, plan: &ReleasePlan) -> Self {
        Self {
            db,
            id,
            step: "pending",
            uploaded: 0,
            total_bytes: plan.total_bytes as i64,
            completed: 0,
            total_files: plan.files.len() as i32,
            log: String::new(),
            last_written_bytes: 0,
            last_written_at: Instant::now(),
        }
    }

    fn log(&mut self, message: impl AsRef<str>) {
        let line = format!("[{}] {}\n", repository::now_local().format("%H:%M:%S"), message.as_ref());
        self.append_output(&line);
    }

    fn append_output(&mut self, text: &str) {
        self.log.push_str(text);
        if self.log.len() > LOG_TAIL_BYTES {
            let mut start = self.log.len() - LOG_TAIL_BYTES;
            while !self.log.is_char_boundary(start) {
                start += 1;
            }
            self.log.drain(..start);
        }
    }

    async fn step(&mut self, step: &'static str) {
        self.step = step;
        self.flush().await;
    }

    async fn upload(&mut self, uploaded: u64, completed: u32) {
        self.uploaded = uploaded as i64;
        self.completed = completed as i32;
        let threshold = (self.total_bytes / 100).max(1);
        let changed_enough = self.uploaded - self.last_written_bytes >= threshold;
        let waited_enough =
            self.last_written_at.elapsed() >= Duration::from_secs(PROGRESS_MIN_INTERVAL_SECS);
        if changed_enough || waited_enough {
            self.flush().await;
        }
    }

    async fn finish(&mut self, success: bool, error: Option<&str>) {
        if success {
            self.step = "success";
        }
        let snapshot = self.snapshot();
        if let Err(error) = repository::finish_row(&self.db, self.id, success, error, &snapshot).await {
            tracing::error!(%error, id = self.id, "failed to store release row result");
        }
    }

    async fn flush(&mut self) {
        let snapshot = self.snapshot();
        if let Err(error) = repository::save_progress(&self.db, self.id, &snapshot).await {
            tracing::warn!(%error, id = self.id, "failed to store release progress");
        }
        self.last_written_bytes = self.uploaded;
        self.last_written_at = Instant::now();
    }

    fn snapshot(&self) -> RowSnapshot<'_> {
        RowSnapshot {
            step: self.step,
            uploaded_bytes: self.uploaded,
            total_bytes: self.total_bytes,
            completed_files: self.completed,
            total_files: self.total_files,
            log_tail: &self.log,
        }
    }
}
