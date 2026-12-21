use anyhow::{Context, Result};
use chili_services::server;
use env_logger::Env;

fn main() -> Result<()> {
    env_logger::Builder::from_env(Env::default().default_filter_or("info")).init();
    let socket =
        chili_ipc::socket_path().context("neither CHILI_SOCKET nor XDG_RUNTIME_DIR is set")?;
    let listener = server::bind(&socket)?;
    let services = chili_services::start()?;
    log::info!("listening on {}", socket.display());
    server::run(listener, std::sync::Arc::new(services))
}
