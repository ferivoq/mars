pub mod age;
pub mod inotify;
pub mod lines;
pub mod py;

mod clock;
mod detached;
mod fd;
mod remove_if_present;
mod send_if_listening;

pub use clock::{mono, ms_since_epoch, now_ms, now_s, now_whole_s, sleep_until, time_asleep};
pub use detached::{reaped_when_done, spawn_detached, spawn_in_own_session};
pub use fd::{process_exit, readable_fd};
pub use remove_if_present::remove_if_present;
pub use send_if_listening::send_if_listening;
