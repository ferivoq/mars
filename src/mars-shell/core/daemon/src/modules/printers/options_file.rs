use std::sync::Arc;

use tokio::sync::Mutex;

use super::tools;
use crate::mailbox::CmdError;

#[derive(Debug, Clone, Default)]
pub(super) struct OptionsFile(Arc<Mutex<()>>);

impl OptionsFile {
    pub(super) async fn choose(&self, queue: &str, option: &str) -> Result<(), CmdError> {
        self.write(queue, &["-p", queue, "-o", option]).await
    }

    pub(super) async fn make_default(&self, queue: &str) -> Result<(), CmdError> {
        self.write(queue, &["-d", queue]).await
    }

    async fn write(&self, queue: &str, args: &[&str]) -> Result<(), CmdError> {
        let _alone = self.0.lock().await;
        options_of(queue).await?;
        tools::text("lpoptions", args, tools::LOCAL_WITHIN).await?;
        Ok(())
    }
}

pub(super) async fn options_of(queue: &str) -> Result<String, CmdError> {
    tools::text("lpoptions", &["-p", queue, "-l"], tools::LOCAL_WITHIN).await
}
