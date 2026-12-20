pub(super) fn open_here(device_name: &str) -> String {
    format!("Turn on Open notifications here on {device_name} to answer from this laptop")
}

pub(super) fn unsupported(device_name: &str) -> String {
    format!("{device_name} can't be answered from this laptop")
}

pub(super) fn not_pressed(device_name: &str) -> String {
    format!("{device_name} couldn't press that")
}

pub(super) fn no_answer(device_name: &str) -> String {
    format!("{device_name} didn't answer")
}

pub(super) fn maybe_not_pressed(what: &str) -> String {
    let button = match what {
        "answer" => "Answer",
        "decline" => "Decline",
        _ => "Hang up",
    };
    format!("\u{201c}{button}\u{201d} may not have been pressed.")
}
