use super::switch::Flag;

const REVISION_AT: usize = 0;
const FROM_THE_FIRST_REVISION: u8 = 0;
const BUDS2_ONE_EARBUD_FROM_REVISION: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Field {
    Gestures,
    NoiseCycle,
    AmbientLevel,
    AncLevel,
    Balance,
    Flag(Flag),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    field: Field,
    at: usize,
    from_revision: u8,
}

const fn place(field: Field, at: usize) -> Place {
    Place {
        field,
        at,
        from_revision: FROM_THE_FIRST_REVISION,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StatusLayout(&'static [Place]);

impl StatusLayout {
    pub(super) const BUDS2: StatusLayout = StatusLayout(&[
        place(Field::AmbientLevel, 23),
        place(Field::Balance, 25),
        Place {
            field: Field::Flag(Flag::NoiseWithOneEarbud),
            at: 28,
            from_revision: BUDS2_ONE_EARBUD_FROM_REVISION,
        },
    ]);

    pub(super) const BUDS2_PRO: StatusLayout = StatusLayout(&[
        place(Field::Balance, 25),
        place(Field::Flag(Flag::VoiceDetect), 26),
        place(Field::Flag(Flag::NoiseWithOneEarbud), 28),
    ]);

    pub(super) const BUDS_FE: StatusLayout = StatusLayout(&[]);

    pub(super) const BUDS3_PRO: StatusLayout = StatusLayout(&[
        place(Field::AncLevel, 24),
        place(Field::Balance, 25),
        place(Field::Flag(Flag::VoiceDetect), 26),
        place(Field::Flag(Flag::NoiseWithOneEarbud), 28),
    ]);

    pub(super) const BUDS4: StatusLayout = StatusLayout(&[
        place(Field::Gestures, 10),
        place(Field::NoiseCycle, 21),
        place(Field::Balance, 25),
        place(Field::Flag(Flag::NoiseWithOneEarbud), 28),
        place(Field::Flag(Flag::InEarCalls), 34),
        place(Field::Flag(Flag::AdjustSoundToFit), 49),
    ]);

    pub(super) const BUDS4_PRO: StatusLayout = StatusLayout(&[
        place(Field::Gestures, 10),
        place(Field::NoiseCycle, 21),
        place(Field::AmbientLevel, 23),
        place(Field::AncLevel, 24),
        place(Field::Balance, 25),
        place(Field::Flag(Flag::VoiceDetect), 26),
        place(Field::Flag(Flag::NoiseWithOneEarbud), 28),
        place(Field::Flag(Flag::InEarCalls), 34),
        place(Field::Flag(Flag::PauseMedia), 46),
        place(Field::Flag(Flag::AdjustSoundToFit), 49),
        place(Field::Flag(Flag::SirenDetect), 52),
    ]);

    #[must_use]
    pub(super) fn byte(self, payload: &[u8], field: Field) -> Option<u8> {
        let revision = *payload.get(REVISION_AT)?;
        let place = self.0.iter().find(|place| place.field == field)?;
        if revision < place.from_revision {
            return None;
        }
        payload.get(place.at).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAYLOAD_BYTES: u8 = 62;
    const LATE_REVISION: u8 = 13;
    const EVERY_FIELD: [Field; 11] = [
        Field::Gestures,
        Field::NoiseCycle,
        Field::AmbientLevel,
        Field::AncLevel,
        Field::Balance,
        Field::Flag(Flag::VoiceDetect),
        Field::Flag(Flag::SirenDetect),
        Field::Flag(Flag::NoiseWithOneEarbud),
        Field::Flag(Flag::AdjustSoundToFit),
        Field::Flag(Flag::PauseMedia),
        Field::Flag(Flag::InEarCalls),
    ];
    const EVERY_LAYOUT: [StatusLayout; 6] = [
        StatusLayout::BUDS2,
        StatusLayout::BUDS2_PRO,
        StatusLayout::BUDS_FE,
        StatusLayout::BUDS3_PRO,
        StatusLayout::BUDS4,
        StatusLayout::BUDS4_PRO,
    ];

    fn each_byte_holding_its_own_offset(revision: u8) -> Vec<u8> {
        let mut payload: Vec<u8> = (0..PAYLOAD_BYTES).collect();
        payload[REVISION_AT] = revision;
        payload
    }

    fn fields_read(layout: StatusLayout, payload: &[u8]) -> Vec<(Field, u8)> {
        let fields = EVERY_FIELD.iter().copied();
        fields
            .filter_map(|field| Some((field, layout.byte(payload, field)?)))
            .collect()
    }

    #[test]
    fn every_flag_is_a_field() {
        for &flag in Flag::ALL {
            assert!(EVERY_FIELD.contains(&Field::Flag(flag)), "{flag:?}");
        }
    }

    #[test]
    fn no_layout_places_a_field_twice_or_two_fields_on_one_byte() {
        for layout in EVERY_LAYOUT {
            for (index, place) in layout.0.iter().enumerate() {
                for other in &layout.0[index + 1..] {
                    assert_ne!(place.field, other.field, "{layout:?}");
                    assert_ne!(place.at, other.at, "{layout:?}");
                }
            }
        }
    }

    #[test]
    fn buds2_carry_ambient_level_balance_and_noise_with_one_earbud() {
        let payload = each_byte_holding_its_own_offset(LATE_REVISION);
        assert_eq!(
            fields_read(StatusLayout::BUDS2, &payload),
            [
                (Field::AmbientLevel, 23),
                (Field::Balance, 25),
                (Field::Flag(Flag::NoiseWithOneEarbud), 28),
            ]
        );
    }

    #[test]
    fn buds2_carry_noise_with_one_earbud_from_revision_3_on() {
        let one_earbud = Field::Flag(Flag::NoiseWithOneEarbud);
        let before = each_byte_holding_its_own_offset(2);
        assert_eq!(StatusLayout::BUDS2.byte(&before, one_earbud), None);
        assert_eq!(StatusLayout::BUDS2.byte(&before, Field::Balance), Some(25));
        let from = each_byte_holding_its_own_offset(3);
        assert_eq!(StatusLayout::BUDS2.byte(&from, one_earbud), Some(28));
        assert_eq!(StatusLayout::BUDS2_PRO.byte(&before, one_earbud), Some(28));
    }

    #[test]
    fn buds2_pro_and_buds3_pro_carry_voice_detect_and_only_buds3_pro_the_anc_level() {
        let payload = each_byte_holding_its_own_offset(LATE_REVISION);
        let shared = [
            (Field::Balance, 25),
            (Field::Flag(Flag::VoiceDetect), 26),
            (Field::Flag(Flag::NoiseWithOneEarbud), 28),
        ];
        assert_eq!(fields_read(StatusLayout::BUDS2_PRO, &payload), shared);
        let mut with_anc_level = vec![(Field::AncLevel, 24)];
        with_anc_level.extend(shared);
        assert_eq!(
            fields_read(StatusLayout::BUDS3_PRO, &payload),
            with_anc_level
        );
    }

    #[test]
    fn buds_fe_carry_nothing_but_the_head() {
        let payload = each_byte_holding_its_own_offset(LATE_REVISION);
        assert!(fields_read(StatusLayout::BUDS_FE, &payload).is_empty());
    }

    #[test]
    fn buds4_carry_no_level_but_the_balance_and_buds4_pro_carry_every_field() {
        let payload = each_byte_holding_its_own_offset(LATE_REVISION);
        assert_eq!(
            fields_read(StatusLayout::BUDS4, &payload),
            [
                (Field::Gestures, 10),
                (Field::NoiseCycle, 21),
                (Field::Balance, 25),
                (Field::Flag(Flag::NoiseWithOneEarbud), 28),
                (Field::Flag(Flag::AdjustSoundToFit), 49),
                (Field::Flag(Flag::InEarCalls), 34),
            ]
        );
        assert_eq!(
            fields_read(StatusLayout::BUDS4_PRO, &payload),
            [
                (Field::Gestures, 10),
                (Field::NoiseCycle, 21),
                (Field::AmbientLevel, 23),
                (Field::AncLevel, 24),
                (Field::Balance, 25),
                (Field::Flag(Flag::VoiceDetect), 26),
                (Field::Flag(Flag::SirenDetect), 52),
                (Field::Flag(Flag::NoiseWithOneEarbud), 28),
                (Field::Flag(Flag::AdjustSoundToFit), 49),
                (Field::Flag(Flag::PauseMedia), 46),
                (Field::Flag(Flag::InEarCalls), 34),
            ]
        );
    }

    #[test]
    fn a_byte_past_the_end_of_the_status_is_not_read() {
        let payload = each_byte_holding_its_own_offset(LATE_REVISION);
        let siren_detect = Field::Flag(Flag::SirenDetect);
        assert_eq!(
            StatusLayout::BUDS4_PRO.byte(&payload[..52], siren_detect),
            None
        );
        assert_eq!(
            StatusLayout::BUDS4_PRO.byte(&payload[..53], siren_detect),
            Some(52)
        );
        assert_eq!(StatusLayout::BUDS4_PRO.byte(&[], Field::Balance), None);
    }
}
