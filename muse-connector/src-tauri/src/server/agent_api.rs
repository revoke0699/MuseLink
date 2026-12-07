//! `/agent/v1`：供 Muse 使用的网关接口，每个请求都带 `host` 指定目标主机。
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use serde::Deserialize;
use serde_json::{Value, json};

use super::Gateway;
use super::files::{self, FileError, Remote};
use super::jobs::{ExecSubmit, Job, Jobs};
use super::store::HostRecord;
use crate::core::agent_tokens::AgentPrincipal;
use crate::core::audit::{AuditEntry, now_iso};

type Gw = Arc<Gateway>;

const GUIDE: &str = include_str!("agent_guide.md");

pub(crate) fn router(gateway: Gw) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/guide", get(guide))
        .route("/hosts", get(hosts))
        .route("/list", get(list))
        .route("/read", get(read))
        .route("/search", get(search))
        .route("/write", post(write))
        .route("/mkdir", post(mkdir))
        .route("/exec", post(exec))
        .route("/exec/{job_id}", get(exec_status))
        .route("/exec/{job_id}/cancel", post(exec_cancel))
        .layer(DefaultBodyLimit::max(files::MAX_WRITE_BYTES * 2))
        .with_state(gateway)
}

struct Fail(u16, String);

fn err(code: u16, message: impl Into<String>) -> Fail {
    Fail(code, message.into())
}

impl From<FileError> for Fail {
    fn from(e: FileError) -> Self {
        Fail(e.status(), e.message().to_owned())
    }
}

fn respond(code: u16, body: Value) -> Response {
    (
        StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        [(header::CACHE_CONTROL, "no-store")],
        Json(body),
    )
        .into_response()
}

#[derive(Clone, Copy)]
enum Need {
    Any,
    Search,
    Read,
    Write,
    Exec,
}

struct Ctx<'a> {
    gateway: &'a Gw,
    addr: SocketAddr,
    method: &'static str,
    endpoint: &'static str,
    principal: Option<AgentPrincipal>,
    host: Option<String>,
    path: Option<String>,
}

impl<'a> Ctx<'a> {
    fn new(
        gateway: &'a Gw,
        addr: SocketAddr,
        headers: &HeaderMap,
        method: &'static str,
        endpoint: &'static str,
    ) -> Self {
        let header = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok());
        Self {
            gateway,
            addr,
            method,
            endpoint,
            principal: gateway.tokens.authenticate(header),
            host: None,
            path: None,
        }
    }

    fn principal(&self, need: Need) -> Result<&AgentPrincipal, Fail> {
        let principal = self
            .principal
            .as_ref()
            .ok_or_else(|| err(401, "invalid or disabled token"))?;
        let allowed = match need {
            Need::Any => true,
            Need::Search => principal.scopes.search,
            Need::Read => principal.scopes.read,
            Need::Write => principal.scopes.write,
            Need::Exec => principal.scopes.exec,
        };
        if allowed {
            Ok(principal)
        } else {
            Err(err(403, "this token does not have the required permission"))
        }
    }

    fn host(&mut self, id: &str, need: Need) -> Result<HostRecord, Fail> {
        self.host = Some(id.chars().take(64).collect());
        let principal = self.principal(need)?;
        let host = self
            .gateway
            .hosts
            .get(id)
            .filter(|h| h.enabled && principal.allows_root(&h.id))
            .ok_or_else(|| err(404, "host not found or not available to this token"))?;
        match need {
            Need::Write if host.read_only => Err(err(403, "this host is read-only")),
            Need::Exec if !host.exec_enabled => {
                Err(err(403, "command execution is disabled on this host"))
            }
            _ => Ok(host),
        }
    }

    fn finish(self, result: Result<Value, Fail>) -> Response {
        let (code, body, error) = match result {
            Ok(body) => (200, body, None),
            Err(Fail(code, message)) => (code, json!({ "error": message }), Some(message)),
        };
        self.gateway.audit.record(&AuditEntry {
            ts: now_iso(),
            client: self.addr.ip().to_string(),
            method: self.method.into(),
            endpoint: Some(self.endpoint.into()),
            authed: self.principal.is_some(),
            root: self.host,
            path: self.path,
            code,
            bytes: None,
            search_backend: None,
            search_ms: None,
            token_id: self.principal.as_ref().map(|p| p.token_id.clone()),
            token_name: self.principal.as_ref().map(|p| p.display_label()),
            actor: None,
            error,
        });
        respond(code, body)
    }
}

fn host_view(host: &HostRecord) -> Value {
    json!({
        "id": host.id,
        "name": host.name,
        "roots": host.roots,
        "read_only": host.read_only,
        "exec": host.exec_enabled,
    })
}

async fn health(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let ctx = Ctx::new(&gw, addr, &headers, "GET", "/agent/v1/health");
    let result = ctx.principal(Need::Any).map(|p| {
        json!({
            "ok": true,
            "product": "MuseLink",
            "mode": "ssh-gateway",
            "version": env!("CARGO_PKG_VERSION"),
            "scopes": p.scopes,
            "guide": "/agent/v1/guide",
        })
    });
    ctx.finish(result)
}

async fn guide(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let ctx = Ctx::new(&gw, addr, &headers, "GET", "/agent/v1/guide");
    let result = ctx.principal(Need::Any).map(|_| json!({ "guide": GUIDE }));
    ctx.finish(result)
}

async fn hosts(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let ctx = Ctx::new(&gw, addr, &headers, "GET", "/agent/v1/hosts");
    let result = ctx.principal(Need::Any).map(|p| {
        let hosts: Vec<Value> = gw
            .hosts
            .list()
            .iter()
            .filter(|h| h.enabled && p.allows_root(&h.id))
            .map(host_view)
            .collect();
        json!({ "hosts": hosts })
    });
    ctx.finish(result)
}

#[derive(Deserialize)]
struct ListQuery {
    host: String,
    path: String,
    limit: Option<usize>,
}

async fn list(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<ListQuery>,
) -> Response {
    let mut ctx = Ctx::new(&gw, addr, &headers, "GET", "/agent/v1/list");
    ctx.path = Some(q.path.clone());
    let result = async {
        let host = ctx.host(&q.host, Need::Read)?;
        let remote = Remote::open(&gw.ssh, &host).await?;
        let listing = remote.list(&q.path, q.limit.unwrap_or(500)).await;
        remote.close().await;
        Ok(json!({ "host": host.id, "listing": listing? }))
    }
    .await;
    ctx.finish(result)
}

#[derive(Deserialize)]
struct ReadQuery {
    host: String,
    path: String,
    offset: Option<u64>,
    max_bytes: Option<u64>,
}

async fn read(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<ReadQuery>,
) -> Response {
    let mut ctx = Ctx::new(&gw, addr, &headers, "GET", "/agent/v1/read");
    ctx.path = Some(q.path.clone());
    let result = async {
        let host = ctx.host(&q.host, Need::Read)?;
        let remote = Remote::open(&gw.ssh, &host).await?;
        let file = remote
            .read(&q.path, q.offset.unwrap_or(0), q.max_bytes)
            .await;
        remote.close().await;
        Ok(json!({ "host": host.id, "file": file? }))
    }
    .await;
    ctx.finish(result)
}

#[derive(Deserialize)]
struct SearchQuery {
    host: String,
    path: String,
    q: String,
    limit: Option<usize>,
    max_depth: Option<u32>,
}

async fn search(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<SearchQuery>,
) -> Response {
    let mut ctx = Ctx::new(&gw, addr, &headers, "GET", "/agent/v1/search");
    ctx.path = Some(q.path.clone());
    let result = async {
        let host = ctx.host(&q.host, Need::Search)?;
        let query = q.q.trim();
        if query.is_empty()
            || query.len() > 200
            || query.chars().any(|c| c.is_control() || c == '/')
        {
            return Err(err(400, "q must be 1-200 characters of a file name"));
        }
        let remote = Remote::open(&gw.ssh, &host).await?;
        let dir = remote.resolve_dir(&q.path).await;
        remote.close().await;
        let dir = dir?;
        let limit = q.limit.unwrap_or(100).clamp(1, files::MAX_SEARCH_RESULTS);
        let command =
            files::search_command(&dir, query, limit, q.max_depth.unwrap_or(8).clamp(1, 32));
        let (_tx, rx) = tokio::sync::watch::channel(false);
        let end = gw
            .ssh
            .exec(&host, &command, Duration::from_secs(30), 1024 * 1024, rx)
            .await
            .map_err(|e| err(502, e))?;
        let (out, timed_out) = match end {
            super::ssh::ExecEnd::Finished(out) => (out, false),
            super::ssh::ExecEnd::TimedOut(out) | super::ssh::ExecEnd::Cancelled(out) => (out, true),
        };
        let mut matches: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|line| files::is_within(line, &dir))
            .map(str::to_owned)
            .collect();
        let truncated = matches.len() > limit || timed_out || out.truncated;
        matches.truncate(limit);
        Ok(json!({
            "host": host.id,
            "result": files::SearchResult { path: dir, matches, truncated },
        }))
    }
    .await;
    ctx.finish(result)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WriteBody {
    host: String,
    path: String,
    content: String,
    #[serde(default)]
    encoding: Option<String>,
    #[serde(default)]
    overwrite: bool,
}

async fn write(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<WriteBody>,
) -> Response {
    let mut ctx = Ctx::new(&gw, addr, &headers, "POST", "/agent/v1/write");
    ctx.path = Some(body.path.clone());
    let result = async {
        let host = ctx.host(&body.host, Need::Write)?;
        let data = match body.encoding.as_deref() {
            None | Some("utf-8" | "utf8" | "text") => body.content.into_bytes(),
            Some("base64") => base64::engine::general_purpose::STANDARD
                .decode(body.content.trim())
                .map_err(|_| err(400, "content is not valid base64"))?,
            Some(_) => return Err(err(400, "encoding must be utf-8 or base64")),
        };
        let remote = Remote::open(&gw.ssh, &host).await?;
        let written = remote.write(&body.path, &data, body.overwrite).await;
        remote.close().await;
        Ok(json!({ "host": host.id, "written": written? }))
    }
    .await;
    ctx.finish(result)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MkdirBody {
    host: String,
    path: String,
    #[serde(default)]
    parents: bool,
}

async fn mkdir(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<MkdirBody>,
) -> Response {
    let mut ctx = Ctx::new(&gw, addr, &headers, "POST", "/agent/v1/mkdir");
    ctx.path = Some(body.path.clone());
    let result = async {
        let host = ctx.host(&body.host, Need::Write)?;
        let remote = Remote::open(&gw.ssh, &host).await?;
        let created = remote.mkdir(&body.path, body.parents).await;
        remote.close().await;
        Ok(json!({ "host": host.id, "path": created? }))
    }
    .await;
    ctx.finish(result)
}

fn job_view(job: &Job) -> Value {
    json!({
        "job_id": job.id,
        "host": job.host,
        "status": job.status,
        "risk": job.tier,
        "risk_tags": job.risk_tags,
        "exit_code": job.exit_code,
        "signal": job.signal,
        "stdout": job.stdout,
        "stderr": job.stderr,
        "truncated": job.truncated,
        "error": job.error,
        "created_at": job.created_at,
        "finished_at": job.finished_at,
    })
}

fn wait_duration(wait_ms: Option<u64>) -> Duration {
    Duration::from_millis(wait_ms.unwrap_or(15_000).min(60_000))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExecBody {
    host: String,
    command: String,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    timeout_sec: Option<u64>,
    #[serde(default)]
    wait_ms: Option<u64>,
}

async fn exec(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<ExecBody>,
) -> Response {
    let mut ctx = Ctx::new(&gw, addr, &headers, "POST", "/agent/v1/exec");
    ctx.path = body.cwd.clone();
    let result = async {
        let host = ctx.host(&body.host, Need::Exec)?;
        let principal = ctx.principal(Need::Exec)?;
        let job = Jobs::submit(
            &gw,
            &host,
            &principal.token_id,
            &principal.display_label(),
            ExecSubmit {
                command: body.command,
                cwd: body.cwd,
                reason: body.reason,
                timeout_sec: body.timeout_sec,
            },
        )
        .map_err(|(code, message)| err(code, message))?;
        let job = gw
            .jobs
            .wait(&job.id, wait_duration(body.wait_ms))
            .await
            .unwrap_or(job);
        Ok(job_view(&job))
    }
    .await;
    ctx.finish(result)
}

#[derive(Deserialize)]
struct WaitQuery {
    wait_ms: Option<u64>,
}

async fn exec_status(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(job_id): Path<String>,
    Query(q): Query<WaitQuery>,
) -> Response {
    let ctx = Ctx::new(&gw, addr, &headers, "GET", "/agent/v1/exec/{job_id}");
    let result = async {
        let principal = ctx.principal(Need::Exec)?;
        let owned = |job: &Job| job.token_id == principal.token_id;
        gw.jobs
            .get(&job_id)
            .filter(owned)
            .ok_or_else(|| err(404, "job not found"))?;
        let job = gw
            .jobs
            .wait(
                &job_id,
                Duration::from_millis(q.wait_ms.unwrap_or(0).min(60_000)),
            )
            .await
            .filter(owned)
            .ok_or_else(|| err(404, "job not found"))?;
        Ok(job_view(&job))
    }
    .await;
    ctx.finish(result)
}

async fn exec_cancel(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(job_id): Path<String>,
) -> Response {
    let ctx = Ctx::new(
        &gw,
        addr,
        &headers,
        "POST",
        "/agent/v1/exec/{job_id}/cancel",
    );
    let result = async {
        let principal = ctx.principal(Need::Exec)?;
        gw.jobs
            .cancel(&job_id, Some(&principal.token_id))
            .map_err(|(code, message)| err(code, message))?;
        let job = gw
            .jobs
            .wait(&job_id, Duration::from_secs(3))
            .await
            .ok_or_else(|| err(404, "job not found"))?;
        Ok(job_view(&job))
    }
    .await;
    ctx.finish(result)
}
