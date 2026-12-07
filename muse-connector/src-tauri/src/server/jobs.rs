//! 命令作业与审批：只读命令直接执行，其余进入审批队列；限时授权只覆盖普通风险。
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::sync::watch;

use super::Gateway;
use super::policy::{RiskTier, classify};
use super::ssh::{ExecEnd, ExecOutput, sh_quote};
use super::store::{HostRecord, normalize_remote_path};
use crate::core::audit::now_iso;
use crate::core::token;

const MAX_JOBS: usize = 300;
const MAX_PENDING_PER_TOKEN: usize = 8;
const MAX_COMMAND_BYTES: usize = 16 * 1024;
const MAX_OUTPUT_BYTES: usize = 256 * 1024;
const APPROVAL_TTL: Duration = Duration::from_secs(15 * 60);
pub(crate) const DEFAULT_TIMEOUT_SECS: u64 = 60;
pub(crate) const MAX_TIMEOUT_SECS: u64 = 3600;
pub(crate) const MAX_GRANT_MINUTES: u32 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    PendingApproval,
    Running,
    Completed,
    Failed,
    Denied,
    Expired,
    Cancelled,
    TimedOut,
}

impl JobStatus {
    pub fn finished(self) -> bool {
        !matches!(self, Self::PendingApproval | Self::Running)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Job {
    pub id: String,
    pub host: String,
    pub host_name: String,
    pub token_id: String,
    pub token_label: String,
    pub command: String,
    pub cwd: Option<String>,
    pub reason: Option<String>,
    pub tier: RiskTier,
    pub risk_tags: Vec<&'static str>,
    pub status: JobStatus,
    pub timeout_sec: u64,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub exit_code: Option<u32>,
    pub signal: Option<String>,
    pub stdout: String,
    pub stderr: String,
    pub truncated: bool,
    pub error: Option<String>,
    /// `auto`（只读）、`grant`（限时授权）或 `admin`（人工审批）。
    pub approved_via: Option<&'static str>,
    #[serde(skip)]
    created: Instant,
    #[serde(skip)]
    cancel: Option<watch::Sender<bool>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Grant {
    pub id: String,
    pub token_id: String,
    pub token_label: String,
    pub host: String,
    pub created_at: String,
    pub expires_at: String,
    #[serde(skip)]
    deadline: Instant,
}

#[derive(Default)]
struct State {
    jobs: HashMap<String, Job>,
    order: VecDeque<String>,
    grants: Vec<Grant>,
}

#[derive(Default)]
pub struct Jobs {
    state: Mutex<State>,
}

pub struct ExecSubmit {
    pub command: String,
    pub cwd: Option<String>,
    pub reason: Option<String>,
    pub timeout_sec: Option<u64>,
}

impl State {
    fn sweep(&mut self) {
        let now = Instant::now();
        self.grants.retain(|g| g.deadline > now);
        for job in self.jobs.values_mut() {
            if job.status == JobStatus::PendingApproval
                && now.duration_since(job.created) > APPROVAL_TTL
            {
                job.status = JobStatus::Expired;
                job.finished_at = Some(now_iso());
                job.error = Some("approval request expired".into());
            }
        }
        while self.order.len() > MAX_JOBS {
            let Some(pos) = self
                .order
                .iter()
                .position(|id| self.jobs.get(id).is_none_or(|j| j.status.finished()))
            else {
                break;
            };
            if let Some(id) = self.order.remove(pos) {
                self.jobs.remove(&id);
            }
        }
    }
}

fn remote_command(command: &str, cwd: Option<&str>) -> String {
    match cwd {
        Some(dir) => format!("cd {} || exit 97\n{command}", sh_quote(dir)),
        None => command.to_owned(),
    }
}

impl Jobs {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.sweep();
        state
    }

    pub fn get(&self, id: &str) -> Option<Job> {
        self.lock().jobs.get(id).cloned()
    }

    pub fn pending(&self) -> Vec<Job> {
        let state = self.lock();
        state
            .order
            .iter()
            .filter_map(|id| state.jobs.get(id))
            .filter(|j| j.status == JobStatus::PendingApproval)
            .cloned()
            .collect()
    }

    pub fn recent(&self, limit: usize) -> Vec<Job> {
        let state = self.lock();
        state
            .order
            .iter()
            .rev()
            .filter_map(|id| state.jobs.get(id))
            .filter(|j| j.status != JobStatus::PendingApproval)
            .take(limit)
            .cloned()
            .collect()
    }

    pub fn grants(&self) -> Vec<Grant> {
        self.lock().grants.clone()
    }

    pub fn revoke_grant(&self, id: &str) -> bool {
        let mut state = self.lock();
        let before = state.grants.len();
        state.grants.retain(|g| g.id != id);
        state.grants.len() != before
    }

    /// 令牌或主机被改动、删除后，丢弃与之相关的限时授权。
    pub fn drop_grants(&self, token_id: Option<&str>, host: Option<&str>) {
        self.lock().grants.retain(|g| {
            !(token_id.is_some_and(|t| g.token_id == t) || host.is_some_and(|h| g.host == h))
        });
    }

    pub fn submit(
        gateway: &Arc<Gateway>,
        host: &HostRecord,
        token_id: &str,
        token_label: &str,
        req: ExecSubmit,
    ) -> Result<Job, (u16, String)> {
        let command = req.command.trim().to_owned();
        if command.is_empty() {
            return Err((400, "command is required".into()));
        }
        if command.len() > MAX_COMMAND_BYTES || command.contains('\0') {
            return Err((400, "command is too long or contains NUL".into()));
        }
        let cwd = match req.cwd.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
            Some(raw) => Some(normalize_remote_path(raw).map_err(|e| (400, format!("cwd: {e}")))?),
            None => None,
        };
        let reason = req
            .reason
            .map(|r| {
                r.trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(300)
                    .collect::<String>()
            })
            .filter(|r| !r.is_empty());
        let verdict = classify(&command);
        let mut state = gateway.jobs.lock();
        let granted = verdict.tier == RiskTier::Normal
            && state
                .grants
                .iter()
                .any(|g| g.token_id == token_id && g.host == host.id);
        let approved_via = match verdict.tier {
            RiskTier::ReadOnly => Some("auto"),
            _ if granted => Some("grant"),
            _ => None,
        };
        if approved_via.is_none()
            && state
                .jobs
                .values()
                .filter(|j| j.status == JobStatus::PendingApproval && j.token_id == token_id)
                .count()
                >= MAX_PENDING_PER_TOKEN
        {
            return Err((429, "too many commands are waiting for approval".into()));
        }
        let job = Job {
            id: format!("job_{}", &token::generate()[..16]),
            host: host.id.clone(),
            host_name: host.name.clone(),
            token_id: token_id.to_owned(),
            token_label: token_label.to_owned(),
            command,
            cwd,
            reason,
            tier: verdict.tier,
            risk_tags: verdict.tags,
            status: JobStatus::PendingApproval,
            timeout_sec: req
                .timeout_sec
                .unwrap_or(DEFAULT_TIMEOUT_SECS)
                .clamp(1, MAX_TIMEOUT_SECS),
            created_at: now_iso(),
            started_at: None,
            finished_at: None,
            exit_code: None,
            signal: None,
            stdout: String::new(),
            stderr: String::new(),
            truncated: false,
            error: None,
            approved_via,
            created: Instant::now(),
            cancel: None,
        };
        let id = job.id.clone();
        state.order.push_back(id.clone());
        state.jobs.insert(id.clone(), job);
        if approved_via.is_some() {
            Self::start(gateway, &mut state, &id);
        } else {
            gateway.runtime_log(
                "warn",
                &format!(
                    "command from {token_label} on host {} is waiting for approval",
                    host.id
                ),
            );
        }
        Ok(state.jobs[&id].clone())
    }

    fn start(gateway: &Arc<Gateway>, state: &mut State, id: &str) {
        let Some(job) = state.jobs.get_mut(id) else {
            return;
        };
        let (tx, rx) = watch::channel(false);
        job.status = JobStatus::Running;
        job.started_at = Some(now_iso());
        job.cancel = Some(tx);
        gateway.runtime_log(
            "info",
            &format!(
                "command {} on host {} started for {} ({:?}, {}): {}",
                job.id,
                job.host,
                job.token_label,
                job.tier,
                job.approved_via.unwrap_or("-"),
                job.command.chars().take(300).collect::<String>()
            ),
        );
        let gateway = gateway.clone();
        let id = id.to_owned();
        let host_id = job.host.clone();
        let command = remote_command(&job.command, job.cwd.as_deref());
        let timeout = Duration::from_secs(job.timeout_sec);
        crate::rt::spawn(async move {
            let result = match gateway.hosts.get(&host_id) {
                Some(host) if host.enabled && host.exec_enabled => {
                    gateway
                        .ssh
                        .exec(&host, &command, timeout, MAX_OUTPUT_BYTES, rx)
                        .await
                }
                _ => Err("host is unavailable or command execution is disabled".to_owned()),
            };
            let mut state = gateway.jobs.lock();
            let Some(job) = state.jobs.get_mut(&id) else {
                return;
            };
            let fill = |job: &mut Job, out: ExecOutput| {
                job.stdout = String::from_utf8_lossy(&out.stdout).into_owned();
                job.stderr = String::from_utf8_lossy(&out.stderr).into_owned();
                job.exit_code = out.exit_code;
                job.signal = out.signal;
                job.truncated = out.truncated;
            };
            match result {
                Ok(ExecEnd::Finished(out)) => {
                    fill(job, out);
                    job.status = JobStatus::Completed;
                }
                Ok(ExecEnd::TimedOut(out)) => {
                    fill(job, out);
                    job.status = JobStatus::TimedOut;
                    job.error = Some(format!("command timed out after {}s", job.timeout_sec));
                }
                Ok(ExecEnd::Cancelled(out)) => {
                    fill(job, out);
                    job.status = JobStatus::Cancelled;
                }
                Err(e) => {
                    job.status = JobStatus::Failed;
                    job.error = Some(e);
                }
            }
            job.finished_at = Some(now_iso());
            job.cancel = None;
            let level = if job.status == JobStatus::Completed && job.exit_code == Some(0) {
                "info"
            } else {
                "warn"
            };
            gateway.runtime_log(
                level,
                &format!(
                    "command {} on host {} finished: {:?}, exit {:?}",
                    job.id, job.host, job.status, job.exit_code
                ),
            );
        });
    }

    /// 管理员审批；`grant_minutes` 仅对普通风险生效。
    pub fn decide(
        gateway: &Arc<Gateway>,
        id: &str,
        approve: bool,
        grant_minutes: Option<u32>,
    ) -> Result<Job, (u16, String)> {
        let mut state = gateway.jobs.lock();
        let job = state
            .jobs
            .get_mut(id)
            .ok_or((404, "approval request not found".to_owned()))?;
        if job.status != JobStatus::PendingApproval {
            return Err((409, "this request is no longer waiting for approval".into()));
        }
        if !approve {
            job.status = JobStatus::Denied;
            job.finished_at = Some(now_iso());
            job.error = Some("denied by the administrator".into());
            return Ok(job.clone());
        }
        if !gateway.tokens.may_exec(&job.token_id, &job.host) {
            job.status = JobStatus::Denied;
            job.finished_at = Some(now_iso());
            job.error = Some("the token can no longer run commands on this host".into());
            return Err((
                409,
                "the token can no longer run commands on this host".into(),
            ));
        }
        if grant_minutes.is_some_and(|m| m > 0) && job.tier != RiskTier::Normal {
            return Err((
                400,
                "high-risk commands cannot receive a timed grant".into(),
            ));
        }
        job.approved_via = Some("admin");
        let (token_id, token_label, host) = (
            job.token_id.clone(),
            job.token_label.clone(),
            job.host.clone(),
        );
        if let Some(minutes) = grant_minutes.filter(|m| *m > 0) {
            let minutes = minutes.min(MAX_GRANT_MINUTES);
            let ttl = Duration::from_secs(u64::from(minutes) * 60);
            state
                .grants
                .retain(|g| !(g.token_id == token_id && g.host == host));
            state.grants.push(Grant {
                id: format!("grant_{}", &token::generate()[..12]),
                token_id,
                token_label,
                host,
                created_at: now_iso(),
                expires_at: (chrono::Utc::now() + chrono::Duration::minutes(i64::from(minutes)))
                    .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                deadline: Instant::now() + ttl,
            });
        }
        Self::start(gateway, &mut state, id);
        Ok(state.jobs[id].clone())
    }

    /// 取消作业；`token_id` 为 `Some` 时只能取消自己的作业。
    pub fn cancel(&self, id: &str, token_id: Option<&str>) -> Result<Job, (u16, String)> {
        let mut state = self.lock();
        let job = state
            .jobs
            .get_mut(id)
            .filter(|j| token_id.is_none_or(|t| j.token_id == t))
            .ok_or((404, "job not found".to_owned()))?;
        match job.status {
            JobStatus::PendingApproval => {
                job.status = JobStatus::Cancelled;
                job.finished_at = Some(now_iso());
            }
            JobStatus::Running => {
                if let Some(tx) = &job.cancel {
                    let _ = tx.send(true);
                }
            }
            _ => {}
        }
        Ok(job.clone())
    }

    /// 等到作业结束或超时，返回最新状态。
    pub async fn wait(&self, id: &str, wait: Duration) -> Option<Job> {
        let deadline = Instant::now() + wait;
        loop {
            let job = self.get(id)?;
            if job.status.finished() || Instant::now() >= deadline {
                return Some(job);
            }
            tokio::time::sleep(Duration::from_millis(120)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cwd_is_quoted_and_guarded() {
        assert_eq!(
            remote_command("ls", Some("/srv/it's")),
            "cd '/srv/it'\\''s' || exit 97\nls"
        );
        assert_eq!(remote_command("ls", None), "ls");
    }
}
