use std::time::SystemTime;
use std::time::UNIX_EPOCH;

#[must_use]
pub(crate) fn now_s() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64())
}
