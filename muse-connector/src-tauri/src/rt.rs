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
    handle().spawn(future);
}

/// 服务版的调用方不一定在 Tokio 线程上；没有当前运行时时退回进程级后备运行时。
#[cfg(not(feature = "desktop"))]
fn handle() -> tokio::runtime::Handle {
    static FALLBACK: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    tokio::runtime::Handle::try_current().unwrap_or_else(|_| {
        FALLBACK
            .get_or_init(|| {
                tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                    .expect("fallback runtime")
            })
            .handle()
            .clone()
    })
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
    handle().spawn_blocking(task);
}
