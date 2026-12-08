//! 隧道适配器。开发 profile 不调用真实工具；只撤销本应用拥有的入口。
use crate::profile::{
    Language, ProviderKind, ProviderSettings, RuntimeProfile, current_language, msg, msg_for, msgf,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::process::{Child, Command};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub enum Health {
    Up,
    Degraded,
    Down,
    Paused,
    Unknown,
    Starting,
    Stopping,
    Conflict,
}
#[derive(Debug, Clone, Serialize)]
pub struct TunnelStatus {
    pub health: Health,
    pub api_up: bool,
    pub funnel_up: bool,
    pub url: Option<String>,
    pub enabled: bool,
    pub last_check: String,
    pub note: String,
    pub api_port: u16,
    pub cloudflared_running: Option<bool>,
    pub cloudflare_diagnostic: Option<CloudflareDiagnostic>,
    pub agent_probe_at: Option<String>,
    pub public_verified: Option<bool>,
    pub agent_public_verified: Option<bool>,
    /// The port the running mapping actually serves, when a start
    /// relocated away from the configured port. None when no
    /// relocation happened (the configured port is the bound port).
    pub effective_https_port: Option<u16>,
    /// The user-configured port a relocation moved away from.
    pub relocated_from: Option<u16>,
}
impl Default for TunnelStatus {
    fn default() -> Self {
        Self {
            health: Health::Unknown,
            api_up: false,
            funnel_up: false,
            url: None,
            enabled: false,
            last_check: String::new(),
            note: msg("尚未探测", "Not probed yet", "未検出", "아직 확인되지 않음"),
            api_port: 0,
            cloudflared_running: None,
            cloudflare_diagnostic: None,
            agent_probe_at: None,
            public_verified: None,
            agent_public_verified: None,
            effective_https_port: None,
            relocated_from: None,
        }
    }
}
#[derive(Debug, Clone, Serialize, Default)]
pub struct TunnelObservation {
    pub cloudflare_diagnostic: Option<CloudflareDiagnostic>,
    pub configured: bool,
    pub online: bool,
    pub url: Option<String>,
    pub note: String,
    /// Set only when start() relocated the HTTPS port: the port the
    /// running mapping actually serves. Runtime-only: it is published
    /// through the status channel and never persisted into the provider
    /// settings or desktop.json.
    pub effective_https_port: Option<u16>,
    /// The user-configured port a relocation moved away from, when the
    /// running mapping sits on a different (effective) port. The
    /// frontend renders one localized banner from these fields.
    pub relocated_from: Option<u16>,
    #[serde(skip_serializing)]
    pub(crate) exit_detail: Option<String>,
}

impl TunnelObservation {
    pub(crate) fn simulated(owned: bool) -> Self {
        Self {
            cloudflare_diagnostic: None,
            configured: owned,
            online: owned,
            url: None,
            note: msg(
                "开发模拟连接，不创建公网入口",
                "Development simulated connection; no public entry is created",
                "開発用の模擬接続です。公開エントリは作成されません",
                "개발용 시뮬레이션 연결입니다. 공용 진입점을 생성하지 않습니다",
            ),
            effective_https_port: None,
            relocated_from: None,
            exit_detail: None,
        }
    }
}

/// Platform-specific CLI file name: Windows binaries carry `.exe`, Unix ones do not.
fn exe_file_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_owned()
    }
}

/// Normalize a caller-supplied executable name for the current platform.
/// Call sites may pass Windows-style `*.exe` names; strip the suffix on Unix.
fn platform_exe_name(name: &str) -> &str {
    if cfg!(windows) {
        name
    } else {
        name.strip_suffix(".exe").unwrap_or(name)
    }
}

/// CLI shipped inside the macOS Tailscale app bundle.
#[cfg(target_os = "macos")]
fn tailscale_app_bundle_exe() -> PathBuf {
    PathBuf::from("/Applications/Tailscale.app/Contents/MacOS/Tailscale")
}

pub fn discover_executable(name: &str) -> Option<PathBuf> {
    let name = platform_exe_name(name);
    if let Some(found) = std::env::var_os("PATH").and_then(|p| {
        std::env::split_paths(&p)
            .map(|d| d.join(name))
            .find(|p| p.is_file())
    }) {
        return Some(found);
    }
    let mut candidates = vec![];
    if name == "tailscale.exe" {
        candidates.push(PathBuf::from(r"C:\Program Files\Tailscale\tailscale.exe"));
    }
    if let Some(local) = dirs::data_local_dir() {
        candidates.push(local.join("Microsoft/WinGet/Links").join(name));
    }
    if let Some(program) = std::env::var_os("ProgramFiles") {
        let program = PathBuf::from(program);
        if name == "tailscale.exe" {
            candidates.push(program.join("Tailscale").join(name));
        }
        candidates.push(program.join("cloudflared").join(name));
        candidates.push(program.join("WinGet/Links").join(name));
        if name == "cloudflared.exe" {
            for base in [
                program.join("WinGet/Packages"),
                dirs::data_local_dir()
                    .unwrap_or_default()
                    .join("Microsoft/WinGet/Packages"),
            ] {
                if let Ok(entries) = std::fs::read_dir(base) {
                    for entry in entries.flatten().filter(|e| {
                        e.file_name()
                            .to_string_lossy()
                            .starts_with("Cloudflare.cloudflared_")
                    }) {
                        candidates.push(entry.path().join(name));
                    }
                }
            }
        }
    }
    if name == "tailscale.exe"
        && let Some(program_x86) = std::env::var_os("ProgramFiles(x86)")
    {
        candidates.push(PathBuf::from(program_x86).join("Tailscale").join(name));
    }
    if cfg!(unix) {
        if let Some(home) = dirs::home_dir() {
            candidates.push(home.join(".local/bin").join(name));
        }
        // Apple Silicon Homebrew lives here; GUI apps start with a minimal
        // PATH that does not include it, so PATH lookup alone misses brew
        // installs of tailscale / cloudflared.
        candidates.push(PathBuf::from("/opt/homebrew/bin").join(name));
        candidates.push(PathBuf::from("/usr/local/bin").join(name));
        candidates.push(PathBuf::from("/usr/bin").join(name));
    }
    // The macOS Tailscale app keeps its CLI inside the bundle under a
    // capitalised file name; treat it like the Windows Program Files
    // special case above.
    #[cfg(target_os = "macos")]
    if name == "tailscale" {
        candidates.push(tailscale_app_bundle_exe());
    }
    candidates.into_iter().find(|p| p.is_file())
}
/// 服务版自带的 tailscaled 使用数据目录内的套接字；设置后每次调用 tailscale CLI 都指向它。
static TAILSCALE_SOCKET: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

#[cfg(feature = "server")]
pub(crate) fn use_tailscale_socket(path: PathBuf) {
    let _ = TAILSCALE_SOCKET.set(path);
}

pub fn command(exe: &std::path::Path) -> Command {
    let mut native = std::process::Command::new(exe);
    if let Some(socket) = TAILSCALE_SOCKET.get()
        && exe.file_stem().is_some_and(|name| name == "tailscale")
    {
        let mut flag = std::ffi::OsString::from("--socket=");
        flag.push(socket);
        native.arg(flag);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        native.creation_flags(0x08000000);
    }
    let mut cmd = Command::from(native);
    cmd.kill_on_drop(true);
    cmd
}
fn summarize_cli_error(stderr: &str, stdout: &str) -> String {
    // Keep up to three non-empty lines so Tailscale Funnel's one-time
    // authorization URL (usually printed after the first explanation line)
    // stays visible in the surfaced error.
    let source = if stderr.trim().is_empty() {
        stdout
    } else {
        stderr
    };
    let lines: Vec<&str> = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(3)
        .collect();
    if lines.is_empty() {
        msg(
            "请检查工具登录与权限",
            "Check the tool sign-in and permissions",
            "ツールのサインイン状態と権限を確認してください",
            "도구의 로그인 상태와 권한을 확인하세요",
        )
    } else {
        lines.join(" / ").chars().take(400).collect()
    }
}

fn parse_tailscale_json(
    exe: Option<&std::path::Path>,
    raw: &str,
    label: &str,
) -> Result<Value, String> {
    serde_json::from_str(raw).map_err(|_| {
        let preview: String = raw
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(120)
            .collect();
        let output = if preview.is_empty() {
            msg("空输出", "empty output", "出力なし", "빈 출력")
        } else {
            preview
        };
        match exe {
            Some(path) => msgf(
                "{}（工具：{}，输出：{}）",
                "{} (tool: {}, output: {})",
                "{}（ツール: {}、出力: {}）",
                "{}(도구: {}, 출력: {})",
                &[&label, &path.display(), &output],
            ),
            None => msgf(
                "{}（输出：{}）",
                "{} (output: {})",
                "{}（出力: {}）",
                "{}(출력: {})",
                &[&label, &output],
            ),
        }
    })
}

const CLI_READ_TIMEOUT: Duration = Duration::from_secs(15);
const CLI_WRITE_TIMEOUT: Duration = Duration::from_secs(90);
const CLI_CLOUDFLARE_WRITE_TIMEOUT: Duration = Duration::from_secs(30);

fn cli_timeout_for_args(args: &[&str]) -> Duration {
    match args {
        ["serve" | "funnel", second, ..] if *second != "status" => CLI_WRITE_TIMEOUT,
        ["tunnel", "create" | "route", ..] => CLI_CLOUDFLARE_WRITE_TIMEOUT,
        _ => CLI_READ_TIMEOUT,
    }
}

fn summarize_cli_subcommand(args: &[&str]) -> String {
    match args {
        ["serve" | "funnel", rest @ ..] => {
            let mut parts = vec![args[0]];
            for arg in rest {
                if *arg == "status"
                    || *arg == "--json"
                    || *arg == "--bg"
                    || *arg == "off"
                    || arg.starts_with("--https=")
                {
                    parts.push(arg);
                }
            }
            parts.join(" ")
        }
        ["status", "--json"] => "status --json".into(),
        ["tunnel", "route", "dns", ..] => "tunnel route dns".into(),
        ["tunnel", sub, ..] => format!("tunnel {sub}"),
        [first, ..] => (*first).to_string(),
        [] => String::new(),
    }
}

fn format_cli_timeout_error(args: &[&str], timeout: Duration) -> String {
    let subcommand = summarize_cli_subcommand(args);
    let secs = timeout.as_secs();
    if subcommand.is_empty() {
        crate::profile::msgf(
            "命令超时（等待 {} 秒），子进程已取消",
            "Command timed out (waited {} seconds); the child process was cancelled",
            "コマンドがタイムアウトしました（{} 秒待機）。子プロセスはキャンセルされました",
            "명령 시간이 초과되었습니다({}초 대기). 하위 프로세스가 취소되었습니다",
            &[&secs],
        )
    } else {
        crate::profile::msgf(
            "命令超时（{}，等待 {} 秒），子进程已取消",
            "Command timed out ({}, waited {} seconds); the child process was cancelled",
            "コマンドがタイムアウトしました（{}、{} 秒待機）。子プロセスはキャンセルされました",
            "명령 시간이 초과되었습니다({}, {}초 대기). 하위 프로세스가 취소되었습니다",
            &[&subcommand, &secs],
        )
    }
}

pub async fn run_cli(exe: &std::path::Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = command(exe);
    cmd.args(args);
    let timeout = cli_timeout_for_args(args);
    let out = tokio::time::timeout(timeout, cmd.output())
        .await
        .map_err(|_| format_cli_timeout_error(args, timeout))?
        .map_err(|e| {
            msgf(
                "工具启动失败：{}",
                "Failed to start the tool: {}",
                "ツールの起動に失敗しました: {}",
                "도구를 시작하지 못했습니다: {}",
                &[&e.kind()],
            )
        })?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        return Err(msgf(
            "工具退出码 {}：{}",
            "Tool exit code {}: {}",
            "ツール終了コード {}: {}",
            "도구 종료 코드 {}: {}",
            &[
                &format!("{:?}", out.status.code()),
                &summarize_cli_error(&stderr, &stdout),
            ],
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Owner {
    port: u16,
    provider: ProviderKind,
    https_port: u16,
    mapping: Option<Value>,
}

#[derive(Debug, PartialEq)]
enum TunnelUse {
    Idle,
    ManagedChild,
    Borrowed,
    Created(Value),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TunnelStopOutcome {
    Stopped,
    PreservedBorrowed,
    PreservedExternal,
}

#[derive(Clone, Debug, Serialize)]
pub struct CloudflareDiagnostic {
    pub(crate) message: String,
    time: String,
}

#[derive(Default)]
struct CloudflareOutput {
    port: u16,
    diagnostic: Option<CloudflareDiagnostic>,
    last_error_line: Option<String>,
    last_line: Option<String>,
    /// Language snapshotted when the output reader started, so lines
    /// classified later (after pipe awaits) speak one language.
    language: Language,
}

fn sanitize_cloudflare_line(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|ch| !ch.is_control() || *ch == ' ' || *ch == '\t')
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }
    let (sanitized, _) = crate::core::audit::sanitize_diagnostic_text(&collapsed, true, 200);
    let trimmed = sanitized.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn is_cloudflare_error_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    [
        "err",
        "fail",
        "fatal",
        "panic",
        "unable",
        "refused",
        "denied",
        "invalid",
        "timeout",
        "unauthorized",
        "forbidden",
        "not found",
        "no such",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

impl CloudflareOutput {
    fn observe_line(&mut self, line: &[u8]) {
        let line = String::from_utf8_lossy(line);
        if let Some((_, suffix)) = line.split_once("Starting metrics server on 127.0.0.1:")
            && let Some((number, _)) = suffix.split_once("/metrics")
            && let Ok(port) = number.parse::<u16>()
        {
            self.port = port;
            return;
        }
        if let Some(clean) = sanitize_cloudflare_line(&line) {
            if is_cloudflare_error_line(&line) {
                self.last_error_line = Some(clean.clone());
            }
            self.last_line = Some(clean);
        }
        let message = if line.contains("Unable to reach the origin service") {
            msg_for(
                self.language,
                "Cloudflare 无法连接本地服务",
                "Cloudflare cannot reach the local service",
                "Cloudflare がローカルサービスに接続できません",
                "Cloudflare가 로컬 서비스에 연결할 수 없습니다",
            )
        } else if line.contains("no such host") || line.contains("failed to resolve") {
            msg_for(
                self.language,
                "Cloudflare 域名解析失败",
                "Cloudflare domain resolution failed",
                "Cloudflare のドメイン解決に失敗しました",
                "Cloudflare 도메인 이름 확인에 실패했습니다",
            )
        } else if line.contains("Failed to serve tunnel connection")
            || line.contains("failed to dial to edge")
        {
            msg_for(
                self.language,
                "Cloudflare 边缘连接失败",
                "Cloudflare edge connection failed",
                "Cloudflare エッジ接続に失敗しました",
                "Cloudflare 에지 연결에 실패했습니다",
            )
        } else {
            return;
        };
        self.diagnostic = Some(CloudflareDiagnostic {
            message,
            time: crate::core::audit::now_iso(),
        });
    }

    fn summarize_exit(&self, status: Option<std::process::ExitStatus>) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(status) = status {
            if let Some(code) = status.code() {
                parts.push(format!("exit={code}"));
            } else {
                parts.push("exit=signal".into());
            }
        }
        if let Some(detail) = self
            .last_error_line
            .as_deref()
            .or(self.last_line.as_deref())
        {
            parts.push(format!("detail=\"{detail}\""));
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }
}

// Keep one timestamped category and a sanitized error tail per child. Raw lines may contain private URLs or tokens.
async fn read_cloudflare_output(
    mut pipe: impl tokio::io::AsyncRead + Unpin,
    output: Arc<Mutex<CloudflareOutput>>,
) {
    use tokio::io::AsyncReadExt;
    output.lock().unwrap().language = current_language();
    let mut buf = [0u8; 1024];
    let mut line = Vec::new();
    while let Ok(n) = pipe.read(&mut buf).await {
        if n == 0 {
            break;
        }
        for &byte in &buf[..n] {
            if byte == b'\n' {
                output
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .observe_line(&line);
                line.clear();
            } else if line.len() < 2048 {
                line.push(byte);
            }
        }
    }
    if !line.is_empty() {
        output
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .observe_line(&line);
    }
}

fn find_http_header_end(bytes: &[u8]) -> Option<usize> {
    bytes
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|pos| pos + 4)
}

fn parse_http_content_length(header_text: &str) -> Option<usize> {
    header_text.lines().skip(1).find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("content-length")
            .then(|| value.trim().parse::<usize>().ok())
            .flatten()
    })
}

fn is_http_chunked(header_text: &str) -> bool {
    header_text.lines().skip(1).any(|line| {
        let Some((name, value)) = line.split_once(':') else {
            return false;
        };
        name.trim().eq_ignore_ascii_case("transfer-encoding")
            && value.to_ascii_lowercase().contains("chunked")
    })
}

fn decode_http_chunked(mut raw: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line_end = raw.windows(2).position(|w| w == b"\r\n")?;
        let size_str = std::str::from_utf8(&raw[..line_end]).ok()?;
        let size_hex = size_str.split(';').next()?.trim();
        let size = usize::from_str_radix(size_hex, 16).ok()?;
        raw = &raw[line_end + 2..];
        if size == 0 {
            return Some(out);
        }
        if raw.len() < size + 2 || &raw[size..size + 2] != b"\r\n" {
            return None;
        }
        out.extend_from_slice(&raw[..size]);
        raw = &raw[size + 2..];
    }
}

async fn edge_ready(port: u16) -> bool {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    if port == 0 {
        return false;
    }
    const MAX_READY_BYTES: usize = 8192;
    tokio::time::timeout(Duration::from_millis(1500), async {
        let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .ok()?;
        let req =
            format!("GET /ready HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        tcp.write_all(req.as_bytes()).await.ok()?;
        tcp.flush().await.ok()?;
        let mut bytes = Vec::with_capacity(512);
        let mut chunk = [0u8; 1024];
        let mut header_end: Option<usize> = None;
        let mut expected_total: Option<usize> = None;
        let mut chunked = false;
        while bytes.len() < MAX_READY_BYTES {
            let to_read = (MAX_READY_BYTES - bytes.len()).min(chunk.len());
            let n = tcp.read(&mut chunk[..to_read]).await.ok()?;
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&chunk[..n]);
            if header_end.is_none()
                && let Some(end) = find_http_header_end(&bytes)
            {
                header_end = Some(end);
                let header_text = String::from_utf8_lossy(&bytes[..end]);
                chunked = is_http_chunked(&header_text);
                if let Some(len) = parse_http_content_length(&header_text) {
                    expected_total = end.checked_add(len);
                }
            }
            if let Some(total) = expected_total
                && bytes.len() >= total
            {
                break;
            }
            if chunked
                && let Some(end) = header_end
                && decode_http_chunked(&bytes[end..]).is_some()
            {
                break;
            }
        }
        let end = header_end.or_else(|| find_http_header_end(&bytes))?;
        let head = std::str::from_utf8(&bytes[..end]).ok()?;
        if head.lines().next()?.split_whitespace().nth(1) != Some("200") {
            return Some(false);
        }
        let raw_body = &bytes[end..];
        let body: std::borrow::Cow<'_, [u8]> = if chunked {
            std::borrow::Cow::Owned(decode_http_chunked(raw_body)?)
        } else if let Some(len) = parse_http_content_length(head) {
            if raw_body.len() < len {
                return Some(false);
            }
            std::borrow::Cow::Borrowed(&raw_body[..len])
        } else {
            std::borrow::Cow::Borrowed(raw_body)
        };
        let reply: Value = serde_json::from_slice(&body).ok()?;
        Some(reply["readyConnections"].as_u64()? > 0)
    })
    .await
    .ok()
    .flatten()
    .unwrap_or(false)
}

#[cfg(test)]
type TestCli = Box<dyn Fn(&[&str]) -> Result<String, String> + Send + Sync>;

pub struct TunnelManager {
    #[cfg(test)]
    pub(crate) test_cli: Option<TestCli>,
    profile: RuntimeProfile,
    cloudflare_output: Arc<Mutex<CloudflareOutput>>,
    last_cloudflare_diagnostic: Option<CloudflareDiagnostic>,
    pub(crate) configuration_conflict: bool,
    child: Option<Child>,
    #[cfg(windows)]
    child_job: Option<crate::core::job::ChildJob>,
    usage: TunnelUse,
    port: u16,
    current: ProviderSettings,
    /// 传给 cloudflared 子进程的环境变量（服务版用它传入隧道令牌，不经命令行）。
    child_env: Vec<(String, String)>,
    /// Last relocation (the configured port a start moved away from),
    /// kept until the tunnel stops, so observe() can state it.
    relocated_from: Option<u16>,
}
impl TunnelManager {
    pub fn new(profile: RuntimeProfile) -> Self {
        Self {
            profile,
            cloudflare_output: Default::default(),
            last_cloudflare_diagnostic: None,
            configuration_conflict: false,
            child: None,
            #[cfg(windows)]
            child_job: None,
            #[cfg(test)]
            test_cli: None,
            usage: TunnelUse::Idle,
            port: 0,
            current: ProviderSettings::default(),
            child_env: Vec::new(),
            relocated_from: None,
        }
    }
    #[cfg(feature = "server")]
    pub(crate) fn set_child_env(&mut self, env: Vec<(String, String)>) {
        self.child_env = env;
    }
    fn owner_path(&self) -> PathBuf {
        self.profile.home.join("tunnel-owner-v2.json")
    }
    fn remember(
        &self,
        settings: &ProviderSettings,
        port: u16,
        mapping: Option<Value>,
    ) -> Result<(), String> {
        crate::core::storage::atomic_write(
            &self.owner_path(),
            &serde_json::to_vec(&Owner {
                port,
                mapping,
                provider: settings.kind.clone(),
                https_port: settings.effective_https_port(),
            })
            .map_err(|e| e.to_string())?,
        )
        .map_err(|_| {
            msg(
                "不能保存隧道归属，已拒绝修改入口",
                "Could not save the tunnel ownership record; changing the entry was refused",
                "トンネル所有記録を保存できなかったため、エントリの変更を拒否しました",
                "터널 소유 기록을 저장하지 못해 진입점 변경을 거부했습니다",
            )
        })
    }
    async fn tailscale_cli(&self, args: &[&str]) -> Result<String, String> {
        #[cfg(test)]
        if let Some(cli) = &self.test_cli {
            return cli(args);
        }
        let exe = discover_executable(&exe_file_name("tailscale")).ok_or(msg(
            "未检测到 Tailscale，请先安装并登录",
            "Tailscale was not detected; install it and sign in first",
            "Tailscale が検出されませんでした。先にインストールしてサインインしてください",
            "Tailscale이 감지되지 않았습니다. 먼저 설치하고 로그인하세요",
        ))?;
        run_cli(&exe, args).await
    }
    async fn tailscale_exe_for_diagnostics(&self) -> Option<PathBuf> {
        #[cfg(test)]
        if self.test_cli.is_some() {
            return None;
        }
        discover_executable(&exe_file_name("tailscale"))
    }
    async fn mapping_status(&self, mode: &str) -> Result<Value, String> {
        let exe = self.tailscale_exe_for_diagnostics().await;
        let raw = self.tailscale_cli(&[mode, "status", "--json"]).await?;
        parse_tailscale_json(
            exe.as_deref(),
            &raw,
            &msg(
                "无法解析 Tailscale 配置，未改变入口",
                "Could not parse the Tailscale configuration; the entry was not changed",
                "Tailscale 設定を解析できなかったため、エントリは変更されていません",
                "Tailscale 구성을 구문 분석하지 못해 진입점을 변경하지 않았습니다",
            ),
        )
    }
    async fn verify_tailscale_https_ready(&self) -> Result<(), String> {
        let exe = self.tailscale_exe_for_diagnostics().await;
        let raw = self.tailscale_cli(&["status", "--json"]).await?;
        let node = parse_tailscale_json(
            exe.as_deref(),
            &raw,
            &msg(
                "节点状态解析失败",
                "Failed to parse the node status",
                "ノード状態の解析に失敗しました",
                "노드 상태를 구문 분석하지 못했습니다",
            ),
        )?;
        check_tailscale_https_ready(&node)
    }
    fn forget_owner(&self) -> Result<(), String> {
        match std::fs::remove_file(self.owner_path()) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result.map_err(|_| {
                msg(
                    "入口已停止，但归属记录清理失败",
                    "The entry was stopped, but cleaning up the ownership record failed",
                    "エントリは停止しましたが、所有記録の削除に失敗しました",
                    "진입점은 중지되었지만 소유 기록 정리에 실패했습니다",
                )
            }),
        }
    }
    pub async fn start(
        &mut self,
        settings: &ProviderSettings,
        port: u16,
        pin_https_port: bool,
    ) -> Result<TunnelObservation, String> {
        if self.profile.is_development() {
            self.relocated_from = None;
            self.current = settings.clone();
            self.port = port;
            self.usage = TunnelUse::ManagedChild;
            return self.observe().await;
        }
        self.configuration_conflict = false;
        self.relocated_from = None;
        validate_provider(settings).inspect_err(|_| self.configuration_conflict = true)?;
        let mut created_here = false;
        let mut relocated_port: Option<u16> = None;
        match settings.kind {
            ProviderKind::Tailscale | ProviderKind::TailscaleServe => {
                let configured_port = settings.effective_https_port();
                let funnel = settings.kind == ProviderKind::Tailscale;
                let mode = if funnel { "funnel" } else { "serve" };
                let cfg = self.mapping_status(mode).await?;
                // A configured port already mapped by something else is
                // not a dead end: relocate to the next usable candidate
                // and serve there. The winner is published through the
                // observation. A pinned start (a locally confirmed
                // switch) takes no relocation: the confirmed port is
                // used as-is, and a foreign mapping on it surfaces as
                // a conflict error from matching_mapping below.
                let mut effective_settings = settings.clone();
                let https_port = if pin_https_port {
                    configured_port
                } else {
                    match relocate_https_port(&cfg, port, configured_port, funnel) {
                        Ok(chosen) => {
                            if chosen != configured_port {
                                self.relocated_from = Some(configured_port);
                                relocated_port = Some(chosen);
                                effective_settings.https_port = chosen;
                            }
                            chosen
                        }
                        Err(error) => {
                            self.configuration_conflict = true;
                            return Err(error);
                        }
                    }
                };
                let existing = matching_mapping(&cfg, port, https_port, funnel)
                    .inspect_err(|_| self.configuration_conflict = true)?;
                self.current = effective_settings.clone();
                self.port = port;
                if let Some(mapping) = existing {
                    if self.usage != TunnelUse::Created(mapping) {
                        if matches!(self.usage, TunnelUse::Created(_)) {
                            self.forget_owner()?;
                        }
                        self.usage = TunnelUse::Borrowed;
                    }
                } else {
                    self.verify_tailscale_https_ready()
                        .await
                        .inspect_err(|_| self.configuration_conflict = true)?;
                    self.usage = TunnelUse::Idle;
                    self.remember(&effective_settings, port, None)?;
                    let flag = format!("--https={https_port}");
                    self.tailscale_cli(&[mode, "--bg", &flag, &port.to_string()])
                        .await?;
                    let after = self.mapping_status(mode).await?;
                    let mapping = matching_mapping(&after, port, https_port, funnel)?
                        .ok_or(msg("无法确认新建隧道映射，已保留现场配置", "Could not confirm the new tunnel mapping; the existing configuration was kept", "新しいトンネルマッピングを確認できなかったため、既存の設定を保持しました", "새 터널 매핑을 확인하지 못해 기존 구성을 유지했습니다"))?;
                    created_here = true;
                    self.usage = TunnelUse::Created(mapping.clone());
                    if let Err(error) = self.remember(&effective_settings, port, Some(mapping)) {
                        self.stop().await?;
                        return Err(error);
                    }
                }
            }
            ProviderKind::CloudflareNamed => {
                let exe = discover_executable(&exe_file_name("cloudflared")).ok_or(msg(
                    "未检测到 cloudflared，请先安装",
                    "cloudflared was not detected; install it first",
                    "cloudflared が検出されませんでした。先にインストールしてください",
                    "cloudflared가 감지되지 않았습니다. 먼저 설치하세요",
                ))?;
                self.start_cloudflared(&exe, settings, port)?;
                // Give cloudflared a short window to publish its local readiness port
                // and establish an initial edge connection before reporting status.
                self.wait_cloudflare_ready(Duration::from_secs(3)).await;
            }
        }
        let mut observed = self.observe().await;
        if let (Ok(observation), Some(chosen)) = (&mut observed, relocated_port)
            && observation.configured
        {
            observation.effective_https_port = Some(chosen);
        }
        if observed.is_err() && created_here {
            self.stop().await?;
        }
        observed
    }
    fn start_cloudflared(
        &mut self,
        exe: &std::path::Path,
        settings: &ProviderSettings,
        port: u16,
    ) -> Result<(), String> {
        let mut cmd = command(exe);
        cmd.arg("tunnel").arg("--no-autoupdate").args([
            // The metrics listener announces its assigned port at Info.
            "--loglevel",
            "info",
            "--metrics",
            "127.0.0.1:0",
            "--url",
            &format!("http://127.0.0.1:{port}"),
            "run",
            &settings.tunnel_id,
        ]);
        cmd.envs(self.child_env.iter().map(|(k, v)| (k, v)));
        cmd.stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| {
            msgf(
                "cloudflared 启动失败：{}",
                "cloudflared failed to start: {}",
                "cloudflared の起動に失敗しました: {}",
                "cloudflared를 시작하지 못했습니다: {}",
                &[&e.kind()],
            )
        })?;
        #[cfg(windows)]
        {
            match crate::core::job::ChildJob::attach_tokio(&child) {
                Ok(job) => self.child_job = Some(job),
                Err(_) => {
                    let _ = child.start_kill();
                    return Err(msg(
                        "无法建立隧道子进程退出保护，已取消启动",
                        "Could not set up exit protection for the tunnel child process; start was cancelled",
                        "トンネル子プロセスの終了保護を設定できなかったため、起動をキャンセルしました",
                        "터널 하위 프로세스 종료 보호를 설정하지 못해 시작을 취소했습니다",
                    ));
                }
            }
        }
        self.cloudflare_output = Default::default();
        if let Some(stdout) = child.stdout.take() {
            tokio::spawn(read_cloudflare_output(
                stdout,
                self.cloudflare_output.clone(),
            ));
        }
        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(read_cloudflare_output(
                stderr,
                self.cloudflare_output.clone(),
            ));
        }
        self.child = Some(child);
        self.current = settings.clone();
        self.port = port;
        self.usage = TunnelUse::ManagedChild;
        Ok(())
    }
    async fn wait_cloudflare_ready(&mut self, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        loop {
            let exited = self
                .child
                .as_mut()
                .is_none_or(|child| !matches!(child.try_wait(), Ok(None)));
            if exited {
                return;
            }
            let port = self
                .cloudflare_output
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .port;
            if port != 0 && edge_ready(port).await {
                return;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return;
            }
            tokio::time::sleep(remaining.min(Duration::from_millis(150))).await;
        }
    }
    pub async fn stop(&mut self) -> Result<TunnelStopOutcome, String> {
        if self.profile.is_development() {
            self.usage = TunnelUse::Idle;
            return Ok(TunnelStopOutcome::Stopped);
        }
        if let Some(mut child) = self.child.take() {
            let _ = child.start_kill();
            if tokio::time::timeout(Duration::from_secs(3), child.wait())
                .await
                .is_err()
            {
                self.child = Some(child);
                return Err(msg(
                    "隧道子进程停止超时，文件服务将单独停止",
                    "Stopping the tunnel child process timed out; the file service will stop separately",
                    "トンネル子プロセスの停止がタイムアウトしました。ファイルサービスは個別に停止します",
                    "터널 하위 프로세스 중지가 시간 초과되었습니다. 파일 서비스는 별도로 중지됩니다",
                ));
            }
        }
        #[cfg(windows)]
        {
            self.child_job.take();
        }
        self.cloudflare_output = Default::default();
        self.last_cloudflare_diagnostic = None;
        self.configuration_conflict = false;
        let outcome = match &self.usage {
            TunnelUse::Borrowed => TunnelStopOutcome::PreservedBorrowed,
            TunnelUse::Created(expected) => {
                let https_port = self.current.effective_https_port();
                let funnel = self.current.kind == ProviderKind::Tailscale;
                let mode = if funnel { "funnel" } else { "serve" };
                let cfg = self.mapping_status(mode).await?;
                let outcome = match matching_mapping(&cfg, self.port, https_port, funnel) {
                    Ok(Some(current)) if &current == expected => {
                        self.tailscale_cli(&[mode, &format!("--https={https_port}"), "off"])
                            .await?;
                        TunnelStopOutcome::Stopped
                    }
                    Ok(None) => TunnelStopOutcome::Stopped,
                    Ok(Some(_)) | Err(_) => TunnelStopOutcome::PreservedExternal,
                };
                self.forget_owner()?;
                outcome
            }
            TunnelUse::Idle | TunnelUse::ManagedChild => TunnelStopOutcome::Stopped,
        };
        self.usage = TunnelUse::Idle;
        self.relocated_from = None;
        Ok(outcome)
    }
    /// Apply the manager's active relocation metadata onto an observation
    /// built elsewhere (e.g. the supervisor's standalone probe): the
    /// structured fields only. The note is never rewritten here; the
    /// frontend renders one localized banner from these fields.
    pub(crate) fn apply_relocation_metadata(&self, observation: &mut TunnelObservation) {
        let Some(from) = self.relocated_from else {
            return;
        };
        let effective = self.current.effective_https_port();
        if !observation.configured || effective == from {
            return;
        }
        observation.relocated_from = Some(from);
        observation.effective_https_port = Some(effective);
    }

    #[cfg(test)]
    pub(crate) fn set_relocation_for_test(&mut self, from: u16, effective_port: u16) {
        self.relocated_from = Some(from);
        self.current.https_port = effective_port;
    }

    pub async fn observe(&mut self) -> Result<TunnelObservation, String> {
        let lang = current_language();
        if self.profile.is_development() {
            return Ok(TunnelObservation::simulated(self.usage != TunnelUse::Idle));
        }
        #[cfg(test)]
        if self.test_cli.is_some() && self.current.kind.is_tailscale() {
            let funnel = self.current.kind == ProviderKind::Tailscale;
            let cfg = self
                .mapping_status(if funnel { "funnel" } else { "serve" })
                .await?;
            let mut observation = evaluate_tailscale_status(
                &cfg,
                true,
                self.port,
                self.current.effective_https_port(),
                funnel,
            );
            self.apply_relocation_metadata(&mut observation);
            return Ok(observation);
        }
        let https_port = self.current.effective_https_port();
        let mut result = match self.current.kind {
            ProviderKind::Tailscale => observe_tailscale(self.port, https_port).await,
            ProviderKind::TailscaleServe => observe_tailscale_serve(self.port, https_port).await,
            ProviderKind::CloudflareNamed => {
                let (running, exit_status) = match self.child.as_mut() {
                    Some(child) => {
                        match child.try_wait().map_err(|_| {
                            msg_for(
                                lang,
                                "无法检查 cloudflared 进程",
                                "Could not check the cloudflared process",
                                "cloudflared プロセスを確認できませんでした",
                                "cloudflared 프로세스를 확인하지 못했습니다",
                            )
                        })? {
                            None => (true, None),
                            Some(status) => (false, Some(status)),
                        }
                    }
                    None => (false, None),
                };
                let (port, diagnostic, exit_detail) = {
                    let output = self
                        .cloudflare_output
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    let detail = (!running)
                        .then(|| output.summarize_exit(exit_status))
                        .flatten();
                    (output.port, output.diagnostic.clone(), detail)
                };
                if let Some(diagnostic) = diagnostic {
                    self.last_cloudflare_diagnostic = Some(diagnostic);
                }
                let ready = running && edge_ready(port).await;
                if ready {
                    self.last_cloudflare_diagnostic = None;
                    self.cloudflare_output
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .diagnostic = None;
                }
                let url = Some(format!("https://{}", self.current.hostname));
                Ok(TunnelObservation {
                    cloudflare_diagnostic: self.last_cloudflare_diagnostic.clone(),
                    configured: running,
                    online: ready,
                    url,
                    note: if ready {
                        msg_for(
                            lang,
                            "Cloudflare 边缘连接已就绪",
                            "The Cloudflare edge connection is ready",
                            "Cloudflare エッジ接続の準備が完了しました",
                            "Cloudflare 에지 연결이 준비되었습니다",
                        )
                    } else if running {
                        msg_for(
                            lang,
                            "cloudflared 正在运行，等待边缘连接就绪",
                            "cloudflared is running; waiting for the edge connection",
                            "cloudflared は実行中です。エッジ接続の準備完了を待っています",
                            "cloudflared가 실행 중입니다. 에지 연결 준비를 기다리고 있습니다",
                        )
                    } else {
                        msg_for(
                            lang,
                            "隧道进程已退出",
                            "The tunnel process has exited",
                            "トンネルプロセスが終了しました",
                            "터널 프로세스가 종료되었습니다",
                        )
                    },
                    effective_https_port: None,
                    relocated_from: None,
                    exit_detail,
                })
            }
        };
        if let Ok(observation) = &mut result {
            self.apply_relocation_metadata(observation);
        }
        result
    }
    pub fn adopt_pending_owner(&mut self, settings: &ProviderSettings, port: u16) {
        self.port = port;
        self.current = settings.clone();
        if let Ok(raw) = std::fs::read(self.owner_path())
            && let Ok(owner) = serde_json::from_slice::<Owner>(&raw)
            && owner.provider == settings.kind
            && owner.port == port
            && owner.https_port == settings.effective_https_port()
        {
            if let Some(mapping) = owner.mapping {
                self.usage = TunnelUse::Created(mapping);
            }
        }
    }
    pub fn is_owned(&self) -> bool {
        matches!(self.usage, TunnelUse::Created(_) | TunnelUse::ManagedChild)
    }
    pub fn is_borrowed(&self) -> bool {
        self.usage == TunnelUse::Borrowed
    }
    pub(crate) fn live_tailscale_target(&self, port: u16) -> Option<(ProviderKind, u16)> {
        (self.usage != TunnelUse::Idle && self.current.kind.is_tailscale() && self.port == port)
            .then(|| {
                (
                    self.current.kind.clone(),
                    self.current.effective_https_port(),
                )
            })
    }
}

/// When the configured HTTPS port cannot be used, pick the next usable
/// one instead of failing the start. A candidate is usable when
/// matching_mapping accepts it: Ok(None) means free, Ok(Some) means the
/// mapping already targets this app; Err means a foreign or conflicting
/// structure owns the port, so the ladder advances. Funnel only accepts
/// 443, 8443, and 10000 (the same set validate_provider encodes, a
/// Tailscale platform constraint), so its ladder is exactly that set,
/// configured port first. Serve accepts any port, so its ladder walks
/// +1 from the configured port, ten candidates, skipping 443 (the
/// funnel port in this same app: stepping onto it would invite exactly
/// the conflict this relocation exists to avoid).
fn relocate_https_port(
    cfg: &Value,
    local_port: u16,
    configured: u16,
    funnel: bool,
) -> Result<u16, String> {
    let candidates: Vec<u16> = if funnel {
        let mut ordered: Vec<u16> = Vec::new();
        if matches!(configured, 443 | 8443 | 10000) {
            ordered.push(configured);
        }
        for port in [8443u16, 443, 10000] {
            if !ordered.contains(&port) {
                ordered.push(port);
            }
        }
        ordered
    } else {
        (0..10u32)
            .filter_map(|offset| {
                let candidate = configured as u32 + offset;
                if candidate > u16::MAX as u32 || (offset > 0 && candidate == 443) {
                    None
                } else {
                    Some(candidate as u16)
                }
            })
            .collect()
    };
    for candidate in candidates {
        if matching_mapping(cfg, local_port, candidate, funnel).is_ok() {
            return Ok(candidate);
        }
    }
    if funnel {
        Err(msg(
            "Funnel 合法端口 443、8443 与 10000 均被占用或结构冲突，无法自动重定位",
            "All valid Funnel ports (443, 8443, and 10000) are occupied or have conflicting mappings; could not relocate automatically",
            "Funnel で使用可能なポート（443・8443・10000）はすべて使用中または構成が競合しているため、自動リロケーションできません",
            "사용 가능한 Funnel 포트(443, 8443, 10000)가 모두 사용 중이거나 구성이 충돌하여 자동으로 재배치할 수 없습니다",
        ))
    } else {
        Err(msgf(
            "从 HTTPS 端口 {} 起连续 10 个候选端口均被占用或结构冲突，无法自动重定位",
            "All 10 candidate HTTPS ports starting from {} are occupied or have conflicting mappings; could not relocate automatically",
            "HTTPS ポート {} から連続する 10 個の候補ポートがすべて使用中または構成が競合しているため、自動リロケーションできません",
            "HTTPS 포트 {}부터 연속된 10개의 후보 포트가 모두 사용 중이거나 구성이 충돌하여 자동으로 재배치할 수 없습니다",
            &[&configured],
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TailscalePreflightState {
    NotInstalled,
    LoggedOut,
    HttpsDisabled,
    Ready,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TailscalePreflight {
    pub state: TailscalePreflightState,
    pub backend_state: Option<String>,
    pub checked_at: String,
}

fn has_valid_cert_domain(node: &Value) -> bool {
    node.get("CertDomains")
        .and_then(Value::as_array)
        .is_some_and(|domains| {
            domains
                .iter()
                .any(|entry| entry.as_str().is_some_and(|d| !d.trim().is_empty()))
        })
}

pub fn evaluate_tailscale_preflight(node: &Value) -> TailscalePreflight {
    let backend_state = node
        .get("BackendState")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let state = if backend_state.as_deref().is_some_and(|s| s != "Running") {
        TailscalePreflightState::LoggedOut
    } else if !has_valid_cert_domain(node) {
        TailscalePreflightState::HttpsDisabled
    } else {
        TailscalePreflightState::Ready
    };
    TailscalePreflight {
        state,
        backend_state,
        checked_at: crate::core::audit::now_iso(),
    }
}

pub async fn probe_tailscale_preflight() -> TailscalePreflight {
    let Some(exe) = discover_executable(&exe_file_name("tailscale")) else {
        return TailscalePreflight {
            state: TailscalePreflightState::NotInstalled,
            backend_state: None,
            checked_at: crate::core::audit::now_iso(),
        };
    };
    let Ok(raw) = run_cli(&exe, &["status", "--json"]).await else {
        return TailscalePreflight {
            state: TailscalePreflightState::Unknown,
            backend_state: None,
            checked_at: crate::core::audit::now_iso(),
        };
    };
    match serde_json::from_str::<Value>(&raw) {
        Ok(node) => evaluate_tailscale_preflight(&node),
        Err(_) => TailscalePreflight {
            state: TailscalePreflightState::Unknown,
            backend_state: None,
            checked_at: crate::core::audit::now_iso(),
        },
    }
}

fn check_tailscale_https_ready(node: &Value) -> Result<(), String> {
    if let Some(state) = node.get("BackendState").and_then(Value::as_str)
        && state != "Running"
    {
        return Err(crate::profile::msg(
            "Tailscale 尚未登录或未运行，请先在 Tailscale 客户端完成登录后重试",
            "Tailscale is not signed in or not running; sign in in the Tailscale client first, then retry",
            "Tailscale にサインインしていないか起動していません。先に Tailscale クライアントでサインインしてから再試行してください",
            "Tailscale에 로그인되어 있지 않거나 실행 중이 아닙니다. 먼저 Tailscale 클라이언트에서 로그인한 뒤 다시 시도하세요",
        ));
    }
    if !has_valid_cert_domain(node) {
        return Err(
            crate::profile::msg(
            "Tailnet 尚未启用 HTTPS Certificates，无法为 Serve/Funnel 签发证书；请先在 Tailscale 管理控制台 DNS 页面开启 HTTPS Certificates 后重试",
            "HTTPS Certificates are not enabled for this tailnet, so no certificate can be issued for Serve/Funnel; enable HTTPS Certificates on the DNS page of the Tailscale admin console first, then retry",
            "この Tailnet では HTTPS Certificates が有効になっていないため、Serve/Funnel 用の証明書を発行できません。先に Tailscale 管理コンソールの DNS ページで HTTPS Certificates を有効にしてから再試行してください",
            "이 Tailnet에서 HTTPS Certificates가 활성화되어 있지 않아 Serve/Funnel 인증서를 발급할 수 없습니다. 먼저 Tailscale 관리 콘솔의 DNS 페이지에서 HTTPS Certificates를 켠 뒤 다시 시도하세요",
        )
                .into(),
        );
    }
    Ok(())
}

// Keep the whole selected listener, including host names and handler options. Other
// ports may change independently and must never give us authority to remove one.
fn matching_mapping(
    cfg: &Value,
    port: u16,
    https_port: u16,
    funnel: bool,
) -> Result<Option<Value>, String> {
    ensure_exclusive_mapping(cfg, port, https_port)?;
    let select = |key: &str| -> serde_json::Map<String, Value> {
        cfg[key]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(host, _)| host_matches_https_port(host, https_port))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    };
    let web = select("Web");
    let allow = select("AllowFunnel");
    let tcp = &cfg["TCP"][https_port.to_string()];
    if tcp.is_null() && web.is_empty() && allow.is_empty() {
        return Ok(None);
    }
    if web.len() == 1
        && allow.keys().all(|host| web.contains_key(host))
        && (if funnel {
            has_mapping(cfg, port, https_port)
        } else {
            has_serve_only_mapping(cfg, port, https_port)
                && !has_funnel_enabled_on_port(cfg, https_port)
        })
    {
        return Ok(Some(
            serde_json::json!({"TCP":tcp, "Web":web, "AllowFunnel":allow}),
        ));
    }
    if funnel && has_serve_only_mapping(cfg, port, https_port) {
        return Err(msgf(
            "检测到 HTTPS 端口 {} 已配置 Tailscale Serve（仅内网），已拒绝自动开启公网 Funnel；如需仅 Tailnet 内网访问，请在连接页切换为 Tailscale Serve",
            "HTTPS port {} is already configured with Tailscale Serve (tailnet only); automatically enabling public Funnel was refused. For tailnet-only access, switch to Tailscale Serve on the Connection page",
            "HTTPS ポート {} には Tailscale Serve（Tailnet 内専用）が設定済みのため、公開 Funnel の自動有効化を拒否しました。Tailnet 内専用で使う場合は「接続」ページで Tailscale Serve へ切り替えてください",
            "HTTPS 포트 {}에 이미 Tailscale Serve(Tailnet 내부 전용)가 구성되어 있어 공용 Funnel 자동 활성화를 거부했습니다. Tailnet 내부 전용으로 사용하려면 「연결」 페이지에서 Tailscale Serve로 전환하세요",
            &[&https_port],
        ));
    }
    if !funnel && has_funnel_enabled_on_port(cfg, https_port) {
        return Err(msgf(
            "HTTPS 端口 {} 当前已开启公网 Tailscale Funnel，已拒绝按仅内网模式接管；请先关闭 Funnel 或切换至 Tailscale Funnel 模式",
            "HTTPS port {} currently has public Tailscale Funnel on; taking it over in tailnet-only mode was refused. Turn Funnel off first or switch to Tailscale Funnel mode",
            "HTTPS ポート {} は現在パブリック Tailscale Funnel が有効なため、Tailnet 専用モードでの引き継ぎを拒否しました。先に Funnel をオフにするか Tailscale Funnel モードへ切り替えてください",
            "HTTPS 포트 {}에 현재 공용 Tailscale Funnel이 켜져 있어 내부 전용 모드로 인계할 수 없습니다. 먼저 Funnel을 끄거나 Tailscale Funnel 모드로 전환하세요",
            &[&https_port],
        ));
    }
    Err(msgf(
        "HTTPS 端口 {} 路由结构未知，未改变转发",
        "The routing structure of HTTPS port {} is unknown; forwarding was not changed",
        "HTTPS ポート {} のルーティング構造が不明なため、転送設定は変更していません",
        "HTTPS 포트 {}의 라우팅 구조를 알 수 없어 전달 설정을 변경하지 않았습니다",
        &[&https_port],
    ))
}

pub(crate) async fn observe_tailscale_target(
    port: u16,
    kind: &ProviderKind,
    https_port: u16,
) -> Result<TunnelObservation, String> {
    match kind {
        ProviderKind::TailscaleServe => observe_tailscale_serve(port, https_port).await,
        _ => observe_tailscale(port, https_port).await,
    }
}

pub(crate) async fn observe_tailscale(
    port: u16,
    https_port: u16,
) -> Result<TunnelObservation, String> {
    observe_tailscale_mode(port, https_port, true).await
}

pub(crate) async fn observe_tailscale_serve(
    port: u16,
    https_port: u16,
) -> Result<TunnelObservation, String> {
    observe_tailscale_mode(port, https_port, false).await
}

async fn observe_tailscale_mode(
    port: u16,
    https_port: u16,
    require_funnel: bool,
) -> Result<TunnelObservation, String> {
    let exe = discover_executable(&exe_file_name("tailscale")).ok_or(msg(
        "未安装 Tailscale",
        "Tailscale is not installed",
        "Tailscale がインストールされていません",
        "Tailscale이 설치되어 있지 않습니다",
    ))?;
    let subcommand = if require_funnel { "funnel" } else { "serve" };
    let raw = run_cli(&exe, &[subcommand, "status", "--json"]).await?;
    let cfg = parse_tailscale_json(
        Some(&exe),
        &raw,
        &msg(
            "Tailscale 状态未知：配置解析失败",
            "Tailscale status unknown: configuration parsing failed",
            "Tailscale の状態が不明です: 設定の解析に失敗しました",
            "Tailscale 상태를 알 수 없습니다: 구성을 구문 분석하지 못했습니다",
        ),
    )?;
    let node_raw = run_cli(&exe, &["status", "--json"]).await?;
    let node = parse_tailscale_json(
        Some(&exe),
        &node_raw,
        &msg(
            "节点状态解析失败",
            "Failed to parse the node status",
            "ノード状態の解析に失敗しました",
            "노드 상태를 구문 분석하지 못했습니다",
        ),
    )?;
    let online = node["BackendState"] == "Running" && node["Self"]["Online"] == true;
    Ok(evaluate_tailscale_status(
        &cfg,
        online,
        port,
        https_port,
        require_funnel,
    ))
}

fn evaluate_tailscale_status(
    cfg: &Value,
    online: bool,
    port: u16,
    https_port: u16,
    require_funnel: bool,
) -> TunnelObservation {
    if require_funnel {
        let configured = has_mapping(cfg, port, https_port);
        let serve_only = !configured && has_serve_only_mapping(cfg, port, https_port);
        let url = if configured {
            extract_tailscale_url(cfg, port, https_port, true)
        } else {
            None
        };
        TunnelObservation {
            cloudflare_diagnostic: None,
            configured,
            online,
            url,
            note: if !online {
                msg(
                    "Tailscale 节点未在线",
                    "The Tailscale node is offline",
                    "Tailscale ノードがオフラインです",
                    "Tailscale 노드가 오프라인입니다",
                )
            } else if serve_only {
                msgf(
                    "检测到 HTTPS 端口 {} 已配置 Tailscale Serve（仅内网）；如需仅 Tailnet 访问，请在连接页切换为 Tailscale Serve",
                    "HTTPS port {} is already configured with Tailscale Serve (tailnet only). For tailnet-only access, switch to Tailscale Serve on the Connection page",
                    "HTTPS ポート {} には Tailscale Serve（Tailnet 内専用）が設定済みです。Tailnet 内専用で利用する場合は「接続」ページで Tailscale Serve へ切り替えてください",
                    "HTTPS 포트 {}에 이미 Tailscale Serve(Tailnet 내부 전용)가 구성되어 있습니다. Tailnet 내부 전용으로 사용하려면 「연결」 페이지에서 Tailscale Serve로 전환하세요",
                    &[&https_port],
                )
            } else if !configured {
                msg(
                    "隧道映射与当前 API 不一致",
                    "The tunnel mapping does not match the current API",
                    "トンネルマッピングが現在の API と一致しません",
                    "터널 매핑이 현재 API와 일치하지 않습니다",
                )
            } else {
                msg(
                    "隧道已配置；公网来源尚未验证",
                    "The tunnel is configured; the public origin is not verified yet",
                    "トンネルは設定済みですが、公開エントリの疎通確認はまだ完了していません",
                    "터널이 구성되었지만 공용 진입점은 아직 검증되지 않았습니다",
                )
            },
            effective_https_port: None,
            relocated_from: None,
            exit_detail: None,
        }
    } else {
        let funnel_on = has_funnel_enabled_on_port(cfg, https_port);
        let configured = has_serve_only_mapping(cfg, port, https_port) && !funnel_on;
        let url = if configured {
            extract_tailscale_url(cfg, port, https_port, false)
        } else {
            None
        };
        TunnelObservation {
            cloudflare_diagnostic: None,
            configured,
            online,
            url,
            note: if !online {
                msg(
                    "Tailscale 节点未在线",
                    "The Tailscale node is offline",
                    "Tailscale ノードがオフラインです",
                    "Tailscale 노드가 오프라인입니다",
                )
            } else if funnel_on {
                msgf(
                    "HTTPS 端口 {} 当前已开启公网 Funnel，与仅 Tailnet 内网模式不符",
                    "HTTPS port {} currently has public Tailscale Funnel on, which does not match tailnet-only mode",
                    "HTTPS ポート {} は現在パブリック Funnel が有効になっており、Tailnet 内専用モードと一致しません",
                    "HTTPS 포트 {}에 현재 공용 Funnel이 켜져 있어 Tailnet 내부 전용 모드와 일치하지 않습니다",
                    &[&https_port],
                )
            } else if !configured {
                msg(
                    "隧道映射与当前 API 不一致",
                    "The tunnel mapping does not match the current API",
                    "トンネルマッピングが現在の API と一致しません",
                    "터널 매핑이 현재 API와 일치하지 않습니다",
                )
            } else {
                msg(
                    "Tailnet 内网转发已配置（不暴露公网）；尚未验证连接",
                    "Tailnet forwarding is configured (not exposed to the public internet); the connection is not verified yet",
                    "Tailnet 内部転送は設定済みです（インターネットには公開されません）。接続確認はまだ完了していません",
                    "Tailnet 내부 전달이 구성되었습니다(공용 인터넷에 노출되지 않음). 연결은 아직 검증되지 않았습니다",
                )
            },
            effective_https_port: None,
            relocated_from: None,
            exit_detail: None,
        }
    }
}

fn proxy_matches_port(value: &Value, port: u16) -> bool {
    value
        .as_str()
        .is_some_and(|raw| raw.trim_end_matches('/') == format!("http://127.0.0.1:{port}"))
}

fn host_matches_https_port(host: &str, https_port: u16) -> bool {
    host.ends_with(&format!(":{https_port}"))
}

fn extract_tailscale_url(
    cfg: &Value,
    port: u16,
    https_port: u16,
    require_funnel: bool,
) -> Option<String> {
    cfg["Web"].as_object().and_then(|web| {
        web.iter()
            .find(|(host, v)| {
                host_matches_https_port(host, https_port)
                    && proxy_matches_port(&v["Handlers"]["/"]["Proxy"], port)
                    && if require_funnel {
                        cfg["AllowFunnel"][host.as_str()] == true
                    } else {
                        cfg["AllowFunnel"][host.as_str()] != true
                    }
            })
            .map(|(host, _)| {
                if https_port == 443 {
                    format!("https://{}", host.trim_end_matches(":443"))
                } else {
                    format!("https://{host}")
                }
            })
    })
}

pub fn validate_provider(settings: &ProviderSettings) -> Result<(), String> {
    match settings.kind {
        ProviderKind::Tailscale => {
            if !matches!(settings.https_port, 443 | 8443 | 10000) {
                return Err(msg(
                    "Tailscale Funnel 仅支持 443、8443 或 10000 端口",
                    "Tailscale Funnel only supports ports 443, 8443, or 10000",
                    "Tailscale Funnel は 443・8443・10000 ポートのみ対応しています",
                    "Tailscale Funnel은 443, 8443, 10000 포트만 지원합니다",
                ));
            }
        }
        ProviderKind::TailscaleServe => {
            if settings.https_port == 0 {
                return Err(msg(
                    "请输入 1–65535 之间的有效 HTTPS 端口",
                    "Enter a valid HTTPS port between 1 and 65535",
                    "1〜65535 の有効な HTTPS ポートを入力してください",
                    "1~65535 사이의 유효한 HTTPS 포트를 입력하세요",
                ));
            }
        }
        ProviderKind::CloudflareNamed => {
            if settings.tunnel_id.is_empty()
                || settings.tunnel_id.len() > 100
                || !settings
                    .tunnel_id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err(msg(
                    "请输入有效的隧道 ID 或名称",
                    "Enter a valid tunnel ID or name",
                    "有効なトンネル ID または名前を入力してください",
                    "유효한 터널 ID 또는 이름을 입력하세요",
                ));
            }
            let hostname = &settings.hostname;
            if hostname.len() > 253
                || !hostname.contains('.')
                || !hostname.split('.').all(|s| {
                    !s.is_empty()
                        && s.len() <= 63
                        && !s.starts_with('-')
                        && !s.ends_with('-')
                        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                })
            {
                return Err(msg(
                    "请输入不含协议、端口或路径的域名",
                    "Enter a domain name without a scheme, port, or path",
                    "スキーム・ポート・パスを含まないドメイン名を入力してください",
                    "프로토콜, 포트, 경로를 제외한 도메인 이름을 입력하세요",
                ));
            }
        }
    }
    Ok(())
}
fn has_mapping(cfg: &Value, port: u16, https_port: u16) -> bool {
    let tcp_port = https_port.to_string();
    cfg["TCP"][&tcp_port]["HTTPS"] == true
        && cfg["Web"].as_object().is_some_and(|web| {
            web.iter().any(|(host, v)| {
                host_matches_https_port(host, https_port)
                    && proxy_matches_port(&v["Handlers"]["/"]["Proxy"], port)
                    && cfg["AllowFunnel"][host.as_str()] == true
            })
        })
}
fn has_serve_only_mapping(cfg: &Value, port: u16, https_port: u16) -> bool {
    let tcp_port = https_port.to_string();
    cfg["TCP"][&tcp_port]["HTTPS"] == true
        && cfg["Web"].as_object().is_some_and(|web| {
            web.iter().any(|(host, v)| {
                host_matches_https_port(host, https_port)
                    && proxy_matches_port(&v["Handlers"]["/"]["Proxy"], port)
                    && cfg["AllowFunnel"][host.as_str()] != true
            })
        })
}
fn has_funnel_enabled_on_port(cfg: &Value, https_port: u16) -> bool {
    cfg["AllowFunnel"].as_object().is_some_and(|allow| {
        allow
            .iter()
            .any(|(host, enabled)| host_matches_https_port(host, https_port) && *enabled == true)
    })
}
const KNOWN_SERVE_CONFIG_KEYS: &[&str] = &[
    "Web",
    "TCP",
    "AllowFunnel",
    "Services",
    "Foreground",
    "ETag",
];

pub(crate) fn ensure_exclusive_mapping(
    cfg: &Value,
    port: u16,
    https_port: u16,
) -> Result<(), String> {
    ensure_exclusive_mapping_inner(cfg, port, https_port, 0)
}

fn ensure_exclusive_mapping_inner(
    cfg: &Value,
    port: u16,
    https_port: u16,
    depth: usize,
) -> Result<(), String> {
    if depth > 4 {
        return Err(crate::profile::msg(
            "Tailscale 路由结构无效",
            "Invalid Tailscale routing structure",
            "Tailscale のルーティング構造が無効です",
            "Tailscale 라우팅 구조가 올바르지 않습니다",
        ));
    }
    let object = cfg.as_object().ok_or_else(|| {
        if depth == 0 {
            crate::profile::msg(
                "Tailscale 返回了未知结构，未改变转发",
                "Tailscale returned an unknown structure; forwarding was not changed",
                "Tailscale から不明な構造が返されたため、転送設定は変更していません",
                "Tailscale에서 알 수 없는 구조를 반환해 전달 설정을 변경하지 않았습니다",
            )
        } else {
            crate::profile::msg(
                "Tailscale 路由结构无效",
                "Invalid Tailscale routing structure",
                "Tailscale のルーティング構造が無効です",
                "Tailscale 라우팅 구조가 올바르지 않습니다",
            )
        }
    })?;
    if object
        .keys()
        .any(|key| !KNOWN_SERVE_CONFIG_KEYS.contains(&key.as_str()))
    {
        let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        return Err(crate::profile::msgf(
            "Tailscale 配置结构未知（顶层键：{}），未改变转发",
            "Unknown Tailscale configuration structure (top-level keys: {}); forwarding was not changed",
            "Tailscale の設定構造が不明なため（トップレベルキー: {}）、転送設定は変更していません",
            "Tailscale 구성 구조를 알 수 없어(최상위 키: {}) 전달 설정을 변경하지 않았습니다",
            &[&keys.join(", ")],
        ));
    }
    if ["Web", "TCP", "AllowFunnel", "Services", "Foreground"]
        .iter()
        .any(|key| {
            object
                .get(*key)
                .is_some_and(|v| !v.is_null() && !v.is_object())
        })
    {
        return Err(crate::profile::msg(
            "Tailscale 路由结构无效",
            "Invalid Tailscale routing structure",
            "Tailscale のルーティング構造が無効です",
            "Tailscale 라우팅 구조가 올바르지 않습니다",
        ));
    }
    if object
        .get("ETag")
        .is_some_and(|v| !v.is_null() && !v.is_string())
    {
        return Err(crate::profile::msg(
            "Tailscale 路由结构无效",
            "Invalid Tailscale routing structure",
            "Tailscale のルーティング構造が無効です",
            "Tailscale 라우팅 구조가 올바르지 않습니다",
        ));
    }
    if let Some(web) = cfg["Web"].as_object() {
        for (host, entry) in web {
            if !host_matches_https_port(host, https_port) {
                continue;
            }
            if let Some(handlers) = entry["Handlers"].as_object() {
                for (path, handler) in handlers {
                    if path != "/" || !proxy_matches_port(&handler["Proxy"], port) {
                        return Err(msgf(
                            "HTTPS 端口 {} 含其他应用的转发，已拒绝覆盖或撤销",
                            "HTTPS port {} carries forwarding for another app; overwriting or revoking it was refused",
                            "HTTPS ポート {} には他アプリの転送設定が含まれているため、上書きまたは解除を拒否しました",
                            "HTTPS 포트 {}에 다른 앱의 전달 설정이 포함되어 있어 덮어쓰기 또는 해제를 거부했습니다",
                            &[&https_port],
                        ));
                    }
                }
            } else {
                return Err(msgf(
                    "HTTPS 端口 {} 路由结构未知，未改变转发",
                    "The routing structure of HTTPS port {} is unknown; forwarding was not changed",
                    "HTTPS ポート {} のルーティング構造が不明なため、転送設定は変更していません",
                    "HTTPS 포트 {}의 라우팅 구조를 알 수 없어 전달 설정을 변경하지 않았습니다",
                    &[&https_port],
                ));
            }
        }
    }
    let tcp_port = https_port.to_string();
    if cfg["TCP"][&tcp_port].get("TCPForward").is_some() {
        return Err(msgf(
            "HTTPS 端口 {} 正被其他 TCP 转发使用",
            "HTTPS port {} is in use by another TCP forwarding",
            "HTTPS ポート {} は別の TCP 転送で使用されています",
            "HTTPS 포트 {}은(는) 다른 TCP 전달에서 사용 중입니다",
            &[&https_port],
        ));
    }
    if let Some(foreground) = object.get("Foreground").and_then(Value::as_object) {
        for sub_cfg in foreground.values() {
            if sub_cfg.is_null() {
                continue;
            }
            ensure_exclusive_mapping_inner(sub_cfg, port, https_port, depth + 1)?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn foreign_funnel_cfg(ports: &[u16]) -> Value {
        let mut web = serde_json::Map::new();
        let mut tcp = serde_json::Map::new();
        let mut allow = serde_json::Map::new();
        for port in ports {
            let host = format!("test:{port}");
            web.insert(
                host.clone(),
                json!({"Handlers":{"/":{"Proxy":"http://127.0.0.1:9999"}}}),
            );
            tcp.insert(port.to_string(), json!({"HTTPS":true}));
            allow.insert(host, json!(true));
        }
        json!({"Web":web,"TCP":tcp,"AllowFunnel":allow})
    }
    #[test]
    fn relocation_keeps_free_or_own_port() {
        let empty = json!({"Web":{},"TCP":{},"AllowFunnel":{}});
        assert_eq!(
            relocate_https_port(&empty, 18796, 8443, true).unwrap(),
            8443
        );
        let own = json!({"Web":{"test:8443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:18796"}}}},
            "TCP":{"8443":{"HTTPS":true}},"AllowFunnel":{"test:8443":true}});
        assert_eq!(relocate_https_port(&own, 18796, 8443, true).unwrap(), 8443);
    }
    #[test]
    fn relocation_advances_past_foreign_mapping() {
        // The configured port is foreign-owned: the funnel ladder falls
        // through the valid set in order (443 before 10000).
        let cfg = foreign_funnel_cfg(&[8443]);
        assert_eq!(relocate_https_port(&cfg, 18796, 8443, true).unwrap(), 443);
        let cfg = foreign_funnel_cfg(&[443]);
        assert_eq!(relocate_https_port(&cfg, 18796, 443, true).unwrap(), 8443);
    }
    #[test]
    fn relocation_funnel_falls_through_the_valid_set_in_order() {
        // Configured and the first remaining set member are both taken:
        // the last set member wins.
        let cfg = foreign_funnel_cfg(&[8443, 443]);
        assert_eq!(relocate_https_port(&cfg, 18796, 8443, true).unwrap(), 10000);
    }
    #[test]
    fn relocation_funnel_prefers_8443_after_configured_10000() {
        // L1: 8443 is the first fallback after the configured port, so a
        // configured 10000 that is taken falls to 8443, not 443.
        let cfg = foreign_funnel_cfg(&[10000]);
        assert_eq!(relocate_https_port(&cfg, 18796, 10000, true).unwrap(), 8443);
    }
    #[test]
    fn relocation_includes_443_on_the_funnel_ladder() {
        // 443 is a legal funnel port: free, it is kept like any other.
        // The serve ladder skips it only while probing fallbacks: a
        // configured 443 that is free is honored, not stepped over.
        let empty = json!({"Web":{},"TCP":{},"AllowFunnel":{}});
        assert_eq!(relocate_https_port(&empty, 18796, 443, true).unwrap(), 443);
        assert_eq!(relocate_https_port(&empty, 18796, 443, false).unwrap(), 443);
    }
    #[test]
    fn relocation_serve_ladder_never_lands_on_443() {
        // Serve accepts any configured port: with 442 foreign-owned and
        // 443 free, the ladder skips 443 and lands on 444.
        let cfg = foreign_funnel_cfg(&[442]);
        assert_eq!(relocate_https_port(&cfg, 18796, 442, false).unwrap(), 444);
    }
    #[tokio::test]
    async fn pinned_start_honors_confirmed_port_when_free() {
        // A pinned start (a locally confirmed switch) binds the
        // confirmed port as-is: no relocation, no effective port.
        let profile = RuntimeProfile {
            kind: crate::profile::ProfileKind::Production,
            onboarding_qa: false,
            home: std::env::temp_dir().join(crate::core::token::generate()),
        };
        std::fs::create_dir(&profile.home).unwrap();
        let manual = json!({"Web":{"test:8443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:18790"}}}},
            "TCP":{"8443":{"HTTPS":true}},"AllowFunnel":{"test:8443":false}});
        let cfg = Arc::new(Mutex::new(json!({})));
        let writes = Arc::new(Mutex::new(Vec::<String>::new()));
        let (cfg_ref, writes_ref, manual_ref) = (cfg.clone(), writes.clone(), manual.clone());
        let mut manager = TunnelManager::new(profile.clone());
        manager.test_cli = Some(Box::new(move |args| {
            if args == ["status", "--json"] {
                return Ok(json!({
                    "BackendState": "Running",
                    "Self": { "Online": true },
                    "CertDomains": ["test.ts.net"]
                })
                .to_string());
            }
            if args.get(1) == Some(&"status") {
                return Ok(cfg_ref.lock().unwrap().to_string());
            }
            writes_ref.lock().unwrap().push(args.join(" "));
            if !args.contains(&"off") {
                *cfg_ref.lock().unwrap() = manual_ref.clone();
            }
            Ok(String::new())
        }));
        let settings = ProviderSettings {
            kind: ProviderKind::TailscaleServe,
            https_port: 8443,
            ..Default::default()
        };
        let obs = manager.start(&settings, 18790, true).await.unwrap();
        assert!(obs.configured);
        assert_eq!(obs.effective_https_port, None);
        assert_eq!(obs.relocated_from, None);
        assert!(
            writes
                .lock()
                .unwrap()
                .iter()
                .any(|w| w.contains("--https=8443"))
        );
        let _ = std::fs::remove_dir_all(&profile.home);
    }

    #[tokio::test]
    async fn pinned_start_surfaces_conflict_instead_of_relocating() {
        // The confirmed port is foreign-owned: a pinned start must fail
        // with the conflict error and change nothing, never relocate.
        let profile = RuntimeProfile {
            kind: crate::profile::ProfileKind::Production,
            onboarding_qa: false,
            home: std::env::temp_dir().join(crate::core::token::generate()),
        };
        std::fs::create_dir(&profile.home).unwrap();
        let cfg = Arc::new(Mutex::new(foreign_funnel_cfg(&[8443])));
        let writes = Arc::new(Mutex::new(Vec::<String>::new()));
        let (cfg_ref, writes_ref) = (cfg.clone(), writes.clone());
        let mut manager = TunnelManager::new(profile.clone());
        manager.test_cli = Some(Box::new(move |args| {
            if args == ["status", "--json"] {
                return Ok(json!({
                    "BackendState": "Running",
                    "Self": { "Online": true },
                    "CertDomains": ["test.ts.net"]
                })
                .to_string());
            }
            if args.get(1) == Some(&"status") {
                return Ok(cfg_ref.lock().unwrap().to_string());
            }
            writes_ref.lock().unwrap().push(args.join(" "));
            Ok(String::new())
        }));
        let settings = ProviderSettings {
            kind: ProviderKind::TailscaleServe,
            https_port: 8443,
            ..Default::default()
        };
        let err = manager.start(&settings, 18790, true).await.unwrap_err();
        assert!(err.contains("8443"), "unexpected error: {err}");
        assert!(manager.configuration_conflict);
        assert!(writes.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&profile.home);
    }
    #[test]
    fn relocation_errors_when_ladder_exhausted() {
        // Funnel: the whole valid set is foreign-owned.
        let cfg = foreign_funnel_cfg(&[443, 8443, 10000]);
        assert!(relocate_https_port(&cfg, 18796, 443, true).is_err());
        // Serve: the whole +1 ladder is foreign-owned.
        let all: Vec<u16> = (8443..=8452).collect();
        let cfg = foreign_funnel_cfg(&all);
        assert!(relocate_https_port(&cfg, 18796, 8443, false).is_err());
    }
    #[test]
    fn relocation_metadata_sets_structured_fields_without_touching_note() {
        // Aenvo R2 finding 2: the relocation notice must come from the
        // structured fields (one localized banner in the frontend), never
        // from a hardcoded sentence prepended to the observation note.
        let mut manager = TunnelManager::new(RuntimeProfile {
            kind: crate::profile::ProfileKind::Production,
            onboarding_qa: false,
            home: std::env::temp_dir().join("muselink-relocation-note-test"),
        });
        manager.current = ProviderSettings {
            kind: ProviderKind::Tailscale,
            https_port: 10000,
            ..Default::default()
        };
        manager.relocated_from = Some(443);
        let mut observation = TunnelObservation {
            exit_detail: None,
            cloudflare_diagnostic: None,
            configured: true,
            online: true,
            url: Some("https://node.example.ts.net:10000".into()),
            note: "隧道已配置；公网来源尚未验证".into(),
            effective_https_port: None,
            relocated_from: None,
        };
        manager.apply_relocation_metadata(&mut observation);
        assert_eq!(observation.relocated_from, Some(443));
        assert_eq!(observation.effective_https_port, Some(10000));
        assert_eq!(observation.note, "隧道已配置；公网来源尚未验证");
        // No relocation recorded -> fields and note untouched.
        manager.relocated_from = None;
        let before = observation.clone();
        manager.apply_relocation_metadata(&mut observation);
        assert_eq!(observation.relocated_from, before.relocated_from);
        assert_eq!(
            observation.effective_https_port,
            before.effective_https_port
        );
        assert_eq!(observation.note, before.note);
    }
    #[tokio::test]
    async fn start_clears_stale_relocation_metadata_when_configured_port_is_free() {
        let profile = RuntimeProfile {
            kind: crate::profile::ProfileKind::Production,
            onboarding_qa: false,
            home: std::env::temp_dir().join(crate::core::token::generate()),
        };
        std::fs::create_dir(&profile.home).unwrap();
        let own_443 = json!({"Web":{"test:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:18790"}}}},
            "TCP":{"443":{"HTTPS":true}},"AllowFunnel":{"test:443":true}});
        let cfg = Arc::new(Mutex::new(own_443));
        let cfg_ref = cfg.clone();
        let mut manager = TunnelManager::new(profile.clone());
        // Simulate stale relocation metadata left over from a prior failed/unstopped attempt.
        manager.relocated_from = Some(443);
        manager.current.https_port = 8443;
        manager.test_cli = Some(Box::new(move |args| {
            if args == ["status", "--json"] {
                return Ok(json!({
                    "BackendState": "Running",
                    "Self": { "Online": true },
                    "CertDomains": ["test.ts.net"]
                })
                .to_string());
            }
            if args.get(1) == Some(&"status") {
                return Ok(cfg_ref.lock().unwrap().to_string());
            }
            Ok(String::new())
        }));
        let settings = ProviderSettings {
            kind: ProviderKind::Tailscale,
            https_port: 443,
            ..Default::default()
        };
        let obs = manager.start(&settings, 18790, false).await.unwrap();
        assert!(obs.configured);
        assert_eq!(obs.effective_https_port, None);
        assert_eq!(obs.relocated_from, None);
        assert_eq!(manager.relocated_from, None);
        let _ = std::fs::remove_dir_all(&profile.home);
    }
    #[test]
    fn evaluate_tailscale_preflight_distinguishes_login_https_and_ready() {
        let logged_out = evaluate_tailscale_preflight(&json!({
            "BackendState": "NeedsLogin",
            "CertDomains": []
        }));
        assert_eq!(logged_out.state, TailscalePreflightState::LoggedOut);
        assert_eq!(logged_out.backend_state.as_deref(), Some("NeedsLogin"));

        let no_https = evaluate_tailscale_preflight(&json!({
            "BackendState": "Running",
            "CertDomains": ["  ", ""]
        }));
        assert_eq!(no_https.state, TailscalePreflightState::HttpsDisabled);

        let ready = evaluate_tailscale_preflight(&json!({
            "BackendState": "Running",
            "CertDomains": ["my-box.tail99.ts.net"]
        }));
        assert_eq!(ready.state, TailscalePreflightState::Ready);
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn tailscale_bundle_path_points_into_the_app() {
        assert_eq!(
            tailscale_app_bundle_exe(),
            PathBuf::from("/Applications/Tailscale.app/Contents/MacOS/Tailscale")
        );
    }
    #[test]
    fn platform_exe_name_strips_exe_on_unix() {
        if cfg!(not(windows)) {
            assert_eq!(platform_exe_name("tailscale.exe"), "tailscale");
            assert_eq!(platform_exe_name("tailscale"), "tailscale");
            assert_eq!(platform_exe_name("cloudflared.exe"), "cloudflared");
        }
    }
    #[tokio::test]
    async fn only_confirmed_created_mappings_are_removed() {
        use std::sync::{Arc, Mutex};
        for funnel in [false, true] {
            let settings = ProviderSettings {
                kind: if funnel {
                    ProviderKind::Tailscale
                } else {
                    ProviderKind::TailscaleServe
                },
                https_port: 8443,
                ..Default::default()
            };
            let profile = RuntimeProfile {
                kind: crate::profile::ProfileKind::Production,
                onboarding_qa: false,
                home: std::env::temp_dir().join(crate::core::token::generate()),
            };
            std::fs::create_dir(&profile.home).unwrap();
            std::fs::write(
                profile.home.join("tunnel-owner.json"),
                serde_json::to_vec(
                    &json!({"provider":settings.kind,"port":18790,"https_port":8443}),
                )
                .unwrap(),
            )
            .unwrap();
            let manual = json!({"Web":{"test:8443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:18790"}}}},
                "TCP":{"8443":{"HTTPS":true}},"AllowFunnel":{"test:8443":funnel}});
            let cfg = Arc::new(Mutex::new(manual.clone()));
            let writes = Arc::new(Mutex::new(Vec::<String>::new()));
            let manager = || {
                let mut m = TunnelManager::new(profile.clone());
                let (cfg, writes, manual) = (cfg.clone(), writes.clone(), manual.clone());
                m.test_cli = Some(Box::new(move |args| {
                    if args == ["status", "--json"] {
                        return Ok(json!({
                            "BackendState": "Running",
                            "Self": { "Online": true },
                            "CertDomains": ["test.ts.net"]
                        })
                        .to_string());
                    }
                    let mut cfg = cfg.lock().unwrap();
                    if args.get(1) == Some(&"status") {
                        return Ok(cfg.to_string());
                    }
                    writes.lock().unwrap().push(args.join(" "));
                    *cfg = if args.contains(&"off") {
                        json!({})
                    } else {
                        manual.clone()
                    };
                    Ok(String::new())
                }));
                m.adopt_pending_owner(&settings, 18790);
                m
            };
            let mut m = manager();
            m.start(&settings, 18790, false).await.unwrap();
            assert!(m.is_borrowed());
            assert_eq!(
                m.stop().await.unwrap(),
                TunnelStopOutcome::PreservedBorrowed
            );
            assert!(writes.lock().unwrap().is_empty());
            *cfg.lock().unwrap() = json!({});
            m.start(&settings, 18790, false).await.unwrap();
            assert!(m.is_owned());
            drop(m);
            let mut recovered = manager();
            assert_eq!(recovered.stop().await.unwrap(), TunnelStopOutcome::Stopped);
            assert_eq!(writes.lock().unwrap().len(), 2);
            assert!(writes.lock().unwrap()[1].ends_with("--https=8443 off"));
            recovered.start(&settings, 18790, false).await.unwrap();
            cfg.lock().unwrap()["Web"]["test:8443"]["Handlers"]["/other"] =
                json!({"Proxy":"http://127.0.0.1:3333"});
            assert_eq!(
                recovered.stop().await.unwrap(),
                TunnelStopOutcome::PreservedExternal
            );
            assert_eq!(writes.lock().unwrap().len(), 3);
            std::fs::remove_dir_all(profile.home).unwrap();
        }
    }

    #[test]
    fn mapping_checks_target_and_rejects_foreign_handlers() {
        assert!(ensure_exclusive_mapping(&json!(null), 18790, 443).is_err());
        assert!(ensure_exclusive_mapping(&json!({"unexpected":true}), 18790, 443).is_err());
        assert!(ensure_exclusive_mapping(&json!({"Web":[]}), 18790, 443).is_err());
        let cfg = json!({"TCP":{"443":{"HTTPS":true}},"Web":{"example.ts.net:443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:18790"}}}},"AllowFunnel":{"example.ts.net:443":true}});
        assert!(has_mapping(&cfg, 18790, 443));
        assert!(!has_mapping(&cfg, 18795, 443));
        assert!(ensure_exclusive_mapping(&cfg, 18795, 443).is_err());
        let foreign = json!({"Web":{"example.ts.net:443":{"Handlers":{"/other":{"Proxy":"http://127.0.0.1:1234"}}}}});
        assert!(ensure_exclusive_mapping(&foreign, 18790, 443).is_err());
        // 443 被其他应用占用时，切换至 8443 互不冲突
        assert!(ensure_exclusive_mapping(&foreign, 18790, 8443).is_ok());

        let serve_only = json!({
            "TCP": {"443": {"HTTPS": true}},
            "Web": {"example.ts.net:443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:18790/"}}}}
        });
        assert!(ensure_exclusive_mapping(&serve_only, 18790, 443).is_ok());
        assert!(has_serve_only_mapping(&serve_only, 18790, 443));
        assert!(!has_mapping(&serve_only, 18790, 443));
        assert!(!has_funnel_enabled_on_port(&serve_only, 443));

        // Tailscale Serve 模式识别纯内网映射并提取 HTTPS 地址（443 省略端口）
        let serve_obs = evaluate_tailscale_status(&serve_only, true, 18790, 443, false);
        assert!(serve_obs.configured);
        assert!(serve_obs.online);
        assert_eq!(serve_obs.url.as_deref(), Some("https://example.ts.net"));
        assert!(serve_obs.note.contains("Tailnet"));

        // 自定义非 443 端口：与 443 上的其他服务共存，且 URL 保留端口号
        let serve_custom = json!({
            "TCP": {"443": {"HTTPS": true}, "8443": {"HTTPS": true}},
            "Web": {
                "example.ts.net:443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:3000"}}},
                "example.ts.net:8443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:18790"}}}
            },
            "AllowFunnel": {"example.ts.net:443": true}
        });
        assert!(ensure_exclusive_mapping(&serve_custom, 18790, 8443).is_ok());
        assert!(!has_funnel_enabled_on_port(&serve_custom, 8443));
        let custom_obs = evaluate_tailscale_status(&serve_custom, true, 18790, 8443, false);
        assert!(custom_obs.configured);
        assert_eq!(
            custom_obs.url.as_deref(),
            Some("https://example.ts.net:8443")
        );

        // Tailscale Funnel 模式遇到仅 Serve 映射时，不判为公网就绪并引导切换
        let funnel_sees_serve = evaluate_tailscale_status(&serve_only, true, 18790, 443, true);
        assert!(!funnel_sees_serve.configured);
        assert_eq!(funnel_sees_serve.url, None);
        assert!(funnel_sees_serve.note.contains("Tailscale Serve"));

        // Tailscale Serve 模式遇到已开公网 Funnel 时拒绝当作纯内网
        let serve_sees_funnel = evaluate_tailscale_status(&cfg, true, 18790, 443, false);
        assert!(!serve_sees_funnel.configured);
        assert_eq!(serve_sees_funnel.url, None);
        assert!(serve_sees_funnel.note.contains("Funnel"));

        // 正常 Funnel 模式识别公网地址
        let funnel_obs = evaluate_tailscale_status(&cfg, true, 18790, 443, true);
        assert!(funnel_obs.configured);
        assert_eq!(funnel_obs.url.as_deref(), Some("https://example.ts.net"));

        // 提供方端口校验：Funnel 仅限 443 / 8443 / 10000，Serve 允许 1-65535
        for ok_port in [443, 8443, 10000] {
            assert!(
                validate_provider(&ProviderSettings {
                    kind: ProviderKind::Tailscale,
                    https_port: ok_port,
                    ..ProviderSettings::default()
                })
                .is_ok()
            );
        }
        assert!(
            validate_provider(&ProviderSettings {
                kind: ProviderKind::Tailscale,
                https_port: 8080,
                ..ProviderSettings::default()
            })
            .is_err()
        );
        assert!(
            validate_provider(&ProviderSettings {
                kind: ProviderKind::TailscaleServe,
                https_port: 18443,
                ..ProviderSettings::default()
            })
            .is_ok()
        );
        assert!(
            validate_provider(&ProviderSettings {
                kind: ProviderKind::TailscaleServe,
                https_port: 0,
                ..ProviderSettings::default()
            })
            .is_err()
        );
    }
    #[cfg(windows)]
    #[tokio::test]
    async fn closing_our_job_terminates_our_child() {
        let system =
            PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/ping.exe");
        let mut child = command(&system)
            .args(["-n", "120", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let job = crate::core::job::ChildJob::attach_tokio(&child).unwrap();
        assert!(child.try_wait().unwrap().is_none());
        drop(job);
        // Windows may use exit code 0 when closing a kill-on-close job.
        // A 120-second child finishing within this bound proves containment.
        let _result = tokio::time::timeout(Duration::from_secs(5), child.wait())
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test]
    async fn cloudflare_output_retains_only_loopback_port_and_classified_errors() {
        crate::profile::set_current_language(crate::profile::Language::Chinese);
        let output: Arc<Mutex<CloudflareOutput>> = Default::default();
        let log = b"Starting metrics server on 10.0.0.1:80/metrics\nStarting metrics server on 127.0.0.1:32123/metrics\nERR lookup private.test: no such host\n";
        read_cloudflare_output(&log[..], output.clone()).await;
        assert_eq!(output.lock().unwrap().port, 32123);
        assert_eq!(
            output.lock().unwrap().diagnostic.as_ref().unwrap().message,
            "Cloudflare 域名解析失败"
        );
        read_cloudflare_output(
            &b"Unable to reach the origin service: private.test"[..],
            output.clone(),
        )
        .await;
        let state = output.lock().unwrap();
        let diagnostic = state.diagnostic.as_ref().unwrap();
        assert_eq!(diagnostic.message, "Cloudflare 无法连接本地服务");
        assert!(
            !serde_json::to_string(diagnostic)
                .unwrap()
                .contains("private.test")
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn managed_cloudflared_requests_info_probes_port_and_preserves_crash_diagnostic() {
        crate::profile::set_current_language(crate::profile::Language::Chinese);
        use std::os::unix::fs::PermissionsExt;
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let metrics = listener.local_addr().unwrap();
        let home = std::env::temp_dir().join(format!("muse-cf-{}", crate::core::token::generate()));
        std::fs::create_dir(&home).unwrap();
        let exe = home.join("cloudflared");
        // Suppress the metrics line unless --loglevel info is explicitly passed.
        let script = format!(
            r#"#!/bin/sh
case " $* " in
    *" --loglevel info "*) echo 'Starting metrics server on {metrics}/metrics' >&2 ;;
esac
exec /bin/sleep 15
"#
        );
        std::fs::write(&exe, script).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o700)).unwrap();

        let crashing = home.join("cloudflared-fail");
        std::fs::write(
            &crashing,
            "#!/bin/sh\necho 'ERR lookup secret.invalid: no such host' >&2\nexit 1\n",
        )
        .unwrap();
        std::fs::set_permissions(&crashing, std::fs::Permissions::from_mode(0o700)).unwrap();

        let mut manager = TunnelManager::new(RuntimeProfile {
            kind: crate::profile::ProfileKind::Production,
            home: home.clone(),
            onboarding_qa: false,
        });
        let settings = ProviderSettings {
            kind: ProviderKind::CloudflareNamed,
            hostname: "qa.invalid".into(),
            ..Default::default()
        };

        // 1) A failing child records a categorized diagnostic that survives respawn until ready.
        manager
            .start_cloudflared(&crashing, &settings, 12345)
            .unwrap();
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let obs = manager.observe().await.unwrap();
                if !obs.configured && obs.cloudflare_diagnostic.is_some() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(
            manager
                .observe()
                .await
                .unwrap()
                .cloudflare_diagnostic
                .as_ref()
                .map(|d| d.message.as_str()),
            Some("Cloudflare 域名解析失败")
        );

        // Respawning a new child before readiness keeps the previous diagnostic visible.
        manager.start_cloudflared(&exe, &settings, 12345).unwrap();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = String::new();
            BufReader::new(&mut stream)
                .read_line(&mut request)
                .await
                .unwrap();
            assert!(request.starts_with("GET /ready "));
            stream
                .write_all(b"HTTP/1.0 200 OK\r\n\r\n{\"readyConnections\":1}")
                .await
                .unwrap();
        });
        manager.wait_cloudflare_ready(Duration::from_secs(3)).await;
        // Once the server accepts one probe during wait_cloudflare_ready, verify wait succeeded
        // quickly; start a second accept for the explicit observe() call.
        server.await.unwrap();
        let _ = manager.stop().await;
        assert!(manager.last_cloudflare_diagnostic.is_none());
        let _ = std::fs::remove_dir_all(home);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn live_child_without_edge_registration_is_degraded_and_exit_is_visible() {
        crate::profile::set_current_language(crate::profile::Language::Chinese);
        let profile = RuntimeProfile {
            kind: crate::profile::ProfileKind::Production,
            home: Default::default(),
            onboarding_qa: false,
        };
        let mut manager = TunnelManager::new(profile);
        manager.current.kind = ProviderKind::CloudflareNamed;
        manager.current.hostname = "qa.invalid".into();
        let child = command(std::path::Path::new("/bin/cat"))
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        manager.child = Some(child);
        let alive = manager.observe().await.unwrap();
        assert!(alive.configured && !alive.online);
        let child = manager.child.as_mut().unwrap();
        drop(child.stdin.take());
        child.wait().await.unwrap();
        let exited = manager.observe().await.unwrap();
        assert!(!exited.configured && !exited.online);
        assert_eq!(exited.note, "隧道进程已退出");
    }

    #[tokio::test]
    async fn cloudflare_readiness_requires_a_registered_edge_connection() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        for (status, connections, expected) in [(503, 0, false), (200, 0, false), (200, 2, true)] {
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
                .await
                .unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = tokio::spawn(async move {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut req = String::new();
                BufReader::new(&mut stream)
                    .read_line(&mut req)
                    .await
                    .unwrap();
                assert!(req.starts_with("GET /ready "));
                stream
                    .write_all(
                        format!(
                            "HTTP/1.0 {status} test\r\n\r\n{{\"readyConnections\":{connections}}}"
                        )
                        .as_bytes(),
                    )
                    .await
                    .unwrap();
                stream.shutdown().await.unwrap();
            });
            assert_eq!(edge_ready(port).await, expected);
            server.await.unwrap();
        }
    }

    #[test]
    fn cli_timeouts_and_redacted_timeout_messages() {
        crate::profile::set_current_language(crate::profile::Language::Chinese);
        assert_eq!(
            cli_timeout_for_args(&["status", "--json"]),
            CLI_READ_TIMEOUT
        );
        assert_eq!(
            cli_timeout_for_args(&["serve", "status", "--json"]),
            CLI_READ_TIMEOUT
        );
        assert_eq!(
            cli_timeout_for_args(&["funnel", "status", "--json"]),
            CLI_READ_TIMEOUT
        );
        assert_eq!(
            cli_timeout_for_args(&["serve", "--bg", "--https=8443", "18790"]),
            CLI_WRITE_TIMEOUT
        );
        assert_eq!(
            cli_timeout_for_args(&["funnel", "--https=443", "off"]),
            CLI_WRITE_TIMEOUT
        );
        assert_eq!(
            cli_timeout_for_args(&["tunnel", "route", "dns", "my-secret-id", "priv.example.com"]),
            CLI_CLOUDFLARE_WRITE_TIMEOUT
        );

        let serve_msg = format_cli_timeout_error(
            &["serve", "--bg", "--https=8443", "18790"],
            CLI_WRITE_TIMEOUT,
        );
        assert_eq!(
            serve_msg,
            "命令超时（serve --bg --https=8443，等待 90 秒），子进程已取消"
        );
        assert!(!serve_msg.contains("18790"));

        let cf_msg = format_cli_timeout_error(
            &["tunnel", "route", "dns", "my-secret-id", "priv.example.com"],
            CLI_CLOUDFLARE_WRITE_TIMEOUT,
        );
        assert_eq!(
            cf_msg,
            "命令超时（tunnel route dns，等待 30 秒），子进程已取消"
        );
        assert!(!cf_msg.contains("my-secret-id"));
        assert!(!cf_msg.contains("priv.example.com"));
    }

    #[tokio::test]
    async fn tailscale_https_preflight_requires_running_backend_and_cert_domains() {
        crate::profile::set_current_language(crate::profile::Language::Chinese);
        assert!(
            check_tailscale_https_ready(&json!({
                "BackendState": "NeedsLogin",
                "CertDomains": ["test.ts.net"]
            }))
            .unwrap_err()
            .contains("尚未登录或未运行")
        );
        assert!(
            check_tailscale_https_ready(&json!({
                "BackendState": "Running",
                "CertDomains": []
            }))
            .unwrap_err()
            .contains("HTTPS Certificates")
        );
        assert!(
            check_tailscale_https_ready(&json!({
                "BackendState": "Running",
                "CertDomains": null
            }))
            .unwrap_err()
            .contains("HTTPS Certificates")
        );
        assert!(
            check_tailscale_https_ready(&json!({
                "BackendState": "Running",
                "CertDomains": ["host.tailnet.ts.net"]
            }))
            .is_ok()
        );

        let profile = RuntimeProfile {
            kind: crate::profile::ProfileKind::Production,
            onboarding_qa: false,
            home: std::env::temp_dir().join(crate::core::token::generate()),
        };
        std::fs::create_dir(&profile.home).unwrap();
        let writes = Arc::new(Mutex::new(Vec::<String>::new()));
        let writes_clone = writes.clone();
        let mut manager = TunnelManager::new(profile.clone());
        manager.test_cli = Some(Box::new(move |args| {
            if args == ["status", "--json"] {
                return Ok(json!({
                    "BackendState": "Running",
                    "Self": { "Online": true },
                    "CertDomains": []
                })
                .to_string());
            }
            if args.get(1) == Some(&"status") {
                return Ok(json!({}).to_string());
            }
            writes_clone.lock().unwrap().push(args.join(" "));
            Ok(String::new())
        }));
        let settings = ProviderSettings {
            kind: ProviderKind::TailscaleServe,
            https_port: 8443,
            ..Default::default()
        };
        let err = manager.start(&settings, 18790, false).await.unwrap_err();
        assert!(
            err.contains("HTTPS Certificates"),
            "unexpected error: {err}"
        );
        assert!(manager.configuration_conflict);
        assert!(writes.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&profile.home);
    }

    #[tokio::test]
    async fn borrowed_mapping_skips_https_preflight_when_cert_domains_empty() {
        // Regression test for #24: the reporter's verified workaround was to
        // pre-create the Serve mapping manually, and the maintainer confirmed
        // in #24 that such mappings are still borrowed directly. start() must
        // therefore not run the HTTPS Certificates preflight when a matching
        // mapping already exists — even if the tailnet reports no CertDomains.
        let profile = RuntimeProfile {
            kind: crate::profile::ProfileKind::Production,
            onboarding_qa: false,
            home: std::env::temp_dir().join(crate::core::token::generate()),
        };
        std::fs::create_dir(&profile.home).unwrap();

        let manual = json!({"Web":{"test:8443":{"Handlers":{"/":{"Proxy":"http://127.0.0.1:18790"}}}},
            "TCP":{"8443":{"HTTPS":true}},"AllowFunnel":{"test:8443":false}});
        let cfg = Arc::new(Mutex::new(manual));
        let writes = Arc::new(Mutex::new(Vec::<String>::new()));
        let (cfg_ref, writes_ref) = (cfg.clone(), writes.clone());

        let mut manager = TunnelManager::new(profile.clone());
        manager.test_cli = Some(Box::new(move |args| {
            if args == ["status", "--json"] {
                return Ok(json!({
                    "BackendState": "Running",
                    "Self": { "Online": true },
                    "CertDomains": []
                })
                .to_string());
            }
            if args.get(1) == Some(&"status") {
                return Ok(cfg_ref.lock().unwrap().to_string());
            }
            writes_ref.lock().unwrap().push(args.join(" "));
            Ok(String::new())
        }));

        let settings = ProviderSettings {
            kind: ProviderKind::TailscaleServe,
            https_port: 8443,
            ..Default::default()
        };

        let obs = manager.start(&settings, 18790, false).await.unwrap();
        assert!(obs.configured);
        assert!(manager.is_borrowed());
        assert!(!manager.configuration_conflict);
        assert!(writes.lock().unwrap().is_empty());

        let _ = std::fs::remove_dir_all(&profile.home);
    }

    #[test]
    fn tailscale_https_preflight_rejects_blank_or_malformed_cert_domains() {
        // The existing preflight test covers [] and null. Only a non-blank
        // string entry proves HTTPS Certificates are enabled, so blank
        // entries and non-array shapes must keep failing the preflight.
        for cert_domains in [json!([""]), json!(["  "]), json!("host.ts.net"), json!(123)] {
            let err = check_tailscale_https_ready(&json!({
                "BackendState": "Running",
                "CertDomains": cert_domains
            }))
            .unwrap_err();
            assert!(
                err.contains("HTTPS Certificates"),
                "unexpected error: {err}"
            );
        }

        // One usable entry among blanks is enough.
        assert!(
            check_tailscale_https_ready(&json!({
                "BackendState": "Running",
                "CertDomains": ["", "host.tailnet.ts.net"]
            }))
            .is_ok()
        );
    }

    #[test]
    fn cli_timeout_messages_cover_status_tunnel_create_and_serve_off() {
        crate::profile::set_current_language(crate::profile::Language::Chinese);
        // Branches of cli_timeout_for_args / summarize_cli_subcommand that
        // cli_timeouts_and_redacted_timeout_messages does not pin yet.
        assert_eq!(
            cli_timeout_for_args(&["tunnel", "create", "my-secret-id"]),
            CLI_CLOUDFLARE_WRITE_TIMEOUT
        );
        let create_msg = format_cli_timeout_error(
            &["tunnel", "create", "my-secret-id"],
            CLI_CLOUDFLARE_WRITE_TIMEOUT,
        );
        assert_eq!(
            create_msg,
            "命令超时（tunnel create，等待 30 秒），子进程已取消"
        );
        assert!(!create_msg.contains("my-secret-id"));

        // The exact argument shape stop() uses to remove a mapping it created.
        assert_eq!(
            cli_timeout_for_args(&["serve", "--https=8443", "off"]),
            CLI_WRITE_TIMEOUT
        );
        let off_msg =
            format_cli_timeout_error(&["serve", "--https=8443", "off"], CLI_WRITE_TIMEOUT);
        assert_eq!(
            off_msg,
            "命令超时（serve --https=8443 off，等待 90 秒），子进程已取消"
        );

        let status_msg = format_cli_timeout_error(&["status", "--json"], CLI_READ_TIMEOUT);
        assert_eq!(
            status_msg,
            "命令超时（status --json，等待 15 秒），子进程已取消"
        );
    }

    #[test]
    fn cli_error_summary_preserves_multiline_authorization_url_and_json_diagnostics() {
        crate::profile::set_current_language(crate::profile::Language::Chinese);
        let stderr = "Funnel is not enabled on your tailnet.\nTo enable, visit:\nhttps://login.tailscale.com/f/funnel?node=abc\nextra ignored line";
        let summary = summarize_cli_error(stderr, "");
        assert!(summary.contains("Funnel is not enabled"));
        assert!(summary.contains("https://login.tailscale.com/f/funnel?node=abc"));
        assert!(!summary.contains("extra ignored line"));

        let fallback = summarize_cli_error("   \n", "stdout diagnostic line");
        assert_eq!(fallback, "stdout diagnostic line");

        let err = parse_tailscale_json(
            Some(std::path::Path::new("/usr/local/bin/tailscale")),
            "not json\nline2",
            "无法解析 Tailscale 配置，未改变入口",
        )
        .unwrap_err();
        assert!(err.contains("无法解析 Tailscale 配置，未改变入口"));
        assert!(err.contains("/usr/local/bin/tailscale"));
        assert!(err.contains("not json line2"));

        let empty_err = parse_tailscale_json(None, "   ", "节点状态解析失败").unwrap_err();
        assert!(empty_err.contains("空输出"));
    }

    #[tokio::test]
    async fn serve_config_handles_tailscale_1_106_plus_keys_and_redacts_unknown_error_details() {
        crate::profile::set_current_language(crate::profile::Language::Chinese);
        // 1) 空配置仅含 ETag（Tailscale 1.106.4+ 常见输出）应安全放行
        let etag_only = json!({"ETag": "\"0-abc\""});
        assert!(ensure_exclusive_mapping(&etag_only, 18790, 443).is_ok());
        assert_eq!(
            matching_mapping(&etag_only, 18790, 443, true).unwrap(),
            None
        );

        // 2) Services（Tailscale Services 独立对象）与可空键应安全放行，不与本机端口冲突
        let with_services = json!({
            "ETag": "\"1-def\"",
            "TCP": null,
            "Web": null,
            "AllowFunnel": null,
            "Foreground": null,
            "Services": {
                "svc:internal-web": {
                    "TCP": {"443": {"HTTPS": true}},
                    "Web": {"internal-web.tailnet.ts.net:443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:9999"}}}}
                }
            }
        });
        assert!(ensure_exclusive_mapping(&with_services, 18790, 443).is_ok());

        // 3) Foreground 嵌套子配置递归检查目标 https_port 冲突；不同端口放行，同端口他应用拒绝
        let fg_other_port = json!({
            "ETag": "\"2-ghi\"",
            "Foreground": {
                "session-a": {
                    "TCP": {"443": {"HTTPS": true}},
                    "Web": {"node.tailnet.ts.net:443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:3000"}}}}
                }
            }
        });
        assert!(ensure_exclusive_mapping(&fg_other_port, 18790, 8443).is_ok());
        let fg_conflict = ensure_exclusive_mapping(&fg_other_port, 18790, 443).unwrap_err();
        assert!(fg_conflict.contains("443"));

        let fg_tcp_conflict = json!({
            "Foreground": {
                "session-b": {
                    "TCP": {"8443": {"TCPForward": "127.0.0.1:2222"}}
                }
            }
        });
        assert!(ensure_exclusive_mapping(&fg_tcp_conflict, 18790, 8443).is_err());
        assert!(ensure_exclusive_mapping(&fg_tcp_conflict, 18790, 443).is_ok());

        // 4) 非法字段类型应拒绝
        assert!(ensure_exclusive_mapping(&json!({"ETag": 123}), 18790, 443).is_err());
        assert!(ensure_exclusive_mapping(&json!({"Services": []}), 18790, 443).is_err());
        assert!(ensure_exclusive_mapping(&json!({"Foreground": "bad"}), 18790, 443).is_err());
        assert!(ensure_exclusive_mapping(&json!({"Foreground": {"s": 123}}), 18790, 443).is_err());

        // 5) 未来未知顶层键报错仅输出顶层键名列表，绝不泄露域名/路径
        let future_cfg = json!({
            "ETag": "\"3-jkl\"",
            "Web": {
                "private-node.secret.ts.net:443": {
                    "Handlers": {
                        "/secret-endpoint": {"Proxy": "http://127.0.0.1:18790"}
                    }
                }
            },
            "FutureIngress": {
                "another-secret.ts.net:443": {"Path": "/vault"}
            }
        });
        let err = ensure_exclusive_mapping(&future_cfg, 18790, 443).unwrap_err();
        assert!(err.contains("ETag"));
        assert!(err.contains("FutureIngress"));
        assert!(err.contains("Web"));
        assert!(!err.contains("private-node.secret.ts.net"));
        assert!(!err.contains("another-secret.ts.net"));
        assert!(!err.contains("/secret-endpoint"));
        assert!(!err.contains("/vault"));

        // 6) 完整 start -> observe -> stop 流程：ETag 变化与 Services 存在时仍可识别与撤销自有映射
        let profile = RuntimeProfile {
            kind: crate::profile::ProfileKind::Production,
            onboarding_qa: false,
            home: std::env::temp_dir().join(crate::core::token::generate()),
        };
        std::fs::create_dir(&profile.home).unwrap();
        let settings = ProviderSettings {
            kind: ProviderKind::Tailscale,
            https_port: 443,
            ..Default::default()
        };
        let cfg = Arc::new(Mutex::new(json!({
            "ETag": "\"v1\"",
            "Services": {"svc:demo": {"TCP": {"443": {"HTTPS": true}}}}
        })));
        let writes = Arc::new(Mutex::new(Vec::<String>::new()));
        let mut manager = TunnelManager::new(profile.clone());
        let (cfg_ref, writes_ref) = (cfg.clone(), writes.clone());
        manager.test_cli = Some(Box::new(move |args| {
            if args == ["status", "--json"] {
                return Ok(json!({
                    "BackendState": "Running",
                    "Self": { "Online": true },
                    "CertDomains": ["node.tailnet.ts.net"]
                })
                .to_string());
            }
            let mut state = cfg_ref.lock().unwrap();
            if args.get(1) == Some(&"status") {
                return Ok(state.to_string());
            }
            writes_ref.lock().unwrap().push(args.join(" "));
            if args.contains(&"off") {
                *state = json!({"ETag": "\"v3\"", "Services": {"svc:demo": {"TCP": {"443": {"HTTPS": true}}}}});
            } else {
                *state = json!({
                    "ETag": "\"v2\"",
                    "Services": {"svc:demo": {"TCP": {"443": {"HTTPS": true}}}},
                    "TCP": {"443": {"HTTPS": true}},
                    "Web": {"node.tailnet.ts.net:443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:18790"}}}},
                    "AllowFunnel": {"node.tailnet.ts.net:443": true}
                });
            }
            Ok(String::new())
        }));
        let obs = manager.start(&settings, 18790, false).await.unwrap();
        assert!(obs.configured);
        assert_eq!(obs.url.as_deref(), Some("https://node.tailnet.ts.net"));
        assert!(manager.is_owned());
        // 即使 ETag 再次变化，Owner.mapping 不含 ETag，仍能确认归属并关闭映射
        cfg.lock().unwrap()["ETag"] = json!("\"v2-updated\"");
        assert_eq!(manager.stop().await.unwrap(), TunnelStopOutcome::Stopped);
        assert_eq!(writes.lock().unwrap().len(), 2);
        std::fs::remove_dir_all(profile.home).unwrap();
    }

    #[tokio::test]
    async fn cloudflare_output_redacts_exit_detail_and_edge_ready_handles_keepalive() {
        crate::profile::set_current_language(crate::profile::Language::Chinese);
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let mut output = CloudflareOutput::default();
        output.observe_line(b"INF Starting metrics server on 127.0.0.1:41234/metrics");
        assert_eq!(output.port, 41234);
        output.observe_line(
            b"ERR Failed to load credentials from C:\\Users\\Alice\\.cloudflared\\cred.json for https://secret.example.com token=mfa_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        );
        let summary = output.summarize_exit(None).expect("exit summary");
        assert!(summary.contains("Failed to load credentials"));
        assert!(summary.contains("[path]"));
        assert!(summary.contains("[url]"));
        assert!(summary.contains("[已隐藏令牌]"));
        assert!(!summary.contains("Alice"));
        assert!(!summary.contains("secret.example.com"));
        assert!(!summary.contains("mfa_aaa"));

        // 1) Keep-alive + Content-Length: server holds connection open, edge_ready must still succeed promptly
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 512];
            let _ = sock.read(&mut buf).await;
            let body = r#"{"status":200,"readyConnections":4}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{}",
                body.len(),
                body
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        assert!(edge_ready(port).await);
        server.abort();

        // 2) Chunked + readyConnections=0 returns false
        let listener2 = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port2 = listener2.local_addr().unwrap().port();
        let server2 = tokio::spawn(async move {
            let (mut sock, _) = listener2.accept().await.unwrap();
            let mut buf = [0u8; 512];
            let _ = sock.read(&mut buf).await;
            let body = r#"{"status":503,"readyConnections":0}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{}\r\n0\r\n\r\n",
                body.len(),
                body
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        assert!(!edge_ready(port2).await);
        server2.abort();
    }
}
