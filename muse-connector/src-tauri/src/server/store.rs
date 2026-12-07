//! 网关持久化：主机清单、Muse 令牌与管理员口令，全部落在数据目录。
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::core::agent_tokens::{
    self, AgentPrincipal, AgentTokenRecord, AgentTokenScopes, LoadedAgentToken,
};
use crate::core::audit::now_iso;
use crate::core::token;

pub(crate) const MAX_HOSTS: usize = 64;
const MAX_ROOTS: usize = 16;
const MAX_STORE_BYTES: u64 = 512 * 1024;
const PASSWORD_ROUNDS: u32 = 200_000;
pub(crate) const MIN_PASSWORD_CHARS: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HostRecord {
    pub id: String,
    pub name: String,
    pub address: String,
    pub port: u16,
    pub user: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_path: Option<String>,
    /// OpenSSH 公钥行；连接时必须与目标主机出示的主机密钥一致。
    pub host_key: String,
    pub roots: Vec<String>,
    pub enabled: bool,
    pub read_only: bool,
    pub exec_enabled: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostDraft {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub address: String,
    #[serde(default = "default_ssh_port")]
    pub port: u16,
    pub user: String,
    #[serde(default)]
    pub key_path: Option<String>,
    pub host_key: String,
    #[serde(default)]
    pub roots: Vec<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub exec_enabled: bool,
}

fn default_ssh_port() -> u16 {
    22
}
fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize)]
struct HostFile {
    version: u32,
    hosts: Vec<HostRecord>,
}

/// 把绝对 POSIX 路径规整为不含 `.`、`..` 与重复分隔符的形式。
pub(crate) fn normalize_remote_path(raw: &str) -> Result<String, String> {
    if !raw.starts_with('/') {
        return Err("path must be absolute".into());
    }
    if raw.len() > 4096 || raw.chars().any(|c| c.is_control()) {
        return Err("path is invalid".into());
    }
    let mut parts = Vec::new();
    for seg in raw.split('/') {
        match seg {
            "" | "." => {}
            ".." => return Err("path must not contain '..'".into()),
            other => parts.push(other),
        }
    }
    Ok(format!("/{}", parts.join("/")))
}

pub(crate) fn valid_host_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 32
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

fn slugify(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-');
    out.chars()
        .take(32)
        .collect::<String>()
        .trim_matches('-')
        .to_owned()
}

fn validate_host(draft: HostDraft, id: String, created_at: String) -> Result<HostRecord, String> {
    let name = draft.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 48 || name.chars().any(|c| c.is_control()) {
        return Err("host name must be 1-48 characters".into());
    }
    if !valid_host_id(&id) {
        return Err("host id must be 1-32 characters of a-z, 0-9 or '-'".into());
    }
    let address = draft.address.trim().to_owned();
    if address.is_empty()
        || address.len() > 253
        || !address
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_'))
    {
        return Err("host address is invalid".into());
    }
    if draft.port == 0 {
        return Err("SSH port is invalid".into());
    }
    let user = draft.user.trim().to_owned();
    if user.is_empty()
        || user.len() > 64
        || !user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '$'))
    {
        return Err("SSH user is invalid".into());
    }
    let key_path = match draft.key_path.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(path) => {
            if !path.starts_with('/') || path.len() > 1024 || path.chars().any(|c| c.is_control()) {
                return Err("private key path must be an absolute path in the container".into());
            }
            Some(path.to_owned())
        }
    };
    let host_key = draft.host_key.trim().to_owned();
    if super::ssh::parse_host_key(&host_key).is_err() {
        return Err("host key is missing or invalid; fetch and confirm it first".into());
    }
    if draft.roots.len() > MAX_ROOTS {
        return Err("too many allowed directories".into());
    }
    let mut roots = BTreeSet::new();
    for raw in &draft.roots {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        roots.insert(normalize_remote_path(trimmed)?);
    }
    Ok(HostRecord {
        id,
        name,
        address,
        port: draft.port,
        user,
        key_path,
        host_key,
        roots: roots.into_iter().collect(),
        enabled: draft.enabled,
        read_only: draft.read_only,
        exec_enabled: draft.exec_enabled,
        created_at,
    })
}

pub struct HostStore {
    path: PathBuf,
    hosts: Mutex<Vec<HostRecord>>,
}

impl HostStore {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let hosts = match token::load_bytes_limited(&path, MAX_STORE_BYTES) {
            Ok(bytes) => {
                let file: HostFile = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
                if file.version != 1 {
                    return Err(io::Error::other("unsupported hosts store version"));
                }
                file.hosts
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            path,
            hosts: Mutex::new(hosts),
        })
    }

    fn save(&self, hosts: &[HostRecord]) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(&HostFile {
            version: 1,
            hosts: hosts.to_vec(),
        })
        .map_err(|e| e.to_string())?;
        token::save_bytes(&self.path, &bytes).map_err(|e| format!("failed to save hosts: {e}"))
    }

    pub fn list(&self) -> Vec<HostRecord> {
        self.hosts.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn get(&self, id: &str) -> Option<HostRecord> {
        self.list().into_iter().find(|h| h.id == id)
    }

    pub fn create(&self, draft: HostDraft) -> Result<HostRecord, String> {
        let mut hosts = self.hosts.lock().unwrap_or_else(|e| e.into_inner());
        if hosts.len() >= MAX_HOSTS {
            return Err("host limit reached".into());
        }
        let mut id = draft.id.trim().to_owned();
        if id.is_empty() {
            let base = match slugify(&draft.name) {
                s if s.is_empty() => "host".to_owned(),
                s => s,
            };
            id = base.clone();
            let mut n = 2;
            while hosts.iter().any(|h| h.id == id) {
                let suffix = format!("-{n}");
                id = format!(
                    "{}{suffix}",
                    base.chars().take(32 - suffix.len()).collect::<String>()
                );
                n += 1;
            }
        } else if hosts.iter().any(|h| h.id == id) {
            return Err("host id already exists".into());
        }
        let record = validate_host(draft, id, now_iso())?;
        let mut next = hosts.clone();
        next.push(record.clone());
        self.save(&next)?;
        *hosts = next;
        Ok(record)
    }

    pub fn update(&self, id: &str, draft: HostDraft) -> Result<HostRecord, String> {
        let mut hosts = self.hosts.lock().unwrap_or_else(|e| e.into_inner());
        let idx = hosts
            .iter()
            .position(|h| h.id == id)
            .ok_or("host not found")?;
        let record = validate_host(draft, id.to_owned(), hosts[idx].created_at.clone())?;
        let mut next = hosts.clone();
        next[idx] = record.clone();
        self.save(&next)?;
        *hosts = next;
        Ok(record)
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        let mut hosts = self.hosts.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = hosts.clone();
        let before = next.len();
        next.retain(|h| h.id != id);
        if next.len() == before {
            return Err("host not found".into());
        }
        self.save(&next)?;
        *hosts = next;
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenDraft {
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub scopes: AgentTokenScopes,
    /// `None` 表示可用全部主机。
    #[serde(default)]
    pub hosts: Option<BTreeSet<String>>,
    #[serde(default = "yes")]
    pub enabled: bool,
}

/// `TokenStore::forget_host` 的结果：被吊销的令牌，以及被收窄授权的令牌 ID。
#[derive(Default)]
pub struct ForgottenHost {
    pub(crate) revoked: Vec<LoadedAgentToken>,
    trimmed: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TokenView {
    pub id: String,
    pub muse_name: Option<String>,
    pub note: String,
    pub token_hint: String,
    pub enabled: bool,
    pub scopes: AgentTokenScopes,
    pub hosts: Option<Vec<String>>,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

impl From<&AgentTokenRecord> for TokenView {
    fn from(r: &AgentTokenRecord) -> Self {
        Self {
            id: r.id.clone(),
            muse_name: r.muse_name.clone(),
            note: r.note.clone(),
            token_hint: r.token_hint.clone(),
            enabled: r.enabled,
            scopes: r.scopes,
            hosts: r.roots.as_ref().map(|s| s.iter().cloned().collect()),
            created_at: r.created_at.clone(),
            last_used_at: r.last_used_at.clone(),
        }
    }
}

fn sanitize_hosts(hosts: Option<BTreeSet<String>>) -> Result<Option<BTreeSet<String>>, String> {
    let Some(hosts) = hosts else { return Ok(None) };
    if hosts.is_empty() {
        return Err("select at least one host, or allow all hosts".into());
    }
    if hosts.iter().any(|h| !valid_host_id(h)) {
        return Err("host scope is invalid".into());
    }
    Ok(Some(hosts))
}

pub struct TokenStore {
    path: PathBuf,
    tokens: Mutex<Vec<LoadedAgentToken>>,
}

impl TokenStore {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let tokens = match agent_tokens::load_store(&path) {
            Ok(tokens) => tokens,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            path,
            tokens: Mutex::new(tokens),
        })
    }

    fn commit(
        &self,
        guard: &mut Vec<LoadedAgentToken>,
        next: Vec<LoadedAgentToken>,
    ) -> Result<(), String> {
        agent_tokens::save_store(&self.path, &next)
            .map_err(|e| format!("failed to save tokens: {e}"))?;
        *guard = next;
        Ok(())
    }

    pub fn list(&self) -> Vec<TokenView> {
        self.tokens
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(|t| TokenView::from(&t.record))
            .collect()
    }

    pub(crate) fn authenticate(&self, header: Option<&str>) -> Option<AgentPrincipal> {
        let mut tokens = self.tokens.lock().unwrap_or_else(|e| e.into_inner());
        let idx = agent_tokens::authenticate_index(&tokens, header)?;
        let now = now_iso();
        // 仅按分钟粒度刷新，避免每次请求都写盘。
        let stale = tokens[idx]
            .record
            .last_used_at
            .as_deref()
            .is_none_or(|prev| prev.get(..16) != now.get(..16));
        if stale {
            tokens[idx].record.last_used_at = Some(now);
            let _ = agent_tokens::save_store(&self.path, &tokens);
        }
        Some(AgentPrincipal::from_record(&tokens[idx].record))
    }

    /// 令牌当前是否仍可在该主机上执行命令。
    pub(crate) fn may_exec(&self, id: &str, host: &str) -> bool {
        self.tokens
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|t| t.record.id == id)
            .is_some_and(|t| {
                t.record.enabled
                    && t.record.scopes.exec
                    && t.record.roots.as_ref().is_none_or(|h| h.contains(host))
            })
    }

    /// 主机删除后收回限定到它的授权，避免同名新主机继承；只剩这台主机的令牌随之吊销，
    /// 因为空授权列表不是合法的存盘记录。返回值可交给 `restore_host` 撤销。
    pub fn forget_host(&self, host: &str) -> Result<ForgottenHost, String> {
        let mut tokens = self.tokens.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = tokens.clone();
        let mut undo = ForgottenHost::default();
        for item in &mut next {
            if let Some(hosts) = item.record.roots.as_mut()
                && hosts.remove(host)
                && !hosts.is_empty()
            {
                undo.trimmed.push(item.record.id.clone());
            }
        }
        let (kept, revoked) = next
            .into_iter()
            .partition(|t| t.record.roots.as_ref().is_none_or(|h| !h.is_empty()));
        undo.revoked = revoked;
        if !undo.trimmed.is_empty() || !undo.revoked.is_empty() {
            self.commit(&mut tokens, kept)?;
        }
        Ok(undo)
    }

    /// 主机删除未能落盘时，把 `forget_host` 收回的授权原样还回去。
    pub fn restore_host(&self, host: &str, undo: ForgottenHost) -> Result<(), String> {
        if undo.trimmed.is_empty() && undo.revoked.is_empty() {
            return Ok(());
        }
        let mut tokens = self.tokens.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = tokens.clone();
        for item in &mut next {
            if undo.trimmed.contains(&item.record.id)
                && let Some(hosts) = item.record.roots.as_mut()
            {
                hosts.insert(host.to_owned());
            }
        }
        for mut item in undo.revoked {
            item.record.roots = Some(BTreeSet::from([host.to_owned()]));
            next.push(item);
        }
        self.commit(&mut tokens, next)
    }

    pub fn create(&self, draft: TokenDraft) -> Result<(TokenView, String), String> {
        let mut tokens = self.tokens.lock().unwrap_or_else(|e| e.into_inner());
        if tokens.len() >= agent_tokens::MAX_AGENT_TOKENS {
            return Err("token limit reached".into());
        }
        let (secret, token_hash, digest, token_hint) = agent_tokens::generate_secret();
        let record = AgentTokenRecord {
            id: agent_tokens::generate_token_id(),
            muse_name: None,
            previous_muse_name: None,
            muse_name_updated_at: None,
            note: agent_tokens::sanitize_note(&draft.note)?,
            token_hash,
            token_hint,
            enabled: draft.enabled,
            scopes: draft.scopes,
            roots: sanitize_hosts(draft.hosts)?,
            created_at: now_iso(),
            last_used_at: None,
        };
        let view = TokenView::from(&record);
        let mut next = tokens.clone();
        next.push(LoadedAgentToken { record, digest });
        self.commit(&mut tokens, next)?;
        Ok((view, secret))
    }

    pub fn update(&self, id: &str, draft: TokenDraft) -> Result<TokenView, String> {
        let mut tokens = self.tokens.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = tokens.clone();
        let item = next
            .iter_mut()
            .find(|t| t.record.id == id)
            .ok_or("token not found")?;
        item.record.note = agent_tokens::sanitize_note(&draft.note)?;
        item.record.scopes = draft.scopes;
        item.record.roots = sanitize_hosts(draft.hosts)?;
        item.record.enabled = draft.enabled;
        let view = TokenView::from(&item.record);
        self.commit(&mut tokens, next)?;
        Ok(view)
    }

    pub fn rotate(&self, id: &str) -> Result<(TokenView, String), String> {
        let mut tokens = self.tokens.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = tokens.clone();
        let item = next
            .iter_mut()
            .find(|t| t.record.id == id)
            .ok_or("token not found")?;
        let (secret, token_hash, digest, token_hint) = agent_tokens::generate_secret();
        item.record.token_hash = token_hash;
        item.record.token_hint = token_hint;
        item.digest = digest;
        let view = TokenView::from(&item.record);
        self.commit(&mut tokens, next)?;
        Ok((view, secret))
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        let mut tokens = self.tokens.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = tokens.clone();
        let before = next.len();
        next.retain(|t| t.record.id != id);
        if next.len() == before {
            return Err("token not found".into());
        }
        self.commit(&mut tokens, next)
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct AdminFile {
    version: u32,
    salt: String,
    hash: String,
    rounds: u32,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// PBKDF2-HMAC-SHA256，仅依赖仓库已有的 sha2。
fn pbkdf2_sha256(password: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
        let mut block = [0u8; 64];
        if key.len() > 64 {
            block[..32].copy_from_slice(&Sha256::digest(key));
        } else {
            block[..key.len()].copy_from_slice(key);
        }
        let mut inner = Sha256::new();
        inner.update(block.map(|b| b ^ 0x36));
        for part in parts {
            inner.update(part);
        }
        let mut outer = Sha256::new();
        outer.update(block.map(|b| b ^ 0x5c));
        outer.update(inner.finalize());
        outer.finalize().into()
    }
    let mut u = hmac(password, &[salt, &1u32.to_be_bytes()]);
    let mut out = u;
    for _ in 1..rounds {
        u = hmac(password, &[&u]);
        for (o, x) in out.iter_mut().zip(u) {
            *o ^= x;
        }
    }
    out
}

pub struct AdminStore {
    path: PathBuf,
    state: Mutex<Option<AdminFile>>,
}

impl AdminStore {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let state = match token::load_bytes_limited(&path, 4096) {
            Ok(bytes) => Some(serde_json::from_slice(&bytes).map_err(io::Error::other)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        Ok(Self {
            path,
            state: Mutex::new(state),
        })
    }

    pub fn configured(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }

    pub fn set_password(&self, password: &str) -> Result<(), String> {
        if password.chars().count() < MIN_PASSWORD_CHARS || password.len() > 256 {
            return Err(format!(
                "password must be {MIN_PASSWORD_CHARS}-256 characters"
            ));
        }
        let mut salt = [0u8; 16];
        getrandom::getrandom(&mut salt).map_err(|e| e.to_string())?;
        let file = AdminFile {
            version: 1,
            salt: hex(&salt),
            hash: hex(&pbkdf2_sha256(password.as_bytes(), &salt, PASSWORD_ROUNDS)),
            rounds: PASSWORD_ROUNDS,
        };
        let bytes = serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?;
        token::save_bytes(&self.path, &bytes)
            .map_err(|e| format!("failed to save admin password: {e}"))?;
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = Some(file);
        Ok(())
    }

    pub fn verify(&self, password: &str) -> bool {
        let Some(file) = self.state.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
            return false;
        };
        let decode = |s: &str| -> Option<Vec<u8>> {
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
                .collect()
        };
        let (Some(salt), Some(expected)) = (decode(&file.salt), decode(&file.hash)) else {
            return false;
        };
        let actual = pbkdf2_sha256(password.as_bytes(), &salt, file.rounds.clamp(1, 5_000_000));
        actual.ct_eq(&expected).unwrap_u8() == 1
    }
}

pub(crate) fn ensure_private_dir(path: &Path) -> io::Result<()> {
    std::fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_remote_paths() {
        assert_eq!(
            normalize_remote_path("/srv//app/./x/").unwrap(),
            "/srv/app/x"
        );
        assert_eq!(normalize_remote_path("/").unwrap(), "/");
        assert!(normalize_remote_path("srv").is_err());
        assert!(normalize_remote_path("/srv/../etc").is_err());
        assert!(normalize_remote_path("/srv/a\nb").is_err());
    }

    #[test]
    fn pbkdf2_matches_rfc_vector() {
        // RFC 7914 §11: PBKDF2-HMAC-SHA-256 ("passwd", "salt", 1, 64) 的前 32 字节。
        let out = pbkdf2_sha256(b"passwd", b"salt", 1);
        assert_eq!(
            hex(&out),
            "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc"
        );
    }

    #[test]
    fn admin_password_roundtrip() {
        let dir = std::env::temp_dir().join(format!("muselink-admin-{}", token::generate()));
        let store = AdminStore::open(dir.join("admin.json")).unwrap();
        assert!(!store.configured());
        assert!(store.set_password("short").is_err());
        store.set_password("correct horse battery").unwrap();
        assert!(store.verify("correct horse battery"));
        assert!(!store.verify("wrong"));
        let reopened = AdminStore::open(dir.join("admin.json")).unwrap();
        assert!(reopened.verify("correct horse battery"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn forgetting_a_host_keeps_the_token_store_loadable() {
        let dir = std::env::temp_dir().join(format!("muselink-tokens-{}", token::generate()));
        let path = dir.join("tokens.json");
        let store = TokenStore::open(path.clone()).unwrap();
        let draft = |hosts: Option<&[&str]>| TokenDraft {
            note: String::new(),
            scopes: AgentTokenScopes::default(),
            hosts: hosts.map(|h| h.iter().map(|s| s.to_string()).collect()),
            enabled: true,
        };
        store.create(draft(Some(&["web-1"]))).unwrap();
        store.create(draft(Some(&["web-1", "db-1"]))).unwrap();
        store.create(draft(None)).unwrap();
        let undo = store.forget_host("web-1").unwrap();
        assert_eq!(undo.revoked.len(), 1);
        let reopened = TokenStore::open(path.clone()).unwrap();
        let hosts: Vec<_> = reopened.list().into_iter().map(|t| t.hosts).collect();
        assert_eq!(hosts.len(), 2);
        assert!(
            hosts
                .iter()
                .all(|h| h.as_ref().is_none_or(|h| h.iter().all(|x| x != "web-1")))
        );
        store.restore_host("web-1", undo).unwrap();
        let restored = TokenStore::open(path).unwrap().list();
        assert_eq!(restored.len(), 3);
        let scoped = |t: &&TokenView| {
            t.hosts
                .as_ref()
                .is_some_and(|h| h.iter().any(|x| x == "web-1"))
        };
        assert_eq!(restored.iter().filter(scoped).count(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn slug_and_id_rules() {
        assert_eq!(slugify("Web Server #1"), "web-server-1");
        assert!(valid_host_id("web-1"));
        assert!(!valid_host_id("Web"));
        assert!(!valid_host_id("a/b"));
    }
}
