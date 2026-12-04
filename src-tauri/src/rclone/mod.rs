use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::watch;
use tokio::time::timeout;

use crate::error::{AppError, AppResult};

const MINIMUM_RCLONE_MAJOR: u64 = 1;
const MINIMUM_RCLONE_MINOR: u64 = 65;

/// Allowlisted Rclone subcommands. Arbitrary subcommands are never accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RcloneSubcommand {
    Version,
    ListJson,
    Mkdir,
    Copy,
    Sync,
    Check,
    About,
    Obscure,
    Authorize,
}

impl RcloneSubcommand {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Version => "version",
            Self::ListJson => "lsjson",
            Self::Mkdir => "mkdir",
            Self::Copy => "copy",
            Self::Sync => "sync",
            Self::Check => "check",
            Self::About => "about",
            Self::Obscure => "obscure",
            Self::Authorize => "authorize",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RcloneStatus {
    pub available: bool,
    pub version: Option<String>,
    pub binary_path: Option<String>,
    pub error: Option<String>,
}

/// RAII wrapper around an ephemeral `rclone.conf` file inside a `0700` temp directory.
/// Overwrites and deletes the file when dropped.
pub struct EphemeralConfigFile {
    _dir: TempDir,
    path: PathBuf,
}

impl EphemeralConfigFile {
    pub fn create(contents: &str) -> AppResult<Self> {
        let dir = TempDir::new()
            .map_err(|e| AppError::Security(format!("Failed to create temp config dir: {e}")))?;
        restrict_dir_0700(dir.path())?;

        let path = dir.path().join("rclone.conf");
        let mut file = fs::File::create(&path)
            .map_err(|e| AppError::Security(format!("Failed to create rclone config: {e}")))?;
        restrict_file_0600(&path)?;

        file.write_all(contents.as_bytes())
            .map_err(|e| AppError::Security(format!("Failed to write rclone config: {e}")))?;
        file.sync_all()
            .map_err(|e| AppError::Security(format!("Failed to flush rclone config: {e}")))?;

        Ok(Self { _dir: dir, path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for EphemeralConfigFile {
    fn drop(&mut self) {
        if let Ok(meta) = fs::metadata(&self.path) {
            let zeros = vec![0u8; meta.len() as usize];
            if let Ok(mut file) = fs::OpenOptions::new().write(true).open(&self.path) {
                let _ = file.write_all(&zeros);
                let _ = file.sync_all();
            }
        }
        let _ = fs::remove_file(&self.path);
    }
}

pub struct RcloneProcessManager {
    binary_path: Option<PathBuf>,
}

impl RcloneProcessManager {
    pub fn discover() -> Self {
        Self {
            binary_path: resolve_rclone_binary(),
        }
    }

    pub fn with_binary(path: PathBuf) -> Self {
        Self {
            binary_path: Some(path),
        }
    }

    pub fn binary_path(&self) -> Option<&Path> {
        self.binary_path.as_deref()
    }

    /// Validates that a single argument contains no null bytes or disallowed control chars,
    /// and does not attempt to override `--config` or inject shell wrappers.
    pub fn validate_arg(arg: &str) -> AppResult<()> {
        if arg.contains('\0') || arg.contains('\n') || arg.contains('\r') {
            return Err(AppError::Validation(
                "Process argument contains disallowed control characters".to_string(),
            ));
        }
        if arg == "--config" || arg.starts_with("--config=") {
            return Err(AppError::Security(
                "Overriding --config via user arguments is forbidden".to_string(),
            ));
        }
        Ok(())
    }

    /// Validates a remote path such as `remote:folder/file` or `/folder/file`.
    pub fn validate_remote_path(path: &str) -> AppResult<()> {
        Self::validate_arg(path)?;
        if path.contains("..") {
            return Err(AppError::Validation(
                "Path traversal ('..') is not allowed in remote paths".to_string(),
            ));
        }
        Ok(())
    }

    /// Runs `rclone version` and verifies it meets the minimum supported version.
    pub async fn verify_version(&self) -> AppResult<RcloneStatus> {
        let Some(bin) = &self.binary_path else {
            return Ok(RcloneStatus {
                available: false,
                version: None,
                binary_path: None,
                error: Some(
                    "Rclone sidecar binary not found. Run scripts/fetch-rclone.sh or bundle rclone in src-tauri/binaries/."
                        .to_string(),
                ),
            });
        };

        let output = self
            .run_raw(
                bin,
                None,
                RcloneSubcommand::Version,
                &[],
                Duration::from_secs(10),
            )
            .await?;

        let first_line = output.lines().next().unwrap_or("").trim().to_string();
        parse_and_check_version(&first_line)?;

        Ok(RcloneStatus {
            available: true,
            version: Some(first_line),
            binary_path: Some(bin.display().to_string()),
            error: None,
        })
    }

    /// Executes an approved Rclone subcommand with an optional ephemeral config file.
    pub async fn run_with_config(
        &self,
        config: &EphemeralConfigFile,
        subcommand: RcloneSubcommand,
        args: &[String],
        timeout_duration: Duration,
    ) -> AppResult<String> {
        let bin = self.binary_path.as_ref().ok_or_else(|| {
            AppError::Rclone("Rclone sidecar binary is not available".to_string())
        })?;
        for arg in args {
            Self::validate_arg(arg)?;
        }
        self.run_raw(bin, Some(config.path()), subcommand, args, timeout_duration)
            .await
    }

    /// Streams stdout/stderr lines for long-running transfers (`copy`, `sync`, `check`)
    /// and terminates the child process cleanly if `cancel_rx` fires.
    pub async fn run_streaming_with_config<F>(
        &self,
        config: &EphemeralConfigFile,
        subcommand: RcloneSubcommand,
        args: &[String],
        mut cancel_rx: watch::Receiver<bool>,
        mut on_line: F,
    ) -> AppResult<()>
    where
        F: FnMut(&str) + Send,
    {
        let bin = self.binary_path.as_ref().ok_or_else(|| {
            AppError::Rclone("Rclone sidecar binary is not available".to_string())
        })?;
        for arg in args {
            Self::validate_arg(arg)?;
        }

        let mut cmd = Command::new(bin);
        cmd.arg(subcommand.as_str())
            .arg("--config")
            .arg(config.path())
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .map_err(|e| AppError::Rclone(format!("Failed to spawn rclone: {e}")))?;

        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| AppError::Rclone("Missing stderr pipe".to_string()))?;
        let mut reader = BufReader::new(stderr).lines();

        let mut last_error_lines: Vec<String> = Vec::new();

        loop {
            tokio::select! {
                _ = cancel_rx.changed() => {
                    if *cancel_rx.borrow() {
                        let _ = child.kill().await;
                        return Err(AppError::Rclone("Transfer cancelled by user".to_string()));
                    }
                }
                line_res = reader.next_line() => {
                    match line_res {
                        Ok(Some(line)) => {
                            // WHY: Capture non-stats stderr lines so failed streaming transfers
                            // return the real Rclone/provider error instead of only an exit code.
                            if !line.trim_start().starts_with('{') && !line.trim().is_empty() {
                                if last_error_lines.len() >= 8 {
                                    last_error_lines.remove(0);
                                }
                                last_error_lines.push(line.clone());
                            }
                            on_line(&line);
                        }
                        Ok(None) => break,
                        Err(e) => {
                            let _ = child.kill().await;
                            return Err(AppError::Rclone(format!("Error reading rclone output: {e}")));
                        }
                    }
                }
            }
        }

        let status = child
            .wait()
            .await
            .map_err(|e| AppError::Rclone(format!("Failed waiting for rclone exit: {e}")))?;

        if !status.success() {
            let detail = if last_error_lines.is_empty() {
                String::new()
            } else {
                format!(": {}", last_error_lines.join(" | "))
            };
            return Err(AppError::Rclone(format!(
                "Rclone transfer exited with status {status}{detail}"
            )));
        }

        Ok(())
    }

    /// Runs a cancellable Rclone command and returns stdout on success.
    pub async fn run_cancellable_with_config(
        &self,
        config: &EphemeralConfigFile,
        subcommand: RcloneSubcommand,
        args: &[String],
        mut cancel_rx: watch::Receiver<bool>,
        timeout_duration: Duration,
    ) -> AppResult<String> {
        let bin = self.binary_path.as_ref().ok_or_else(|| {
            AppError::Rclone("Rclone sidecar binary is not available".to_string())
        })?;
        for arg in args {
            Self::validate_arg(arg)?;
        }

        let mut cmd = Command::new(bin);
        cmd.arg(subcommand.as_str())
            .arg("--config")
            .arg(config.path())
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .map_err(|e| AppError::Rclone(format!("Failed to spawn rclone: {e}")))?;

        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| AppError::Rclone("Missing stdout pipe".to_string()))?;
        let mut stderr = child
            .stderr
            .take()
            .ok_or_else(|| AppError::Rclone("Missing stderr pipe".to_string()))?;

        let wait_fut = async {
            use tokio::io::AsyncReadExt;
            let mut out_buf = Vec::new();
            let mut err_buf = Vec::new();
            let (out_res, err_res, status_res) = tokio::join!(
                stdout.read_to_end(&mut out_buf),
                stderr.read_to_end(&mut err_buf),
                child.wait()
            );
            let _ = out_res;
            let _ = err_res;
            let status = status_res
                .map_err(|e| AppError::Rclone(format!("Failed waiting for rclone: {e}")))?;
            if !status.success() {
                let err_str = String::from_utf8_lossy(&err_buf);
                return Err(AppError::Rclone(format!(
                    "Rclone exited with {}: {}",
                    status,
                    err_str.trim()
                )));
            }
            Ok(String::from_utf8_lossy(&out_buf).to_string())
        };

        tokio::select! {
            _ = cancel_rx.changed() => {
                let _ = child.kill().await;
                Err(AppError::Provider("Previous browser sign-in was cancelled".to_string()))
            }
            res = timeout(timeout_duration, wait_fut) => {
                match res {
                    Ok(inner) => inner,
                    Err(_) => {
                        let _ = child.kill().await;
                        Err(AppError::Rclone("Browser sign-in timed out".to_string()))
                    }
                }
            }
        }
    }

    async fn run_raw(
        &self,
        bin: &Path,
        config_path: Option<&Path>,
        subcommand: RcloneSubcommand,
        args: &[String],
        timeout_duration: Duration,
    ) -> AppResult<String> {
        let mut cmd = Command::new(bin);
        cmd.arg(subcommand.as_str());
        if let Some(cfg) = config_path {
            cmd.arg("--config").arg(cfg);
        } else {
            cmd.arg("--config").arg("/dev/null");
        }
        cmd.args(args);
        cmd.stdin(Stdio::null());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        cmd.kill_on_drop(true);

        let child = cmd
            .spawn()
            .map_err(|e| AppError::Rclone(format!("Failed to spawn rclone: {e}")))?;

        let output = timeout(timeout_duration, child.wait_with_output())
            .await
            .map_err(|_| AppError::Rclone("Rclone command timed out".to_string()))?
            .map_err(|e| AppError::Rclone(format!("Failed waiting for rclone: {e}")))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(AppError::Rclone(format!(
                "Rclone exited with {}: {}",
                output.status,
                stderr.trim()
            )));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

pub fn parse_and_check_version(line: &str) -> AppResult<(u64, u64)> {
    // Expected format: "rclone v1.68.2" or "rclone v1.68.2-DEV"
    let ver_part = line
        .split_whitespace()
        .find(|tok| tok.starts_with('v'))
        .ok_or_else(|| AppError::Rclone(format!("Unrecognized rclone version output: {line}")))?;

    let trimmed = ver_part.trim_start_matches('v');
    let mut parts = trimmed.split('.');
    let major: u64 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| AppError::Rclone(format!("Invalid rclone major version: {line}")))?;
    let minor: u64 = parts
        .next()
        .and_then(|s| s.split('-').next())
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| AppError::Rclone(format!("Invalid rclone minor version: {line}")))?;

    if major < MINIMUM_RCLONE_MAJOR
        || (major == MINIMUM_RCLONE_MAJOR && minor < MINIMUM_RCLONE_MINOR)
    {
        return Err(AppError::Rclone(format!(
            "Rclone {major}.{minor} is older than minimum supported {MINIMUM_RCLONE_MAJOR}.{MINIMUM_RCLONE_MINOR}"
        )));
    }

    Ok((major, minor))
}

fn target_sidecar_name() -> &'static str {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "rclone-aarch64-apple-darwin"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "rclone-x86_64-apple-darwin"
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "rclone-x86_64-pc-windows-msvc.exe"
    } else {
        "rclone"
    }
}

fn resolve_rclone_binary() -> Option<PathBuf> {
    let sidecar_name = target_sidecar_name();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let bundled = dir.join(sidecar_name);
            if bundled.is_file() {
                return Some(bundled);
            }
            let plain = dir.join(if cfg!(windows) {
                "rclone.exe"
            } else {
                "rclone"
            });
            if plain.is_file() {
                return Some(plain);
            }
        }
    }

    let dev_bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("binaries")
        .join(sidecar_name);
    if dev_bundled.is_file() {
        return Some(dev_bundled);
    }

    // Fallback: search PATH in development
    if let Ok(path_var) = std::env::var("PATH") {
        let bin_name = if cfg!(windows) {
            "rclone.exe"
        } else {
            "rclone"
        };
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(bin_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

#[cfg(unix)]
fn restrict_dir_0700(path: &Path) -> AppResult<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(|e| AppError::Security(format!("Failed to set dir permissions: {e}")))
}

#[cfg(not(unix))]
fn restrict_dir_0700(_path: &Path) -> AppResult<()> {
    Ok(())
}

#[cfg(unix)]
fn restrict_file_0600(path: &Path) -> AppResult<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|e| AppError::Security(format!("Failed to set file permissions: {e}")))
}

#[cfg(not(unix))]
fn restrict_file_0600(_path: &Path) -> AppResult<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_disallowed_arguments_and_traversal() {
        assert!(RcloneProcessManager::validate_arg("--config=/tmp/evil").is_err());
        assert!(RcloneProcessManager::validate_arg("--config").is_err());
        assert!(RcloneProcessManager::validate_arg("bad\0arg").is_err());
        assert!(RcloneProcessManager::validate_arg("bad\narg").is_err());
        assert!(RcloneProcessManager::validate_remote_path("remote:../secret").is_err());

        assert!(RcloneProcessManager::validate_arg("--json").is_ok());
        assert!(RcloneProcessManager::validate_remote_path("onedrive:Documents/Work").is_ok());
    }

    #[test]
    fn parses_and_enforces_minimum_rclone_version() {
        assert_eq!(parse_and_check_version("rclone v1.68.2").unwrap(), (1, 68));
        assert_eq!(
            parse_and_check_version("rclone v1.65.0-beta").unwrap(),
            (1, 65)
        );
        assert!(parse_and_check_version("rclone v1.60.0").is_err());
        assert!(parse_and_check_version("invalid output").is_err());
    }

    #[test]
    fn ephemeral_config_is_created_and_removed_on_drop() {
        let path_copy: PathBuf;
        {
            let cfg = EphemeralConfigFile::create("[test]\ntype = memory\n")
                .expect("ephemeral config should be created");
            path_copy = cfg.path().to_path_buf();
            assert!(path_copy.exists());
            let content = fs::read_to_string(&path_copy).expect("should read config");
            assert!(content.contains("type = memory"));
        }
        assert!(
            !path_copy.exists(),
            "ephemeral config must be deleted on drop"
        );
    }

    #[tokio::test]
    async fn discovers_and_verifies_bundled_rclone_sidecar() {
        let mgr = RcloneProcessManager::discover();
        let status = mgr
            .verify_version()
            .await
            .expect("verify_version should not error");
        assert!(status.available, "bundled rclone should be discovered");
        assert!(status.version.as_deref().unwrap_or("").contains("rclone v"));
    }
}
