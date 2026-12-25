mod identifiers;
mod logins;
mod names;

use super::*;

const KEPT: Kept = Kept::words(&["mars"]);

fn words(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|word| (*word).to_owned()).collect()
}

fn alice() -> Redaction {
    Redaction::new(
        &PrivateWords {
            users: words(&["alice"]),
            full_names: words(&["Alice Example"]),
            hosts: words(&["alice-laptop", "alice-old"]),
            wifi: words(&["Cafe Corner", "Café"]),
            devices: words(&["Bob's Earbuds"]),
            serials: words(&["S5GXNX0T123456"]),
        },
        KEPT,
    )
}

fn no_names(text: &str) -> String {
    Redaction::new(&PrivateWords::default(), KEPT).redact(text)
}

#[test]
fn the_most_that_fits_is_found_and_nothing_fits_in_nothing() {
    let within = |most: usize| move |count: usize| (count <= most).then_some(count);
    assert_eq!(most_that_fit(100, within(37)), Some(37));
    assert_eq!(most_that_fit(100, within(500)), Some(100));
    assert_eq!(most_that_fit(100, within(0)), None);
    assert_eq!(most_that_fit(0, within(5)), None);
}

#[test]
fn a_line_is_cut_between_characters() {
    assert_eq!(cut("héllo", 2), "hé…");
    assert_eq!(cut("héllo", 5), "héllo");
}
