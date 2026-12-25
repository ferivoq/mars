use std::collections::BTreeSet;

use super::ddc::DdcError;
use super::ddc::Detected;
use super::ddc::Reading;

pub(super) enum News {
    Lit(BTreeSet<String>),
    Answered(Vec<Answered>),
    Wrote(Written),
}

pub(super) struct Answered {
    pub(super) found: Detected,
    pub(super) reading: Reading,
}

pub(super) struct Written {
    pub(super) found: Detected,
    pub(super) level: i64,
    pub(super) outcome: Result<(), DdcError>,
}
