//! MuseLink 服务端入口：无界面 SSH 网关，配置全部来自环境变量。
fn main() {
    let config = match muse_connector_lib::server::ServerConfig::from_env() {
        Ok(config) => config,
        Err(e) => {
            eprintln!("muselink-server: {e}");
            std::process::exit(2);
        }
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime");
    if let Err(e) = runtime.block_on(muse_connector_lib::server::run(config)) {
        eprintln!("muselink-server: {e}");
        std::process::exit(1);
    }
}
