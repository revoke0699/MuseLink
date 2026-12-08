//! 无界面 SSH 网关：一个容器经 SSH/SFTP 管理多台内网服务器。
pub(crate) mod admin_api;
pub(crate) mod agent_api;
pub(crate) mod entry;
pub(crate) mod files;
pub(crate) mod jobs;
pub(crate) mod policy;
pub(crate) mod ssh;
pub(crate) mod store;
pub(crate) mod web;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;

use crate::core::audit::Audit;

pub const DEFAULT_LISTEN: &str = "0.0.0.0:18790";
pub const DEFAULT_ENTRY_PORT: u16 = 18791;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub listen: SocketAddr,
    pub data_dir: PathBuf,
    pub web_dir: PathBuf,
    pub cookie_secure: bool,
    /// 首次启动时用它初始化管理员口令；已初始化后忽略。
    pub bootstrap_password: Option<String>,
    /// 只提供 `/agent/v1` 的回环端口，内置对外入口转发到这里。
    pub entry_port: u16,
    /// 内置 Tailscale 节点在 tailnet 里的名字。
    pub tailscale_hostname: String,
}

impl ServerConfig {
    pub fn from_env() -> Result<Self, String> {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        let listen = var("MUSELINK_LISTEN").unwrap_or_else(|| DEFAULT_LISTEN.into());
        Ok(Self {
            listen: listen
                .parse()
                .map_err(|_| format!("MUSELINK_LISTEN is not a valid address: {listen}"))?,
            data_dir: var("MUSELINK_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/data")),
            web_dir: var("MUSELINK_WEB_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/app/web")),
            cookie_secure: var("MUSELINK_COOKIE_SECURE")
                .is_some_and(|v| matches!(v.trim(), "1" | "true" | "yes")),
            bootstrap_password: var("MUSELINK_ADMIN_PASSWORD"),
            entry_port: match var("MUSELINK_ENTRY_PORT") {
                Some(port) => port
                    .parse()
                    .ok()
                    .filter(|p| *p != 0)
                    .ok_or_else(|| format!("MUSELINK_ENTRY_PORT is not a valid port: {port}"))?,
                None => DEFAULT_ENTRY_PORT,
            },
            tailscale_hostname: var("MUSELINK_TAILSCALE_HOSTNAME")
                .unwrap_or_else(|| "muselink".into()),
        })
    }
}

pub struct Gateway {
    pub config: ServerConfig,
    pub hosts: store::HostStore,
    pub tokens: store::TokenStore,
    pub admin: store::AdminStore,
    pub ssh: ssh::SshPool,
    pub jobs: jobs::Jobs,
    pub entry: Arc<entry::Entry>,
    pub audit: Audit,
    pub runtime: Audit,
    pub(crate) sessions: admin_api::Sessions,
    /// 串行化「令牌授权到主机」与「删除主机」，两份存盘之间不留可被并发保存钻过的空隙。
    scope: std::sync::Mutex<()>,
}

impl Gateway {
    pub(crate) fn scope_lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.scope.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn open(config: ServerConfig) -> Result<Arc<Self>, String> {
        let data = &config.data_dir;
        store::ensure_private_dir(data)
            .map_err(|e| format!("cannot prepare data directory {}: {e}", data.display()))?;
        // 令牌存储拒绝经符号链接访问，统一使用真实路径。
        let data = data
            .canonicalize()
            .map_err(|e| format!("cannot resolve data directory: {e}"))?;
        let io = |what: &str, e: std::io::Error| format!("cannot load {what}: {e}");
        let admin = store::AdminStore::open(data.join("admin.json")).map_err(|e| io("admin", e))?;
        if !admin.configured()
            && let Some(password) = &config.bootstrap_password
        {
            admin.set_password(password)?;
        }
        let (audit, _) = Audit::new(data.join("logs").join("audit.log"), 10 * 1024 * 1024, 3);
        let gateway = Arc::new(Self {
            hosts: store::HostStore::open(data.join("hosts.json")).map_err(|e| io("hosts", e))?,
            tokens: store::TokenStore::open(data.join("agent-tokens.json"))
                .map_err(|e| io("tokens", e))?,
            ssh: ssh::SshPool::open(&data.join("keys"))?,
            jobs: jobs::Jobs::default(),
            entry: entry::Entry::open(
                data.join("entry"),
                config.entry_port,
                config.tailscale_hostname.clone(),
            )?,
            audit,
            runtime: Audit::runtime(data.join("logs").join("runtime.log")),
            sessions: admin_api::Sessions::new(!admin.configured()),
            scope: std::sync::Mutex::new(()),
            admin,
            config,
        });
        Ok(gateway)
    }

    pub(crate) fn runtime_log(&self, level: &str, message: &str) {
        self.runtime.runtime_entry(level, message);
    }

    pub fn router(self: &Arc<Self>) -> Router {
        Router::new()
            .nest("/agent/v1", agent_api::router(self.clone()))
            .nest("/admin/api", admin_api::router(self.clone()))
            .merge(web::router(self.clone()))
    }

    /// 对外入口只转发到这个路由：没有管理后台，也没有管理接口。
    pub fn entry_router(self: &Arc<Self>) -> Router {
        Router::new().nest("/agent/v1", agent_api::router(self.clone()))
    }
}

pub async fn run(config: ServerConfig) -> Result<(), String> {
    let gateway = Gateway::open(config)?;
    let listener = tokio::net::TcpListener::bind(gateway.config.listen)
        .await
        .map_err(|e| format!("cannot listen on {}: {e}", gateway.config.listen))?;
    println!(
        "MuseLink server {} listening on http://{}",
        env!("CARGO_PKG_VERSION"),
        gateway.config.listen
    );
    println!("Admin console: /admin/    Agent API: /agent/v1");
    if let Some(code) = gateway.sessions.setup_code() {
        println!("First-run setup code (enter it in the admin console): {code}");
    }
    gateway.runtime_log(
        "info",
        &format!("server started on {}", gateway.config.listen),
    );
    let entry_addr = SocketAddr::from(([127, 0, 0, 1], gateway.entry.port()));
    let entry_listener = tokio::net::TcpListener::bind(entry_addr)
        .await
        .map_err(|e| format!("cannot listen on {entry_addr}: {e}"))?;
    let entry_app = gateway
        .entry_router()
        .into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move {
        let _ = axum::serve(entry_listener, entry_app).await;
    });
    entry::supervise(gateway.entry.clone());
    let app = gateway
        .router()
        .into_make_service_with_connect_info::<SocketAddr>();
    let served = axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let ctrl_c = tokio::signal::ctrl_c();
            #[cfg(unix)]
            {
                let mut term =
                    tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                        .expect("install SIGTERM handler");
                tokio::select! { _ = ctrl_c => {}, _ = term.recv() => {} }
            }
            #[cfg(not(unix))]
            let _ = ctrl_c.await;
        })
        .await
        .map_err(|e| format!("server error: {e}"));
    gateway.entry.shutdown().await;
    served
}
