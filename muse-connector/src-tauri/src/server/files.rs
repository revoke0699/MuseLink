//! 远端文件操作：全部经 SFTP，路径先由远端解析真实位置，再核对是否落在主机的允许目录内。
use base64::Engine;
use russh_sftp::client::SftpSession;
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::protocol::{FileAttributes, OpenFlags, StatusCode};
use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

use super::ssh::{SshPool, sh_quote};
use super::store::{HostRecord, normalize_remote_path};

pub(crate) const DEFAULT_READ_BYTES: u64 = 256 * 1024;
pub(crate) const MAX_READ_BYTES: u64 = 4 * 1024 * 1024;
pub(crate) const MAX_WRITE_BYTES: usize = 8 * 1024 * 1024;
pub(crate) const MAX_LIST_ENTRIES: usize = 2000;
pub(crate) const MAX_SEARCH_RESULTS: usize = 500;

#[derive(Debug)]
pub enum FileError {
    BadRequest(String),
    Forbidden(String),
    NotFound(String),
    Conflict(String),
    Upstream(String),
}

impl FileError {
    pub fn status(&self) -> u16 {
        match self {
            Self::BadRequest(_) => 400,
            Self::Forbidden(_) => 403,
            Self::NotFound(_) => 404,
            Self::Conflict(_) => 409,
            Self::Upstream(_) => 502,
        }
    }
    pub fn message(&self) -> &str {
        match self {
            Self::BadRequest(m)
            | Self::Forbidden(m)
            | Self::NotFound(m)
            | Self::Conflict(m)
            | Self::Upstream(m) => m,
        }
    }
}

fn sftp_err(e: SftpError) -> FileError {
    match &e {
        SftpError::Status(s) if s.status_code == StatusCode::NoSuchFile => {
            FileError::NotFound("no such file or directory".into())
        }
        SftpError::Status(s) if s.status_code == StatusCode::PermissionDenied => {
            FileError::Forbidden("permission denied by the remote account".into())
        }
        _ => FileError::Upstream(format!("SFTP error: {e}")),
    }
}

fn io_err(e: std::io::Error) -> FileError {
    match e.kind() {
        std::io::ErrorKind::NotFound => FileError::NotFound("no such file or directory".into()),
        std::io::ErrorKind::PermissionDenied => {
            FileError::Forbidden("permission denied by the remote account".into())
        }
        _ => FileError::Upstream(format!("SFTP error: {e}")),
    }
}

pub(crate) fn is_within(path: &str, root: &str) -> bool {
    root == "/"
        || path == root
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn kind_of(attrs: &FileAttributes) -> &'static str {
    let t = attrs.file_type();
    if t.is_dir() {
        "dir"
    } else if t.is_file() {
        "file"
    } else if t.is_symlink() {
        "symlink"
    } else {
        "other"
    }
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub name: String,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mtime: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct Listing {
    pub path: String,
    pub entries: Vec<Entry>,
    pub truncated: bool,
}

#[derive(Debug, Serialize)]
pub struct ReadResult {
    pub path: String,
    pub size: u64,
    pub offset: u64,
    pub bytes: usize,
    pub eof: bool,
    pub encoding: &'static str,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct WriteResult {
    pub path: String,
    pub bytes: usize,
    pub created: bool,
}

#[derive(Debug, Serialize)]
pub struct SearchResult {
    pub path: String,
    pub matches: Vec<String>,
    pub truncated: bool,
}

pub struct Remote<'a> {
    host: &'a HostRecord,
    sftp: SftpSession,
    roots: Vec<String>,
}

impl<'a> Remote<'a> {
    pub async fn open(pool: &SshPool, host: &'a HostRecord) -> Result<Self, FileError> {
        if host.roots.is_empty() {
            return Err(FileError::Forbidden(
                "no directory is allowed on this host".into(),
            ));
        }
        let sftp = pool.sftp(host).await.map_err(FileError::Upstream)?;
        // 允许目录本身也按远端真实路径解析，符号链接形式的根仍可使用。
        let mut roots = Vec::new();
        for root in &host.roots {
            if let Ok(real) = sftp.canonicalize(root.as_str()).await {
                roots.push(real);
            }
        }
        if roots.is_empty() {
            return Err(FileError::Upstream(
                "none of the allowed directories exists on this host".into(),
            ));
        }
        Ok(Self { host, sftp, roots })
    }

    fn check(&self, real: &str) -> Result<(), FileError> {
        if self.roots.iter().any(|root| is_within(real, root)) {
            Ok(())
        } else {
            Err(FileError::Forbidden(format!(
                "path is outside the allowed directories of host '{}'",
                self.host.id
            )))
        }
    }

    /// 解析已存在对象的真实路径并做范围校验。
    async fn resolve(&self, raw: &str) -> Result<String, FileError> {
        let path = normalize_remote_path(raw).map_err(FileError::BadRequest)?;
        let real = self
            .sftp
            .canonicalize(path.as_str())
            .await
            .map_err(sftp_err)?;
        self.check(&real)?;
        // 部分 SFTP 服务器对不存在的末段也能解析成功，这里确认对象确实存在。
        self.sftp.metadata(real.as_str()).await.map_err(sftp_err)?;
        Ok(real)
    }

    /// 解析待创建对象：父目录必须已存在且在范围内，末段不得是符号链接。
    async fn resolve_new(&self, raw: &str) -> Result<(String, String, bool), FileError> {
        let path = normalize_remote_path(raw).map_err(FileError::BadRequest)?;
        let (parent, name) = path
            .rsplit_once('/')
            .filter(|(_, name)| !name.is_empty())
            .ok_or_else(|| FileError::BadRequest("path has no file name".into()))?;
        let parent = if parent.is_empty() { "/" } else { parent };
        let parent = self.resolve(parent).await?;
        let target = if parent == "/" {
            format!("/{name}")
        } else {
            format!("{parent}/{name}")
        };
        self.check(&target)?;
        let exists = match self.sftp.symlink_metadata(target.as_str()).await {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(FileError::Forbidden(
                    "refusing to write through a symbolic link".into(),
                ));
            }
            Ok(meta) if meta.file_type().is_dir() => {
                return Err(FileError::Conflict("path is a directory".into()));
            }
            Ok(_) => true,
            Err(SftpError::Status(s)) if s.status_code == StatusCode::NoSuchFile => false,
            Err(e) => return Err(sftp_err(e)),
        };
        Ok((parent, target, exists))
    }

    /// 父目录在校验后被替换（例如换成符号链接）时拒绝继续。
    async fn parent_unchanged(&self, parent: &str) -> Result<(), FileError> {
        match self.sftp.canonicalize(parent).await {
            Ok(real) if real == parent => Ok(()),
            _ => Err(FileError::Conflict("path changed; retry".into())),
        }
    }

    pub async fn list(&self, raw: &str, limit: usize) -> Result<Listing, FileError> {
        let path = self.resolve(raw).await?;
        let limit = limit.clamp(1, MAX_LIST_ENTRIES);
        let mut entries: Vec<Entry> = self
            .sftp
            .read_dir(path.as_str())
            .await
            .map_err(sftp_err)?
            .map(|e| {
                let meta = e.metadata();
                let kind = kind_of(&meta);
                Entry {
                    name: e.file_name(),
                    kind,
                    size: (kind == "file").then(|| meta.len()),
                    mtime: meta.mtime,
                }
            })
            .filter(|e| e.name != "." && e.name != "..")
            .collect();
        entries.sort_by(|a, b| (a.kind != "dir", &a.name).cmp(&(b.kind != "dir", &b.name)));
        let truncated = entries.len() > limit;
        entries.truncate(limit);
        Ok(Listing {
            path,
            entries,
            truncated,
        })
    }

    pub async fn read(
        &self,
        raw: &str,
        offset: u64,
        max_bytes: Option<u64>,
    ) -> Result<ReadResult, FileError> {
        let path = self.resolve(raw).await?;
        let meta = self.sftp.metadata(path.as_str()).await.map_err(sftp_err)?;
        if !meta.file_type().is_file() {
            return Err(FileError::BadRequest("path is not a regular file".into()));
        }
        let size = meta.len();
        let want = max_bytes
            .unwrap_or(DEFAULT_READ_BYTES)
            .clamp(1, MAX_READ_BYTES) as usize;
        let mut file = self.sftp.open(path.as_str()).await.map_err(sftp_err)?;
        if offset > 0 {
            file.seek(std::io::SeekFrom::Start(offset))
                .await
                .map_err(io_err)?;
        }
        let mut buf = Vec::with_capacity(want.min(64 * 1024));
        (&mut file)
            .take(want as u64)
            .read_to_end(&mut buf)
            .await
            .map_err(io_err)?;
        let _ = file.shutdown().await;
        // SFTP 无法按句柄核对对象，读取后复核路径仍解析到同一位置。
        if self.resolve(raw).await.ok().as_deref() != Some(path.as_str()) {
            return Err(FileError::Conflict("path changed; retry".into()));
        }
        let eof = offset.saturating_add(buf.len() as u64) >= size;
        let bytes = buf.len();
        let (encoding, content) = match String::from_utf8(buf) {
            Ok(text) => ("utf-8", text),
            Err(e) => (
                "base64",
                base64::engine::general_purpose::STANDARD.encode(e.into_bytes()),
            ),
        };
        Ok(ReadResult {
            path,
            size,
            offset,
            bytes,
            eof,
            encoding,
            content,
        })
    }

    /// 先写入同目录临时文件，再原子改名覆盖目标。
    pub async fn write(
        &self,
        raw: &str,
        data: &[u8],
        overwrite: bool,
    ) -> Result<WriteResult, FileError> {
        if data.len() > MAX_WRITE_BYTES {
            return Err(FileError::BadRequest("content is too large".into()));
        }
        let (parent, target, exists) = self.resolve_new(raw).await?;
        if exists && !overwrite {
            return Err(FileError::Conflict(
                "file already exists; set overwrite to true to replace it".into(),
            ));
        }
        let previous = if exists {
            self.sftp.metadata(target.as_str()).await.ok()
        } else {
            None
        };
        let nonce = &crate::core::token::generate()[..16];
        let temp = if parent == "/" {
            format!("/.muse-{nonce}.tmp")
        } else {
            format!("{parent}/.muse-{nonce}.tmp")
        };
        let result = async {
            let mut file = self
                .sftp
                .open_with_flags(
                    temp.as_str(),
                    OpenFlags::CREATE | OpenFlags::EXCLUDE | OpenFlags::WRITE,
                )
                .await
                .map_err(sftp_err)?;
            file.write_all(data).await.map_err(io_err)?;
            file.flush().await.map_err(io_err)?;
            file.shutdown().await.map_err(io_err)?;
            if let Some(permissions) = previous.as_ref().and_then(|m| m.permissions) {
                let mut attrs = FileAttributes::empty();
                attrs.permissions = Some(permissions & 0o7777);
                let _ = self.sftp.set_metadata(temp.as_str(), attrs).await;
            }
            // 改名前复核：目标在此期间不得变成符号链接或目录。
            match self.sftp.symlink_metadata(target.as_str()).await {
                Ok(meta) if !meta.file_type().is_file() => {
                    return Err(FileError::Conflict("path changed; retry".into()));
                }
                Ok(_) if !exists => {
                    return Err(FileError::Conflict("path changed; retry".into()));
                }
                _ => {}
            }
            self.parent_unchanged(&parent).await?;
            if !exists {
                // 标准改名不覆盖已有文件：目标被并发创建时失败，而不是替换它。
                return self
                    .sftp
                    .rename(temp.as_str(), target.as_str())
                    .await
                    .map_err(|_| FileError::Conflict("path changed; retry".into()));
            }
            match self.sftp.posix_rename(temp.as_str(), target.as_str()).await {
                Ok(true) => Ok(()),
                Ok(false) => {
                    // 服务器不支持 posix-rename 扩展：先把原文件移到备份名，发布失败时移回。
                    let backup = format!("{temp}.bak");
                    self.sftp
                        .rename(target.as_str(), backup.as_str())
                        .await
                        .map_err(sftp_err)?;
                    match self.sftp.rename(temp.as_str(), target.as_str()).await {
                        Ok(()) => {
                            let _ = self.sftp.remove_file(backup.as_str()).await;
                            Ok(())
                        }
                        Err(e) => {
                            let _ = self.sftp.rename(backup.as_str(), target.as_str()).await;
                            Err(sftp_err(e))
                        }
                    }
                }
                Err(e) => Err(sftp_err(e)),
            }
        }
        .await;
        let result = match result {
            Ok(()) => self.parent_unchanged(&parent).await,
            other => other,
        };
        if result.is_err() {
            let _ = self.sftp.remove_file(temp.as_str()).await;
        }
        result?;
        Ok(WriteResult {
            path: target,
            bytes: data.len(),
            created: !exists,
        })
    }

    pub async fn mkdir(&self, raw: &str, parents: bool) -> Result<String, FileError> {
        let path = normalize_remote_path(raw).map_err(FileError::BadRequest)?;
        if let Ok(real) = self.sftp.canonicalize(path.as_str()).await
            && let Ok(meta) = self.sftp.metadata(real.as_str()).await
        {
            self.check(&real)?;
            return if meta.file_type().is_dir() {
                Ok(real)
            } else {
                Err(FileError::Conflict(
                    "path exists and is not a directory".into(),
                ))
            };
        }
        // 找到最深的已存在祖先，从那里逐级创建。
        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let mut missing = Vec::new();
        let mut base = None;
        for depth in (0..segments.len()).rev() {
            let ancestor = format!("/{}", segments[..depth].join("/"));
            missing.push(segments[depth]);
            if let Ok(real) = self.resolve(&ancestor).await {
                base = Some(real);
                break;
            }
            if !parents {
                break;
            }
        }
        let mut current = base.ok_or_else(|| {
            FileError::NotFound(
                "parent directory does not exist or is outside the allowed directories".into(),
            )
        })?;
        for name in missing.into_iter().rev() {
            current = if current == "/" {
                format!("/{name}")
            } else {
                format!("{current}/{name}")
            };
            self.check(&current)?;
            self.sftp
                .create_dir(current.as_str())
                .await
                .map_err(sftp_err)?;
        }
        Ok(current)
    }

    pub async fn close(self) {
        let _ = self.sftp.close().await;
    }

    pub async fn resolve_dir(&self, raw: &str) -> Result<String, FileError> {
        let path = self.resolve(raw).await?;
        let meta = self.sftp.metadata(path.as_str()).await.map_err(sftp_err)?;
        if !meta.file_type().is_dir() {
            return Err(FileError::BadRequest("path is not a directory".into()));
        }
        Ok(path)
    }
}

/// 生成按文件名匹配的远端 `find` 命令；目录与关键字均按字面量传递。
pub(crate) fn search_command(dir: &str, query: &str, limit: usize, max_depth: u32) -> String {
    let mut pattern = String::from("*");
    for c in query.chars() {
        if matches!(c, '*' | '?' | '[' | ']' | '\\') {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    pattern.push('*');
    format!(
        "find {} -maxdepth {} -iname {} 2>/dev/null | head -n {}",
        sh_quote(dir),
        max_depth,
        sh_quote(&pattern),
        limit + 1
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn containment_is_segment_aware() {
        assert!(is_within("/srv/app", "/srv/app"));
        assert!(is_within("/srv/app/x", "/srv/app"));
        assert!(!is_within("/srv/application", "/srv/app"));
        assert!(!is_within("/srv", "/srv/app"));
        assert!(is_within("/anything", "/"));
    }

    #[test]
    fn search_command_quotes_user_input() {
        let cmd = search_command("/srv/it's", "a*'; rm -rf /", 10, 4);
        assert_eq!(
            cmd,
            "find '/srv/it'\\''s' -maxdepth 4 -iname '*a\\*'\\''; rm -rf /*' 2>/dev/null | head -n 11"
        );
    }
}
