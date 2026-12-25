use super::super::pw::Dict;
use super::Kind;
use super::naming::label_of;

fn speaker_named(alias: &str) -> String {
    let device = Dict::from([
        ("device.api".to_string(), "bluez5".to_string()),
        ("device.alias".to_string(), alias.to_string()),
    ]);
    label_of(Kind::Sink, &Dict::new(), &device, None)
}

#[test]
fn a_bluetooth_output_is_listed_without_the_ending_of_its_le_name() {
    assert_eq!(speaker_named("Amp 40 [LE]"), "Amp 40");
    assert_eq!(speaker_named("Amp 40"), "Amp 40");
    assert_eq!(speaker_named("Amp [LE] 40"), "Amp [LE] 40");
}
