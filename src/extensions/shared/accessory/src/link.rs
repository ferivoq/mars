use tokio::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Trying {
        retries_made: u32,
    },
    Waiting {
        retries_made: u32,
        retry_at: Instant,
    },
    Disconnected,
    Ready,
    NeedsSetup,
    Failed,
    Unsupported,
}

impl Link {
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Link::Trying { .. } | Link::Waiting { .. } => "connecting",
            Link::Ready => "ready",
            Link::NeedsSetup => "needs_setup",
            Link::Disconnected | Link::Failed => "failed",
            Link::Unsupported => "unsupported",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Retry {
    Begun,
    NotNeeded,
}
