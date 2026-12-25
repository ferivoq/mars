const LEVEL_MAX: u8 = 5;
const PERCENT_PER_LEVEL: u8 = 20;
const CHARGING: u8 = 1;
const HOST_LEFT: u8 = 0;
const HOST_RIGHT: u8 = 1;
const BOTH_CONNECTED: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cells {
    Single,
    Pair { case: bool },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Cell {
    pub level: Option<u8>,
    pub charging: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Tws {
    pub host_is_right: bool,
    pub both_connected: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Battery {
    pub single: Cell,
    pub left: Cell,
    pub right: Cell,
    pub case: Option<u8>,
    pub tws: Option<Tws>,
}

impl Cell {
    #[must_use]
    pub(super) fn read(level: u8, charging: u8) -> Cell {
        Cell {
            level: Some(level),
            charging: is_charging(charging),
        }
    }

    fn shown(self) -> Option<mars_ext_accessory::Cell> {
        let level = percent(self.level)?;
        Some(mars_ext_accessory::Cell {
            level,
            charging: self.charging,
        })
    }
}

impl Tws {
    #[must_use]
    pub(super) fn read(bytes: &[u8]) -> Option<Tws> {
        let &[host, connected] = bytes else {
            return None;
        };
        let host_is_right = match host {
            HOST_LEFT => false,
            HOST_RIGHT => true,
            _ => return None,
        };
        Some(Tws {
            host_is_right,
            both_connected: connected == BOTH_CONNECTED,
        })
    }
}

impl Battery {
    #[must_use]
    pub(super) fn shown(&self) -> mars_ext_accessory::Battery {
        let case = percent(self.case).map(|level| mars_ext_accessory::Cell {
            level,
            charging: false,
        });
        mars_ext_accessory::Battery {
            single: self.single.shown(),
            left: self.connected(false).then(|| self.left.shown()).flatten(),
            right: self.connected(true).then(|| self.right.shown()).flatten(),
            case,
        }
    }

    fn connected(&self, right: bool) -> bool {
        self.tws
            .is_none_or(|tws| tws.both_connected || tws.host_is_right == right)
    }
}

#[must_use]
pub(super) fn is_charging(byte: u8) -> bool {
    byte == CHARGING
}

fn percent(level: Option<u8>) -> Option<u8> {
    let level = level.filter(|level| *level <= LEVEL_MAX)?;
    Some(level * PERCENT_PER_LEVEL)
}

#[cfg(test)]
mod tests;
