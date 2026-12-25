use super::*;

#[test]
fn every_kind_of_name_becomes_its_placeholder() {
    assert_eq!(
        alice().redact(
            "Alice Example (alice) on alice-laptop, once alice-old, via Cafe Corner with Bob's Earbuds"
        ),
        "<name> (<user>) on <host>, once <host>, via <wifi> with <device>"
    );
}

#[test]
fn a_name_is_found_in_any_case_and_a_network_only_as_written() {
    assert_eq!(
        alice().redact("ALICE-LAPTOP and Alice's café, Café"),
        "<host> and <user>'s café, <wifi>"
    );
}

#[test]
fn a_name_that_changes_length_with_its_case_is_found_whole() {
    let redaction = Redaction::new(
        &PrivateWords {
            hosts: words(&["İzmir"]),
            ..PrivateWords::default()
        },
        KEPT,
    );
    assert_eq!(
        redaction.redact("on İZMIR and İzmir."),
        "on <host> and <host>."
    );
}

#[test]
fn a_name_inside_a_longer_word_is_left_alone() {
    assert_eq!(
        alice().redact("malice aliced alice2 alice."),
        "malice aliced alice2 <user>."
    );
}

#[test]
fn a_name_joined_by_an_underscore_is_hidden_unless_the_joined_word_is_kept() {
    assert_eq!(
        alice().redact("Cafe Corner_5G and alice_rsa"),
        "<wifi>_5G and <user>_rsa"
    );
    let keeps_steps = Redaction::new(
        &PrivateWords {
            users: words(&["machine"]),
            ..PrivateWords::default()
        },
        Kept {
            joined: |word| word == "machine_packages",
            ..KEPT
        },
    );
    assert_eq!(
        keeps_steps.redact("machine_packages by machine"),
        "machine_packages by <user>"
    );
}

#[test]
fn kept_words_and_placeholders_are_never_taken_for_names() {
    let redaction = Redaction::new(
        &PrivateWords {
            users: words(&["user", "host"]),
            hosts: words(&["Mars", "alice-laptop"]),
            ..PrivateWords::default()
        },
        KEPT,
    );
    assert_eq!(
        redaction.redact("mars-root on mars, alice-laptop, a user"),
        "mars-root on mars, <host>, a <user>"
    );
}

#[test]
fn a_home_folder_names_no_one() {
    assert_eq!(
        no_names("cp /home/bob/.zshrc /home/ '/home/carol' /home/dave: denied"),
        "cp /home/<user>/.zshrc /home/ '/home/<user>' /home/<user>: denied"
    );
    assert_eq!(alice().redact("/home/alice/files"), "/home/<user>/files");
}

#[test]
fn text_beyond_ascii_survives() {
    assert_eq!(alice().redact("Zoë · alice · 名前"), "Zoë · <user> · 名前");
}

#[test]
fn redacting_twice_changes_nothing_more() {
    let text = "alice@example.org alice on alice-laptop 192.168.1.20 fe80::1ff:fe23:4567:890a \
                /home/alice/x a4:5e:60:c1:0b:ff serial ABC123 /dev/disk/by-id/nvme-X_1";
    let once = alice().redact(text);
    assert_eq!(alice().redact(&once), once);
}

#[test]
fn a_name_in_a_script_without_spaces_is_found_inside_a_sentence() {
    let redaction = Redaction::new(
        &PrivateWords {
            users: words(&["alice"]),
            full_names: words(&["田中太郎"]),
            ..PrivateWords::default()
        },
        KEPT,
    );
    assert_eq!(
        redaction.redact("田中太郎です。田中太郎のPC、aliceさん、malice"),
        "<name>です。<name>のPC、<user>さん、malice"
    );
}

#[test]
fn a_short_name_does_not_break_an_address_apart() {
    let redaction = Redaction::new(
        &PrivateWords {
            users: words(&["ed", "id", "mac"]),
            ..PrivateWords::default()
        },
        KEPT,
    );
    assert_eq!(
        redaction.redact("ed: a4:5e:ed:c1:0b:ff 01234567-89ab-cdef-0123-456789abcdef mac"),
        "<user>: <mac> <id> <user>"
    );
}
