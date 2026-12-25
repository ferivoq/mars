const START_CODE: [u8; 3] = [0, 0, 1];
const NAL_TYPE_BITS: u8 = 0x1f;
const NAL_SPS: u8 = 7;
const NAL_PPS: u8 = 8;

#[derive(Default)]
pub(super) struct ParameterSets {
    latest: Vec<u8>,
}

impl ParameterSets {
    pub(super) fn in_front_of_keyframes(
        &mut self,
        access_unit: Vec<u8>,
        keyframe: bool,
    ) -> Vec<u8> {
        let carried: Vec<&[u8]> = units(&access_unit)
            .filter(|unit| matches!(nal_type(unit), Some(NAL_SPS | NAL_PPS)))
            .collect();
        if !carried.is_empty() {
            self.latest = carried.concat();
            return access_unit;
        }
        if !keyframe || self.latest.is_empty() {
            return access_unit;
        }
        [self.latest.as_slice(), &access_unit].concat()
    }
}

fn units(access_unit: &[u8]) -> impl Iterator<Item = &[u8]> {
    let starts: Vec<usize> = access_unit
        .windows(START_CODE.len())
        .enumerate()
        .filter(|(_, window)| *window == START_CODE)
        .map(|(at, _)| with_leading_zero(access_unit, at))
        .collect();
    let ends: Vec<usize> = starts
        .iter()
        .skip(1)
        .copied()
        .chain([access_unit.len()])
        .collect();
    starts
        .into_iter()
        .zip(ends)
        .map(move |(start, end)| &access_unit[start..end])
}

fn with_leading_zero(access_unit: &[u8], start_code_at: usize) -> usize {
    if start_code_at > 0 && access_unit[start_code_at - 1] == 0 {
        start_code_at - 1
    } else {
        start_code_at
    }
}

fn nal_type(unit: &[u8]) -> Option<u8> {
    let header_at = unit
        .windows(START_CODE.len())
        .position(|window| window == START_CODE)?
        + START_CODE.len();
    unit.get(header_at).map(|header| header & NAL_TYPE_BITS)
}

#[cfg(test)]
mod tests {
    use super::ParameterSets;

    const SPS: &[u8] = &[0, 0, 0, 1, 0x67, 0x64, 0x00, 0x1f];
    const PPS: &[u8] = &[0, 0, 0, 1, 0x68, 0xee];
    const IDR: &[u8] = &[0, 0, 1, 0x65, 0x88, 0x84];
    const P_FRAME: &[u8] = &[0, 0, 1, 0x41, 0x9a];

    fn joined(parts: &[&[u8]]) -> Vec<u8> {
        parts.concat()
    }

    #[test]
    fn a_keyframe_without_parameter_sets_gets_the_latest_in_front() {
        let mut sets = ParameterSets::default();
        let first = joined(&[SPS, PPS, IDR]);
        assert_eq!(sets.in_front_of_keyframes(first.clone(), true), first);
        assert_eq!(sets.in_front_of_keyframes(P_FRAME.to_vec(), false), P_FRAME);
        assert_eq!(sets.in_front_of_keyframes(IDR.to_vec(), true), first);
    }

    #[test]
    fn newer_parameter_sets_replace_the_kept_ones() {
        let mut sets = ParameterSets::default();
        sets.in_front_of_keyframes(joined(&[SPS, PPS, IDR]), true);
        let other_sps: &[u8] = &[0, 0, 0, 1, 0x67, 0x42, 0x00, 0x28];
        sets.in_front_of_keyframes(joined(&[other_sps, PPS, IDR]), true);
        assert_eq!(
            sets.in_front_of_keyframes(IDR.to_vec(), true),
            joined(&[other_sps, PPS, IDR])
        );
    }

    #[test]
    fn a_keyframe_before_any_parameter_set_is_left_as_it_came() {
        let mut sets = ParameterSets::default();
        assert_eq!(sets.in_front_of_keyframes(IDR.to_vec(), true), IDR);
    }
}
