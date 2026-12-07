//! SSH 传输：连接池、主机密钥固定、命令执行与 SFTP 会话。
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::client::{self, Handle};
use russh::keys::ssh_key::LineEnding;
use russh::keys::ssh_key::private::Ed25519Keypair;
use russh::keys::{HashAlg, PrivateKey, PrivateKeyWithHashAlg, PublicKey, PublicKeyOrCertificate};
use russh::{ChannelMsg, Disconnect, Sig};
use russh_sftp::client::SftpSession;
use tokio::sync::watch;

use super::store::HostRecord;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(12);
const SFTP_TIMEOUT_SECS: u64 = 30;

pub(crate) fn parse_host_key(line: &str) -> Result<PublicKey, String> {
    PublicKey::from_openssh(line.trim()).map_err(|e| format!("invalid host key: {e}"))
}

pub(crate) fn fingerprint(key: &PublicKey) -> String {
    key.fingerprint(HashAlg::Sha256).to_string()
}

enum Expect {
    Pinned(PublicKey),
    Capture(Arc<Mutex<Option<PublicKey>>>),
}

pub(crate) struct Verifier {
    expect: Expect,
}

impl client::Handler for Verifier {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        // 不信任主机证书：只接受与登记值逐字节一致的主机公钥。
        let PublicKeyOrCertificate::PublicKey { key, .. } = server_public_key else {
            return Ok(false);
        };
        match &self.expect {
            Expect::Pinned(expected) => Ok(expected.key_data() == key.key_data()),
            Expect::Capture(slot) => {
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(key.clone());
                Ok(false)
            }
        }
    }
}

fn client_config() -> Arc<client::Config> {
    Arc::new(client::Config {
        inactivity_timeout: None,
        keepalive_interval: Some(Duration::from_secs(30)),
        keepalive_max: 3,
        ..Default::default()
    })
}

#[derive(Debug, Default)]
pub struct ExecOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub exit_code: Option<u32>,
    pub signal: Option<String>,
    pub truncated: bool,
}

#[derive(Debug)]
pub enum ExecEnd {
    Finished(ExecOutput),
    TimedOut(ExecOutput),
    Cancelled(ExecOutput),
}

struct Conn {
    handle: Arc<Handle<Verifier>>,
    signature: String,
}

pub struct SshPool {
    key_path: PathBuf,
    default_key: Arc<PrivateKey>,
    conns: tokio::sync::Mutex<HashMap<String, Conn>>,
}

fn load_key(path: &Path) -> Result<PrivateKey, String> {
    russh::keys::load_secret_key(path, None)
        .map_err(|e| format!("cannot load private key {}: {e}", path.display()))
}

impl SshPool {
    /// 读取或首次生成网关自己的 Ed25519 密钥（`<data>/keys/gateway_ed25519`）。
    pub fn open(keys_dir: &Path) -> Result<Self, String> {
        super::store::ensure_private_dir(keys_dir).map_err(|e| e.to_string())?;
        let key_path = keys_dir.join("gateway_ed25519");
        let key = if key_path.exists() {
            load_key(&key_path)?
        } else {
            let mut seed = [0u8; 32];
            getrandom::getrandom(&mut seed).map_err(|e| e.to_string())?;
            let mut key = PrivateKey::from(Ed25519Keypair::from_seed(&seed));
            key.set_comment("muselink-gateway");
            let pem = key
                .to_openssh(LineEnding::LF)
                .map_err(|e| format!("cannot encode gateway key: {e}"))?;
            crate::core::token::save_bytes(&key_path, pem.as_bytes())
                .map_err(|e| format!("cannot save gateway key: {e}"))?;
            key
        };
        Ok(Self {
            key_path,
            default_key: Arc::new(key),
            conns: tokio::sync::Mutex::new(HashMap::new()),
        })
    }

    pub fn public_key(&self) -> String {
        self.default_key
            .public_key()
            .to_openssh()
            .unwrap_or_default()
    }

    pub fn key_path(&self) -> &Path {
        &self.key_path
    }

    /// 只取回目标出示的主机密钥，不做认证。
    pub async fn probe(address: &str, port: u16) -> Result<PublicKey, String> {
        let slot = Arc::new(Mutex::new(None));
        let verifier = Verifier {
            expect: Expect::Capture(slot.clone()),
        };
        let result = tokio::time::timeout(
            CONNECT_TIMEOUT,
            client::connect(client_config(), (address, port), verifier),
        )
        .await;
        let captured = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
        match (captured, result) {
            (Some(key), _) => Ok(key),
            (None, Err(_)) => Err("connection timed out".into()),
            (None, Ok(Err(e))) => Err(format!("connection failed: {e}")),
            (None, Ok(Ok(_))) => Err("host did not present a host key".into()),
        }
    }

    async fn connect(&self, host: &HostRecord) -> Result<Handle<Verifier>, String> {
        let expected = parse_host_key(&host.host_key)?;
        let key = match &host.key_path {
            Some(path) => Arc::new(load_key(Path::new(path))?),
            None => self.default_key.clone(),
        };
        let verifier = Verifier {
            expect: Expect::Pinned(expected),
        };
        let mut handle = tokio::time::timeout(
            CONNECT_TIMEOUT,
            client::connect(
                client_config(),
                (host.address.as_str(), host.port),
                verifier,
            ),
        )
        .await
        .map_err(|_| "SSH connection timed out".to_owned())?
        .map_err(|e| match e {
            russh::Error::UnknownKey => {
                "host key mismatch: the server presented a different key than the pinned one"
                    .to_owned()
            }
            other => format!("SSH connection failed: {other}"),
        })?;
        let hash = handle
            .best_supported_rsa_hash()
            .await
            .map_err(|e| format!("SSH negotiation failed: {e}"))?
            .flatten();
        let auth = tokio::time::timeout(
            CONNECT_TIMEOUT,
            handle.authenticate_publickey(host.user.clone(), PrivateKeyWithHashAlg::new(key, hash)),
        )
        .await
        .map_err(|_| "SSH authentication timed out".to_owned())?
        .map_err(|e| format!("SSH authentication failed: {e}"))?;
        if !auth.success() {
            return Err("SSH authentication was rejected; add the gateway public key to the account's authorized_keys".into());
        }
        Ok(handle)
    }

    pub(crate) async fn handle(&self, host: &HostRecord) -> Result<Arc<Handle<Verifier>>, String> {
        let signature = format!(
            "{}\n{}\n{}\n{:?}\n{}",
            host.address, host.port, host.user, host.key_path, host.host_key
        );
        let mut conns = self.conns.lock().await;
        if let Some(conn) = conns.get(&host.id) {
            if conn.signature == signature && !conn.handle.is_closed() {
                return Ok(conn.handle.clone());
            }
            if let Some(old) = conns.remove(&host.id) {
                let _ = old
                    .handle
                    .disconnect(Disconnect::ByApplication, "", "en")
                    .await;
            }
        }
        let handle = Arc::new(self.connect(host).await?);
        conns.insert(
            host.id.clone(),
            Conn {
                handle: handle.clone(),
                signature,
            },
        );
        Ok(handle)
    }

    pub async fn forget(&self, host_id: &str) {
        if let Some(old) = self.conns.lock().await.remove(host_id) {
            let _ = old
                .handle
                .disconnect(Disconnect::ByApplication, "", "en")
                .await;
        }
    }

    pub async fn sftp(&self, host: &HostRecord) -> Result<SftpSession, String> {
        let handle = self.handle(host).await?;
        let channel = handle
            .channel_open_session()
            .await
            .map_err(|e| format!("cannot open SSH channel: {e}"))?;
        channel
            .request_subsystem(true, "sftp")
            .await
            .map_err(|e| format!("SFTP subsystem is unavailable: {e}"))?;
        let sftp = SftpSession::new(channel.into_stream())
            .await
            .map_err(|e| format!("SFTP handshake failed: {e}"))?;
        sftp.set_timeout(SFTP_TIMEOUT_SECS);
        Ok(sftp)
    }

    /// 在远端执行一条 shell 命令，输出按 `max_bytes` 截断。
    pub async fn exec(
        &self,
        host: &HostRecord,
        command: &str,
        timeout: Duration,
        max_bytes: usize,
        mut cancel: watch::Receiver<bool>,
    ) -> Result<ExecEnd, String> {
        let handle = self.handle(host).await?;
        let mut channel = handle
            .channel_open_session()
            .await
            .map_err(|e| format!("cannot open SSH channel: {e}"))?;
        // sshd 为每条命令新建会话，登录 shell 的 PID 即进程组号；先在 stderr 报告它，
        // 超时或取消时据此终止整个进程组。
        let marker = format!("muselink-{}:", &crate::core::token::generate()[..16]);
        let command = format!("echo \"{marker}$$\" >&2\n{command}");
        let mut group: Option<u32> = None;
        let mut marker_done = false;
        channel
            .exec(true, command)
            .await
            .map_err(|e| format!("cannot start command: {e}"))?;
        let _ = channel.eof().await;
        let mut out = ExecOutput::default();
        let deadline = tokio::time::sleep(timeout);
        tokio::pin!(deadline);
        let push = |buf: &mut Vec<u8>, data: &[u8], truncated: &mut bool| {
            let room = max_bytes.saturating_sub(buf.len());
            if data.len() > room {
                *truncated = true;
            }
            buf.extend_from_slice(&data[..data.len().min(room)]);
        };
        enum Stop {
            Timeout,
            Cancel,
        }
        let stop = loop {
            tokio::select! {
                msg = channel.wait() => match msg {
                    None => return Ok(ExecEnd::Finished(out)),
                    Some(ChannelMsg::Data { data }) => push(&mut out.stdout, &data, &mut out.truncated),
                    Some(ChannelMsg::ExtendedData { data, ext: 1 }) => {
                        push(&mut out.stderr, &data, &mut out.truncated);
                        if !marker_done && let Some(end) = out.stderr.iter().position(|b| *b == b'\n') {
                            marker_done = true;
                            let line = String::from_utf8_lossy(&out.stderr[..end]).into_owned();
                            if let Some(pid) = line.strip_prefix(marker.as_str()) {
                                group = pid.trim().parse().ok().filter(|pid| *pid > 1);
                                out.stderr.drain(..=end);
                            }
                        }
                    }
                    Some(ChannelMsg::ExitStatus { exit_status }) => out.exit_code = Some(exit_status),
                    Some(ChannelMsg::ExitSignal { signal_name, .. }) => out.signal = Some(format!("{signal_name:?}")),
                    Some(_) => {}
                },
                _ = &mut deadline => break Stop::Timeout,
                changed = cancel.changed() => {
                    if changed.is_err() || *cancel.borrow() {
                        break Stop::Cancel;
                    }
                }
            }
        };
        // 终止远端进程组；拿不到组号时退回通道信号。
        match group {
            Some(pid) => {
                let kill = format!(
                    "kill -TERM -{pid} 2>/dev/null; sleep 1; kill -KILL -{pid} 2>/dev/null"
                );
                if let Ok(killer) = handle.channel_open_session().await {
                    let _ = killer.exec(false, kill).await;
                    let _ = tokio::time::timeout(Duration::from_secs(3), async {
                        let mut killer = killer;
                        while killer.wait().await.is_some() {}
                    })
                    .await;
                }
            }
            None => {
                let _ = channel.signal(Sig::TERM).await;
                let _ = channel.signal(Sig::KILL).await;
            }
        }
        let _ = channel.close().await;
        Ok(match stop {
            Stop::Timeout => ExecEnd::TimedOut(out),
            Stop::Cancel => ExecEnd::Cancelled(out),
        })
    }
}

/// POSIX 单引号转义。
pub(crate) fn sh_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_for_posix_shell() {
        assert_eq!(sh_quote("a b"), "'a b'");
        assert_eq!(sh_quote("it's"), "'it'\\''s'");
    }
}
