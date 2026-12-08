//! `/admin/api`：网页管理后台接口。口令登录，会话 Cookie 仅限 `/admin`，写操作要求 CSRF 头。
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;

use super::Gateway;
use super::jobs::Jobs;
use super::ssh::{self, ExecEnd, SshPool};
use super::store::{HostDraft, TokenDraft};
use crate::core::agent_tokens::hash_secret;
use crate::core::token;

type Gw = Arc<Gateway>;

const COOKIE: &str = "muselink_admin";
const CSRF_HEADER: &str = "x-muselink-csrf";
const SESSION_TTL: Duration = Duration::from_secs(12 * 3600);
const MAX_SESSIONS: usize = 32;
const MAX_FAILURES: u32 = 5;
const MAX_THROTTLED_CLIENTS: usize = 4096;
const LOCKOUT: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
struct Throttle {
    failures: u32,
    locked_until: Option<Instant>,
}

struct Session {
    csrf: String,
    expires: Instant,
}

#[derive(Default)]
struct SessionState {
    sessions: HashMap<[u8; 32], Session>,
    setup_code: Option<String>,
    /// 按客户端地址分别计数，单个来源的失败不会锁住其他来源。
    throttle: HashMap<IpAddr, Throttle>,
}

pub(crate) struct Sessions {
    state: Mutex<SessionState>,
}

impl Sessions {
    pub(crate) fn new(needs_setup: bool) -> Self {
        Self {
            state: Mutex::new(SessionState {
                setup_code: needs_setup.then(|| token::generate()[..12].to_owned()),
                ..Default::default()
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, SessionState> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        state.sessions.retain(|_, s| s.expires > now);
        state
    }

    pub(crate) fn setup_code(&self) -> Option<String> {
        self.lock().setup_code.clone()
    }

    /// 登录与初始化共用的失败节流；返回剩余锁定秒数。
    fn throttled(&self, ip: IpAddr) -> Option<u64> {
        let mut state = self.lock();
        let now = Instant::now();
        match state.throttle.get(&ip).and_then(|t| t.locked_until) {
            Some(until) if until > now => Some(until.duration_since(now).as_secs().max(1)),
            Some(_) => {
                state.throttle.remove(&ip);
                None
            }
            None => None,
        }
    }

    fn failure(&self, ip: IpAddr) {
        let mut state = self.lock();
        let now = Instant::now();
        if state.throttle.len() >= MAX_THROTTLED_CLIENTS {
            state
                .throttle
                .retain(|_, t| t.locked_until.is_some_and(|until| until > now));
        }
        let entry = state.throttle.entry(ip).or_default();
        entry.failures += 1;
        if entry.failures >= MAX_FAILURES {
            entry.locked_until = Some(now + LOCKOUT);
        }
    }

    /// 验证通过后清掉该来源的输错记录，零散的输错不会跨多次成功登录累计成锁定。
    fn success(&self, ip: IpAddr) {
        self.lock().throttle.remove(&ip);
    }

    fn create(&self) -> (String, String) {
        let mut state = self.lock();
        if state.sessions.len() >= MAX_SESSIONS
            && let Some(oldest) = state
                .sessions
                .iter()
                .min_by_key(|(_, s)| s.expires)
                .map(|(k, _)| *k)
        {
            state.sessions.remove(&oldest);
        }
        let sid = token::generate();
        let csrf = token::generate();
        state.sessions.insert(
            hash_secret(&sid).0,
            Session {
                csrf: csrf.clone(),
                expires: Instant::now() + SESSION_TTL,
            },
        );
        (sid, csrf)
    }

    fn csrf_for(&self, sid: &str) -> Option<String> {
        self.lock()
            .sessions
            .get(&hash_secret(sid).0)
            .map(|s| s.csrf.clone())
    }

    fn remove(&self, sid: &str) {
        self.lock().sessions.remove(&hash_secret(sid).0);
    }

    fn clear_except(&self, sid: Option<&str>) {
        let keep = sid.map(|s| hash_secret(s).0);
        self.lock().sessions.retain(|k, _| Some(*k) == keep);
    }
}

fn cookie_sid(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map(|(_, value)| value.to_owned())
}

fn session_cookie(gw: &Gateway, sid: &str, max_age: u64) -> HeaderValue {
    let secure = if gw.config.cookie_secure {
        "; Secure"
    } else {
        ""
    };
    HeaderValue::from_str(&format!(
        "{COOKIE}={sid}; Path=/admin; HttpOnly; SameSite=Strict; Max-Age={max_age}{secure}"
    ))
    .unwrap_or(HeaderValue::from_static(""))
}

fn fail(code: u16, message: impl Into<String>) -> Response {
    (
        StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        Json(json!({ "error": message.into() })),
    )
        .into_response()
}

fn ok(body: Value) -> Response {
    Json(body).into_response()
}

fn bad(e: String) -> Response {
    let code = if e.ends_with("not found") { 404 } else { 400 };
    fail(code, e)
}

pub(crate) fn router(gateway: Gw) -> Router {
    let protected = Router::new()
        .route("/logout", post(logout))
        .route("/password", post(change_password))
        .route("/overview", get(overview))
        .route("/hosts", get(hosts_list).post(host_create))
        .route("/hosts/probe", post(host_probe))
        .route("/hosts/{id}", put(host_update).delete(host_delete))
        .route("/hosts/{id}/test", post(host_test))
        .route("/tokens", get(tokens_list).post(token_create))
        .route("/tokens/{id}", put(token_update).delete(token_delete))
        .route("/tokens/{id}/rotate", post(token_rotate))
        .route("/approvals", get(approvals))
        .route("/approvals/{id}/decide", post(approval_decide))
        .route("/grants/{id}", delete(grant_revoke))
        .route("/jobs/{id}/cancel", post(job_cancel))
        .route("/logs", get(logs))
        .route("/entry", get(entry_get).put(entry_put))
        .route("/entry/tailscale/logout", post(entry_tailscale_logout))
        .layer(middleware::from_fn_with_state(
            gateway.clone(),
            require_session,
        ));
    Router::new()
        .route("/session", get(session))
        .route("/setup", post(setup))
        .route("/login", post(login))
        .merge(protected)
        .layer(middleware::from_fn(no_store))
        .with_state(gateway)
}

async fn no_store(req: axum::extract::Request, next: Next) -> Response {
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn require_session(
    State(gw): State<Gw>,
    req: axum::extract::Request,
    next: Next,
) -> Response {
    let Some(csrf) = cookie_sid(req.headers()).and_then(|sid| gw.sessions.csrf_for(&sid)) else {
        return fail(401, "sign in required");
    };
    if req.method() != Method::GET {
        let sent = req
            .headers()
            .get(CSRF_HEADER)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if sent.as_bytes().ct_eq(csrf.as_bytes()).unwrap_u8() != 1 {
            return fail(403, "invalid CSRF token");
        }
    }
    next.run(req).await
}

/// 未登录的写接口也要求自定义请求头，跨站表单无法携带。
fn has_csrf_header(headers: &HeaderMap) -> bool {
    headers.contains_key(CSRF_HEADER)
}

async fn session(State(gw): State<Gw>, headers: HeaderMap) -> Response {
    let csrf = cookie_sid(&headers).and_then(|sid| gw.sessions.csrf_for(&sid));
    ok(json!({
        "configured": gw.admin.configured(),
        "authenticated": csrf.is_some(),
        "csrf": csrf,
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

fn signed_in(gw: &Gw) -> Response {
    let (sid, csrf) = gw.sessions.create();
    let mut response = ok(json!({ "authenticated": true, "csrf": csrf }));
    response.headers_mut().insert(
        header::SET_COOKIE,
        session_cookie(gw, &sid, SESSION_TTL.as_secs()),
    );
    response
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetupBody {
    setup_code: String,
    password: String,
}

async fn setup(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<SetupBody>,
) -> Response {
    if !has_csrf_header(&headers) {
        return fail(403, "missing CSRF header");
    }
    if gw.admin.configured() {
        return fail(409, "the administrator password is already set");
    }
    if let Some(secs) = gw.sessions.throttled(addr.ip()) {
        return fail(429, format!("too many attempts; retry in {secs}s"));
    }
    let expected = gw.sessions.setup_code().unwrap_or_default();
    if expected.is_empty()
        || expected
            .as_bytes()
            .ct_eq(body.setup_code.trim().as_bytes())
            .unwrap_u8()
            != 1
    {
        gw.sessions.failure(addr.ip());
        return fail(403, "setup code is incorrect; see the container log");
    }
    if let Err(e) = gw.admin.set_password(&body.password) {
        return fail(400, e);
    }
    gw.sessions.lock().setup_code = None;
    gw.sessions.success(addr.ip());
    gw.runtime_log("info", "administrator password initialized");
    signed_in(&gw)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoginBody {
    password: String,
}

async fn login(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<LoginBody>,
) -> Response {
    if !has_csrf_header(&headers) {
        return fail(403, "missing CSRF header");
    }
    if let Some(secs) = gw.sessions.throttled(addr.ip()) {
        return fail(429, format!("too many attempts; retry in {secs}s"));
    }
    let gateway = gw.clone();
    let verified = tokio::task::spawn_blocking(move || gateway.admin.verify(&body.password))
        .await
        .unwrap_or(false);
    if !verified {
        gw.sessions.failure(addr.ip());
        gw.runtime_log("warn", "administrator sign-in failed");
        return fail(401, "incorrect password");
    }
    gw.sessions.success(addr.ip());
    gw.runtime_log("info", "administrator signed in");
    signed_in(&gw)
}

async fn logout(State(gw): State<Gw>, headers: HeaderMap) -> Response {
    if let Some(sid) = cookie_sid(&headers) {
        gw.sessions.remove(&sid);
    }
    let mut response = ok(json!({ "authenticated": false }));
    response
        .headers_mut()
        .insert(header::SET_COOKIE, session_cookie(&gw, "", 0));
    response
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PasswordBody {
    current: String,
    new: String,
}

async fn change_password(
    State(gw): State<Gw>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<PasswordBody>,
) -> Response {
    if let Some(secs) = gw.sessions.throttled(addr.ip()) {
        return fail(429, format!("too many attempts; retry in {secs}s"));
    }
    let gateway = gw.clone();
    let current = body.current;
    let verified = tokio::task::spawn_blocking(move || gateway.admin.verify(&current))
        .await
        .unwrap_or(false);
    if !verified {
        gw.sessions.failure(addr.ip());
        return fail(403, "current password is incorrect");
    }
    if let Err(e) = gw.admin.set_password(&body.new) {
        return fail(400, e);
    }
    gw.sessions.clear_except(cookie_sid(&headers).as_deref());
    gw.runtime_log("info", "administrator password changed");
    ok(json!({ "ok": true }))
}

async fn overview(State(gw): State<Gw>) -> Response {
    let hosts = gw.hosts.list();
    let tokens = gw.tokens.list();
    ok(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "listen": gw.config.listen.to_string(),
        "public_key": gw.ssh.public_key(),
        "key_path": gw.ssh.key_path().display().to_string(),
        "hosts": hosts.len(),
        "hosts_enabled": hosts.iter().filter(|h| h.enabled).count(),
        "tokens": tokens.len(),
        "tokens_enabled": tokens.iter().filter(|t| t.enabled).count(),
        "pending": gw.jobs.pending().len(),
        "grants": gw.jobs.grants().len(),
    }))
}

async fn entry_get(State(gw): State<Gw>) -> Response {
    ok(gw.entry.view())
}

async fn entry_put(State(gw): State<Gw>, Json(body): Json<super::entry::EntryUpdate>) -> Response {
    if let Err(e) = gw.entry.save(&body) {
        return fail(400, e);
    }
    gw.runtime_log(
        "info",
        &format!(
            "entry settings changed: enabled={} kind={:?}",
            body.enabled, body.kind
        ),
    );
    gw.entry.apply(body.tailscale_auth_key).await;
    ok(gw.entry.view())
}

async fn entry_tailscale_logout(State(gw): State<Gw>) -> Response {
    if let Err(e) = gw.entry.logout_tailscale().await {
        return fail(502, e);
    }
    gw.runtime_log("info", "entry: signed out of Tailscale");
    ok(gw.entry.view())
}

fn host_json(host: &super::store::HostRecord) -> Value {
    let fingerprint = ssh::parse_host_key(&host.host_key)
        .map(|k| ssh::fingerprint(&k))
        .unwrap_or_default();
    let mut value = serde_json::to_value(host).unwrap_or_default();
    value["fingerprint"] = json!(fingerprint);
    value
}

async fn hosts_list(State(gw): State<Gw>) -> Response {
    let hosts: Vec<Value> = gw.hosts.list().iter().map(host_json).collect();
    ok(json!({ "hosts": hosts }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProbeBody {
    address: String,
    #[serde(default)]
    port: Option<u16>,
}

async fn host_probe(Json(body): Json<ProbeBody>) -> Response {
    let address = body.address.trim();
    if address.is_empty() || address.len() > 253 {
        return fail(400, "host address is invalid");
    }
    match SshPool::probe(address, body.port.unwrap_or(22)).await {
        Ok(key) => ok(json!({
            "host_key": key.to_openssh().unwrap_or_default(),
            "fingerprint": ssh::fingerprint(&key),
            "algorithm": key.algorithm().as_str(),
        })),
        Err(e) => fail(502, e),
    }
}

async fn host_create(State(gw): State<Gw>, Json(draft): Json<HostDraft>) -> Response {
    match gw.hosts.create(draft) {
        Ok(host) => {
            gw.runtime_log("info", &format!("host {} added", host.id));
            ok(host_json(&host))
        }
        Err(e) => bad(e),
    }
}

async fn host_update(
    State(gw): State<Gw>,
    Path(id): Path<String>,
    Json(draft): Json<HostDraft>,
) -> Response {
    match gw.hosts.update(&id, draft) {
        Ok(host) => {
            gw.ssh.forget(&id).await;
            gw.jobs.drop_grants(None, Some(&id));
            gw.runtime_log("info", &format!("host {id} updated"));
            ok(host_json(&host))
        }
        Err(e) => bad(e),
    }
}

async fn host_delete(State(gw): State<Gw>, Path(id): Path<String>) -> Response {
    // 令牌授权与主机清单在同一把锁内一起变更：先收回令牌授权，主机清单保存失败就原样还回，
    // 期间不会有新保存的令牌指向这台即将删除的主机。
    let revoked = {
        let _scope = gw.scope_lock();
        if gw.hosts.get(&id).is_none() {
            return bad("host not found".into());
        }
        let undo = match gw.tokens.forget_host(&id) {
            Ok(undo) => undo,
            Err(e) => return bad(e),
        };
        let revoked = undo.revoked.len();
        if let Err(e) = gw.hosts.delete(&id) {
            if let Err(restore) = gw.tokens.restore_host(&id, undo) {
                gw.runtime_log(
                    "error",
                    &format!("host {id} was not removed and its token scopes could not be restored: {restore}"),
                );
            }
            return bad(e);
        }
        revoked
    };
    gw.ssh.forget(&id).await;
    gw.jobs.drop_grants(None, Some(&id));
    gw.runtime_log(
        "info",
        &format!("host {id} removed; {revoked} token(s) limited to it revoked"),
    );
    ok(json!({ "ok": true, "revoked_tokens": revoked }))
}

/// 令牌只能授权给当前存在的主机；调用方须持有 `scope_lock`。
fn unknown_host(gw: &Gateway, draft: &TokenDraft) -> Option<String> {
    draft
        .hosts
        .iter()
        .flatten()
        .find(|id| gw.hosts.get(id.trim()).is_none())
        .map(|id| format!("host {} not found", id.trim()))
}

async fn host_test(State(gw): State<Gw>, Path(id): Path<String>) -> Response {
    let Some(host) = gw.hosts.get(&id) else {
        return fail(404, "host not found");
    };
    let (_tx, rx) = tokio::sync::watch::channel(false);
    let identity = match gw
        .ssh
        .exec(
            &host,
            "id -un; uname -sr",
            Duration::from_secs(15),
            4096,
            rx,
        )
        .await
    {
        Ok(ExecEnd::Finished(out)) => String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        Ok(_) => return ok(json!({ "ok": false, "error": "test command timed out" })),
        Err(e) => return ok(json!({ "ok": false, "error": e })),
    };
    let mut roots = Vec::new();
    match gw.ssh.sftp(&host).await {
        Ok(sftp) => {
            for root in &host.roots {
                let exists = sftp
                    .metadata(root.as_str())
                    .await
                    .is_ok_and(|m| m.file_type().is_dir());
                roots.push(json!({ "path": root, "ok": exists }));
            }
            let _ = sftp.close().await;
        }
        Err(e) => {
            return ok(json!({ "ok": false, "identity": identity, "error": e }));
        }
    }
    ok(json!({ "ok": true, "identity": identity, "roots": roots }))
}

async fn tokens_list(State(gw): State<Gw>) -> Response {
    ok(json!({ "tokens": gw.tokens.list() }))
}

async fn token_create(State(gw): State<Gw>, Json(draft): Json<TokenDraft>) -> Response {
    let created = {
        let _scope = gw.scope_lock();
        match unknown_host(&gw, &draft) {
            Some(e) => Err(e),
            None => gw.tokens.create(draft),
        }
    };
    match created {
        Ok((token, secret)) => {
            gw.runtime_log("info", &format!("token {} created", token.id));
            ok(json!({ "token": token, "secret": secret }))
        }
        Err(e) => bad(e),
    }
}

async fn token_update(
    State(gw): State<Gw>,
    Path(id): Path<String>,
    Json(draft): Json<TokenDraft>,
) -> Response {
    let updated = {
        let _scope = gw.scope_lock();
        match unknown_host(&gw, &draft) {
            Some(e) => Err(e),
            None => gw.tokens.update(&id, draft),
        }
    };
    match updated {
        Ok(token) => {
            gw.jobs.drop_grants(Some(&id), None);
            gw.runtime_log("info", &format!("token {id} updated"));
            ok(json!({ "token": token }))
        }
        Err(e) => bad(e),
    }
}

async fn token_rotate(State(gw): State<Gw>, Path(id): Path<String>) -> Response {
    match gw.tokens.rotate(&id) {
        Ok((token, secret)) => {
            gw.jobs.drop_grants(Some(&id), None);
            gw.runtime_log("info", &format!("token {id} rotated"));
            ok(json!({ "token": token, "secret": secret }))
        }
        Err(e) => bad(e),
    }
}

async fn token_delete(State(gw): State<Gw>, Path(id): Path<String>) -> Response {
    match gw.tokens.delete(&id) {
        Ok(()) => {
            gw.jobs.drop_grants(Some(&id), None);
            gw.runtime_log("info", &format!("token {id} deleted"));
            ok(json!({ "ok": true }))
        }
        Err(e) => bad(e),
    }
}

async fn approvals(State(gw): State<Gw>) -> Response {
    ok(json!({
        "pending": gw.jobs.pending(),
        "grants": gw.jobs.grants(),
        "recent": gw.jobs.recent(50),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DecideBody {
    approve: bool,
    #[serde(default)]
    grant_minutes: Option<u32>,
}

async fn approval_decide(
    State(gw): State<Gw>,
    Path(id): Path<String>,
    Json(body): Json<DecideBody>,
) -> Response {
    match Jobs::decide(&gw, &id, body.approve, body.grant_minutes) {
        Ok(job) => {
            gw.runtime_log(
                "info",
                &format!(
                    "command {} on host {} {} by the administrator",
                    job.id,
                    job.host,
                    if body.approve { "approved" } else { "denied" }
                ),
            );
            ok(json!({ "job": job }))
        }
        Err((code, message)) => fail(code, message),
    }
}

async fn grant_revoke(State(gw): State<Gw>, Path(id): Path<String>) -> Response {
    if gw.jobs.revoke_grant(&id) {
        ok(json!({ "ok": true }))
    } else {
        fail(404, "grant not found")
    }
}

async fn job_cancel(State(gw): State<Gw>, Path(id): Path<String>) -> Response {
    match gw.jobs.cancel(&id, None) {
        Ok(job) => ok(json!({ "job": job })),
        Err((code, message)) => fail(code, message),
    }
}

#[derive(Deserialize)]
struct LogsQuery {
    kind: Option<String>,
    after: Option<u64>,
    limit: Option<usize>,
}

async fn logs(State(gw): State<Gw>, Query(q): Query<LogsQuery>) -> Response {
    let source = match q.kind.as_deref() {
        Some("runtime") => &gw.runtime,
        _ => &gw.audit,
    };
    ok(json!(
        source.recent(q.after, q.limit.unwrap_or(200).clamp(1, 500))
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_in_throttle_is_per_address_and_resets_on_success() {
        let sessions = Sessions::new(false);
        let a: IpAddr = "10.0.0.1".parse().unwrap();
        let b: IpAddr = "10.0.0.2".parse().unwrap();
        for _ in 0..MAX_FAILURES - 1 {
            sessions.failure(a);
        }
        sessions.success(a);
        sessions.failure(a);
        assert!(sessions.throttled(a).is_none());
        for _ in 0..MAX_FAILURES {
            sessions.failure(a);
        }
        assert!(sessions.throttled(a).is_some());
        assert!(sessions.throttled(b).is_none());
    }
}
