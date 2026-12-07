//! MuseLink：桌面壳（`desktop` 特性）与无界面的 SSH 网关服务（`server` 特性）共用同一核心。
#![cfg_attr(not(feature = "desktop"), allow(dead_code, unused_imports))]
pub mod capabilities;
#[cfg(feature = "desktop")]
mod clipboard;
pub mod core;
#[cfg(feature = "desktop")]
mod desktop;
mod legacy;
pub mod profile;
mod rt;
#[cfg(feature = "server")]
pub mod server;
pub mod service;
#[cfg(feature = "desktop")]
mod tray;
mod tunnel;
#[cfg(feature = "desktop")]
mod updater;
#[cfg(feature = "desktop")]
pub(crate) use desktop::Services;
#[cfg(feature = "desktop")]
pub use desktop::run;
