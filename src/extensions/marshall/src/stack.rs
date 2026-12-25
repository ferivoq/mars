const STOPPED: u8 = 0;
const STARTED: u8 = 1;
const STOP_FAILED: u8 = 2;
const START_FAILED: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stack {
    Off,
    On,
    StopFailed,
    StartFailed,
}

impl Stack {
    #[must_use]
    pub(super) fn read(value: &[u8]) -> Option<Stack> {
        match value {
            [STOPPED] => Some(Stack::Off),
            [STARTED] => Some(Stack::On),
            [STOP_FAILED] => Some(Stack::StopFailed),
            [START_FAILED] => Some(Stack::StartFailed),
            _ => None,
        }
    }

    #[must_use]
    pub(super) fn is_on(self) -> bool {
        matches!(self, Stack::On | Stack::StopFailed)
    }

    #[must_use]
    pub(super) fn trouble(self) -> Option<&'static str> {
        match self {
            Stack::Off | Stack::On => None,
            Stack::StopFailed => Some("Stack mode didn't stop"),
            Stack::StartFailed => Some("Stack mode didn't start"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_and_zero_are_a_session_on_and_off_as_measured() {
        assert_eq!(Stack::read(&[1]), Some(Stack::On));
        assert_eq!(Stack::read(&[0]), Some(Stack::Off));
        assert!(Stack::On.is_on());
        assert!(!Stack::Off.is_on());
        assert_eq!(Stack::On.trouble(), None);
        assert_eq!(Stack::Off.trouble(), None);
    }

    #[test]
    fn two_and_three_say_in_plain_words_what_failed_and_keep_the_state_before() {
        let stop_failed = Stack::read(&[2]).unwrap();
        assert!(stop_failed.is_on());
        assert_eq!(stop_failed.trouble(), Some("Stack mode didn't stop"));
        let start_failed = Stack::read(&[3]).unwrap();
        assert!(!start_failed.is_on());
        assert_eq!(start_failed.trouble(), Some("Stack mode didn't start"));
    }

    #[test]
    fn any_other_value_is_not_a_stack_state() {
        assert_eq!(Stack::read(&[4]), None);
        assert_eq!(Stack::read(&[]), None);
        assert_eq!(Stack::read(&[1, 0]), None);
    }
}
