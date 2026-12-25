use super::*;

#[test]
fn the_page_lists_the_fixes_on_this_computer_and_says_if_it_is_a_laptop() {
    let machine = Machine::new("fixes");
    machine.file("sys/class/dmi/id/chassis_type", "10\n");
    for id in ["made-up-speakers", "made-up-camera"] {
        machine.file(&format!("usr/lib/mars/hw/fixes/{id}"), "");
    }
    for (id, part) in [
        ("made-up-speakers", "Speakers"),
        ("made-up-camera", "Camera"),
        ("made-up-other", "Wi-Fi"),
    ] {
        machine.file(
            &format!("usr/share/mars/hw/{id}.toml"),
            &format!("part = \"{part}\"\nsummary = \"It works.\"\n"),
        );
    }
    let page = machine.page();
    assert_eq!(page["laptop"], true);
    assert_eq!(
        page["fixes"],
        json!([
            {"id": "made-up-camera", "part": "Camera", "summary": "It works."},
            {"id": "made-up-speakers", "part": "Speakers", "summary": "It works."},
        ])
    );
}

#[test]
fn a_desktop_that_needed_no_fix_lists_none() {
    let machine = Machine::new("no-fixes");
    machine.file("sys/class/dmi/id/chassis_type", "3\n");
    let page = machine.page();
    assert_eq!(page["laptop"], false);
    assert_eq!(page["fixes"], json!([]));
}
