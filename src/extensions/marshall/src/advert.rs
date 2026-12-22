use std::collections::BTreeMap;

const COMPANIES: [u16; 2] = [0x065a, 0x5a06];
const ADDRESS_FROM: usize = 2;
const ADDRESS_BYTES: usize = 6;

#[must_use]
pub(super) fn is_advert_of(advert: &BTreeMap<u16, Vec<u8>>, classic: [u8; ADDRESS_BYTES]) -> bool {
    let named = COMPANIES.iter().filter_map(|company| advert.get(company));
    let mut addresses =
        named.filter_map(|data| data.get(ADDRESS_FROM..ADDRESS_FROM + ADDRESS_BYTES));
    addresses.any(|address| address == classic)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLASSIC: [u8; 6] = [0x5a, 0x00, 0x00, 0x00, 0x00, 0x01];
    const EMBERTON_II: [u8; 9] = [14, 1, 0x5a, 0x00, 0x00, 0x00, 0x00, 0x01, 0];

    fn advert(company: u16, data: &[u8]) -> BTreeMap<u16, Vec<u8>> {
        BTreeMap::from([(company, data.to_vec())])
    }

    #[test]
    fn the_address_is_bytes_two_to_seven_in_reading_order_under_either_company() {
        assert!(is_advert_of(&advert(0x065a, &EMBERTON_II), CLASSIC));
        assert!(is_advert_of(&advert(0x5a06, &EMBERTON_II), CLASSIC));
        assert!(is_advert_of(&advert(0x065a, &EMBERTON_II[..8]), CLASSIC));
    }

    #[test]
    fn another_address_another_company_or_short_data_is_not_this_device() {
        let other = [0x5a, 0x00, 0x00, 0x00, 0x00, 0x02];
        assert!(!is_advert_of(&advert(0x065a, &EMBERTON_II), other));
        let reversed = [0x01, 0x00, 0x00, 0x00, 0x00, 0x5a];
        assert!(!is_advert_of(&advert(0x065a, &EMBERTON_II), reversed));
        assert!(!is_advert_of(&advert(0x004c, &EMBERTON_II), CLASSIC));
        assert!(!is_advert_of(&advert(0x065a, &EMBERTON_II[..7]), CLASSIC));
        assert!(!is_advert_of(&BTreeMap::new(), CLASSIC));
    }

    #[test]
    fn one_of_two_companies_in_an_advert_is_enough() {
        let mut both = advert(0x004c, &EMBERTON_II);
        both.insert(0x5a06, EMBERTON_II.to_vec());
        assert!(is_advert_of(&both, CLASSIC));
    }
}
