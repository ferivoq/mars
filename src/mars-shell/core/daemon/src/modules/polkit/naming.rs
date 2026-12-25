const PRINTER_ADD: &str = "com.marslinux.printing.add";
const PRINTER_REMOVE: &str = "com.marslinux.printing.remove";
const LONGEST_NAMED: usize = 80;

pub(super) fn naming_its_target(action: &str, command: &str) -> Option<String> {
    let named = only_argument(command)?;
    match action {
        PRINTER_ADD => Some(format!(
            "Adding the printer at “{named}” for everyone on this computer needs an administrator's password."
        )),
        PRINTER_REMOVE => Some(format!(
            "Removing the printer “{named}” for everyone on this computer needs an administrator's password."
        )),
        _ => None,
    }
}

fn only_argument(command: &str) -> Option<&str> {
    let mut words = command.split(' ');
    let (_helper, _verb, named) = (words.next()?, words.next()?, words.next()?);
    let plain = !named.is_empty() && named.bytes().all(|byte| byte.is_ascii_graphic());
    (words.next().is_none() && plain && named.len() <= LONGEST_NAMED).then_some(named)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELPER: &str = "/usr/lib/mars/root/printing";

    #[test]
    fn a_printer_prompt_names_the_printer() {
        let added = naming_its_target(PRINTER_ADD, &format!("{HELPER} add 192.168.1.50"));
        assert!(added.is_some_and(|said| said.contains("printer at “192.168.1.50” for")));
        let removed = naming_its_target(PRINTER_REMOVE, &format!("{HELPER} remove Study"));
        assert!(removed.is_some_and(|said| said.contains("printer “Study” for")));
    }

    #[test]
    fn another_action_keeps_its_own_message() {
        let command = "/usr/lib/mars/root/store-helper install firefox";
        assert_eq!(
            naming_its_target("com.marslinux.store.install", command),
            None
        );
    }

    #[test]
    fn text_that_could_pass_for_the_prompts_own_is_never_named() {
        let long = "a".repeat(LONGEST_NAMED + 1);
        for given in [
            "",
            "printer. This is safe",
            "printer\nsafe",
            "a”\u{a0}safe",
            "\u{202e}retnirp",
            &long,
        ] {
            let command = format!("{HELPER} add {given}");
            assert_eq!(naming_its_target(PRINTER_ADD, &command), None, "{given:?}");
        }
        assert_eq!(
            naming_its_target(PRINTER_ADD, &format!("{HELPER} add")),
            None
        );
    }
}
