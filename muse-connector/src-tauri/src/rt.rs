//! 后台任务派生：桌面版必须走 Tauri 运行时，服务版直接使用 Tokio。
use std::future::Future;

#[cfg(feature = "desktop")]
pub(crate) fn spawn<F>(future: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    tauri::async_runtime::spawn(future);
}

#[cfg(not(feature = "desktop"))]
pub(crate) fn spawn<F>(future: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    tokio::spawn(future);
}

#[cfg(feature = "desktop")]
pub(crate) fn spawn_blocking<F>(task: F)
where
    F: FnOnce() + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task);
}

#[cfg(not(feature = "desktop"))]
pub(crate) fn spawn_blocking<F>(task: F)
where
    F: FnOnce() + Send + 'static,
{
    tokio::task::spawn_blocking(task);
}
