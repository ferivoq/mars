use std::process::ExitCode;

use mars_ext::Listener;

const LOG_FILTER: &str = "MARS_EXT_LOG";

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::new().filter_or(LOG_FILTER, "info"))
        .format_timestamp(None)
        .init();
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            log::error!("starting the runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(serve_one_connection()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log::error!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn serve_one_connection() -> anyhow::Result<()> {
    let listener = Listener::from_systemd()?;
    let (core, events) = listener.accept().await?;
    mars_ext_galaxy_buds::serve(core, events).await
}
