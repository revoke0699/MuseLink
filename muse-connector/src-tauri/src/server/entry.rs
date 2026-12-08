//! 内置对外入口：镜像自带 tailscaled 与 cloudflared，由网关拉起并监管，
//! 只把 `/agent/v1` 发布出去，管理后台不经入口暴露。
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::process::Child;

use super::store::ensure_private_dir;
use crate::core::audit::now_iso;
use crate::core::token;
use crate::profile::{ProfileKind, ProviderKind, ProviderSettings, RuntimeProfile};
use crate::tunnel::{self, TunnelManager, TunnelObservation};

const TICK: Duration = Duration::from_secs(10);
const TOKEN_ENV: &str = "TUNNEL_TOKEN";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct EntryConfig {
    pub enabled: bool,
    pub kind: ProviderKind,
    pub https_port: u16,
    /// Cloudflare 隧道绑定的公网域名，仅用于展示接口地址。
    pub hostname: String,
}

impl Default for EntryConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            kind: ProviderKind::TailscaleServe,
            https_port: 443,
            hostname: String::new(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryUpdate {
    pub enabled: bool,
    pub kind: ProviderKind,
    pub https_port: u16,
    #[serde(default)]
    pub hostname: String,
    /// 新的 Cloudflare 隧道令牌；留空沿用已保存的。
    #[serde(default)]
    pub cloudflare_token: Option<String>,
    /// 一次性使用的 Tailscale 授权密钥，不落盘保存。
    #[serde(default)]
    pub tailscale_auth_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct EntryStatus {
    /// off / unavailable / login_required / starting / waiting / online / error
    pub state: &'static str,
    pub url: Option<String>,
    pub note: String,
    pub auth_url: Option<String>,
    pub diagnostic: Option<String>,
    pub effective_https_port: Option<u16>,
    pub checked_at: String,
}

impl EntryStatus {
    fn new(state: &'static str, note: impl Into<String>) -> Self {
        Self {
            state,
            note: note.into(),
            checked_at: now_iso(),
            ..Default::default()
        }
    }
}

struct Inner {
    tunnel: TunnelManager,
    tailscaled: Option<Child>,
    /// tailscaled 刚启动，节点状态里可能留有上次进程的映射。
    fresh: bool,
    active: bool,
}

pub struct Entry {
    dir: PathBuf,
    /// 只提供 `/agent/v1` 的回环端口，入口全部转发到这里。
    port: u16,
    node_name: String,
    config: Mutex<EntryConfig>,
    status: Mutex<EntryStatus>,
    inner: tokio::sync::Mutex<Inner>,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// 从隧道令牌里取出隧道 ID；用户常整行粘贴安装命令，这里只取最后一段。
pub(crate) fn parse_cloudflare_token(raw: &str) -> Result<(String, String), String> {
    let invalid = || "the Cloudflare tunnel token is not valid".to_string();
    let token = raw.split_whitespace().next_back().ok_or_else(invalid)?;
    let engine = base64::engine::general_purpose::STANDARD_NO_PAD;
    let bytes = engine
        .decode(token.trim_end_matches('='))
        .map_err(|_| invalid())?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    let field = |name: &str| value[name].as_str().filter(|v| !v.is_empty());
    match (field("a"), field("t"), field("s")) {
        (Some(_), Some(tunnel), Some(_)) => Ok((token.to_owned(), tunnel.to_owned())),
        _ => Err(invalid()),
    }
}

impl Entry {
    pub fn open(dir: PathBuf, port: u16, node_name: String) -> Result<Arc<Self>, String> {
        ensure_private_dir(&dir).map_err(|e| format!("cannot prepare {}: {e}", dir.display()))?;
        let config = match std::fs::read(dir.join("entry.json")) {
            Ok(raw) => serde_json::from_slice(&raw)
                .map_err(|e| format!("cannot load entry settings: {e}"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => EntryConfig::default(),
            Err(e) => return Err(format!("cannot load entry settings: {e}")),
        };
        tunnel::use_tailscale_socket(dir.join("tailscale").join("tailscaled.sock"));
        Ok(Arc::new(Self {
            inner: tokio::sync::Mutex::new(Inner {
                tunnel: TunnelManager::new(Self::profile(&dir)),
                tailscaled: None,
                fresh: false,
                active: false,
            }),
            status: Mutex::new(EntryStatus::new("off", "")),
            config: Mutex::new(config),
            node_name,
            port,
            dir,
        }))
    }

    fn profile(dir: &Path) -> RuntimeProfile {
        RuntimeProfile {
            kind: ProfileKind::Production,
            home: dir.to_path_buf(),
            onboarding_qa: false,
        }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    fn token_path(&self) -> PathBuf {
        self.dir.join("cloudflare-token")
    }

    fn tailscale_dir(&self) -> PathBuf {
        self.dir.join("tailscale")
    }

    fn stored_token(&self) -> Option<(String, String)> {
        let raw = std::fs::read_to_string(self.token_path()).ok()?;
        parse_cloudflare_token(&raw).ok()
    }

    fn settings(&self, config: &EntryConfig, tunnel_id: String) -> ProviderSettings {
        ProviderSettings {
            kind: config.kind.clone(),
            tunnel_id,
            hostname: config.hostname.clone(),
            https_port: config.https_port,
        }
    }

    pub fn view(&self) -> Value {
        let tool = |name: &str| tunnel::discover_executable(name).is_some();
        json!({
            "config": *locked(&self.config),
            "has_cloudflare_token": self.stored_token().is_some(),
            "status": *locked(&self.status),
            "port": self.port,
            "tailscale_available": tool("tailscale") && tool("tailscaled"),
            "cloudflared_available": tool("cloudflared"),
        })
    }

    /// 校验并保存设置；随后由 `apply` 生效。
    pub fn save(&self, update: &EntryUpdate) -> Result<(), String> {
        let config = EntryConfig {
            enabled: update.enabled,
            kind: update.kind.clone(),
            https_port: update.https_port,
            hostname: update.hostname.trim().to_ascii_lowercase(),
        };
        let new_token = update
            .cloudflare_token
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(parse_cloudflare_token)
            .transpose()?;
        if config.kind == ProviderKind::CloudflareNamed {
            let tunnel_id = new_token
                .clone()
                .or_else(|| self.stored_token())
                .map(|(_, id)| id)
                .ok_or("a Cloudflare tunnel token is required")?;
            tunnel::validate_provider(&self.settings(&config, tunnel_id))?;
        } else {
            tunnel::validate_provider(&self.settings(&config, String::new()))?;
        }
        if let Some((token, _)) = &new_token {
            token::save_bytes(&self.token_path(), token.as_bytes())
                .map_err(|e| format!("failed to save the tunnel token: {e}"))?;
        }
        let bytes = serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?;
        token::save_bytes(&self.dir.join("entry.json"), &bytes)
            .map_err(|e| format!("failed to save entry settings: {e}"))?;
        *locked(&self.config) = config;
        Ok(())
    }

    fn set_status(&self, status: EntryStatus) {
        *locked(&self.status) = status;
    }

    fn observed(&self, observation: &TunnelObservation) {
        let state = if observation.online {
            "online"
        } else if observation.configured {
            "waiting"
        } else {
            "error"
        };
        self.set_status(EntryStatus {
            state,
            url: observation.url.clone(),
            note: observation
                .exit_detail
                .clone()
                .unwrap_or_else(|| observation.note.clone()),
            auth_url: None,
            diagnostic: observation
                .cloudflare_diagnostic
                .as_ref()
                .map(|d| d.message.clone()),
            effective_https_port: observation.effective_https_port,
            checked_at: now_iso(),
        });
    }

    /// 按当前设置重建入口。
    pub async fn apply(&self, auth_key: Option<String>) {
        let mut inner = self.inner.lock().await;
        self.stop_locked(&mut inner).await;
        let config = locked(&self.config).clone();
        if !config.enabled {
            Self::kill(&mut inner.tailscaled).await;
            self.set_status(EntryStatus::new("off", ""));
            return;
        }
        self.set_status(EntryStatus::new("starting", ""));
        self.start_locked(&mut inner, &config, auth_key).await;
    }

    /// 周期巡检：等待登录完成、发现进程退出后重启、刷新状态。
    pub async fn tick(&self) {
        let mut inner = self.inner.lock().await;
        let config = locked(&self.config).clone();
        if !config.enabled {
            return;
        }
        if let Some(child) = inner.tailscaled.as_mut()
            && !matches!(child.try_wait(), Ok(None))
        {
            inner.tailscaled = None;
            inner.active = false;
        }
        if !inner.active {
            self.start_locked(&mut inner, &config, None).await;
            return;
        }
        match inner.tunnel.observe().await {
            Ok(observation) => {
                // 映射消失或 cloudflared 退出：下一轮重新建立。
                inner.active = observation.configured;
                // 节点密钥过期时映射还在，但需要重新登录：下一轮走登录流程并给出链接。
                if config.kind.is_tailscale()
                    && !observation.online
                    && self
                        .node_status()
                        .await
                        .is_ok_and(|node| node["BackendState"] != "Running")
                {
                    inner.active = false;
                    return;
                }
                self.observed(&observation);
            }
            Err(e) => self.set_status(EntryStatus::new("error", e)),
        }
    }

    pub async fn logout_tailscale(&self) -> Result<(), String> {
        let mut inner = self.inner.lock().await;
        self.stop_locked(&mut inner).await;
        if inner.tailscaled.is_some() {
            self.tailscale(&["logout"], Duration::from_secs(15)).await?;
        }
        Self::kill(&mut inner.tailscaled).await;
        let mut config = locked(&self.config).clone();
        if config.kind.is_tailscale() {
            config.enabled = false;
        }
        let bytes = serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?;
        token::save_bytes(&self.dir.join("entry.json"), &bytes)
            .map_err(|e| format!("failed to save entry settings: {e}"))?;
        // 没有运行中的 tailscaled 时无法注销，删掉节点状态达到同样效果。
        let _ = std::fs::remove_file(self.tailscale_dir().join("tailscaled.state"));
        let off = !config.enabled;
        *locked(&self.config) = config;
        if off {
            self.set_status(EntryStatus::new("off", ""));
        }
        Ok(())
    }

    pub async fn shutdown(&self) {
        let mut inner = self.inner.lock().await;
        // Tailscale 的映射留在节点状态里，下次启动直接沿用；这里只结束子进程。
        if locked(&self.config).kind == ProviderKind::CloudflareNamed {
            let _ = inner.tunnel.stop().await;
        }
        Self::kill(&mut inner.tailscaled).await;
    }

    async fn kill(child: &mut Option<Child>) {
        if let Some(mut child) = child.take() {
            let _ = child.start_kill();
            let _ = tokio::time::timeout(Duration::from_secs(5), child.wait()).await;
        }
    }

    async fn stop_locked(&self, inner: &mut Inner) {
        let _ = inner.tunnel.stop().await;
        if inner.tailscaled.is_some() {
            // 这个 tailscaled 只为本网关服务，清空全部 Serve / Funnel 映射不会影响别人。
            let _ = self
                .tailscale(&["serve", "reset"], Duration::from_secs(15))
                .await;
        }
        let _ = std::fs::remove_file(self.dir.join("tunnel-owner-v2.json"));
        inner.tunnel = TunnelManager::new(Self::profile(&self.dir));
        inner.active = false;
    }

    async fn start_locked(&self, inner: &mut Inner, config: &EntryConfig, key: Option<String>) {
        let result = if config.kind.is_tailscale() {
            self.start_tailscale(inner, config, key).await
        } else {
            self.start_cloudflare(inner, config).await
        };
        match result {
            Ok(Some(observation)) => {
                inner.active = observation.configured;
                self.observed(&observation);
            }
            Ok(None) => {}
            Err(e) => self.set_status(EntryStatus::new("error", e)),
        }
    }

    async fn start_cloudflare(
        &self,
        inner: &mut Inner,
        config: &EntryConfig,
    ) -> Result<Option<TunnelObservation>, String> {
        Self::kill(&mut inner.tailscaled).await;
        if tunnel::discover_executable("cloudflared").is_none() {
            self.set_status(EntryStatus::new(
                "unavailable",
                "cloudflared is not installed",
            ));
            return Ok(None);
        }
        let (token, tunnel_id) = self
            .stored_token()
            .ok_or("a Cloudflare tunnel token is required")?;
        let _ = inner.tunnel.stop().await;
        inner.tunnel.set_child_env(vec![(TOKEN_ENV.into(), token)]);
        let settings = self.settings(config, tunnel_id);
        inner
            .tunnel
            .start(&settings, self.port, true)
            .await
            .map(Some)
    }

    async fn start_tailscale(
        &self,
        inner: &mut Inner,
        config: &EntryConfig,
        key: Option<String>,
    ) -> Result<Option<TunnelObservation>, String> {
        if tunnel::discover_executable("tailscale").is_none()
            || tunnel::discover_executable("tailscaled").is_none()
        {
            self.set_status(EntryStatus::new(
                "unavailable",
                "Tailscale is not installed",
            ));
            return Ok(None);
        }
        self.ensure_tailscaled(inner).await?;
        let mut node = self.node_status().await?;
        if node["BackendState"] != "Running" {
            let hostname = format!("--hostname={}", self.node_name);
            if let Some(key) = key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
                // 密钥经临时文件传入，不出现在进程参数里。
                let path = self.tailscale_dir().join("authkey");
                token::save_bytes(&path, key.as_bytes())
                    .map_err(|e| format!("failed to stage the auth key: {e}"))?;
                let flag = format!("--auth-key=file:{}", path.display());
                let result = self
                    .tailscale(
                        &["up", &hostname, &flag, "--timeout=30s"],
                        Duration::from_secs(40),
                    )
                    .await;
                let _ = std::fs::remove_file(&path);
                result?;
            } else if node["AuthURL"].as_str().unwrap_or("").is_empty() {
                // 超时退出是预期行为：目的只是让 tailscaled 生成登录链接。
                let _ = self
                    .tailscale(&["up", &hostname, "--timeout=5s"], Duration::from_secs(15))
                    .await;
            }
            node = self.node_status().await?;
        }
        if node["BackendState"] != "Running" {
            let auth_url = node["AuthURL"].as_str().filter(|u| !u.is_empty());
            self.set_status(EntryStatus {
                auth_url: auth_url.map(str::to_owned),
                ..EntryStatus::new("login_required", "")
            });
            return Ok(None);
        }
        if inner.fresh {
            // 上次进程可能在切换渠道途中退出，留下旧的（例如公网）映射；先清空再按当前设置建立。
            self.tailscale(&["serve", "reset"], Duration::from_secs(15))
                .await?;
            inner.fresh = false;
        }
        let settings = self.settings(config, String::new());
        inner.tunnel.adopt_pending_owner(&settings, self.port);
        inner
            .tunnel
            .start(&settings, self.port, false)
            .await
            .map(Some)
    }

    async fn ensure_tailscaled(&self, inner: &mut Inner) -> Result<(), String> {
        if let Some(child) = inner.tailscaled.as_mut()
            && matches!(child.try_wait(), Ok(None))
        {
            return Ok(());
        }
        let exe = tunnel::discover_executable("tailscaled").ok_or("tailscaled is not installed")?;
        let dir = self.tailscale_dir();
        ensure_private_dir(&dir).map_err(|e| format!("cannot prepare {}: {e}", dir.display()))?;
        let socket = dir.join("tailscaled.sock");
        let _ = std::fs::remove_file(&socket);
        let mut cmd = tokio::process::Command::new(exe);
        // 用户态网络：不需要 TUN 设备、root 或额外的容器权限。
        cmd.arg("--tun=userspace-networking")
            .arg(format!("--statedir={}", dir.display()))
            .arg(format!("--socket={}", socket.display()))
            .arg("--port=0")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true);
        inner.tailscaled = Some(
            cmd.spawn()
                .map_err(|e| format!("tailscaled failed to start: {e}"))?,
        );
        inner.fresh = true;
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(200)).await;
            if self.node_status().await.is_ok() {
                return Ok(());
            }
        }
        Self::kill(&mut inner.tailscaled).await;
        Err("tailscaled did not become ready".into())
    }

    async fn node_status(&self) -> Result<Value, String> {
        let raw = self
            .tailscale(&["status", "--json"], Duration::from_secs(10))
            .await?;
        serde_json::from_str(&raw).map_err(|_| "cannot parse the Tailscale status".to_string())
    }

    async fn tailscale(&self, args: &[&str], limit: Duration) -> Result<String, String> {
        let exe = tunnel::discover_executable("tailscale").ok_or("Tailscale is not installed")?;
        let mut cmd = tunnel::command(&exe);
        cmd.args(args).stdin(std::process::Stdio::null());
        let out = tokio::time::timeout(limit, cmd.output())
            .await
            .map_err(|_| format!("tailscale {} timed out", args[0]))?
            .map_err(|e| format!("tailscale failed to start: {e}"))?;
        if !out.status.success() {
            let detail = String::from_utf8_lossy(&out.stderr);
            let detail = detail.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
            return Err(format!("tailscale {}: {}", args[0], detail.trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

pub(crate) fn supervise(entry: Arc<Entry>) {
    crate::rt::spawn(async move {
        entry.apply(None).await;
        loop {
            tokio::time::sleep(TICK).await;
            entry.tick().await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(value: Value) -> String {
        base64::engine::general_purpose::STANDARD.encode(value.to_string())
    }

    #[test]
    fn reads_the_tunnel_id_from_a_token_or_pasted_command() {
        let raw = token(json!({"a": "acct", "t": "1111-2222", "s": "secret"}));
        let (stored, id) =
            parse_cloudflare_token(&format!("cloudflared service install {raw}\n")).unwrap();
        assert_eq!((stored.as_str(), id.as_str()), (raw.as_str(), "1111-2222"));
        assert!(parse_cloudflare_token("not-a-token").is_err());
        assert!(parse_cloudflare_token(&token(json!({"a": "acct", "t": ""}))).is_err());
        assert!(parse_cloudflare_token("  ").is_err());
    }

    #[test]
    fn saves_settings_and_keeps_the_stored_token() {
        let dir = std::env::temp_dir().join(format!("muselink-entry-{}", std::process::id()));
        let entry = Entry::open(dir.clone(), 18791, "muselink".into()).unwrap();
        let update = |kind: &str, port: u16, hostname: &str, token: Option<String>| EntryUpdate {
            enabled: true,
            kind: serde_json::from_value(json!(kind)).unwrap(),
            https_port: port,
            hostname: hostname.into(),
            cloudflare_token: token,
            tailscale_auth_key: None,
        };
        // Funnel 只接受 443 / 8443 / 10000；Cloudflare 必须有令牌和域名。
        assert!(entry.save(&update("tailscale", 444, "", None)).is_err());
        assert!(
            entry
                .save(&update("cloudflare_named", 443, "muse.example.com", None))
                .is_err()
        );
        let raw = token(json!({"a": "acct", "t": "1111-2222", "s": "secret"}));
        entry
            .save(&update(
                "cloudflare_named",
                443,
                "Muse.Example.com",
                Some(raw.clone()),
            ))
            .unwrap();
        entry
            .save(&update("cloudflare_named", 443, "muse.example.com", None))
            .unwrap();
        let reopened = Entry::open(dir.clone(), 18791, "muselink".into()).unwrap();
        let view = reopened.view();
        assert_eq!(view["config"]["hostname"], "muse.example.com");
        assert_eq!(view["has_cloudflare_token"], true);
        assert!(!view.to_string().contains(&raw));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
