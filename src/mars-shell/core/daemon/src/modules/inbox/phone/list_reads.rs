#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) struct ListStamp {
    pub list: u64,
    pub pictures: u64,
}

#[derive(Debug, Default)]
pub(in super::super) struct ListReads {
    under_way: Option<(u64, ListStamp)>,
    read: Option<ListStamp>,
}

impl ListReads {
    pub(in super::super) fn start(&mut self, serial: u64, stamp: ListStamp) -> bool {
        if self.under_way.is_some() || self.read == Some(stamp) {
            return false;
        }
        self.under_way = Some((serial, stamp));
        true
    }

    pub(in super::super) fn ended(&mut self, serial: u64, arrived: bool) -> Option<ListStamp> {
        let (_, stamp) = self.under_way.take_if(|(asked, _)| *asked == serial)?;
        if arrived {
            self.read = Some(stamp);
        }
        Some(stamp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(pictures: u64) -> ListStamp {
        ListStamp { list: 1, pictures }
    }

    #[test]
    fn a_list_is_read_once_per_stamp() {
        let mut reads = ListReads::default();
        assert!(reads.start(1, stamp(1)));
        assert_eq!(reads.ended(1, true), Some(stamp(1)));
        assert!(!reads.start(2, stamp(1)));
        assert!(reads.start(3, stamp(2)));
    }

    #[test]
    fn stamps_that_move_during_a_read_lead_to_one_further_read() {
        let mut reads = ListReads::default();
        assert!(reads.start(1, stamp(1)));
        assert!(!reads.start(2, stamp(2)));
        assert!(!reads.start(3, stamp(3)));
        assert_eq!(reads.ended(1, true), Some(stamp(1)));
        assert!(reads.start(4, stamp(3)));
        assert_eq!(reads.ended(4, true), Some(stamp(3)));
        assert!(!reads.start(5, stamp(3)));
    }

    #[test]
    fn a_failed_read_can_be_asked_again() {
        let mut reads = ListReads::default();
        assert!(reads.start(1, stamp(1)));
        assert_eq!(reads.ended(1, false), Some(stamp(1)));
        assert!(reads.start(2, stamp(1)));
    }

    #[test]
    fn an_answer_to_a_dropped_read_is_not_taken() {
        let mut reads = ListReads::default();
        assert!(reads.start(1, stamp(1)));
        reads = ListReads::default();
        assert_eq!(reads.ended(1, true), None);
        assert!(reads.start(2, stamp(1)));
        assert_eq!(reads.ended(1, true), None);
        assert_eq!(reads.ended(2, true), Some(stamp(1)));
    }
}
