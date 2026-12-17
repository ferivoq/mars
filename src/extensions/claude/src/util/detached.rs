use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;

pub(crate) fn spawn_detached(mut command: Command) -> io::Result<()> {
    // SAFETY: setsid is async-signal-safe; nothing else runs between fork and exec.
    unsafe {
        command.pre_exec(|| rustix::process::setsid().map(drop).map_err(Into::into));
    }
    let mut child = tokio::process::Command::from(command).spawn()?;
    tokio::spawn(async move {
        if let Err(error) = child.wait().await {
            log::warn!("reaping a started program: {error}");
        }
    });
    Ok(())
}
